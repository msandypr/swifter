use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use slugify::slugify;

use super::launcher_shim::{self, SwifterAppConfig};
use super::prefix_mgr;
use crate::analyzer::icon_extract;

pub struct BuildAppOptions {
    pub game_folder_path: PathBuf,
    pub target_exe_relative: String,
    pub app_name: String,
    pub backend_choice: String,
    pub enable_msync: bool,
    pub enable_esync: bool,
    pub enable_retina: bool,
    pub dpi: Option<u32>,
    pub launch_args: Option<String>,
    pub custom_env: Option<std::collections::HashMap<String, String>>,
    pub copy_files_instead_of_symlink: bool,
    pub output_dir: Option<PathBuf>,
    pub cached_icns_path: Option<PathBuf>,
}

/// Produces the canonical prefix/bundle slug from an application display name.
pub fn slugify_app_name(app_name: &str) -> String {
    let s = slugify(app_name.trim(), "", "-", None);
    if s.is_empty() {
        "app".to_string()
    } else {
        s
    }
}

fn sanitize_bundle_app_name(raw_name: &str) -> Result<String, String> {
    let trimmed = raw_name.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." || trimmed.contains("..") {
        return Err("Invalid application name".into());
    }
    let cleaned: String = trimmed
        .chars()
        .map(|c| if c == '/' || c == '\\' || c == '\0' { '-' } else { c })
        .collect::<String>()
        .trim()
        .to_string();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." || cleaned.contains("..") {
        return Err("Invalid application name".into());
    }
    Ok(cleaned)
}

fn is_shared_user_dir(dir: &Path) -> bool {
    let mut shared = Vec::new();
    if let Some(home) = dirs::home_dir() {
        shared.push(home.clone());
    }
    if let Some(dl) = dirs::download_dir() {
        shared.push(dl);
    }
    if let Some(dk) = dirs::desktop_dir() {
        shared.push(dk);
    }
    if let Some(doc) = dirs::document_dir() {
        shared.push(doc);
    }
    let canon_dir = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    shared
        .into_iter()
        .any(|s| fs::canonicalize(&s).unwrap_or(s) == canon_dir)
}

/// Assembles a native macOS .app bundle
pub fn build_application_bundle(options: BuildAppOptions) -> Result<PathBuf, String> {
    if !options.game_folder_path.exists() {
        return Err(format!(
            "Game folder does not exist: {}",
            options.game_folder_path.display()
        ));
    }

    let clean_app_name = sanitize_bundle_app_name(&options.app_name)?;
    let app_slug = slugify_app_name(&clean_app_name);
    let app_bundle_name = format!("{}.app", clean_app_name);

    // Determine target output directory
    let output_parent = match options.output_dir {
        Some(dir) => dir,
        None => get_default_applications_dir()?,
    };

    let bundle_path = output_parent.join(&app_bundle_name);
    if bundle_path.parent() != Some(output_parent.as_path()) {
        return Err("Invalid application bundle path".into());
    }

    // If an existing bundle with the same name exists, remove it cleanly before rebuilding
    if bundle_path.exists() {
        fs::remove_dir_all(&bundle_path).map_err(|e| {
            format!(
                "Failed to remove existing application bundle at {}: {}",
                bundle_path.display(),
                e
            )
        })?;
    }

    let contents_dir = bundle_path.join("Contents");
    let macos_dir = contents_dir.join("MacOS");
    let resources_dir = contents_dir.join("Resources");

    fs::create_dir_all(&macos_dir)
        .map_err(|e| format!("Failed to create bundle MacOS directory: {}", e))?;
    fs::create_dir_all(&resources_dir)
        .map_err(|e| format!("Failed to create bundle Resources directory: {}", e))?;

    // 1. Create Info.plist
    let info_plist = generate_info_plist(&app_slug, &clean_app_name);
    fs::write(contents_dir.join("Info.plist"), info_plist)
        .map_err(|e| format!("Failed to write Info.plist: {}", e))?;

    // 2. Create PkgInfo
    fs::write(contents_dir.join("PkgInfo"), "APPL????")
        .map_err(|e| format!("Failed to write PkgInfo: {}", e))?;

    // 3. Create swifter.config.json
    let config = SwifterAppConfig {
        app_name: clean_app_name.to_string(),
        app_slug: app_slug.clone(),
        target_exe_relative: options.target_exe_relative.clone(),
        backend: options.backend_choice.clone(),
        enable_msync: options.enable_msync,
        enable_esync: options.enable_esync,
        enable_retina: options.enable_retina,
        dpi: options.dpi.unwrap_or(144),
        launch_args: options.launch_args.unwrap_or_default(),
        custom_env: options.custom_env.unwrap_or_default(),
    };

    let config_json = serde_json::to_string_pretty(&config)
        .map_err(|e| format!("Failed to serialize swifter config: {}", e))?;
    fs::write(resources_dir.join("swifter.config.json"), config_json)
        .map_err(|e| format!("Failed to write swifter.config.json: {}", e))?;

    // 4. Install launcher executable, Dock identity shim dylib, and Info.plist flags
    launcher_shim::install_bundle_runtime_files(&bundle_path, &config)?;

    // 5. Place AppIcon.icns & AppIcon.png
    let target_icns = resources_dir.join("AppIcon.icns");
    let target_png = resources_dir.join("AppIcon.png");
    let mut icon_copied = false;

    if let Some(cached_icns) = &options.cached_icns_path {
        if cached_icns.exists() {
            if fs::copy(cached_icns, &target_icns).is_ok() {
                icon_copied = true;
                let cached_png = cached_icns.with_extension("png");
                if cached_png.exists() {
                    let _ = fs::copy(&cached_png, &target_png);
                }
            }
        }
    }
    if !icon_copied {
        let prefix_dir = prefix_mgr::get_prefix_dir(&app_slug);
        let shared_runtime = prefix_mgr::get_shared_runtime_dir();

        let mut possible_exes = Vec::new();
        possible_exes.push(options.game_folder_path.join(&options.target_exe_relative));
        possible_exes.push(prefix_dir.join(&options.target_exe_relative));
        possible_exes.push(prefix_dir.join("drive_c").join(&options.target_exe_relative));
        possible_exes.push(shared_runtime.join(&options.target_exe_relative));
        possible_exes.push(shared_runtime.join("drive_c").join(&options.target_exe_relative));

        if let Some(stripped) = options.target_exe_relative.strip_prefix("drive_c/") {
            possible_exes.push(prefix_dir.join("drive_c").join(stripped));
            possible_exes.push(shared_runtime.join("drive_c").join(stripped));
        }

        // Also check any .exe directly in game_folder_path
        if let Ok(entries) = fs::read_dir(&options.game_folder_path) {
            for entry in entries.filter_map(|e| e.ok()) {
                if entry.path().extension().and_then(|s| s.to_str()).map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false) {
                    possible_exes.push(entry.path());
                }
            }
        }

        for exe in possible_exes {
            if exe.exists() {
                if let Ok(icns) = icon_extract::extract_and_generate_icns(&exe) {
                    if icns.exists() {
                        if fs::copy(&icns, &target_icns).is_ok() {
                            icon_copied = true;
                            let png = icns.with_extension("png");
                            if png.exists() {
                                let _ = fs::copy(&png, &target_png);
                            }
                            break;
                        }
                    }
                }
            }
        }
    }

    if !icon_copied {
        // Generate stylized fallback icon (never a blank image)
        let fallback_img = icon_extract::generate_fallback_game_icon();
        let temp_fallback = std::env::temp_dir().join(format!("{}_fallback.icns", app_slug));
        if icon_extract::pack_image_to_icns(&fallback_img, &temp_fallback).is_ok() {
            let _ = fs::copy(&temp_fallback, &target_icns);
            let _ = fs::remove_file(&temp_fallback);
        }
        let _ = fallback_img
            .resize_exact(256, 256, image::imageops::FilterType::Lanczos3)
            .save(&target_png);
    }
    // 6. Connect game payload (skip for prefix-installed drive_c apps; isolate single-exe drops in shared dirs)
    let payload_path = resources_dir.join("game_payload");
    if !options.target_exe_relative.starts_with("drive_c/") {
        if is_shared_user_dir(&options.game_folder_path) {
            let src_exe = options.game_folder_path.join(&options.target_exe_relative);
            if src_exe.is_file() {
                let dst_exe = payload_path.join(&options.target_exe_relative);
                if let Some(parent) = dst_exe.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("Failed to create payload dir: {}", e))?;
                }
                fs::copy(&src_exe, &dst_exe)
                    .map_err(|e| format!("Failed to copy target executable: {}", e))?;
            }
        } else if options.copy_files_instead_of_symlink {
            copy_dir_recursive(&options.game_folder_path, &payload_path)
                .map_err(|e| format!("Failed to copy game payload: {}", e))?;
        } else {
            symlink(&options.game_folder_path, &payload_path)
                .map_err(|e| format!("Failed to symlink game payload: {}", e))?;
        }
    }

    // 7. Ensure isolated micro-prefix is provisioned and apply DPI settings
    let prefix_dir = prefix_mgr::ensure_micro_prefix(&app_slug)?;
    let _ = prefix_mgr::apply_dpi_and_retina_settings(&prefix_dir, config.dpi, config.enable_retina);

    // 8. Strip macOS Gatekeeper quarantine attribute so .app opens without developer block
    let _ = std::process::Command::new("/usr/bin/xattr")
        .arg("-dr")
        .arg("com.apple.quarantine")
        .arg(&bundle_path)
        .output();

    Ok(bundle_path)
}
fn get_default_applications_dir() -> Result<PathBuf, String> {
    let main_apps = PathBuf::from("/Applications");
    // Check if /Applications is writable
    if let Ok(metadata) = fs::metadata(&main_apps) {
        if !metadata.permissions().readonly() {
            let test_file = main_apps.join(".swifter_write_test");
            if fs::write(&test_file, b"").is_ok() {
                let _ = fs::remove_file(&test_file);
                return Ok(main_apps);
            }
        }
    }

    // Fallback to ~/Applications
    let user_apps = dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("Applications");
    fs::create_dir_all(&user_apps)
        .map_err(|e| format!("Failed to create ~/Applications: {}", e))?;
    Ok(user_apps)
}

fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn generate_info_plist(app_slug: &str, app_name: &str) -> String {
    let safe_slug = escape_xml(app_slug);
    let safe_name = escape_xml(app_name);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key>
    <string>launcher</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>com.swifter.app.{}</string>
    <key>CFBundleName</key>
    <string>{}</string>
    <key>CFBundleDisplayName</key>
    <string>{}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>1.0.0</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSDocumentsFolderUsageDescription</key>
    <string>Swifter needs access to your Documents folder to run packaged application files.</string>
    <key>NSDesktopFolderUsageDescription</key>
    <string>Swifter needs access to your Desktop folder to run packaged application files.</string>
    <key>NSDownloadsFolderUsageDescription</key>
    <string>Swifter needs access to your Downloads folder to run packaged application files.</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
"#,
        safe_slug, safe_name, safe_name
    )
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), std::io::Error> {
    fs::create_dir_all(dst)?;
    for entry in walkdir::WalkDir::new(src).min_depth(1) {
        let entry = entry?;
        let rel_path = entry.path().strip_prefix(src).map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::Other, e)
        })?;
        let target_path = dst.join(rel_path);

        if entry.file_type().is_dir() {
            fs::create_dir_all(&target_path)?;
        } else if entry.file_type().is_symlink() {
            if let Ok(link_target) = fs::read_link(entry.path()) {
                let _ = symlink(link_target, &target_path);
            }
        } else {
            fs::copy(entry.path(), &target_path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn test_info_plist_generation() {
        let plist = generate_info_plist("my-cool-game", "My Cool Game");
        assert!(plist.contains("<string>com.swifter.app.my-cool-game</string>"));
        assert!(plist.contains("<string>My Cool Game</string>"));
        assert!(plist.contains("<string>launcher</string>"));
        assert!(plist.contains("<string>AppIcon</string>"));
        assert!(plist.contains("<key>NSHighResolutionCapable</key>"));
        assert!(plist.contains("<key>LSUIElement</key>"));
        assert!(plist.contains("<key>NSDocumentsFolderUsageDescription</key>"));

        let escaped = generate_info_plist("mount-blade", "Mount & Blade <Warband>");
        assert!(escaped.contains("<string>Mount &amp; Blade &lt;Warband&gt;</string>"));
        assert!(!escaped.contains("Mount & Blade"));
    }

    #[test]
    fn test_bundle_assembly_mock() {
        let temp_dir = std::env::temp_dir().join("swifter_test_bundle_root");
        let _ = fs::remove_dir_all(&temp_dir);
        let game_folder = temp_dir.join("MockGame");
        fs::create_dir_all(&game_folder).unwrap();
        fs::write(game_folder.join("game.exe"), b"MOCK_EXE_DATA").unwrap();

        let out_dir = temp_dir.join("OutputApps");
        fs::create_dir_all(&out_dir).unwrap();

        let options = BuildAppOptions {
            game_folder_path: game_folder,
            target_exe_relative: "game.exe".to_string(),
            app_name: "Mock Indie Game".to_string(),
            backend_choice: "DXVK".to_string(),
            enable_msync: true,
            enable_esync: true,
            enable_retina: false,
            dpi: Some(96),
            launch_args: Some("-windowed".to_string()),
            custom_env: None,
            copy_files_instead_of_symlink: false,
            output_dir: Some(out_dir.clone()),
            cached_icns_path: None,
        };

        let bundle_res = build_application_bundle(options);
        assert!(bundle_res.is_ok(), "Bundle build failed: {:?}", bundle_res);
        let bundle = bundle_res.unwrap();
        assert!(bundle.exists());
        assert!(bundle.join("Contents/Info.plist").exists());
        assert!(bundle.join("Contents/PkgInfo").exists());
        assert!(bundle.join("Contents/Resources/swifter.config.json").exists());
        assert!(bundle.join("Contents/Resources/game_payload").exists());

        let launcher = bundle.join("Contents/MacOS/launcher");
        assert!(launcher.exists());
        let perm = fs::metadata(&launcher).unwrap().permissions();
        assert_eq!(perm.mode() & 0o111, 0o111, "Launcher must be executable");
        #[cfg(target_os = "macos")]
        assert!(bundle.join("Contents/Frameworks/libswifter_dock_shim.dylib").exists());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_bundle_sanitizes_name_and_skips_payload_for_drive_c() {
        let temp_dir = std::env::temp_dir().join("swifter_test_sanitize_and_drive_c");
        let _ = fs::remove_dir_all(&temp_dir);
        let game_folder = temp_dir.join("InstallerDir");
        let out_dir = temp_dir.join("OutputApps");
        fs::create_dir_all(&game_folder).unwrap();
        fs::create_dir_all(&out_dir).unwrap();
        fs::write(game_folder.join("unrelated.zip"), b"BIG").unwrap();

        let bad_options = BuildAppOptions {
            game_folder_path: game_folder.clone(),
            target_exe_relative: "drive_c/Games/App/app.exe".to_string(),
            app_name: "../Escape".to_string(),
            backend_choice: "DXVK".to_string(),
            enable_msync: true,
            enable_esync: true,
            enable_retina: true,
            dpi: Some(144),
            launch_args: None,
            custom_env: None,
            copy_files_instead_of_symlink: true,
            output_dir: Some(out_dir.clone()),
            cached_icns_path: None,
        };
        assert!(build_application_bundle(bad_options).is_err());

        let slash_options = BuildAppOptions {
            game_folder_path: game_folder,
            target_exe_relative: "drive_c/Games/App/app.exe".to_string(),
            app_name: "Mount/Blade".to_string(),
            backend_choice: "DXVK".to_string(),
            enable_msync: true,
            enable_esync: true,
            enable_retina: true,
            dpi: Some(144),
            launch_args: None,
            custom_env: None,
            copy_files_instead_of_symlink: true,
            output_dir: Some(out_dir.clone()),
            cached_icns_path: None,
        };
        let bundle = build_application_bundle(slash_options).unwrap();
        assert_eq!(bundle.file_name().unwrap(), "Mount-Blade.app");
        assert!(!bundle.join("Contents/Resources/game_payload").exists());

        let _ = fs::remove_dir_all(prefix_mgr::get_prefix_dir("mount-blade"));
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
