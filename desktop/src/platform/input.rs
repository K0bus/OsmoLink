//! Contrôle du PC depuis le téléphone (touchpad, clavier, présentation).

use std::sync::mpsc;

use enigo::{Axis, Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse, Settings};
use osmolink_core::Message;
use osmolink_core::protocol::{MouseButton, SpecialKey};

#[derive(Clone)]
pub struct Input {
    tx: mpsc::Sender<Message>,
}

impl Input {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<Message>();
        std::thread::Builder::new()
            .name("input".into())
            .spawn(move || run(rx))
            .expect("fil de saisie");
        Self { tx }
    }

    /// Transmet un message de saisie ; les autres sont ignorés.
    pub fn handle(&self, msg: &Message) -> bool {
        let is_input = matches!(
            msg,
            Message::PointerMove { .. }
                | Message::PointerClick { .. }
                | Message::PointerButton { .. }
                | Message::PointerScroll { .. }
                | Message::KeyText { .. }
                | Message::KeyPress { .. }
        );
        if is_input {
            let _ = self.tx.send(msg.clone());
        }
        is_input
    }
}

fn button(b: MouseButton) -> Button {
    match b {
        MouseButton::Left => Button::Left,
        MouseButton::Right => Button::Right,
        MouseButton::Middle => Button::Middle,
    }
}

fn key(k: SpecialKey) -> Key {
    match k {
        SpecialKey::Enter => Key::Return,
        SpecialKey::Backspace => Key::Backspace,
        SpecialKey::Escape => Key::Escape,
        SpecialKey::Tab => Key::Tab,
        SpecialKey::Left => Key::LeftArrow,
        SpecialKey::Right => Key::RightArrow,
        SpecialKey::Up => Key::UpArrow,
        SpecialKey::Down => Key::DownArrow,
        SpecialKey::Home => Key::Home,
        SpecialKey::End => Key::End,
        SpecialKey::PageUp => Key::PageUp,
        SpecialKey::PageDown => Key::PageDown,
        SpecialKey::Delete => Key::Delete,
        SpecialKey::Space => Key::Space,
        SpecialKey::VolumeUp => Key::VolumeUp,
        SpecialKey::VolumeDown => Key::VolumeDown,
        SpecialKey::VolumeMute => Key::VolumeMute,
        SpecialKey::PlayPause => Key::MediaPlayPause,
    }
}

fn run(rx: mpsc::Receiver<Message>) {
    let mut enigo: Option<Enigo> = None;
    // Restes fractionnaires, pour que les petits gestes ne se perdent pas.
    let (mut rx_acc, mut ry_acc, mut sx_acc, mut sy_acc) = (0f32, 0f32, 0f32, 0f32);
    while let Ok(msg) = rx.recv() {
        if enigo.is_none() {
            match Enigo::new(&Settings::default()) {
                Ok(e) => enigo = Some(e),
                Err(e) => {
                    tracing::warn!("contrôle du PC indisponible : {e}");
                    continue;
                }
            }
        }
        let e = enigo.as_mut().unwrap();
        let result = match msg {
            Message::PointerMove { dx, dy } => {
                rx_acc += dx;
                ry_acc += dy;
                let (x, y) = (rx_acc.trunc() as i32, ry_acc.trunc() as i32);
                rx_acc -= x as f32;
                ry_acc -= y as f32;
                if x != 0 || y != 0 {
                    e.move_mouse(x, y, Coordinate::Rel)
                } else {
                    Ok(())
                }
            }
            Message::PointerClick { button: b, double } => {
                let r = e.button(button(b), Direction::Click);
                if double {
                    e.button(button(b), Direction::Click)
                } else {
                    r
                }
            }
            Message::PointerButton { button: b, down } => e.button(
                button(b),
                if down {
                    Direction::Press
                } else {
                    Direction::Release
                },
            ),
            Message::PointerScroll { dx, dy } => {
                sx_acc += dx;
                sy_acc += dy;
                let (x, y) = (sx_acc.trunc() as i32, sy_acc.trunc() as i32);
                sx_acc -= x as f32;
                sy_acc -= y as f32;
                let r = if y != 0 {
                    e.scroll(y, Axis::Vertical)
                } else {
                    Ok(())
                };
                if x != 0 {
                    e.scroll(x, Axis::Horizontal)
                } else {
                    r
                }
            }
            Message::KeyText { text } => e.text(&text),
            Message::KeyPress { key: k } => e.key(key(k), Direction::Click),
            _ => Ok(()),
        };
        if let Err(err) = result {
            tracing::debug!("saisie refusée : {err}");
            // Connexion perdue avec le serveur d'affichage : on la recrée.
            enigo = None;
        }
    }
}
