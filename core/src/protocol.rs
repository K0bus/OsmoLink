//! Messages échangés entre appareils (protocole v1).
//!
//! Chaque trame est `longueur (u32 big-endian) || message CBOR`. Les messages
//! sont étiquetés (`t`) pour rester extensibles : un type inconnu d'une version
//! plus récente est décodé en [`Message::Unknown`] et ignoré au lieu de couper
//! la connexion.
//!
//! Les mêmes types se sérialisent aussi en JSON (pont JNI Android) : les octets
//! y deviennent du base64.

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::Error;
use crate::identity::DeviceKind;

/// Version majeure du protocole : incompatible si différente.
pub const PROTOCOL_MAJOR: u16 = 1;
/// Version mineure : ajouts rétrocompatibles.
pub const PROTOCOL_MINOR: u16 = 1;
/// Taille maximale d'une trame (les fichiers sont découpés en morceaux).
pub const MAX_FRAME: usize = 2 << 20;
/// Taille des morceaux de fichier et de flux.
pub const FILE_CHUNK: usize = 64 * 1024;

/// Octets : chaîne d'octets en CBOR, base64 en JSON.
pub mod bytes {
    use base64::Engine;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        if s.is_human_readable() {
            s.serialize_str(&base64::engine::general_purpose::STANDARD.encode(v))
        } else {
            s.serialize_bytes(v)
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        if d.is_human_readable() {
            let s = String::deserialize(d)?;
            base64::engine::general_purpose::STANDARD
                .decode(s)
                .map_err(D::Error::custom)
        } else {
            serde_bytes::ByteBuf::deserialize(d).map(|b| b.into_vec())
        }
    }

    pub mod option {
        use serde::{Deserialize, Deserializer, Serialize, Serializer};

        #[derive(Serialize, Deserialize)]
        struct Wrap(#[serde(with = "super")] Vec<u8>);

        pub fn serialize<S: Serializer>(v: &Option<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> {
            match v {
                Some(b) => s.serialize_some(&Wrap(b.clone())),
                None => s.serialize_none(),
            }
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<u8>>, D::Error> {
            Ok(Option::<Wrap>::deserialize(d)?.map(|w| w.0))
        }
    }
}

/// Capacités annoncées par un appareil.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Battery,
    Notifications,
    Sms,
    Calls,
    Contacts,
    Media,
    Clipboard,
    Share,
    FileSystem,
    RemoteInput,
    FindDevice,
    ScreenMirror,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub name: String,
    pub kind: DeviceKind,
    pub protocol_major: u16,
    pub protocol_minor: u16,
    pub app_version: String,
    pub capabilities: Vec<Capability>,
}

// ---------------------------------------------------------------------------
// État de l'appareil

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BatteryState {
    /// Pourcentage 0..=100.
    pub level: u8,
    pub charging: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeviceStatus {
    /// Opérateur ou nom du Wi-Fi, si connu.
    pub network: Option<String>,
    /// Puissance du signal mobile 0..=4.
    pub signal: Option<u8>,
    pub storage_free: Option<u64>,
    pub storage_total: Option<u64>,
    /// Nom Bluetooth du téléphone, pour retrouver l'appareil côté PC (audio d'appel).
    #[serde(default)]
    pub bluetooth_name: Option<String>,
}

// ---------------------------------------------------------------------------
// Notifications

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NotificationAction {
    pub id: String,
    pub label: String,
    /// L'action accepte une réponse texte (réponse rapide).
    pub reply: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhoneNotification {
    /// Clé stable côté Android (`StatusBarNotification.key`).
    pub key: String,
    pub app_package: String,
    pub app_name: String,
    pub title: String,
    pub text: String,
    /// Horodatage Unix en millisecondes.
    pub time_ms: i64,
    pub dismissable: bool,
    pub actions: Vec<NotificationAction>,
    /// Icône PNG facultative.
    #[serde(
        default,
        with = "bytes::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub icon_png: Option<Vec<u8>>,
}

// ---------------------------------------------------------------------------
// SMS / MMS et contacts

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    pub mime: String,
    /// Contenu (images réduites côté téléphone).
    #[serde(with = "bytes")]
    pub data: Vec<u8>,
}

/// Canal d'un message : SMS classique, MMS ou RCS (« chat » par Internet).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmsKind {
    #[default]
    Sms,
    Mms,
    Rcs,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmsMessage {
    pub id: i64,
    pub thread_id: i64,
    /// Numéro de l'expéditeur (entrant) ou du destinataire (sortant).
    pub address: String,
    pub body: String,
    pub date_ms: i64,
    pub outgoing: bool,
    pub read: bool,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub kind: SmsKind,
    /// Nom de l'expéditeur dans une conversation de groupe RCS.
    #[serde(default)]
    pub sender_name: Option<String>,
}

/// Canal choisi pour un envoi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SendVia {
    /// RCS si la conversation le permet à ce moment, sinon SMS.
    #[default]
    Auto,
    Sms,
    Rcs,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmsThread {
    pub thread_id: i64,
    pub addresses: Vec<String>,
    /// Noms des contacts correspondants (vide si inconnu).
    pub names: Vec<String>,
    pub snippet: String,
    pub date_ms: i64,
    pub unread: u32,
    #[serde(
        default,
        with = "bytes::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub avatar_png: Option<Vec<u8>>,
    /// Canal du dernier message.
    #[serde(default)]
    pub kind: SmsKind,
    /// Au moins un correspondant figure dans les contacts.
    #[serde(default = "yes")]
    pub known: bool,
    /// Une réponse RCS est possible maintenant (notification encore active).
    #[serde(default)]
    pub rcs_reply: bool,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contact {
    pub name: String,
    pub numbers: Vec<String>,
    #[serde(
        default,
        with = "bytes::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub photo_png: Option<Vec<u8>>,
}

// ---------------------------------------------------------------------------
// Appels

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallState {
    /// Appel entrant qui sonne.
    Ringing,
    /// Appel sortant en cours de numérotation.
    Dialing,
    /// Appel décroché.
    Active,
    /// Appel terminé.
    Ended,
    /// Appel entrant manqué.
    Missed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CallEvent {
    pub state: CallState,
    pub number: String,
    pub name: Option<String>,
    #[serde(
        default,
        with = "bytes::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub photo_png: Option<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallKind {
    Incoming,
    Outgoing,
    Missed,
    Rejected,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CallLogEntry {
    pub number: String,
    pub name: Option<String>,
    pub kind: CallKind,
    pub date_ms: i64,
    pub duration_s: u32,
}

// ---------------------------------------------------------------------------
// Média

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MediaInfo {
    /// Identifiant du lecteur (paquet Android ou nom MPRIS).
    pub player: String,
    pub player_name: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub position_ms: i64,
    pub playing: bool,
    /// Volume 0..=100 si réglable.
    pub volume: Option<u8>,
    #[serde(
        default,
        with = "bytes::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub art_png: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "a", rename_all = "snake_case")]
pub enum MediaAction {
    Play,
    Pause,
    PlayPause,
    Next,
    Previous,
    Seek { position_ms: i64 },
    Volume { percent: u8 },
}

// ---------------------------------------------------------------------------
// Saisie à distance et miroir d'écran

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpecialKey {
    Enter,
    Backspace,
    Escape,
    Tab,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Delete,
    Space,
    VolumeUp,
    VolumeDown,
    VolumeMute,
    PlayPause,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchAction {
    Down,
    Move,
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavKey {
    Back,
    Home,
    Recents,
}

// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "c", rename_all = "snake_case")]
pub enum Message {
    // --- Contrôle -------------------------------------------------------
    Hello(Hello),
    Ping {
        nonce: u64,
    },
    Pong {
        nonce: u64,
    },
    /// Demande d'appairage. `token` vient du QR code s'il y en a un.
    PairRequest {
        token: Option<String>,
    },
    PairAccept,
    PairReject,
    /// L'appareil distant oublie cet appairage.
    Unpair,

    // --- État -----------------------------------------------------------
    Battery(BatteryState),
    Status(DeviceStatus),

    // --- Notifications --------------------------------------------------
    Notification(PhoneNotification),
    NotificationRemoved {
        key: String,
    },
    NotificationDismiss {
        key: String,
    },
    NotificationAction {
        key: String,
        action_id: String,
        reply: Option<String>,
    },

    // --- SMS ------------------------------------------------------------
    SmsThreadsRequest,
    SmsThreads {
        threads: Vec<SmsThread>,
    },
    SmsMessagesRequest {
        thread_id: i64,
        /// Messages antérieurs à cette date (pagination), sinon les plus récents.
        before_ms: Option<i64>,
        limit: u32,
    },
    SmsMessages {
        thread_id: i64,
        messages: Vec<SmsMessage>,
    },
    /// Nouveau message reçu ou envoyé depuis le téléphone.
    SmsReceived(SmsMessage),
    SmsSend {
        client_id: u64,
        addresses: Vec<String>,
        body: String,
        #[serde(default)]
        via: SendVia,
        /// Conversation visée (pour une réponse RCS).
        #[serde(default)]
        thread_id: Option<i64>,
    },
    SmsSendResult {
        client_id: u64,
        ok: bool,
        error: Option<String>,
        #[serde(default)]
        kind: SmsKind,
    },
    SmsMarkRead {
        thread_id: i64,
    },
    ContactsRequest {
        query: String,
    },
    /// Réponse à une recherche ; avec une recherche vide, le carnet entier
    /// arrive en plusieurs pages (`full`), la dernière marquée `last`.
    Contacts {
        contacts: Vec<Contact>,
        #[serde(default)]
        full: bool,
        #[serde(default)]
        last: bool,
    },

    // --- Appels ---------------------------------------------------------
    Call(CallEvent),
    CallAnswer,
    CallReject,
    CallHangUp,
    CallDial {
        number: String,
    },
    CallLogRequest {
        limit: u32,
    },
    CallLog {
        entries: Vec<CallLogEntry>,
    },

    // --- Média ----------------------------------------------------------
    MediaState(MediaInfo),
    MediaStopped {
        player: String,
    },
    MediaCommand {
        player: Option<String>,
        action: MediaAction,
    },

    // --- Partage --------------------------------------------------------
    Clipboard {
        text: String,
    },
    OpenUrl {
        url: String,
    },
    FileOffer {
        id: u64,
        name: String,
        size: u64,
        mime: Option<String>,
    },
    FileAccept {
        id: u64,
    },
    FileChunk {
        id: u64,
        offset: u64,
        #[serde(with = "bytes")]
        data: Vec<u8>,
    },
    FileDone {
        id: u64,
        #[serde(with = "bytes")]
        sha256: Vec<u8>,
    },
    FileCancel {
        id: u64,
    },

    // --- Flux multiplexés (WebDAV…) ------------------------------------
    StreamOpen {
        id: u64,
        service: String,
    },
    StreamAccept {
        id: u64,
    },
    StreamData {
        id: u64,
        #[serde(with = "bytes")]
        data: Vec<u8>,
    },
    /// Le destinataire a consommé `bytes` octets : la fenêtre se rouvre.
    StreamAck {
        id: u64,
        bytes: u32,
    },
    StreamClose {
        id: u64,
    },
    /// Le téléphone expose ses fichiers (lecteur réseau disponible).
    FileSystemAvailable {
        name: String,
        total: u64,
        free: u64,
    },

    // --- Saisie à distance ---------------------------------------------
    PointerMove {
        dx: f32,
        dy: f32,
    },
    PointerClick {
        button: MouseButton,
        double: bool,
    },
    PointerButton {
        button: MouseButton,
        down: bool,
    },
    PointerScroll {
        dx: f32,
        dy: f32,
    },
    KeyText {
        text: String,
    },
    KeyPress {
        key: SpecialKey,
    },

    // --- Retrouver l'appareil ------------------------------------------
    Ring,
    RingStop,

    // --- Miroir d'écran ------------------------------------------------
    ScreenStart {
        max_size: u32,
        fps: u8,
        bitrate: u32,
    },
    ScreenStop,
    ScreenConfig {
        width: u32,
        height: u32,
    },
    /// Unités NAL H.264 au format Annex-B.
    ScreenFrame {
        pts_us: i64,
        keyframe: bool,
        #[serde(with = "bytes")]
        data: Vec<u8>,
    },
    ScreenTouch {
        action: TouchAction,
        /// Coordonnées normalisées 0..1.
        x: f32,
        y: f32,
    },
    ScreenNav {
        key: NavKey,
    },
    /// Défilement sur l'écran partagé (`dy` en fraction de hauteur d'écran).
    ScreenScroll {
        x: f32,
        y: f32,
        dy: f32,
    },

    // --- Caméra du téléphone comme webcam du PC ------------------------
    CameraStart {
        facing: CameraFacing,
        max_size: u32,
        fps: u8,
        bitrate: u32,
    },
    CameraStop,
    /// Taille des images encodées et rotation à appliquer pour les redresser.
    CameraConfig {
        width: u32,
        height: u32,
        rotation: u16,
        facing: CameraFacing,
    },
    CameraFrame {
        pts_us: i64,
        keyframe: bool,
        #[serde(with = "bytes")]
        data: Vec<u8>,
    },
    /// Le téléphone a arrêté la caméra (refus, autre appli, erreur).
    CameraStopped {
        reason: Option<String>,
    },

    // --- Bluetooth (audio des appels) ---------------------------------
    /// Le PC est prêt à être associé : le téléphone lance l'association.
    BluetoothBond {
        address: String,
    },
    BluetoothBondResult {
        ok: bool,
        error: Option<String>,
    },

    /// Type introduit par une version plus récente : ignoré.
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraFacing {
    #[default]
    Front,
    Back,
}

/// File d'envoi : les messages urgents doublent les transferts volumineux.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Priority {
    High,
    Bulk,
}

impl Message {
    pub fn priority(&self) -> Priority {
        match self {
            // Ce qui termine un transfert suit la même file que ses données,
            // sinon il les doublerait.
            Message::FileChunk { .. }
            | Message::FileDone { .. }
            | Message::StreamData { .. }
            | Message::StreamClose { .. }
            | Message::ScreenFrame { .. }
            | Message::CameraFrame { .. } => Priority::Bulk,
            _ => Priority::High,
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        let mut buf = Vec::new();
        ciborium::into_writer(self, &mut buf).map_err(|e| Error::Codec(e.to_string()))?;
        Ok(buf)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        match ciborium::from_reader::<Self, _>(bytes) {
            Ok(m) => Ok(m),
            Err(e) => {
                // Type inconnu accompagné d'un contenu : serde(other) ne gère que
                // l'étiquette seule, on réessaie donc sans le contenu.
                #[derive(Deserialize)]
                struct Tag {
                    t: String,
                }
                #[derive(Serialize)]
                struct TagOnly<'a> {
                    t: &'a str,
                }
                let tag: Tag =
                    ciborium::from_reader(bytes).map_err(|_| Error::Codec(e.to_string()))?;
                let mut buf = Vec::new();
                ciborium::into_writer(&TagOnly { t: &tag.t }, &mut buf)
                    .map_err(|e| Error::Codec(e.to_string()))?;
                match ciborium::from_reader::<Self, _>(buf.as_slice()) {
                    Ok(Message::Unknown) => Ok(Message::Unknown),
                    _ => Err(Error::Codec(e.to_string())),
                }
            }
        }
    }
}

pub async fn write_frame<W: AsyncWrite + Unpin>(w: &mut W, msg: &Message) -> Result<(), Error> {
    let body = msg.encode()?;
    if body.len() > MAX_FRAME {
        return Err(Error::Invalid("trame trop grande"));
    }
    w.write_u32(body.len() as u32).await?;
    w.write_all(&body).await?;
    w.flush().await?;
    Ok(())
}

/// Lit une trame ; `Ok(None)` si le pair a fermé proprement la connexion.
pub async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> Result<Option<Message>, Error> {
    let len = match r.read_u32().await {
        Ok(n) => n as usize,
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if len > MAX_FRAME {
        return Err(Error::Invalid("trame trop grande"));
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).await?;
    Message::decode(&body).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_with_bytes() {
        let m = Message::FileChunk {
            id: 3,
            offset: 0,
            data: vec![1, 2, 3],
        };
        let enc = m.encode().unwrap();
        // Les octets sont encodés en chaîne d'octets CBOR, pas en tableau d'entiers.
        assert!(enc.len() < 40);
        assert_eq!(Message::decode(&enc).unwrap(), m);
    }

    #[test]
    fn json_uses_base64() {
        let m = Message::ScreenFrame {
            pts_us: 1,
            keyframe: true,
            data: vec![0xFF; 6],
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains("\"////////\""), "{json}");
        assert_eq!(serde_json::from_str::<Message>(&json).unwrap(), m);
    }

    #[test]
    fn optional_bytes_roundtrip() {
        let mut n = PhoneNotification {
            key: "k".into(),
            app_package: "p".into(),
            app_name: "App".into(),
            title: "t".into(),
            text: "x".into(),
            time_ms: 0,
            dismissable: true,
            actions: vec![],
            icon_png: Some(vec![1, 2]),
        };
        let m = Message::Notification(n.clone());
        assert_eq!(Message::decode(&m.encode().unwrap()).unwrap(), m);
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<Message>(&json).unwrap(), m);
        n.icon_png = None;
        let m = Message::Notification(n);
        assert_eq!(Message::decode(&m.encode().unwrap()).unwrap(), m);
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<Message>(&json).unwrap(), m);
    }

    #[test]
    fn unknown_type_is_tolerated() {
        #[derive(Serialize)]
        #[serde(tag = "t", content = "c", rename_all = "snake_case")]
        enum Future {
            Hologram { x: u8 },
        }
        let mut buf = Vec::new();
        ciborium::into_writer(&Future::Hologram { x: 1 }, &mut buf).unwrap();
        assert_eq!(Message::decode(&buf).unwrap(), Message::Unknown);
    }

    #[tokio::test]
    async fn frames_over_stream() {
        let (mut a, mut b) = tokio::io::duplex(1024);
        write_frame(&mut a, &Message::Ping { nonce: 9 })
            .await
            .unwrap();
        drop(a);
        assert_eq!(
            read_frame(&mut b).await.unwrap(),
            Some(Message::Ping { nonce: 9 })
        );
        assert_eq!(read_frame(&mut b).await.unwrap(), None);
    }
}
