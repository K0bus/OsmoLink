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
    if !ok("firewall-cmd", &["--state"]) {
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

#[cfg(target_os = "linux")]
fn ufw_active() -> bool {
    ok("systemctl", &["is-active", "--quiet", "ufw"])
}

pub fn check() -> State {
    #[cfg(target_os = "linux")]
    {
        if let Some(zones) = firewalld_zones() {
            // On lit la configuration permanente : firewalld la donne sans
            // droits, alors que la lecture des règles actives exige souvent
            // le mot de passe administrateur (politique polkit « server »
            // de Fedora et dérivées). `open()` écrit les deux.
            let port = format!("--query-port={TCP_PORT}/tcp");
            let open = zones.iter().all(|z| {
                ok(
                    "firewall-cmd",
                    &["--permanent", &format!("--zone={z}"), &port],
                )
            });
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
