//! Notifications sur le PC.
//!
//! Par défaut, OsmoLink dessine ses propres notifications (cartes de verre,
//! voir [`crate::popups`]) dans un processus auxiliaire. Si l'utilisateur le
//! préfère, ou si l'auxiliaire ne peut pas démarrer, on passe par les
//! notifications du système (D-Bus sur Linux, toasts sur Windows, Centre de
//! notifications sur macOS).

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::popups::{self, FromHelper, Popup, RawIcon, ToHelper};
use crate::ui::Pixels;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    Normal,
    Critical,
}

pub struct Note {
    /// Application d'origine (en-tête de la carte).
    pub app: String,
    pub title: String,
    pub body: String,
    pub icon: Option<Pixels>,
    pub urgency: Urgency,
    /// (identifiant, libellé) ; l'identifiant revient dans [`Response::Action`].
    pub actions: Vec<(String, String)>,
    /// Propose une réponse rapide (notifications OsmoLink seulement).
    pub reply: bool,
    /// Étiquette : une note de même étiquette remplace la précédente, et
    /// [`close`] la retire.
    pub tag: Option<String>,
}

impl Note {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            app: "OsmoLink".into(),
            title: title.into(),
            body: body.into(),
            icon: None,
            urgency: Urgency::Normal,
            actions: Vec::new(),
            reply: false,
            tag: None,
        }
    }
}

/// Ce que l'utilisateur a fait de la notification.
pub enum Response {
    /// Clic sur la notification.
    Default,
    Action(String),
    Reply(String),
}

type Handler = Box<dyn FnOnce(Response) + Send>;

/// Préférence « notifications du système ».
static SYSTEM: AtomicBool = AtomicBool::new(false);

pub fn set_system(on: bool) {
    SYSTEM.store(on, Ordering::Relaxed);
}

pub fn system_mode() -> bool {
    SYSTEM.load(Ordering::Relaxed)
}

/// Thème des cartes (0 = système, 1 = clair, 2 = sombre).
pub fn set_style(mode: i32, reduce_motion: bool) {
    let mut h = host();
    h.style = (mode, reduce_motion);
    if h.stdin.is_some() {
        let _ = h.write(&ToHelper::Style {
            mode,
            reduce_motion,
        });
    }
}

/// Affiche la notification ; `on_response` est appelé au plus une fois, sur
/// un autre fil. Non bloquant.
pub fn show(note: Note, on_response: impl FnOnce(Response) + Send + 'static) {
    if SYSTEM.load(Ordering::Relaxed) {
        return system(note, Box::new(on_response));
    }
    let shown = host().show(note, Box::new(on_response));
    if let Err((note, on_response)) = shown {
        system(note, on_response);
    }
}

/// Retire la notification d'étiquette `tag` si elle est encore affichée
/// (notifications OsmoLink seulement).
pub fn close(tag: &str) {
    let mut h = host();
    if let Some(id) = h.tags.remove(tag) {
        h.pending.remove(&id);
        let _ = h.write(&ToHelper::Close { id });
    }
}

// ----------------------------------------------------------------------
// Processus auxiliaire

#[derive(Default)]
struct Host {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    /// Arrêts inattendus de l'auxiliaire ; au-delà de 3, on y renonce.
    failures: u32,
    next_id: u32,
    pending: HashMap<u32, (Option<String>, Handler)>,
    tags: HashMap<String, u32>,
    style: (i32, bool),
}

static HOST: Mutex<Option<Host>> = Mutex::new(None);

struct HostGuard(std::sync::MutexGuard<'static, Option<Host>>);

impl std::ops::Deref for HostGuard {
    type Target = Host;
    fn deref(&self) -> &Host {
        self.0.as_ref().expect("initialisé")
    }
}
impl std::ops::DerefMut for HostGuard {
    fn deref_mut(&mut self) -> &mut Host {
        self.0.as_mut().expect("initialisé")
    }
}

fn host() -> HostGuard {
    let mut g = HOST.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(Host::default);
    HostGuard(g)
}

impl Host {
    #[allow(clippy::result_large_err)]
    fn show(&mut self, note: Note, on: Handler) -> Result<(), (Note, Handler)> {
        if self.stdin.is_none()
            && let Err(e) = self.spawn()
        {
            tracing::warn!("notifications OsmoLink indisponibles, repli sur le système : {e}");
            return Err((note, on));
        }
        let id = match note.tag.as_ref().and_then(|t| self.tags.get(t)) {
            Some(&id) => id,
            None => {
                self.next_id = self.next_id.wrapping_add(1);
                self.next_id
            }
        };
        let critical = note.urgency == Urgency::Critical;
        let popup = Popup {
            id,
            app: note.app.clone(),
            title: note.title.clone(),
            body: note.body.clone(),
            icon: note.icon.as_ref().map(|px| RawIcon {
                width: px.width(),
                height: px.height(),
                rgba: px.as_bytes().to_vec(),
            }),
            critical,
            // Les appels entrants restent jusqu'à ce qu'on y réponde.
            timeout_ms: if critical && !note.actions.is_empty() {
                0
            } else if critical {
                12_000
            } else {
                7_000
            },
            actions: note.actions.clone(),
            reply: note.reply,
        };
        if let Err(e) = self.write(&ToHelper::Show(popup)) {
            tracing::warn!("auxiliaire de notifications injoignable : {e}");
            self.stop();
            return Err((note, on));
        }
        if let Some(t) = &note.tag {
            self.tags.insert(t.clone(), id);
        }
        self.pending.insert(id, (note.tag, on));
        Ok(())
    }

    fn write(&mut self, msg: &ToHelper) -> std::io::Result<()> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| std::io::Error::other("auxiliaire arrêté"))?;
        let mut line = serde_json::to_vec(msg)?;
        line.push(b'\n');
        stdin.write_all(&line)?;
        stdin.flush()
    }

    fn stop(&mut self) {
        self.stdin = None;
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        self.pending.clear();
        self.tags.clear();
    }

    fn spawn(&mut self) -> anyhow::Result<()> {
        if self.failures >= 3 {
            anyhow::bail!("l'auxiliaire s'est arrêté trop souvent");
        }
        let exe = std::env::current_exe()?;
        let mut cmd = Command::new(exe);
        cmd.arg(popups::ARG)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn()?;
        let stdout = child.stdout.take().expect("stdout redirigé");
        let mut reader = BufReader::new(stdout);
        // L'auxiliaire annonce qu'il est prêt, ou s'arrête s'il ne peut pas
        // ouvrir de fenêtre (pas de X11, par exemple).
        let mut first = String::new();
        reader.read_line(&mut first)?;
        if serde_json::from_str::<FromHelper>(first.trim()).ok() != Some(FromHelper::Ready) {
            let _ = child.kill();
            let _ = child.wait();
            self.failures += 1;
            anyhow::bail!("l'auxiliaire n'a pas démarré");
        }
        self.stdin = child.stdin.take();
        self.child = Some(child);
        let (mode, reduce_motion) = self.style;
        self.write(&ToHelper::Style {
            mode,
            reduce_motion,
        })?;
        let pid = self.child.as_ref().map(Child::id);
        std::thread::spawn(move || read_events(reader, pid));
        Ok(())
    }
}

/// Fil de lecture des réponses de l'auxiliaire.
fn read_events(reader: BufReader<std::process::ChildStdout>, pid: Option<u32>) {
    for line in reader.lines() {
        let Ok(line) = line else { break };
        let Ok(ev) = serde_json::from_str::<FromHelper>(&line) else {
            continue;
        };
        let (id, response) = match ev {
            FromHelper::Ready => continue,
            FromHelper::Activated { id } => (id, Some(Response::Default)),
            FromHelper::Action { id, action } => (id, Some(Response::Action(action))),
            FromHelper::Reply { id, text } => (id, Some(Response::Reply(text))),
            FromHelper::Closed { id } => (id, None),
        };
        let handler = {
            let mut h = host();
            let entry = h.pending.remove(&id);
            if let Some((Some(tag), _)) = &entry
                && h.tags.get(tag) == Some(&id)
            {
                h.tags.remove(tag);
            }
            entry.map(|(_, f)| f)
        };
        // Le rappel s'exécute hors du verrou : il peut afficher une autre note.
        if let (Some(f), Some(r)) = (handler, response) {
            f(r);
        }
    }
    // Fin du flux : l'auxiliaire s'est arrêté (ou a été remplacé).
    let mut h = host();
    if h.child.as_ref().map(Child::id) == pid && pid.is_some() {
        tracing::warn!("l'auxiliaire de notifications s'est arrêté");
        h.failures += 1;
        h.stop();
    }
}

// ----------------------------------------------------------------------
// Notifications du système

fn system(note: Note, on_response: Handler) {
    std::thread::spawn(move || {
        // notify-rust lit la version du serveur de notifications à la
        // première image envoyée, dans un `block_on` imbriqué que zbus (compilé
        // avec tokio pour le reste de l'application) refuse : la notification
        // paniquait sans rien afficher. On fait cette lecture ici, avant.
        #[cfg(all(unix, not(target_os = "macos")))]
        let _ = *notify_rust::SPEC_VERSION;

        let mut n = notify_rust::Notification::new();
        n.appname("OsmoLink").summary(&note.title).body(&note.body);
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            n.icon("phone");
            if let Some(px) = &note.icon
                && let Ok(img) = notify_rust::Image::from_rgba(
                    px.width() as i32,
                    px.height() as i32,
                    px.as_bytes().to_vec(),
                )
            {
                n.image_data(img);
            }
            if note.urgency == Urgency::Critical {
                n.urgency(notify_rust::Urgency::Critical);
            }
            n.action("default", "");
        }
        for (id, label) in &note.actions {
            n.action(id, label);
        }
        match n.show() {
            #[cfg(all(unix, not(target_os = "macos")))]
            Ok(handle) => handle.wait_for_action(|action| {
                if action != "__closed" {
                    on_response(if action == "default" {
                        Response::Default
                    } else {
                        Response::Action(action.to_owned())
                    });
                }
            }),
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            Ok(_) => {
                let _ = on_response;
            }
            Err(e) => tracing::warn!("notification du système non affichée : {e}"),
        }
    });
}
