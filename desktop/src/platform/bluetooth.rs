//! Bluetooth sous Linux (BlueZ) :
//! - transport : le téléphone se connecte en RFCOMM quand le Wi-Fi manque ;
//! - audio d'appel : le PC devient kit mains-libres (profil HFP), le son
//!   passant ensuite par PipeWire/WirePlumber.

use bluer::rfcomm::{Profile, Role};
use bluer::{Session, Uuid};
use futures_util::StreamExt;
use osmolink_core::{BLUETOOTH_UUID, Engine};

/// OsmoLink audio du téléphone (Hands-Free Audio Gateway).
const HFP_AG: Uuid = Uuid::from_u128(0x0000111f_0000_1000_8000_00805f9b34fb);

/// Accepte les connexions RFCOMM et les confie au moteur. Ne rend la main
/// qu'en cas d'erreur (Bluetooth absent).
pub async fn serve(engine: Engine) -> bluer::Result<()> {
    let session = Session::new().await?;
    let adapter = session.default_adapter().await?;
    adapter.set_powered(true).await.ok();
    let profile = Profile {
        uuid: Uuid::parse_str(BLUETOOTH_UUID).expect("UUID valide"),
        name: Some("OsmoLink".into()),
        role: Some(Role::Server),
        require_authentication: Some(true),
        require_authorization: Some(false),
        ..Default::default()
    };
    let mut handle = session.register_profile(profile).await?;
    tracing::info!("Bluetooth : en attente sur RFCOMM");
    while let Some(req) = handle.next().await {
        let addr = req.device();
        match req.accept() {
            Ok(stream) => {
                let engine = engine.clone();
                tokio::spawn(async move {
                    engine.accept_stream(stream, format!("bt:{addr}")).await;
                });
            }
            Err(e) => tracing::warn!("connexion Bluetooth refusée : {e}"),
        }
    }
    Ok(())
}

/// Téléphone appairé en Bluetooth, retrouvé par son nom.
async fn find_phone(name: &str) -> bluer::Result<Option<bluer::Device>> {
    let session = Session::new().await?;
    let adapter = session.default_adapter().await?;
    let wanted = name.trim().to_lowercase();
    for addr in adapter.device_addresses().await? {
        let dev = adapter.device(addr)?;
        if !dev.is_paired().await.unwrap_or(false) {
            continue;
        }
        let alias = dev.alias().await.unwrap_or_default().to_lowercase();
        let dname = dev
            .name()
            .await
            .ok()
            .flatten()
            .unwrap_or_default()
            .to_lowercase();
        let has_ag = dev
            .uuids()
            .await
            .ok()
            .flatten()
            .map(|u| u.contains(&HFP_AG))
            .unwrap_or(false);
        if has_ag && (alias == wanted || dname == wanted || wanted.is_empty()) {
            return Ok(Some(dev));
        }
    }
    Ok(None)
}

pub enum AudioState {
    NoBluetooth,
    NotPaired,
    Ready,
    Connected,
}

pub async fn audio_state(phone_bt_name: &str) -> AudioState {
    match find_phone(phone_bt_name).await {
        Err(_) => AudioState::NoBluetooth,
        Ok(None) => AudioState::NotPaired,
        Ok(Some(dev)) => {
            if dev.is_connected().await.unwrap_or(false) {
                AudioState::Connected
            } else {
                AudioState::Ready
            }
        }
    }
}

pub async fn connect_audio(phone_bt_name: &str) -> anyhow::Result<()> {
    let dev = find_phone(phone_bt_name)
        .await?
        .ok_or_else(|| anyhow::anyhow!("téléphone non appairé en Bluetooth"))?;
    dev.connect_profile(&HFP_AG).await?;
    Ok(())
}

pub async fn disconnect_audio(phone_bt_name: &str) -> anyhow::Result<()> {
    if let Some(dev) = find_phone(phone_bt_name).await? {
        dev.disconnect_profile(&HFP_AG).await?;
    }
    Ok(())
}

/// Adresse Bluetooth de ce PC.
pub async fn adapter_address() -> anyhow::Result<String> {
    let session = Session::new().await?;
    let adapter = session.default_adapter().await?;
    adapter.set_powered(true).await?;
    Ok(adapter.address().await?.to_string())
}

/// Adresse du téléphone appairé, s'il l'est.
pub async fn phone_address(phone_bt_name: &str) -> Option<String> {
    find_phone(phone_bt_name)
        .await
        .ok()
        .flatten()
        .map(|d| d.address().to_string())
}

/// Ouvre une fenêtre d'association de deux minutes : le PC devient visible
/// et accepte la demande du seul appareil portant le nom Bluetooth du
/// téléphone (le code s'affiche des deux côtés ; on le confirme sur le
/// téléphone). `on_passkey` reçoit le code à afficher.
pub async fn open_pairing(
    phone_bt_name: String,
    on_passkey: impl Fn(u32) + Send + Sync + 'static,
) -> anyhow::Result<impl Drop> {
    use bluer::agent::{Agent, ReqError};
    use std::sync::Arc;
    let session = Session::new().await?;
    let adapter = session.default_adapter().await?;
    adapter.set_powered(true).await?;
    adapter.set_pairable_timeout(120).await.ok();
    adapter.set_discoverable_timeout(120).await.ok();
    adapter.set_pairable(true).await?;
    adapter.set_discoverable(true).await?;

    let wanted = phone_bt_name.trim().to_lowercase();
    let on_passkey = Arc::new(on_passkey);
    let s1 = session.clone();
    let w1 = wanted.clone();
    let agent = Agent {
        request_default: true,
        request_confirmation: Some(Box::new(move |req| {
            let session = s1.clone();
            let wanted = w1.clone();
            let on_passkey = on_passkey.clone();
            Box::pin(async move {
                if !is_device(&session, &req.adapter, req.device, &wanted).await {
                    return Err(ReqError::Rejected);
                }
                on_passkey(req.passkey);
                Ok(())
            })
        })),
        authorize_service: Some(Box::new(move |_req| Box::pin(async move { Ok(()) }))),
        ..Default::default()
    };
    let handle = session.register_agent(agent).await?;

    struct Window {
        _agent: bluer::agent::AgentHandle,
        adapter: bluer::Adapter,
    }
    impl Drop for Window {
        fn drop(&mut self) {
            let adapter = self.adapter.clone();
            tokio::spawn(async move {
                adapter.set_discoverable(false).await.ok();
            });
        }
    }
    Ok(Window {
        _agent: handle,
        adapter,
    })
}

async fn is_device(session: &Session, adapter: &str, addr: bluer::Address, wanted: &str) -> bool {
    let Ok(adapter) = session.adapter(adapter) else {
        return false;
    };
    let Ok(dev) = adapter.device(addr) else {
        return false;
    };
    let name = dev.name().await.ok().flatten().unwrap_or_default();
    let alias = dev.alias().await.unwrap_or_default();
    !wanted.is_empty() && (name.to_lowercase() == wanted || alias.to_lowercase() == wanted)
}
