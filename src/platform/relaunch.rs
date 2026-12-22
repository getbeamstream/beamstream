//! Restart Beamstream: open it again once this process has quit.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Waits for the process given as `$1` to end, then opens `$2`: an app bundle with `open`, else the
/// binary itself. Waiting keeps the two from running at once and fighting over the hotkey. The paths
/// are arguments, never part of the script, so any folder name is safe.
const SCRIPT: &str = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.1; done
if [ -d "$2" ]; then exec /usr/bin/open "$2"; else exec "$2"; fi"#;

/// What to open again: the `.app` bundle `exe` runs from, or `exe` itself outside a bundle
/// (`cargo run`).
pub fn relaunch_target(exe: &Path) -> PathBuf {
    let bundle = exe.parent().and_then(Path::parent).and_then(Path::parent);
    match (exe.parent().and_then(Path::file_name), bundle) {
        (Some(macos), Some(app)) if macos == "MacOS" && app.extension().is_some_and(|e| e == "app") => {
            app.to_path_buf()
        }
        _ => exe.to_path_buf(),
    }
}

/// Starts the script that opens Beamstream again once this process exits; the caller then quits.
pub fn after_exit() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Could not restart: {e}"))?;
    Command::new("/bin/sh")
        .args(["-c", SCRIPT, "sh", &std::process::id().to_string()])
        .arg(relaunch_target(&exe))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not restart: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn reopens_the_app_bundle() {
        let exe = Path::new("/Users/me/Applications/Beamstream.app/Contents/MacOS/beamstream");
        assert_eq!(relaunch_target(exe), Path::new("/Users/me/Applications/Beamstream.app"));
    }

    #[test]
    fn reruns_a_binary_outside_a_bundle() {
        let exe = Path::new("/src/beamstream/target/debug/beamstream");
        assert_eq!(relaunch_target(exe), exe);
    }
}
