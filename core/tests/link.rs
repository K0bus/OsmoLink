//! Liaison de bout en bout entre deux cœurs, sur un flux en mémoire.

use std::sync::Arc;

use osmolink_core::protocol::{BatteryState, PROTOCOL_MAJOR, PROTOCOL_MINOR};
use osmolink_core::*;

fn device(name: &str, kind: DeviceKind) -> LocalDevice {
    LocalDevice {
        identity: Arc::new(Identity::generate().unwrap()),
        hello: Hello {
            name: name.into(),
            kind,
            protocol_major: PROTOCOL_MAJOR,
            protocol_minor: PROTOCOL_MINOR,
            app_version: "test".into(),
            capabilities: vec![Capability::Battery],
        },
    }
}

fn trusting(other: &LocalDevice) -> Arc<TrustStore> {
    let store = TrustStore::new();
    store.add(PairedDevice {
        fingerprint: other.identity.fingerprint(),
        name: other.hello.name.clone(),
        kind: other.hello.kind,
        paired_at: 0,
        addresses: vec![],
    });
    Arc::new(store)
}

#[tokio::test]
async fn paired_devices_exchange_messages() {
    let pc = device("PC", DeviceKind::Desktop);
    let phone = device("Téléphone", DeviceKind::Phone);
    let (a, b) = tokio::io::duplex(64 * 1024);

    let pc_policy = PeerPolicy::Trusted(trusting(&phone));
    let phone_policy = PeerPolicy::Trusted(trusting(&pc));
    let (pc_link, phone_link) =
        tokio::join!(accept(a, &pc, pc_policy), connect(b, &phone, phone_policy));
    let mut pc_link = pc_link.unwrap();
    let phone_link = phone_link.unwrap();

    assert_eq!(pc_link.peer.name, "Téléphone");
    assert_eq!(pc_link.peer_fingerprint, phone.identity.fingerprint());
    assert_eq!(phone_link.peer_fingerprint, pc.identity.fingerprint());
    assert_eq!(pc_link.sas, phone_link.sas);

    let battery = Message::Battery(BatteryState {
        level: 82,
        charging: true,
    });
    phone_link.sender.send(battery.clone()).await.unwrap();
    assert_eq!(pc_link.incoming.recv().await, Some(battery));
}

#[tokio::test]
async fn ping_is_answered_automatically() {
    let pc = device("PC", DeviceKind::Desktop);
    let phone = device("Téléphone", DeviceKind::Phone);
    let (a, b) = tokio::io::duplex(64 * 1024);
    let (pc_link, phone_link) = tokio::join!(
        accept(a, &pc, PeerPolicy::Pairing),
        connect(b, &phone, PeerPolicy::Pairing)
    );
    let _pc_link = pc_link.unwrap();
    let mut phone_link = phone_link.unwrap();
    phone_link
        .sender
        .send(Message::Ping { nonce: 42 })
        .await
        .unwrap();
    assert_eq!(
        phone_link.incoming.recv().await,
        Some(Message::Pong { nonce: 42 })
    );
}

#[tokio::test]
async fn unknown_peer_is_rejected() {
    let pc = device("PC", DeviceKind::Desktop);
    let phone = device("Téléphone", DeviceKind::Phone);
    let stranger_store = Arc::new(TrustStore::new());
    let (a, b) = tokio::io::duplex(64 * 1024);
    let (pc_link, phone_link) = tokio::join!(
        accept(a, &pc, PeerPolicy::Trusted(stranger_store)),
        connect(b, &phone, PeerPolicy::Pairing)
    );
    assert!(pc_link.is_err());
    assert!(phone_link.is_err());
}

#[tokio::test]
async fn qr_pinning_rejects_impostor() {
    let pc = device("PC", DeviceKind::Desktop);
    let impostor = device("Faux PC", DeviceKind::Desktop);
    let phone = device("Téléphone", DeviceKind::Phone);
    let (a, b) = tokio::io::duplex(64 * 1024);
    // Le téléphone a scanné le QR du vrai PC, mais tombe sur un imposteur.
    let (_imp, phone_link) = tokio::join!(
        accept(a, &impostor, PeerPolicy::Pairing),
        connect(b, &phone, PeerPolicy::Exactly(pc.identity.fingerprint()))
    );
    assert!(phone_link.is_err());
}

#[tokio::test]
async fn priority_queue_lets_control_pass_bulk() {
    let pc = device("PC", DeviceKind::Desktop);
    let phone = device("Téléphone", DeviceKind::Phone);
    let (a, b) = tokio::io::duplex(1024 * 1024);
    let (pc_link, phone_link) = tokio::join!(
        accept(a, &pc, PeerPolicy::Pairing),
        connect(b, &phone, PeerPolicy::Pairing)
    );
    let mut pc_link = pc_link.unwrap();
    let phone_link = phone_link.unwrap();
    for i in 0..40 {
        phone_link
            .sender
            .send(Message::FileChunk {
                id: 1,
                offset: i * 65536,
                data: vec![0; 65536],
            })
            .await
            .unwrap();
    }
    phone_link
        .sender
        .send(Message::Clipboard {
            text: "urgent".into(),
        })
        .await
        .unwrap();
    let mut position = None;
    for i in 0..41 {
        if let Some(Message::Clipboard { .. }) = pc_link.incoming.recv().await {
            position = Some(i);
            break;
        }
    }
    // Le message urgent arrive avant la fin du transfert.
    assert!(position.unwrap() < 40, "position {position:?}");
}
