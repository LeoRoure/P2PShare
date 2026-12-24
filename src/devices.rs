//! Appareils de confiance : une invitation chiffrée leur transmet le code d'un partage.
//!
//! Chaque PC a une identité durable, utilisée seulement pour ces invitations. Le
//! chiffrement QUIC la prouve : une invitation d'un inconnu est fermée sans être lue.

use std::io;
use std::sync::{Arc, Weak};
use std::time::Duration;

use iroh::EndpointId;
use iroh::endpoint::Connection;
use iroh::protocol::{AcceptError, ProtocolHandler, Router};
use serde::{Deserialize, Serialize};

use crate::engine::{Engine, Network, Transfer, bind};
use crate::wire;

const ALPN: &[u8] = b"p2pshare-invite/1";
const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Serialize, Deserialize)]
struct Invite {
    code: String,
}

#[derive(Debug)]
struct Handler(Weak<Engine>);

impl ProtocolHandler for Handler {
    async fn accept(&self, conn: Connection) -> Result<(), AcceptError> {
        let Some(engine) = self.0.upgrade() else { return Ok(()) };
        let Some(device) = engine.trusted(&conn.remote_id().to_string()) else {
            wire::close(&conn, wire::ERROR);
            return Ok(());
        };
        let received = tokio::time::timeout(TIMEOUT, async {
            let (mut tx, mut rx) = conn.accept_bi().await.map_err(io::Error::other)?;
            let invite: Invite = wire::read(&mut rx, 256).await?;
            engine.invited(&invite.code, &device.name)?;
            tx.write_all(&[1]).await.map_err(io::Error::other)?;
            tx.finish().map_err(io::Error::other)?;
            conn.closed().await;
            Ok::<_, io::Error>(())
        })
        .await;
        if !matches!(received, Ok(Ok(()))) {
            wire::close(&conn, wire::ERROR);
        }
        Ok(())
    }
}

/// Ouvre l'écoute des invitations.
pub(crate) async fn listen(engine: &Arc<Engine>) -> io::Result<Router> {
    let endpoint = bind(&engine.network, Some(engine.device_key()), true).await?;
    if let Network::Isolated(lookup) = &engine.network {
        lookup.add_endpoint_info(endpoint.addr());
    }
    Ok(Router::builder(endpoint)
        .accept(ALPN, Handler(Arc::downgrade(engine)))
        .spawn())
}

async fn deliver(engine: &Arc<Engine>, id: EndpointId, code: String) -> io::Result<()> {
    let endpoint = engine.listener().await?.endpoint().clone();
    let conn = endpoint.connect(id, ALPN).await.map_err(io::Error::other)?;
    let (mut tx, mut rx) = conn.open_bi().await.map_err(io::Error::other)?;
    wire::write(&mut tx, &Invite { code }).await?;
    let mut ack = [0u8];
    rx.read_exact(&mut ack).await.map_err(io::Error::other)?;
    wire::close(&conn, wire::DONE);
    Ok(())
}

/// Invite un appareil à rejoindre ce partage, et dit sur la carte si c'est arrivé.
pub(crate) async fn invite(engine: Arc<Engine>, t: Arc<Transfer>, id: EndpointId, name: String) {
    let code = t.info().code;
    let sent = tokio::time::timeout(TIMEOUT, deliver(&engine, id, code)).await;
    let reached = matches!(sent, Ok(Ok(())));
    t.update(|i| {
        i.device = name;
        i.reached = Some(reached);
    });
}
