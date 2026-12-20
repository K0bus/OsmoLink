//! Cœur d'OsmoLink : identité, protocole, liaison chiffrée et appairage.
//!
//! Ce crate est partagé tel quel par l'application desktop et, via
//! flutter_rust_bridge, par l'application Android.

pub mod discovery;
pub mod engine;
pub mod identity;
pub mod link;
pub mod pairing;
pub mod protocol;
pub mod tls;
pub mod trust;
pub mod webdav;

pub use engine::{Engine, EngineConfig, Event, PeerInfo};
pub use identity::{DeviceKind, Fingerprint, Identity};
pub use link::{Link, LinkSender, LocalDevice, accept, connect};
pub use protocol::{Capability, Hello, Message};
pub use tls::PeerPolicy;
pub use trust::{PairedDevice, TrustStore};

/// Port TCP par défaut (plage non assignée par l'IANA).
pub const DEFAULT_PORT: u16 = 47120;

/// UUID du service Bluetooth RFCOMM d'OsmoLink (même valeur sur Android).
pub const BLUETOOTH_UUID: &str = "7a4e1b2c-9d3f-4e8a-b5c6-0f1e2d3c4b5a";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("entrée/sortie : {0}")]
    Io(#[from] std::io::Error),
    #[error("TLS : {0}")]
    Tls(#[from] rustls::Error),
    #[error("certificat : {0}")]
    Cert(#[from] rcgen::Error),
    #[error("encodage : {0}")]
    Codec(String),
    #[error("donnée invalide : {0}")]
    Invalid(&'static str),
    #[error("protocole : {0}")]
    Protocol(String),
    #[error("délai dépassé")]
    Timeout,
    #[error("{0}")]
    Unreachable(String),
    #[error("connexion fermée")]
    Closed,
}
