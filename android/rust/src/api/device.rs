//! API exposée à Flutter : identité de l'appareil et appairage.
//!
//! Les types sont volontairement simples (chaînes, entiers) pour que le code
//! Dart généré reste lisible.

use osmolink_core::Identity;
use osmolink_core::identity::StoredIdentity;
use osmolink_core::pairing::PairingOffer;
use osmolink_core::protocol::{PROTOCOL_MAJOR, PROTOCOL_MINOR};

/// Identité persistée côté Android (dans le stockage chiffré de l'app).
pub struct DeviceIdentity {
    pub cert_pem: String,
    pub key_pem: String,
    pub fingerprint: String,
    pub short_fingerprint: String,
}

/// Contenu d'un QR code d'appairage scanné.
pub struct PairingTarget {
    pub name: String,
    pub hosts: Vec<String>,
    pub port: u16,
    pub fingerprint: String,
    pub short_fingerprint: String,
    pub token: String,
}

fn to_dto(identity: &Identity) -> DeviceIdentity {
    let stored = identity.to_stored();
    DeviceIdentity {
        cert_pem: stored.cert_pem,
        key_pem: stored.key_pem,
        fingerprint: identity.fingerprint().to_hex(),
        short_fingerprint: identity.fingerprint().short(),
    }
}

/// Crée une nouvelle identité (premier lancement).
pub fn generate_identity() -> anyhow::Result<DeviceIdentity> {
    Ok(to_dto(&Identity::generate()?))
}

/// Recharge et vérifie une identité enregistrée.
pub fn load_identity(cert_pem: String, key_pem: String) -> anyhow::Result<DeviceIdentity> {
    let identity = Identity::from_stored(&StoredIdentity { cert_pem, key_pem })?;
    Ok(to_dto(&identity))
}

/// Décode le lien `osmolink://pair?...` lu dans un QR code.
pub fn parse_pairing_uri(uri: String) -> anyhow::Result<PairingTarget> {
    let offer = PairingOffer::parse(uri.trim())?;
    Ok(PairingTarget {
        name: offer.name,
        hosts: offer.hosts,
        port: offer.port,
        short_fingerprint: offer.fingerprint.short(),
        fingerprint: offer.fingerprint.to_hex(),
        token: offer.token,
    })
}

#[flutter_rust_bridge::frb(sync)]
pub fn protocol_version() -> String {
    format!("{PROTOCOL_MAJOR}.{PROTOCOL_MINOR}")
}

#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}
