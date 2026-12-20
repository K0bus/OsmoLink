//! Interface JNI utilisée par le service Android (`dev.osmolink.app.Native`).
//!
//! Le moteur vit dans le service au premier plan, indépendamment de l'UI
//! Flutter. Les échanges se font en JSON :
//! - `nextEvent(timeout)` bloque jusqu'au prochain [`Event`] du moteur ;
//! - `command(json)` exécute une commande et renvoie `{"ok":…}` ou `{"error":…}`.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::Duration;

use jni::EnvUnowned;
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JByteArray, JClass, JString};
use osmolink_core::identity::StoredIdentity;
use osmolink_core::pairing::PairingOffer;
use osmolink_core::protocol::Hello;
use osmolink_core::{Engine, EngineConfig, Fingerprint, Identity, Message};
use serde::Deserialize;
use serde_json::{Value, json};

struct State {
    rt: tokio::runtime::Runtime,
    engine: Engine,
    events: Mutex<mpsc::Receiver<String>>,
}

static STATE: OnceLock<State> = OnceLock::new();

#[derive(Deserialize)]
struct StartConfig {
    data_dir: PathBuf,
    downloads_dir: PathBuf,
    hello: Hello,
}

fn identity(dir: &std::path::Path) -> anyhow::Result<Identity> {
    let path = dir.join("identity.json");
    if let Ok(text) = std::fs::read_to_string(&path) {
        let stored: StoredIdentity = serde_json::from_str(&text)?;
        return Ok(Identity::from_stored(&stored)?);
    }
    let id = Identity::generate()?;
    std::fs::create_dir_all(dir)?;
    std::fs::write(&path, serde_json::to_string(&id.to_stored())?)?;
    Ok(id)
}

fn start(config: &str) -> anyhow::Result<String> {
    if let Some(s) = STATE.get() {
        return Ok(s.engine.fingerprint().to_hex());
    }
    #[cfg(target_os = "android")]
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("osmolink"),
    );
    let cfg: StartConfig = serde_json::from_str(config)?;
    let id = identity(&cfg.data_dir)?;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .thread_name("osmolink")
        .build()?;
    let (engine, mut rx) = {
        let _g = rt.enter();
        Engine::start(
            EngineConfig {
                hello: cfg.hello,
                data_dir: cfg.data_dir.clone(),
                downloads_dir: cfg.downloads_dir,
                listen: None,
                advertise: false,
                discover: true,
            },
            id,
        )?
    };
    let (tx, events) = mpsc::channel();
    rt.spawn(async move {
        while let Some(ev) = rx.recv().await {
            if let Ok(text) = serde_json::to_string(&ev)
                && tx.send(text).is_err()
            {
                break;
            }
        }
    });
    let fp = engine.fingerprint().to_hex();
    let _ = STATE.set(State {
        rt,
        engine,
        events: Mutex::new(events),
    });
    Ok(fp)
}

fn fp(v: &Value) -> anyhow::Result<Fingerprint> {
    let s = v["fingerprint"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("fingerprint manquant"))?;
    Ok(Fingerprint::from_hex(s)?)
}

fn command(json: &str) -> anyhow::Result<Value> {
    let st = STATE
        .get()
        .ok_or_else(|| anyhow::anyhow!("moteur non démarré"))?;
    let v: Value = serde_json::from_str(json)?;
    let e = st.engine.clone();
    let cmd = v["cmd"].as_str().unwrap_or_default();
    let timeout = Duration::from_secs(20);
    Ok(match cmd {
        "send" => {
            let msg: Message = serde_json::from_value(v["message"].clone())?;
            let f = fp(&v)?;
            st.rt.block_on(async {
                tokio::time::timeout(Duration::from_secs(5), e.send(&f, msg)).await
            })??;
            json!(true)
        }
        "broadcast" => {
            let msg: Message = serde_json::from_value(v["message"].clone())?;
            st.rt.spawn(async move { e.broadcast(msg).await });
            json!(true)
        }
        "peers" => serde_json::to_value(e.peers())?,
        "paired" => serde_json::to_value(e.paired())?,
        "pair_uri" => {
            let offer = PairingOffer::parse(v["uri"].as_str().unwrap_or_default())?;
            let dev = st.rt.block_on(async {
                tokio::time::timeout(timeout, e.pair_with_offer(offer)).await
            })??;
            serde_json::to_value(dev)?
        }
        "pair_address" => {
            let addr = v["address"].as_str().unwrap_or_default().parse()?;
            // Long : l'utilisateur doit confirmer le code sur le PC.
            st.rt.spawn(async move {
                let _ = e.pair_with_address(addr).await;
            });
            json!(true)
        }
        "respond_pairing" => {
            e.respond_pairing(&fp(&v)?, v["accept"].as_bool().unwrap_or(false));
            json!(true)
        }
        "unpair" => {
            let f = fp(&v)?;
            st.rt.block_on(e.unpair(&f));
            json!(true)
        }
        "disconnect" => {
            e.disconnect(&fp(&v)?);
            json!(true)
        }
        "reconnect" => {
            e.reconnect_now();
            json!(true)
        }
        "connect_address" => {
            let addr = v["address"].as_str().unwrap_or_default().parse()?;
            st.rt.block_on(async { e.connect_address(addr).await })?;
            json!(true)
        }
        "send_file" => {
            let f = fp(&v)?;
            let path = PathBuf::from(v["path"].as_str().unwrap_or_default());
            let id = {
                let _g = st.rt.enter();
                e.send_file(f, path)
            };
            json!(id)
        }
        "set_downloads" => {
            e.set_downloads_dir(PathBuf::from(v["path"].as_str().unwrap_or_default()));
            json!(true)
        }
        "serve_files" => {
            let root = PathBuf::from(v["root"].as_str().unwrap_or("/storage/emulated/0"));
            let _g = st.rt.enter();
            osmolink_core::webdav::register_server(&e, root);
            json!(true)
        }
        "fingerprint" => json!(e.fingerprint().to_hex()),
        other => anyhow::bail!("commande inconnue : {other}"),
    })
}

fn result_json(r: anyhow::Result<Value>) -> String {
    match r {
        Ok(v) => json!({ "ok": v }).to_string(),
        Err(e) => json!({ "error": e.to_string() }).to_string(),
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_osmolink_app_Native_start<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    config: JString<'a>,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, jni::errors::Error> {
        let out = result_json(start(&config.to_string()).map(Value::String));
        JString::from_str(env, out)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_osmolink_app_Native_command<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    json: JString<'a>,
) -> JString<'a> {
    env.with_env(|env| -> Result<_, jni::errors::Error> {
        let out = result_json(command(&json.to_string()));
        JString::from_str(env, out)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// Prochain événement (JSON), ou chaîne vide après `timeout_ms`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_osmolink_app_Native_nextEvent<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    timeout_ms: i32,
) -> JString<'a> {
    let ev = STATE.get().and_then(|s| {
        s.events
            .lock()
            .ok()?
            .recv_timeout(Duration::from_millis(timeout_ms.max(0) as u64))
            .ok()
    });
    env.with_env(|env| -> Result<_, jni::errors::Error> {
        JString::from_str(env, ev.unwrap_or_default())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// Image H.264 du miroir d'écran : évite le passage par JSON/base64.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_osmolink_app_Native_sendScreenFrame<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    fingerprint: JString<'a>,
    pts_us: i64,
    keyframe: bool,
    data: JByteArray<'a>,
) {
    env.with_env(|env| -> Result<_, jni::errors::Error> {
        let bytes = env.convert_byte_array(&data)?;
        if let (Some(st), Ok(f)) = (STATE.get(), Fingerprint::from_hex(&fingerprint.to_string())) {
            let e = st.engine.clone();
            st.rt.spawn(async move {
                let _ = e
                    .send(
                        &f,
                        Message::ScreenFrame {
                            pts_us,
                            keyframe,
                            data: bytes,
                        },
                    )
                    .await;
            });
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// Image H.264 de la caméra (webcam du PC).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_osmolink_app_Native_sendCameraFrame<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    fingerprint: JString<'a>,
    pts_us: i64,
    keyframe: bool,
    data: JByteArray<'a>,
) {
    env.with_env(|env| -> Result<_, jni::errors::Error> {
        let bytes = env.convert_byte_array(&data)?;
        if let (Some(st), Ok(f)) = (STATE.get(), Fingerprint::from_hex(&fingerprint.to_string())) {
            let e = st.engine.clone();
            st.rt.spawn(async move {
                let _ = e
                    .send(
                        &f,
                        Message::CameraFrame {
                            pts_us,
                            keyframe,
                            data: bytes,
                        },
                    )
                    .await;
            });
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Messages tels que les construit le service Kotlin (`Msg.of`/`Msg.obj`).
    #[test]
    fn kotlin_messages_parse() {
        let samples = [
            r#"{"t":"battery","c":{"level":76,"charging":false}}"#,
            r#"{"t":"status","c":{"network":null,"signal":null,"storage_free":1,"storage_total":2,"bluetooth_name":"Pixel"}}"#,
            r#"{"t":"notification","c":{"key":"k","app_package":"a.b","app_name":"App","title":"T","text":"x","time_ms":1,"dismissable":true,"actions":[{"id":"0","label":"Répondre","reply":true}],"icon_png":null}}"#,
            r#"{"t":"notification_removed","c":{"key":"k"}}"#,
            r#"{"t":"sms_threads","c":{"threads":[{"thread_id":3,"addresses":["+33"],"names":[""],"snippet":"s","date_ms":1,"unread":0,"avatar_png":null}]}}"#,
            r#"{"t":"sms_threads","c":{"threads":[{"thread_id":-1042,"addresses":["Famille"],"names":["Famille"],"snippet":"s","date_ms":1,"unread":0,"avatar_png":null,"kind":"rcs","known":false,"rcs_reply":true}]}}"#,
            r#"{"t":"sms_received","c":{"id":-3,"thread_id":-1042,"address":"Famille","body":"b","date_ms":1,"outgoing":false,"read":true,"attachments":[],"kind":"rcs","sender_name":"Léa"}}"#,
            r#"{"t":"sms_send_result","c":{"client_id":4,"ok":true,"error":null,"kind":"rcs"}}"#,
            r#"{"t":"contacts","c":{"contacts":[{"name":"Léa","numbers":["+33 6"],"photo_png":null}],"full":true,"last":false}}"#,
            r#"{"t":"camera_config","c":{"width":1280,"height":720,"rotation":270,"facing":"front"}}"#,
            r#"{"t":"camera_stopped","c":{"reason":"permission"}}"#,
            r#"{"t":"bluetooth_bond_result","c":{"ok":false,"error":"refused"}}"#,
            r#"{"t":"sms_messages","c":{"thread_id":3,"messages":[{"id":1,"thread_id":3,"address":"+33","body":"b","date_ms":1,"outgoing":false,"read":true,"attachments":[]}]}}"#,
            r#"{"t":"sms_received","c":{"id":1,"thread_id":3,"address":"+33","body":"b","date_ms":1,"outgoing":true,"read":true,"attachments":[]}}"#,
            r#"{"t":"sms_send_result","c":{"client_id":4,"ok":false,"error":"code 1"}}"#,
            r#"{"t":"contacts","c":{"contacts":[{"name":"C","numbers":["+33"],"photo_png":null}]}}"#,
            r#"{"t":"call","c":{"state":"ringing","number":"+33","name":null,"photo_png":null}}"#,
            r#"{"t":"call_log","c":{"entries":[{"number":"+33","name":null,"kind":"missed","date_ms":1,"duration_s":0}]}}"#,
            r#"{"t":"media_state","c":{"player":"p","player_name":"P","title":"T","artist":"A","album":"","duration_ms":1,"position_ms":0,"playing":true,"volume":null,"art_png":null}}"#,
            r#"{"t":"media_stopped","c":{"player":"p"}}"#,
            r#"{"t":"clipboard","c":{"text":"x"}}"#,
            r#"{"t":"open_url","c":{"url":"https://exemple.org"}}"#,
            r#"{"t":"file_system_available","c":{"name":"Pixel","total":2,"free":1}}"#,
            r#"{"t":"screen_config","c":{"width":720,"height":1600}}"#,
            r#"{"t":"screen_stop"}"#,
            r#"{"t":"pointer_move","c":{"dx":1.5,"dy":-2.0}}"#,
            r#"{"t":"pointer_click","c":{"button":"right","double":false}}"#,
            r#"{"t":"pointer_scroll","c":{"dx":0.0,"dy":0.4}}"#,
            r#"{"t":"key_text","c":{"text":"é"}}"#,
            r#"{"t":"key_press","c":{"key":"volume_up"}}"#,
        ];
        for s in samples {
            let m: Message = serde_json::from_str(s).unwrap_or_else(|e| panic!("{s} : {e}"));
            assert!(!matches!(m, Message::Unknown), "{s}");
        }
    }

    /// Les événements envoyés à Kotlin portent les champs qu'il lit.
    #[test]
    fn events_have_expected_shape() {
        let fp = Identity::generate().unwrap().fingerprint();
        let ev = osmolink_core::Event::PeerConnected {
            fingerprint: fp,
            name: "atelier".into(),
            kind: osmolink_core::DeviceKind::Desktop,
            capabilities: vec![],
            address: "1.2.3.4:47120".into(),
        };
        let v: Value = serde_json::to_value(&ev).unwrap();
        assert_eq!(v["event"], "peer_connected");
        assert_eq!(v["kind"], "desktop");
        assert_eq!(v["fingerprint"].as_str().unwrap().len(), 64);
        let m = osmolink_core::Event::Message {
            fingerprint: fp,
            message: Message::MediaCommand {
                player: None,
                action: osmolink_core::protocol::MediaAction::Seek { position_ms: 5 },
            },
        };
        let v: Value = serde_json::to_value(&m).unwrap();
        assert_eq!(v["message"]["t"], "media_command");
        assert_eq!(v["message"]["c"]["action"]["a"], "seek");
        assert_eq!(v["message"]["c"]["action"]["position_ms"], 5);
    }
}
