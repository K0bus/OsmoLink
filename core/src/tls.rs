//! TLS 1.3 mutuel avec épinglage d'empreintes.
//!
//! Il n'y a pas d'autorité de certification : chaque appareil présente son
//! certificat auto-signé. La signature de la poignée de main est vérifiée
//! normalement (preuve de possession de la clé), puis l'empreinte du
//! certificat est comparée au magasin de confiance. En mode appairage, une
//! empreinte inconnue est acceptée provisoirement : la confiance est établie
//! ensuite par le QR code ou le code de vérification (SAS).

use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName, SignatureScheme};

use crate::Error;
use crate::identity::{Fingerprint, Identity};
use crate::trust::TrustStore;

/// Nom de serveur fictif : l'identité est portée par l'empreinte, pas par le nom.
pub const SERVER_NAME: &str = "osmolink.local";

/// Qui accepter en face.
#[derive(Clone)]
pub enum PeerPolicy {
    /// Uniquement les appareils déjà appairés.
    Trusted(Arc<TrustStore>),
    /// Uniquement cette empreinte (ex. lue dans un QR code).
    Exactly(Fingerprint),
    /// N'importe qui : uniquement pendant une demande d'appairage.
    Pairing,
}

impl PeerPolicy {
    fn allows(&self, fp: &Fingerprint) -> bool {
        match self {
            PeerPolicy::Trusted(store) => store.is_trusted(fp),
            PeerPolicy::Exactly(expected) => expected == fp,
            PeerPolicy::Pairing => true,
        }
    }
}

/// Fournisseur `ring` : compile simplement pour Android (pas de CMake) et
/// supporte Ed25519. À remplacer par aws-lc-rs pour l'échange de clés
/// post-quantique quand la chaîne de build Android le permettra.
#[allow(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

#[derive(Debug)]
struct PinnedVerifier {
    policy: PolicyDebug,
    algs: WebPkiSupportedAlgorithms,
}

/// Enveloppe pour satisfaire `Debug` sans exposer le magasin.
struct PolicyDebug(PeerPolicy);

impl std::fmt::Debug for PolicyDebug {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PeerPolicy")
    }
}

impl PinnedVerifier {
    fn new(policy: PeerPolicy) -> Self {
        Self {
            policy: PolicyDebug(policy),
            algs: provider().signature_verification_algorithms,
        }
    }

    fn check(
        &self,
        cert: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
    ) -> Result<(), rustls::Error> {
        if !intermediates.is_empty() {
            return Err(rustls::Error::General(
                "chaîne de certificats inattendue".into(),
            ));
        }
        if self.policy.0.allows(&Fingerprint::of(cert)) {
            Ok(())
        } else {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ))
        }
    }
}

impl ServerCertVerifier for PinnedVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        self.check(end_entity, intermediates)?;
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.2 refusé".into()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, cert, dss, &self.algs)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algs.supported_schemes()
    }
}

impl ClientCertVerifier for PinnedVerifier {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        self.check(end_entity, intermediates)?;
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.2 refusé".into()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, cert, dss, &self.algs)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algs.supported_schemes()
    }
}

pub fn client_config(
    identity: &Identity,
    policy: PeerPolicy,
) -> Result<rustls::ClientConfig, Error> {
    let cfg = rustls::ClientConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PinnedVerifier::new(policy)))
        .with_client_auth_cert(vec![identity.cert_der()], identity.key_der())?;
    Ok(cfg)
}

pub fn server_config(
    identity: &Identity,
    policy: PeerPolicy,
) -> Result<rustls::ServerConfig, Error> {
    let cfg = rustls::ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_client_cert_verifier(Arc::new(PinnedVerifier::new(policy)))
        .with_single_cert(vec![identity.cert_der()], identity.key_der())?;
    Ok(cfg)
}
