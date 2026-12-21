//! Notifications propres à OsmoLink : cartes de verre empilées dans un coin de
//! l'écran, indépendantes du serveur de notifications du bureau.
//!
//! Elles vivent dans un processus auxiliaire (`osmolink-desktop --popups`)
//! piloté par l'application principale par lignes JSON sur stdin/stdout :
//! sous Wayland, une fenêtre ordinaire ne peut ni se placer dans un coin ni
//! rester au-dessus des autres. L'auxiliaire passe donc par X11 (XWayland
//! sous Wayland), où une fenêtre de type « notification » le peut, sans
//! changer le comportement de la fenêtre principale. Sous Windows et macOS,
//! le même processus sert, pour n'avoir qu'un seul chemin.

use std::cell::RefCell;
use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::rc::Rc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use slint::{
    ComponentHandle, Image, Model, ModelRc, SharedPixelBuffer, Timer, TimerMode, VecModel,
};

use crate::{NotificationWindow, PopupAction, PopupItem, Tokens};

/// Argument de ligne de commande qui lance l'auxiliaire.
pub const ARG: &str = "--popups";

/// Cartes visibles au plus ; au-delà, la plus ancienne non critique s'en va.
const MAX_VISIBLE: usize = 4;
/// Durée de l'animation de sortie (voir `PopupCard`).
const LEAVE: Duration = Duration::from_millis(320);

// ----------------------------------------------------------------------
// Protocole entre l'application et l'auxiliaire

/// Icône en RGBA brut.
#[derive(Clone, Serialize, Deserialize)]
pub struct RawIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Popup {
    pub id: u32,
    pub app: String,
    pub title: String,
    pub body: String,
    pub icon: Option<RawIcon>,
    pub critical: bool,
    /// 0 : reste affichée jusqu'à une action ou une fermeture.
    pub timeout_ms: u32,
    /// (identifiant, libellé).
    pub actions: Vec<(String, String)>,
    pub reply: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ToHelper {
    Show(Popup),
    Close { id: u32 },
    Style { mode: i32, reduce_motion: bool },
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum FromHelper {
    Ready,
    /// Clic sur la carte.
    Activated {
        id: u32,
    },
    Action {
        id: u32,
        action: String,
    },
    Reply {
        id: u32,
        text: String,
    },
    /// La carte a disparu (expirée, fermée ou utilisée).
    Closed {
        id: u32,
    },
}

// ----------------------------------------------------------------------
// Côté auxiliaire

fn send(msg: &FromHelper) {
    let mut out = std::io::stdout().lock();
    if serde_json::to_writer(&mut out, msg).is_ok() {
        let _ = out.write_all(b"\n");
        let _ = out.flush();
    }
}

/// Point d'entrée de `osmolink-desktop --popups`.
pub fn run() -> anyhow::Result<()> {
    // stdout porte le protocole : les journaux vont sur stderr.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let lang = crate::i18n::init();
    if lang != "en" {
        let _ = slint::select_bundled_translation(lang);
    }
    select_backend()?;

    let stack = Stack::new()?;
    STACK.with(|s| *s.borrow_mut() = Some(stack));

    std::thread::spawn(|| {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            match serde_json::from_str::<ToHelper>(&line) {
                Ok(cmd) => {
                    let _ =
                        slint::invoke_from_event_loop(move || with_stack(move |s| s.handle(cmd)));
                }
                Err(e) => tracing::warn!("commande de notification illisible : {e}"),
            }
        }
        // L'application s'est arrêtée : on la suit.
        let _ = slint::invoke_from_event_loop(|| {
            let _ = slint::quit_event_loop();
        });
    });

    send(&FromHelper::Ready);
    slint::run_event_loop_until_quit()?;
    Ok(())
}

/// Fenêtre sans focus à l'apparition, hors de la barre des tâches, et sous
/// Linux toujours en X11 (XWayland sous Wayland).
fn select_backend() -> anyhow::Result<()> {
    use slint::winit_030::winit;

    #[allow(unused_mut)]
    let mut selector = slint::BackendSelector::new().backend_name("winit".into());

    #[cfg(target_os = "linux")]
    {
        use winit::platform::x11::{EventLoopBuilderExtX11, WindowAttributesExtX11, WindowType};
        if std::env::var_os("DISPLAY").is_none() {
            anyhow::bail!("pas de serveur X11 (XWayland) pour les notifications");
        }
        let mut builder = winit::event_loop::EventLoop::with_user_event();
        builder.with_x11();
        selector = selector
            .with_winit_event_loop_builder(builder)
            .with_winit_window_attributes_hook(|a| {
                a.with_active(false)
                    .with_name("osmolink", "osmolink-notifications")
                    .with_x11_window_type(vec![WindowType::Notification])
            });
    }
    #[cfg(target_os = "windows")]
    {
        use winit::platform::windows::WindowAttributesExtWindows;
        selector = selector
            .with_winit_window_attributes_hook(|a| a.with_active(false).with_skip_taskbar(true));
    }
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        let mut builder = winit::event_loop::EventLoop::with_user_event();
        builder.with_activation_policy(ActivationPolicy::Accessory);
        selector = selector
            .with_winit_event_loop_builder(builder)
            .with_winit_window_attributes_hook(|a| a.with_active(false));
    }
    selector.select()?;
    Ok(())
}

thread_local! {
    static STACK: RefCell<Option<Stack>> = const { RefCell::new(None) };
}

/// Agit sur la pile ; si elle est déjà occupée (rappel Slint déclenché
/// pendant une modification), l'action est remise au tour suivant.
fn with_stack(f: impl FnOnce(&mut Stack) + 'static) {
    STACK.with(|s| match s.try_borrow_mut() {
        Ok(mut guard) => {
            if let Some(stack) = guard.as_mut() {
                f(stack);
            }
        }
        Err(_) => Timer::single_shot(Duration::ZERO, move || with_stack(f)),
    });
}

struct Entry {
    id: u32,
    critical: bool,
    /// Temps restant avant expiration ; `None` : aucune.
    remaining: Option<Duration>,
    leaving: bool,
}

struct Stack {
    window: NotificationWindow,
    model: Rc<VecModel<PopupItem>>,
    entries: Vec<Entry>,
    hovered: HashSet<u32>,
    last_tick: Instant,
    _ticker: Timer,
}

impl Stack {
    fn new() -> anyhow::Result<Self> {
        let window = NotificationWindow::new()?;
        let model = Rc::new(VecModel::<PopupItem>::default());
        window.set_items(ModelRc::from(model.clone()));

        window.on_activated(|id| {
            let id = id as u32;
            send(&FromHelper::Activated { id });
            with_stack(move |s| s.close(id));
        });
        window.on_action(|id, action| {
            let id = id as u32;
            send(&FromHelper::Action {
                id,
                action: action.into(),
            });
            with_stack(move |s| s.close(id));
        });
        window.on_reply(|id, text| {
            let id = id as u32;
            send(&FromHelper::Reply {
                id,
                text: text.into(),
            });
            with_stack(move |s| s.close(id));
        });
        let weak = window.as_weak();
        window.on_wants_focus(move || {
            use slint::winit_030::WinitWindowAccessor;
            if let Some(w) = weak.upgrade() {
                w.window().with_winit_window(|ww| ww.focus_window());
            }
        });
        window.on_content_changed(|| with_stack(Stack::place));
        window.on_dismiss(|id| with_stack(move |s| s.close(id as u32)));
        window.on_hover(|id, on| {
            with_stack(move |s| {
                if on {
                    s.hovered.insert(id as u32);
                } else {
                    s.hovered.remove(&(id as u32));
                }
            })
        });

        let ticker = Timer::default();
        ticker.start(TimerMode::Repeated, Duration::from_millis(200), || {
            with_stack(Stack::tick)
        });

        Ok(Self {
            window,
            model,
            entries: Vec::new(),
            hovered: HashSet::new(),
            last_tick: Instant::now(),
            _ticker: ticker,
        })
    }

    fn handle(&mut self, cmd: ToHelper) {
        match cmd {
            ToHelper::Show(p) => self.show(p),
            ToHelper::Close { id } => self.close(id),
            ToHelper::Style {
                mode,
                reduce_motion,
            } => {
                let t = self.window.global::<Tokens>();
                t.set_mode(mode);
                t.set_reduce_motion(reduce_motion);
            }
        }
    }

    fn show(&mut self, p: Popup) {
        let remaining = (p.timeout_ms > 0).then(|| Duration::from_millis(p.timeout_ms.into()));
        let item = item(&p);
        // Même identifiant : mise à jour sur place (notification modifiée).
        if let Some(i) = self.entries.iter().position(|e| e.id == p.id && !e.leaving) {
            self.entries[i].remaining = remaining;
            self.entries[i].critical = p.critical;
            self.model.set_row_data(i, item);
        } else {
            self.entries.push(Entry {
                id: p.id,
                critical: p.critical,
                remaining,
                leaving: false,
            });
            self.model.push(item);
            let visible: Vec<(u32, bool)> = self
                .entries
                .iter()
                .filter(|e| !e.leaving)
                .map(|e| (e.id, e.critical))
                .collect();
            if visible.len() > MAX_VISIBLE {
                let old = visible.iter().find(|e| !e.1).unwrap_or(&visible[0]).0;
                self.close(old);
            }
        }
        self.place();
    }

    /// Lance l'animation de sortie, puis retire la carte.
    fn close(&mut self, id: u32) {
        let Some(i) = self.entries.iter().position(|e| e.id == id && !e.leaving) else {
            return;
        };
        self.entries[i].leaving = true;
        self.hovered.remove(&id);
        if let Some(mut row) = self.model.row_data(i) {
            row.leaving = true;
            self.model.set_row_data(i, row);
        }
        Timer::single_shot(LEAVE, move || with_stack(move |s| s.remove(id)));
    }

    fn remove(&mut self, id: u32) {
        if let Some(i) = self.entries.iter().position(|e| e.id == id) {
            self.entries.remove(i);
            self.model.remove(i);
            send(&FromHelper::Closed { id });
        }
        self.place();
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let dt = now - self.last_tick;
        self.last_tick = now;
        // Le survol de la souris met toutes les cartes en pause.
        if !self.hovered.is_empty() {
            return;
        }
        let expired: Vec<u32> = self
            .entries
            .iter_mut()
            .filter(|e| !e.leaving)
            .filter_map(|e| {
                let r = e.remaining.as_mut()?;
                *r = r.saturating_sub(dt);
                r.is_zero().then_some(e.id)
            })
            .collect();
        for id in expired {
            self.close(id);
        }
    }

    /// Ajuste la fenêtre aux cartes et la colle dans le coin bas-droit de
    /// l'écran principal ; la cache quand il n'y a plus rien.
    fn place(&mut self) {
        let w = self.window.window();
        if self.entries.is_empty() {
            let _ = self.window.hide();
            return;
        }
        if !w.is_visible() {
            let _ = self.window.show();
        }
        let width = self.window.get_content_width();
        let height = self.window.get_content_height();
        // La hauteur suit les cartes : on la force tout de suite pour que la
        // position calculée corresponde à la taille réelle.
        w.set_size(slint::LogicalSize::new(width, height));
        use slint::winit_030::WinitWindowAccessor;
        let area = w
            .with_winit_window(|ww| {
                ww.primary_monitor()
                    .or_else(|| ww.current_monitor())
                    .map(|m| (m.position(), m.size()))
            })
            .flatten();
        let Some((pos, size)) = area else { return };
        let sf = w.scale_factor();
        // Marges : bord droit, et place pour une barre des tâches en bas.
        let right = (8.0 * sf) as i32;
        let bottom = (BOTTOM_MARGIN * sf) as i32;
        let x = pos.x + size.width as i32 - (width * sf) as i32 - right;
        let y = pos.y + size.height as i32 - (height * sf) as i32 - bottom;
        w.set_position(slint::PhysicalPosition::new(x, y));
    }
}

#[cfg(target_os = "macos")]
const BOTTOM_MARGIN: f32 = 88.0; // Dock
#[cfg(not(target_os = "macos"))]
const BOTTOM_MARGIN: f32 = 56.0; // barre des tâches, panneau KDE

fn item(p: &Popup) -> PopupItem {
    let (icon, has_icon) = match &p.icon {
        Some(i) if i.rgba.len() == (i.width * i.height * 4) as usize => (
            Image::from_rgba8(SharedPixelBuffer::clone_from_slice(
                &i.rgba, i.width, i.height,
            )),
            true,
        ),
        _ => (Image::default(), false),
    };
    let actions: Vec<PopupAction> = p
        .actions
        .iter()
        .map(|(id, label)| PopupAction {
            id: id.into(),
            label: label.into(),
        })
        .collect();
    PopupItem {
        id: p.id as i32,
        app: p.app.clone().into(),
        title: p.title.clone().into(),
        body: p.body.clone().into(),
        initial: crate::fmt::initial(if p.title.is_empty() { &p.app } else { &p.title }).into(),
        icon,
        has_icon,
        critical: p.critical,
        actions: ModelRc::new(VecModel::from(actions)),
        can_reply: p.reply,
        leaving: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocole_aller_retour() {
        let cmd = ToHelper::Show(Popup {
            id: 7,
            app: "Messages".into(),
            title: "Alice".into(),
            body: "Salut !".into(),
            icon: Some(RawIcon {
                width: 1,
                height: 1,
                rgba: vec![1, 2, 3, 4],
            }),
            critical: false,
            timeout_ms: 6000,
            actions: vec![("open".into(), "Ouvrir".into())],
            reply: true,
        });
        let line = serde_json::to_string(&cmd).unwrap();
        assert!(!line.contains('\n'));
        let ToHelper::Show(p) = serde_json::from_str(&line).unwrap() else {
            panic!("variante inattendue");
        };
        assert_eq!(
            (p.id, p.reply, p.icon.unwrap().rgba),
            (7, true, vec![1, 2, 3, 4])
        );

        let ev = FromHelper::Reply {
            id: 7,
            text: "ok".into(),
        };
        let line = serde_json::to_string(&ev).unwrap();
        assert_eq!(serde_json::from_str::<FromHelper>(&line).unwrap(), ev);
    }
}
