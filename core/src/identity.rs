//! Identité d'un appareil : paire de clés Ed25519 et certificat auto-signé.
//!
//! L'empreinte SHA-256 du certificat (DER) identifie l'appareil de façon
//! stable ; c'est elle qui est épinglée lors de l'appairage.

use std::fmt;

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::Error;

/// Empreinte SHA-256 d'un certificat.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Fingerprint(#[serde(with = "hex_32")] pub [u8; 32]);

impl Fingerprint {
    pub fn of(cert_der: &[u8]) -> Self {
        Self(Sha256::digest(cert_der).into())
    }

    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    pub fn from_hex(s: &str) -> Result<Self, Error> {
        let bytes = hex::decode(s).map_err(|_| Error::Invalid("empreinte hexadécimale"))?;
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| Error::Invalid("longueur d'empreinte"))?;
        Ok(Self(arr))
    }

    /// Forme courte lisible, ex. `3F2A-91C0`, pour l'affichage uniquement.
    pub fn short(&self) -> String {
        let h = hex::encode_upper(&self.0[..4]);
        format!("{}-{}", &h[..4], &h[4..])
    }
}

impl fmt::Debug for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fingerprint({})", self.short())
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

mod hex_32 {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(v: &[u8; 32], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&hex::encode(v))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 32], D::Error> {
        let s = String::deserialize(d)?;
        let v = hex::decode(&s).map_err(D::Error::custom)?;
        v.try_into()
            .map_err(|_| D::Error::custom("empreinte de 32 octets attendue"))
    }
}

/// Type d'appareil, utilisé pour l'icône et les capacités par défaut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    Phone,
    Tablet,
    Desktop,
    Laptop,
}

/// Identité locale complète (contient la clé privée : ne jamais l'envoyer).
#[derive(Clone)]
pub struct Identity {
    cert_der: CertificateDer<'static>,
    key_der: Vec<u8>,
    fingerprint: Fingerprint,
}

/// Forme persistée de l'identité (PEM).
#[derive(Serialize, Deserialize)]
pub struct StoredIdentity {
    pub cert_pem: String,
    pub key_pem: String,
}

impl Identity {
    /// Génère une nouvelle identité Ed25519.
    pub fn generate() -> Result<Self, Error> {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ED25519)?;
        let mut params = rcgen::CertificateParams::new(vec!["osmolink.local".to_owned()])?;
        params
            .distinguished_name
            .push(rcgen::DnType::CommonName, "OsmoLink device");
        params.not_before = rcgen::date_time_ymd(2024, 1, 1);
        params.not_after = rcgen::date_time_ymd(2124, 1, 1);
        let cert = params.self_signed(&key)?;
        Ok(Self::from_parts(cert.der().to_vec(), key.serialize_der()))
    }

    fn from_parts(cert_der: Vec<u8>, key_der: Vec<u8>) -> Self {
        let fingerprint = Fingerprint::of(&cert_der);
        Self {
            cert_der: CertificateDer::from(cert_der),
            key_der,
            fingerprint,
        }
    }

    pub fn fingerprint(&self) -> Fingerprint {
        self.fingerprint
    }

    pub fn cert_der(&self) -> CertificateDer<'static> {
        self.cert_der.clone()
    }

    pub fn key_der(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key_der.clone()))
    }

    pub fn to_stored(&self) -> StoredIdentity {
        StoredIdentity {
            cert_pem: pem_encode("CERTIFICATE", &self.cert_der),
            key_pem: pem_encode("PRIVATE KEY", &self.key_der),
        }
    }

    pub fn from_stored(s: &StoredIdentity) -> Result<Self, Error> {
        let cert = pem_decode("CERTIFICATE", &s.cert_pem)?;
        let key = pem_decode("PRIVATE KEY", &s.key_pem)?;
        // Vérifie que la clé est exploitable avant de l'accepter.
        rcgen::KeyPair::try_from(key.as_slice())?;
        Ok(Self::from_parts(cert, key))
    }
}

fn pem_encode(label: &str, der: &[u8]) -> String {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(der);
    let mut out = format!("-----BEGIN {label}-----\n");
    for line in b64.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(line).expect("base64 est ASCII"));
        out.push('\n');
    }
    out.push_str(&format!("-----END {label}-----\n"));
    out
}

fn pem_decode(label: &str, pem: &str) -> Result<Vec<u8>, Error> {
    use base64::Engine;
    let begin = format!("-----BEGIN {label}-----");
    let end = format!("-----END {label}-----");
    let start = pem.find(&begin).ok_or(Error::Invalid("PEM"))? + begin.len();
    let stop = pem.find(&end).ok_or(Error::Invalid("PEM"))?;
    let body: String = pem[start..stop].split_whitespace().collect();
    base64::engine::general_purpose::STANDARD
        .decode(body)
        .map_err(|_| Error::Invalid("PEM base64"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_pem_keeps_fingerprint() {
        let id = Identity::generate().unwrap();
        let back = Identity::from_stored(&id.to_stored()).unwrap();
        assert_eq!(id.fingerprint(), back.fingerprint());
    }

    #[test]
    fn fingerprint_hex_roundtrip() {
        let id = Identity::generate().unwrap();
        let fp = id.fingerprint();
        assert_eq!(Fingerprint::from_hex(&fp.to_hex()).unwrap(), fp);
        assert_eq!(fp.short().len(), 9);
    }
}
