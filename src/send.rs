//! Côté expéditeur : garde le partage ouvert et sert les fichiers à la demande.

use std::io;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::protocol::{AcceptError, ProtocolHandler, Router};
use iroh::EndpointId;
use tokio::sync::{Notify, Semaphore, mpsc};

use crate::engine::{Control, Engine, Network, Phase, Transfer, bind};
use crate::files::{self, FileEntry, invalid};
use crate::pipe::{self, Job};
use crate::wire::{self, Hello, Manifest, Request};
use crate::code;

/// Durée de vie d'un code que personne n'a utilisé.
const CODE_LIFETIME: Duration = Duration::from_secs(30 * 60);
/// Temps laissé à une connexion pour se présenter.
const GREETING: Duration = Duration::from_secs(15);
const DECISION_TIMEOUT: Duration = Duration::from_secs(15 * 60);

struct Share {
    engine: Arc<Engine>,
    transfer: Arc<Transfer>,
    files: Vec<(PathBuf, FileEntry)>,
    /// Le premier destinataire qui accepte réserve le partage.
    bound: Mutex<Option<EndpointId>>,
    /// Une seule connexion servie à la fois.
    serving: tokio::sync::Mutex<()>,
    finished: Notify,
    keys: code::Keys,
    /// Limite les connexions qui ne se sont pas encore présentées.
    greetings: Semaphore,
    id: EndpointId,
}

impl std::fmt::Debug for Share {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Share")
    }
}

pub(crate) async fn run(engine: Arc<Engine>, t: Arc<Transfer>, paths: Vec<PathBuf>) {
    if let Err(e) = serve_share(&engine, &t, paths).await {
        t.update(|i| {
            i.phase = Phase::Failed;
            i.error = e.to_string();
        });
        engine.record(&t);
    }
}

async fn serve_share(
    engine: &Arc<Engine>,
    t: &Arc<Transfer>,
    paths: Vec<PathBuf>,
) -> io::Result<()> {
    let mut control = t.control.subscribe();
    let code = t.info().code;
    let (files, keys) = tokio::task::spawn_blocking(move || {
        Ok::<_, io::Error>((files::collect(&paths)?, code::derive(&code)?))
    })
    .await
    .map_err(io::Error::other)??;

    t.update(|i| {
        i.count = files.len();
        i.total = files.iter().map(|(_, e)| e.size).sum();
        i.label = label(&files);
        i.preview = files.iter().take(50).map(|(_, e)| (e.path.clone(), e.size)).collect();
    });

    let endpoint = bind(&engine.network, Some(keys.secret.clone())).await?;
    let share = Arc::new(Share {
        engine: engine.clone(),
        transfer: t.clone(),
        files,
        bound: Mutex::new(None),
        serving: Default::default(),
        finished: Notify::new(),
        keys,
        greetings: Semaphore::new(16),
        id: endpoint.id(),
    });
    let router = Router::builder(endpoint.clone())
        .accept(wire::ALPN, Handler(share.clone()))
        .spawn();
    if let Network::Isolated(lookup) = &engine.network {
        lookup.add_endpoint_info(endpoint.addr());
    }
    t.update(|i| i.phase = Phase::Waiting);

    // Hors ligne, le code reste utilisable sur le réseau local.
    let (online_t, online_ep) = (t.clone(), endpoint.clone());
    let online = engine.rt.spawn(async move {
        online_ep.online().await;
        online_t.update(|i| i.online = true);
    });

    let expiry = tokio::time::sleep(CODE_LIFETIME);
    tokio::pin!(expiry);
    let mut expired = false;
    loop {
        tokio::select! {
            _ = share.finished.notified() => break,
            _ = control.changed() => {
                let wanted = *control.borrow_and_update();
                match wanted {
                    Control::Cancel => {
                        t.update(|i| i.phase = Phase::Cancelled);
                        t.close(wire::CANCEL);
                        engine.record(t);
                        break;
                    }
                    Control::Pause => {
                        t.update(|i| i.phase = Phase::Paused);
                        t.close(wire::PAUSE);
                    }
                    Control::Run => {
                        let bound = share.bound.lock().unwrap().is_some();
                        t.update(|i| i.phase = if bound { Phase::Reconnecting } else { Phase::Waiting });
                    }
                }
            }
            _ = &mut expiry, if !expired => {
                expired = true;
                if share.bound.lock().unwrap().is_none() {
                    t.update(|i| i.phase = Phase::Expired);
                    t.close(wire::CANCEL);
                    engine.record(t);
                    break;
                }
            }
        }
    }
    online.abort();
    let _ = tokio::time::timeout(Duration::from_secs(3), router.shutdown()).await;
    Ok(())
}

fn label(files: &[(PathBuf, FileEntry)]) -> String {
    let mut roots: Vec<&str> = files
        .iter()
        .map(|(_, e)| e.path.split('/').next().unwrap_or(""))
        .collect();
    roots.dedup();
    match roots.as_slice() {
        [] => String::new(),
        [one] => one.to_string(),
        [first, rest @ ..] => format!("{first} et {} autre(s)", rest.len()),
    }
}

#[derive(Debug, Clone)]
struct Handler(Arc<Share>);

impl ProtocolHandler for Handler {
    async fn accept(&self, conn: Connection) -> Result<(), AcceptError> {
        let share = &self.0;
        let t = &share.transfer;
        let remote = conn.remote_id();
        // Avant tout le reste : sans le code, on n'apprend rien et on ne bloque personne.
        let greeted = match share.greetings.try_acquire() {
            Ok(_slot) => tokio::time::timeout(GREETING, greet(share, &conn, remote))
                .await
                .ok()
                .and_then(Result::ok),
            Err(_) => None,
        };
        let Some(guest) = greeted else {
            wire::close(&conn, wire::ERROR);
            return Ok(());
        };
        if share.bound.lock().unwrap().is_some_and(|b| b != remote) {
            wire::close(&conn, wire::BUSY);
            conn.closed().await;
            return Ok(());
        }
        // Le même destinataire qui revient remplace sa connexion morte.
        if share.bound.lock().unwrap().is_some() {
            t.close(wire::ERROR);
        }
        let Ok(_guard) = tokio::time::timeout(Duration::from_secs(10), share.serving.lock()).await
        else {
            wire::close(&conn, wire::BUSY);
            conn.closed().await;
            return Ok(());
        };
        match t.control() {
            Control::Run if !t.phase().finished() => {}
            Control::Pause => {
                wire::close(&conn, wire::PAUSE);
                conn.closed().await;
                return Ok(());
            }
            _ => {
                wire::close(&conn, wire::CANCEL);
                conn.closed().await;
                return Ok(());
            }
        }
        *t.conn.lock().unwrap() = Some(conn.clone());

        let result = serve(share, &conn, remote, guest).await;
        if result.is_ok() {
            t.update(|i| i.phase = Phase::Done);
            share.engine.record(t);
            wire::close(&conn, wire::DONE);
            share.finished.notify_one();
            return Ok(());
        }

        // La pause et l'annulation locales ont déjà fixé la phase.
        if t.control() == Control::Run && !t.phase().finished() {
            let bound = share.bound.lock().unwrap().is_some();
            let error = result.err().map(|e| e.to_string()).unwrap_or_default();
            match wire::peer_code(&conn) {
                Some(wire::REJECT) => end(share, Phase::Rejected, String::new()),
                Some(wire::CANCEL) if bound => end(share, Phase::Cancelled, String::new()),
                Some(wire::PAUSE) => t.update(|i| i.phase = Phase::PeerPaused),
                Some(wire::ERROR) | None => t.update(|i| {
                    i.phase = if bound { Phase::Reconnecting } else { Phase::Waiting };
                }),
                _ => t.update(|i| i.phase = Phase::Waiting),
            }
            // Un fichier illisible ici ne se réparera pas en réessayant.
            if conn.close_reason().is_none() {
                wire::close(&conn, wire::CANCEL);
                end(share, Phase::Failed, error);
            }
        }
        Ok(())
    }
}

fn end(share: &Share, phase: Phase, error: String) {
    share.transfer.update(|i| {
        i.phase = phase;
        i.error = error;
    });
    share.engine.record(&share.transfer);
    share.finished.notify_one();
}

/// Un destinataire qui a prouvé qu'il connaît le code.
struct Guest {
    name: String,
    tx: SendStream,
    rx: RecvStream,
}

async fn greet(share: &Share, conn: &Connection, remote: EndpointId) -> io::Result<Guest> {
    let (tx, mut rx) = conn.accept_bi().await.map_err(io::Error::other)?;
    let hello: Hello = wire::read(&mut rx, 4096).await?;
    // La comparaison de `blake3::Hash` se fait en temps constant.
    if share.keys.proof(share.id, remote) != blake3::Hash::from_bytes(hello.proof) {
        return Err(invalid("code non prouvé"));
    }
    Ok(Guest {
        name: files::clean_name(&hello.name),
        tx,
        rx,
    })
}

/// Sert un destinataire. Une erreur réseau laisse le partage ouvert.
async fn serve(share: &Share, conn: &Connection, remote: EndpointId, guest: Guest) -> io::Result<()> {
    let t = &share.transfer;
    let timeout = |_| io::Error::from(io::ErrorKind::TimedOut);
    let Guest { name: peer, mut tx, mut rx } = guest;
    let manifest = Manifest {
        sender: share.engine.name.clone(),
        files: share.files.iter().map(|(_, e)| e.clone()).collect(),
    };
    wire::write(&mut tx, &manifest).await?;
    t.update(|i| {
        i.peer = peer;
        i.phase = Phase::Consent;
    });

    let request: Request = tokio::time::timeout(DECISION_TIMEOUT, wire::read(&mut rx, 4 << 20))
        .await
        .map_err(timeout)??;
    let offsets = request.offsets;
    if offsets.len() != share.files.len()
        || offsets.iter().zip(&share.files).any(|(o, (_, e))| *o > e.size)
    {
        wire::close(conn, wire::ERROR);
        return Err(invalid("demande invalide"));
    }
    *share.bound.lock().unwrap() = Some(remote);
    t.done.store(offsets.iter().sum(), Ordering::Relaxed);
    t.update(|i| i.phase = Phase::Running);
    share.engine.record(t);

    let jobs = share
        .files
        .iter()
        .zip(offsets)
        .map(|((path, entry), offset)| Job {
            path: path.clone(),
            size: entry.size,
            offset,
        })
        .collect();
    let (blocks, mut ready) = mpsc::channel(pipe::DEPTH);
    let reader = tokio::task::spawn_blocking(move || pipe::read_files(jobs, blocks));
    while let Some((block, data)) = ready.recv().await {
        tx.write_chunk(block.into()).await.map_err(io::Error::other)?;
        t.done.fetch_add(data, Ordering::Relaxed);
    }
    reader.await.map_err(io::Error::other)??;
    let mut ack = [0u8];
    rx.read_exact(&mut ack).await.map_err(io::Error::other)?;
    Ok(())
}
