//! Fichiers locaux de l'application : identité, appareils appairés, préférences.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context;
use osmolink_core::Identity;
use osmolink_core::identity::StoredIdentity;
use serde::{Deserialize, Serialize};

pub fn project_dirs() -> anyhow::Result<directories::ProjectDirs> {
    directories::ProjectDirs::from("dev", "osmolink", "OsmoLink")
        .context("dossier de configuration introuvable")
}

/// Charge l'identité de ce PC, ou la crée au premier lancement.
pub fn load_or_create_identity(dir: &Path) -> anyhow::Result<Identity> {
    let path = dir.join("identity.json");
    if let Ok(text) = fs::read_to_string(&path) {
        let stored: StoredIdentity = serde_json::from_str(&text)?;
        return Ok(Identity::from_stored(&stored)?);
    }
    let identity = Identity::generate()?;
    fs::create_dir_all(dir)?;
    write_private(&path, &serde_json::to_string_pretty(&identity.to_stored())?)?;
    tracing::info!("nouvelle identité {}", identity.fingerprint().short());
    Ok(identity)
}

/// Écrit un fichier lisible uniquement par l'utilisateur (clé privée).
fn write_private(path: &Path, content: &str) -> anyhow::Result<()> {
    fs::write(path, content)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 0 = système, 1 = clair, 2 = sombre.
    pub theme_mode: i32,
    pub reduce_motion: bool,
    pub clipboard_auto: bool,
    pub show_notifications: bool,
    /// Notifications du système (KDE, GNOME, Windows…) au lieu de celles
    /// d'OsmoLink.
    pub system_notifications: bool,
    pub start_hidden: bool,
    /// Dossier des fichiers reçus ; vide = dossier Téléchargements.
    pub downloads_dir: Option<PathBuf>,
    /// Range les numéros inconnus jamais répondus dans « Filtrés ».
    pub filter_unknown: bool,
    /// Numéros marqués indésirables, et ceux sortis des indésirables.
    pub spam_numbers: Vec<String>,
    pub not_spam_numbers: Vec<String>,
    /// Connecte le PC en mains-libres pendant les appels (Linux).
    pub call_audio_auto: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme_mode: 0,
            reduce_motion: false,
            clipboard_auto: true,
            show_notifications: true,
            system_notifications: false,
            start_hidden: false,
            downloads_dir: None,
            filter_unknown: true,
            spam_numbers: Vec::new(),
            not_spam_numbers: Vec::new(),
            call_audio_auto: true,
        }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Self {
        let mut s: Self = fs::read_to_string(dir.join("settings.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        s.theme_mode = s.theme_mode.clamp(0, 2);
        s
    }

    pub fn save(&self, dir: &Path) -> anyhow::Result<()> {
        fs::create_dir_all(dir)?;
        fs::write(
            dir.join("settings.json"),
            serde_json::to_string_pretty(self)?,
        )?;
        Ok(())
    }

    pub fn downloads(&self) -> PathBuf {
        self.downloads_dir.clone().unwrap_or_else(|| {
            directories::UserDirs::new()
                .and_then(|u| u.download_dir().map(|d| d.to_owned()))
                .unwrap_or_else(std::env::temp_dir)
                .join("OsmoLink")
        })
    }
}
