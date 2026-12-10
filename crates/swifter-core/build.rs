fn main() {
    println!("cargo:rerun-if-changed=src/macos_dock_shim.m");
    println!("cargo:rerun-if-changed=src/macos_launcher_stub.c");

    #[cfg(target_os = "macos")]
    {
        let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR missing"));

        let out_dylib = out_dir.join("libswifter_dock_shim.dylib");
        let shim_status = std::process::Command::new("xcrun")
            .args([
                "clang",
                "-arch",
                "x86_64",
                "-arch",
                "arm64",
                "-dynamiclib",
                "-fobjc-arc",
                "-mmacosx-version-min=11.0",
                "-framework",
                "Cocoa",
                "-framework",
                "CoreServices",
                "src/macos_dock_shim.m",
                "-o",
            ])
            .arg(&out_dylib)
            .status()
            .expect("Failed to invoke xcrun clang for macos_dock_shim.m");
        assert!(
            shim_status.success(),
            "Failed to compile src/macos_dock_shim.m into universal dylib"
        );

        let out_launcher = out_dir.join("swifter-launcher");
        let launcher_status = std::process::Command::new("xcrun")
            .args([
                "clang",
                "-arch",
                "x86_64",
                "-arch",
                "arm64",
                "-mmacosx-version-min=11.0",
                "src/macos_launcher_stub.c",
                "-o",
            ])
            .arg(&out_launcher)
            .status()
            .expect("Failed to invoke xcrun clang for macos_launcher_stub.c");
        assert!(
            launcher_status.success(),
            "Failed to compile src/macos_launcher_stub.c into universal launcher"
        );
    }
}
