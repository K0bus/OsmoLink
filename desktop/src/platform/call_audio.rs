//! Routage du son d'un appel (Linux, PipeWire) une fois le PC connecté en
//! mains-libres au téléphone : voix du correspondant → haut-parleurs du PC,
//! micro du PC → téléphone.
//!
//! Selon la version de WirePlumber, les nœuds Bluetooth d'un téléphone sont
//! soit des flux (reliés automatiquement aux périphériques par défaut), soit
//! des périphériques : dans ce cas on les relie nous-mêmes avec `pw-loopback`.

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Liaisons actives ; les coupe en étant libéré.
pub struct Routing {
    children: Vec<Child>,
}

impl Drop for Routing {
    fn drop(&mut self) {
        for c in &mut self.children {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

struct Node {
    name: String,
    class: String,
}

/// Nœuds PipeWire du téléphone (`api.bluez5.address`).
fn nodes(address: &str) -> Vec<Node> {
    let Ok(out) = Command::new("pw-dump").stderr(Stdio::null()).output() else {
        return Vec::new();
    };
    let Ok(all) = serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout) else {
        return Vec::new();
    };
    let want = address.to_uppercase();
    all.iter()
        .filter(|o| o["type"] == "PipeWire:Interface:Node")
        .filter_map(|o| {
            let p = &o["info"]["props"];
            let addr = p["api.bluez5.address"].as_str()?.to_uppercase();
            (addr == want).then(|| Node {
                name: p["node.name"].as_str().unwrap_or_default().to_owned(),
                class: p["media.class"].as_str().unwrap_or_default().to_owned(),
            })
        })
        .collect()
}

/// Attend l'apparition des nœuds du téléphone (jusqu'à `wait`) et les relie
/// aux périphériques par défaut si WirePlumber ne le fait pas.
pub fn route(address: &str, wait: Duration) -> Routing {
    let start = Instant::now();
    let mut found = nodes(address);
    while found.is_empty() && start.elapsed() < wait {
        std::thread::sleep(Duration::from_millis(300));
        found = nodes(address);
    }
    let mut children = Vec::new();
    for n in found {
        let args: Option<[String; 4]> = match n.class.as_str() {
            // Voix du correspondant → sortie par défaut.
            "Audio/Source" => Some([
                "--capture".into(),
                n.name.clone(),
                "--name".into(),
                "osmolink-call-in".into(),
            ]),
            // Micro par défaut → téléphone.
            "Audio/Sink" => Some([
                "--playback".into(),
                n.name.clone(),
                "--name".into(),
                "osmolink-call-out".into(),
            ]),
            // Flux : WirePlumber s'en occupe.
            _ => None,
        };
        let Some(args) = args else { continue };
        match Command::new("pw-loopback")
            .args(args)
            .args(["--latency", "40"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => children.push(c),
            Err(e) => tracing::warn!("pw-loopback : {e}"),
        }
    }
    Routing { children }
}
