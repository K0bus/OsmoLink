//! Caméra du téléphone utilisée comme webcam du PC (Linux).
//!
//! Le téléphone envoie un flux H.264 ; on le décode, on le redresse, puis on
//! l'écrit en YUV 4:2:0 dans une caméra virtuelle `v4l2loopback`, que les
//! applis de visio voient comme une webcam ordinaire.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;

use openh264::decoder::Decoder;
use openh264::formats::YUVSource;

const LABEL: &str = "OsmoLink";
const SYSFS: &str = "/sys/devices/virtual/video4linux";

/// Caméra virtuelle existante : celle d'OsmoLink de préférence.
pub fn find_device() -> Option<PathBuf> {
    let mut any = None;
    for e in std::fs::read_dir(SYSFS).ok()?.flatten() {
        let node = e.file_name().to_string_lossy().into_owned();
        let name = std::fs::read_to_string(e.path().join("name")).unwrap_or_default();
        let dev = PathBuf::from("/dev").join(&node);
        if name.trim() == LABEL {
            return Some(dev);
        }
        any.get_or_insert(dev);
    }
    any
}

/// Charge le module `v4l2loopback` (mot de passe administrateur demandé) et
/// le rend permanent pour les prochains démarrages.
pub fn enable() -> anyhow::Result<PathBuf> {
    if let Some(d) = find_device() {
        return Ok(d);
    }
    let script = format!(
        "set -e; \
         echo 'options v4l2loopback devices=1 exclusive_caps=1 card_label={LABEL}' > /etc/modprobe.d/osmolink-webcam.conf; \
         echo v4l2loopback > /etc/modules-load.d/osmolink-webcam.conf; \
         modprobe v4l2loopback devices=1 exclusive_caps=1 card_label={LABEL}"
    );
    let st = Command::new("pkexec")
        .args(["sh", "-c", &script])
        .status()?;
    match st.code() {
        Some(0) => {}
        Some(126) | Some(127) => anyhow::bail!("autorisation refusée"),
        _ => anyhow::bail!(
            "module v4l2loopback introuvable : installe le paquet v4l2loopback de ta distribution"
        ),
    }
    // Le périphérique apparaît après quelques instants.
    for _ in 0..20 {
        if let Some(d) = find_device() {
            return Ok(d);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    anyhow::bail!("caméra virtuelle introuvable après chargement du module")
}

/// Le module est-il seulement installé ? (sinon il faut le paquet)
pub fn module_available() -> bool {
    Command::new("modinfo")
        .arg("v4l2loopback")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

// ----------------------------------------------------------------------
// Écriture dans v4l2loopback

/// `struct v4l2_format` (208 octets sur 64 bits) réduite au format d'image.
#[repr(C)]
struct V4l2Format {
    kind: u32,
    _pad: u32,
    width: u32,
    height: u32,
    pixelformat: u32,
    field: u32,
    bytesperline: u32,
    sizeimage: u32,
    colorspace: u32,
    priv_: u32,
    flags: u32,
    ycbcr_enc: u32,
    quantization: u32,
    xfer_func: u32,
    _rest: [u8; 208 - 56],
}

const V4L2_BUF_TYPE_VIDEO_OUTPUT: u32 = 2;
const V4L2_PIX_FMT_YUV420: u32 = u32::from_le_bytes(*b"YU12");
const V4L2_FIELD_NONE: u32 = 1;
const V4L2_COLORSPACE_SRGB: u32 = 8;
/// `_IOWR('V', 5, struct v4l2_format)`
const VIDIOC_S_FMT: libc::c_ulong = 0xC0D0_5605;

struct Sink {
    file: File,
    width: usize,
    height: usize,
}

impl Sink {
    fn open(path: &Path, width: usize, height: usize) -> anyhow::Result<Self> {
        let file = OpenOptions::new().write(true).open(path)?;
        let size = width * height * 3 / 2;
        let mut fmt = V4l2Format {
            kind: V4L2_BUF_TYPE_VIDEO_OUTPUT,
            _pad: 0,
            width: width as u32,
            height: height as u32,
            pixelformat: V4L2_PIX_FMT_YUV420,
            field: V4L2_FIELD_NONE,
            bytesperline: width as u32,
            sizeimage: size as u32,
            colorspace: V4L2_COLORSPACE_SRGB,
            priv_: 0,
            flags: 0,
            ycbcr_enc: 0,
            quantization: 0,
            xfer_func: 0,
            _rest: [0; 208 - 56],
        };
        // SAFETY: fmt a la taille et la disposition de `struct v4l2_format`.
        let r = unsafe { libc::ioctl(file.as_raw_fd(), VIDIOC_S_FMT, &mut fmt as *mut V4l2Format) };
        if r < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(Self {
            file,
            width,
            height,
        })
    }
}

/// Copie un plan en le tournant de `rot` degrés (sens horaire).
fn rotate_plane(src: &[u8], stride: usize, w: usize, h: usize, rot: u16, out: &mut Vec<u8>) {
    match rot {
        90 => {
            for y in 0..w {
                for x in 0..h {
                    out.push(src[(h - 1 - x) * stride + y]);
                }
            }
        }
        180 => {
            for y in (0..h).rev() {
                for x in (0..w).rev() {
                    out.push(src[y * stride + x]);
                }
            }
        }
        270 => {
            for y in 0..w {
                for x in 0..h {
                    out.push(src[x * stride + (w - 1 - y)]);
                }
            }
        }
        _ => {
            for y in 0..h {
                out.extend_from_slice(&src[y * stride..y * stride + w]);
            }
        }
    }
}

/// Image décodée → I420 redressé.
pub fn to_i420(yuv: &impl YUVSource, rot: u16) -> (Vec<u8>, usize, usize) {
    let (w, h) = yuv.dimensions();
    let (w, h) = (w & !1, h & !1);
    let (sy, su, sv) = yuv.strides();
    let mut out = Vec::with_capacity(w * h * 3 / 2);
    rotate_plane(yuv.y(), sy, w, h, rot, &mut out);
    rotate_plane(yuv.u(), su, w / 2, h / 2, rot, &mut out);
    rotate_plane(yuv.v(), sv, w / 2, h / 2, rot, &mut out);
    if rot == 90 || rot == 270 {
        (out, h, w)
    } else {
        (out, w, h)
    }
}

/// Décode le flux de la caméra et alimente la caméra virtuelle.
pub struct Webcam {
    tx: mpsc::SyncSender<Vec<u8>>,
}

impl Webcam {
    /// `rotation` : rotation à appliquer (degrés, sens horaire).
    /// `on_error` est appelé si la caméra virtuelle refuse les images.
    pub fn start(
        device: PathBuf,
        rotation: u16,
        on_error: impl Fn(String) + Send + 'static,
    ) -> anyhow::Result<Self> {
        let mut decoder = Decoder::new()?;
        let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(8);
        std::thread::Builder::new()
            .name("webcam".into())
            .spawn(move || {
                let mut sink: Option<Sink> = None;
                while let Ok(packet) = rx.recv() {
                    let yuv = match decoder.decode(&packet) {
                        Ok(Some(yuv)) => yuv,
                        Ok(None) => continue,
                        Err(e) => {
                            tracing::debug!("image caméra illisible : {e}");
                            continue;
                        }
                    };
                    let (frame, w, h) = to_i420(&yuv, rotation);
                    if sink.as_ref().is_none_or(|s| s.width != w || s.height != h) {
                        drop(sink.take());
                        match Sink::open(&device, w, h) {
                            Ok(s) => sink = Some(s),
                            Err(e) => {
                                on_error(e.to_string());
                                return;
                            }
                        }
                    }
                    if let Some(s) = sink.as_mut()
                        && let Err(e) = s.file.write_all(&frame)
                    {
                        on_error(e.to_string());
                        return;
                    }
                }
            })?;
        Ok(Self { tx })
    }

    pub fn push(&self, data: Vec<u8>, keyframe: bool) {
        if keyframe {
            let _ = self.tx.send(data);
        } else {
            let _ = self.tx.try_send(data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_struct_matches_kernel_size() {
        assert_eq!(std::mem::size_of::<V4l2Format>(), 208);
    }

    #[test]
    fn rotation_turns_clockwise() {
        // 2×1 : [a b] → 90° → colonne [a ; b] vue en 1×2 : a en haut.
        let src = [1u8, 2];
        let mut out = Vec::new();
        rotate_plane(&src, 2, 2, 1, 90, &mut out);
        assert_eq!(out, vec![1, 2]);
        // 2×2 : [1 2 / 3 4] → 90° horaire → [3 1 / 4 2]
        let src = [1u8, 2, 3, 4];
        out.clear();
        rotate_plane(&src, 2, 2, 2, 90, &mut out);
        assert_eq!(out, vec![3, 1, 4, 2]);
        out.clear();
        rotate_plane(&src, 2, 2, 2, 270, &mut out);
        assert_eq!(out, vec![2, 4, 1, 3]);
        out.clear();
        rotate_plane(&src, 2, 2, 2, 180, &mut out);
        assert_eq!(out, vec![4, 3, 2, 1]);
    }
}
