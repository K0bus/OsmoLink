//! Découverte sur le réseau local (mDNS / DNS-SD).
//!
//! Le PC s'annonce sous `_osmolink._tcp.local.` avec son empreinte en TXT ;
//! le téléphone écoute ces annonces pour retrouver ses PC appairés même quand
//! leur adresse IP change.

use std::net::SocketAddr;

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use tokio::sync::mpsc;

use crate::Error;
use crate::identity::Fingerprint;

pub const SERVICE_TYPE: &str = "_osmolink._tcp.local.";

#[derive(Clone, Debug)]
pub struct Found {
    pub fingerprint: Fingerprint,
    pub name: String,
    pub addresses: Vec<SocketAddr>,
}

fn mdns_err(e: mdns_sd::Error) -> Error {
    Error::Protocol(format!("mDNS : {e}"))
}

/// Annonce cet appareil. L'annonce dure tant que le démon est vivant.
pub fn advertise(name: &str, fp: &Fingerprint, port: u16) -> Result<ServiceDaemon, Error> {
    let daemon = ServiceDaemon::new().map_err(mdns_err)?;
    let instance = format!("{name} {}", fp.short());
    let host = format!("osmolink-{}.local.", &fp.to_hex()[..12]);
    let props = [
        ("fp", fp.to_hex()),
        ("n", name.to_owned()),
        ("v", "1".to_owned()),
    ];
    let info = ServiceInfo::new(SERVICE_TYPE, &instance, &host, "", port, &props[..])
        .map_err(mdns_err)?
        .enable_addr_auto();
    daemon.register(info).map_err(mdns_err)?;
    Ok(daemon)
}

/// Écoute les annonces ; chaque appareil résolu est envoyé dans le canal.
pub fn browse() -> Result<(ServiceDaemon, mpsc::UnboundedReceiver<Found>), Error> {
    let daemon = ServiceDaemon::new().map_err(mdns_err)?;
    let rx = daemon.browse(SERVICE_TYPE).map_err(mdns_err)?;
    let (tx, out) = mpsc::unbounded_channel();
    std::thread::Builder::new()
        .name("osmolink-mdns".into())
        .spawn(move || {
            while let Ok(event) = rx.recv() {
                if let ServiceEvent::ServiceResolved(info) = event {
                    let Some(fp) = info
                        .get_property_val_str("fp")
                        .and_then(|h| Fingerprint::from_hex(h).ok())
                    else {
                        continue;
                    };
                    let port = info.get_port();
                    let mut addresses: Vec<SocketAddr> = info
                        .get_addresses()
                        .iter()
                        .map(|ip| SocketAddr::new(ip.to_ip_addr(), port))
                        .collect();
                    addresses.sort_by_key(|a| !a.is_ipv4()); // IPv4 d'abord
                    let found = Found {
                        fingerprint: fp,
                        name: info
                            .get_property_val_str("n")
                            .unwrap_or_default()
                            .to_owned(),
                        addresses,
                    };
                    if tx.send(found).is_err() {
                        break;
                    }
                }
            }
        })
        .map_err(Error::Io)?;
    Ok((daemon, out))
}
