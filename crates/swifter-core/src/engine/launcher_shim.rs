use serde::{Deserialize, Serialize};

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
    #[serde(default)]
    pub wine_custom_path: Option<String>,
}

fn default_retina() -> bool {
    true
}

fn default_dpi() -> u32 {
    144
}

/// Safely wraps any string in POSIX single quotes (`'...'` -> `'\''`).
fn shell_single_quote(value: &str) -> String {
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
fn split_shell_args(raw: &str) -> Vec<String> {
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
    let mut script = String::from("#!/bin/bash\nset -e\n\n");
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
    script.push_str(&format!(
        "WINE_CUSTOM_PATH={}\n",
        shell_single_quote(config.wine_custom_path.as_deref().unwrap_or(""))
    ));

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

# 1. Check custom path if configured
if [ -n "$WINE_CUSTOM_PATH" ] && [ -x "$WINE_CUSTOM_PATH" ]; then
    WINE_BIN="$WINE_CUSTOM_PATH"
fi

# 2. Check Swifter bundled runtime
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

# Synchronize Wine prefix LogPixels registry with configured DPI
if [ -f "$WINEPREFIX/user.reg" ] && [ -n "$DPI" ]; then
    HEX_DPI=$(printf "%08x" "$DPI")
    if ! grep -q "LogPixels\"=dword:$HEX_DPI" "$WINEPREFIX/user.reg" 2>/dev/null; then
        sed -i '' -e "s/\"LogPixels\"=dword:[0-9a-fA-F]*/\"LogPixels\"=dword:$HEX_DPI/g" "$WINEPREFIX/user.reg" 2>/dev/null || true
    fi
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
    DISCOVERED="$(find "$WINEPREFIX/drive_c/Program Files" "$WINEPREFIX/drive_c/Program Files (x86)" "$WINEPREFIX/drive_c/Games" "$WINEPREFIX/drive_c/users" "$HOME/Library/Application Support/Swifter/runtimes/wine-shared/drive_c/Program Files" "$HOME/Library/Application Support/Swifter/runtimes/wine-shared/drive_c/Program Files (x86)" -maxdepth 8 -iname "*.exe" 2>/dev/null | grep -viE "unins|setup|install|crash|vcredist|updater|dotnet" | head -n 1)"
    if [ -n "$DISCOVERED" ] && [ -f "$DISCOVERED" ]; then
        TARGET_EXE="$DISCOVERED"
    fi
fi

if [ -z "$TARGET_EXE" ] || [ ! -f "$TARGET_EXE" ]; then
    osascript -e 'on run argv' -e 'display alert "Executable Missing" message ("Could not find executable: " & (item 1 of argv) & "\nSearched in payload, prefix, and AppData.") as critical' -e 'end run' "$EXE_REL"
    exit 1
fi

# Set working directory to executable folder so assets load relatively
cd "$(dirname "$TARGET_EXE")"

# Locate wineserver binary to accurately monitor prefix session lifecycle
WINESERVER_BIN="$(dirname "$WINE_BIN")/wineserver"
if [ ! -x "$WINESERVER_BIN" ]; then
    WINESERVER_BIN="$(command -v wineserver 2>/dev/null || echo "")"
fi

# Setup session logging in micro-prefix
LOG_FILE="$WINEPREFIX/last_run.log"
echo "=== Swifter Launch Session: $(date) ===" > "$LOG_FILE"
echo "App: $APP_NAME ($APP_SLUG)" >> "$LOG_FILE"
echo "Executable: $TARGET_EXE" >> "$LOG_FILE"
echo "Backend: $BACKEND" >> "$LOG_FILE"
echo "Wine: $WINE_BIN" >> "$LOG_FILE"
if [ -n "$LAUNCH_ARGS" ]; then
    echo "Launch Arguments: $LAUNCH_ARGS" >> "$LOG_FILE"
fi
echo "=========================================" >> "$LOG_FILE"

# Execute target binary via Wine in the background with configured launch arguments
if [ ${#LAUNCH_ARGS_ARR[@]} -gt 0 ]; then
    "$WINE_BIN" "$TARGET_EXE" "${LAUNCH_ARGS_ARR[@]}" "$@" >> "$LOG_FILE" 2>&1 &
else
    "$WINE_BIN" "$TARGET_EXE" "$@" >> "$LOG_FILE" 2>&1 &
fi
WINE_MAIN_PID=$!

sleep 1

# Monitor Wine prefix session: wait while any process in this prefix is running
# This ensures updaters/launchers that spawn a game process and exit do not terminate the game
if [ -n "$WINESERVER_BIN" ] && [ -x "$WINESERVER_BIN" ]; then
    while "$WINESERVER_BIN" -k0 >/dev/null 2>&1; do
        sleep 1
    done
else
    wait $WINE_MAIN_PID 2>/dev/null || true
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
            wine_custom_path: Some("/opt/custom/bin/wine64".to_string()),
        };

        let script = generate_launcher_script(&cfg);
        assert!(script.contains("WINE_CUSTOM_PATH='/opt/custom/bin/wine64'"));
        assert!(script.contains("LAUNCH_ARGS_ARR=('--mode=1280,720' '-novid')"));
        assert!(script.contains("export GAME_LABEL='Bob'\\''s $Game'"));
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
}
