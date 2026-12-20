//! Décodage du flux H.264 du miroir d'écran.

use std::sync::mpsc;

use openh264::decoder::Decoder;
use openh264::formats::YUVSource;

use crate::ui::Pixels;

pub struct ScreenDecoder {
    tx: mpsc::SyncSender<Vec<u8>>,
}

impl ScreenDecoder {
    /// `on_frame` reçoit chaque image décodée, sur le fil du décodeur.
    pub fn start(on_frame: impl Fn(Pixels) + Send + 'static) -> anyhow::Result<Self> {
        let mut decoder = Decoder::new()?;
        // File courte : en cas de retard on préfère sauter des images.
        let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(8);
        std::thread::Builder::new()
            .name("screen".into())
            .spawn(move || {
                while let Ok(packet) = rx.recv() {
                    match decoder.decode(&packet) {
                        Ok(Some(yuv)) => {
                            let (w, h) = yuv.dimensions();
                            let mut px = Pixels::new(w as u32, h as u32);
                            yuv.write_rgba8(px.make_mut_bytes());
                            on_frame(px);
                        }
                        Ok(None) => {}
                        Err(e) => tracing::debug!("image H.264 illisible : {e}"),
                    }
                }
            })?;
        Ok(Self { tx })
    }

    pub fn push(&self, data: Vec<u8>, keyframe: bool) {
        // Une image-clé passe toujours ; les autres peuvent être sautées.
        if keyframe {
            let _ = self.tx.send(data);
        } else {
            let _ = self.tx.try_send(data);
        }
    }
}
