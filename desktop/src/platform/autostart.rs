//! Lancement d'OsmoLink à l'ouverture de session, réduit dans la barre des
//! tâches (`--hidden`). L'état vit dans le système lui-même :
//! - Linux : `~/.config/autostart/dev.osmolink.OsmoLink.desktop` (XDG) ;
//! - Windows : valeur `OsmoLink` de `HKCU\…\CurrentVersion\Run` ;
//! - macOS : agent `~/Library/LaunchAgents/dev.osmolink.OsmoLink.plist`.

use std::path::PathBuf;

#[cfg_attr(windows, allow(dead_code))]
const ID: &str = "dev.osmolink.OsmoLink";

/// Commande de lancement : l'AppImage si on en vient, sinon l'exécutable.
fn program() -> anyhow::Result<PathBuf> {
    if let Some(p) = std::env::var_os("APPIMAGE") {
        return Ok(PathBuf::from(p));
    }
    Ok(std::env::current_exe()?)
}

// --- Linux et autres Unix XDG -------------------------------------------

#[cfg(all(unix, not(target_os = "macos")))]
fn entry() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("autostart").join(format!("{ID}.desktop")))
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn enabled() -> bool {
    let Some(path) = entry() else { return false };
    match std::fs::read_to_string(path) {
        Ok(text) => !text.lines().any(|l| l.trim() == "Hidden=true"),
        Err(_) => false,
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn set(on: bool) -> anyhow::Result<()> {
    let path = entry().ok_or_else(|| anyhow::anyhow!("dossier personnel introuvable"))?;
    if !on {
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => return Ok(()),
        }
    }
    let exe = program()?;
    // Chemin entre guillemets (spécification Desktop Entry, champ Exec).
    let quoted = exe
        .display()
        .to_string()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('`', "\\`")
        .replace('$', "\\$");
    let text = format!(
        "[Desktop Entry]\nType=Application\nName=OsmoLink\nComment=Phone link\nComment[fr]=Liaison avec le téléphone\n\
         Exec=\"{quoted}\" --hidden\nIcon={ID}\nTerminal=false\nX-GNOME-Autostart-enabled=true\nX-KDE-autostart-after=panel\n"
    );
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, text)?;
    Ok(())
}

// --- Windows --------------------------------------------------------------

#[cfg(windows)]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(windows)]
fn reg(args: &[&str]) -> std::io::Result<std::process::Output> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("reg")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
}

#[cfg(windows)]
pub fn enabled() -> bool {
    reg(&["query", RUN_KEY, "/v", "OsmoLink"])
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(windows)]
pub fn set(on: bool) -> anyhow::Result<()> {
    let out = if on {
        let value = format!("\"{}\" --hidden", program()?.display());
        reg(&[
            "add", RUN_KEY, "/v", "OsmoLink", "/t", "REG_SZ", "/d", &value, "/f",
        ])?
    } else {
        if !enabled() {
            return Ok(());
        }
        reg(&["delete", RUN_KEY, "/v", "OsmoLink", "/f"])?
    };
    anyhow::ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(())
}

// --- macOS ----------------------------------------------------------------

#[cfg(target_os = "macos")]
fn agent() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join("Library/LaunchAgents")
            .join(format!("{ID}.plist")),
    )
}

#[cfg(target_os = "macos")]
pub fn enabled() -> bool {
    agent().is_some_and(|p| p.exists())
}

#[cfg(target_os = "macos")]
pub fn set(on: bool) -> anyhow::Result<()> {
    let path = agent().ok_or_else(|| anyhow::anyhow!("dossier personnel introuvable"))?;
    if !on {
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => return Ok(()),
        }
    }
    let exe = program()?.display().to_string();
    let esc = exe
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let text = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key><string>{ID}</string>
    <key>ProgramArguments</key>
    <array><string>{esc}</string><string>--hidden</string></array>
    <key>RunAtLoad</key><true/>
    <key>ProcessType</key><string>Interactive</string>
</dict>
</plist>
"#
    );
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, text)?;
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn xdg_entry_round_trip() {
        let dir = std::env::temp_dir().join(format!("osmolink-autostart-{}", std::process::id()));
        // SAFETY: seul test du crate à toucher à cette variable.
        unsafe { std::env::set_var("XDG_CONFIG_HOME", &dir) };
        assert!(!super::enabled());
        super::set(true).unwrap();
        assert!(super::enabled());
        let text = std::fs::read_to_string(super::entry().unwrap()).unwrap();
        assert!(text.contains("--hidden"), "{text}");
        super::set(false).unwrap();
        assert!(!super::enabled());
        let _ = std::fs::remove_dir_all(dir);
    }
}
