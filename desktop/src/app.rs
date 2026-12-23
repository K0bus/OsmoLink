//! Logique de l'application : relie le moteur réseau, l'interface et le
//! système (notifications, presse-papiers, montage, saisie, MPRIS…).

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use osmolink_core::protocol::{CallKind, CallState, MediaAction, MediaInfo, NavKey, TouchAction};
use osmolink_core::{DeviceKind, Engine, Event, Fingerprint, Message};
use slint::{ComponentHandle, Model, SharedString};
use tokio::runtime::Handle;

use crate::fmt;
use crate::i18n::{tr, trf};
use crate::platform::clipboard::Clipboard;
use crate::platform::input::Input;
use crate::platform::media::MediaBridge;
use crate::platform::mount::{self, Mounted};
use crate::platform::notify::{self, Note, Response, Urgency};
use crate::platform::screen::ScreenDecoder;
use crate::settings::Settings;
use crate::ui::{self, ContactData, MessageData, ThreadData, UiState, decode, image, post};
use crate::{CallItem, ContactItem, NotificationItem, NowPlaying, PairedItem, TransferItem};

/// Port local préféré du pont WebDAV.
const BRIDGE_PORT: u16 = 47121;

// Pages de la fenêtre principale (voir `AppWindow` dans app.slint).
const PAGE_HOME: i32 = 0;
const PAGE_CALLS: i32 = 2;
const PAGE_NOTIFICATIONS: i32 = 3;
const PAGE_FILES: i32 = 5;
/// Étiquette de la notification d'appel entrant.
const CALL_TAG: &str = "call";

/// Clic sur une notification : la fenêtre principale s'ouvre à la bonne page.
fn open_page(page: i32) {
    post(move |s| {
        let _ = s.window.show();
        s.window.set_page(page);
        use slint::winit_030::WinitWindowAccessor;
        s.window.window().with_winit_window(|w| w.focus_window());
    });
}

#[derive(Clone, Default)]
struct PhoneInfo {
    fingerprint: Option<Fingerprint>,
    name: String,
    bluetooth_name: String,
    player: Option<String>,
    duration_ms: i64,
}

pub struct App {
    pub rt: Handle,
    pub engine: Engine,
    pub config_dir: PathBuf,
    pub prefs: Mutex<Settings>,
    phone: Mutex<PhoneInfo>,
    pending_pairing: Mutex<Option<Fingerprint>>,
    clipboard: Mutex<Option<Clipboard>>,
    input: Input,
    media: MediaBridge,
    mount: tokio::sync::Mutex<Option<Mounted>>,
    bridge: Mutex<Option<(Fingerprint, SocketAddr)>>,
    screen: Mutex<Option<ScreenDecoder>>,
    next_client_id: AtomicU64,
    last_battery: AtomicI32,
    hosts: Vec<String>,
    /// Audio d'appel : liaisons PipeWire en cours, et si c'est nous qui
    /// avons connecté le mains-libres (on le déconnecte alors en fin d'appel).
    call_audio: Mutex<CallAudio>,
    /// Webcam : caméra virtuelle choisie, puis décodeur une fois la
    /// configuration reçue.
    #[cfg(target_os = "linux")]
    webcam: Mutex<(Option<PathBuf>, Option<crate::platform::webcam::Webcam>)>,
}

// L'audio des appels (HFP) n'existe que sous Linux.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Default)]
struct CallAudio {
    in_call: bool,
    connected_by_us: bool,
    #[cfg(target_os = "linux")]
    routing: Option<crate::platform::call_audio::Routing>,
    /// Fenêtre d'association Bluetooth ouverte.
    pairing: Option<Box<dyn Send>>,
}

impl App {
    pub fn new(
        rt: Handle,
        engine: Engine,
        config_dir: PathBuf,
        prefs: Settings,
        hosts: Vec<String>,
    ) -> Arc<Self> {
        let cache = directories::ProjectDirs::from("dev", "osmolink", "OsmoLink")
            .map(|d| d.cache_dir().to_owned())
            .unwrap_or_else(std::env::temp_dir);
        let app = Arc::new_cyclic(|weak: &std::sync::Weak<App>| {
            let w = weak.clone();
            let media = MediaBridge::start(
                Box::new(move |action| {
                    if let Some(app) = w.upgrade() {
                        app.media_action(action);
                    }
                }),
                cache.join("art"),
            );
            App {
                rt,
                engine,
                config_dir,
                prefs: Mutex::new(prefs),
                phone: Mutex::default(),
                pending_pairing: Mutex::default(),
                clipboard: Mutex::default(),
                input: Input::start(),
                media,
                mount: tokio::sync::Mutex::default(),
                bridge: Mutex::default(),
                screen: Mutex::default(),
                next_client_id: AtomicU64::new(1),
                last_battery: AtomicI32::new(100),
                hosts,
                call_audio: Mutex::default(),
                #[cfg(target_os = "linux")]
                webcam: Mutex::default(),
            }
        });
        let weak = Arc::downgrade(&app);
        let clip = Clipboard::start(move |text| {
            if let Some(app) = weak.upgrade()
                && app.prefs.lock().unwrap().clipboard_auto
            {
                app.send(Message::Clipboard { text });
            }
        });
        *app.clipboard.lock().unwrap() = Some(clip);
        app
    }

    fn current(&self) -> Option<Fingerprint> {
        self.phone.lock().unwrap().fingerprint
    }

    /// Envoie un message au téléphone connecté (sans attendre).
    pub fn send(&self, msg: Message) {
        let Some(fp) = self.current() else { return };
        let engine = self.engine.clone();
        self.rt.spawn(async move {
            if let Err(e) = engine.send(&fp, msg).await {
                tracing::debug!("envoi impossible : {e}");
            }
        });
    }

    fn save_prefs(&self) {
        if let Err(e) = self.prefs.lock().unwrap().save(&self.config_dir) {
            tracing::warn!("préférences non enregistrées : {e}");
        }
    }

    pub fn pairing_uri(&self) -> String {
        self.engine.pairing_offer(self.hosts.clone()).to_uri()
    }

    // ------------------------------------------------------------------
    // Événements du moteur (fil tokio)

    pub async fn run_events(
        self: Arc<Self>,
        mut events: tokio::sync::mpsc::UnboundedReceiver<Event>,
    ) {
        while let Some(ev) = events.recv().await {
            self.handle_event(ev).await;
        }
    }

    async fn handle_event(self: &Arc<Self>, ev: Event) {
        match ev {
            Event::PeerConnected {
                fingerprint,
                name,
                kind,
                ..
            } => {
                if !matches!(kind, DeviceKind::Phone | DeviceKind::Tablet) {
                    return;
                }
                {
                    let mut p = self.phone.lock().unwrap();
                    *p = PhoneInfo {
                        fingerprint: Some(fingerprint),
                        name: name.clone(),
                        ..Default::default()
                    };
                }
                self.refresh_paired();
                post(move |s| {
                    let p = s.phone();
                    p.set_connected(true);
                    // Le téléphone passe : inutile d'alerter sur un pare-feu
                    // dont on n'a pas pu lire les règles.
                    if p.get_firewall() == 2 {
                        p.set_firewall(0);
                    }
                    p.set_name(name.into());
                    sync_tray(s);
                });
                self.send(Message::SmsThreadsRequest);
                self.send(Message::CallLogRequest { limit: 100 });
                self.request_contacts();
                self.refresh_call_audio();
            }
            Event::PeerDisconnected { fingerprint } => {
                if self.current() != Some(fingerprint) {
                    self.refresh_paired();
                    return;
                }
                *self.phone.lock().unwrap() = PhoneInfo::default();
                *self.screen.lock().unwrap() = None;
                *self.bridge.lock().unwrap() = None;
                self.webcam_reset(None);
                self.media.stop();
                if let Some(m) = self.mount.lock().await.take() {
                    let _ = mount::unmount(&m).await;
                }
                self.refresh_paired();
                post(|s| {
                    let p = s.phone();
                    p.set_connected(false);
                    p.set_call_state(SharedString::new());
                    p.set_mirroring(false);
                    p.set_fs_available(false);
                    p.set_fs_mounted(false);
                    p.set_fs_busy(false);
                    p.set_now_playing(NowPlaying::default());
                    s.notifications.clear();
                    s.media = Default::default();
                    s.call_started = None;
                    sync_tray(s);
                });
            }
            Event::Message {
                fingerprint,
                message,
            } => {
                if self.current() == Some(fingerprint) {
                    self.handle_message(message).await;
                }
            }
            Event::PairingRequest {
                fingerprint,
                name,
                sas,
                ..
            } => {
                *self.pending_pairing.lock().unwrap() = Some(fingerprint);
                let n = name.clone();
                post(move |s| {
                    let p = s.phone();
                    p.set_pairing_name(n.into());
                    p.set_pairing_sas(sas.into());
                    p.set_pairing_pending(true);
                    let _ = s.window.show();
                });
            }
            Event::PairingCode { .. } | Event::Discovered { .. } => {}
            Event::Paired { device } => {
                let uri = self.pairing_uri();
                self.refresh_paired();
                post(move |s| {
                    s.phone().set_pairing_pending(false);
                    if let Ok(img) = crate::qr_image(&uri) {
                        s.phone().set_qr_code(img);
                    }
                    s.toast(trf("Paired with {}", &device.name));
                });
            }
            Event::PairingFailed { reason } => {
                post(move |s| {
                    s.phone().set_pairing_pending(false);
                    s.toast(trf("Pairing failed: {}", reason));
                });
            }
            Event::Unpaired { .. } => {
                self.refresh_paired();
                post(|s| s.toast(tr("Device forgotten")));
            }
            Event::Transfer {
                id,
                name,
                incoming,
                done,
                total,
                ..
            } => {
                let progress = if total > 0 {
                    done as f32 / total as f32
                } else {
                    0.0
                };
                post(move |s| {
                    s.upsert_transfer(TransferItem {
                        id: id.to_string().into(),
                        name: name.into(),
                        progress,
                        incoming,
                        finished: false,
                        error: SharedString::new(),
                        path: SharedString::new(),
                    })
                });
            }
            Event::TransferFinished {
                id,
                name,
                incoming,
                path,
                error,
                ..
            } => {
                if incoming
                    && error.is_none()
                    && let Some(p) = path.clone()
                {
                    let mut note = Note::new(tr("File received"), name.clone());
                    note.actions.push(("open".into(), tr("Open")));
                    notify::show(note, move |r| match r {
                        Response::Action(_) => {
                            let _ = open::that_detached(&p);
                        }
                        _ => open_page(PAGE_FILES),
                    });
                }
                post(move |s| {
                    s.upsert_transfer(TransferItem {
                        id: id.to_string().into(),
                        name: name.into(),
                        progress: 1.0,
                        incoming,
                        finished: true,
                        error: error.unwrap_or_default().into(),
                        path: path.unwrap_or_default().into(),
                    })
                });
            }
        }
    }

    async fn handle_message(self: &Arc<Self>, msg: Message) {
        if self.input.handle(&msg) {
            return;
        }
        match msg {
            Message::Battery(b) => {
                let level = b.level as i32;
                let before = self.last_battery.swap(level, Ordering::Relaxed);
                if level <= 15 && before > 15 && !b.charging {
                    let mut n = Note::new(tr("Phone battery low"), format!("{level} %"));
                    n.urgency = Urgency::Critical;
                    n.tag = Some("battery".into());
                    notify::show(n, |_| open_page(PAGE_HOME));
                }
                post(move |s| {
                    s.phone().set_battery_level(level);
                    s.phone().set_charging(b.charging);
                    sync_tray(s);
                });
            }
            Message::Status(st) => {
                if let Some(bt) = st.bluetooth_name.clone() {
                    self.phone.lock().unwrap().bluetooth_name = bt;
                    self.refresh_call_audio();
                }
                post(move |s| {
                    s.phone().set_network(st.network.unwrap_or_default().into());
                    if let (Some(free), Some(total)) = (st.storage_free, st.storage_total)
                        && total > 0
                    {
                        set_storage(s, total, free);
                    }
                });
            }
            Message::Notification(n) => {
                let icon = n.icon_png.as_deref().and_then(|b| decode(b, 96));
                let reply = n.actions.iter().find(|a| a.reply).map(|a| a.id.clone());
                if self.prefs.lock().unwrap().show_notifications {
                    let mut note = Note::new(n.title.clone(), n.text.clone());
                    note.app = n.app_name.clone();
                    if notify::system_mode() && !n.title.is_empty() {
                        // Le système n'affiche pas d'en-tête d'application.
                        note.title = format!("{} · {}", n.title, n.app_name);
                    }
                    note.icon = icon.clone();
                    note.reply = reply.is_some();
                    note.tag = Some(format!("n:{}", n.key));
                    let app = self.clone();
                    let (key, action) = (n.key.clone(), reply.clone().unwrap_or_default());
                    notify::show(note, move |r| match r {
                        Response::Reply(text) => app.send(Message::NotificationAction {
                            key,
                            action_id: action,
                            reply: Some(text),
                        }),
                        _ => open_page(PAGE_NOTIFICATIONS),
                    });
                }
                post(move |s| {
                    let (img, has) = image(&icon);
                    s.upsert_notification(NotificationItem {
                        key: n.key.into(),
                        initial: fmt::initial(&n.app_name).into(),
                        app: n.app_name.into(),
                        title: n.title.into(),
                        text: n.text.into(),
                        time: fmt::when(n.time_ms).into(),
                        icon: img,
                        has_icon: has,
                        can_reply: reply.is_some(),
                        reply_action: reply.unwrap_or_default().into(),
                        dismissable: n.dismissable,
                    });
                });
            }
            Message::NotificationRemoved { key } => {
                notify::close(&format!("n:{key}"));
                post(move |s| s.remove_notification(&key))
            }
            Message::SmsThreads { threads } => {
                let data: Vec<ThreadData> = threads
                    .into_iter()
                    .map(|t| ThreadData {
                        id: t.thread_id,
                        title: if t.names.iter().any(|n| !n.is_empty()) {
                            t.names
                                .iter()
                                .zip(&t.addresses)
                                .map(|(n, a)| if n.is_empty() { a.clone() } else { n.clone() })
                                .collect::<Vec<_>>()
                                .join(", ")
                        } else {
                            t.addresses.join(", ")
                        },
                        addresses: t.addresses,
                        snippet: t.snippet,
                        date_ms: t.date_ms,
                        unread: t.unread,
                        avatar: t.avatar_png.as_deref().and_then(|b| decode(b, 96)),
                        kind: t.kind,
                        known: t.known,
                        rcs_reply: t.rcs_reply,
                    })
                    .collect();
                post(move |s| {
                    s.phone().set_threads_loading(false);
                    s.set_threads(data);
                });
            }
            Message::SmsMessages {
                thread_id,
                messages,
            } => {
                let data: Vec<MessageData> = messages.into_iter().map(message_data).collect();
                post(move |s| {
                    if s.current_thread == Some(thread_id) {
                        s.set_messages(data);
                    }
                });
            }
            Message::SmsReceived(m) => {
                let thread_id = m.thread_id;
                let data = message_data(m.clone());
                let app = self.clone();
                post(move |s| {
                    // Nouvelle conversation démarrée depuis le PC : on l'adopte.
                    if s.current_thread.is_none()
                        && data.outgoing
                        && s.messages_all
                            .iter()
                            .any(|x| x.pending.is_some() && x.body == data.body)
                    {
                        s.current_thread = Some(thread_id);
                        s.phone().set_current_thread(thread_id.to_string().into());
                    }
                    if s.current_thread == Some(thread_id) {
                        s.add_message(data.clone());
                        // Lu seulement si la fenêtre est vraiment affichée.
                        if !data.outgoing && s.window.window().is_visible() {
                            app.send(Message::SmsMarkRead { thread_id });
                        }
                    }
                    match s.threads_all.iter_mut().find(|t| t.id == thread_id) {
                        Some(t) => {
                            t.snippet = data.body.clone();
                            t.date_ms = data.date_ms;
                            if !data.outgoing && s.current_thread != Some(thread_id) {
                                t.unread += 1;
                            }
                            let all = std::mem::take(&mut s.threads_all);
                            s.set_threads(all);
                        }
                        None => app.send(Message::SmsThreadsRequest),
                    }
                });
            }
            Message::SmsSendResult {
                client_id,
                ok,
                kind,
                ..
            } => post(move |s| {
                s.send_result(client_id, ok, kind);
                if !ok {
                    s.toast(tr("Message not sent"));
                }
            }),
            Message::Contacts {
                contacts,
                full,
                last,
            } => {
                let data: Vec<ContactData> = contacts
                    .into_iter()
                    .map(|c| ContactData {
                        photo: c.photo_png.as_deref().and_then(|b| decode(b, 96)),
                        name: c.name,
                        numbers: c.numbers,
                    })
                    .collect();
                post(move |s| {
                    if full {
                        // Carnet complet, reçu par pages.
                        s.directory_incoming.extend(data);
                        if last {
                            s.directory_all = std::mem::take(&mut s.directory_incoming);
                            s.directory_all.sort_by_key(|c| c.name.to_lowercase());
                            s.phone().set_contacts_loading(false);
                            s.refresh_directory();
                            let threads = std::mem::take(&mut s.threads_all);
                            s.set_threads(threads);
                            s.refresh_call_names();
                        }
                    } else {
                        // Réponse à une recherche (carnet pas encore reçu).
                        let items: Vec<ContactItem> = data
                            .iter()
                            .flat_map(|c| {
                                c.numbers.iter().map(|n| ContactItem {
                                    name: c.name.clone().into(),
                                    number: n.clone().into(),
                                    initial: fmt::initial(&c.name).into(),
                                    ..Default::default()
                                })
                            })
                            .take(6)
                            .collect();
                        s.contacts.set_vec(items);
                    }
                });
            }
            Message::Call(ev) => self.on_call(ev),
            Message::BluetoothBondResult { ok, error } => {
                self.call_audio.lock().unwrap().pairing = None;
                post(move |s| {
                    s.toast(if ok {
                        tr("Phone paired over Bluetooth")
                    } else {
                        trf("Bluetooth pairing failed: {}", error.unwrap_or_default())
                    })
                });
                self.refresh_call_audio();
            }
            Message::CallLog { entries } => {
                let items: Vec<CallItem> = entries
                    .into_iter()
                    .map(|e| CallItem {
                        name: e.name.unwrap_or_default().into(),
                        number: e.number.into(),
                        kind: match e.kind {
                            CallKind::Incoming => 0,
                            CallKind::Outgoing => 1,
                            CallKind::Missed => 2,
                            CallKind::Rejected => 3,
                        },
                        time: fmt::when(e.date_ms).into(),
                        duration: fmt::duration(e.duration_s).into(),
                    })
                    .collect();
                post(move |s| {
                    s.calls.set_vec(items);
                    s.refresh_call_names();
                });
            }
            Message::MediaState(info) => self.on_media(info),
            Message::MediaStopped { .. } => {
                self.media.stop();
                self.phone.lock().unwrap().player = None;
                post(|s| {
                    s.phone().set_now_playing(NowPlaying::default());
                    s.media = Default::default();
                });
            }
            Message::Clipboard { text } => {
                if let Some(c) = self.clipboard.lock().unwrap().as_ref() {
                    c.set(text);
                }
            }
            Message::OpenUrl { url } => {
                if url.starts_with("http://") || url.starts_with("https://") {
                    let _ = open::that_detached(&url);
                    notify::show(Note::new(tr("Your phone shared a link"), url), |_| {});
                }
            }
            Message::FileSystemAvailable { total, free, .. } => post(move |s| {
                s.phone().set_fs_available(true);
                set_storage(s, total, free);
            }),
            Message::ScreenConfig { width, height } => {
                let ratio = if height > 0 {
                    width as f32 / height as f32
                } else {
                    0.5
                };
                post(move |s| s.phone().set_screen_ratio(ratio));
            }
            Message::ScreenFrame { data, keyframe, .. } => {
                if let Some(d) = self.screen.lock().unwrap().as_ref() {
                    d.push(data, keyframe);
                }
            }
            Message::CameraConfig {
                width,
                height,
                rotation,
                ..
            } => self.webcam_config(width, height, rotation),
            Message::CameraFrame { data, keyframe, .. } => {
                #[cfg(target_os = "linux")]
                if let Some(w) = self.webcam.lock().unwrap().1.as_ref() {
                    w.push(data, keyframe);
                }
                #[cfg(not(target_os = "linux"))]
                let _ = (data, keyframe);
            }
            Message::CameraStopped { reason } => self.webcam_reset(reason),
            Message::ScreenStop => {
                *self.screen.lock().unwrap() = None;
                post(|s| {
                    s.phone().set_mirroring(false);
                    s.phone().set_screen(slint::Image::default());
                });
            }
            Message::Ring => {
                let mut n = Note::new("OsmoLink", tr("Your phone is ringing"));
                n.urgency = Urgency::Critical;
                notify::show(n, |_| open_page(PAGE_HOME));
            }
            _ => {}
        }
    }

    fn on_call(self: &Arc<Self>, ev: osmolink_core::protocol::CallEvent) {
        let name = ev.name.clone().unwrap_or_default();
        let number = if ev.number.is_empty() {
            tr("Unknown number")
        } else {
            ev.number.clone()
        };
        let photo = ev.photo_png.as_deref().and_then(|b| decode(b, 256));
        match ev.state {
            CallState::Ringing => {
                let mut n = Note::new(
                    tr("Incoming call"),
                    if name.is_empty() {
                        number.clone()
                    } else {
                        format!("{name} · {number}")
                    },
                );
                n.urgency = Urgency::Critical;
                n.icon = photo.clone();
                n.actions = vec![
                    ("answer".into(), tr("Answer")),
                    ("decline".into(), tr("Decline")),
                ];
                n.tag = Some(CALL_TAG.into());
                let app = self.clone();
                notify::show(n, move |r| match r {
                    Response::Action(a) if a == "answer" => app.send(Message::CallAnswer),
                    Response::Action(a) if a == "decline" => app.send(Message::CallReject),
                    _ => post(|s| {
                        let _ = s.window.show();
                    }),
                });
            }
            CallState::Missed => {
                notify::show(
                    Note::new(
                        tr("Missed call"),
                        if name.is_empty() {
                            number.clone()
                        } else {
                            name.clone()
                        },
                    ),
                    |_| open_page(PAGE_CALLS),
                );
                self.send(Message::CallLogRequest { limit: 100 });
            }
            CallState::Ended => self.send(Message::CallLogRequest { limit: 100 }),
            _ => {}
        }
        if ev.state != CallState::Ringing {
            // Décroché, refusé ou manqué : la carte d'appel entrant n'a plus lieu d'être.
            notify::close(CALL_TAG);
        }
        self.call_audio_for(ev.state);
        post(move |s| {
            let p = s.phone();
            let state = match ev.state {
                CallState::Ringing => "ringing",
                CallState::Dialing => "dialing",
                CallState::Active => "active",
                CallState::Ended | CallState::Missed => "",
            };
            p.set_call_state(state.into());
            p.set_call_name(name.clone().into());
            p.set_call_number(number.into());
            p.set_call_initial(fmt::initial(if name.is_empty() { "#" } else { &name }).into());
            let (img, has) = image(&photo);
            p.set_call_photo(img);
            p.set_call_has_photo(has);
            if state == "active" {
                if s.call_started.is_none() {
                    s.call_started = Some(Instant::now());
                    s.phone().set_call_duration("0:00".into());
                }
            } else {
                s.call_started = None;
            }
            if state == "ringing" {
                let _ = s.window.show();
            }
        });
    }

    fn on_media(&self, info: MediaInfo) {
        {
            let mut p = self.phone.lock().unwrap();
            p.player = Some(info.player.clone());
            p.duration_ms = info.duration_ms;
        }
        let art = info.art_png.as_deref().and_then(|b| decode(b, 512));
        self.media.update(info.clone());
        post(move |s| {
            let (img, has) = image(&art);
            let progress = if info.duration_ms > 0 {
                info.position_ms as f32 / info.duration_ms as f32
            } else {
                0.0
            };
            s.phone().set_now_playing(NowPlaying {
                available: true,
                title: info.title.into(),
                artist: info.artist.into(),
                app: info.player_name.into(),
                playing: info.playing,
                progress,
                position: fmt::clock(info.position_ms).into(),
                duration: fmt::clock(info.duration_ms).into(),
                art: img,
                has_art: has,
                volume: info.volume.unwrap_or(0) as i32,
                has_volume: info.volume.is_some(),
            });
            s.media = ui::MediaClock {
                position_ms: info.position_ms,
                duration_ms: info.duration_ms,
                playing: info.playing,
                at: Some(Instant::now()),
            };
        });
    }

    fn media_action(&self, action: MediaAction) {
        let player = self.phone.lock().unwrap().player.clone();
        self.send(Message::MediaCommand { player, action });
    }

    fn refresh_paired(&self) {
        let items: Vec<PairedItem> = self
            .engine
            .paired()
            .into_iter()
            .map(|d| PairedItem {
                fingerprint: d.fingerprint.to_hex().into(),
                name: d.name.into(),
                short: d.fingerprint.short().into(),
                connected: self.engine.is_connected(&d.fingerprint),
                phone: matches!(d.kind, DeviceKind::Phone | DeviceKind::Tablet),
            })
            .collect();
        post(move |s| s.paired.set_vec(items));
    }

    fn refresh_call_audio(&self) {
        #[cfg(target_os = "linux")]
        {
            let name = self.phone.lock().unwrap().bluetooth_name.clone();
            self.rt.spawn(async move {
                use crate::platform::bluetooth::{AudioState, audio_state};
                let state = audio_state(&name).await;
                post(move |s| {
                    let p = s.phone();
                    let (bt, avail, conn, text) = match state {
                        AudioState::NoBluetooth => (false, false, false, tr("Bluetooth is not available on this PC.")),
                        AudioState::NotPaired => (true, false, false, tr("Pair your phone with this PC over Bluetooth first: OsmoLink can do it for you.")),
                        AudioState::Ready => (true, true, false, tr("Your phone's calls can be heard and answered with this PC's microphone and speakers.")),
                        AudioState::Connected => (true, true, true, tr("This PC is your phone's hands-free kit.")),
                    };
                    p.set_bluetooth_available(bt);
                    p.set_call_audio_available(avail);
                    p.set_call_audio_connected(conn);
                    p.set_call_audio_status(text.into());
                    p.set_call_audio_pairable(matches!(state, AudioState::NotPaired));
                });
            });
        }
        #[cfg(not(target_os = "linux"))]
        post(|s| {
            s.phone()
                .set_call_audio_status(tr("Only available on Linux for now.").into())
        });
    }

    // ------------------------------------------------------------------
    // Actions de l'interface (fil Slint)

    pub fn bind(self: &Arc<Self>, s: &mut UiState) {
        let prefs = self.prefs.lock().unwrap().clone();
        s.filter_unknown = prefs.filter_unknown;
        s.spam = prefs.spam_numbers.iter().cloned().collect();
        s.not_spam = prefs.not_spam_numbers.iter().cloned().collect();
        let p = s.phone();
        p.set_clipboard_auto(prefs.clipboard_auto);
        p.set_show_notifications(prefs.show_notifications);
        p.set_system_notifications(prefs.system_notifications);
        notify::set_system(prefs.system_notifications);
        notify::set_style(prefs.theme_mode, prefs.reduce_motion);
        p.on_test_notification(|| {
            let mut n = Note::new(
                tr("OsmoLink notifications"),
                tr("Phone notifications, calls and received files appear here."),
            );
            n.tag = Some("test".into());
            notify::show(n, |_| {});
        });
        p.set_start_hidden(prefs.start_hidden);
        p.set_autostart(crate::platform::autostart::enabled());
        p.on_set_autostart(|on| {
            if let Err(e) = crate::platform::autostart::set(on) {
                ui::with(|s| {
                    s.phone()
                        .set_autostart(crate::platform::autostart::enabled());
                    s.toast(trf("Could not change the startup setting: {}", e));
                });
            }
        });
        p.set_downloads_dir(prefs.downloads().display().to_string().into());
        p.set_app_version(env!("CARGO_PKG_VERSION").into());
        p.set_filter_unknown(prefs.filter_unknown);
        p.set_call_audio_auto(prefs.call_audio_auto);
        self.refresh_paired();
        self.refresh_call_audio();
        Self::check_firewall();

        // Un téléphone déjà appairé se reconnecte en général en quelques
        // secondes : on l'attend avant de montrer le code d'appairage.
        let known = self
            .engine
            .paired()
            .into_iter()
            .find(|d| matches!(d.kind, DeviceKind::Phone | DeviceKind::Tablet));
        if let Some(d) = known {
            p.set_searching(true);
            p.set_searching_name(d.name.into());
            slint::Timer::single_shot(SEARCH_DELAY, || {
                ui::with(|s| s.phone().set_searching(false));
            });
        }

        p.on_open_firewall(|| {
            ui::with(|s| s.phone().set_firewall(3));
            std::thread::spawn(|| {
                let r = crate::platform::firewall::open();
                // Après un ajout réussi, on croit la règle : relire les ports
                // peut exiger un mot de passe (état « inconnu »).
                let state = match r {
                    Ok(()) => crate::platform::firewall::State::Open,
                    Err(_) => crate::platform::firewall::check(),
                };
                post(move |s| {
                    s.phone().set_firewall(firewall_code(state));
                    match r {
                        Ok(()) => s.toast(tr("OsmoLink is now allowed by the firewall")),
                        Err(e) => s.toast(trf("Firewall not changed: {}", e)),
                    }
                });
            });
        });

        let a = self.clone();
        p.on_dismiss_notification(move |key| {
            a.send(Message::NotificationDismiss {
                key: key.to_string(),
            });
            ui::with(|s| s.remove_notification(&key));
        });
        let a = self.clone();
        p.on_clear_notifications(move || {
            ui::with(|s| {
                let keys: Vec<String> = s
                    .notifications
                    .iter()
                    .filter(|n| n.dismissable)
                    .map(|n| n.key.to_string())
                    .collect();
                for key in keys {
                    a.send(Message::NotificationDismiss { key: key.clone() });
                    s.remove_notification(&key);
                }
            });
        });
        let a = self.clone();
        p.on_reply_notification(move |key, action, text| {
            a.send(Message::NotificationAction {
                key: key.to_string(),
                action_id: action.to_string(),
                reply: Some(text.to_string()),
            });
        });
        p.on_open_notification_app(|_| {});

        let a = self.clone();
        p.on_refresh_threads(move || a.send(Message::SmsThreadsRequest));
        p.on_filter_threads(|t| {
            ui::with(|s| {
                s.thread_filter = t.to_string();
                s.refresh_threads();
            });
        });
        let a = self.clone();
        p.on_open_thread(move |id| a.open_thread(&id));
        let a = self.clone();
        p.on_send_message(move |target, body| a.send_sms(&target, &body));
        let a = self.clone();
        p.on_search_contacts(move |q| {
            let q = q.to_string();
            let local = ui::with(|s| {
                if q.trim().is_empty() {
                    s.contacts.clear();
                    return true;
                }
                if s.directory_all.is_empty() {
                    return false;
                }
                let found = s.search_directory(&q, 6);
                s.contacts.set_vec(found);
                true
            })
            .unwrap_or(true);
            if !local {
                a.send(Message::ContactsRequest { query: q });
            }
        });
        p.on_add_recipient(|text| {
            ui::with(|s| {
                let text = text.trim().to_owned();
                if text.is_empty() {
                    return;
                }
                if crate::ui::looks_like_number(&text) {
                    s.add_recipient("", &text);
                } else if let Some(c) = s.contacts.row_data(0) {
                    s.add_recipient(&c.name, &c.number);
                } else {
                    s.toast(tr("No contact with this name"));
                    return;
                }
                s.contacts.clear();
                s.phone().set_compose_to(SharedString::new());
            });
        });
        p.on_pick_recipient(|name, number| {
            ui::with(|s| {
                s.add_recipient(&name, &number);
                s.contacts.clear();
                s.phone().set_compose_to(SharedString::new());
            });
        });
        p.on_remove_recipient(|i| {
            ui::with(|s| {
                if (i as usize) < s.recipients.row_count() {
                    s.recipients.remove(i as usize);
                }
            });
        });
        p.on_set_threads_tab(|i| {
            ui::with(|s| {
                s.threads_tab = i;
                s.filter_unknown = s.phone().get_filter_unknown();
                s.refresh_threads();
            });
        });
        let a = self.clone();
        p.on_mark_spam(move |spam| {
            ui::with(|s| {
                let Some(t) = s.current_thread.and_then(|id| s.thread(id)) else {
                    return;
                };
                let keys: Vec<String> = t
                    .addresses
                    .iter()
                    .map(|x| crate::ui::number_key(x))
                    .collect();
                for k in keys {
                    if spam {
                        s.not_spam.remove(&k);
                        s.spam.insert(k);
                    } else {
                        s.spam.remove(&k);
                        s.not_spam.insert(k);
                    }
                }
                s.toast(if spam {
                    tr("Moved to Filtered")
                } else {
                    tr("Moved back to Conversations")
                });
                s.refresh_threads();
                let mut prefs = a.prefs.lock().unwrap();
                prefs.spam_numbers = s.spam.iter().cloned().collect();
                prefs.not_spam_numbers = s.not_spam.iter().cloned().collect();
            });
            a.save_prefs();
        });
        p.on_filter_directory(|q| {
            ui::with(|s| {
                s.directory_filter = q.to_string();
                s.refresh_directory();
            });
        });
        let a = self.clone();
        p.on_refresh_contacts(move || a.request_contacts());

        let a = self.clone();
        p.on_answer_call(move || a.send(Message::CallAnswer));
        let a = self.clone();
        p.on_reject_call(move || a.send(Message::CallReject));
        let a = self.clone();
        p.on_hang_up(move || a.send(Message::CallHangUp));
        let a = self.clone();
        p.on_dial(move |n| {
            a.send(Message::CallDial {
                number: n.to_string(),
            })
        });
        p.on_drop_last(|s| {
            let mut s = s.to_string();
            s.pop();
            s.into()
        });
        let a = self.clone();
        p.on_refresh_calls(move || a.send(Message::CallLogRequest { limit: 100 }));

        let a = self.clone();
        p.on_media(move |action| {
            let action = match action.as_str() {
                "previous" => MediaAction::Previous,
                "next" => MediaAction::Next,
                _ => MediaAction::PlayPause,
            };
            a.media_action(action);
        });
        let a = self.clone();
        p.on_media_seek(move |f| {
            let d = a.phone.lock().unwrap().duration_ms;
            a.media_action(MediaAction::Seek {
                position_ms: (f.clamp(0.0, 1.0) as f64 * d as f64) as i64,
            });
            ui::with(|s| {
                s.media.position_ms = (f as f64 * d as f64) as i64;
                s.media.at = Some(Instant::now());
            });
        });
        let a = self.clone();
        p.on_media_volume(move |v| {
            a.media_action(MediaAction::Volume {
                percent: v.clamp(0, 100) as u8,
            })
        });

        let a = self.clone();
        p.on_send_file(move || a.pick_and_send());
        let a = self.clone();
        p.on_send_clipboard(move || {
            let text = a.clipboard.lock().unwrap().as_ref().and_then(|c| c.get());
            match text {
                Some(text) => {
                    a.send(Message::Clipboard { text });
                    ui::with(|s| s.toast(tr("Clipboard sent")));
                }
                None => {
                    ui::with(|s| s.toast(tr("Clipboard is empty")));
                }
            }
        });
        let a = self.clone();
        p.on_ring_phone(move || {
            a.send(Message::Ring);
            ui::with(|s| s.toast(tr("Your phone is ringing")));
        });
        let a = self.clone();
        p.on_mount_files(move || a.mount_files());
        let a = self.clone();
        p.on_unmount_files(move || {
            let a = a.clone();
            a.rt.clone().spawn(async move {
                if let Some(m) = a.mount.lock().await.take() {
                    let _ = mount::unmount(&m).await;
                }
                post(|s| {
                    s.phone().set_fs_mounted(false);
                    s.toast(tr("Drive unmounted"));
                });
            });
        });
        let a = self.clone();
        p.on_open_files(move || {
            let a = a.clone();
            a.rt.clone().spawn(async move {
                if let Some(m) = a.mount.lock().await.as_ref() {
                    mount::open(m);
                }
            });
        });
        p.on_open_transfer(|path| {
            let _ = open::that_detached(path.as_str());
        });
        let a = self.clone();
        p.on_choose_downloads(move || {
            let a = a.clone();
            std::thread::spawn(move || {
                let Some(dir) = rfd::FileDialog::new()
                    .set_title(tr("Received files folder"))
                    .pick_folder()
                else {
                    return;
                };
                a.engine.set_downloads_dir(dir.clone());
                a.prefs.lock().unwrap().downloads_dir = Some(dir.clone());
                a.save_prefs();
                post(move |s| {
                    s.phone()
                        .set_downloads_dir(dir.display().to_string().into())
                });
            });
        });

        let a = self.clone();
        p.on_start_mirror(move || a.start_mirror());
        let a = self.clone();
        p.on_webcam_start(move || a.webcam_start());
        let a = self.clone();
        p.on_webcam_stop(move || {
            a.send(Message::CameraStop);
            a.webcam_reset(None);
        });
        Self::webcam_status(&p, 0);
        let a = self.clone();
        p.on_stop_mirror(move || {
            a.send(Message::ScreenStop);
            *a.screen.lock().unwrap() = None;
            ui::with(|s| {
                s.phone().set_mirroring(false);
                s.phone().set_screen(slint::Image::default());
            });
        });
        let a = self.clone();
        p.on_screen_touch(move |kind, x, y| {
            let msg = match kind {
                0 => Message::ScreenTouch {
                    action: TouchAction::Down,
                    x,
                    y,
                },
                1 => Message::ScreenTouch {
                    action: TouchAction::Move,
                    x,
                    y,
                },
                2 => Message::ScreenTouch {
                    action: TouchAction::Up,
                    x,
                    y,
                },
                _ => Message::ScreenScroll { x, y: 0.5, dy: y },
            };
            a.send(msg);
        });
        let a = self.clone();
        p.on_screen_nav(move |k| {
            let key = match k.as_str() {
                "back" => NavKey::Back,
                "home" => NavKey::Home,
                _ => NavKey::Recents,
            };
            a.send(Message::ScreenNav { key });
        });

        let a = self.clone();
        p.on_connect_call_audio(move || a.call_audio(true));
        let a = self.clone();
        p.on_disconnect_call_audio(move || a.call_audio(false));
        let a = self.clone();
        p.on_pair_bluetooth(move || a.pair_bluetooth());

        let a = self.clone();
        p.on_respond_pairing(move |accept| {
            if let Some(fp) = a.pending_pairing.lock().unwrap().take() {
                a.engine.respond_pairing(&fp, accept);
            }
            ui::with(|s| s.phone().set_pairing_pending(false));
        });
        let a = self.clone();
        p.on_unpair(move |hex| {
            let Ok(fp) = Fingerprint::from_hex(&hex) else {
                return;
            };
            let engine = a.engine.clone();
            a.rt.spawn(async move { engine.unpair(&fp).await });
        });
        let a = self.clone();
        p.on_settings_changed(move || {
            ui::with(|s| {
                let p = s.phone();
                let mut prefs = a.prefs.lock().unwrap();
                prefs.clipboard_auto = p.get_clipboard_auto();
                prefs.show_notifications = p.get_show_notifications();
                prefs.system_notifications = p.get_system_notifications();
                notify::set_system(prefs.system_notifications);
                prefs.start_hidden = p.get_start_hidden();
                prefs.filter_unknown = p.get_filter_unknown();
                prefs.call_audio_auto = p.get_call_audio_auto();
                prefs.reduce_motion = s.window.global::<crate::Tokens>().get_reduce_motion();
                notify::set_style(prefs.theme_mode, prefs.reduce_motion);
            });
            a.save_prefs();
        });
        let a = self.clone();
        p.on_theme_changed(move |mode| {
            let reduce_motion = {
                let mut prefs = a.prefs.lock().unwrap();
                prefs.theme_mode = mode;
                prefs.reduce_motion
            };
            notify::set_style(mode, reduce_motion);
            a.save_prefs();
        });
        p.on_quit(|| {
            let _ = slint::quit_event_loop();
        });
    }

    fn open_thread(self: &Arc<Self>, id: &str) {
        if let Some(number) = id.strip_prefix("to:") {
            // Nouveau message (depuis le journal d'appels, par exemple).
            let existing = ui::with(|s| s.thread_for_address(number)).flatten();
            if let Some(tid) = existing {
                return self.open_thread(&tid.to_string());
            }
            let number = number.to_owned();
            ui::with(|s| {
                s.current_thread = None;
                s.messages_all.clear();
                s.render_messages();
                s.recipients.clear();
                s.contacts.clear();
                if !number.is_empty() {
                    s.add_recipient("", &number);
                }
                let p = s.phone();
                p.set_composing_new(true);
                p.set_compose_to(SharedString::new());
                p.set_current_thread(SharedString::new());
                p.set_send_channel("SMS".into());
            });
            return;
        }
        let Ok(tid) = id.parse::<i64>() else {
            // Nouveau message vierge.
            return self.open_thread("to:");
        };
        ui::with(|s| {
            s.current_thread = Some(tid);
            s.messages_all.clear();
            s.render_messages();
            let (title, addresses) = s
                .thread(tid)
                .map(|t| (t.title.clone(), t.addresses.join(", ")))
                .unwrap_or_default();
            if let Some(t) = s.threads_all.iter_mut().find(|t| t.id == tid) {
                t.unread = 0;
            }
            s.refresh_threads();
            let p = s.phone();
            p.set_composing_new(false);
            p.set_current_thread(tid.to_string().into());
            p.set_current_title(title.into());
            p.set_current_addresses(addresses.into());
        });
        self.send(Message::SmsMessagesRequest {
            thread_id: tid,
            before_ms: None,
            limit: 80,
        });
        self.send(Message::SmsMarkRead { thread_id: tid });
    }

    fn send_sms(self: &Arc<Self>, target: &str, body: &str) {
        let body = body.trim().to_owned();
        if body.is_empty() {
            return;
        }
        let thread_id = target.parse::<i64>().ok();
        let addresses: Vec<String> = if let Some(typed) = target.strip_prefix("to:") {
            // Destinataires en pastilles, plus ce qui reste tapé dans le champ.
            let typed = typed.trim().to_owned();
            let resolved = ui::with(move |s| {
                if !typed.is_empty() {
                    if crate::ui::looks_like_number(&typed) {
                        s.add_recipient("", &typed);
                    } else if let Some(c) = s.contacts.row_data(0) {
                        s.add_recipient(&c.name, &c.number);
                    } else {
                        s.toast(tr("No contact with this name"));
                        return None;
                    }
                    s.contacts.clear();
                    s.phone().set_compose_to(SharedString::new());
                }
                let list: Vec<String> = s.recipients.iter().map(|r| r.number.to_string()).collect();
                if list.is_empty() {
                    s.toast(tr("Add a recipient first"));
                    return None;
                }
                s.recipients.clear();
                Some(list)
            })
            .flatten();
            let Some(list) = resolved else { return };
            list
        } else {
            let Ok(tid) = target.parse::<i64>() else {
                return;
            };
            ui::with(|s| s.thread(tid).map(|t| t.addresses.clone()))
                .flatten()
                .unwrap_or_default()
        };
        if addresses.is_empty() {
            return;
        }
        let client_id = self.next_client_id.fetch_add(1, Ordering::Relaxed);
        let now = chrono::Local::now().timestamp_millis();
        let new_conv = target.starts_with("to:");
        let addrs = addresses.clone();
        let b = body.clone();
        ui::with(move |s| {
            if new_conv {
                let existing = if addrs.len() == 1 {
                    s.thread_for_address(&addrs[0])
                } else {
                    None
                };
                s.current_thread = existing;
                if existing.is_none() {
                    s.messages_all.clear();
                }
                let p = s.phone();
                p.set_composing_new(false);
                p.set_current_thread(existing.map(|t| t.to_string()).unwrap_or_default().into());
                p.set_current_title(addrs.join(", ").into());
                p.set_current_addresses(addrs.join(", ").into());
            }
            s.add_message(MessageData {
                id: -(client_id as i64),
                body: b,
                date_ms: now,
                outgoing: true,
                image: None,
                pending: Some(client_id),
                failed: false,
                kind: osmolink_core::protocol::SmsKind::Sms,
                sender: None,
            });
        });
        self.send(Message::SmsSend {
            client_id,
            addresses,
            body,
            via: Default::default(),
            thread_id,
        });
    }

    fn pick_and_send(self: &Arc<Self>) {
        let Some(fp) = self.current() else {
            ui::with(|s| s.toast(tr("Phone not connected")));
            return;
        };
        let a = self.clone();
        std::thread::spawn(move || {
            let Some(files) = rfd::FileDialog::new()
                .set_title(tr("Choose files to send"))
                .pick_files()
            else {
                return;
            };
            for path in files {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let engine = a.engine.clone();
                a.rt.spawn(async move {
                    let id = engine.send_file(fp, path);
                    post(move |s| {
                        s.upsert_transfer(TransferItem {
                            id: id.to_string().into(),
                            name: name.clone().into(),
                            progress: 0.0,
                            incoming: false,
                            finished: false,
                            error: SharedString::new(),
                            path: SharedString::new(),
                        });
                        s.toast(trf("Sending {}…", name));
                    });
                });
            }
        });
    }

    fn mount_files(self: &Arc<Self>) {
        let Some(fp) = self.current() else { return };
        ui::with(|s| s.phone().set_fs_busy(true));
        let a = self.clone();
        self.rt.spawn(async move {
            let result: anyhow::Result<String> = async {
                let existing = *a.bridge.lock().unwrap();
                let addr = match existing {
                    Some((f, addr)) if f == fp => addr,
                    _ => {
                        let addr =
                            osmolink_core::webdav::start_bridge(a.engine.clone(), fp, BRIDGE_PORT)
                                .await?;
                        *a.bridge.lock().unwrap() = Some((fp, addr));
                        addr
                    }
                };
                let name = a.phone.lock().unwrap().name.clone();
                let m = mount::mount(addr, &name).await?;
                let loc = m.location.clone();
                mount::open(&m);
                *a.mount.lock().await = Some(m);
                Ok(loc)
            }
            .await;
            post(move |s| {
                let p = s.phone();
                p.set_fs_busy(false);
                match result {
                    Ok(loc) => {
                        p.set_fs_mounted(true);
                        p.set_fs_location(loc.clone().into());
                        s.toast(trf("Mounted at {}", loc));
                    }
                    Err(e) => s.toast(trf("Could not mount the drive: {}", e)),
                }
            });
        });
    }

    fn start_mirror(self: &Arc<Self>) {
        let decoder = ScreenDecoder::start(|px| {
            post(move |s| s.phone().set_screen(slint::Image::from_rgba8(px)));
        });
        match decoder {
            Ok(d) => {
                *self.screen.lock().unwrap() = Some(d);
                self.send(Message::ScreenStart {
                    max_size: 1280,
                    fps: 30,
                    bitrate: 6_000_000,
                });
                ui::with(|s| s.phone().set_mirroring(true));
            }
            Err(e) => tracing::warn!("décodeur vidéo indisponible : {e}"),
        }
    }

    // ------------------------------------------------------------------
    // Webcam

    fn webcam_status(p: &crate::Phone, state: i32) {
        p.set_webcam(state);
        #[cfg(target_os = "linux")]
        {
            p.set_webcam_supported(true);
            let text = match state {
                2 => crate::platform::webcam::find_device()
                    .map(|d| {
                        trf(
                            "Video apps can now pick “OsmoLink” ({}) as their camera.",
                            d.display(),
                        )
                    })
                    .unwrap_or_default(),
                1 => tr("Starting the phone camera…"),
                _ if crate::platform::webcam::find_device().is_some() => {
                    tr("Use your phone's camera in video calls on this PC.")
                }
                _ if crate::platform::webcam::module_available() => tr(
                    "Use your phone's camera in video calls on this PC. The first time, your administrator password is asked to add a virtual camera.",
                ),
                _ => tr(
                    "Install the v4l2loopback package of your distribution to use your phone as a webcam.",
                ),
            };
            p.set_webcam_status(text.into());
        }
        #[cfg(not(target_os = "linux"))]
        {
            p.set_webcam_supported(false);
            p.set_webcam_status(tr("Only available on Linux for now.").into());
        }
    }

    fn webcam_start(self: &Arc<Self>) {
        #[cfg(target_os = "linux")]
        {
            let facing = ui::with(|s| {
                let p = s.phone();
                Self::webcam_status(&p, 1);
                if p.get_webcam_facing() == 1 {
                    osmolink_core::protocol::CameraFacing::Back
                } else {
                    osmolink_core::protocol::CameraFacing::Front
                }
            })
            .unwrap_or_default();
            let a = self.clone();
            std::thread::spawn(move || match crate::platform::webcam::enable() {
                Ok(dev) => {
                    a.webcam.lock().unwrap().0 = Some(dev);
                    a.send(Message::CameraStart {
                        facing,
                        max_size: 1280,
                        fps: 30,
                        bitrate: 4_000_000,
                    });
                }
                Err(e) => {
                    let e = e.to_string();
                    post(move |s| {
                        Self::webcam_status(&s.phone(), 0);
                        s.toast(trf("Could not start the webcam: {}", e));
                    });
                }
            });
        }
    }

    fn webcam_config(self: &Arc<Self>, width: u32, height: u32, rotation: u16) {
        #[cfg(target_os = "linux")]
        {
            let mut w = self.webcam.lock().unwrap();
            let Some(dev) = w.0.clone() else { return };
            tracing::info!("webcam {width}×{height}, rotation {rotation}°");
            let a = Arc::downgrade(self);
            match crate::platform::webcam::Webcam::start(dev, rotation, move |e| {
                if let Some(a) = a.upgrade() {
                    a.send(Message::CameraStop);
                    a.webcam_reset(Some(e));
                }
            }) {
                Ok(cam) => {
                    w.1 = Some(cam);
                    post(|s| Self::webcam_status(&s.phone(), 2));
                }
                Err(e) => {
                    drop(w);
                    self.send(Message::CameraStop);
                    self.webcam_reset(Some(e.to_string()));
                }
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (width, height, rotation);
    }

    fn webcam_reset(&self, reason: Option<String>) {
        #[cfg(target_os = "linux")]
        {
            *self.webcam.lock().unwrap() = (None, None);
        }
        post(move |s| {
            Self::webcam_status(&s.phone(), 0);
            if let Some(r) = reason {
                s.toast(trf("Webcam stopped: {}", r));
            }
        });
    }

    /// Demande le carnet complet (il arrive par pages).
    fn request_contacts(self: &Arc<Self>) {
        ui::with(|s| {
            s.directory_incoming.clear();
            s.phone().set_contacts_loading(true);
        });
        self.send(Message::ContactsRequest {
            query: String::new(),
        });
    }

    /// Vérifie le pare-feu en arrière-plan (les commandes peuvent être lentes).
    fn check_firewall() {
        std::thread::spawn(|| {
            let state = crate::platform::firewall::check();
            post(move |s| s.phone().set_firewall(firewall_code(state)));
        });
    }

    /// Pendant un appel, connecte le PC en mains-libres et relie le son ;
    /// à la fin, défait ce qu'on a fait.
    fn call_audio_for(self: &Arc<Self>, state: CallState) {
        #[cfg(target_os = "linux")]
        {
            let live = matches!(
                state,
                CallState::Ringing | CallState::Dialing | CallState::Active
            );
            let mut ca = self.call_audio.lock().unwrap();
            if live == ca.in_call {
                return;
            }
            ca.in_call = live;
            let name = self.phone.lock().unwrap().bluetooth_name.clone();
            if !live {
                ca.routing = None;
                if std::mem::take(&mut ca.connected_by_us) {
                    let a = self.clone();
                    self.rt.spawn(async move {
                        // Laisse le téléphone reprendre la main sur le son.
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                        crate::platform::bluetooth::disconnect_audio(&name)
                            .await
                            .ok();
                        a.refresh_call_audio();
                    });
                }
                return;
            }
            if !self.prefs.lock().unwrap().call_audio_auto {
                return;
            }
            drop(ca);
            let a = self.clone();
            self.rt.spawn(async move {
                use crate::platform::bluetooth::{self, AudioState};
                let was = bluetooth::audio_state(&name).await;
                let Some(addr) = bluetooth::phone_address(&name).await else {
                    return;
                };
                if matches!(was, AudioState::Ready) {
                    if let Err(e) = bluetooth::connect_audio(&name).await {
                        tracing::warn!("mains-libres : {e}");
                        return;
                    }
                    a.call_audio.lock().unwrap().connected_by_us = true;
                }
                let routing = tokio::task::spawn_blocking(move || {
                    crate::platform::call_audio::route(&addr, std::time::Duration::from_secs(8))
                })
                .await
                .ok();
                let mut ca = a.call_audio.lock().unwrap();
                if ca.in_call {
                    ca.routing = routing;
                }
                drop(ca);
                a.refresh_call_audio();
            });
        }
        #[cfg(not(target_os = "linux"))]
        let _ = state;
    }

    /// Associe le téléphone en Bluetooth : le PC se rend visible, puis
    /// demande au téléphone de lancer l'association.
    fn pair_bluetooth(self: &Arc<Self>) {
        #[cfg(target_os = "linux")]
        {
            let name = self.phone.lock().unwrap().bluetooth_name.clone();
            let a = self.clone();
            self.rt.spawn(async move {
                use crate::platform::bluetooth;
                let res = async {
                    let address = bluetooth::adapter_address().await?;
                    let window = bluetooth::open_pairing(name, |code| {
                        post(move |s| {
                            s.toast(trf(
                                "Confirm the code {} on your phone",
                                format!("{code:06}"),
                            ))
                        })
                    })
                    .await?;
                    anyhow::Ok((address, window))
                }
                .await;
                match res {
                    Ok((address, window)) => {
                        a.call_audio.lock().unwrap().pairing = Some(Box::new(window));
                        a.send(Message::BluetoothBond { address });
                        post(|s| s.toast(tr("Accept the pairing request on your phone")));
                        // La fenêtre se referme d'elle-même après deux minutes.
                        tokio::time::sleep(std::time::Duration::from_secs(120)).await;
                        a.call_audio.lock().unwrap().pairing = None;
                        a.refresh_call_audio();
                    }
                    Err(e) => post(move |s| s.toast(trf("Bluetooth pairing failed: {}", e))),
                }
            });
        }
    }

    fn call_audio(self: &Arc<Self>, connect: bool) {
        #[cfg(target_os = "linux")]
        {
            let name = self.phone.lock().unwrap().bluetooth_name.clone();
            let a = self.clone();
            self.rt.spawn(async move {
                use crate::platform::bluetooth;
                let r = if connect {
                    bluetooth::connect_audio(&name).await
                } else {
                    bluetooth::disconnect_audio(&name).await
                };
                if let Err(e) = r {
                    post(move |s| s.toast(trf("Could not connect: {}", e)));
                }
                a.refresh_call_audio();
            });
        }
        #[cfg(not(target_os = "linux"))]
        let _ = connect;
    }
}

fn message_data(m: osmolink_core::protocol::SmsMessage) -> MessageData {
    let image = m
        .attachments
        .iter()
        .find(|a| a.mime.starts_with("image/"))
        .and_then(|a| decode(&a.data, 640));
    MessageData {
        id: m.id,
        body: m.body,
        date_ms: m.date_ms,
        outgoing: m.outgoing,
        image,
        pending: None,
        failed: false,
        kind: m.kind,
        sender: m.sender_name,
    }
}

fn set_storage(s: &mut UiState, total: u64, free: u64) {
    let used = total.saturating_sub(free);
    s.phone().set_fs_used(if total > 0 {
        used as f32 / total as f32
    } else {
        0.0
    });
    s.phone()
        .set_fs_space(format!("{} / {}", fmt::bytes(used), fmt::bytes(total)).into());
}

/// Met l'icône de la zone de notification au diapason.
pub fn sync_tray(s: &UiState) {
    if let Some(t) = &s.tray {
        let p = s.phone();
        t.set_connected(p.get_connected());
        t.set_phone_name(p.get_name());
        t.set_battery(p.get_battery_level());
    }
}

/// Temps laissé à un téléphone appairé pour se reconnecter au démarrage.
const SEARCH_DELAY: std::time::Duration = std::time::Duration::from_secs(8);

fn firewall_code(state: crate::platform::firewall::State) -> i32 {
    use crate::platform::firewall::State;
    match state {
        State::Open => 0,
        State::Blocked => 1,
        State::Unknown => 2,
    }
}
