<div align="center">
  <img src="apps/ui/static/logo-swifter.png" alt="Swifter Logo" width="112" />
  <h1>Swifter</h1>
  <p>Package Windows executables (.exe) and game folders into standalone macOS .app bundles.</p>

  <p>
    <a href="https://github.com/msandypr/swifter/releases"><img src="https://img.shields.io/badge/version-v20261210-18181b?style=flat-square" alt="Version v20261210" /></a>
    <img src="https://img.shields.io/badge/platform-macOS%20(Apple%20Silicon%20%26%20Intel)-18181b?style=flat-square" alt="Platform macOS" />
    <img src="https://img.shields.io/badge/license-GPL--3.0-18181b?style=flat-square" alt="License GPL-3.0" />
  </p>

  <br />
  <img src="apps/ui/static/swifter-screenshoot.png" alt="Swifter Interface" width="840" />
</div>

## Overview

Swifter wraps Windows applications and portable game folders as native macOS `.app` bundles stored in `~/Applications/Swifter/`.

Instead of duplicating a full Wine installation for every app, Swifter installs one shared runtime under `~/Library/Application Support/Swifter/runtimes/` and gives each packaged app its own lightweight Wine prefix in `~/Library/Application Support/Swifter/prefixes/`. Save files, registry settings, and `AppData` stay isolated per app while sharing the same Wine binaries and graphics layers.

Each `.app` bundle ships with a compiled native Mach-O launcher stub and an Objective-C Dock shim so macOS shows the packaged app's own name and icon in the Dock rather than a generic `wine` process.

## Features

- Inspects 32-bit and 64-bit PE metadata (`ProductName`, `FileDescription`), detects common engines (Unity, Unreal, Godot, GameMaker, Java/LibGDX), checks for unsupported anti-cheat/DRM drivers, and converts the embedded `.ico` resource into a macOS `.icns` icon.
- Supports both unpacked app folders (linked in place or copied into the bundle) and Windows setup installers via a built-in setup wizard flow.
- Downloads and manages shared runtime components on demand from Settings: `wine-devel` (`Gcenx/macOS_Wine_builds`), `DXVK`, `WineMetalGL`, and `vc_redist.x64.exe`, plus optional Apple `D3DMetal` (GPTK) detection and macOS font linking.
- Configures per-app graphics backends (`DXVK`, `D3DMetal`, or `Vanilla` OpenGL/WineD3D), Retina scaling, Windows DPI (`96`, `120`, `144`, `192`), MSync, launch arguments, DXVK HUD presets, and custom environment variables.
- Includes quick tools in the main window for running `winecfg`, `regedit`, `taskmgr`, opening a prefix shell in Terminal, reading app logs, and terminating stuck Wine processes.
- Lists all packaged apps in Library so you can launch them, switch the target `.exe` or options later, open the bundle or prefix in Finder, or uninstall them cleanly.

## Graphics Backends

| Option | Target API | Translation Stack |
| :--- | :--- | :--- |
| `DXVK` | DirectX 9, 10, 11 | DXVK to Vulkan via MoltenVK over Apple Metal |
| `D3DMetal` | DirectX 11, 12 | Apple Game Porting Toolkit (`D3DMetal`), when installed |
| `Vanilla` | OpenGL / DirectX | WineMetalGL and standard WineD3D |

## Usage

1. Open **Settings** and install the Wine runtime and graphics engines (and Visual C++ Redistributable if your app requires it).
2. Switch to **Install**, then drop a `.exe` file or Windows app folder onto the dropzone (or click to browse).
3. Review the detected metadata, adjust the app name, target executable, graphics backend, scaling, or launch flags, and optionally run **Test Run** to inspect Wine stdout/stderr before packaging.
4. Click **Pack App**. Swifter creates the `.app` bundle in `~/Applications/Swifter/` and registers it in **Library**.
5. Launch the app from **Library**, Finder, or Spotlight.

For `.exe` setup installers, click **Run Setup Wizard** in the inspector first so Swifter can install the program into a prefix and detect the resulting application executable.

## Unsigned Bundle Notice

Because Swifter packages apps locally without an Apple Developer certificate, packaged `.app` bundles and unsigned development builds of Swifter itself are ad-hoc signed. If macOS Gatekeeper blocks a build from launching, clear its quarantine attribute:

```bash
xattr -cr "/path/to/AppName.app"
```

## Development

### Repository Layout

```text
swifter/
├── apps/
│   ├── desktop/                 # Tauri v2 backend, capabilities, app icons
│   │   ├── src/
│   │   │   ├── commands.rs      # IPC command handlers
│   │   │   ├── lib.rs           # Tauri app builder & plugins
│   │   │   └── main.rs
│   │   └── tauri.conf.json
│   └── ui/                      # Svelte 5 + Tailwind CSS v4 frontend
│       ├── src/
│       │   ├── components/      # Dropzone, GameInspector, Shelf, Settings, QuickTools, About
│       │   ├── lib/             # Tauri IPC wrappers & env helpers
│       │   └── routes/
│       └── static/              # App icons and screenshots
├── crates/
│   └── swifter-core/            # Rust packaging engine & PE analyzer
│       ├── build.rs             # Compiles macOS Mach-O launcher stub & Dock shim
│       └── src/
│           ├── analyzer/        # pe_parser.rs, folder_scan.rs, icon_extract.rs
│           ├── engine/          # bundle_builder.rs, launcher_shim.rs, prefix_mgr.rs, runtime_downloader.rs
│           ├── macos_dock_shim.m
│           └── macos_launcher_stub.c
└── scripts/
    └── sync-version.js          # Keeps package.json, VERSION, Cargo.toml, and tauri.conf.json in sync
```

### Prerequisites

- macOS (Apple Silicon or Intel) with Xcode Command Line Tools (`clang` and macOS SDK)
- [Rust](https://rustup.rs/) toolchain (2024 edition)
- [Bun](https://bun.sh/) (`>= 1.0`)

### Commands

```bash
# Install JavaScript dependencies
bun install

# Start the Tauri desktop app in dev mode
bun run dev

# Type-check and validate the Svelte frontend
bun run check

# Run Rust workspace tests
bun run test

# Build the production macOS .app / .dmg bundle
bun run build
```

### Version Sync

`package.json` holds the canonical release string (currently `20261210`). Running any build, dev, check, or test script automatically invokes `scripts/sync-version.js` to write `VERSION`, update `Cargo.toml` and `apps/desktop/tauri.conf.json` (padding to 3-part SemVer `20261210.0.0` where required by Cargo/Tauri), and sync workspace `package.json` manifests.

To bump the version manually:

```bash
bun run bump 20261210
```

## Credits & Upstream Projects

Swifter relies on upstream open-source translation layers and tools:

- [WineHQ](https://www.winehq.org/) & [Gcenx macOS Wine Builds](https://github.com/Gcenx/macOS_Wine_builds)
- [DXVK](https://github.com/doitsujin/dxvk) & [DXVK-macOS](https://github.com/Gcenx/DXVK-macOS)
- [MoltenVK](https://github.com/KhronosGroup/MoltenVK)
- [WineMetalGL](https://github.com/MetalSharp/WineMetalGL)
- [Tauri](https://github.com/tauri-apps/tauri), [Rust](https://www.rust-lang.org/), [Svelte](https://svelte.dev/), and [Tailwind CSS](https://tailwindcss.com/)

Please avoid filing Swifter-specific packaging or launcher bugs on upstream trackers such as WineHQ or DXVK unless you can reproduce the issue directly against standalone Wine or DXVK.

## Author & License

Created by [@msandypr](https://github.com/msandypr). Licensed under [GPL-3.0-only](LICENSE).
