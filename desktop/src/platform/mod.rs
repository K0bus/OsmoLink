//! Intégrations avec le système hôte.

pub mod autostart;
#[cfg(target_os = "linux")]
pub mod bluetooth;
#[cfg(target_os = "linux")]
pub mod call_audio;
pub mod clipboard;
pub mod firewall;
pub mod input;
pub mod media;
pub mod mount;
pub mod notify;
pub mod screen;
#[cfg(target_os = "linux")]
pub mod webcam;
