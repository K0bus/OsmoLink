//! Expose la lecture du téléphone au bureau : sous Linux, un lecteur MPRIS
//! « OsmoLink » apparaît dans les contrôles média du système et répond
//! aux touches multimédia du clavier.

use osmolink_core::protocol::{MediaAction, MediaInfo};

/// Ce que le bureau demande au téléphone.
pub type OnAction = Box<dyn Fn(MediaAction) + Send + Sync>;

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use mpris_server::{Metadata, PlaybackStatus, Player, Time};
    use std::rc::Rc;
    use std::sync::Arc;
    use tokio::sync::mpsc;

    enum Cmd {
        Update(MediaInfo, Option<String>),
        Stop,
    }

    pub struct MediaBridge {
        tx: mpsc::UnboundedSender<Cmd>,
        art_dir: std::path::PathBuf,
    }

    impl MediaBridge {
        pub fn start(on_action: OnAction, art_dir: std::path::PathBuf) -> Self {
            let (tx, rx) = mpsc::unbounded_channel();
            let on_action: Arc<OnAction> = Arc::new(on_action);
            std::thread::Builder::new()
                .name("mpris".into())
                .spawn(move || {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build();
                    let Ok(rt) = rt else { return };
                    let local = tokio::task::LocalSet::new();
                    local.block_on(&rt, run(rx, on_action));
                })
                .expect("fil MPRIS");
            Self { tx, art_dir }
        }

        pub fn update(&self, mut info: MediaInfo) {
            let art = info.art_png.take().and_then(|png| {
                let _ = std::fs::create_dir_all(&self.art_dir);
                // Nom changeant : les bureaux mettent l'image en cache par URL.
                let path = self.art_dir.join(format!("art-{:x}.png", hash(&png)));
                if !path.exists() {
                    if let Ok(entries) = std::fs::read_dir(&self.art_dir) {
                        for e in entries.flatten() {
                            let _ = std::fs::remove_file(e.path());
                        }
                    }
                    std::fs::write(&path, &png).ok()?;
                }
                Some(format!("file://{}", path.display()))
            });
            let _ = self.tx.send(Cmd::Update(info, art));
        }

        pub fn stop(&self) {
            let _ = self.tx.send(Cmd::Stop);
        }
    }

    fn hash(b: &[u8]) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        b.hash(&mut h);
        h.finish()
    }

    async fn build(on_action: Arc<OnAction>) -> mpris_server::zbus::Result<Rc<Player>> {
        let player = Player::builder("OsmoLink")
            .identity("OsmoLink")
            .desktop_entry("osmolink")
            .can_play(true)
            .can_pause(true)
            .can_go_next(true)
            .can_go_previous(true)
            .can_seek(true)
            .can_control(true)
            .build()
            .await?;
        let a = on_action.clone();
        player.connect_play_pause(move |_| a(MediaAction::PlayPause));
        let a = on_action.clone();
        player.connect_play(move |_| a(MediaAction::Play));
        let a = on_action.clone();
        player.connect_pause(move |_| a(MediaAction::Pause));
        let a = on_action.clone();
        player.connect_stop(move |_| a(MediaAction::Pause));
        let a = on_action.clone();
        player.connect_next(move |_| a(MediaAction::Next));
        let a = on_action.clone();
        player.connect_previous(move |_| a(MediaAction::Previous));
        let a = on_action.clone();
        player.connect_set_position(move |_, _, t| {
            a(MediaAction::Seek {
                position_ms: t.as_millis(),
            })
        });
        let a = on_action.clone();
        player.connect_set_volume(move |_, v| {
            a(MediaAction::Volume {
                percent: (v.clamp(0.0, 1.0) * 100.0) as u8,
            })
        });
        Ok(Rc::new(player))
    }

    async fn run(mut rx: mpsc::UnboundedReceiver<Cmd>, on_action: Arc<OnAction>) {
        let mut player: Option<(Rc<Player>, tokio::task::JoinHandle<()>)> = None;
        while let Some(cmd) = rx.recv().await {
            match cmd {
                Cmd::Update(info, art) => {
                    if player.is_none() {
                        match build(on_action.clone()).await {
                            Ok(p) => {
                                let task = tokio::task::spawn_local(p.run());
                                player = Some((p, task));
                            }
                            Err(e) => {
                                tracing::debug!("MPRIS indisponible : {e}");
                                continue;
                            }
                        }
                    }
                    let (p, _) = player.as_ref().unwrap();
                    let mut meta = Metadata::builder()
                        .title(info.title.clone())
                        .artist([info.artist.clone()])
                        .album(info.album.clone())
                        .trackid(mpris_server::TrackId::NO_TRACK);
                    if info.duration_ms > 0 {
                        meta = meta.length(Time::from_millis(info.duration_ms));
                    }
                    if let Some(url) = art {
                        meta = meta.art_url(url);
                    }
                    let _ = p.set_metadata(meta.build()).await;
                    let _ = p
                        .set_playback_status(if info.playing {
                            PlaybackStatus::Playing
                        } else {
                            PlaybackStatus::Paused
                        })
                        .await;
                    if let Some(v) = info.volume {
                        let _ = p.set_volume(v as f64 / 100.0).await;
                    }
                    let _ = p.seeked(Time::from_millis(info.position_ms)).await;
                }
                Cmd::Stop => {
                    if let Some((_, task)) = player.take() {
                        task.abort();
                    }
                }
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::*;

    /// Windows (SMTC) et macOS (Now Playing) : pas encore relié au système.
    pub struct MediaBridge;

    impl MediaBridge {
        pub fn start(_on_action: OnAction, _art_dir: std::path::PathBuf) -> Self {
            Self
        }
        pub fn update(&self, _info: MediaInfo) {}
        pub fn stop(&self) {}
    }
}

pub use imp::MediaBridge;
