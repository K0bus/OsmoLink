//! Presse-papiers partagé : surveille le presse-papiers local et applique
//! celui du téléphone sans renvoyer l'écho.

use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone)]
pub struct Clipboard {
    last: Arc<Mutex<String>>,
}

impl Clipboard {
    /// `on_change` est appelé (sur un fil dédié) quand le texte local change.
    pub fn start(on_change: impl Fn(String) + Send + 'static) -> Self {
        let last = Arc::new(Mutex::new(String::new()));
        let watch = last.clone();
        std::thread::Builder::new()
            .name("clipboard".into())
            .spawn(move || {
                let mut board = None;
                loop {
                    std::thread::sleep(Duration::from_millis(800));
                    if board.is_none() {
                        board = arboard::Clipboard::new().ok();
                    }
                    let Some(b) = board.as_mut() else { continue };
                    let Ok(text) = b.get_text() else { continue };
                    if text.is_empty() || text.len() > 512 * 1024 {
                        continue;
                    }
                    let mut last = watch.lock().unwrap();
                    if *last != text {
                        let first = last.is_empty();
                        *last = text.clone();
                        drop(last);
                        if !first {
                            on_change(text);
                        }
                    }
                }
            })
            .expect("fil du presse-papiers");
        Self { last }
    }

    pub fn get(&self) -> Option<String> {
        arboard::Clipboard::new()
            .ok()?
            .get_text()
            .ok()
            .filter(|t| !t.is_empty())
    }

    /// Applique un texte venu du téléphone.
    pub fn set(&self, text: String) {
        *self.last.lock().unwrap() = text.clone();
        std::thread::spawn(move || {
            if let Ok(mut b) = arboard::Clipboard::new() {
                #[cfg(target_os = "linux")]
                {
                    // Sous Linux le contenu disparaît avec son propriétaire :
                    // on le garde servi un moment en arrière-plan.
                    use arboard::SetExtLinux;
                    let _ = b
                        .set()
                        .wait_until(std::time::Instant::now() + Duration::from_secs(3600))
                        .text(text);
                }
                #[cfg(not(target_os = "linux"))]
                let _ = b.set_text(text);
            }
        });
    }
}
