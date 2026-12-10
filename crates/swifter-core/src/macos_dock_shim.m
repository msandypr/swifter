#import <Cocoa/Cocoa.h>
#import <CoreServices/CoreServices.h>
#import <objc/runtime.h>
#include <dlfcn.h>
#include <spawn.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define DYLD_INTERPOSE(_replacement, _replacee) \
    __attribute__((used)) static struct { \
        const void *replacement; \
        const void *replacee; \
    } _interpose_##_replacee __attribute__((section("__DATA,__interpose"))) = { \
        (const void *)(unsigned long)&_replacement, \
        (const void *)(unsigned long)&_replacee \
    };

static const char *swifter_remap_wine_path(const char *path, char *buf, size_t buf_sz) {
    const char *custom = getenv("SWIFTER_CUSTOM_WINE_BIN");
    if (!custom || !custom[0] || !path) return path;
    size_t len = strlen(path);
    BOOL isWine = (len >= 5 && strcmp(path + len - 5, "/wine") == 0) ||
                  (len >= 7 && strcmp(path + len - 7, "/wine64") == 0);
    if (isWine && access(custom, X_OK) == 0) {
        strlcpy(buf, custom, buf_sz);
        return buf;
    }
    return path;
}

static int swifter_execv(const char *path, char *const argv[]) {
    char buf[4096];
    const char *new_path = swifter_remap_wine_path(path, buf, sizeof(buf));
    return execv(new_path, argv);
}

static int swifter_execve(const char *path, char *const argv[], char *const envp[]) {
    char buf[4096];
    const char *new_path = swifter_remap_wine_path(path, buf, sizeof(buf));
    return execve(new_path, argv, envp);
}

static int swifter_posix_spawn(
    pid_t *pid,
    const char *path,
    const posix_spawn_file_actions_t *file_actions,
    const posix_spawnattr_t *attrp,
    char *const argv[],
    char *const envp[]
) {
    char buf[4096];
    const char *new_path = swifter_remap_wine_path(path, buf, sizeof(buf));
    return posix_spawn(pid, new_path, file_actions, attrp, argv, envp);
}

DYLD_INTERPOSE(swifter_execv, execv)
DYLD_INTERPOSE(swifter_execve, execve)
DYLD_INTERPOSE(swifter_posix_spawn, posix_spawn)

typedef struct __LSASN *LSASNRef;
typedef LSASNRef (*LSGetCurrentApplicationASN_fn)(void);
typedef OSStatus (*LSSetApplicationInformationItem_fn)(
    int sessionID,
    LSASNRef asn,
    CFStringRef key,
    CFTypeRef value,
    CFDictionaryRef *outInfo
);

static NSString *gAppName = nil;
static NSString *gBundleId = nil;
static NSString *gAppPath = nil;
static NSString *gIconPath = nil;
static NSString *gTakeoverNotif = nil;
static NSString *gReleaseNotif = nil;
static NSImage *gCachedBundleIcon = nil;
static BOOL gOwnsDock = NO;
static BOOL gHadWindow = NO;

static IMP gOrigObjForInfoKey = NULL;
static IMP gOrigInfoDict = NULL;
static IMP gOrigLocalizedInfoDict = NULL;
static IMP gOrigBundlePath = NULL;
static IMP gOrigBundleURL = NULL;
static IMP gOrigSharedApp = NULL;
static IMP gOrigSetIconImage = NULL;
static IMP gOrigSetActivationPolicy = NULL;

static void swifter_apply_ls_identity(void) {
    LSGetCurrentApplicationASN_fn getASN =
        (LSGetCurrentApplicationASN_fn)dlsym(RTLD_DEFAULT, "_LSGetCurrentApplicationASN");
    LSSetApplicationInformationItem_fn setItem =
        (LSSetApplicationInformationItem_fn)dlsym(RTLD_DEFAULT, "_LSSetApplicationInformationItem");
    if (!getASN || !setItem) return;

    LSASNRef asn = getASN();
    if (!asn) return;

    if (gAppName.length > 0) {
        CFStringRef nameRef = (__bridge CFStringRef)gAppName;
        CFStringRef lowerRef = (__bridge CFStringRef)[gAppName lowercaseString];
        CFStringRef *pDisplayNameKey = (CFStringRef *)dlsym(RTLD_DEFAULT, "_kLSDisplayNameKey");
        if (pDisplayNameKey && *pDisplayNameKey) {
            setItem(-2, asn, *pDisplayNameKey, nameRef, NULL);
        }
        setItem(-2, asn, CFSTR("LSDisplayName"), nameRef, NULL);
        setItem(-2, asn, kCFBundleNameKey, nameRef, NULL);
        setItem(-2, asn, CFSTR("CFBundleDisplayName"), nameRef, NULL);
        setItem(-2, asn, CFSTR("LSExecutableFileName"), nameRef, NULL);
        setItem(-2, asn, CFSTR("LSExecutableFilenameLowerCaseKey"), lowerRef, NULL);
        [[NSProcessInfo processInfo] setProcessName:gAppName];
    }

    setItem(-2, asn, CFSTR("CFBundlePackageType"), CFSTR("APPL"), NULL);
    setItem(-2, asn, CFSTR("CFBundleIconFile"), CFSTR("AppIcon"), NULL);

    if (gBundleId.length > 0) {
        setItem(-2, asn, kCFBundleIdentifierKey, (__bridge CFStringRef)gBundleId, NULL);
    }

    if (gAppPath.length > 0) {
        NSString *lastComp = [[gAppPath lastPathComponent] lowercaseString];
        if (lastComp.length > 0) {
            setItem(-2, asn, CFSTR("LSBundlePathLastComponentLowerCaseKey"), (__bridge CFStringRef)lastComp, NULL);
        }
        setItem(-2, asn, CFSTR("LSBundlePath"), (__bridge CFStringRef)gAppPath, NULL);
    }
}

static BOOL swifter_image_needs_squircle(NSImage *img) {
    NSBitmapImageRep *rep = nil;
    for (NSImageRep *r in img.representations) {
        if ([r isKindOfClass:[NSBitmapImageRep class]]) {
            rep = (NSBitmapImageRep *)r;
            break;
        }
    }
    if (!rep) {
        NSData *tiff = [img TIFFRepresentation];
        if (tiff) rep = [NSBitmapImageRep imageRepWithData:tiff];
    }
    if (!rep || rep.pixelsWide < 16 || rep.pixelsHigh < 16) return NO;

    // Sample interior corner (12% inset) — already-framed squircle icons are opaque there; raw sprites are transparent
    NSInteger x = (NSInteger)(rep.pixelsWide * 0.12);
    NSInteger y = (NSInteger)(rep.pixelsHigh * 0.12);
    NSColor *c = [rep colorAtX:x y:y];
    return (c == nil || c.alphaComponent < 0.08);
}

static NSImage *swifter_load_bundle_icon(void) {
    if (gCachedBundleIcon) return gCachedBundleIcon;
    if (gIconPath.length == 0) return nil;

    NSImage *raw = [[NSImage alloc] initWithContentsOfFile:gIconPath];
    if (!raw) return nil;

    if (!swifter_image_needs_squircle(raw)) {
        gCachedBundleIcon = raw;
        return gCachedBundleIcon;
    }

    // Wrap transparent sprite icons inside a native-looking macOS light squircle plate for Dock parity
    const CGFloat canvasSize = 512.0;
    const CGFloat pad = 44.0;
    NSRect plateRect = NSMakeRect(pad, pad, canvasSize - pad * 2.0, canvasSize - pad * 2.0);
    CGFloat radius = NSWidth(plateRect) * 0.225;

    NSImage *composed = [[NSImage alloc] initWithSize:NSMakeSize(canvasSize, canvasSize)];
    [composed lockFocus];
    [[NSGraphicsContext currentContext] setImageInterpolation:NSImageInterpolationHigh];

    NSShadow *shadow = [[NSShadow alloc] init];
    [shadow setShadowColor:[NSColor colorWithCalibratedWhite:0.0 alpha:0.24]];
    [shadow setShadowOffset:NSMakeSize(0, -6)];
    [shadow setShadowBlurRadius:12];
    [shadow set];

    NSBezierPath *squircle = [NSBezierPath bezierPathWithRoundedRect:plateRect xRadius:radius yRadius:radius];
    NSGradient *bgGrad = [[NSGradient alloc] initWithStartingColor:[NSColor colorWithCalibratedWhite:0.87 alpha:1.0]
                                                       endingColor:[NSColor colorWithCalibratedWhite:0.98 alpha:1.0]];
    [bgGrad drawInBezierPath:squircle angle:90.0];

    [squircle addClip];
    NSGraphicsContext *ctx = [NSGraphicsContext currentContext];
    [ctx saveGraphicsState];
    [[[NSShadow alloc] init] set];
    CGFloat inset = 34.0;
    NSRect artRect = NSInsetRect(plateRect, inset, inset);
    [raw drawInRect:artRect fromRect:NSZeroRect operation:NSCompositingOperationSourceOver fraction:1.0];
    [ctx restoreGraphicsState];

    [composed unlockFocus];
    gCachedBundleIcon = composed;
    return gCachedBundleIcon;
}

static BOOL swifter_is_wine_bundle(NSBundle *bundle, NSDictionary *dict) {
    if (bundle == [NSBundle mainBundle]) return YES;
    NSString *bid = dict[@"CFBundleIdentifier"];
    return [bid isKindOfClass:[NSString class]] && [bid isEqualToString:@"org.winehq.wine"];
}

static NSDictionary *swifter_patch_info_dict(NSDictionary *origDict, NSBundle *self) {
    if (!origDict || !swifter_is_wine_bundle(self, origDict)) return origDict;
    NSMutableDictionary *mut = [origDict mutableCopy];
    if (gAppName.length > 0) {
        mut[@"CFBundleName"] = gAppName;
        mut[@"CFBundleDisplayName"] = gAppName;
        mut[@"CFBundleExecutable"] = gAppName;
    }
    if (gBundleId.length > 0) {
        mut[@"CFBundleIdentifier"] = gBundleId;
    }
    mut[@"CFBundlePackageType"] = @"APPL";
    mut[@"CFBundleIconFile"] = @"AppIcon";
    return [mut copy];
}

static NSDictionary *swifter_infoDictionary(id self, SEL _cmd) {
    NSDictionary *orig = ((NSDictionary *(*)(id, SEL))gOrigInfoDict)(self, _cmd);
    return swifter_patch_info_dict(orig, (NSBundle *)self);
}

static NSDictionary *swifter_localizedInfoDictionary(id self, SEL _cmd) {
    NSDictionary *orig = ((NSDictionary *(*)(id, SEL))gOrigLocalizedInfoDict)(self, _cmd);
    return swifter_patch_info_dict(orig, (NSBundle *)self);
}

static id swifter_objectForInfoDictionaryKey(id self, SEL _cmd, NSString *key) {
    id origVal = ((id (*)(id, SEL, NSString *))gOrigObjForInfoKey)(self, _cmd, key);
    BOOL isWine = (self == [NSBundle mainBundle]) ||
                  ([origVal isKindOfClass:[NSString class]] && [((NSString *)origVal) isEqualToString:@"org.winehq.wine"]);
    if (isWine) {
        if (gAppName.length > 0 &&
            ([key isEqualToString:@"CFBundleName"] ||
             [key isEqualToString:@"CFBundleDisplayName"] ||
             [key isEqualToString:@"CFBundleExecutable"])) {
            return gAppName;
        }
        if (gBundleId.length > 0 && [key isEqualToString:@"CFBundleIdentifier"]) {
            return gBundleId;
        }
        if ([key isEqualToString:@"CFBundlePackageType"]) return @"APPL";
        if ([key isEqualToString:@"CFBundleIconFile"]) return @"AppIcon";
    }
    return origVal;
}

static NSString *swifter_bundlePath(id self, SEL _cmd) {
    if (gAppPath.length > 0 && self == [NSBundle mainBundle]) {
        return gAppPath;
    }
    return ((NSString *(*)(id, SEL))gOrigBundlePath)(self, _cmd);
}

static NSURL *swifter_bundleURL(id self, SEL _cmd) {
    if (gAppPath.length > 0 && self == [NSBundle mainBundle]) {
        return [NSURL fileURLWithPath:gAppPath];
    }
    return ((NSURL *(*)(id, SEL))gOrigBundleURL)(self, _cmd);
}

static id swifter_sharedApplication(id self, SEL _cmd) {
    if (gAppName.length > 0) {
        setprogname([gAppName UTF8String]);
    }
    id app = ((id (*)(id, SEL))gOrigSharedApp)(self, _cmd);
    swifter_apply_ls_identity();
    return app;
}

static void swifter_setApplicationIconImage(id self, SEL _cmd, NSImage *image) {
    NSImage *bundleIcon = swifter_load_bundle_icon();
    if (bundleIcon) {
        image = bundleIcon;
    }
    ((void (*)(id, SEL, NSImage *))gOrigSetIconImage)(self, _cmd, image);
}

static BOOL swifter_setActivationPolicy(id self, SEL _cmd, NSApplicationActivationPolicy policy) {
    if (policy == NSApplicationActivationPolicyRegular) {
        gHadWindow = YES;
        swifter_apply_ls_identity();

        if (gTakeoverNotif.length > 0 && !gOwnsDock) {
            gOwnsDock = YES;
            NSString *myPid = [NSString stringWithFormat:@"%d", getpid()];
            [[NSDistributedNotificationCenter defaultCenter]
                postNotificationName:gTakeoverNotif
                              object:myPid
                            userInfo:nil
                  deliverImmediately:YES];
        }

        BOOL ok = ((BOOL (*)(id, SEL, NSApplicationActivationPolicy))gOrigSetActivationPolicy)(
            self, _cmd, policy);
        swifter_apply_ls_identity();

        NSImage *bundleIcon = swifter_load_bundle_icon();
        if (bundleIcon && gOrigSetIconImage) {
            ((void (*)(id, SEL, NSImage *))gOrigSetIconImage)(
                self, @selector(setApplicationIconImage:), bundleIcon);
        }
        return ok;
    }

    return ((BOOL (*)(id, SEL, NSApplicationActivationPolicy))gOrigSetActivationPolicy)(
        self, _cmd, policy);
}

static void swifter_shim_atexit(void) {
    if (gOwnsDock && gReleaseNotif.length > 0) {
        gOwnsDock = NO;
        @autoreleasepool {
            NSString *myPid = [NSString stringWithFormat:@"%d", getpid()];
            [[NSDistributedNotificationCenter defaultCenter]
                postNotificationName:gReleaseNotif
                              object:myPid
                            userInfo:nil
                  deliverImmediately:YES];
        }
    }
}

__attribute__((constructor))
static void swifter_shim_init(void) {
    const char *appName = getenv("SWIFTER_APP_NAME");
    const char *bundleId = getenv("SWIFTER_BUNDLE_ID");
    const char *appPath = getenv("SWIFTER_APP_PATH");
    const char *iconPath = getenv("SWIFTER_ICON_PATH");
    const char *slug = getenv("APP_SLUG");
    if (!appName || !appName[0]) return;

    @autoreleasepool {
        gAppName = [NSString stringWithUTF8String:appName];
        if (bundleId && bundleId[0]) gBundleId = [NSString stringWithUTF8String:bundleId];
        if (appPath && appPath[0]) gAppPath = [NSString stringWithUTF8String:appPath];
        if (iconPath && iconPath[0]) gIconPath = [NSString stringWithUTF8String:iconPath];

        setprogname(appName);

        NSString *safeSlug = (slug && slug[0]) ? [NSString stringWithUTF8String:slug] : @"default";
        gTakeoverNotif = [NSString stringWithFormat:@"com.swifter.dock.takeover.%@", safeSlug];
        gReleaseNotif = [NSString stringWithFormat:@"com.swifter.dock.release.%@", safeSlug];

        Method mInfoKey = class_getInstanceMethod([NSBundle class], @selector(objectForInfoDictionaryKey:));
        if (mInfoKey) gOrigObjForInfoKey = method_setImplementation(mInfoKey, (IMP)swifter_objectForInfoDictionaryKey);

        Method mInfoDict = class_getInstanceMethod([NSBundle class], @selector(infoDictionary));
        if (mInfoDict) gOrigInfoDict = method_setImplementation(mInfoDict, (IMP)swifter_infoDictionary);

        Method mLocInfoDict = class_getInstanceMethod([NSBundle class], @selector(localizedInfoDictionary));
        if (mLocInfoDict) gOrigLocalizedInfoDict = method_setImplementation(mLocInfoDict, (IMP)swifter_localizedInfoDictionary);

        Method mBundlePath = class_getInstanceMethod([NSBundle class], @selector(bundlePath));
        if (mBundlePath) gOrigBundlePath = method_setImplementation(mBundlePath, (IMP)swifter_bundlePath);

        Method mBundleURL = class_getInstanceMethod([NSBundle class], @selector(bundleURL));
        if (mBundleURL) gOrigBundleURL = method_setImplementation(mBundleURL, (IMP)swifter_bundleURL);

        Method mShared = class_getClassMethod([NSApplication class], @selector(sharedApplication));
        if (mShared) gOrigSharedApp = method_setImplementation(mShared, (IMP)swifter_sharedApplication);

        Method mIcon = class_getInstanceMethod([NSApplication class], @selector(setApplicationIconImage:));
        if (mIcon) gOrigSetIconImage = method_setImplementation(mIcon, (IMP)swifter_setApplicationIconImage);

        Method mPol = class_getInstanceMethod([NSApplication class], @selector(setActivationPolicy:));
        if (mPol) gOrigSetActivationPolicy = method_setImplementation(mPol, (IMP)swifter_setActivationPolicy);

        NSDistributedNotificationCenter *dnc = [NSDistributedNotificationCenter defaultCenter];
        [dnc addObserverForName:gTakeoverNotif
                         object:nil
                          queue:[NSOperationQueue mainQueue]
                     usingBlock:^(NSNotification *note) {
                         pid_t senderPid = [note.object intValue];
                         if (senderPid > 0 && senderPid != getpid() && gOwnsDock && NSApp) {
                             gOwnsDock = NO;
                             ((BOOL (*)(id, SEL, NSApplicationActivationPolicy))gOrigSetActivationPolicy)(
                                 NSApp, @selector(setActivationPolicy:), NSApplicationActivationPolicyAccessory);
                         }
                     }];

        [dnc addObserverForName:gReleaseNotif
                         object:nil
                          queue:[NSOperationQueue mainQueue]
                     usingBlock:^(NSNotification *note) {
                         pid_t senderPid = [note.object intValue];
                         if (senderPid > 0 && senderPid != getpid() && gHadWindow && !gOwnsDock && NSApp) {
                             gOwnsDock = YES;
                             ((BOOL (*)(id, SEL, NSApplicationActivationPolicy))gOrigSetActivationPolicy)(
                                 NSApp, @selector(setActivationPolicy:), NSApplicationActivationPolicyRegular);
                             swifter_apply_ls_identity();
                             NSImage *bundleIcon = swifter_load_bundle_icon();
                             if (bundleIcon && gOrigSetIconImage) {
                                 ((void (*)(id, SEL, NSImage *))gOrigSetIconImage)(
                                     NSApp, @selector(setApplicationIconImage:), bundleIcon);
                             }
                         }
                     }];

        atexit(swifter_shim_atexit);
        swifter_apply_ls_identity();
    }
}
