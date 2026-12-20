//! Appareils appairés : liste des empreintes de confiance, persistée en JSON.

use std::collections::BTreeMap;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use crate::identity::{DeviceKind, Fingerprint};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedDevice {
    pub fingerprint: Fingerprint,
    pub name: String,
    pub kind: DeviceKind,
    /// Horodatage Unix (secondes) de l'appairage.
    pub paired_at: u64,
    /// Dernières adresses `ip:port` où l'appareil a été joint (plus récente en tête).
    #[serde(default)]
    pub addresses: Vec<String>,
}

/// Magasin de confiance partagé entre les connexions (lecture concurrente).
#[derive(Default)]
pub struct TrustStore {
    devices: RwLock<BTreeMap<Fingerprint, PairedDevice>>,
}

impl TrustStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_trusted(&self, fp: &Fingerprint) -> bool {
        self.devices.read().expect("verrou").contains_key(fp)
    }

    pub fn get(&self, fp: &Fingerprint) -> Option<PairedDevice> {
        self.devices.read().expect("verrou").get(fp).cloned()
    }

    pub fn add(&self, device: PairedDevice) {
        self.devices
            .write()
            .expect("verrou")
            .insert(device.fingerprint, device);
    }

    /// Mémorise une adresse qui a fonctionné (en tête, sans doublon, 4 max).
    pub fn remember_address(&self, fp: &Fingerprint, addr: &str) -> bool {
        let mut devices = self.devices.write().expect("verrou");
        let Some(d) = devices.get_mut(fp) else {
            return false;
        };
        if d.addresses.first().map(String::as_str) == Some(addr) {
            return false;
        }
        d.addresses.retain(|a| a != addr);
        d.addresses.insert(0, addr.to_owned());
        d.addresses.truncate(4);
        true
    }

    pub fn remove(&self, fp: &Fingerprint) -> bool {
        self.devices.write().expect("verrou").remove(fp).is_some()
    }

    pub fn list(&self) -> Vec<PairedDevice> {
        self.devices
            .read()
            .expect("verrou")
            .values()
            .cloned()
            .collect()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self.list()).expect("sérialisation JSON")
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        let list: Vec<PairedDevice> = serde_json::from_str(json)?;
        let store = Self::new();
        for d in list {
            store.add(d);
        }
        Ok(store)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_roundtrip() {
        let store = TrustStore::new();
        store.add(PairedDevice {
            fingerprint: Fingerprint([7; 32]),
            name: "Pixel".into(),
            kind: DeviceKind::Phone,
            paired_at: 1,
            addresses: vec!["192.168.1.2:47120".into()],
        });
        let back = TrustStore::from_json(&store.to_json()).unwrap();
        assert_eq!(back.list(), store.list());
        assert!(back.is_trusted(&Fingerprint([7; 32])));
    }
}
