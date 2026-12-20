//! État de l'interface, propre au fil d'affichage Slint.
//!
//! Le moteur tourne sur tokio ; il ne touche jamais l'interface directement
//! mais poste des fermetures avec [`post`], exécutées dans le fil Slint.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Instant;

use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};

use osmolink_core::protocol::SmsKind;

use crate::{
    AppWindow, CallItem, ContactItem, MessageItem, NotificationItem, PairedItem, Phone, ThreadItem,
    TransferItem, Tray, fmt,
};

/// Image décodée hors du fil d'affichage (transférable entre fils).
pub type Pixels = SharedPixelBuffer<Rgba8Pixel>;

pub fn image(p: &Option<Pixels>) -> (Image, bool) {
    match p {
        Some(px) => (Image::from_rgba8(px.clone()), true),
        None => (Image::default(), false),
    }
}

/// Décode un PNG/JPEG en pixels, en le réduisant à `max` px de côté.
pub fn decode(bytes: &[u8], max: u32) -> Option<Pixels> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width() > max || img.height() > max {
        img.thumbnail(max, max)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Some(SharedPixelBuffer::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    ))
}

#[derive(Clone)]
pub struct ThreadData {
    pub id: i64,
    pub title: String,
    pub addresses: Vec<String>,
    pub snippet: String,
    pub date_ms: i64,
    pub unread: u32,
    pub avatar: Option<Pixels>,
    pub kind: SmsKind,
    /// Correspondant dans les contacts, ou à qui on a déjà répondu.
    pub known: bool,
    /// Une réponse RCS est possible maintenant.
    pub rcs_reply: bool,
}

/// Contact du carnet du téléphone.
#[derive(Clone)]
pub struct ContactData {
    pub name: String,
    pub numbers: Vec<String>,
    pub photo: Option<Pixels>,
}

/// Clé de comparaison d'un numéro : ses 9 derniers chiffres, ce qui rapproche
/// « 06 12 34 56 78 » et « +33 6 12 34 56 78 ».
pub fn number_key(number: &str) -> String {
    let digits: Vec<char> = number.chars().filter(|c| c.is_ascii_digit()).collect();
    digits[digits.len().saturating_sub(9)..].iter().collect()
}

/// Ressemble à un numéro de téléphone saisi (chiffres, espaces, +, -, points, parenthèses).
pub fn looks_like_number(text: &str) -> bool {
    let t = text.trim();
    t.chars().filter(|c| c.is_ascii_digit()).count() >= 3
        && t.chars()
            .all(|c| c.is_ascii_digit() || " +-.()".contains(c))
}

fn channel(kind: SmsKind) -> &'static str {
    match kind {
        SmsKind::Sms => "SMS",
        SmsKind::Mms => "MMS",
        SmsKind::Rcs => "RCS",
    }
}

#[derive(Clone)]
pub struct MessageData {
    pub id: i64,
    pub body: String,
    pub date_ms: i64,
    pub outgoing: bool,
    pub image: Option<Pixels>,
    pub pending: Option<u64>,
    pub failed: bool,
    pub kind: SmsKind,
    pub sender: Option<String>,
}

/// Lecture en cours : sert à faire avancer la barre localement.
#[derive(Clone, Default)]
pub struct MediaClock {
    pub position_ms: i64,
    pub duration_ms: i64,
    pub playing: bool,
    pub at: Option<Instant>,
}

pub struct UiState {
    pub window: AppWindow,
    pub tray: Option<Tray>,
    pub notifications: Rc<VecModel<NotificationItem>>,
    pub threads_all: Vec<ThreadData>,
    pub thread_filter: String,
    pub threads: Rc<VecModel<ThreadItem>>,
    pub current_thread: Option<i64>,
    pub messages_all: Vec<MessageData>,
    pub messages: Rc<VecModel<MessageItem>>,
    pub calls: Rc<VecModel<CallItem>>,
    pub contacts: Rc<VecModel<ContactItem>>,
    pub recipients: Rc<VecModel<ContactItem>>,
    pub directory: Rc<VecModel<ContactItem>>,
    pub directory_all: Vec<ContactData>,
    /// Pages du carnet en cours de réception.
    pub directory_incoming: Vec<ContactData>,
    pub directory_filter: String,
    pub threads_tab: i32,
    pub filter_unknown: bool,
    pub spam: HashSet<String>,
    pub not_spam: HashSet<String>,
    pub paired: Rc<VecModel<PairedItem>>,
    pub transfers: Rc<VecModel<TransferItem>>,
    pub media: MediaClock,
    pub call_started: Option<Instant>,
    pub toast_timer: slint::Timer,
    pub tick: slint::Timer,
}

thread_local! {
    static STATE: RefCell<Option<UiState>> = const { RefCell::new(None) };
}

pub fn install(state: UiState) {
    let p = state.window.global::<Phone>();
    p.set_notifications(ModelRc::from(state.notifications.clone()));
    p.set_threads(ModelRc::from(state.threads.clone()));
    p.set_messages(ModelRc::from(state.messages.clone()));
    p.set_call_log(ModelRc::from(state.calls.clone()));
    p.set_contacts(ModelRc::from(state.contacts.clone()));
    p.set_recipients(ModelRc::from(state.recipients.clone()));
    p.set_directory(ModelRc::from(state.directory.clone()));
    p.set_paired(ModelRc::from(state.paired.clone()));
    p.set_transfers(ModelRc::from(state.transfers.clone()));
    // Une seconde : progression de la musique et durée de l'appel.
    state.tick.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(1),
        || {
            with(|s| s.on_tick());
        },
    );
    STATE.with(|s| *s.borrow_mut() = Some(state));
}

/// Exécute `f` sur l'état, dans le fil Slint (appelable depuis n'importe où).
pub fn post(f: impl FnOnce(&mut UiState) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        with(f);
    });
}

/// Exécute `f` sur l'état ; à n'appeler que depuis le fil Slint.
pub fn with<R>(f: impl FnOnce(&mut UiState) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}

impl UiState {
    pub fn new(window: AppWindow, tray: Option<Tray>) -> Self {
        Self {
            window,
            tray,
            notifications: Default::default(),
            threads_all: Vec::new(),
            thread_filter: String::new(),
            threads: Default::default(),
            current_thread: None,
            messages_all: Vec::new(),
            messages: Default::default(),
            calls: Default::default(),
            contacts: Default::default(),
            recipients: Default::default(),
            directory: Default::default(),
            directory_all: Vec::new(),
            directory_incoming: Vec::new(),
            directory_filter: String::new(),
            threads_tab: 0,
            filter_unknown: true,
            spam: HashSet::new(),
            not_spam: HashSet::new(),
            paired: Default::default(),
            transfers: Default::default(),
            media: Default::default(),
            call_started: None,
            toast_timer: Default::default(),
            tick: Default::default(),
        }
    }

    pub fn phone(&self) -> Phone<'_> {
        self.window.global::<Phone>()
    }

    pub fn toast(&mut self, text: impl Into<SharedString>) {
        self.phone().set_toast(text.into());
        let weak = self.window.as_weak();
        self.toast_timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(2600),
            move || {
                if let Some(w) = weak.upgrade() {
                    w.global::<Phone>().set_toast(SharedString::new());
                }
            },
        );
    }

    fn on_tick(&mut self) {
        let m = &self.media;
        if m.playing
            && m.duration_ms > 0
            && let Some(at) = m.at
        {
            let pos = (m.position_ms + at.elapsed().as_millis() as i64).min(m.duration_ms);
            let mut np = self.phone().get_now_playing();
            np.progress = pos as f32 / m.duration_ms as f32;
            np.position = fmt::clock(pos).into();
            self.phone().set_now_playing(np);
        }
        if let Some(start) = self.call_started {
            self.phone()
                .set_call_duration(fmt::clock(start.elapsed().as_millis() as i64).into());
        }
    }

    // --- Notifications ------------------------------------------------

    pub fn upsert_notification(&mut self, item: NotificationItem) {
        if let Some(i) = self.notifications.iter().position(|n| n.key == item.key) {
            self.notifications.remove(i);
        }
        self.notifications.insert(0, item);
        while self.notifications.row_count() > 200 {
            self.notifications
                .remove(self.notifications.row_count() - 1);
        }
    }

    pub fn remove_notification(&mut self, key: &str) {
        if let Some(i) = self.notifications.iter().position(|n| n.key == key) {
            self.notifications.remove(i);
        }
    }

    // --- Messages -----------------------------------------------------

    pub fn set_threads(&mut self, mut threads: Vec<ThreadData>) {
        // Le téléphone n'a pas toujours trouvé le nom : on complète avec le carnet.
        for t in &mut threads {
            if t.addresses.len() == 1
                && looks_like_number(&t.title)
                && let Some(c) = self.name_for(&t.addresses[0])
            {
                t.title = c.name.clone();
                if t.avatar.is_none() {
                    t.avatar = c.photo.clone();
                }
                t.known = true;
            }
        }
        self.threads_all = threads;
        self.threads_all
            .sort_by_key(|t| std::cmp::Reverse(t.date_ms));
        self.refresh_threads();
        if let Some(id) = self.current_thread
            && let Some(t) = self.threads_all.iter().find(|t| t.id == id)
        {
            self.phone().set_current_title(t.title.clone().into());
        }
    }

    /// Conversation rangée dans « Filtrés » (indésirable ou inconnu jamais répondu).
    pub fn is_filtered(&self, t: &ThreadData) -> bool {
        let keys: Vec<String> = t.addresses.iter().map(|a| number_key(a)).collect();
        if keys.iter().any(|k| self.not_spam.contains(k)) {
            return false;
        }
        if keys.iter().any(|k| !k.is_empty() && self.spam.contains(k)) {
            return true;
        }
        // Les expéditeurs alphanumériques (banques, livraisons, codes) et les
        // numéros courts restent visibles : ce sont rarement des indésirables.
        self.filter_unknown
            && !t.known
            && t.addresses.iter().all(|a| {
                looks_like_number(a) && a.chars().filter(|c| c.is_ascii_digit()).count() >= 9
            })
    }

    pub fn refresh_threads(&mut self) {
        let filter = self.thread_filter.to_lowercase();
        let tab_filtered = self.threads_tab == 1;
        let mut filtered_count = 0;
        let mut items = Vec::new();
        for t in &self.threads_all {
            let filtered = self.is_filtered(t);
            if filtered {
                filtered_count += 1;
            }
            if filtered != tab_filtered {
                continue;
            }
            let matches = filter.is_empty()
                || t.title.to_lowercase().contains(&filter)
                || t.addresses
                    .iter()
                    .any(|a| a.replace(' ', "").contains(&filter.replace(' ', "")));
            if !matches {
                continue;
            }
            let (avatar, has_avatar) = image(&t.avatar);
            items.push(ThreadItem {
                id: t.id.to_string().into(),
                title: t.title.clone().into(),
                subtitle: t.snippet.replace('\n', " ").into(),
                time: fmt::when(t.date_ms).into(),
                unread: if Some(t.id) == self.current_thread {
                    0
                } else {
                    t.unread as i32
                },
                initial: fmt::initial(&t.title).into(),
                avatar,
                has_avatar,
                addresses: t.addresses.join(", ").into(),
                channel: match t.kind {
                    SmsKind::Sms => "",
                    k => channel(k),
                }
                .into(),
            });
        }
        self.threads.set_vec(items);
        self.phone().set_filtered_count(filtered_count);
        self.refresh_current_thread();
    }

    /// Met à jour l'en-tête de la conversation ouverte (filtrage, canal d'envoi).
    pub fn refresh_current_thread(&mut self) {
        let Some(t) = self.current_thread.and_then(|id| self.thread(id)) else {
            let p = self.phone();
            p.set_send_channel("SMS".into());
            p.set_can_send(true);
            p.set_send_hint(SharedString::new());
            return;
        };
        let filtered = self.is_filtered(t);
        let rcs = t.rcs_reply;
        let has_number = t.addresses.iter().any(|a| looks_like_number(a));
        let (can_send, hint) = if rcs {
            (true, String::new())
        } else if !has_number {
            (
                false,
                crate::i18n::tr(
                    "To reply, open this conversation once on your phone: Messages only lets OsmoLink answer a chat it has notified.",
                ),
            )
        } else if t.kind == SmsKind::Rcs {
            (
                true,
                crate::i18n::tr(
                    "Your reply will go as an SMS. To answer in chat (RCS), open this conversation once on your phone.",
                ),
            )
        } else {
            (true, String::new())
        };
        let p = self.phone();
        p.set_current_filtered(filtered);
        p.set_send_channel(if rcs { "RCS" } else { "SMS" }.into());
        p.set_can_send(can_send);
        p.set_send_hint(hint.into());
    }

    /// Complète les noms du journal d'appels avec le carnet.
    pub fn refresh_call_names(&mut self) {
        for i in 0..self.calls.row_count() {
            let Some(mut c) = self.calls.row_data(i) else {
                continue;
            };
            if c.name.is_empty()
                && let Some(found) = self.name_for(&c.number)
            {
                c.name = found.name.clone().into();
                self.calls.set_row_data(i, c);
            }
        }
    }

    // --- Contacts -------------------------------------------------------

    /// Nom du contact pour ce numéro, s'il est dans le carnet.
    pub fn name_for(&self, number: &str) -> Option<&ContactData> {
        let key = number_key(number);
        if key.len() < 6 {
            return None;
        }
        self.directory_all
            .iter()
            .find(|c| c.numbers.iter().any(|n| number_key(n) == key))
    }

    fn contact_item(name: &str, number: &str, photo: &Option<Pixels>) -> ContactItem {
        let (photo, has_photo) = image(photo);
        ContactItem {
            name: name.into(),
            number: number.into(),
            initial: fmt::initial(if name.is_empty() { number } else { name }).into(),
            photo,
            has_photo,
        }
    }

    /// Contacts dont le nom ou un numéro contient `query`, une ligne par numéro.
    pub fn search_directory(&self, query: &str, limit: usize) -> Vec<ContactItem> {
        let q = query.trim().to_lowercase();
        let qdigits: String = q.chars().filter(|c| c.is_ascii_digit()).collect();
        let mut out = Vec::new();
        for c in &self.directory_all {
            let by_name = q.is_empty() || fold(&c.name).contains(&fold(&q));
            for n in &c.numbers {
                let by_number = qdigits.len() >= 2
                    && n.chars()
                        .filter(|c| c.is_ascii_digit())
                        .collect::<String>()
                        .contains(&qdigits);
                if by_name || by_number {
                    out.push(Self::contact_item(&c.name, n, &c.photo));
                    if out.len() >= limit {
                        return out;
                    }
                }
            }
        }
        out
    }

    pub fn refresh_directory(&mut self) {
        let items = self.search_directory(&self.directory_filter.clone(), 2000);
        self.directory.set_vec(items);
        self.phone()
            .set_contacts_total(self.directory_all.len() as i32);
    }

    /// Ajoute un destinataire (sans doublon).
    pub fn add_recipient(&mut self, name: &str, number: &str) {
        let key = number_key(number);
        if self.recipients.iter().any(|r| number_key(&r.number) == key) {
            return;
        }
        let (name, photo) = match self.name_for(number) {
            Some(c) if name.is_empty() => (c.name.clone(), c.photo.clone()),
            Some(c) => (name.to_owned(), c.photo.clone()),
            None => (name.to_owned(), None),
        };
        self.recipients
            .push(Self::contact_item(&name, number.trim(), &photo));
    }

    pub fn thread(&self, id: i64) -> Option<&ThreadData> {
        self.threads_all.iter().find(|t| t.id == id)
    }

    pub fn thread_for_address(&self, address: &str) -> Option<i64> {
        let target = number_key(address);
        if target.is_empty() {
            return None;
        }
        self.threads_all
            .iter()
            .find(|t| t.addresses.len() == 1 && number_key(&t.addresses[0]) == target)
            .map(|t| t.id)
    }

    pub fn set_messages(&mut self, mut messages: Vec<MessageData>) {
        messages.sort_by_key(|m| m.date_ms);
        // Garde les envois en attente non encore confirmés par le téléphone.
        let pending: Vec<MessageData> = self
            .messages_all
            .iter()
            .filter(|m| m.pending.is_some() || m.failed)
            .cloned()
            .collect();
        messages.extend(pending);
        self.messages_all = messages;
        self.render_messages();
    }

    pub fn add_message(&mut self, m: MessageData) {
        if self
            .messages_all
            .iter()
            .any(|x| x.id == m.id && x.pending.is_none() && m.pending.is_none())
        {
            return;
        }
        // Un message envoyé confirmé remplace sa version « en cours d'envoi ».
        if m.outgoing
            && m.pending.is_none()
            && let Some(i) = self
                .messages_all
                .iter()
                .position(|x| x.pending.is_some() && x.body == m.body)
        {
            self.messages_all.remove(i);
        }
        self.messages_all.push(m);
        self.render_messages();
    }

    pub fn render_messages(&mut self) {
        let mut items = Vec::with_capacity(self.messages_all.len());
        let mut prev: Option<i64> = None;
        for m in &self.messages_all {
            let day = match prev {
                Some(p) if fmt::same_day(p, m.date_ms) => String::new(),
                _ => fmt::day(m.date_ms),
            };
            prev = Some(m.date_ms);
            let (img, has) = image(&m.image);
            items.push(MessageItem {
                body: m.body.clone().into(),
                time: fmt::time(m.date_ms).into(),
                outgoing: m.outgoing,
                image: img,
                has_image: has,
                pending: m.pending.is_some(),
                failed: m.failed,
                day: day.into(),
                channel: channel(m.kind).into(),
                sender: m.sender.clone().unwrap_or_default().into(),
            });
        }
        self.messages.set_vec(items);
    }

    pub fn send_result(&mut self, client_id: u64, ok: bool, kind: SmsKind) {
        if let Some(m) = self
            .messages_all
            .iter_mut()
            .find(|m| m.pending == Some(client_id))
        {
            m.kind = kind;
            if ok && kind == SmsKind::Rcs {
                // Pas de ligne dans le fournisseur SMS : la réponse RCS est confirmée ici.
                m.pending = None;
                m.failed = false;
            } else if ok {
                // Reste « en cours » jusqu'à l'arrivée du message réel (SmsReceived).
                m.failed = false;
            } else {
                m.pending = None;
                m.failed = true;
            }
        }
        self.render_messages();
    }

    // --- Transferts ---------------------------------------------------

    pub fn upsert_transfer(&mut self, item: TransferItem) {
        if let Some(i) = self.transfers.iter().position(|t| t.id == item.id) {
            self.transfers.set_row_data(i, item);
        } else {
            self.transfers.insert(0, item);
            while self.transfers.row_count() > 50 {
                self.transfers.remove(self.transfers.row_count() - 1);
            }
        }
    }
}

/// Minuscules sans accents, pour chercher « eloise » dans « Éloïse ».
fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ÿ' => 'y',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_compare_whatever_the_format() {
        assert_eq!(
            number_key("06 12 34 56 78"),
            number_key("+33 6 12 34 56 78")
        );
        assert_eq!(number_key("+33612345678"), "612345678");
        assert!(looks_like_number("+33 6 12-34.56 (78)"));
        assert!(!looks_like_number("Maman"));
        assert!(!looks_like_number("12"));
        assert_eq!(fold("Éloïse"), "eloise");
    }
}
