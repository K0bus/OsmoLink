//! Pare-feu du système : vérifie que le téléphone peut joindre le port
//! d'OsmoLink et, seulement quand l'utilisateur clique sur le bouton prévu,
//! l'autorise (le système demande alors le mot de passe administrateur).
//! La vérification ne doit jamais déclencher de demande de mot de passe.

// macOS : pas de réglage automatique ; Windows : pas d'état « inconnu ».
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::process::{Command, Stdio};

/// Ports à ouvrir : connexion chiffrée et découverte mDNS.
const TCP_PORT: u16 = osmolink_core::DEFAULT_PORT;
const MDNS_PORT: u16 = 5353;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Aucun pare-feu actif, ou le port est déjà autorisé.
    Open,
    /// Le pare-feu bloque le port ; `open()` peut l'autoriser.
    Blocked,
    /// Pare-feu actif dont on ne peut pas lire les règles sans droits (ufw).
    Unknown,
}

fn run(cmd: &str, args: &[&str]) -> Option<std::process::Output> {
    Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()
}

fn ok(cmd: &str, args: &[&str]) -> bool {
    run(cmd, args).is_some_and(|o| o.status.success())
}

#[cfg(target_os = "linux")]
fn firewalld_zones() -> Option<Vec<String>> {
    // Pas `firewall-cmd --state` : firewalld exige le droit `config` (donc
    // le mot de passe administrateur) pour toute méthode qui n'en déclare
    // pas d'autre, et c'est le cas de la lecture de son état.
    if !ok("systemctl", &["is-active", "--quiet", "firewalld"]) {
        return None;
    }
    let out = run("firewall-cmd", &["--get-active-zones"])?;
    // Une zone par ligne, suivie de lignes indentées (interfaces, sources).
    let mut zones: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| !l.starts_with(char::is_whitespace) && !l.trim().is_empty())
        .map(|l| l.split_whitespace().next().unwrap_or_default().to_owned())
        .collect();
    if zones.is_empty()
        && let Some(o) = run("firewall-cmd", &["--get-default-zone"])
    {
        zones.push(String::from_utf8_lossy(&o.stdout).trim().to_owned());
    }
    Some(zones)
}

/// Vrai si polkit accorde l'action à ce processus sans demander de mot de
/// passe. `pkcheck` sans `--allow-user-interaction` n'affiche jamais rien.
#[cfg(target_os = "linux")]
fn polkit_allows(action: &str) -> bool {
    ok(
        "pkcheck",
        &[
            "--action-id",
            action,
            "--process",
            &std::process::id().to_string(),
        ],
    )
}

#[cfg(target_os = "linux")]
fn ufw_active() -> bool {
    ok("systemctl", &["is-active", "--quiet", "ufw"])
}

pub fn check() -> State {
    #[cfg(target_os = "linux")]
    {
        if ok("systemctl", &["is-active", "--quiet", "firewalld"]) {
            // Lire les ports ouverts exige l'action polkit `config.info` :
            // libre avec la politique « desktop » de firewalld, mais soumise
            // au mot de passe avec la politique « server » (Fedora, Nobara…).
            // On demande d'abord à polkit, sans interaction, si la lecture
            // passera sans mot de passe ; sinon on ne lit rien.
            if !polkit_allows("org.fedoraproject.FirewallD1.config.info") {
                return State::Unknown;
            }
            let Some(zones) = firewalld_zones() else {
                return State::Unknown;
            };
            let port = format!("--query-port={TCP_PORT}/tcp");
            let open = zones
                .iter()
                .all(|z| ok("firewall-cmd", &[&format!("--zone={z}"), &port]));
            return if open { State::Open } else { State::Blocked };
        }
        if ufw_active() {
            return State::Unknown;
        }
        State::Open
    }
    #[cfg(windows)]
    {
        if ok(
            "netsh",
            &["advfirewall", "firewall", "show", "rule", "name=OsmoLink"],
        ) {
            State::Open
        } else {
            State::Blocked
        }
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        // macOS demande lui-même l'autorisation au premier lancement.
        State::Open
    }
}

/// Autorise OsmoLink dans le pare-feu ; bloque jusqu'à la réponse de
/// l'utilisateur à la demande de mot de passe.
pub fn open() -> anyhow::Result<()> {
    #[cfg(target_os = "linux")]
    {
        let script = if let Some(zones) = firewalld_zones() {
            let mut s = String::new();
            for z in zones {
                anyhow::ensure!(
                    z.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)),
                    "zone de pare-feu inattendue"
                );
                for (port, proto) in [(TCP_PORT, "tcp"), (MDNS_PORT, "udp")] {
                    s += &format!(
                        "firewall-cmd --permanent --zone={z} --add-port={port}/{proto} && \
                         firewall-cmd --zone={z} --add-port={port}/{proto} && "
                    );
                }
            }
            s + "true"
        } else if ufw_active() {
            format!("ufw allow {TCP_PORT}/tcp && ufw allow {MDNS_PORT}/udp")
        } else {
            return Ok(());
        };
        let status = Command::new("pkexec")
            .args(["sh", "-c", &script])
            .stdin(Stdio::null())
            .status()?;
        match status.code() {
            Some(0) => Ok(()),
            // 126 : l'utilisateur a fermé la demande ; 127 : refusé.
            Some(126) | Some(127) => anyhow::bail!("autorisation refusée"),
            _ => anyhow::bail!("le pare-feu n'a pas accepté la règle"),
        }
    }
    #[cfg(windows)]
    {
        let rule = |proto: &str, port: u16| {
            format!(
                "Start-Process netsh -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList \
                 'advfirewall firewall add rule name=OsmoLink dir=in action=allow \
                 protocol={proto} localport={port} profile=private,domain'"
            )
        };
        let script = format!("{}; {}", rule("TCP", TCP_PORT), rule("UDP", MDNS_PORT));
        let status = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .status()?;
        anyhow::ensure!(
            status.success() && check() == State::Open,
            "autorisation refusée"
        );
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    Ok(())
}
