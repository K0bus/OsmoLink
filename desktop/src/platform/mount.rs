//! Montage du lecteur WebDAV du téléphone (relayé sur 127.0.0.1).

use std::net::SocketAddr;
use std::path::PathBuf;

use tokio::process::Command;

pub struct Mounted {
    /// Ce qu'on ouvre dans le gestionnaire de fichiers.
    pub location: String,
    /// Chemin local du point de montage, s'il y en a un.
    pub path: Option<PathBuf>,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    url: String,
}

async fn run(cmd: &mut Command) -> anyhow::Result<String> {
    let out = cmd.output().await?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        anyhow::bail!(if err.is_empty() {
            format!("code {}", out.status)
        } else {
            err
        })
    }
}

#[cfg(target_os = "linux")]
pub async fn mount(addr: SocketAddr, _name: &str) -> anyhow::Result<Mounted> {
    // GVfs : visible dans Fichiers, Dolphin (via kio-gvfs) et ~/.gvfs / /run/user.
    let url = format!("dav://{addr}/");
    let _ = run(Command::new("gio").args(["mount", &url])).await?;
    let uid = unsafe_uid();
    let path = PathBuf::from(format!(
        "/run/user/{uid}/gvfs/dav:host={},port={},ssl=false",
        addr.ip(),
        addr.port()
    ));
    let path = path.exists().then_some(path);
    let location = path
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| url.clone());
    Ok(Mounted {
        location,
        path,
        url,
    })
}

#[cfg(target_os = "linux")]
fn unsafe_uid() -> u32 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse().ok()))
        })
        .unwrap_or(1000)
}

#[cfg(target_os = "linux")]
pub async fn unmount(m: &Mounted) -> anyhow::Result<()> {
    run(Command::new("gio").args(["mount", "-u", &m.url]))
        .await
        .map(|_| ())
}

#[cfg(target_os = "macos")]
pub async fn mount(addr: SocketAddr, name: &str) -> anyhow::Result<Mounted> {
    let url = format!("http://{addr}/");
    let dir = std::env::temp_dir().join(format!("OsmoLink-{}", sanitize(name)));
    std::fs::create_dir_all(&dir)?;
    run(Command::new("mount_webdav")
        .args(["-S", "-v", name, &url])
        .arg(&dir))
    .await?;
    Ok(Mounted {
        location: dir.display().to_string(),
        path: Some(dir),
        url,
    })
}

#[cfg(target_os = "macos")]
pub async fn unmount(m: &Mounted) -> anyhow::Result<()> {
    match &m.path {
        Some(p) => run(Command::new("umount").arg(p)).await.map(|_| ()),
        None => Ok(()),
    }
}

#[cfg(target_os = "windows")]
pub async fn mount(addr: SocketAddr, _name: &str) -> anyhow::Result<Mounted> {
    // Le client WebDAV de Windows accepte http://127.0.0.1:port sans certificat.
    let url = format!("\\\\127.0.0.1@{}\\DavWWWRoot", addr.port());
    let out = run(Command::new("net").args(["use", "*", &url, "/persistent:no"])).await?;
    // « Le lecteur Z: est maintenant connecté à … »
    let letter = out
        .split_whitespace()
        .find(|w| w.len() == 2 && w.ends_with(':'))
        .map(str::to_owned);
    let location = letter
        .clone()
        .map(|l| format!("{l}\\"))
        .unwrap_or_else(|| url.clone());
    Ok(Mounted {
        path: Some(PathBuf::from(&location)),
        location,
        url: letter.unwrap_or(url),
    })
}

#[cfg(target_os = "windows")]
pub async fn unmount(m: &Mounted) -> anyhow::Result<()> {
    run(Command::new("net").args(["use", &m.url, "/delete", "/y"]))
        .await
        .map(|_| ())
}

#[cfg(target_os = "macos")]
fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect()
}

/// Ouvre le lecteur dans le gestionnaire de fichiers.
pub fn open(m: &Mounted) {
    let target = m
        .path
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or(m.location.clone());
    if let Err(e) = open::that_detached(&target) {
        tracing::warn!("ouverture de {target} impossible : {e}");
    }
}
