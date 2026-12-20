//! Notifications du système (D-Bus sur Linux, toasts sur Windows, Centre de
//! notifications sur macOS).

use crate::ui::Pixels;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    Normal,
    Critical,
}

pub struct Note {
    pub title: String,
    pub body: String,
    pub icon: Option<Pixels>,
    pub urgency: Urgency,
    /// (identifiant, libellé) ; l'identifiant revient dans `on_action`.
    pub actions: Vec<(String, String)>,
}

impl Note {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            icon: None,
            urgency: Urgency::Normal,
            actions: Vec::new(),
        }
    }
}

/// Affiche la notification ; `on_action` reçoit l'action choisie
/// (`"default"` pour un clic sur la notification). Non bloquant.
pub fn show(note: Note, on_action: impl FnOnce(String) + Send + 'static) {
    std::thread::spawn(move || {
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
                    on_action(action.to_owned());
                }
            }),
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            Ok(_) => {
                let _ = on_action;
            }
            Err(e) => tracing::debug!("notification non affichée : {e}"),
        }
    });
}
