//! Appairage : offre par QR code et code de vérification court (SAS).
//!
//! Deux façons d'établir la confiance :
//! - **QR code** affiché par le PC : il contient l'empreinte complète du PC et
//!   un jeton à usage unique. Le téléphone n'accepte que cette empreinte, puis
//!   présente le jeton : chaque côté a la preuve de l'identité de l'autre.
//! - **Code à 6 chiffres** : dérivé des secrets de la session TLS (exporter).
//!   Un intermédiaire aurait deux sessions différentes, donc des codes
//!   différents ; l'utilisateur confirme que les deux écrans affichent le même.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::Error;
use crate::identity::Fingerprint;

pub const EXPORTER_LABEL: &[u8] = b"EXPORTER-osmolink-pairing-sas";
const URI_PREFIX: &str = "osmolink://pair?";

/// Code de vérification à 6 chiffres, affiché `123 456`.
pub fn sas_code(exporter: &[u8; 32]) -> String {
    let h = Sha256::digest(exporter);
    let n = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}

/// Jeton à usage unique de 128 bits, encodé en hexadécimal.
pub fn new_token() -> String {
    hex::encode(rand::random::<[u8; 16]>())
}

/// Comparaison en temps constant des jetons.
pub fn token_matches(expected: &str, given: &str) -> bool {
    let (a, b) = (expected.as_bytes(), given.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Contenu du QR code d'appairage.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingOffer {
    pub name: String,
    pub hosts: Vec<String>,
    pub port: u16,
    pub fingerprint: Fingerprint,
    pub token: String,
}

impl PairingOffer {
    pub fn to_uri(&self) -> String {
        let mut q = vec![
            ("v".to_owned(), "1".to_owned()),
            ("n".to_owned(), self.name.clone()),
            ("p".to_owned(), self.port.to_string()),
            ("fp".to_owned(), self.fingerprint.to_hex()),
            ("t".to_owned(), self.token.clone()),
        ];
        for h in &self.hosts {
            q.push(("h".to_owned(), h.clone()));
        }
        let parts: Vec<String> = q
            .iter()
            .map(|(k, v)| format!("{k}={}", percent_encode(v)))
            .collect();
        format!("{URI_PREFIX}{}", parts.join("&"))
    }

    pub fn parse(uri: &str) -> Result<Self, Error> {
        let query = uri
            .strip_prefix(URI_PREFIX)
            .ok_or(Error::Invalid("lien d'appairage"))?;
        let (mut name, mut port, mut fp, mut token, mut hosts, mut version) =
            (None, None, None, None, Vec::new(), None);
        for pair in query.split('&') {
            let (k, v) = pair
                .split_once('=')
                .ok_or(Error::Invalid("lien d'appairage"))?;
            let v = percent_decode(v)?;
            match k {
                "v" => version = Some(v),
                "n" => name = Some(v),
                "p" => port = Some(v.parse().map_err(|_| Error::Invalid("port"))?),
                "fp" => fp = Some(Fingerprint::from_hex(&v)?),
                "t" => token = Some(v),
                "h" => hosts.push(v),
                _ => {} // champs futurs ignorés
            }
        }
        if version.as_deref() != Some("1") {
            return Err(Error::Invalid("version du lien d'appairage"));
        }
        Ok(Self {
            name: name.ok_or(Error::Invalid("nom manquant"))?,
            hosts,
            port: port.ok_or(Error::Invalid("port manquant"))?,
            fingerprint: fp.ok_or(Error::Invalid("empreinte manquante"))?,
            token: token.ok_or(Error::Invalid("jeton manquant"))?,
        })
    }
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn percent_decode(s: &str) -> Result<String, Error> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3).ok_or(Error::Invalid("encodage %"))?;
            out.push(u8::from_str_radix(hex, 16).map_err(|_| Error::Invalid("encodage %"))?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| Error::Invalid("UTF-8"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offer_uri_roundtrip() {
        let offer = PairingOffer {
            name: "PC de Léa & co".into(),
            hosts: vec!["192.168.1.20".into(), "fe80::1%eth0".into()],
            port: 47120,
            fingerprint: Fingerprint([0xAB; 32]),
            token: new_token(),
        };
        let uri = offer.to_uri();
        assert!(uri.starts_with("osmolink://pair?v=1&"));
        assert_eq!(PairingOffer::parse(&uri).unwrap(), offer);
    }

    #[test]
    fn sas_is_six_digits() {
        let code = sas_code(&[1; 32]);
        assert_eq!(code.len(), 7);
        assert_ne!(code, sas_code(&[2; 32]));
    }

    #[test]
    fn token_compare() {
        assert!(token_matches("abcd", "abcd"));
        assert!(!token_matches("abcd", "abce"));
        assert!(!token_matches("abcd", "abc"));
    }
}
