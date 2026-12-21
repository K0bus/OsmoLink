//! Application desktop d'OsmoLink.
//!
//! `OSMOLINK_DEMO=1` remplit l'interface avec des données fictives pour
//! travailler le design sans téléphone.

// Windows : pas de fenêtre de terminal à côté de l'application (en debug,
// on la garde pour lire les journaux).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod demo;
mod fmt;
mod i18n;
mod platform;
mod popups;
mod settings;
mod ui;

use anyhow::Context;
use osmolink_core::protocol::{Capability, Hello, PROTOCOL_MAJOR, PROTOCOL_MINOR};
use osmolink_core::{DEFAULT_PORT, DeviceKind, Engine, EngineConfig};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

pub use i18n::tr;
use settings::Settings;

slint::include_modules!();

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--screenshot") {
        return demo::screenshot(&args[2..]);
    }
    if args.get(1).map(String::as_str) == Some(popups::ARG) {
        return popups::run();
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,zbus=warn,mdns_sd=warn".into()),
        )
        .init();

    let lang = i18n::init();
    if lang != "en" {
        let _ = slint::select_bundled_translation(lang);
    }

    let dirs = settings::project_dirs()?;
    let config_dir = dirs.config_dir().to_owned();
    let identity =
        settings::load_or_create_identity(&config_dir).context("chargement de l'identité")?;
    let prefs = Settings::load(&config_dir);
    let demo = std::env::var_os("OSMOLINK_DEMO").is_some();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .thread_name("osmolink")
        .build()?;

    let pc_name = gethostname::gethostname().to_string_lossy().into_owned();
    let hello = Hello {
        name: pc_name.clone(),
        kind: DeviceKind::Desktop,
        protocol_major: PROTOCOL_MAJOR,
        protocol_minor: PROTOCOL_MINOR,
        app_version: env!("CARGO_PKG_VERSION").into(),
        capabilities: vec![
            Capability::Notifications,
            Capability::Clipboard,
            Capability::Share,
            Capability::RemoteInput,
            Capability::Media,
            Capability::FindDevice,
        ],
    };
    let downloads = prefs.downloads();
    let cfg = EngineConfig {
        hello,
        data_dir: config_dir.clone(),
        downloads_dir: downloads,
        listen: if demo { None } else { Some(DEFAULT_PORT) },
        advertise: !demo,
        discover: false,
    };
    let (engine, events) = {
        let _guard = rt.enter();
        Engine::start(cfg, identity)?
    };

    let window = AppWindow::new()?;
    let tokens = window.global::<Tokens>();
    tokens.set_mode(prefs.theme_mode);
    tokens.set_reduce_motion(prefs.reduce_motion);

    // L'icône de la barre d'état est facultative (absente sur certains bureaux).
    let tray = Tray::new().ok();
    let hidden_arg = args.iter().any(|a| a == "--hidden");
    let start_hidden = (prefs.start_hidden || hidden_arg) && tray.is_some() && !demo;

    let hosts = local_addresses();
    let app = app::App::new(
        rt.handle().clone(),
        engine.clone(),
        config_dir,
        prefs,
        hosts,
    );
    let uri = app.pairing_uri();
    tracing::info!("lien d'appairage : {uri}");

    let phone = window.global::<Phone>();
    phone.set_pc_name(pc_name.into());
    phone.set_fingerprint(engine.fingerprint().short().into());
    phone.set_qr_code(qr_image(&uri)?);

    window_controls(&window, tray.is_some());
    let mut state = ui::UiState::new(window.clone_strong(), tray);

    app.bind(&mut state);
    if let Some(t) = &state.tray {
        let w = window.as_weak();
        t.on_show_window(move || {
            if let Some(w) = w.upgrade() {
                let _ = w.show();
            }
        });
        let w = window.as_weak();
        t.on_action(move |action| {
            let Some(w) = w.upgrade() else { return };
            let p = w.global::<Phone>();
            match action.as_str() {
                "send-file" => p.invoke_send_file(),
                "send-clipboard" => p.invoke_send_clipboard(),
                "ring" => p.invoke_ring_phone(),
                "browse" => {
                    if p.get_fs_mounted() {
                        p.invoke_open_files()
                    } else {
                        p.invoke_mount_files()
                    }
                }
                _ => p.invoke_quit(),
            }
        });
        // Fermer la fenêtre la range dans la barre d'état.
        window
            .window()
            .on_close_requested(|| slint::CloseRequestResponse::HideWindow);
    }
    ui::install(state);

    if demo {
        ui::with(demo::fill);
        demo::popups();
    } else {
        rt.spawn(app.clone().run_events(events));
        #[cfg(target_os = "linux")]
        rt.spawn(async move {
            if let Err(e) = platform::bluetooth::serve(engine).await {
                tracing::info!("Bluetooth indisponible : {e}");
            }
        });
    }

    if !start_hidden {
        window.show()?;
    }
    slint::run_event_loop_until_quit()?;
    rt.shutdown_timeout(std::time::Duration::from_secs(1));
    Ok(())
}

/// Adresses IP locales à mettre dans le QR code (hors boucle locale).
fn local_addresses() -> Vec<String> {
    let mut v4: Vec<String> = Vec::new();
    let mut v6: Vec<String> = Vec::new();
    for iface in if_addrs::get_if_addrs().unwrap_or_default() {
        if iface.is_loopback() {
            continue;
        }
        match iface.ip() {
            std::net::IpAddr::V4(ip) => v4.push(ip.to_string()),
            std::net::IpAddr::V6(ip) if !ip.is_unicast_link_local() => v6.push(ip.to_string()),
            _ => {}
        }
    }
    v4.extend(v6);
    v4.truncate(4); // le QR reste compact
    v4
}

/// Barre de titre maison : déplacer, redimensionner, réduire, agrandir, fermer.
fn window_controls(window: &AppWindow, has_tray: bool) {
    use slint::winit_030::{EventResult, WinitWindowAccessor, winit};
    use winit::window::ResizeDirection;

    let w = window.as_weak();
    window.on_window_drag(move || {
        if let Some(w) = w.upgrade() {
            w.window().with_winit_window(|ww| {
                let _ = ww.drag_window();
            });
        }
    });
    let w = window.as_weak();
    window.on_window_resize(move |dir| {
        let d = match dir.as_str() {
            "n" => ResizeDirection::North,
            "s" => ResizeDirection::South,
            "e" => ResizeDirection::East,
            "w" => ResizeDirection::West,
            "ne" => ResizeDirection::NorthEast,
            "nw" => ResizeDirection::NorthWest,
            "se" => ResizeDirection::SouthEast,
            _ => ResizeDirection::SouthWest,
        };
        if let Some(w) = w.upgrade() {
            w.window().with_winit_window(|ww| {
                let _ = ww.drag_resize_window(d);
            });
        }
    });
    let w = window.as_weak();
    window.on_window_minimize(move || {
        if let Some(w) = w.upgrade() {
            w.window().set_minimized(true);
        }
    });
    let w = window.as_weak();
    window.on_window_toggle_maximize(move || {
        if let Some(w) = w.upgrade() {
            let m = !w.window().is_maximized();
            w.window().set_maximized(m);
            w.set_is_maximized(m);
        }
    });
    let w = window.as_weak();
    window.on_window_close(move || {
        if has_tray {
            // Comme la croix du système : la fenêtre se range dans la barre d'état.
            if let Some(w) = w.upgrade() {
                let _ = w.hide();
            }
        } else {
            let _ = slint::quit_event_loop();
        }
    });
    // Agrandissement par le système (raccourci, glisser en haut de l'écran…).
    let w = window.as_weak();
    window.window().on_winit_window_event(move |win, ev| {
        if let winit::event::WindowEvent::Resized(_) = ev
            && let Some(w) = w.upgrade()
        {
            w.set_is_maximized(win.is_maximized());
        }
        EventResult::Propagate
    });
}

/// QR code à un pixel par module ; Slint l'agrandit sans flou (`pixelated`).
pub fn qr_image(data: &str) -> anyhow::Result<Image> {
    let code = qrcode::QrCode::with_error_correction_level(data, qrcode::EcLevel::M)?;
    let width = code.width();
    let quiet = 1;
    let size = (width + 2 * quiet) as u32;
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(size, size);
    let pixels = buffer.make_mut_slice();
    for px in pixels.iter_mut() {
        *px = Rgba8Pixel {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
    }
    let dark = Rgba8Pixel {
        r: 15,
        g: 23,
        b: 42,
        a: 255,
    };
    for (i, color) in code.to_colors().iter().enumerate() {
        if *color == qrcode::Color::Dark {
            let (x, y) = (i % width + quiet, i / width + quiet);
            pixels[y * size as usize + x] = dark;
        }
    }
    Ok(Image::from_rgba8(buffer))
}
