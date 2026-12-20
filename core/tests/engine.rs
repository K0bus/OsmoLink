//! Moteur complet : un « PC » qui écoute, un « téléphone » qui s'appaire par
//! QR code, échange des messages, des fichiers et un flux.

use std::path::PathBuf;
use std::time::Duration;

use osmolink_core::pairing::PairingOffer;
use osmolink_core::protocol::{BatteryState, PROTOCOL_MAJOR, PROTOCOL_MINOR};
use osmolink_core::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc::UnboundedReceiver;

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("osmolink-{tag}-{}", rand_suffix()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn rand_suffix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
}

fn config(
    name: &str,
    kind: DeviceKind,
    dir: &std::path::Path,
    listen: Option<u16>,
) -> EngineConfig {
    EngineConfig {
        hello: Hello {
            name: name.into(),
            kind,
            protocol_major: PROTOCOL_MAJOR,
            protocol_minor: PROTOCOL_MINOR,
            app_version: "test".into(),
            capabilities: vec![Capability::Battery],
        },
        data_dir: dir.join("data"),
        downloads_dir: dir.join("downloads"),
        listen,
        advertise: false,
        discover: false,
    }
}

async fn next(rx: &mut UnboundedReceiver<Event>, pred: impl Fn(&Event) -> bool) -> Event {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let e = rx.recv().await.expect("canal fermé");
            if pred(&e) {
                return e;
            }
        }
    })
    .await
    .expect("événement attendu")
}

async fn free_port() -> u16 {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    l.local_addr().unwrap().port()
}

#[tokio::test(flavor = "multi_thread")]
async fn pair_by_qr_then_talk() {
    let dir = temp_dir("engine");
    let port = free_port().await;
    let (pc, mut pc_ev) = Engine::start(
        config("PC", DeviceKind::Desktop, &dir.join("pc"), Some(port)),
        Identity::generate().unwrap(),
    )
    .unwrap();
    let (phone, mut phone_ev) = Engine::start(
        config("Tél", DeviceKind::Phone, &dir.join("phone"), None),
        Identity::generate().unwrap(),
    )
    .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    // QR code → appairage automatique grâce au jeton.
    let offer = pc.pairing_offer(vec!["127.0.0.1".into()]);
    let uri = offer.to_uri();
    let device = phone
        .pair_with_offer(PairingOffer::parse(&uri).unwrap())
        .await
        .unwrap();
    assert_eq!(device.name, "PC");
    next(&mut pc_ev, |e| matches!(e, Event::PeerConnected { .. })).await;
    next(&mut phone_ev, |e| matches!(e, Event::PeerConnected { .. })).await;
    assert_eq!(pc.paired().len(), 1);
    // Le jeton a changé : le QR déjà affiché ne resservira pas.
    assert_ne!(pc.pairing_offer(vec![]).token, offer.token);

    // Message applicatif.
    let battery = Message::Battery(BatteryState {
        level: 50,
        charging: false,
    });
    phone
        .send(&pc.fingerprint(), battery.clone())
        .await
        .unwrap();
    match next(&mut pc_ev, |e| matches!(e, Event::Message { .. })).await {
        Event::Message { message, .. } => assert_eq!(message, battery),
        _ => unreachable!(),
    }

    // Fichier de 300 Kio.
    let src = dir.join("photo.bin");
    let content: Vec<u8> = (0..300 * 1024).map(|i| (i % 251) as u8).collect();
    std::fs::write(&src, &content).unwrap();
    phone.send_file(pc.fingerprint(), src);
    let done = next(&mut pc_ev, |e| matches!(e, Event::TransferFinished { .. })).await;
    let Event::TransferFinished { path, error, .. } = done else {
        unreachable!()
    };
    assert_eq!(error, None);
    assert_eq!(std::fs::read(path.unwrap()).unwrap(), content);

    // Flux : service d'écho sur le téléphone, ouvert depuis le PC.
    phone.register_service("echo", |mut s| {
        tokio::spawn(async move {
            let mut buf = vec![0u8; 4096];
            loop {
                match s.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if s.write_all(&buf[..n]).await.is_err() {
                            break;
                        }
                    }
                }
            }
        });
    });
    let mut stream = pc.open_stream(phone.fingerprint(), "echo").await.unwrap();
    let payload: Vec<u8> = (0..3 * 1024 * 1024).map(|i| (i % 7) as u8).collect();
    let expected = payload.clone();
    let (mut r, mut w) = tokio::io::split(&mut stream);
    let writer = async move {
        w.write_all(&payload).await.unwrap();
    };
    let reader = async move {
        let mut got = vec![0u8; expected.len()];
        r.read_exact(&mut got).await.unwrap();
        assert!(got == expected);
    };
    tokio::join!(writer, reader);
    assert!(pc.open_stream(phone.fingerprint(), "absent").await.is_err());

    // Désappairage : les deux côtés oublient.
    pc.unpair(&phone.fingerprint()).await;
    next(&mut phone_ev, |e| matches!(e, Event::Unpaired { .. })).await;
    assert!(phone.paired().is_empty());
    std::fs::remove_dir_all(dir).ok();
}

#[tokio::test(flavor = "multi_thread")]
async fn pair_by_code_needs_user_approval() {
    let dir = temp_dir("sas");
    let port = free_port().await;
    let (pc, mut pc_ev) = Engine::start(
        config("PC", DeviceKind::Desktop, &dir.join("pc"), Some(port)),
        Identity::generate().unwrap(),
    )
    .unwrap();
    let (phone, mut phone_ev) = Engine::start(
        config("Tél", DeviceKind::Phone, &dir.join("phone"), None),
        Identity::generate().unwrap(),
    )
    .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    let addr = format!("127.0.0.1:{port}").parse().unwrap();
    let p = phone.clone();
    let pairing = tokio::spawn(async move { p.pair_with_address(addr).await });
    let Event::PairingRequest {
        fingerprint, sas, ..
    } = next(&mut pc_ev, |e| matches!(e, Event::PairingRequest { .. })).await
    else {
        unreachable!()
    };
    let Event::PairingCode { sas: phone_sas, .. } =
        next(&mut phone_ev, |e| matches!(e, Event::PairingCode { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(sas, phone_sas);
    pc.respond_pairing(&fingerprint, true);
    pairing.await.unwrap().unwrap();
    next(&mut pc_ev, |e| matches!(e, Event::PeerConnected { .. })).await;

    // Refus : un second téléphone est rejeté.
    let (intruder, _) = Engine::start(
        config("Intrus", DeviceKind::Phone, &dir.join("x"), None),
        Identity::generate().unwrap(),
    )
    .unwrap();
    let i = intruder.clone();
    let attempt = tokio::spawn(async move { i.pair_with_address(addr).await });
    let Event::PairingRequest { fingerprint, .. } =
        next(&mut pc_ev, |e| matches!(e, Event::PairingRequest { .. })).await
    else {
        unreachable!()
    };
    pc.respond_pairing(&fingerprint, false);
    assert!(attempt.await.unwrap().is_err());
    assert_eq!(pc.paired().len(), 1);

    // Un appareil appairé se reconnecte sans rien demander.
    phone.disconnect(&pc.fingerprint());
    next(&mut pc_ev, |e| matches!(e, Event::PeerDisconnected { .. })).await;
    phone.connect_address(addr).await.unwrap();
    next(&mut pc_ev, |e| matches!(e, Event::PeerConnected { .. })).await;
    std::fs::remove_dir_all(dir).ok();
}

#[cfg(feature = "webdav-server")]
#[tokio::test(flavor = "multi_thread")]
async fn webdav_through_bridge() {
    let dir = temp_dir("dav");
    let root = dir.join("phone-files");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("hello.txt"), "bonjour").unwrap();
    let port = free_port().await;
    let (pc, mut pc_ev) = Engine::start(
        config("PC", DeviceKind::Desktop, &dir.join("pc"), Some(port)),
        Identity::generate().unwrap(),
    )
    .unwrap();
    let (phone, _ev) = Engine::start(
        config("Tél", DeviceKind::Phone, &dir.join("phone"), None),
        Identity::generate().unwrap(),
    )
    .unwrap();
    osmolink_core::webdav::register_server(&phone, root.clone());
    tokio::time::sleep(Duration::from_millis(100)).await;
    phone
        .pair_with_offer(pc.pairing_offer(vec!["127.0.0.1".into()]))
        .await
        .unwrap();
    next(&mut pc_ev, |e| matches!(e, Event::PeerConnected { .. })).await;

    let bridge = osmolink_core::webdav::start_bridge(pc.clone(), phone.fingerprint(), 0)
        .await
        .unwrap();
    let http = |req: String| async move {
        let mut tcp = tokio::net::TcpStream::connect(bridge).await.unwrap();
        tcp.write_all(req.as_bytes()).await.unwrap();
        let mut out = String::new();
        tcp.read_to_string(&mut out).await.unwrap();
        out
    };
    let get = http("GET /hello.txt HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n".into()).await;
    assert!(get.starts_with("HTTP/1.1 200"), "{get}");
    assert!(get.ends_with("bonjour"));
    let put = http("PUT /depuis-pc.txt HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\nConnection: close\r\n\r\nsalut".into()).await;
    assert!(put.starts_with("HTTP/1.1 201"), "{put}");
    assert_eq!(
        std::fs::read_to_string(root.join("depuis-pc.txt")).unwrap(),
        "salut"
    );
    let list = http("PROPFIND / HTTP/1.1\r\nHost: x\r\nDepth: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into()).await;
    assert!(list.contains("hello.txt"), "{list}");
    std::fs::remove_dir_all(dir).ok();
}
