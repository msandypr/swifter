use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[cfg(target_os = "macos")]
pub const DOCK_SHIM_DYLIB: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/libswifter_dock_shim.dylib"));

#[cfg(target_os = "macos")]
pub const LAUNCHER_STUB_BIN: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/swifter-launcher"));

fn ensure_plist_keys(plist: &str) -> Option<String> {
    let mut updated = plist.to_string();
    let required_entries = [
        ("<key>LSUIElement</key>", "    <key>LSUIElement</key>\n    <true/>\n"),
        (
            "<key>NSDocumentsFolderUsageDescription</key>",
            "    <key>NSDocumentsFolderUsageDescription</key>\n    <string>Swifter needs access to your Documents folder to run packaged application files.</string>\n",
        ),
        (
            "<key>NSDesktopFolderUsageDescription</key>",
            "    <key>NSDesktopFolderUsageDescription</key>\n    <string>Swifter needs access to your Desktop folder to run packaged application files.</string>\n",
        ),
        (
            "<key>NSDownloadsFolderUsageDescription</key>",
            "    <key>NSDownloadsFolderUsageDescription</key>\n    <string>Swifter needs access to your Downloads folder to run packaged application files.</string>\n",
        ),
    ];

    let mut changed = false;
    for (needle, snippet) in required_entries {
        if !updated.contains(needle) {
            if let Some(idx) = updated.rfind("</dict>") {
                updated = format!("{}{}{}", &updated[..idx], snippet, &updated[idx..]);
                changed = true;
            }
        }
    }

    if changed {
        Some(updated)
    } else {
        None
    }
}

/// Installs or refreshes Contents/MacOS/launcher (native Mach-O stub for TCC compatibility),
/// Contents/Resources/launch.sh, the Cocoa Dock shim dylib, and Info.plist keys.
pub fn install_bundle_runtime_files(
    bundle_path: &Path,
    config: &SwifterAppConfig,
) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let contents_dir = bundle_path.join("Contents");
    let macos_dir = contents_dir.join("MacOS");
    let resources_dir = contents_dir.join("Resources");
    fs::create_dir_all(&macos_dir)
        .map_err(|e| format!("Failed to create MacOS directory: {}", e))?;
    fs::create_dir_all(&resources_dir)
        .map_err(|e| format!("Failed to create Resources directory: {}", e))?;

    let launcher_script = generate_launcher_script(config);
    let launcher_path = macos_dir.join("launcher");

    #[cfg(target_os = "macos")]
    {
        let launch_sh_path = resources_dir.join("launch.sh");
        let needs_sh = fs::read_to_string(&launch_sh_path)
            .map(|existing| existing != launcher_script)
            .unwrap_or(true);
        if needs_sh {
            fs::write(&launch_sh_path, &launcher_script)
                .map_err(|e| format!("Failed to write launch.sh script: {}", e))?;
            fs::set_permissions(&launch_sh_path, fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("Failed to set launch.sh permissions: {}", e))?;
        }

        let needs_stub = fs::read(&launcher_path)
            .map(|existing| existing != LAUNCHER_STUB_BIN)
            .unwrap_or(true);
        if needs_stub {
            fs::write(&launcher_path, LAUNCHER_STUB_BIN)
                .map_err(|e| format!("Failed to update native launcher binary: {}", e))?;
            fs::set_permissions(&launcher_path, fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("Failed to set launcher permissions: {}", e))?;
            let _ = std::process::Command::new("/usr/bin/xattr")
                .args(["-d", "com.apple.quarantine"])
                .arg(&launcher_path)
                .output();
            let _ = std::process::Command::new("/usr/bin/codesign")
                .args(["--force", "--sign", "-"])
                .arg(&launcher_path)
                .output();
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        fs::write(&launcher_path, &launcher_script)
            .map_err(|e| format!("Failed to update launcher script: {}", e))?;
        fs::set_permissions(&launcher_path, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Failed to set launcher permissions: {}", e))?;
    }

    let legacy_swifter_wine = macos_dir.join("swifter-wine");
    if legacy_swifter_wine.exists() {
        let _ = fs::remove_file(&legacy_swifter_wine);
    }

    let frameworks_dir = contents_dir.join("Frameworks");
    let legacy_wine_rt = frameworks_dir.join("wine_rt");
    if legacy_wine_rt.exists() {
        let _ = fs::remove_dir_all(&legacy_wine_rt);
    }

    #[cfg(target_os = "macos")]
    {
        fs::create_dir_all(&frameworks_dir)
            .map_err(|e| format!("Failed to create Frameworks directory: {}", e))?;
        let shim_path = frameworks_dir.join("libswifter_dock_shim.dylib");
        let needs_write = match fs::read(&shim_path) {
            Ok(existing) => existing != DOCK_SHIM_DYLIB,
            Err(_) => true,
        };
        if needs_write {
            fs::write(&shim_path, DOCK_SHIM_DYLIB)
                .map_err(|e| format!("Failed to write Dock shim dylib: {}", e))?;
            fs::set_permissions(&shim_path, fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("Failed to set Dock shim permissions: {}", e))?;
            let _ = std::process::Command::new("/usr/bin/xattr")
                .args(["-d", "com.apple.quarantine"])
                .arg(&shim_path)
                .output();
            let _ = std::process::Command::new("/usr/bin/codesign")
                .args(["--force", "--sign", "-"])
                .arg(&shim_path)
                .output();
        }
    }

    let plist_path = contents_dir.join("Info.plist");
    if let Ok(plist) = fs::read_to_string(&plist_path) {
        if let Some(updated) = ensure_plist_keys(&plist) {
            let _ = fs::write(&plist_path, updated);
        }
    }

    Ok(())
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SwifterAppConfig {
    pub app_name: String,
    pub app_slug: String,
    pub target_exe_relative: String,
    pub backend: String, // "DXVK" | "D3DMetal" | "Vanilla"
    pub enable_msync: bool,
    pub enable_esync: bool,
    #[serde(default = "default_retina")]
    pub enable_retina: bool,
    #[serde(default = "default_dpi")]
    pub dpi: u32,
    #[serde(default)]
    pub launch_args: String,
    #[serde(default)]
    pub custom_env: std::collections::HashMap<String, String>,
}

fn default_retina() -> bool {
    true
}

fn default_dpi() -> u32 {
    144
}

/// Safely wraps any string in POSIX single quotes (`'...'` -> `'\''`).
pub fn shell_single_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn is_valid_env_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Splits a shell-style argument string while respecting single/double quotes and backslash escapes.
pub fn split_shell_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut has_token = false;

    for ch in raw.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            has_token = true;
            continue;
        }
        if ch == '\\' && !in_single {
            escaped = true;
            has_token = true;
            continue;
        }
        if ch == '\'' && !in_double {
            in_single = !in_single;
            has_token = true;
            continue;
        }
        if ch == '"' && !in_single {
            in_double = !in_double;
            has_token = true;
            continue;
        }
        if ch.is_whitespace() && !in_single && !in_double {
            if has_token {
                args.push(std::mem::take(&mut current));
                has_token = false;
            }
            continue;
        }
        current.push(ch);
        has_token = true;
    }

    if has_token {
        args.push(current);
    }
    args
}

/// Generates the POSIX shell script content for Contents/MacOS/launcher
pub fn generate_launcher_script(config: &SwifterAppConfig) -> String {
    let mut script = String::from("#!/bin/bash\n\n");
    script.push_str("# Swifter Native Application Launcher\n");
    script.push_str("CONTENTS_DIR=\"$(cd \"$(dirname \"$0\")/..\" && pwd)\"\n");
    script.push_str("RESOURCES_DIR=\"$CONTENTS_DIR/Resources\"\n");
    script.push_str("PAYLOAD_DIR=\"$RESOURCES_DIR/game_payload\"\n");
    script.push_str(&format!("APP_SLUG={}\n", shell_single_quote(&config.app_slug)));
    script.push_str(&format!("APP_NAME={}\n", shell_single_quote(&config.app_name)));
    script.push_str(&format!("EXE_REL={}\n", shell_single_quote(&config.target_exe_relative)));
    script.push_str(&format!("BACKEND={}\n", shell_single_quote(&config.backend)));
    script.push_str(&format!("ENABLE_MSYNC={}\n", if config.enable_msync { "1" } else { "0" }));
    script.push_str(&format!("ENABLE_ESYNC={}\n", if config.enable_esync { "1" } else { "0" }));
    script.push_str(&format!("ENABLE_RETINA={}\n", if config.enable_retina { "1" } else { "0" }));
    let dpi_val = if config.dpi == 0 { 144 } else { config.dpi };
    script.push_str(&format!("DPI={}\n", dpi_val));

    let parsed_args = split_shell_args(&config.launch_args);
    let quoted_args: Vec<String> = parsed_args.iter().map(|a| shell_single_quote(a)).collect();
    script.push_str(&format!("LAUNCH_ARGS_ARR=({})\n", quoted_args.join(" ")));
    script.push_str(&format!("LAUNCH_ARGS={}\n", shell_single_quote(&config.launch_args)));

    // Prefix path
    script.push_str("\n# Micro-Prefix location & Architecture\n");
    script.push_str("export WINEPREFIX=\"$HOME/Library/Application Support/Swifter/prefixes/$APP_SLUG\"\n");
    script.push_str("export WINEARCH=win64\n");
    script.push_str("mkdir -p \"$WINEPREFIX\"\n\n");

    // Wine binary search
    script.push_str(r#"# Wine runtime discovery
WINE_BIN=""

# 1. Check Swifter bundled runtime
if [ -z "$WINE_BIN" ] && [ -x "$HOME/Library/Application Support/Swifter/runtimes/wine/bin/wine64" ]; then
    WINE_BIN="$HOME/Library/Application Support/Swifter/runtimes/wine/bin/wine64"
elif [ -z "$WINE_BIN" ] && [ -x "$HOME/Library/Application Support/Swifter/runtimes/wine/bin/wine" ]; then
    WINE_BIN="$HOME/Library/Application Support/Swifter/runtimes/wine/bin/wine"
fi

# 3. Check Whisky runtime
if [ -z "$WINE_BIN" ] && [ -x "$HOME/Library/Application Support/com.isaacmarovitz.Whisky/Libraries/Wine/bin/wine64" ]; then
    WINE_BIN="$HOME/Library/Application Support/com.isaacmarovitz.Whisky/Libraries/Wine/bin/wine64"
elif [ -z "$WINE_BIN" ] && [ -x "$HOME/Library/Application Support/com.isaacmarovitz.Whisky/Libraries/Wine/bin/wine" ]; then
    WINE_BIN="$HOME/Library/Application Support/com.isaacmarovitz.Whisky/Libraries/Wine/bin/wine"
elif [ -z "$WINE_BIN" ] && [ -x "$HOME/Library/Application Support/Whisky/Libraries/Wine/bin/wine64" ]; then
    WINE_BIN="$HOME/Library/Application Support/Whisky/Libraries/Wine/bin/wine64"
elif [ -z "$WINE_BIN" ] && [ -x "$HOME/Library/Application Support/Whisky/Libraries/Wine/bin/wine" ]; then
    WINE_BIN="$HOME/Library/Application Support/Whisky/Libraries/Wine/bin/wine"
fi

# 4. Check Homebrew Wine (Apple Silicon & Intel)
if [ -z "$WINE_BIN" ] && [ -x "/opt/homebrew/bin/wine64" ]; then
    WINE_BIN="/opt/homebrew/bin/wine64"
elif [ -z "$WINE_BIN" ] && [ -x "/opt/homebrew/bin/wine" ]; then
    WINE_BIN="/opt/homebrew/bin/wine"
elif [ -z "$WINE_BIN" ] && [ -x "/usr/local/bin/wine64" ]; then
    WINE_BIN="/usr/local/bin/wine64"
elif [ -z "$WINE_BIN" ] && [ -x "/usr/local/bin/wine" ]; then
    WINE_BIN="/usr/local/bin/wine"
fi

# 5. Check CrossOver runtime
if [ -z "$WINE_BIN" ] && [ -x "/Applications/CrossOver.app/Contents/SharedSupport/CrossOver/bin/wine64" ]; then
    WINE_BIN="/Applications/CrossOver.app/Contents/SharedSupport/CrossOver/bin/wine64"
fi

# 6. Check system PATH
if [ -z "$WINE_BIN" ]; then
    if command -v wine64 >/dev/null 2>&1; then
        WINE_BIN="$(command -v wine64)"
    elif command -v wine >/dev/null 2>&1; then
        WINE_BIN="$(command -v wine)"
    fi
fi

if [ -z "$WINE_BIN" ]; then
    osascript -e 'display alert "Wine Runtime Not Found" message "Swifter needs a Wine runtime to run this application.\n\nPlease install Wine in Swifter Settings." as critical'
    exit 1
fi

# OpenGL over Vulkan / Metal translation flags
export MESA_LOADER_DRIVER_OVERRIDE=zink
export GALLIUM_DRIVER=zink
export MESA_GL_VERSION_OVERRIDE=4.6
export MESA_GLSL_VERSION_OVERRIDE=460

"#);

    // Backend environment variables
    script.push_str(r#"# Translation backend configuration
export WINEDEBUG="fixme-all,err-all,+err"
export WINE_LARGE_ADDRESS_AWARE=1

if [ "$ENABLE_MSYNC" = "1" ]; then
    export WINEMSYNC=1
fi

if [ "$ENABLE_ESYNC" = "1" ]; then
    export WINEESYNC=1
fi

if [ "$BACKEND" = "D3DMetal" ]; then
    export WINEESYNC=1
    export WINEMSYNC=1
    export WINEDLLOVERRIDES="d3d12=n,b;d3d11=n,b;dxgi=b,n;${WINEDLLOVERRIDES}"
elif [ "$BACKEND" = "DXVK" ]; then
    export WINEDLLOVERRIDES="d3d11=n,b;d3d10core=n,b;d3d9=n,b;dxgi=b,n;${WINEDLLOVERRIDES}"
fi
export WINEDLLOVERRIDES="opengl32=n,b;${WINEDLLOVERRIDES}"

if [ "$ENABLE_RETINA" = "1" ]; then
    export WINE_ENABLE_RETINA=1
else
    export WINE_ENABLE_RETINA=0
fi
"#);

    // Custom environment variables from config (validated keys, single-quoted values)
    let mut env_keys: Vec<&String> = config.custom_env.keys().collect();
    env_keys.sort();
    for k in env_keys {
        if is_valid_env_key(k) {
            let v = &config.custom_env[k];
            script.push_str(&format!("export {}={}\n", k, shell_single_quote(v)));
        }
    }

    // Launch execution
    script.push_str(r#"
# Resolve executable path (checks game payload, prefix root, prefix drive_c, or wine-shared)
TARGET_EXE=""

if [ -f "$PAYLOAD_DIR/$EXE_REL" ]; then
    TARGET_EXE="$PAYLOAD_DIR/$EXE_REL"
elif [ -f "$WINEPREFIX/$EXE_REL" ]; then
    TARGET_EXE="$WINEPREFIX/$EXE_REL"
elif [ -f "$WINEPREFIX/drive_c/$EXE_REL" ]; then
    TARGET_EXE="$WINEPREFIX/drive_c/$EXE_REL"
elif [ -f "$HOME/Library/Application Support/Swifter/runtimes/wine-shared/$EXE_REL" ]; then
    TARGET_EXE="$HOME/Library/Application Support/Swifter/runtimes/wine-shared/$EXE_REL"
elif [ -f "$HOME/Library/Application Support/Swifter/runtimes/wine-shared/drive_c/$EXE_REL" ]; then
    TARGET_EXE="$HOME/Library/Application Support/Swifter/runtimes/wine-shared/drive_c/$EXE_REL"
elif [ -f "$EXE_REL" ]; then
    TARGET_EXE="$EXE_REL"
fi

# If TARGET_EXE is still an installer or not found, auto-discover installed binary in Program Files, Games, or AppData
if [ -z "$TARGET_EXE" ] || echo "$EXE_REL" | grep -qiE "setup|install"; then
    DISCOVERED="$(find "$WINEPREFIX/drive_c/Program Files" "$WINEPREFIX/drive_c/Program Files (x86)" "$WINEPREFIX/drive_c/Games" "$WINEPREFIX/drive_c/users" "$HOME/Library/Application Support/Swifter/runtimes/wine-shared/drive_c/Program Files" "$HOME/Library/Application Support/Swifter/runtimes/wine-shared/drive_c/Program Files (x86)" -maxdepth 8 -iname "*.exe" 2>/dev/null | grep -viE "unins|setup|install|crash|vcredist|updater|dotnet" | head -n 1 || true)"
    if [ -n "$DISCOVERED" ] && [ -f "$DISCOVERED" ]; then
        TARGET_EXE="$DISCOVERED"
    fi
fi

if [ -z "$TARGET_EXE" ] || [ ! -f "$TARGET_EXE" ]; then
    osascript -e 'on run argv' -e 'display alert "Executable Missing" message ("Could not find executable: " & (item 1 of argv) & "\nSearched in payload, prefix, and AppData.") as critical' -e 'end run' "$EXE_REL"
    exit 1
fi

# Set working directory to executable folder so assets load relatively
cd "$(dirname "$TARGET_EXE")" || exit 1

# Resolve symlinked Wine binary so runtime libraries and wineserver are discovered accurately
REAL_WINE_BIN="$(cd "$(dirname "$WINE_BIN")" 2>/dev/null && pwd)/$(basename "$WINE_BIN")"
while [ -L "$REAL_WINE_BIN" ]; do
    LINK_TARGET="$(readlink "$REAL_WINE_BIN")"
    case "$LINK_TARGET" in
        /*) REAL_WINE_BIN="$LINK_TARGET" ;;
        *) REAL_WINE_BIN="$(dirname "$REAL_WINE_BIN")/$LINK_TARGET" ;;
    esac
done
WINE_BIN_DIR="$(cd -P "$(dirname "$REAL_WINE_BIN")" 2>/dev/null && pwd)"
WINE_ROOT="$(cd -P "$WINE_BIN_DIR/.." 2>/dev/null && pwd)"

WINESERVER_BIN="$WINE_BIN_DIR/wineserver"
if [ ! -x "$WINESERVER_BIN" ]; then
    WINESERVER_BIN="$(command -v wineserver 2>/dev/null || echo "")"
fi
if [ -n "$WINESERVER_BIN" ] && [ -x "$WINESERVER_BIN" ]; then
    export WINESERVER="$WINESERVER_BIN"
fi

# Configure Dock & Menu Bar identity shim so main and child Wine windows share one Dock icon and app name
EXEC_WINE_BIN="$WINE_BIN"
SHIM_DYLIB="$CONTENTS_DIR/Frameworks/libswifter_dock_shim.dylib"
ICON_ICNS="$RESOURCES_DIR/AppIcon.icns"

export SWIFTER_APP_NAME="$APP_NAME"
export SWIFTER_BUNDLE_ID="com.swifter.app.$APP_SLUG"
export SWIFTER_APP_PATH="$(cd "$CONTENTS_DIR/.." 2>/dev/null && pwd)"
if [ -f "$ICON_ICNS" ]; then
    export SWIFTER_ICON_PATH="$ICON_ICNS"
fi

# Mirror minimal UNIX runtime into $WINEPREFIX/.swifter_wine_rt (outside the .app bundle so macOS bundle signature & TCC grants stay intact)
if [ -f "$SHIM_DYLIB" ] && [ -w "$WINEPREFIX" ] && [ -d "$WINE_ROOT/lib/wine/x86_64-unix" ]; then
    RT_DIR="$WINEPREFIX/.swifter_wine_rt"
    UNIX_WINE_BIN="$WINE_ROOT/lib/wine/x86_64-unix/wine"
    [ ! -x "$UNIX_WINE_BIN" ] && [ -x "$WINE_ROOT/lib/wine/x86_64-unix/wine64" ] && UNIX_WINE_BIN="$WINE_ROOT/lib/wine/x86_64-unix/wine64"
    NAMED_WINE_BIN="$RT_DIR/lib/wine/x86_64-unix/$APP_NAME"
    STAMP_VAL="$REAL_WINE_BIN|$APP_NAME|$APP_SLUG"
    NEEDS_RT_REBUILD=0
    if [ ! -x "$RT_DIR/bin/wine" ] || [ ! -x "$NAMED_WINE_BIN" ] || [ ! -f "$RT_DIR/.swifter_stamp" ]; then
        NEEDS_RT_REBUILD=1
    elif [ "$(cat "$RT_DIR/.swifter_stamp" 2>/dev/null || echo "")" != "$STAMP_VAL" ]; then
        NEEDS_RT_REBUILD=1
    fi

    if [ "$NEEDS_RT_REBUILD" -eq 1 ]; then
        NEEDS_RESIGN_SO=0
        if codesign -dv "$REAL_WINE_BIN" 2>&1 | grep -qE "flags=.*(runtime|restrict|library-validation)"; then
            NEEDS_RESIGN_SO=1
        elif [ -f "$UNIX_WINE_BIN" ] && codesign -dv "$UNIX_WINE_BIN" 2>&1 | grep -qE "flags=.*(runtime|restrict|library-validation)"; then
            NEEDS_RESIGN_SO=1
        fi

        rm -rf "$RT_DIR" 2>/dev/null || true
        mkdir -p "$RT_DIR/bin" "$RT_DIR/lib/wine/x86_64-unix"
        for l in "$WINE_ROOT/lib/"*; do
            bl="$(basename "$l")"
            [ "$bl" != "wine" ] && ln -sf "$l" "$RT_DIR/lib/$bl"
        done
        for d in "$WINE_ROOT/lib/wine/"*; do
            bd="$(basename "$d")"
            [ "$bd" != "x86_64-unix" ] && ln -sf "$d" "$RT_DIR/lib/wine/$bd"
        done
        for f in "$WINE_ROOT/lib/wine/x86_64-unix/"*; do
            bf="$(basename "$f")"
            case "$bf" in
                wine|wine64|*.so)
                    cp -fL "$f" "$RT_DIR/lib/wine/x86_64-unix/$bf"
                    if [ "$NEEDS_RESIGN_SO" -eq 1 ]; then
                        codesign --force --sign - "$RT_DIR/lib/wine/x86_64-unix/$bf" 2>/dev/null || true
                    fi
                    ;;
                *) ln -sf "$f" "$RT_DIR/lib/wine/x86_64-unix/$bf" ;;
            esac
        done
        cp -fL "$REAL_WINE_BIN" "$RT_DIR/bin/wine"
        xattr -d com.apple.quarantine "$RT_DIR/bin/wine" 2>/dev/null || true
        if [ "$NEEDS_RESIGN_SO" -eq 1 ]; then
            codesign --force --sign - "$RT_DIR/bin/wine" 2>/dev/null || true
        fi
        [ -n "$WINESERVER_BIN" ] && ln -sf "$WINESERVER_BIN" "$RT_DIR/bin/wineserver"
        [ -d "$WINE_ROOT/share" ] && ln -sf "$WINE_ROOT/share" "$RT_DIR/share"

        if [ -f "$UNIX_WINE_BIN" ]; then
            if ! /usr/bin/perl -e '
                use strict; use warnings;
                my ($src, $dst, $name, $bid) = @ARGV;
                open my $in, "<:raw", $src or exit 1;
                local $/; my $buf = <$in>; close $in;
                my $start = index($buf, "<?xml version=");
                my $end_tag = "</plist>";
                my $end = $start >= 0 ? index($buf, $end_tag, $start) : -1;
                exit 1 if $start < 0 || $end < 0;
                $end += length($end_tag);
                my $slot = $end - $start;
                sub esc { my $s = shift; $s =~ s/&/&amp;/g; $s =~ s/</&lt;/g; $s =~ s/>/&gt;/g; return $s; }
                my $ename = esc($name); my $ebid = esc($bid);
                my $xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\"><plist version=\"1.0\"><dict><key>CFBundleDevelopmentRegion</key><string>English</string><key>CFBundleExecutable</key><string>$ename</string><key>CFBundleIdentifier</key><string>$ebid</string><key>CFBundleInfoDictionaryVersion</key><string>6.0</string><key>CFBundleName</key><string>$ename</string><key>CFBundleDisplayName</key><string>$ename</string><key>CFBundlePackageType</key><string>APPL</string><key>NSPrincipalClass</key><string>WineApplication</string><key>LSUIElement</key><string>1</string></dict></plist>";
                exit 1 if length($xml) > $slot;
                $xml .= " " x ($slot - length($xml));
                substr($buf, $start, $slot, $xml);
                open my $out, ">:raw", $dst or exit 1;
                print $out $buf; close $out;
            ' "$UNIX_WINE_BIN" "$NAMED_WINE_BIN" "$APP_NAME" "$SWIFTER_BUNDLE_ID" 2>/dev/null; then
                cp -fL "$UNIX_WINE_BIN" "$NAMED_WINE_BIN" 2>/dev/null || true
            fi
            chmod 755 "$NAMED_WINE_BIN" 2>/dev/null || true
            xattr -d com.apple.quarantine "$NAMED_WINE_BIN" 2>/dev/null || true
            codesign --force --sign - "$NAMED_WINE_BIN" 2>/dev/null || true
        fi
        printf '%s' "$STAMP_VAL" > "$RT_DIR/.swifter_stamp"
    fi

    if [ -x "$RT_DIR/bin/wine" ]; then
        EXEC_WINE_BIN="$RT_DIR/bin/wine"
    fi
    if [ -x "$NAMED_WINE_BIN" ]; then
        export SWIFTER_CUSTOM_WINE_BIN="$NAMED_WINE_BIN"
    fi
fi

# Setup session logging in micro-prefix
LOG_FILE="$WINEPREFIX/last_run.log"
{
    echo "=== Swifter Launch Session: $(date) ==="
    echo "App: $APP_NAME ($APP_SLUG)"
    echo "Executable: $TARGET_EXE"
    echo "Backend: $BACKEND"
    echo "Wine: $EXEC_WINE_BIN"
    if [ -n "$LAUNCH_ARGS" ]; then
        echo "Launch Arguments: $LAUNCH_ARGS"
    fi
    echo "========================================="
} > "$LOG_FILE"

# Bootstrap fresh/incomplete prefix synchronously before starting target executable to prevent first-launch races
if [ ! -f "$WINEPREFIX/.update-timestamp" ] || [ ! -f "$WINEPREFIX/user.reg" ]; then
    echo "Initializing Wine prefix before launch..." >> "$LOG_FILE"
    WINEDLLOVERRIDES="mscoree=d;mshtml=d" WINEDEBUG="-all" "$EXEC_WINE_BIN" wineboot -u >> "$LOG_FILE" 2>&1 || true
fi

# Synchronize Wine prefix LogPixels registry with configured DPI after prefix initialization
if [ -f "$WINEPREFIX/user.reg" ] && [ -n "$DPI" ]; then
    HEX_DPI=$(printf "%08x" "$DPI")
    if ! grep -q "LogPixels\"=dword:$HEX_DPI" "$WINEPREFIX/user.reg" 2>/dev/null; then
        sed -i '' -e "s/\"LogPixels\"=dword:[0-9a-fA-F]*/\"LogPixels\"=dword:$HEX_DPI/g" "$WINEPREFIX/user.reg" 2>/dev/null || true
    fi
fi

# Inject Cocoa Dock shim right before starting target executable (inherited by spawned child .exe processes)
if [ -f "$SHIM_DYLIB" ]; then
    export DYLD_INSERT_LIBRARIES="$SHIM_DYLIB${DYLD_INSERT_LIBRARIES:+:$DYLD_INSERT_LIBRARIES}"
fi

# Replace shell process in-place with Wine so LaunchServices tracks the running app cleanly
exec >> "$LOG_FILE" 2>&1
if [ ${#LAUNCH_ARGS_ARR[@]} -gt 0 ]; then
    exec "$EXEC_WINE_BIN" "$TARGET_EXE" "${LAUNCH_ARGS_ARR[@]}" "$@"
else
    exec "$EXEC_WINE_BIN" "$TARGET_EXE" "$@"
fi
"#);
    script
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::process::Command;

    #[test]
    fn test_shell_single_quote_and_args_splitting() {
        assert_eq!(shell_single_quote("it's $(evil)"), "'it'\\''s $(evil)'");
        assert_eq!(
            split_shell_args(r#"-windowed --title "Mount & Blade" --opt='a,b'"#),
            vec!["-windowed", "--title", "Mount & Blade", "--opt=a,b"]
        );
        assert!(is_valid_env_key("DXVK_HUD"));
        assert!(!is_valid_env_key("BAD;KEY"));
        assert!(!is_valid_env_key("1BAD"));
    }

    #[test]
    fn test_launcher_script_escapes_special_chars_and_passes_bash_syntax() {
        let mut custom_env = HashMap::new();
        custom_env.insert("DXVK_HUD".to_string(), "fps,devinfo".to_string());
        custom_env.insert("BAD;INJECT".to_string(), "ignored".to_string());
        custom_env.insert("GAME_LABEL".to_string(), "Bob's $Game".to_string());

        let cfg = SwifterAppConfig {
            app_name: "Assassin's & $(Test)".to_string(),
            app_slug: "assassins-test".to_string(),
            target_exe_relative: "Binaries/Win64/Game's.exe".to_string(),
            backend: "DXVK".to_string(),
            enable_msync: true,
            enable_esync: true,
            enable_retina: true,
            dpi: 144,
            launch_args: r#"--mode="1280,720" -novid"#.to_string(),
            custom_env,
        };

        let script = generate_launcher_script(&cfg);
        assert!(script.starts_with("#!/bin/bash\n\n"));
        assert!(!script.contains("\nset -e\n"));
        assert!(script.contains("LAUNCH_ARGS_ARR=('--mode=1280,720' '-novid')"));
        assert!(script.contains("export GAME_LABEL='Bob'\\''s $Game'"));
        assert!(script.contains("DYLD_INSERT_LIBRARIES"));
        assert!(script.contains("libswifter_dock_shim.dylib"));
        assert!(script.contains("wineboot -u"));
        assert!(!script.contains("\"$WINESERVER_BIN\" -w"));
        assert!(script.contains("exec \"$EXEC_WINE_BIN\" \"$TARGET_EXE\""));
        assert!(!script.contains("BAD;INJECT"));
        assert!(!script.contains("cut -d'\"'"));

        let temp_script = std::env::temp_dir().join("swifter_launcher_escape_test.sh");
        std::fs::write(&temp_script, &script).unwrap();
        let syntax = Command::new("bash").arg("-n").arg(&temp_script).output().unwrap();
        let _ = std::fs::remove_file(&temp_script);
        assert!(
            syntax.status.success(),
            "Launcher bash -n failed: {}",
            String::from_utf8_lossy(&syntax.stderr)
        );
    }

    #[test]
    fn test_install_bundle_runtime_files_writes_shim_and_lsui_element() {
        let temp_bundle = std::env::temp_dir().join("swifter_test_runtime_files.app");
        let _ = fs::remove_dir_all(&temp_bundle);
        fs::create_dir_all(temp_bundle.join("Contents/MacOS")).unwrap();
        fs::write(temp_bundle.join("Contents/MacOS/swifter-wine"), b"old").unwrap();
        fs::write(
            temp_bundle.join("Contents/Info.plist"),
            "<plist><dict>\n    <key>CFBundleName</key>\n    <string>Demo</string>\n</dict></plist>\n",
        )
        .unwrap();

        let cfg = SwifterAppConfig {
            app_name: "Demo".to_string(),
            app_slug: "demo".to_string(),
            target_exe_relative: "game.exe".to_string(),
            backend: "DXVK".to_string(),
            enable_msync: true,
            enable_esync: true,
            enable_retina: true,
            dpi: 144,
            launch_args: String::new(),
            custom_env: HashMap::new(),
        };

        install_bundle_runtime_files(&temp_bundle, &cfg).unwrap();
        assert!(!temp_bundle.join("Contents/MacOS/swifter-wine").exists());
        assert!(temp_bundle.join("Contents/MacOS/launcher").exists());
        #[cfg(target_os = "macos")]
        {
            assert!(temp_bundle.join("Contents/Resources/launch.sh").exists());
            assert!(temp_bundle.join("Contents/Frameworks/libswifter_dock_shim.dylib").exists());
        }
        let plist = fs::read_to_string(temp_bundle.join("Contents/Info.plist")).unwrap();
        assert!(plist.contains("<key>LSUIElement</key>"));
        assert!(plist.contains("<key>NSDocumentsFolderUsageDescription</key>"));

        let _ = fs::remove_dir_all(&temp_bundle);
    }
}
