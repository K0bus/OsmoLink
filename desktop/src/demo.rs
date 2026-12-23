//! Données fictives pour travailler le design sans téléphone
//! (`OSMOLINK_DEMO=1`) et rendu hors écran des captures (`--screenshot`).

use std::rc::Rc;

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, SharedString};

use crate::ui::{MessageData, ThreadData, UiState};
use crate::{
    AppWindow, CallItem, NotificationItem, NowPlaying, PairedItem, Phone, Tokens, TransferItem, fmt,
};

pub fn fill(s: &mut UiState) {
    let now = chrono::Local::now().timestamp_millis();
    let min = 60_000i64;
    {
        let p = s.phone();
        p.set_connected(true);
        p.set_name("Pixel 9".into());
        p.set_battery_level(76);
        p.set_network("Free · Wi-Fi Maison".into());
        p.set_now_playing(NowPlaying {
            available: true,
            title: "Clair de lune".into(),
            artist: "Claude Debussy".into(),
            app: "Lecteur de musique".into(),
            playing: true,
            progress: 0.42,
            position: "2:09".into(),
            duration: "5:07".into(),
            volume: 60,
            has_volume: true,
            ..Default::default()
        });
        p.set_fs_available(true);
        p.set_fs_used(0.58);
        p.set_fs_space("74,2 Go / 128 Go".into());
        p.set_call_audio_available(true);
        p.set_bluetooth_available(true);
        p.set_call_audio_status(
            "Les appels de ton téléphone passent par le micro et les haut-parleurs de ce PC."
                .into(),
        );
        p.set_downloads_dir("~/Téléchargements/OsmoLink".into());
        p.set_webcam_supported(true);
        p.set_webcam_status("Utilise la caméra de ton téléphone dans les visios sur ce PC.".into());
    }
    let n =
        |key: &str, app: &str, title: &str, text: &str, ago: i64, reply: bool| NotificationItem {
            key: key.into(),
            app: app.into(),
            initial: fmt::initial(app).into(),
            title: title.into(),
            text: text.into(),
            time: fmt::when(now - ago * min).into(),
            can_reply: reply,
            reply_action: if reply {
                "reply".into()
            } else {
                SharedString::new()
            },
            dismissable: true,
            ..Default::default()
        };
    for item in [
        n(
            "4",
            "Banque",
            "Virement reçu",
            "Vous avez reçu un virement de 250,00 €.",
            200,
            false,
        ),
        n(
            "3",
            "Agenda",
            "Réunion d'équipe",
            "Demain, 09:30 – salle Lumière",
            95,
            false,
        ),
        n(
            "2",
            "Signal",
            "Lucas",
            "Je t'envoie les photos ce soir 📸",
            31,
            true,
        ),
        n(
            "1",
            "Messages",
            "Camille",
            "On se retrouve à 19 h ?",
            4,
            true,
        ),
    ] {
        s.upsert_notification(item);
    }
    let t = |id: i64, title: &str, addr: &str, snippet: &str, ago: i64, unread: u32| ThreadData {
        id,
        title: title.into(),
        addresses: vec![addr.into()],
        snippet: snippet.into(),
        date_ms: now - ago * min,
        unread,
        avatar: None,
        kind: if id == 1 {
            osmolink_core::protocol::SmsKind::Rcs
        } else {
            osmolink_core::protocol::SmsKind::Sms
        },
        known: id != 6,
        rcs_reply: id == 1,
    };
    s.set_threads(vec![
        t(
            1,
            "Camille",
            "+33 6 12 34 56 78",
            "On se retrouve à 19 h ?",
            4,
            2,
        ),
        t(
            2,
            "Maman",
            "+33 6 98 76 54 32",
            "Bisous, à dimanche !",
            180,
            0,
        ),
        t(
            3,
            "Lucas",
            "+33 7 11 22 33 44",
            "Merci pour hier 🙏",
            60 * 26,
            0,
        ),
        t(
            4,
            "Pharmacie du Port",
            "36015",
            "Votre commande est prête.",
            60 * 24 * 3,
            0,
        ),
        t(
            5,
            "+33 6 55 44 33 22",
            "+33 6 55 44 33 22",
            "Ok, je te rappelle.",
            60 * 24 * 9,
            0,
        ),
        t(
            6,
            "+33 7 56 00 12 98",
            "+33 7 56 00 12 98",
            "Votre colis est en attente, réglez 1,99 €…",
            60 * 5,
            1,
        ),
    ]);
    s.current_thread = Some(1);
    {
        let p = s.phone();
        p.set_current_thread("1".into());
        p.set_current_title("Camille".into());
        p.set_current_addresses("+33 6 12 34 56 78".into());
    }
    let m = |id: i64, body: &str, ago: i64, out: bool| MessageData {
        id,
        body: body.into(),
        date_ms: now - ago * min,
        outgoing: out,
        image: None,
        pending: None,
        failed: false,
        kind: if id >= 4 {
            osmolink_core::protocol::SmsKind::Rcs
        } else {
            osmolink_core::protocol::SmsKind::Sms
        },
        sender: None,
    };
    s.set_messages(vec![
        m(1, "Tu as fini le dossier ?", 60 * 25, false),
        m(
            2,
            "Presque ! Je te l'envoie demain matin.",
            60 * 25 - 3,
            true,
        ),
        m(3, "Parfait, merci 😊", 60 * 25 - 5, false),
        m(4, "Ce soir ça tient toujours ?", 12, true),
        m(5, "Oui ! On se retrouve à 19 h ?", 4, false),
    ]);
    let c = |name: &str, number: &str, kind: i32, ago: i64, dur: u32| CallItem {
        name: name.into(),
        number: number.into(),
        kind,
        time: fmt::when(now - ago * min).into(),
        duration: fmt::duration(dur).into(),
    };
    s.calls.set_vec(vec![
        c("Maman", "+33 6 98 76 54 32", 0, 50, 754),
        c("", "+33 1 44 55 66 77", 2, 140, 0),
        c("Camille", "+33 6 12 34 56 78", 1, 60 * 20, 192),
        c("Lucas", "+33 7 11 22 33 44", 0, 60 * 30, 61),
        c("Cabinet Dr Martin", "+33 2 98 00 11 22", 3, 60 * 50, 0),
    ]);
    s.directory_all = [
        ("Camille", "+33 6 12 34 56 78"),
        ("Cabinet Dr Martin", "+33 2 98 00 11 22"),
        ("Lucas", "+33 7 11 22 33 44"),
        ("Maman", "+33 6 98 76 54 32"),
        ("Éloïse", "+33 6 01 02 03 04"),
    ]
    .iter()
    .map(|(n, num)| crate::ui::ContactData {
        name: (*n).into(),
        numbers: vec![(*num).into()],
        photo: None,
    })
    .collect();
    s.refresh_directory();
    s.paired.set_vec(vec![PairedItem {
        fingerprint: "00".into(),
        name: "Pixel 9".into(),
        short: "7C1D-04AF".into(),
        connected: true,
        phone: true,
    }]);
    s.upsert_transfer(TransferItem {
        id: "1".into(),
        name: "IMG_20261218_183012.jpg".into(),
        progress: 1.0,
        incoming: true,
        finished: true,
        ..Default::default()
    });
    s.upsert_transfer(TransferItem {
        id: "2".into(),
        name: "Facture-décembre.pdf".into(),
        progress: 0.64,
        incoming: false,
        ..Default::default()
    });
}

/// Exemples de notifications OsmoLink (mode démo), sans effet au clic.
pub fn popups() {
    use crate::platform::notify::{self, Note};
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let mut n = Note::new("Alice Martin", "On se retrouve à 19 h devant le cinéma ?");
        n.app = "Messages".into();
        n.reply = true;
        notify::show(n, |_| {});
        std::thread::sleep(std::time::Duration::from_millis(600));
        let mut n = Note::new(crate::tr("File received"), "vacances-2026.jpg");
        n.actions.push(("open".into(), crate::tr("Open")));
        notify::show(n, |_| {});
    });
}

struct Offscreen(Rc<MinimalSoftwareWindow>);

impl Platform for Offscreen {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

/// `--screenshot <light|dark> <page> <sortie.ppm>` ; page : pairing, home,
/// messages, calls, notifications, media, files, remote, settings, call, sas.
pub fn screenshot(args: &[String]) -> anyhow::Result<()> {
    let [mode, page, out] = args else {
        anyhow::bail!("usage : --screenshot <light|dark> <page> <sortie.ppm>")
    };
    let (w, h) = (1180u32, 760u32);
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Offscreen(window.clone())))
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let ui = AppWindow::new()?;
    if crate::i18n::init() == "fr" {
        let _ = slint::select_bundled_translation("fr");
    }
    ui.global::<Tokens>()
        .set_mode(if mode == "dark" { 2 } else { 1 });
    ui.global::<Tokens>().set_reduce_motion(true);
    let p = ui.global::<Phone>();
    p.set_pc_name("atelier".into());
    p.set_fingerprint("3F2A-91C0".into());
    p.set_app_version(env!("CARGO_PKG_VERSION").into());
    p.set_qr_code(crate::qr_image(
        "osmolink://pair?v=1&n=atelier&p=47120&fp=3f2a91c0&t=demo&h=192.168.1.20",
    )?);

    let state = UiState::new(ui.clone_strong(), None);

    crate::ui::install(state);
    if page == "pairing" {
        crate::ui::with(|s| s.phone().set_firewall(1));
    }
    if page != "pairing" {
        crate::ui::with(fill);
    }
    let index = match page.as_str() {
        "messages" => 1,
        "calls" => 2,
        "notifications" => 3,
        "media" => 4,
        "files" => 5,
        "remote" => 6,
        "settings" => 7,
        _ => 0,
    };
    ui.set_page(index);
    match page.as_str() {
        "call" => {
            p.set_call_state("ringing".into());
            p.set_call_name("Camille".into());
            p.set_call_number("+33 6 12 34 56 78".into());
            p.set_call_initial("C".into());
        }
        "sas" => {
            p.set_connected(false);
            p.set_pairing_name("Pixel 9".into());
            p.set_pairing_sas("482 913".into());
            p.set_pairing_pending(true);
        }
        _ => {}
    }
    window.set_size(slint::PhysicalSize::new(w, h));
    ui.show()?;
    // Laisse les animations d'entrée se terminer.
    for _ in 0..30 {
        slint::platform::update_timers_and_animations();
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    let mut buffer = vec![slint::Rgb8Pixel::default(); (w * h) as usize];
    window.draw_if_needed(|r| {
        r.render(&mut buffer, w as usize);
    });
    let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
    for px in &buffer {
        ppm.extend_from_slice(&[px.r, px.g, px.b]);
    }
    std::fs::write(out, ppm)?;
    Ok(())
}
