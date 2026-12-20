//! Lecteur réseau : serveur WebDAV (téléphone) et pont local (PC).
//!
//! Le téléphone sert ses fichiers en WebDAV à travers un flux multiplexé de la
//! liaison chiffrée (service `"webdav"`). Le PC ouvre un petit serveur HTTP sur
//! `127.0.0.1` dont chaque connexion est relayée dans ce flux : le système le
//! monte comme un dossier réseau ordinaire, sans certificat ni mot de passe à
//! gérer, et rien n'est exposé au réseau local.

use std::net::SocketAddr;

use tokio::net::TcpListener;

use crate::engine::Engine;
use crate::identity::Fingerprint;

pub const SERVICE: &str = "webdav";

/// PC : relaie chaque connexion locale vers le WebDAV du téléphone `fp`.
/// Renvoie l'adresse effective d'écoute.
pub async fn start_bridge(
    engine: Engine,
    fp: Fingerprint,
    port: u16,
) -> std::io::Result<SocketAddr> {
    let listener = match TcpListener::bind(("127.0.0.1", port)).await {
        Ok(l) => l,
        Err(_) => TcpListener::bind(("127.0.0.1", 0)).await?,
    };
    let addr = listener.local_addr()?;
    tokio::spawn(async move {
        loop {
            let Ok((mut tcp, _)) = listener.accept().await else {
                break;
            };
            let engine = engine.clone();
            tokio::spawn(async move {
                match engine.open_stream(fp, SERVICE).await {
                    Ok(mut remote) => {
                        let _ = tokio::io::copy_bidirectional(&mut tcp, &mut remote).await;
                    }
                    Err(e) => tracing::debug!("pont WebDAV : {e}"),
                }
            });
        }
    });
    Ok(addr)
}

/// Téléphone : sert `root` en WebDAV sur les flux entrants.
#[cfg(feature = "webdav-server")]
pub fn register_server(engine: &Engine, root: std::path::PathBuf) {
    use dav_server::{DavHandler, fakels::FakeLs, localfs::LocalFs};
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper_util::rt::TokioIo;

    let handler = DavHandler::builder()
        .filesystem(LocalFs::new(&root, false, false, false))
        .locksystem(FakeLs::new())
        .hide_symlinks(true)
        .build_handler();
    engine.register_service(SERVICE, move |stream| {
        let handler = handler.clone();
        tokio::spawn(async move {
            let service = service_fn(move |req| {
                let handler = handler.clone();
                async move { Ok::<_, std::convert::Infallible>(handler.handle(req).await) }
            });
            if let Err(e) = http1::Builder::new()
                .keep_alive(true)
                .serve_connection(TokioIo::new(stream), service)
                .await
            {
                tracing::debug!("connexion WebDAV : {e}");
            }
        });
    });
}
