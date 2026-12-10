use std::path::{Path, PathBuf};
use std::process::Command;
use serde::{Deserialize, Serialize};
use tauri::Emitter;
use swifter_core::analyzer::{inspect_target_path, SwifterInspection};
use swifter_core::engine::bundle_builder::{self, BuildAppOptions};
use swifter_core::engine::launcher_shim;
use swifter_core::engine::prefix_mgr;
use swifter_core::engine::runtime_downloader::{
    self, DEFAULT_SWIFTER_USER_AGENT, DownloadProgress, DXVK_SPEC, VCREDIST_SPEC, WINEMETALGL_SPEC,
    WINE_RUNTIME_SPEC,
};
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct InstalledAppInfo {
    pub name: String,
    pub slug: String,
    pub bundle_path: String,
    pub backend: String,
    pub target_exe: String,
    pub launch_args: String,
    pub custom_env: std::collections::HashMap<String, String>,
    pub enable_retina: bool,
    pub dpi: u32,
    pub icon_path: Option<String>,
    pub icon_data_url: Option<String>,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RuntimeStatus {
    pub is_installed: bool,
    pub runtime_name: Option<String>,
    pub runtime_path: Option<String>,
    pub provider_upstream: Option<String>,
    pub has_dxvk: bool,
    pub has_d3dmetal: bool,
    pub has_winemetalgl: bool,
    pub has_vcredist: bool,
    pub has_core_fonts: bool,
}

/// 2. Assembles the native macOS .app bundle
#[tauri::command]
pub async fn pack_to_app(
    game_folder_path: String,
    target_exe_name: String,
    app_name: String,
    backend_choice: String,
    enable_msync: bool,
    copy_files_instead_of_symlink: bool,
    launch_args: Option<String>,
    custom_env: Option<std::collections::HashMap<String, String>>,
    enable_retina: Option<bool>,
    dpi: Option<u32>,
    cached_icns_path: Option<String>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let folder = PathBuf::from(&game_folder_path);

        // Calculate relative path of target exe from game_folder_path
        let target_exe = if Path::new(&target_exe_name).is_absolute() {
            let p = PathBuf::from(&target_exe_name);
            p.strip_prefix(&folder)
                .map(|rel| rel.to_string_lossy().to_string())
                .unwrap_or(target_exe_name)
        } else {
            target_exe_name
        };

        let options = BuildAppOptions {
            game_folder_path: folder,
            target_exe_relative: target_exe,
            app_name,
            backend_choice,
            enable_msync,
            enable_esync: true,
            enable_retina: enable_retina.unwrap_or(true),
            dpi,
            launch_args,
            custom_env,
            copy_files_instead_of_symlink,
            output_dir: None,
            cached_icns_path: cached_icns_path.filter(|p| !p.is_empty()).map(PathBuf::from),
        };

        let bundle_path = bundle_builder::build_application_bundle(options)?;
        Ok(bundle_path.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Task execution error: {}", e))?
}

/// Finds the Wine binary across Swifter internal, Whisky, Homebrew, CrossOver, and PATH
pub fn resolve_wine_binary() -> Result<String, String> {
    // 1. Swifter internal runtime
    let swifter_bin_dir = prefix_mgr::get_swifter_support_dir().join("runtimes/wine/bin");
    if swifter_bin_dir.join("wine64").exists() {
        return Ok(swifter_bin_dir.join("wine64").to_string_lossy().to_string());
    }
    if swifter_bin_dir.join("wine").exists() {
        return Ok(swifter_bin_dir.join("wine").to_string_lossy().to_string());
    }

    // 2. Whisky runtime
    if let Some(app_support) = dirs::data_dir() {
        for whisky_sub in &["com.isaacmarovitz.Whisky/Libraries/Wine/bin", "Whisky/Libraries/Wine/bin"] {
            let p = app_support.join(whisky_sub);
            if p.join("wine64").exists() {
                return Ok(p.join("wine64").to_string_lossy().to_string());
            }
            if p.join("wine").exists() {
                return Ok(p.join("wine").to_string_lossy().to_string());
            }
        }
    }

    // 3. Homebrew Wine
    for brew_path in &["/opt/homebrew/bin/wine64", "/opt/homebrew/bin/wine", "/usr/local/bin/wine64", "/usr/local/bin/wine"] {
        if Path::new(brew_path).exists() {
            return Ok(brew_path.to_string());
        }
    }

    // 4. CrossOver
    let crossover_wine = Path::new("/Applications/CrossOver.app/Contents/SharedSupport/CrossOver/bin/wine64");
    if crossover_wine.exists() {
        return Ok(crossover_wine.to_string_lossy().to_string());
    }

    // 5. PATH
    for cmd in &["wine64", "wine"] {
        if let Ok(output) = Command::new("which").arg(cmd).output() {
            if output.status.success() {
                let p = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !p.is_empty() {
                    return Ok(p);
                }
            }
        }
    }

    Err("Wine runtime binary not found. Please install Wine or download it via the Requirements tab.".to_string())
}

/// Accurately checks if Apple D3DMetal (Game Porting Toolkit) translation layer is present.
/// Requires Apple Silicon (aarch64) and the actual libd3dshared or D3DMetal library files.
pub fn is_d3dmetal_available(active_wine_bin: Option<&str>) -> bool {
    if !cfg!(target_arch = "aarch64") {
        return false;
    }

    // 1. Check relative to active Wine binary directory
    if let Some(bin_str) = active_wine_bin {
        let bin_path = Path::new(bin_str);
        if let Some(wine_dir) = bin_path.parent().and_then(|p| p.parent()) {
            let candidates = [
                wine_dir.join("lib/wine/x86_64-unix/libd3dshared.dylib"),
                wine_dir.join("lib/x86_64-unix/libd3dshared.dylib"),
                wine_dir.join("lib/libd3dshared.dylib"),
                wine_dir.join("lib64/libd3dshared.dylib"),
                wine_dir.join("lib64/wine/x86_64-unix/libd3dshared.dylib"),
                wine_dir.join("lib/wine/x86_64-windows/d3d12.dll"),
                wine_dir.join("SharedSupport/CrossOver/lib64/libd3dshared.dylib"),
                wine_dir.join("SharedSupport/CrossOver/lib64/wine/x86_64-unix/libd3dshared.dylib"),
            ];
            if candidates.iter().any(|p| p.exists()) {
                return true;
            }
        }
    }

    // 2. Check Swifter internal Wine directory
    let swifter_wine = prefix_mgr::get_swifter_support_dir().join("runtimes/wine");
    let swifter_candidates = [
        swifter_wine.join("lib/wine/x86_64-unix/libd3dshared.dylib"),
        swifter_wine.join("lib/libd3dshared.dylib"),
        swifter_wine.join("lib64/libd3dshared.dylib"),
        swifter_wine.join("lib/wine/x86_64-windows/d3d12.dll"),
    ];
    if swifter_candidates.iter().any(|p| p.exists()) {
        return true;
    }

    // 3. Check Whisky's Wine runtime directory
    if let Some(app_support) = dirs::data_dir() {
        for whisky_sub in &[
            "com.isaacmarovitz.Whisky/Libraries/Wine",
            "Whisky/Libraries/Wine",
        ] {
            let p = app_support.join(whisky_sub);
            if p.join("lib/wine/x86_64-unix/libd3dshared.dylib").exists()
                || p.join("lib/libd3dshared.dylib").exists()
                || p.join("lib64/libd3dshared.dylib").exists()
            {
                return true;
            }
        }
    }

    // 4. Check CrossOver standard application bundle
    let crossover_candidates = [
        Path::new("/Applications/CrossOver.app/Contents/SharedSupport/CrossOver/lib64/libd3dshared.dylib"),
        Path::new("/Applications/CrossOver.app/Contents/SharedSupport/CrossOver/lib64/wine/x86_64-unix/libd3dshared.dylib"),
    ];
    if crossover_candidates.iter().any(|p| p.exists()) {
        return true;
    }

    // 5. Check Swifter shared prefix system32
    let shared_runtime = prefix_mgr::get_shared_runtime_dir();
    if shared_runtime.join("drive_c/windows/system32/d3d12.dll").exists() {
        return true;
    }

    false
}

/// 1. Inspects a dropped .exe file or game folder
#[tauri::command]
pub async fn inspect_target(dropped_path: String) -> Result<SwifterInspection, String> {
    inspect_target_path(&dropped_path)
}

/// 3. Performs a 3-second dry-run execution using Wine to capture early crash logs
#[tauri::command]
pub async fn dry_run_check(
    exe_path: String,
    backend: String,
    launch_args: Option<String>,
    custom_env: Option<std::collections::HashMap<String, String>>,
    app_name: Option<String>,
) -> Result<Vec<String>, String> {
    let (path, active_prefix) = if exe_path.starts_with("drive_c/") {
        let slug = bundle_builder::slugify_app_name(app_name.as_deref().unwrap_or("app"));
        let app_prefix = prefix_mgr::get_prefix_dir(&slug);
        let candidate = app_prefix.join(&exe_path);
        if candidate.exists() {
            (candidate, app_prefix)
        } else {
            let shared_prefix = prefix_mgr::get_shared_runtime_dir();
            (shared_prefix.join(&exe_path), shared_prefix)
        }
    } else {
        let dry_run_prefix = std::env::temp_dir().join("swifter_dry_run_prefix");
        let _ = std::fs::create_dir_all(&dry_run_prefix);
        (PathBuf::from(&exe_path), dry_run_prefix)
    };

    if !path.exists() {
        return Err(format!("File does not exist: {}", path.display()));
    }

    let parent_dir = path.parent().unwrap_or_else(|| Path::new("."));

    let wine_bin = match resolve_wine_binary() {
        Ok(b) => b,
        Err(e) => return Ok(vec![format!("Wine Error: {}", e)]),
    };

    let mut cmd = Command::new(&wine_bin);
    cmd.arg(&path);

    if let Some(args_str) = &launch_args {
        for arg in launcher_shim::split_shell_args(args_str) {
            cmd.arg(arg);
        }
    }

    cmd.current_dir(parent_dir)
        .env("WINEPREFIX", &active_prefix)
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "+err")
        .env("MESA_LOADER_DRIVER_OVERRIDE", "zink")
        .env("GALLIUM_DRIVER", "zink")
        .env("MESA_GL_VERSION_OVERRIDE", "4.6")
        .env("MESA_GLSL_VERSION_OVERRIDE", "460");

    if let Some(envs) = &custom_env {
        for (k, v) in envs {
            cmd.env(k, v);
        }
    }

    let mut dll_overrides = String::from("opengl32=n,b;");
    if backend == "D3DMetal" {
        cmd.env("WINEMSYNC", "1");
        cmd.env("WINEESYNC", "1");
        dll_overrides.push_str("d3d12=n,b;d3d11=n,b;dxgi=b,n;");
    } else if backend == "DXVK" {
        dll_overrides.push_str("d3d11=n,b;d3d10core=n,b;d3d9=n,b;dxgi=b,n;");
    }
    cmd.env("WINEDLLOVERRIDES", dll_overrides);
    let is_d3dmetal_missing = backend == "D3DMetal" && !is_d3dmetal_available(Some(&wine_bin));
    let wineserver_bin = resolve_wineserver_binary(&wine_bin);
    // Execute with a 3-second timeout via tokio
    let run_task = tokio::task::spawn_blocking(move || {
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => return vec![format!("Failed to spawn Wine: {}. Please verify Wine is installed.", e)],
        };

        // Sleep 3 seconds while letting Wine initialize
        std::thread::sleep(std::time::Duration::from_secs(3));

        // Kill process and any spawned children in the prefix after 3-second dry-run
        let _ = child.kill();
        let output = child.wait_with_output();
        if let Some(ws) = wineserver_bin {
            let _ = Command::new(ws)
                .arg("-k")
                .env("WINEPREFIX", &active_prefix)
                .output();
        }

        let mut lines = Vec::new();
        lines.push("=== Dry-run completed (3 seconds test) ===".to_string());
        if is_d3dmetal_missing {
            lines.push("[WARNING] Apple D3DMetal (libd3dshared.dylib) not found in current Wine runtime. DirectX 11/12 may fail without Whisky or Apple GPTK.".to_string());
        }
        if let Ok(out) = output {
            let stderr_str = String::from_utf8_lossy(&out.stderr);
            for line in stderr_str.lines().take(50) {
                if !line.trim().is_empty() {
                    lines.push(line.to_string());
                }
            }
        }
        lines
    });

    match tokio::time::timeout(std::time::Duration::from_secs(5), run_task).await {
        Ok(Ok(logs)) => Ok(logs),
        _ => Ok(vec!["Dry run completed or timed out cleanly.".to_string()]),
    }
}

/// Opens the shared Virtual Drive C: in Finder
#[tauri::command]
pub async fn open_shared_drive_c() -> Result<(), String> {
    let drive_c = prefix_mgr::get_shared_runtime_dir().join("drive_c");
    let _ = std::fs::create_dir_all(&drive_c);

    Command::new("open")
        .arg(&drive_c)
        .spawn()
        .map_err(|e| format!("Failed to open drive_c in Finder: {}", e))?;

    Ok(())
}

/// Opens the application prefixes and AppData directory in Finder
#[tauri::command]
pub async fn open_prefixes_dir() -> Result<(), String> {
    let prefixes = prefix_mgr::get_swifter_support_dir().join("prefixes");
    let _ = std::fs::create_dir_all(&prefixes);

    Command::new("open")
        .arg(&prefixes)
        .spawn()
        .map_err(|e| format!("Failed to open prefixes in Finder: {}", e))?;

    Ok(())
}
fn extract_icon_data_url(bundle_path: &Path) -> Option<String> {
    let resources = bundle_path.join("Contents/Resources");
    let png_path = resources.join("AppIcon.png");
    if png_path.exists() {
        if let Ok(bytes) = std::fs::read(&png_path) {
            use base64::Engine;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
            return Some(format!("data:image/png;base64,{}", b64));
        }
    }

    let icns_path = resources.join("AppIcon.icns");
    if icns_path.exists() {
        if let Ok(file) = std::fs::File::open(&icns_path) {
            if let Ok(family) = icns::IconFamily::read(file) {
                for icon_type in &[
                    icns::IconType::RGBA32_128x128,
                    icns::IconType::RGBA32_256x256,
                    icns::IconType::RGBA32_64x64,
                    icns::IconType::RGBA32_32x32,
                    icns::IconType::RGB24_128x128,
                ] {
                    if let Ok(img) = family.get_icon_with_type(*icon_type) {
                        let mut png_buf = Vec::new();
                        if img.write_png(&mut png_buf).is_ok() {
                            use base64::Engine;
                            let b64 = base64::engine::general_purpose::STANDARD.encode(&png_buf);
                            return Some(format!("data:image/png;base64,{}", b64));
                        }
                    }
                }
            }
        }
    }

    None
}


/// 5. Lists all Swifter-packaged apps in /Applications and ~/Applications
#[tauri::command]
pub async fn list_installed_apps() -> Result<Vec<InstalledAppInfo>, String> {
    tokio::task::spawn_blocking(|| {
        let mut apps = Vec::new();

        let search_roots = [
            PathBuf::from("/Applications"),
            dirs::home_dir().map(|h| h.join("Applications")).unwrap_or_default(),
        ];

        for root in search_roots {
            if !root.exists() {
                continue;
            }

            if let Ok(entries) = std::fs::read_dir(root) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let path = entry.path();
                    if path.extension().and_then(|s| s.to_str()) == Some("app") {
                        let config_path = path.join("Contents/Resources/swifter.config.json");
                        if config_path.exists() {
                            if let Ok(content) = std::fs::read_to_string(&config_path) {
                                if let Ok(cfg) = serde_json::from_str::<serde_json::Value>(&content) {
                                    let name = cfg["app_name"].as_str().unwrap_or("App").to_string();
                                    let slug = cfg["app_slug"].as_str().unwrap_or("app").to_string();
                                    let backend = cfg["backend"].as_str().unwrap_or("DXVK").to_string();
                                    let target_exe = cfg["target_exe_relative"].as_str().unwrap_or("").to_string();
                                    let launch_args = cfg["launch_args"].as_str().unwrap_or("").to_string();
                                    let custom_env = cfg.get("custom_env")
                                        .and_then(|v| serde_json::from_value::<std::collections::HashMap<String, String>>(v.clone()).ok())
                                        .unwrap_or_default();
                                    let enable_retina = cfg.get("enable_retina").and_then(|v| v.as_bool()).unwrap_or(true);
                                    let dpi = cfg.get("dpi").and_then(|v| v.as_u64()).map(|v| v as u32).unwrap_or(144);
                                    let icon = path.join("Contents/Resources/AppIcon.icns");
                                    let icon_path = if icon.exists() {
                                        Some(icon.to_string_lossy().to_string())
                                    } else {
                                        None
                                    };
                                    let icon_data_url = extract_icon_data_url(&path);

                                    apps.push(InstalledAppInfo {
                                        name,
                                        slug,
                                        bundle_path: path.to_string_lossy().to_string(),
                                        backend,
                                        target_exe,
                                        launch_args,
                                        custom_env,
                                        enable_retina,
                                        dpi,
                                        icon_path,
                                        icon_data_url,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(apps)
    })
    .await
    .map_err(|e| format!("Task execution error: {}", e))?
}

fn write_bundle_launcher(
    bundle: &std::path::Path,
    app_cfg: &launcher_shim::SwifterAppConfig,
) -> Result<(), String> {
    launcher_shim::install_bundle_runtime_files(bundle, app_cfg)
}

/// 6. Launches an installed macOS application bundle
#[tauri::command]
pub async fn launch_installed_app(bundle_path: String) -> Result<(), String> {
    let bundle = PathBuf::from(&bundle_path);
    let config_path = bundle.join("Contents/Resources/swifter.config.json");
    if let Ok(content) = std::fs::read_to_string(&config_path) {
        if let Ok(app_cfg) = serde_json::from_str::<launcher_shim::SwifterAppConfig>(&content) {
            let _ = write_bundle_launcher(&bundle, &app_cfg);
        }
    }

    Command::new("open")
        .arg(&bundle_path)
        .spawn()
        .map_err(|e| format!("Failed to launch {}: {}", bundle_path, e))?;

    Ok(())
}

/// 7. Reveals an application bundle in Finder
#[tauri::command]
pub async fn open_in_finder(path: String) -> Result<(), String> {
    Command::new("open")
        .arg("-R")
        .arg(&path)
        .spawn()
        .map_err(|e| format!("Failed to reveal {}: {}", path, e))?;

    Ok(())
}

/// 8. Checks if a Wine translation runtime is installed on the system
#[tauri::command]
pub async fn check_runtime_status() -> Result<RuntimeStatus, String> {
    match resolve_wine_binary() {
        Ok(bin_path) => {
            let (name, upstream) = if bin_path.contains("Swifter") {
                (
                    "WineHQ Devel (Gcenx macOS Package)",
                    "WineHQ & Dean M. (Gcenx) — https://github.com/Gcenx/macOS_Wine_builds (LGPLv2.1+)"
                )
            } else if bin_path.contains("Whisky") {
                (
                    "Whisky Wine Engine (Apple GPTK)",
                    "Whisky App & Apple GPTK — https://github.com/Whisky-App/Whisky (GPLv3)"
                )
            } else if bin_path.contains("homebrew") || bin_path.contains("usr/local") {
                (
                    "Homebrew Wine",
                    "Homebrew Cask wine-stable / WineHQ (LGPLv2.1+)"
                )
            } else if bin_path.contains("CrossOver") {
                (
                    "CrossOver Wine (CodeWeavers)",
                    "CodeWeavers CrossOver (Locally Installed)"
                )
            } else {
                (
                    "System Wine",
                    "Local PATH binary"
                )
            };

            let shared_runtime = prefix_mgr::get_shared_runtime_dir();
            let has_dxvk = shared_runtime.join("drive_c/windows/system32/d3d11.dll").exists()
                || shared_runtime.join("drive_c/windows/system32/dxgi.dll").exists();
            let has_winemetalgl = shared_runtime.join("drive_c/windows/system32/opengl32.dll").exists();
            let has_d3dmetal = is_d3dmetal_available(Some(&bin_path));
            let has_vcredist = shared_runtime.join("drive_c/windows/system32/vcruntime140.dll").exists();
            let has_core_fonts = shared_runtime.join("drive_c/windows/fonts/Arial.ttf").exists()
                || shared_runtime.join("drive_c/windows/fonts/arial.ttf").exists();

            Ok(RuntimeStatus {
                is_installed: true,
                runtime_name: Some(name.to_string()),
                runtime_path: Some(bin_path),
                provider_upstream: Some(upstream.to_string()),
                has_dxvk,
                has_d3dmetal,
                has_winemetalgl,
                has_vcredist,
                has_core_fonts,
            })
        }
        Err(_) => Ok(RuntimeStatus {
            is_installed: false,
            runtime_name: None,
            runtime_path: None,
            provider_upstream: None,
            has_dxvk: false,
            has_d3dmetal: false,
            has_winemetalgl: false,
            has_vcredist: false,
            has_core_fonts: false,
        }),
    }
}

/// 9. Downloads and provisions the official Swifter Wine runtime in background
#[tauri::command]
pub async fn install_swifter_runtime(app: tauri::AppHandle) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let runtimes_dir = prefix_mgr::get_swifter_support_dir().join("runtimes");
        let target_wine_dir = runtimes_dir.join("wine");
        let cache_dir = dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("swifter");

        let _ = std::fs::create_dir_all(&runtimes_dir);
        let _ = std::fs::create_dir_all(&cache_dir);

        let tar_dest = cache_dir.join("wine-devel-osx64.tar.xz");
        let _ = std::fs::remove_file(&tar_dest);

        let (endpoints, dynamic_size) =
            runtime_downloader::resolve_asset_endpoints(&WINE_RUNTIME_SPEC, DEFAULT_SWIFTER_USER_AGENT);
        let total_mb: f64 = dynamic_size as f64 / (1024.0 * 1024.0);

        let app_clone = app.clone();
        if let Err(e) = runtime_downloader::download_file_with_fallback(
            &endpoints,
            &tar_dest,
            dynamic_size,
            DEFAULT_SWIFTER_USER_AGENT,
            move |prog| {
                let _ = app_clone.emit("runtime-download-progress", prog);
            },
        ) {
            emit_runtime_error(&app, total_mb, &e);
            return Err(e);
        }

        // Stage 2: Extracting
        let _ = app.emit("runtime-download-progress", DownloadProgress {
            stage: "extracting".to_string(),
            percent: 100.0,
            downloaded_mb: total_mb,
            total_mb,
            speed_mb: 0.0,
            message: "Extracting portable Wine runtime archive (approx. 15-20s)...".to_string(),
        });

        let stage_dir = cache_dir.join("wine_staging");
        let _ = std::fs::remove_dir_all(&stage_dir);
        let _ = std::fs::create_dir_all(&stage_dir);

        let tar_status = Command::new("/usr/bin/tar")
            .arg("-xf")
            .arg(&tar_dest)
            .arg("-C")
            .arg(&stage_dir)
            .status()
            .map_err(|e| format!("Failed to extract tar archive: {}", e))?;

        if !tar_status.success() {
            let err_msg = "Failed to unpack Wine runtime archive.".to_string();
            emit_runtime_error(&app, total_mb, &err_msg);
            return Err(err_msg);
        }

        // Stage 3: Configuring
        let _ = app.emit("runtime-download-progress", DownloadProgress {
            stage: "configuring".to_string(),
            percent: 100.0,
            downloaded_mb: total_mb,
            total_mb,
            speed_mb: 0.0,
            message: "Configuring permissions and verifying Wine binaries...".to_string(),
        });

        let mut source_wine_dir = None;
        for entry in walkdir::WalkDir::new(&stage_dir).into_iter().filter_map(|e| e.ok()) {
            if entry.file_type().is_dir() {
                let bin = entry.path().join("bin");
                if bin.join("wine64").exists() || bin.join("wine").exists() {
                    source_wine_dir = Some(entry.path().to_path_buf());
                    break;
                }
            }
        }

        let source_dir = source_wine_dir
            .ok_or_else(|| "Could not locate wine binary (bin/wine or bin/wine64) inside extracted archive.".to_string())?;

        let _ = std::fs::remove_dir_all(&target_wine_dir);
        let _ = std::fs::create_dir_all(&target_wine_dir);

        let copy_status = Command::new("/bin/cp")
            .arg("-R")
            .arg(format!("{}/.", source_dir.display()))
            .arg(&target_wine_dir)
            .status()
            .map_err(|e| format!("Failed to copy wine runtime into place: {}", e))?;

        if !copy_status.success() {
            let err_msg = "Failed to move wine runtime into Swifter Application Support folder.".to_string();
            emit_runtime_error(&app, total_mb, &err_msg);
            return Err(err_msg);
        }

        // Set executable permissions and guarantee wine64 symlink if only wine exists
        let target_bin = target_wine_dir.join("bin");
        let wine_bin = target_bin.join("wine");
        let wine64_bin = target_bin.join("wine64");

        use std::os::unix::fs::PermissionsExt;
        if wine_bin.exists() {
            let _ = std::fs::set_permissions(&wine_bin, std::fs::Permissions::from_mode(0o755));
            if !wine64_bin.exists() {
                let _ = std::os::unix::fs::symlink("wine", &wine64_bin);
            }
        }
        if wine64_bin.exists() {
            let _ = std::fs::set_permissions(&wine64_bin, std::fs::Permissions::from_mode(0o755));
        }

        // Strip macOS Gatekeeper quarantine extended attribute from extracted Wine runtime
        let _ = Command::new("/usr/bin/xattr")
            .arg("-dr")
            .arg("com.apple.quarantine")
            .arg(&target_wine_dir)
            .output();

        let _ = std::fs::remove_dir_all(&stage_dir);
        let _ = std::fs::remove_file(&tar_dest);

        // Stage 4 & 5: Install DXVK and WineMetalGL
        provision_dxvk_and_winemetalgl(&app, Some(&target_wine_dir))?;
        // Stage 5: Completed
        let success_msg = format!("Wine runtime, DXVK, and WineMetalGL installed and verified at {}", target_wine_dir.display());
        let _ = app.emit("runtime-download-progress", DownloadProgress {
            stage: "completed".to_string(),
            percent: 100.0,
            downloaded_mb: total_mb,
            total_mb,
            speed_mb: 0.0,
            message: success_msg.clone(),
        });

        Ok(success_msg)
    })
    .await
    .map_err(|e| format!("Task execution error: {}", e))?
}

fn emit_runtime_error(app: &tauri::AppHandle, total_mb: f64, message: &str) {
    let _ = app.emit(
        "runtime-download-progress",
        DownloadProgress {
            stage: "error".to_string(),
            percent: 0.0,
            downloaded_mb: 0.0,
            total_mb,
            speed_mb: 0.0,
            message: message.to_string(),
        },
    );
}

fn find_winemetalgl_module_dir(stage_dir: &Path) -> Option<PathBuf> {
    for entry in walkdir::WalkDir::new(stage_dir)
        .max_depth(4)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_dir() && entry.path().join("x86_64-windows").is_dir() {
            return Some(entry.path().to_path_buf());
        }
    }
    None
}

fn provision_dxvk_and_winemetalgl(
    app: &tauri::AppHandle,
    target_wine_dir: Option<&std::path::Path>,
) -> Result<(), String> {
    let cache_dir = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("swifter");
    let _ = std::fs::create_dir_all(&cache_dir);

    // 1. Download and install DXVK
    let (dxvk_endpoints, dxvk_size) =
        runtime_downloader::resolve_asset_endpoints(&DXVK_SPEC, DEFAULT_SWIFTER_USER_AGENT);
    let dxvk_tar = cache_dir.join("dxvk-macOS.tar.gz");
    let _ = std::fs::remove_file(&dxvk_tar);

    let app_clone = app.clone();
    runtime_downloader::download_file_with_fallback(
        &dxvk_endpoints,
        &dxvk_tar,
        dxvk_size,
        DEFAULT_SWIFTER_USER_AGENT,
        move |prog| {
            let _ = app_clone.emit(
                "runtime-download-progress",
                DownloadProgress {
                    stage: "configuring".to_string(),
                    percent: 10.0 + (prog.percent * 0.35),
                    downloaded_mb: prog.downloaded_mb,
                    total_mb: prog.total_mb,
                    speed_mb: prog.speed_mb,
                    message: format!("Configuring DXVK: {}", prog.message),
                },
            );
        },
    )?;

    let dxvk_stage = cache_dir.join("dxvk_stage");
    let _ = std::fs::remove_dir_all(&dxvk_stage);
    std::fs::create_dir_all(&dxvk_stage)
        .map_err(|e| format!("Failed to create DXVK staging dir: {}", e))?;

    let dxvk_tar_ok = Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(&dxvk_tar)
        .arg("-C")
        .arg(&dxvk_stage)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if !dxvk_tar_ok {
        let _ = std::fs::remove_dir_all(&dxvk_stage);
        let _ = std::fs::remove_file(&dxvk_tar);
        return Err("Failed to extract DXVK archive.".to_string());
    }

    let shared_runtime = prefix_mgr::get_shared_runtime_dir();
    let sys32 = shared_runtime.join("drive_c/windows/system32");
    let syswow = shared_runtime.join("drive_c/windows/syswow64");
    std::fs::create_dir_all(&sys32)
        .map_err(|e| format!("Failed to create shared system32: {}", e))?;
    std::fs::create_dir_all(&syswow)
        .map_err(|e| format!("Failed to create shared syswow64: {}", e))?;

    let mut copied_dxvk = 0usize;
    for entry in walkdir::WalkDir::new(&dxvk_stage).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file()
            && entry.path().extension().and_then(|s| s.to_str()).map(|e| e == "dll").unwrap_or(false)
        {
            let rel_str = entry
                .path()
                .strip_prefix(&dxvk_stage)
                .unwrap_or(entry.path())
                .to_string_lossy();
            let filename = entry.file_name();
            if rel_str.contains("x64") {
                std::fs::copy(entry.path(), sys32.join(filename))
                    .map_err(|e| format!("Failed to install DXVK x64 DLL: {}", e))?;
                copied_dxvk += 1;
            } else if rel_str.contains("x32") {
                std::fs::copy(entry.path(), syswow.join(filename))
                    .map_err(|e| format!("Failed to install DXVK x32 DLL: {}", e))?;
                copied_dxvk += 1;
            }
        }
    }

    let _ = std::fs::remove_dir_all(&dxvk_stage);
    let _ = std::fs::remove_file(&dxvk_tar);
    if copied_dxvk == 0 {
        return Err("DXVK archive contained no x64/x32 DLL files.".to_string());
    }

    let _ = Command::new("/usr/bin/xattr")
        .arg("-dr")
        .arg("com.apple.quarantine")
        .arg(&shared_runtime)
        .output();

    // 2. Download and install WineMetalGL
    let (wmgl_endpoints, wmgl_size) =
        runtime_downloader::resolve_asset_endpoints(&WINEMETALGL_SPEC, DEFAULT_SWIFTER_USER_AGENT);
    let winemetalgl_tar = cache_dir.join("winemetalgl.tar.gz");
    let _ = std::fs::remove_file(&winemetalgl_tar);

    let app_clone2 = app.clone();
    runtime_downloader::download_file_with_fallback(
        &wmgl_endpoints,
        &winemetalgl_tar,
        wmgl_size,
        DEFAULT_SWIFTER_USER_AGENT,
        move |prog| {
            let _ = app_clone2.emit(
                "runtime-download-progress",
                DownloadProgress {
                    stage: "configuring".to_string(),
                    percent: 50.0 + (prog.percent * 0.35),
                    downloaded_mb: prog.downloaded_mb,
                    total_mb: prog.total_mb,
                    speed_mb: prog.speed_mb,
                    message: format!("Configuring WineMetalGL: {}", prog.message),
                },
            );
        },
    )?;

    let wmgl_stage = cache_dir.join("winemetalgl_stage");
    let _ = std::fs::remove_dir_all(&wmgl_stage);
    std::fs::create_dir_all(&wmgl_stage)
        .map_err(|e| format!("Failed to create WineMetalGL staging dir: {}", e))?;

    let wmgl_tar_ok = Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(&winemetalgl_tar)
        .arg("-C")
        .arg(&wmgl_stage)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if !wmgl_tar_ok {
        let _ = std::fs::remove_dir_all(&wmgl_stage);
        let _ = std::fs::remove_file(&winemetalgl_tar);
        return Err("Failed to extract WineMetalGL archive.".to_string());
    }

    let module_dir = match find_winemetalgl_module_dir(&wmgl_stage) {
        Some(dir) => dir,
        None => {
            let _ = std::fs::remove_dir_all(&wmgl_stage);
            let _ = std::fs::remove_file(&winemetalgl_tar);
            return Err("Could not locate WineMetalGL module directory inside extracted archive.".to_string());
        }
    };

    let src_unix = module_dir.join("x86_64-unix");
    let src_win64 = module_dir.join("x86_64-windows");
    let src_win32 = module_dir.join("i386-windows");

    if let Some(target_wine) = target_wine_dir {
        let unix_lib = target_wine.join("lib/wine/x86_64-unix");
        let win_lib = target_wine.join("lib/wine/x86_64-windows");
        let win32_lib = target_wine.join("lib/wine/i386-windows");
        let _ = std::fs::create_dir_all(&unix_lib);
        let _ = std::fs::create_dir_all(&win_lib);
        let _ = std::fs::create_dir_all(&win32_lib);

        if src_unix.exists() {
            let _ = std::fs::copy(src_unix.join("libwinemetalgl.dylib"), unix_lib.join("libwinemetalgl.dylib"));
            let _ = std::fs::copy(src_unix.join("winemetalgl.so"), unix_lib.join("winemetalgl.so"));
        }
        if src_win64.exists() {
            let _ = std::fs::copy(src_win64.join("winemetalgl.dll"), win_lib.join("winemetalgl.dll"));
        }
        if src_win32.exists() {
            let _ = std::fs::copy(src_win32.join("winemetalgl.dll"), win32_lib.join("winemetalgl.dll"));
        }
    }

    if src_win64.exists() {
        std::fs::copy(src_win64.join("opengl32.dll"), sys32.join("opengl32.dll"))
            .map_err(|e| format!("Failed to install WineMetalGL opengl32.dll: {}", e))?;
        let _ = std::fs::copy(src_win64.join("winemetalgl.dll"), sys32.join("winemetalgl.dll"));
    }
    if src_win32.exists() {
        let _ = std::fs::copy(src_win32.join("opengl32.dll"), syswow.join("opengl32.dll"));
        let _ = std::fs::copy(src_win32.join("winemetalgl.dll"), syswow.join("winemetalgl.dll"));
    }

    let _ = Command::new("/usr/bin/xattr")
        .arg("-dr")
        .arg("com.apple.quarantine")
        .arg(&shared_runtime)
        .output();

    let _ = std::fs::remove_dir_all(&wmgl_stage);
    let _ = std::fs::remove_file(&winemetalgl_tar);
    Ok(())
}

/// 10. Downloads and configures only DXVK and WineMetalGL graphics engines into wine-shared
#[tauri::command]
pub async fn install_graphics_engines(app: tauri::AppHandle) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let runtimes_dir = prefix_mgr::get_swifter_support_dir().join("runtimes");
        let target_wine_dir = runtimes_dir.join("wine");
        let wine_opt = if target_wine_dir.exists() {
            Some(target_wine_dir.as_path())
        } else {
            None
        };

        if let Err(e) = provision_dxvk_and_winemetalgl(&app, wine_opt) {
            emit_runtime_error(&app, 17.7, &e);
            return Err(e);
        }

        let msg = "DXVK and WineMetalGL graphics engines installed successfully.".to_string();
        let _ = app.emit("runtime-download-progress", DownloadProgress {
            stage: "completed".to_string(),
            percent: 100.0,
            downloaded_mb: 17.7,
            total_mb: 17.7,
            speed_mb: 0.0,
            message: msg.clone(),
        });

        Ok(msg)
    })
    .await
    .map_err(|e| format!("Task execution error: {}", e))?
}

/// Downloads and installs official Microsoft Visual C++ 2015-2022 Redistributable into wine-shared
#[tauri::command]
pub async fn install_vcredist(app: tauri::AppHandle) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let wine_bin = resolve_wine_binary()?;
        let shared_runtime = prefix_mgr::get_shared_runtime_dir();
        let _ = prefix_mgr::ensure_micro_prefix("wine-shared");

        let cache_dir = dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("swifter");
        let _ = std::fs::create_dir_all(&cache_dir);

        let vcredist_dest = cache_dir.join("vc_redist.x64.exe");
        let _ = std::fs::remove_file(&vcredist_dest);

        let (vc_endpoints, vc_size) =
            runtime_downloader::resolve_asset_endpoints(&VCREDIST_SPEC, DEFAULT_SWIFTER_USER_AGENT);
        let total_mb = vc_size as f64 / (1024.0 * 1024.0);
        let app_clone = app.clone();
        if let Err(e) = runtime_downloader::download_file_with_fallback(
            &vc_endpoints,
            &vcredist_dest,
            vc_size,
            DEFAULT_SWIFTER_USER_AGENT,
            move |prog| {
                let _ = app_clone.emit(
                    "runtime-download-progress",
                    DownloadProgress {
                        stage: "downloading".to_string(),
                        percent: prog.percent * 0.6,
                        downloaded_mb: prog.downloaded_mb,
                        total_mb: prog.total_mb,
                        speed_mb: prog.speed_mb,
                        message: format!("Downloading Visual C++ Redistributable: {}", prog.message),
                    },
                );
            },
        ) {
            emit_runtime_error(&app, total_mb, &e);
            return Err(e);
        }

        let _ = app.emit("runtime-download-progress", DownloadProgress {
            stage: "configuring".to_string(),
            percent: 60.0,
            downloaded_mb: total_mb,
            total_mb,
            speed_mb: 0.0,
            message: "Running VC++ installer silently inside shared runtime...".to_string(),
        });

        let status = Command::new(&wine_bin)
            .arg(&vcredist_dest)
            .arg("/install")
            .arg("/quiet")
            .arg("/norestart")
            .env("WINEPREFIX", &shared_runtime)
            .env("WINEARCH", "win64")
            .env("WINEDEBUG", "-all")
            .status()
            .map_err(|e| {
                let msg = format!("Failed to execute Visual C++ installer: {}", e);
                emit_runtime_error(&app, total_mb, &msg);
                msg
            })?;

        let _ = std::fs::remove_file(&vcredist_dest);

        // Also ensure system fonts are synced
        let _ = prefix_mgr::sync_macos_fonts_to_shared_prefix();

        let sys32_dll = shared_runtime.join("drive_c/windows/system32/vcruntime140.dll");
        if !status.success() && !sys32_dll.exists() {
            let msg = format!("Visual C++ installer exited with code {:?}.", status.code());
            emit_runtime_error(&app, total_mb, &msg);
            return Err(msg);
        }

        let msg = if sys32_dll.exists() {
            "Visual C++ 2015-2022 Redistributable installed and verified in shared runtime.".to_string()
        } else {
            "Visual C++ setup completed.".to_string()
        };

        let _ = app.emit("runtime-download-progress", DownloadProgress {
            stage: "completed".to_string(),
            percent: 100.0,
            downloaded_mb: total_mb,
            total_mb,
            speed_mb: 0.0,
            message: msg.clone(),
        });

        Ok(msg)
    })
    .await
    .map_err(|e| format!("Task execution error: {}", e))?
}

/// Syncs system fonts from macOS into shared Wine runtime fonts directory
#[tauri::command]
pub async fn sync_system_fonts() -> Result<String, String> {
    tokio::task::spawn_blocking(|| {
        let count = prefix_mgr::sync_macos_fonts_to_shared_prefix()?;
        Ok(format!("Synced {} TrueType/OpenType font(s) from macOS to shared Wine runtime.", count))
    })
    .await
    .map_err(|e| format!("Task execution error: {}", e))?
}

/// 10. Removes the Swifter internal Wine runtime folder
#[tauri::command]
pub async fn remove_swifter_runtime() -> Result<(), String> {
    let wine_dir = prefix_mgr::get_swifter_support_dir().join("runtimes/wine");
    if wine_dir.exists() {
        std::fs::remove_dir_all(&wine_dir)
            .map_err(|e| format!("Failed to remove runtime folder: {}", e))?;
    }
    Ok(())
}

fn is_system_or_installer_binary(path_str: &str) -> bool {
    let lower = path_str.to_lowercase();
    let blacklist = [
        "package cache",
        "programdata",
        "windows/",
        "windows\\",
        "temp/",
        "temp\\",
        "vcredist",
        "vc_redist",
        "dxsetup",
        "unins",
        "setup",
        "install",
        "crash",
        "updater",
        "winhelp",
        "regedit",
        "notepad",
        "hh.exe",
    ];
    blacklist.iter().any(|b| lower.contains(b))
}

fn score_candidate(path_str: &str, clean_slug: &str) -> i32 {
    let mut score = 0i32;
    let lower = path_str.to_lowercase();

    if lower.contains("program files")
        || lower.contains("drive_c/games")
        || lower.contains("appdata/local")
        || lower.contains("appdata/roaming")
    {
        score += 100;
    }
    let filename = Path::new(path_str)
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase().replace('-', "").replace('_', ""))
        .unwrap_or_default();

    if filename == clean_slug {
        score += 100;
    } else if filename.contains(clean_slug) || clean_slug.contains(&filename) {
        score += 50;
    }

    if lower.contains(clean_slug) {
        score += 30;
    }

    score
}

fn rank_installed_executables(mut exes: Vec<String>, app_slug: &str) -> Vec<String> {
    let clean_slug = app_slug.to_lowercase().replace('-', "").replace('_', "");
    exes.retain(|e| !is_system_or_installer_binary(e));
    exes.sort_by(|a, b| {
        let score_a = score_candidate(a, &clean_slug);
        let score_b = score_candidate(b, &clean_slug);
        score_b.cmp(&score_a)
    });
    exes
}

fn resolve_wineserver_binary(wine_bin: &str) -> Option<PathBuf> {
    if let Some(parent) = Path::new(wine_bin).parent() {
        let candidate = parent.join("wineserver");
        if candidate.exists() {
            return Some(candidate);
        }
    }
    if let Ok(output) = Command::new("which").arg("wineserver").output() {
        if output.status.success() {
            let p = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
    }
    None
}

fn wait_for_wineserver(wineserver_bin: Option<&Path>, prefix_dir: &Path) {
    if let Some(ws) = wineserver_bin {
        let _ = Command::new(ws)
            .arg("-w")
            .env("WINEPREFIX", prefix_dir)
            .status();
    }
}

fn collect_drive_c_exes(drive_c: &Path, shared_drive_c: &Path) -> Vec<String> {
    let mut exes = Vec::new();
    for d in [drive_c, shared_drive_c] {
        if d.exists() {
            for entry in walkdir::WalkDir::new(d).follow_links(true).max_depth(6).into_iter().filter_map(|e| e.ok()) {
                if entry.file_type().is_file() {
                    let p = entry.path();
                    if p.extension().and_then(|s| s.to_str()).map(|ext| ext.eq_ignore_ascii_case("exe")).unwrap_or(false) {
                        if let Ok(rel) = p.strip_prefix(d) {
                            let candidate = format!("drive_c/{}", rel.to_string_lossy());
                            if !is_system_or_installer_binary(&candidate) && !exes.contains(&candidate) {
                                exes.push(candidate);
                            }
                        }
                    }
                }
            }
        }
    }
    exes
}

fn read_installer_log_tail(log_path: &Path) -> String {
    let Ok(content) = std::fs::read_to_string(log_path) else {
        return String::new();
    };
    let tail: Vec<&str> = content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .rev()
        .take(6)
        .collect();
    tail.into_iter().rev().collect::<Vec<_>>().join(" | ")
}

fn extract_exes_from_lnk_bytes(content: &[u8]) -> Vec<String> {
    let s = String::from_utf8_lossy(content);
    let mut candidates = Vec::new();
    for chunk in s.split('\0') {
        if (chunk.starts_with("C:\\") || chunk.starts_with("c:\\"))
            && chunk.to_lowercase().ends_with(".exe")
        {
            let rel = chunk[3..].replace('\\', "/");
            let candidate = format!("drive_c/{}", rel);
            if !candidates.contains(&candidate) && !is_system_or_installer_binary(&candidate) {
                candidates.push(candidate);
            }
        }
    }
    candidates
}

/// 11. Executes a setup/installer wizard inside the isolated micro-prefix and scans for newly installed game binaries
#[tauri::command]
pub async fn run_installer_in_prefix(exe_path: String, app_slug: String) -> Result<Vec<String>, String> {
    tokio::task::spawn_blocking(move || {
        let effective_slug = bundle_builder::slugify_app_name(&app_slug);
        let prefix_dir = prefix_mgr::ensure_micro_prefix(&effective_slug)?;
        let wine_bin = resolve_wine_binary()?;
        let wineserver_bin = resolve_wineserver_binary(&wine_bin);

        let drive_c = prefix_dir.join("drive_c");
        let shared_drive_c = prefix_mgr::get_shared_runtime_dir().join("drive_c");
        let existing_exes = collect_drive_c_exes(&drive_c, &shared_drive_c);

        // Installer-safe DLL overrides: prefer builtin WineD3D/GDI & fallback OpenGL so 32-bit
        // skinned repack wizards (Inno Setup, ISDone, VclStyles, botva2) do not crash in
        // 32-bit MoltenVK/DXVK/WineMetalGL or Wine Gecko (mshtml).
        let installer_overrides = "d3d11=b;d3d10core=b;d3d9=b;dxgi=b;opengl32=b,n;mshtml=d";

        // Ensure the micro-prefix is fully initialized via wineboot before launching heavy
        // repack installers that immediately extract DLLs/sub-installers into %TEMP%.
        if !prefix_dir.join(".update-timestamp").exists() {
            let _ = Command::new(&wine_bin)
                .arg("wineboot")
                .arg("-u")
                .env("WINEPREFIX", &prefix_dir)
                .env("WINEARCH", "win64")
                .env("WINEDEBUG", "-all")
                .env("WINEDLLOVERRIDES", format!("mscoree=d;{}", installer_overrides))
                .env("MVK_CONFIG_LOG_LEVEL", "0")
                .status();
            wait_for_wineserver(wineserver_bin.as_deref(), &prefix_dir);
        }

        let exe_path_buf = PathBuf::from(&exe_path);
        let parent_dir = exe_path_buf.parent().unwrap_or_else(|| Path::new("."));

        let log_path = prefix_dir.join("installer.log");
        let log_file = std::fs::File::create(&log_path).ok();

        let mut cmd = Command::new(&wine_bin);
        cmd.arg(&exe_path_buf)
            .current_dir(parent_dir)
            .env("WINEPREFIX", &prefix_dir)
            .env("WINEARCH", "win64")
            .env("WINE_LARGE_ADDRESS_AWARE", "1")
            .env("WINEESYNC", "1")
            .env("WINEMSYNC", "1")
            .env("WINEDLLOVERRIDES", installer_overrides)
            .env("WINEDEBUG", "fixme-all,-warn,+err")
            .env("MVK_CONFIG_LOG_LEVEL", "0")
            .env("DXVK_LOG_LEVEL", "none");

        if let Some(ref f) = log_file {
            if let Ok(out) = f.try_clone() {
                cmd.stdout(std::process::Stdio::from(out));
            }
            if let Ok(err) = f.try_clone() {
                cmd.stderr(std::process::Stdio::from(err));
            }
        }

        let mut child = cmd.spawn().map_err(|e| format!("Failed to spawn installer: {}", e))?;
        let pid = child.id();

        // Automatically bring the newly spawned installer window to the foreground on macOS
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(700));
            let script = format!(
                "tell application \"System Events\"\ntry\nset frontmost of first process whose unix id is {} to true\nend try\nend tell\ntell application \"Wine\" to activate",
                pid
            );
            let _ = Command::new("osascript").arg("-e").arg(&script).output();
        });

        let status = child.wait().map_err(|e| format!("Installer process failed: {}", e))?;

        // Repack installers (SetupLdr / Inno Setup / SFX wrappers) frequently spawn child
        // processes (setup.tmp, unarc, xtool, lolz) and exit the initial parent process.
        // Wait for the entire Wine prefix session to finish before scanning or reporting failure.
        wait_for_wineserver(wineserver_bin.as_deref(), &prefix_dir);

        let mut installed_exes = Vec::new();

        // 1. Inspect Windows shortcut (.lnk) files in Desktop and Start Menu (created by installers)
        let users_dir = prefix_dir.join("drive_c/users");
        if users_dir.exists() {
            for entry in walkdir::WalkDir::new(&users_dir).max_depth(8).into_iter().filter_map(|e| e.ok()) {
                if entry.file_type().is_file() && entry.path().extension().and_then(|s| s.to_str()).map(|e| e.eq_ignore_ascii_case("lnk")).unwrap_or(false) {
                    let lnk_name = entry.file_name().to_string_lossy().to_lowercase();
                    if !lnk_name.contains("unins") && !lnk_name.contains("license") && !lnk_name.contains("help") {
                        if let Ok(content) = std::fs::read(entry.path()) {
                            for candidate in extract_exes_from_lnk_bytes(&content) {
                                if !installed_exes.contains(&candidate) {
                                    installed_exes.push(candidate);
                                }
                            }
                        }
                    }
                }
            }
        }

        // 2. Scan drive_c inside micro-prefix and shared runtime
        for candidate in collect_drive_c_exes(&drive_c, &shared_drive_c) {
            if !installed_exes.contains(&candidate) {
                installed_exes.push(candidate);
            }
        }

        let has_newly_installed = installed_exes.iter().any(|exe| !existing_exes.contains(exe));
        if !status.success() && !has_newly_installed {
            let log_tail = read_installer_log_tail(&log_path);
            return if log_tail.is_empty() {
                Err(format!(
                    "Installer process exited with code: {:?}. Check {}",
                    status.code(),
                    log_path.display()
                ))
            } else {
                Err(format!(
                    "Installer process exited with code: {:?} ({})",
                    status.code(),
                    log_tail
                ))
            };
        }

        let ranked = rank_installed_executables(installed_exes, &effective_slug);
        Ok(ranked)
    })
    .await
    .map_err(|e| format!("Task execution error: {}", e))?
}

/// 12. Scans a packaged app bundle and its prefix to list all executable (.exe) candidates
#[tauri::command]
pub async fn scan_available_exes_in_app(bundle_path: String) -> Result<Vec<String>, String> {
    let bundle = PathBuf::from(&bundle_path);
    let config_path = bundle.join("Contents/Resources/swifter.config.json");
    if !config_path.exists() {
        return Err("Configuration file not found in application bundle.".into());
    }

    let content = std::fs::read_to_string(&config_path).map_err(|e| e.to_string())?;
    let cfg: serde_json::Value = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    let app_slug = cfg["app_slug"].as_str().unwrap_or("app");

    let mut exes = Vec::new();

    // 1. Scan payload directory
    let payload_dir = bundle.join("Contents/Resources/game_payload");
    if payload_dir.exists() {
        for entry in walkdir::WalkDir::new(&payload_dir).max_depth(4).into_iter().filter_map(|e| e.ok()) {
            if entry.file_type().is_file() && entry.path().extension().and_then(|s| s.to_str()).map(|ext| ext.eq_ignore_ascii_case("exe")).unwrap_or(false) {
                if let Ok(rel) = entry.path().strip_prefix(&payload_dir) {
                    exes.push(rel.to_string_lossy().to_string());
                }
            }
        }
    }

    // 2. Scan prefix drive_c and shared runtime drive_c with follow_links
    let prefix_dir = prefix_mgr::get_prefix_dir(app_slug);
    let drive_c = prefix_dir.join("drive_c");
    let shared_drive_c = prefix_mgr::get_shared_runtime_dir().join("drive_c");
    let search_roots = [drive_c, shared_drive_c];

    for root_dir in search_roots {
        if root_dir.exists() {
            for entry in walkdir::WalkDir::new(&root_dir).follow_links(true).max_depth(10).into_iter().filter_map(|e| e.ok()) {
                if entry.file_type().is_file() && entry.path().extension().and_then(|s| s.to_str()).map(|ext| ext.eq_ignore_ascii_case("exe")).unwrap_or(false) {
                    let name = entry.path().file_name().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if !name.starts_with("unins") && !name.contains("crash") {
                        if let Ok(rel) = entry.path().strip_prefix(&root_dir) {
                            let rel_str = format!("drive_c/{}", rel.to_string_lossy());
                            if !exes.contains(&rel_str) {
                                exes.push(rel_str);
                            }
                        }
                    }
                }
            }
        }
    }
    let ranked = rank_installed_executables(exes, app_slug);
    Ok(ranked)
}

/// 13. Updates target executable, graphics engine backend, launch arguments, environment variables, or display scaling
#[tauri::command]
pub async fn update_app_config(
    bundle_path: String,
    new_target_exe: Option<String>,
    new_backend: Option<String>,
    new_launch_args: Option<String>,
    new_custom_env: Option<std::collections::HashMap<String, String>>,
    new_enable_retina: Option<bool>,
    new_dpi: Option<u32>,
) -> Result<(), String> {
    let bundle = PathBuf::from(&bundle_path);
    let config_path = bundle.join("Contents/Resources/swifter.config.json");
    if !config_path.exists() {
        return Err("Configuration file not found in bundle".to_string());
    }

    let content = std::fs::read_to_string(&config_path)
        .map_err(|e| format!("Failed to read config: {}", e))?;
    let mut cfg: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse config: {}", e))?;

    if let Some(target) = new_target_exe {
        cfg["target_exe_relative"] = serde_json::Value::String(target);
    }
    if let Some(backend) = new_backend {
        cfg["backend"] = serde_json::Value::String(backend);
    }
    if let Some(args) = new_launch_args {
        cfg["launch_args"] = serde_json::Value::String(args);
    }
    if let Some(env) = new_custom_env {
        cfg["custom_env"] = serde_json::to_value(env).unwrap_or_default();
    }
    if let Some(retina) = new_enable_retina {
        cfg["enable_retina"] = serde_json::Value::Bool(retina);
    }
    if let Some(dpi) = new_dpi {
        cfg["dpi"] = serde_json::Value::Number(serde_json::Number::from(dpi));
    }

    let serialized = serde_json::to_string_pretty(&cfg)
        .map_err(|e| format!("Failed to serialize updated config: {}", e))?;
    std::fs::write(&config_path, serialized)
        .map_err(|e| format!("Failed to write updated config: {}", e))?;

    let app_cfg = serde_json::from_value::<launcher_shim::SwifterAppConfig>(cfg)
        .map_err(|e| format!("Invalid updated config schema: {}", e))?;
    write_bundle_launcher(&bundle, &app_cfg)?;

    // Synchronize prefix registry
    let (_, prefix_dir) = get_prefix_dir_for_bundle(&bundle_path);
    prefix_mgr::apply_dpi_and_retina_settings(&prefix_dir, app_cfg.dpi, app_cfg.enable_retina)?;

    Ok(())
}

/// 14. Uninstalls a packaged application bundle and removes its isolated micro-prefix
#[tauri::command]
pub async fn uninstall_packaged_app(bundle_path: String) -> Result<(), String> {
    let bundle = PathBuf::from(&bundle_path);
    if !bundle.exists() {
        return Err("Application bundle does not exist on disk.".into());
    }

    let config_path = bundle.join("Contents/Resources/swifter.config.json");
    let mut app_slug = None;
    if config_path.exists() {
        if let Ok(c) = std::fs::read_to_string(&config_path) {
            if let Ok(cfg) = serde_json::from_str::<serde_json::Value>(&c) {
                if let Some(slug) = cfg["app_slug"].as_str() {
                    app_slug = Some(slug.to_string());
                }
            }
        }
    }

    // 1. Delete the macOS application bundle
    std::fs::remove_dir_all(&bundle)
        .map_err(|e| format!("Failed to delete application bundle: {}", e))?;

    // 2. Delete the associated isolated micro-prefix if present
    if let Some(slug) = app_slug {
        let prefix_dir = prefix_mgr::get_prefix_dir(&slug);
        if prefix_dir.exists() {
            let _ = std::fs::remove_dir_all(&prefix_dir);
        }
    }

    Ok(())
}

/// 15. Removes all installed Swifter runtimes (Wine, DXVK, shared base prefix) and temporary cache
#[tauri::command]
pub async fn remove_all_runtimes() -> Result<(), String> {
    let runtimes_dir = prefix_mgr::get_swifter_support_dir().join("runtimes");
    if runtimes_dir.exists() {
        std::fs::remove_dir_all(&runtimes_dir)
            .map_err(|e| format!("Failed to delete runtimes directory: {}", e))?;
    }

    if let Some(cache_dir) = dirs::cache_dir() {
        let swifter_cache = cache_dir.join("swifter");
        if swifter_cache.exists() {
            let _ = std::fs::remove_dir_all(&swifter_cache);
        }
    }

    Ok(())
}

/// 16. Opens native macOS file picker dialog on the app's main thread to choose an .exe file or game folder
#[tauri::command]
pub async fn pick_file_or_folder(app: tauri::AppHandle) -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();

        app.run_on_main_thread(move || {
            use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
            use objc2_foundation::{MainThreadMarker, NSString};

            let result = (|| -> Option<String> {
                let mtm = MainThreadMarker::new()?;
                let panel = NSOpenPanel::openPanel(mtm);
                panel.setCanChooseFiles(true);
                panel.setCanChooseDirectories(true);
                panel.setAllowsMultipleSelection(false);
                panel.setResolvesAliases(true);
                panel.setTreatsFilePackagesAsDirectories(false);

                let prompt = NSString::from_str("Select");
                let message = NSString::from_str("Select Windows Executable or Game Folder");
                panel.setPrompt(Some(&prompt));
                panel.setMessage(Some(&message));

                if panel.runModal() == NSModalResponseOK {
                    panel
                        .URL()
                        .and_then(|url| url.path())
                        .map(|p| p.to_string())
                } else {
                    None
                }
            })();

            let _ = tx.send(result);
        })
        .map_err(|e| format!("Failed to open native file picker: {e}"))?;

        rx.await
            .map_err(|e| format!("File picker channel closed unexpectedly: {e}"))
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Err("Native file picker is only supported on macOS.".to_string())
    }
}

/// Helper to extract app name and micro-prefix directory from a .app bundle path (or "__shared__" for wine-shared)
pub fn get_prefix_dir_for_bundle(bundle_path: &str) -> (String, PathBuf) {
    if bundle_path == "__shared__" {
        return ("Shared Runtime".to_string(), prefix_mgr::get_shared_runtime_dir());
    }

    let bundle = Path::new(bundle_path);
    let config_path = bundle.join("Contents/Resources/swifter.config.json");
    let fallback_name = bundle
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "app".to_string());
    let mut slug = bundle_builder::slugify_app_name(&fallback_name);
    let mut app_name = fallback_name;

    if config_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&config_path) {
            if let Ok(cfg) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(s) = cfg.get("app_slug").and_then(|v| v.as_str()) {
                    slug = s.to_string();
                }
                if let Some(n) = cfg.get("app_name").and_then(|v| v.as_str()) {
                    app_name = n.to_string();
                }
            }
        }
    }

    let prefix_dir = prefix_mgr::get_prefix_dir(&slug);
    (app_name, prefix_dir)
}

/// 17. Launches a Wine system utility (winecfg, regedit, taskmgr, control, cmd) in the app's micro-prefix
#[tauri::command]
pub async fn launch_wine_tool(bundle_path: String, tool: String) -> Result<(), String> {
    let wine_bin = resolve_wine_binary()?;
    let (app_name, prefix_dir) = get_prefix_dir_for_bundle(&bundle_path);

    if !prefix_dir.exists() {
        if bundle_path == "__shared__" {
            let _ = std::fs::create_dir_all(&prefix_dir);
        } else if let Some(slug) = prefix_dir.file_name().and_then(|s| s.to_str()) {
            let _ = prefix_mgr::ensure_micro_prefix(slug);
        }
    }

    let tool_name = tool.trim().to_lowercase();
    let valid_tools = ["winecfg", "regedit", "taskmgr", "control", "cmd"];
    if !valid_tools.contains(&tool_name.as_str()) {
        return Err(format!("Unsupported Wine tool: '{}'. Allowed tools: winecfg, regedit, taskmgr, control, cmd", tool_name));
    }

    let mut cmd = Command::new(&wine_bin);
    cmd.arg(&tool_name)
        .env("WINEPREFIX", &prefix_dir)
        .env("WINEARCH", "win64")
        .env("WINEDEBUG", "-all")
        .env("MESA_LOADER_DRIVER_OVERRIDE", "zink")
        .env("GALLIUM_DRIVER", "zink");

    cmd.spawn()
        .map_err(|e| format!("Failed to launch {} for {}: {}", tool_name, app_name, e))?;

    Ok(())
}

/// 18. Terminates all active Wine processes running in this application's prefix (wineserver -k)
#[tauri::command]
pub async fn kill_prefix_processes(bundle_path: String) -> Result<String, String> {
    let wine_bin = resolve_wine_binary().ok();
    let (app_name, prefix_dir) = get_prefix_dir_for_bundle(&bundle_path);

    if !prefix_dir.exists() {
        return Ok(format!("Prefix does not exist for {}.", app_name));
    }

    let mut executed = false;
    if let Some(bin) = &wine_bin {
        let ws = Path::new(bin).parent().map(|p| p.join("wineserver"));
        if let Some(wineserver) = ws {
            if wineserver.exists() {
                let _ = Command::new(&wineserver)
                    .arg("-k")
                    .env("WINEPREFIX", &prefix_dir)
                    .output();
                executed = true;
            }
        }
    }

    if !executed {
        let _ = Command::new("wineserver")
            .arg("-k")
            .env("WINEPREFIX", &prefix_dir)
            .output();
    }

    Ok(format!("All Wine processes in {}'s prefix have been terminated.", app_name))
}

fn escape_applescript_string(val: &str) -> String {
    val.replace('\\', "\\\\").replace('"', "\\\"")
}

/// 19. Opens macOS Terminal.app configured with the application's WINEPREFIX and Wine environment
#[tauri::command]
pub async fn open_prefix_terminal(bundle_path: String) -> Result<(), String> {
    let wine_bin = resolve_wine_binary().unwrap_or_else(|_| "wine".to_string());
    let (app_name, prefix_dir) = get_prefix_dir_for_bundle(&bundle_path);

    if !prefix_dir.exists() {
        if bundle_path == "__shared__" {
            let _ = std::fs::create_dir_all(&prefix_dir);
        } else if let Some(slug) = prefix_dir.file_name().and_then(|s| s.to_str()) {
            let _ = prefix_mgr::ensure_micro_prefix(slug);
        }
    }

    let bin_parent = Path::new(&wine_bin)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let p_str = prefix_dir.to_string_lossy().to_string();

    let terminal_script = format!(
        "export WINEPREFIX={}; export WINEARCH=win64; export PATH={}:$PATH; cd {}; clear; printf '%s\\n' {} {} {} 'Type \"wine <command>\" or \"wineserver -k\"' '';",
        launcher_shim::shell_single_quote(&p_str),
        launcher_shim::shell_single_quote(&bin_parent),
        launcher_shim::shell_single_quote(&p_str),
        launcher_shim::shell_single_quote(&format!("=== Swifter Wine Terminal ({}) ===", app_name)),
        launcher_shim::shell_single_quote(&format!("Prefix: {}", p_str)),
        launcher_shim::shell_single_quote(&format!("Wine: {}", wine_bin)),
    );

    let apple_script = format!(
        "tell application \"Terminal\"\n do script \"{}\"\n activate\n end tell",
        escape_applescript_string(&terminal_script)
    );

    Command::new("osascript")
        .arg("-e")
        .arg(&apple_script)
        .spawn()
        .map_err(|e| format!("Failed to open Terminal: {}", e))?;

    Ok(())
}

/// 20. Reads the diagnostic last_run.log from the application's micro-prefix
#[tauri::command]
pub async fn get_app_log(bundle_path: String) -> Result<String, String> {
    let (app_name, prefix_dir) = get_prefix_dir_for_bundle(&bundle_path);
    let log_path = prefix_dir.join("last_run.log");

    if !log_path.exists() {
        return Ok(format!(
            "=== No log file found for {} ===\n\nPrefix Location:\n{}\n\nLog Path:\n{}\n\nTo generate diagnostics, launch the application at least once.",
            app_name, prefix_dir.display(), log_path.display()
        ));
    }

    let content = std::fs::read_to_string(&log_path)
        .map_err(|e| format!("Failed to read log file: {}", e))?;

    if content.trim().is_empty() {
        return Ok(format!("=== Diagnostic log is currently empty ===\nLocation: {}", log_path.display()));
    }

    // Keep log manageable for UI (max ~250KB)
    if content.len() > 250_000 {
        let truncated: String = content.chars().rev().take(250_000).collect();
        let forward: String = truncated.chars().rev().collect();
        return Ok(format!("[... earlier log entries truncated ...]\n{}", forward));
    }

    Ok(content)
}

/// 21. Opens last_run.log in macOS TextEdit / default text editor
#[tauri::command]
pub async fn open_log_in_editor(bundle_path: String) -> Result<(), String> {
    let (app_name, prefix_dir) = get_prefix_dir_for_bundle(&bundle_path);
    let log_path = prefix_dir.join("last_run.log");

    if !log_path.exists() {
        let _ = std::fs::create_dir_all(&prefix_dir);
        let _ = std::fs::write(&log_path, format!("=== Swifter Diagnostic Log for {} ===\n(No launch recorded yet)\n", app_name));
    }

    Command::new("open")
        .arg("-t")
        .arg(&log_path)
        .spawn()
        .map_err(|e| format!("Failed to open log file in editor: {}", e))?;

    Ok(())
}

/// 22. Clears last_run.log in the application's micro-prefix
#[tauri::command]
pub async fn clear_app_log(bundle_path: String) -> Result<(), String> {
    let (_, prefix_dir) = get_prefix_dir_for_bundle(&bundle_path);
    let log_path = prefix_dir.join("last_run.log");

    if log_path.exists() {
        let _ = std::fs::remove_file(&log_path);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_d3dmetal_detection_does_not_panic() {
        let result = is_d3dmetal_available(None);
        if !cfg!(target_arch = "aarch64") {
            assert!(!result, "D3DMetal must always be false on non-Apple-Silicon platforms");
        }
    }

    #[test]
    fn test_rank_installed_executables_filters_and_scores() {
        let candidates = vec![
            "drive_c/Program Files/MyGame/unins000.exe".to_string(),
            "drive_c/users/Public/helper.exe".to_string(),
            "drive_c/Program Files/MyGame/MyGame.exe".to_string(),
            "drive_c/windows/system32/notepad.exe".to_string(),
        ];

        let ranked = rank_installed_executables(candidates, "my-game");
        assert_eq!(
            ranked,
            vec![
                "drive_c/Program Files/MyGame/MyGame.exe".to_string(),
                "drive_c/users/Public/helper.exe".to_string(),
            ]
        );
    }

    #[test]
    fn test_extract_exes_from_lnk_bytes_filters_system_binaries() {
        let payload = b"header\0C:\\Program Files\\Cool Game\\CoolGame.exe\0C:\\Windows\\System32\\notepad.exe\0c:\\Games\\Cool\\unins000.exe\0tail";
        let exes = extract_exes_from_lnk_bytes(payload);
        assert_eq!(exes, vec!["drive_c/Program Files/Cool Game/CoolGame.exe".to_string()]);
    }

    #[test]
    fn test_get_prefix_dir_for_bundle_uses_config_or_slugified_stem() {
        let (name, prefix) = get_prefix_dir_for_bundle("/Applications/Café Game.app");
        assert_eq!(name, "Café Game");
        assert!(prefix.ends_with("prefixes/cafe-game"));
    }

    #[test]
    fn test_update_app_config_persists_changes_and_rejects_missing_bundle() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let temp_dir = std::env::temp_dir().join("swifter_test_update_app_config");
        let _ = std::fs::remove_dir_all(&temp_dir);

        let missing = rt.block_on(update_app_config(
            temp_dir.join("Missing.app").to_string_lossy().to_string(),
            None,
            None,
            None,
            None,
            None,
            None,
        ));
        assert!(missing.is_err());

        let bundle = temp_dir.join("MockApp.app");
        std::fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
        std::fs::create_dir_all(bundle.join("Contents/Resources")).unwrap();
        let initial = serde_json::json!({
            "app_name": "MockApp",
            "app_slug": "swifter-test-update-cfg",
            "target_exe_relative": "app.exe",
            "backend": "DXVK",
            "enable_msync": true,
            "enable_esync": true,
            "enable_retina": true,
            "dpi": 144,
            "launch_args": "",
            "custom_env": {}
        });
        std::fs::write(
            bundle.join("Contents/Resources/swifter.config.json"),
            serde_json::to_string_pretty(&initial).unwrap(),
        )
        .unwrap();

        let res = rt.block_on(update_app_config(
            bundle.to_string_lossy().to_string(),
            Some("bin/game.exe".to_string()),
            Some("D3DMetal".to_string()),
            Some("-fullscreen".to_string()),
            None,
            Some(false),
            Some(96),
        ));
        assert!(res.is_ok(), "update_app_config failed: {:?}", res);

        assert!(bundle.join("Contents/MacOS/launcher").exists());
        #[cfg(target_os = "macos")]
        let script_path = bundle.join("Contents/Resources/launch.sh");
        #[cfg(not(target_os = "macos"))]
        let script_path = bundle.join("Contents/MacOS/launcher");
        let launcher = std::fs::read_to_string(script_path).unwrap();
        assert!(launcher.contains("EXE_REL='bin/game.exe'"));
        assert!(launcher.contains("BACKEND='D3DMetal'"));
        assert!(launcher.contains("DPI=96"));

        let _ = std::fs::remove_dir_all(prefix_mgr::get_prefix_dir("swifter-test-update-cfg"));
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
