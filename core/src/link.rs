//! Liaison chiffrée entre deux appareils, au-dessus de n'importe quel flux
//! d'octets (TCP en Wi-Fi, RFCOMM en Bluetooth, mémoire dans les tests).
//!
//! Après la poignée de main TLS, chaque côté envoie son [`Hello`]. Ensuite deux
//! tâches tournent : une lit les trames, l'autre écrit en vidant d'abord la file
//! prioritaire, pour qu'un transfert de fichier ne retarde jamais un appel
//! entrant ou une notification.

use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::ServerName;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, watch};
use tokio_rustls::{TlsAcceptor, TlsConnector};

use crate::Error;
use crate::identity::{Fingerprint, Identity};
use crate::pairing::{EXPORTER_LABEL, sas_code};
use crate::protocol::{Hello, Message, PROTOCOL_MAJOR, Priority, read_frame, write_frame};
use crate::tls::{PeerPolicy, SERVER_NAME, client_config, server_config};

const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// Ping envoyé après ce délai sans rien écrire.
const KEEPALIVE: Duration = Duration::from_secs(15);
/// Connexion considérée morte après ce délai sans rien recevoir.
const DEAD_AFTER: Duration = Duration::from_secs(45);
const QUEUE: usize = 64;

/// Ce que l'appareil local présente aux autres.
#[derive(Clone)]
pub struct LocalDevice {
    pub identity: Arc<Identity>,
    pub hello: Hello,
}

/// Envoi de messages vers le pair ; clonable et partageable entre tâches.
#[derive(Clone)]
pub struct LinkSender {
    high: mpsc::Sender<Message>,
    bulk: mpsc::Sender<Message>,
    closed: watch::Sender<bool>,
}

impl LinkSender {
    /// Ferme la connexion (les deux tâches s'arrêtent).
    pub fn close(&self) {
        let _ = self.closed.send(true);
    }

    pub fn is_closed(&self) -> bool {
        *self.closed.borrow()
    }

    /// Attend la fermeture de la connexion.
    pub async fn wait_closed(&self) {
        let mut rx = self.closed.subscribe();
        let _ = rx.wait_for(|c| *c).await;
    }

    pub async fn send(&self, msg: Message) -> Result<(), Error> {
        let queue = match msg.priority() {
            Priority::High => &self.high,
            Priority::Bulk => &self.bulk,
        };
        queue.send(msg).await.map_err(|_| Error::Closed)
    }
}

/// Connexion établie et authentifiée.
pub struct Link {
    pub peer_fingerprint: Fingerprint,
    pub peer: Hello,
    /// Code de vérification de cette session (identique des deux côtés).
    pub sas: String,
    pub sender: LinkSender,
    /// Messages reçus ; se ferme quand la connexion tombe.
    pub incoming: mpsc::Receiver<Message>,
}

/// Côté qui initie la connexion (client TLS).
pub async fn connect<S>(stream: S, local: &LocalDevice, policy: PeerPolicy) -> Result<Link, Error>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let connector = TlsConnector::from(Arc::new(client_config(&local.identity, policy)?));
    let name = ServerName::try_from(SERVER_NAME).expect("nom valide");
    let tls = connector.connect(name, stream).await?;
    let conn = tls.get_ref().1;
    let fp = peer_fingerprint(conn.peer_certificates())?;
    let exporter = conn.export_keying_material([0u8; 32], EXPORTER_LABEL, None)?;
    establish(tls, fp, exporter, local).await
}

/// Côté qui attend la connexion (serveur TLS).
pub async fn accept<S>(stream: S, local: &LocalDevice, policy: PeerPolicy) -> Result<Link, Error>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let acceptor = TlsAcceptor::from(Arc::new(server_config(&local.identity, policy)?));
    let tls = acceptor.accept(stream).await?;
    let conn = tls.get_ref().1;
    let fp = peer_fingerprint(conn.peer_certificates())?;
    let exporter = conn.export_keying_material([0u8; 32], EXPORTER_LABEL, None)?;
    establish(tls, fp, exporter, local).await
}

fn peer_fingerprint(
    certs: Option<&[rustls::pki_types::CertificateDer<'_>]>,
) -> Result<Fingerprint, Error> {
    let cert = certs.and_then(|c| c.first()).ok_or(Error::Protocol(
        "le pair n'a pas présenté de certificat".into(),
    ))?;
    Ok(Fingerprint::of(cert))
}

async fn establish<T>(
    mut tls: T,
    fp: Fingerprint,
    exporter: [u8; 32],
    local: &LocalDevice,
) -> Result<Link, Error>
where
    T: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    write_frame(&mut tls, &Message::Hello(local.hello.clone())).await?;
    let peer = match tokio::time::timeout(HELLO_TIMEOUT, read_frame(&mut tls)).await {
        Err(_) => return Err(Error::Timeout),
        Ok(Ok(Some(Message::Hello(h)))) => h,
        Ok(Ok(_)) => return Err(Error::Protocol("Hello attendu".into())),
        Ok(Err(e)) => return Err(e),
    };
    if peer.protocol_major != PROTOCOL_MAJOR {
        return Err(Error::Protocol(format!(
            "protocole v{} incompatible avec v{PROTOCOL_MAJOR}",
            peer.protocol_major
        )));
    }

    let (mut reader, mut writer) = tokio::io::split(tls);
    let (high_tx, mut high_rx) = mpsc::channel::<Message>(QUEUE);
    let (bulk_tx, mut bulk_rx) = mpsc::channel::<Message>(QUEUE);
    let (in_tx, in_rx) = mpsc::channel::<Message>(QUEUE);

    let (closed_tx, mut closed_rx) = watch::channel(false);

    tokio::spawn(async move {
        loop {
            let msg = tokio::select! {
                biased;
                _ = closed_rx.wait_for(|c| *c) => break,
                Some(m) = high_rx.recv() => m,
                Some(m) = bulk_rx.recv() => m,
                _ = tokio::time::sleep(KEEPALIVE) => Message::Ping { nonce: 0 },
            };
            if let Err(e) = write_frame(&mut writer, &msg).await {
                tracing::debug!("écriture interrompue : {e}");
                break;
            }
        }
        let _ = tokio::io::AsyncWriteExt::shutdown(&mut writer).await;
    });

    let pong = high_tx.clone();
    let reader_closed = closed_tx.clone();
    tokio::spawn(async move {
        let mut closed = reader_closed.subscribe();
        loop {
            let frame = tokio::select! {
                _ = closed.wait_for(|c| *c) => break,
                r = tokio::time::timeout(DEAD_AFTER, read_frame(&mut reader)) => r,
            };
            match frame {
                Err(_) => {
                    tracing::debug!("pair silencieux, connexion abandonnée");
                    break;
                }
                Ok(Ok(Some(Message::Ping { nonce }))) => {
                    let _ = pong.send(Message::Pong { nonce }).await;
                }
                Ok(Ok(Some(Message::Unknown))) => {}
                Ok(Ok(Some(m))) => {
                    if in_tx.send(m).await.is_err() {
                        break;
                    }
                }
                Ok(Ok(None)) => break,
                Ok(Err(e)) => {
                    tracing::debug!("lecture interrompue : {e}");
                    break;
                }
            }
        }
        let _ = reader_closed.send(true);
    });

    Ok(Link {
        peer_fingerprint: fp,
        peer,
        sas: sas_code(&exporter),
        sender: LinkSender {
            high: high_tx,
            bulk: bulk_tx,
            closed: closed_tx,
        },
        incoming: in_rx,
    })
}
