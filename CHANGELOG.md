# Release Notes — Swifter v1.0.0

> **Release Date:** November 6, 2026  
> **Tag:** `v1.0.0`  
> **Target:** macOS 12.0+ (Apple Silicon & Intel)

---

## 🚀 Overview

**Swifter v1.0.0** is our first major milestone release! This release transforms Swifter from an experimental packaging utility into a robust, production-ready desktop suite with a clean monorepo architecture, modern branding, dynamic runtime management, per-app high-DPI scaling, and integrated troubleshooting tools.

---

## 🎨 New Visual Identity & Brand Assets

* **Modern Dark-Mode Squircle Logo**: Introduced our official modern emblem featuring Apple's continuous curvature squircle geometry ($n \approx 4.8$).
* **Zero-Artifact Icon Rendering in Finder List View**:
  * Eliminated Lanczos negative sinc ringing artifacts on small icon resolutions (16x16, 32x32).
  * Enforced true zeroed RGB on transparent margins (`border_non_zero = 0`), ensuring crisp, halo-free icons in macOS Finder List View, Column View, Dock, and App Switcher.
  * Recompiled multi-tier `.icns` and `.ico` containers using Apple's native `iconutil`.

---

## ✨ Key Features & Capabilities

### 1. Single-Source Dynamic Versioning
* Synchronized version management driven by root `package.json`.
* Single command `bun run bump <new-version>` or `bun run version:sync` propagates version updates instantly across:
  * Root `VERSION`
  * Cargo workspace manifests (`[workspace.package] version = "..."`)
  * Tauri configuration (`tauri.conf.json`)
  * Frontend UI (`apps/ui/src/lib/version.ts`)
  * Native runtime HTTP User-Agent headers

### 2. Dynamic Runtime Downloader with Multi-Mirror Failover
* **Smart Asset Size Resolution**: Dynamically calculates exact file sizes via GitHub Releases API and HTTP `Range` headers.
* **Resilient Multi-Mirror Fallback**: Automatically cascades across primary releases, CDN mirrors, and official archives for Wine runtimes, DXVK, WineMetalGL, and VC++ redistributables.
* **Magic Bytes Verification**: Validates archive headers (`.tar.xz`, `.tar.gz`, PE `.exe`) before decompression to prevent corrupted prefix installations.
* **Real-Time Progress**: Emits smooth progress bar updates and real-time network throughput (`MB/s`) to the frontend.

### 3. Per-Application Retina Mode & High-DPI Scaling
* **Native Retina Rendering**: Toggle 2x Retina frame buffer rendering individually per app.
* **Windows DPI Presets**: Choose between 100% (96 DPI), 125% (120 DPI), 150% (144 DPI), or 200% (192 DPI).
* **Automated Registry Sync**: Directly injects `LogPixels` and `RetinaMode` into prefix registry hives (`user.reg` / `userdef.reg`).

### 4. Quick Diagnostic Tools & Live Log Viewer
* **Micro-Prefix Tools Grid**: Launch `winecfg`, `regedit`, `taskmgr`, or an interactive macOS Terminal configured with micro-prefix environment variables in 1 click.
* **Clean Process Termination**: Added Force Quit support via `wineserver -k` to gracefully terminate frozen game sessions.
* **Integrated Log Viewer**: View and inspect `last_run.log` directly inside the app modal with real-time scrolling and copy-to-clipboard.

### 5. DXVK HUD Presets & Graphics Translation Engine
* **HUD Presets**: Quickly toggle DXVK overlay modes (`Off`, `FPS`, `FPS + GPU`, `Full`) from both the converter inspector and library settings.
* **Multi-Backend Switching**: Switch effortlessly between:
  * **DXVK**: DirectX 9/10/11 translation to Vulkan via MoltenVK.
  * **Apple D3DMetal**: DirectX 11/12 translation to Metal via Apple GPTK.
  * **WineMetalGL**: OpenGL 1.0–4.6 to Apple Metal translation.
  * **WineD3D**: Legacy DirectX pipeline.

### 6. Clean Monorepo Architecture
* Restructured into clear workspace domains:
  * `crates/swifter-core`: Headless packaging, PE analysis, micro-prefix orchestrator, and icon parser.
  * `apps/desktop`: Native Tauri v2 backend and system bridges.
  * `apps/ui`: Modern SvelteKit 5 + Tailwind CSS v4 reactive UI.
* Eliminated legacy `src-tauri` directory structure.

---

## 🛠️ Fixes & Improvements

* **UI Layout**: Resolved modal vertical overflow on smaller screens (`max-h-[85vh]` with auto-scroll containment).
* **Process Monitoring**: Implemented reliable non-blocking session lifecycle tracking via `wineserver -k0`.
* **Dock Visibility**: Preserved proper macOS Dock activation and focus when launching packaged games.
* **Code Quality & Testing**: 100% test pass rate across 16 Rust unit/integration tests and zero Svelte check warnings.

---

## 📦 Verification & SHA256

* Verified on macOS 12 Monterey, macOS 13 Ventura, macOS 14 Sonoma, and macOS 15 Sequoia (Apple Silicon & Intel).
* Built with Rust 2024 edition, Tauri v2, and Svelte 5.
