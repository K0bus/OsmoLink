//! Moteur de connexion : appairage, connexions, reconnexion automatique,
//! transferts de fichiers et flux multiplexés.
//!
//! Le PC écoute (`listen`) et s'annonce en mDNS ; le téléphone découvre et se
//! connecte (`discover`). Les applications ne voient que des [`Event`] et
//! envoient des [`Message`] : tout le reste (sécurité, files, reprise) est ici.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, DuplexStream};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, mpsc, oneshot};

use crate::discovery;
use crate::identity::{DeviceKind, Fingerprint, Identity};
use crate::link::{Link, LinkSender, LocalDevice, accept, connect};
use crate::pairing::{PairingOffer, new_token, token_matches};
use crate::protocol::{Capability, FILE_CHUNK, Hello, Message};
use crate::tls::PeerPolicy;
use crate::trust::{PairedDevice, TrustStore};
use crate::{DEFAULT_PORT, Error};

const PAIRING_TIMEOUT: Duration = Duration::from_secs(120);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const RECONNECT_EVERY: Duration = Duration::from_secs(5);
const STREAM_WINDOW: usize = 1 << 20;
const PROGRESS_STEP: u64 = 512 * 1024;

#[derive(Clone)]
pub struct EngineConfig {
    pub hello: Hello,
    /// Dossier où ranger `trust.json`.
    pub data_dir: PathBuf,
    /// Dossier de réception des fichiers.
    pub downloads_dir: PathBuf,
    /// Port d'écoute (PC). `None` côté téléphone.
    pub listen: Option<u16>,
    /// Annonce mDNS (PC).
    pub advertise: bool,
    /// Découverte mDNS et reconnexion automatique (téléphone).
    pub discover: bool,
}

/// Ce que le moteur signale à l'application.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    PeerConnected {
        fingerprint: Fingerprint,
        name: String,
        kind: DeviceKind,
        capabilities: Vec<Capability>,
        address: String,
    },
    PeerDisconnected {
        fingerprint: Fingerprint,
    },
    Message {
        fingerprint: Fingerprint,
        message: Message,
    },
    /// Un appareil inconnu demande l'appairage : l'utilisateur doit comparer
    /// le code puis appeler [`Engine::respond_pairing`].
    PairingRequest {
        fingerprint: Fingerprint,
        name: String,
        kind: DeviceKind,
        sas: String,
    },
    /// Appairage sortant par code : afficher `sas` en attendant l'autre côté.
    PairingCode {
        fingerprint: Fingerprint,
        name: String,
        sas: String,
    },
    Paired {
        device: PairedDevice,
    },
    PairingFailed {
        reason: String,
    },
    Unpaired {
        fingerprint: Fingerprint,
    },
    Discovered {
        fingerprint: Fingerprint,
        name: String,
        addresses: Vec<String>,
        trusted: bool,
    },
    Transfer {
        id: u64,
        fingerprint: Fingerprint,
        name: String,
        incoming: bool,
        done: u64,
        total: u64,
    },
    TransferFinished {
        id: u64,
        fingerprint: Fingerprint,
        name: String,
        incoming: bool,
        path: Option<String>,
        error: Option<String>,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct PeerInfo {
    pub fingerprint: Fingerprint,
    pub hello: Hello,
    pub address: String,
}

type StreamHandler = Arc<dyn Fn(DuplexStream) + Send + Sync>;

struct StreamEntry {
    to_local: mpsc::Sender<Vec<u8>>,
    credit: Arc<Semaphore>,
    accepted: Option<oneshot::Sender<bool>>,
}

struct Peer {
    sender: LinkSender,
    hello: Hello,
    address: String,
    session: u64,
}

struct Inner {
    local: LocalDevice,
    cfg: EngineConfig,
    trust: Arc<TrustStore>,
    events: mpsc::UnboundedSender<Event>,
    peers: Mutex<HashMap<Fingerprint, Peer>>,
    pending_pairings: Mutex<HashMap<Fingerprint, oneshot::Sender<bool>>>,
    token: Mutex<String>,
    discovered: Mutex<HashMap<Fingerprint, Vec<SocketAddr>>>,
    connecting: Mutex<HashSet<Fingerprint>>,
    services: Mutex<HashMap<String, StreamHandler>>,
    streams: Mutex<HashMap<(Fingerprint, u64), StreamEntry>>,
    file_accepts: Mutex<HashMap<u64, oneshot::Sender<bool>>>,
    downloads: Mutex<PathBuf>,
    /// Garde les démons mDNS en vie.
    mdns: Mutex<Vec<mdns_sd::ServiceDaemon>>,
}

/// Poignée clonable sur le moteur.
#[derive(Clone)]
pub struct Engine {
    inner: Arc<Inner>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn random_id() -> u64 {
    rand::random::<u64>() >> 11 // reste exact en f64 (JSON / Dart)
}

/// Ouvre la connexion TCP et traduit les échecs courants en message utile.
async fn dial(addr: SocketAddr) -> Result<TcpStream, Error> {
    match tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(addr)).await {
        Ok(Ok(tcp)) => Ok(tcp),
        Ok(Err(e)) => Err(Error::Unreachable(explain_dial(&e, addr.port()))),
        Err(_) => Err(Error::Unreachable(format!(
            "l'ordinateur ne répond pas ; vérifie que vous êtes sur le même réseau \
             et que son pare-feu autorise le port {} (TCP)",
            addr.port()
        ))),
    }
}

fn explain_dial(e: &std::io::Error, port: u16) -> String {
    use std::io::ErrorKind as K;
    // EACCES (13) et EHOSTUNREACH (113) : réponses typiques d'un pare-feu qui
    // rejette (firewalld renvoie « interdit par l'administrateur »).
    match (e.kind(), e.raw_os_error()) {
        (K::ConnectionRefused, _) => {
            "l'ordinateur refuse la connexion ; vérifie qu'OsmoLink y est ouvert".into()
        }
        (K::PermissionDenied, _) | (K::HostUnreachable, _) | (_, Some(13 | 113)) => format!(
            "l'ordinateur bloque la connexion ; autorise le port {port} (TCP) dans son pare-feu"
        ),
        (K::NetworkUnreachable, _) | (_, Some(101)) => {
            "ordinateur injoignable ; vérifie que vous êtes sur le même réseau".into()
        }
        _ => format!("connexion impossible : {e}"),
    }
}

/// Plus le rang est haut, plus l'échec aide l'utilisateur à corriger.
fn dial_rank(e: &Error) -> u8 {
    match e {
        Error::Unreachable(m) if m.contains("pare-feu") && m.contains("bloque") => 4,
        Error::Unreachable(m) if m.contains("refuse") => 3,
        Error::Unreachable(m) if m.contains("ne répond pas") => 2,
        _ => 1,
    }
}

impl Engine {
    /// Démarre le moteur sur le runtime tokio courant.
    pub fn start(
        cfg: EngineConfig,
        identity: Identity,
    ) -> Result<(Engine, mpsc::UnboundedReceiver<Event>), Error> {
        let trust = std::fs::read_to_string(cfg.data_dir.join("trust.json"))
            .ok()
            .and_then(|t| TrustStore::from_json(&t).ok())
            .unwrap_or_default();
        let (events, rx) = mpsc::unbounded_channel();
        let inner = Arc::new(Inner {
            local: LocalDevice {
                identity: Arc::new(identity),
                hello: cfg.hello.clone(),
            },
            cfg: cfg.clone(),
            trust: Arc::new(trust),
            events,
            peers: Mutex::default(),
            pending_pairings: Mutex::default(),
            token: Mutex::new(new_token()),
            discovered: Mutex::default(),
            connecting: Mutex::default(),
            services: Mutex::default(),
            streams: Mutex::default(),
            file_accepts: Mutex::default(),
            downloads: Mutex::new(cfg.downloads_dir.clone()),
            mdns: Mutex::default(),
        });
        let engine = Engine { inner };

        if let Some(port) = cfg.listen {
            let e = engine.clone();
            tokio::spawn(async move {
                if let Err(err) = e.listen(port).await {
                    tracing::error!("écoute impossible sur le port {port} : {err}");
                }
            });
            if cfg.advertise {
                match discovery::advertise(&cfg.hello.name, &engine.fingerprint(), port) {
                    Ok(d) => engine.inner.mdns.lock().unwrap().push(d),
                    Err(err) => tracing::warn!("annonce mDNS impossible : {err}"),
                }
            }
        }
        if cfg.discover {
            match discovery::browse() {
                Ok((daemon, found)) => {
                    engine.inner.mdns.lock().unwrap().push(daemon);
                    let e = engine.clone();
                    tokio::spawn(e.discovery_loop(found));
                }
                Err(err) => tracing::warn!("découverte mDNS impossible : {err}"),
            }
            let e = engine.clone();
            tokio::spawn(e.reconnect_loop());
        }
        Ok((engine, rx))
    }

    pub fn fingerprint(&self) -> Fingerprint {
        self.inner.local.identity.fingerprint()
    }

    pub fn hello(&self) -> &Hello {
        &self.inner.local.hello
    }

    /// Appareils appairés.
    pub fn paired(&self) -> Vec<PairedDevice> {
        self.inner.trust.list()
    }

    /// Appareils connectés en ce moment.
    pub fn peers(&self) -> Vec<PeerInfo> {
        self.inner
            .peers
            .lock()
            .unwrap()
            .iter()
            .map(|(fp, p)| PeerInfo {
                fingerprint: *fp,
                hello: p.hello.clone(),
                address: p.address.clone(),
            })
            .collect()
    }

    pub fn is_connected(&self, fp: &Fingerprint) -> bool {
        self.inner.peers.lock().unwrap().contains_key(fp)
    }

    /// Envoie un message à un appareil connecté.
    pub async fn send(&self, fp: &Fingerprint, msg: Message) -> Result<(), Error> {
        let sender = self.sender(fp).ok_or(Error::Closed)?;
        sender.send(msg).await
    }

    /// Envoie un message à tous les appareils connectés.
    pub async fn broadcast(&self, msg: Message) {
        let senders: Vec<LinkSender> = self
            .inner
            .peers
            .lock()
            .unwrap()
            .values()
            .map(|p| p.sender.clone())
            .collect();
        for s in senders {
            let _ = s.send(msg.clone()).await;
        }
    }

    fn sender(&self, fp: &Fingerprint) -> Option<LinkSender> {
        self.inner
            .peers
            .lock()
            .unwrap()
            .get(fp)
            .map(|p| p.sender.clone())
    }

    /// Offre d'appairage à afficher en QR code (PC). Le jeton est renouvelé
    /// après chaque appairage réussi.
    pub fn pairing_offer(&self, hosts: Vec<String>) -> PairingOffer {
        PairingOffer {
            name: self.inner.local.hello.name.clone(),
            hosts,
            port: self.inner.cfg.listen.unwrap_or(DEFAULT_PORT),
            fingerprint: self.fingerprint(),
            token: self.inner.token.lock().unwrap().clone(),
        }
    }

    /// Dossier de réception des fichiers.
    pub fn downloads_dir(&self) -> PathBuf {
        self.inner.downloads.lock().unwrap().clone()
    }

    pub fn set_downloads_dir(&self, dir: PathBuf) {
        *self.inner.downloads.lock().unwrap() = dir;
    }

    /// Réponse de l'utilisateur à un [`Event::PairingRequest`].
    pub fn respond_pairing(&self, fp: &Fingerprint, accept: bool) {
        if let Some(tx) = self.inner.pending_pairings.lock().unwrap().remove(fp) {
            let _ = tx.send(accept);
        }
    }

    /// Oublie un appareil (et le prévient s'il est connecté).
    pub async fn unpair(&self, fp: &Fingerprint) {
        if let Some(sender) = self.sender(fp) {
            let _ = sender.send(Message::Unpair).await;
            tokio::time::sleep(Duration::from_millis(200)).await;
            sender.close();
        }
        if self.inner.trust.remove(fp) {
            self.inner.save_trust();
            self.inner.emit(Event::Unpaired { fingerprint: *fp });
        }
    }

    /// Ferme la connexion avec un appareil (il se reconnectera).
    pub fn disconnect(&self, fp: &Fingerprint) {
        if let Some(s) = self.sender(fp) {
            s.close();
        }
    }

    /// Enregistre un service accessible par flux (ex. `"webdav"`).
    pub fn register_service<F>(&self, name: &str, handler: F)
    where
        F: Fn(DuplexStream) + Send + Sync + 'static,
    {
        self.inner
            .services
            .lock()
            .unwrap()
            .insert(name.to_owned(), Arc::new(handler));
    }

    // -----------------------------------------------------------------
    // Connexions

    async fn listen(self, port: u16) -> Result<(), Error> {
        let listener = match dual_stack_listener(port) {
            Ok(l) => l,
            Err(_) => TcpListener::bind(("0.0.0.0", port)).await?,
        };
        tracing::info!("écoute sur le port {port}");
        loop {
            let (tcp, addr) = listener.accept().await?;
            let _ = tcp.set_nodelay(true);
            let e = self.clone();
            tokio::spawn(async move {
                e.accept_stream(tcp, addr.to_string()).await;
            });
        }
    }

    /// Accepte une connexion entrante sur un flux quelconque (TCP, Bluetooth…).
    pub async fn accept_stream<S>(&self, stream: S, address: String)
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        match accept(stream, &self.inner.local, PeerPolicy::Pairing).await {
            Ok(link) => self.clone().serve(link, address, None).await,
            Err(e) => tracing::debug!("connexion entrante refusée ({address}) : {e}"),
        }
    }

    /// Se connecte à un appareil déjà appairé à cette adresse.
    pub async fn connect_address(&self, addr: SocketAddr) -> Result<(), Error> {
        let tcp = dial(addr).await?;
        let _ = tcp.set_nodelay(true);
        self.connect_stream(tcp, addr.to_string()).await
    }

    /// Se connecte à un appareil appairé via un flux déjà ouvert.
    pub async fn connect_stream<S>(&self, stream: S, address: String) -> Result<(), Error>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let policy = PeerPolicy::Trusted(self.inner.trust.clone());
        let link = tokio::time::timeout(
            CONNECT_TIMEOUT * 2,
            connect(stream, &self.inner.local, policy),
        )
        .await
        .map_err(|_| Error::Timeout)??;
        let e = self.clone();
        tokio::spawn(e.serve(link, address, None));
        Ok(())
    }

    /// Appairage depuis un QR code (téléphone).
    pub async fn pair_with_offer(&self, offer: PairingOffer) -> Result<PairedDevice, Error> {
        let result = async {
            // Le QR liste les adresses IPv4 d'abord : on garde l'échec le plus
            // parlant, pas simplement le dernier (souvent une IPv6 sans intérêt).
            let mut best: Option<Error> = None;
            for host in &offer.hosts {
                let Ok(ip) = host.parse::<std::net::IpAddr>() else {
                    continue;
                };
                let addr = SocketAddr::new(ip, offer.port);
                match dial(addr).await {
                    Ok(tcp) => {
                        let link = connect(
                            tcp,
                            &self.inner.local,
                            PeerPolicy::Exactly(offer.fingerprint),
                        )
                        .await?;
                        return Ok((link, addr));
                    }
                    Err(e) => {
                        if best.as_ref().is_none_or(|b| dial_rank(&e) > dial_rank(b)) {
                            best = Some(e);
                        }
                    }
                }
            }
            Err(best.unwrap_or_else(|| Error::Protocol("aucune adresse joignable".into())))
        }
        .await;
        match result {
            Ok((link, addr)) => {
                self.pair_outgoing(link, addr.to_string(), Some(offer.token.clone()))
                    .await
            }
            Err(e) => {
                self.inner.emit(Event::PairingFailed {
                    reason: e.to_string(),
                });
                Err(e)
            }
        }
    }

    /// Appairage par code de vérification avec un appareil découvert.
    pub async fn pair_with_address(&self, addr: SocketAddr) -> Result<PairedDevice, Error> {
        let link = async {
            let tcp = dial(addr).await?;
            connect(tcp, &self.inner.local, PeerPolicy::Pairing).await
        }
        .await;
        let link = match link {
            Ok(link) => link,
            Err(e) => {
                self.inner.emit(Event::PairingFailed {
                    reason: e.to_string(),
                });
                return Err(e);
            }
        };
        self.inner.emit(Event::PairingCode {
            fingerprint: link.peer_fingerprint,
            name: link.peer.name.clone(),
            sas: link.sas.clone(),
        });
        self.pair_outgoing(link, addr.to_string(), None).await
    }

    async fn pair_outgoing(
        &self,
        mut link: Link,
        address: String,
        token: Option<String>,
    ) -> Result<PairedDevice, Error> {
        let fp = link.peer_fingerprint;
        link.sender.send(Message::PairRequest { token }).await?;
        let answer = tokio::time::timeout(PAIRING_TIMEOUT, async {
            while let Some(m) = link.incoming.recv().await {
                match m {
                    Message::PairAccept => return Ok(()),
                    Message::PairReject => return Err(Error::Protocol("appairage refusé".into())),
                    _ => {}
                }
            }
            Err(Error::Closed)
        })
        .await
        .unwrap_or(Err(Error::Timeout));
        if let Err(e) = answer {
            link.sender.close();
            self.inner.emit(Event::PairingFailed {
                reason: e.to_string(),
            });
            return Err(e);
        }
        let device = self.inner.trust_peer(fp, &link.peer, &address);
        let e = self.clone();
        tokio::spawn(e.serve(link, address, Some(())));
        Ok(device)
    }

    /// Fait vivre une connexion authentifiée jusqu'à sa fermeture.
    /// `already_trusted` : l'appairage vient d'être conclu par l'appelant.
    async fn serve(self, mut link: Link, address: String, already_trusted: Option<()>) {
        let fp = link.peer_fingerprint;
        if already_trusted.is_none() && !self.inner.trust.is_trusted(&fp) {
            // Appareil inconnu : seule une demande d'appairage est acceptée.
            if !self.pair_incoming(&mut link, &address).await {
                link.sender.close();
                return;
            }
        }

        if self.inner.trust.remember_address(&fp, &address) {
            self.inner.save_trust();
        }
        let session = random_id();
        let old = self.inner.peers.lock().unwrap().insert(
            fp,
            Peer {
                sender: link.sender.clone(),
                hello: link.peer.clone(),
                address: address.clone(),
                session,
            },
        );
        if let Some(old) = old {
            old.sender.close();
        }
        tracing::info!("connecté à {} ({address})", link.peer.name);
        self.inner.emit(Event::PeerConnected {
            fingerprint: fp,
            name: link.peer.name.clone(),
            kind: link.peer.kind,
            capabilities: link.peer.capabilities.clone(),
            address,
        });

        let mut files = IncomingFiles::default();
        while let Some(msg) = link.incoming.recv().await {
            self.dispatch(fp, &link.sender, msg, &mut files).await;
        }
        files.abort_all();

        // Nettoyage, sauf si une connexion plus récente a pris la place.
        let removed = {
            let mut peers = self.inner.peers.lock().unwrap();
            if peers.get(&fp).map(|p| p.session) == Some(session) {
                peers.remove(&fp);
                true
            } else {
                false
            }
        };
        self.inner
            .streams
            .lock()
            .unwrap()
            .retain(|(peer, _), _| *peer != fp);
        if removed {
            tracing::info!("déconnecté de {}", link.peer.name);
            self.inner.emit(Event::PeerDisconnected { fingerprint: fp });
        }
    }

    async fn pair_incoming(&self, link: &mut Link, address: &str) -> bool {
        let fp = link.peer_fingerprint;
        let first = tokio::time::timeout(PAIRING_TIMEOUT, link.incoming.recv()).await;
        let Ok(Some(Message::PairRequest { token })) = first else {
            return false;
        };
        let by_token = token.as_deref().is_some_and(|t| {
            let expected = self.inner.token.lock().unwrap().clone();
            token_matches(&expected, t)
        });
        let accepted = if by_token {
            true
        } else {
            let (tx, rx) = oneshot::channel();
            self.inner.pending_pairings.lock().unwrap().insert(fp, tx);
            self.inner.emit(Event::PairingRequest {
                fingerprint: fp,
                name: link.peer.name.clone(),
                kind: link.peer.kind,
                sas: link.sas.clone(),
            });
            let answer = tokio::time::timeout(PAIRING_TIMEOUT, rx).await;
            self.inner.pending_pairings.lock().unwrap().remove(&fp);
            matches!(answer, Ok(Ok(true)))
        };
        if !accepted {
            let _ = link.sender.send(Message::PairReject).await;
            self.inner.emit(Event::PairingFailed {
                reason: "appairage refusé".into(),
            });
            return false;
        }
        if link.sender.send(Message::PairAccept).await.is_err() {
            return false;
        }
        *self.inner.token.lock().unwrap() = new_token();
        self.inner.trust_peer(fp, &link.peer, address);
        true
    }

    async fn dispatch(
        &self,
        fp: Fingerprint,
        sender: &LinkSender,
        msg: Message,
        files: &mut IncomingFiles,
    ) {
        match msg {
            Message::Pong { .. } | Message::Hello(_) => {}
            Message::PairRequest { .. } => {
                let _ = sender.send(Message::PairAccept).await;
            }
            Message::PairAccept | Message::PairReject => {}
            Message::Unpair => {
                if self.inner.trust.remove(&fp) {
                    self.inner.save_trust();
                    self.inner.emit(Event::Unpaired { fingerprint: fp });
                }
                sender.close();
            }

            // Fichiers entrants
            Message::FileOffer { id, name, size, .. } => {
                match files.start(&self.downloads_dir(), id, &name, size).await {
                    Ok(()) => {
                        let _ = sender.send(Message::FileAccept { id }).await;
                        self.inner.emit(Event::Transfer {
                            id,
                            fingerprint: fp,
                            name,
                            incoming: true,
                            done: 0,
                            total: size,
                        });
                    }
                    Err(e) => {
                        tracing::warn!("réception impossible : {e}");
                        let _ = sender.send(Message::FileCancel { id }).await;
                    }
                }
            }
            Message::FileChunk { id, data, .. } => {
                if let Some(progress) = files.write(id, &data).await {
                    self.inner.emit(Event::Transfer {
                        id,
                        fingerprint: fp,
                        name: progress.0,
                        incoming: true,
                        done: progress.1,
                        total: progress.2,
                    });
                }
            }
            Message::FileDone { id, sha256 } => {
                if let Some((name, result)) = files.finish(id, &sha256).await {
                    let (path, error) = match result {
                        Ok(p) => (Some(p.display().to_string()), None),
                        Err(e) => (None, Some(e)),
                    };
                    self.inner.emit(Event::TransferFinished {
                        id,
                        fingerprint: fp,
                        name,
                        incoming: true,
                        path,
                        error,
                    });
                }
            }
            Message::FileCancel { id } => {
                if let Some(tx) = self.inner.file_accepts.lock().unwrap().remove(&id) {
                    let _ = tx.send(false);
                }
                if let Some(name) = files.cancel(id).await {
                    self.inner.emit(Event::TransferFinished {
                        id,
                        fingerprint: fp,
                        name,
                        incoming: true,
                        path: None,
                        error: Some("annulé".into()),
                    });
                }
            }
            Message::FileAccept { id } => {
                if let Some(tx) = self.inner.file_accepts.lock().unwrap().remove(&id) {
                    let _ = tx.send(true);
                }
            }

            // Flux
            Message::StreamOpen { id, service } => {
                self.stream_open_remote(fp, sender, id, &service).await
            }
            Message::StreamAccept { id } => {
                if let Some(e) = self.inner.streams.lock().unwrap().get_mut(&(fp, id))
                    && let Some(tx) = e.accepted.take()
                {
                    let _ = tx.send(true);
                }
            }
            Message::StreamData { id, data } => {
                let tx = self
                    .inner
                    .streams
                    .lock()
                    .unwrap()
                    .get(&(fp, id))
                    .map(|e| e.to_local.clone());
                if let Some(tx) = tx {
                    let _ = tx.try_send(data);
                }
            }
            Message::StreamAck { id, bytes } => {
                if let Some(e) = self.inner.streams.lock().unwrap().get(&(fp, id)) {
                    e.credit.add_permits(bytes as usize);
                }
            }
            Message::StreamClose { id } => {
                if let Some(mut e) = self.inner.streams.lock().unwrap().remove(&(fp, id))
                    && let Some(tx) = e.accepted.take()
                {
                    let _ = tx.send(false);
                }
            }

            other => self.inner.emit(Event::Message {
                fingerprint: fp,
                message: other,
            }),
        }
    }

    // -----------------------------------------------------------------
    // Découverte et reconnexion (téléphone)

    async fn discovery_loop(self, mut found: mpsc::UnboundedReceiver<discovery::Found>) {
        while let Some(f) = found.recv().await {
            if f.fingerprint == self.fingerprint() {
                continue;
            }
            let trusted = self.inner.trust.is_trusted(&f.fingerprint);
            self.inner
                .discovered
                .lock()
                .unwrap()
                .insert(f.fingerprint, f.addresses.clone());
            self.inner.emit(Event::Discovered {
                fingerprint: f.fingerprint,
                name: f.name,
                addresses: f.addresses.iter().map(|a| a.to_string()).collect(),
                trusted,
            });
            if trusted {
                let e = self.clone();
                tokio::spawn(async move { e.try_reconnect(f.fingerprint).await });
            }
        }
    }

    async fn reconnect_loop(self) {
        loop {
            for device in self.inner.trust.list() {
                if !self.is_connected(&device.fingerprint) {
                    let e = self.clone();
                    tokio::spawn(async move { e.try_reconnect(device.fingerprint).await });
                }
            }
            tokio::time::sleep(RECONNECT_EVERY).await;
        }
    }

    /// Force une tentative immédiate (ex. retour du Wi-Fi).
    pub fn reconnect_now(&self) {
        for device in self.inner.trust.list() {
            let e = self.clone();
            tokio::spawn(async move { e.try_reconnect(device.fingerprint).await });
        }
    }

    async fn try_reconnect(&self, fp: Fingerprint) {
        if self.is_connected(&fp) || !self.inner.connecting.lock().unwrap().insert(fp) {
            return;
        }
        let mut candidates: Vec<SocketAddr> = self
            .inner
            .discovered
            .lock()
            .unwrap()
            .get(&fp)
            .cloned()
            .unwrap_or_default();
        if let Some(d) = self.inner.trust.get(&fp) {
            candidates.extend(
                d.addresses
                    .iter()
                    .filter_map(|a| a.parse::<SocketAddr>().ok()),
            );
        }
        let mut seen = HashSet::new();
        candidates.retain(|a| seen.insert(*a));
        for addr in candidates {
            match self.connect_address(addr).await {
                Ok(()) => break,
                Err(e) => tracing::debug!("{addr} injoignable : {e}"),
            }
        }
        self.inner.connecting.lock().unwrap().remove(&fp);
    }

    // -----------------------------------------------------------------
    // Fichiers sortants

    /// Envoie un fichier ; renvoie l'identifiant du transfert.
    pub fn send_file(&self, fp: Fingerprint, path: PathBuf) -> u64 {
        let id = random_id();
        let e = self.clone();
        tokio::spawn(async move {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "fichier".into());
            let result = e.send_file_inner(fp, id, &path, &name).await;
            e.inner.emit(Event::TransferFinished {
                id,
                fingerprint: fp,
                name,
                incoming: false,
                path: Some(path.display().to_string()),
                error: result.err().map(|e| e.to_string()),
            });
        });
        id
    }

    async fn send_file_inner(
        &self,
        fp: Fingerprint,
        id: u64,
        path: &Path,
        name: &str,
    ) -> Result<(), Error> {
        let sender = self.sender(&fp).ok_or(Error::Closed)?;
        let mut file = tokio::fs::File::open(path).await?;
        let size = file.metadata().await?.len();
        let (tx, rx) = oneshot::channel();
        self.inner.file_accepts.lock().unwrap().insert(id, tx);
        sender
            .send(Message::FileOffer {
                id,
                name: name.to_owned(),
                size,
                mime: None,
            })
            .await?;
        let accepted = tokio::time::timeout(Duration::from_secs(300), rx).await;
        self.inner.file_accepts.lock().unwrap().remove(&id);
        if !matches!(accepted, Ok(Ok(true))) {
            return Err(Error::Protocol("transfert refusé".into()));
        }
        let mut hasher = Sha256::new();
        let mut offset = 0u64;
        let mut last_report = 0u64;
        let mut buf = vec![0u8; FILE_CHUNK];
        loop {
            let n = file.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            sender
                .send(Message::FileChunk {
                    id,
                    offset,
                    data: buf[..n].to_vec(),
                })
                .await?;
            offset += n as u64;
            if offset - last_report >= PROGRESS_STEP || offset == size {
                last_report = offset;
                self.inner.emit(Event::Transfer {
                    id,
                    fingerprint: fp,
                    name: name.to_owned(),
                    incoming: false,
                    done: offset,
                    total: size,
                });
            }
        }
        sender
            .send(Message::FileDone {
                id,
                sha256: hasher.finalize().to_vec(),
            })
            .await
    }

    // -----------------------------------------------------------------
    // Flux multiplexés

    /// Ouvre un flux vers un service de l'appareil distant.
    pub async fn open_stream(&self, fp: Fingerprint, service: &str) -> Result<DuplexStream, Error> {
        let sender = self.sender(&fp).ok_or(Error::Closed)?;
        let id = random_id();
        let (local, remote_side) = tokio::io::duplex(256 * 1024);
        let (acc_tx, acc_rx) = oneshot::channel();
        let rx = self.inner.register_stream(fp, id, Some(acc_tx));
        sender
            .send(Message::StreamOpen {
                id,
                service: service.to_owned(),
            })
            .await?;
        match tokio::time::timeout(Duration::from_secs(10), acc_rx).await {
            Ok(Ok(true)) => {}
            _ => {
                self.inner.streams.lock().unwrap().remove(&(fp, id));
                return Err(Error::Protocol(format!(
                    "service « {service} » indisponible"
                )));
            }
        }
        self.spawn_pump(fp, id, sender, remote_side, rx);
        Ok(local)
    }

    async fn stream_open_remote(
        &self,
        fp: Fingerprint,
        sender: &LinkSender,
        id: u64,
        service: &str,
    ) {
        let handler = self.inner.services.lock().unwrap().get(service).cloned();
        let Some(handler) = handler else {
            let _ = sender.send(Message::StreamClose { id }).await;
            return;
        };
        let (local, remote_side) = tokio::io::duplex(256 * 1024);
        let rx = self.inner.register_stream(fp, id, None);
        let _ = sender.send(Message::StreamAccept { id }).await;
        self.spawn_pump(fp, id, sender.clone(), remote_side, rx);
        handler(local);
    }

    fn spawn_pump(
        &self,
        fp: Fingerprint,
        id: u64,
        sender: LinkSender,
        side: DuplexStream,
        mut from_remote: mpsc::Receiver<Vec<u8>>,
    ) {
        let credit = match self.inner.streams.lock().unwrap().get(&(fp, id)) {
            Some(e) => e.credit.clone(),
            None => return,
        };
        let (mut reader, mut writer) = tokio::io::split(side);

        // Local → distant, dans la limite de la fenêtre accordée.
        let inner = self.inner.clone();
        let out = sender.clone();
        tokio::spawn(async move {
            let mut buf = vec![0u8; FILE_CHUNK];
            loop {
                let n = match reader.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                match credit.acquire_many(n as u32).await {
                    Ok(p) => p.forget(),
                    Err(_) => break,
                }
                if !inner.streams.lock().unwrap().contains_key(&(fp, id)) {
                    break;
                }
                if out
                    .send(Message::StreamData {
                        id,
                        data: buf[..n].to_vec(),
                    })
                    .await
                    .is_err()
                {
                    break;
                }
            }
            if inner.streams.lock().unwrap().remove(&(fp, id)).is_some() {
                let _ = out.send(Message::StreamClose { id }).await;
            }
        });

        // Distant → local, puis accusé de réception pour rouvrir la fenêtre.
        tokio::spawn(async move {
            while let Some(data) = from_remote.recv().await {
                let n = data.len() as u32;
                if writer.write_all(&data).await.is_err() {
                    break;
                }
                let _ = sender.send(Message::StreamAck { id, bytes: n }).await;
            }
            let _ = writer.shutdown().await;
        });
    }
}

impl Inner {
    fn emit(&self, e: Event) {
        let _ = self.events.send(e);
    }

    fn save_trust(&self) {
        let path = self.cfg.data_dir.join("trust.json");
        if let Err(e) = std::fs::create_dir_all(&self.cfg.data_dir)
            .and_then(|_| std::fs::write(&path, self.trust.to_json()))
        {
            tracing::warn!("appareils appairés non enregistrés : {e}");
        }
    }

    fn trust_peer(&self, fp: Fingerprint, hello: &Hello, address: &str) -> PairedDevice {
        let device = PairedDevice {
            fingerprint: fp,
            name: hello.name.clone(),
            kind: hello.kind,
            paired_at: now_secs(),
            addresses: vec![address.to_owned()],
        };
        self.trust.add(device.clone());
        self.save_trust();
        self.emit(Event::Paired {
            device: device.clone(),
        });
        device
    }

    fn register_stream(
        &self,
        fp: Fingerprint,
        id: u64,
        accepted: Option<oneshot::Sender<bool>>,
    ) -> mpsc::Receiver<Vec<u8>> {
        let (tx, rx) = mpsc::channel(STREAM_WINDOW / 1024);
        self.streams.lock().unwrap().insert(
            (fp, id),
            StreamEntry {
                to_local: tx,
                credit: Arc::new(Semaphore::new(STREAM_WINDOW)),
                accepted,
            },
        );
        rx
    }
}

// ---------------------------------------------------------------------------
// Réception de fichiers

struct IncomingFile {
    name: String,
    part: PathBuf,
    target: PathBuf,
    file: tokio::fs::File,
    hasher: Sha256,
    done: u64,
    total: u64,
    last_report: u64,
}

#[derive(Default)]
struct IncomingFiles {
    files: HashMap<u64, IncomingFile>,
}

impl IncomingFiles {
    async fn start(&mut self, dir: &Path, id: u64, name: &str, total: u64) -> Result<(), Error> {
        tokio::fs::create_dir_all(dir).await?;
        let clean = sanitize_filename::sanitize(name);
        let clean = if clean.is_empty() {
            "fichier".to_owned()
        } else {
            clean
        };
        let target = unique_path(dir, &clean);
        let part = target.with_extension(format!(
            "{}part",
            target
                .extension()
                .map(|e| format!("{}.", e.to_string_lossy()))
                .unwrap_or_default()
        ));
        let file = tokio::fs::File::create(&part).await?;
        self.files.insert(
            id,
            IncomingFile {
                name: clean,
                part,
                target,
                file,
                hasher: Sha256::new(),
                done: 0,
                total,
                last_report: 0,
            },
        );
        Ok(())
    }

    /// Écrit un morceau ; renvoie la progression quand il faut la signaler.
    async fn write(&mut self, id: u64, data: &[u8]) -> Option<(String, u64, u64)> {
        let f = self.files.get_mut(&id)?;
        if f.file.write_all(data).await.is_err() {
            return None;
        }
        f.hasher.update(data);
        f.done += data.len() as u64;
        if f.done - f.last_report >= PROGRESS_STEP {
            f.last_report = f.done;
            return Some((f.name.clone(), f.done, f.total));
        }
        None
    }

    async fn finish(
        &mut self,
        id: u64,
        sha256: &[u8],
    ) -> Option<(String, Result<PathBuf, String>)> {
        let mut f = self.files.remove(&id)?;
        let _ = f.file.flush().await;
        drop(f.file);
        let digest = f.hasher.finalize();
        if digest.as_slice() != sha256 || f.done != f.total {
            let _ = tokio::fs::remove_file(&f.part).await;
            return Some((f.name, Err("fichier corrompu pendant le transfert".into())));
        }
        let target = unique_path(f.target.parent()?, &f.name);
        match tokio::fs::rename(&f.part, &target).await {
            Ok(()) => Some((f.name, Ok(target))),
            Err(e) => Some((f.name, Err(e.to_string()))),
        }
    }

    async fn cancel(&mut self, id: u64) -> Option<String> {
        let f = self.files.remove(&id)?;
        drop(f.file);
        let _ = tokio::fs::remove_file(&f.part).await;
        Some(f.name)
    }

    fn abort_all(&mut self) {
        for (_, f) in self.files.drain() {
            let _ = std::fs::remove_file(&f.part);
        }
    }
}

/// `photo.jpg` → `photo (2).jpg` si le nom est déjà pris.
fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(name);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|c| !c.exists())
        .expect("suite infinie")
}

/// Écoute en IPv6 **et** IPv4 sur le même port. Windows (et certains BSD)
/// réservent par défaut une socket `::` à l'IPv6 : sans `only_v6(false)`, le
/// téléphone, qui se connecte presque toujours en IPv4, serait refusé.
fn dual_stack_listener(port: u16) -> std::io::Result<TcpListener> {
    use socket2::{Domain, Protocol, Socket, Type};
    let socket = Socket::new(Domain::IPV6, Type::STREAM, Some(Protocol::TCP))?;
    socket.set_only_v6(false)?;
    #[cfg(unix)]
    socket.set_reuse_address(true)?;
    socket.bind(&std::net::SocketAddr::from((std::net::Ipv6Addr::UNSPECIFIED, port)).into())?;
    socket.listen(128)?;
    socket.set_nonblocking(true)?;
    TcpListener::from_std(socket.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_names() {
        let dir = std::env::temp_dir().join(format!("osmolink-test-{}", random_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "x").unwrap();
        assert_eq!(unique_path(&dir, "a.txt"), dir.join("a (2).txt"));
        assert_eq!(unique_path(&dir, "b.txt"), dir.join("b.txt"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn firewall_rejection_is_explained() {
        // L'erreur vue sur le téléphone : refus IPv6 de firewalld (EACCES).
        let e = std::io::Error::from_raw_os_error(13);
        let m = explain_dial(&e, 47120);
        assert!(m.contains("pare-feu") && m.contains("47120"), "{m}");
        let e = std::io::Error::from_raw_os_error(113);
        assert!(explain_dial(&e, 47120).contains("pare-feu"));
    }

    #[test]
    fn most_useful_failure_wins() {
        let blocked = Error::Unreachable(explain_dial(&std::io::Error::from_raw_os_error(13), 1));
        let unreachable =
            Error::Unreachable(explain_dial(&std::io::Error::from_raw_os_error(101), 1));
        assert!(dial_rank(&blocked) > dial_rank(&unreachable));
    }

    #[tokio::test]
    async fn closed_port_says_app_not_open() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        drop(l);
        let err = dial(addr).await.unwrap_err().to_string();
        assert!(err.contains("ouvert"), "{err}");
    }
}
