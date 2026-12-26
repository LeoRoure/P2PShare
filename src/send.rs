//! Côté expéditeur : garde le partage ouvert et sert son contenu à la demande.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iroh::EndpointId;
use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::protocol::{AcceptError, ProtocolHandler, Router};
use tokio::sync::{Notify, Semaphore, mpsc, watch};
use tokio::task::JoinSet;

use crate::engine::{Content, Control, Engine, Kind, Network, Phase, Transfer, bind};
use crate::files::{self, FileEntry, invalid};
use crate::pipe::{self, Job};
use crate::wire::{self, Hello, Manifest, Request};
use crate::code;

/// Durée de vie d'un code que personne n'a utilisé.
const CODE_LIFETIME: Duration = Duration::from_secs(30 * 60);
/// Un code d'appairage donne plus de droits : il vit moins longtemps.
const PAIRING_LIFETIME: Duration = Duration::from_secs(5 * 60);
/// Temps laissé à une connexion pour se présenter.
const GREETING: Duration = Duration::from_secs(15);
const DECISION_TIMEOUT: Duration = Duration::from_secs(15 * 60);
pub const MAX_RECIPIENTS: usize = 20;

/// Un destinataire et le transfert qui le représente dans la liste.
struct Peer {
    transfer: Arc<Transfer>,
    /// Une seule connexion servie à la fois.
    serving: tokio::sync::Mutex<()>,
    /// Vrai dès qu'il a accepté : une coupure devient alors une reconnexion.
    accepted: AtomicBool,
}

impl Peer {
    fn new(transfer: Arc<Transfer>) -> Arc<Peer> {
        Arc::new(Peer {
            transfer,
            serving: Default::default(),
            accepted: AtomicBool::new(false),
        })
    }

    fn accepted(&self) -> bool {
        self.accepted.load(Ordering::SeqCst)
    }
}

struct Share {
    engine: Arc<Engine>,
    /// La carte du code. Sans destinataires multiples, c'est aussi celle du transfert.
    transfer: Arc<Transfer>,
    files: Vec<(PathBuf, FileEntry)>,
    text: Option<String>,
    kind: Kind,
    multi: bool,
    /// Partage à un seul : le premier qui accepte le réserve.
    bound: Mutex<Option<EndpointId>>,
    solo: Arc<Peer>,
    /// Partage à plusieurs : un transfert par destinataire.
    peers: Mutex<HashMap<EndpointId, Arc<Peer>>>,
    watchers: Mutex<JoinSet<()>>,
    /// Le code n'accepte plus de nouveaux destinataires.
    closed: AtomicBool,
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

pub(crate) async fn run(
    engine: Arc<Engine>,
    t: Arc<Transfer>,
    content: Content,
    multi: bool,
    control: watch::Receiver<Control>,
) {
    if let Err(e) = serve_share(&engine, &t, content, multi, control).await {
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
    content: Content,
    multi: bool,
    mut control: watch::Receiver<Control>,
) -> io::Result<()> {
    let code = t.info().code;
    let (paths, text, kind) = match content {
        Content::Files(paths) => (paths, None, Kind::Files),
        Content::Text(text) => (Vec::new(), Some(text), Kind::Text),
        Content::Pairing => (Vec::new(), None, Kind::Pair),
    };
    let (files, keys) = tokio::task::spawn_blocking(move || {
        let files = if paths.is_empty() { Vec::new() } else { files::collect(&paths)? };
        Ok::<_, io::Error>((files, code::derive(&code)?))
    })
    .await
    .map_err(io::Error::other)??;

    t.update(|i| {
        i.count = files.len();
        i.total = files.iter().map(|(_, e)| e.size).sum();
        i.label = label(&files);
        i.preview = files.iter().take(50).map(|(_, e)| (e.path.clone(), e.size)).collect();
    });

    let (endpoint, _) = bind(&engine.network, Some(keys.secret.clone()), true).await?;
    let share = Arc::new(Share {
        engine: engine.clone(),
        transfer: t.clone(),
        files,
        text,
        kind,
        multi,
        bound: Mutex::new(None),
        solo: Peer::new(t.clone()),
        peers: Default::default(),
        watchers: Default::default(),
        closed: AtomicBool::new(false),
        finished: Notify::new(),
        keys,
        greetings: Semaphore::new(16),
        id: endpoint.id(),
    });
    if !multi {
        let watcher = watch_controls(share.clone(), share.solo.clone(), control.clone());
        share.watchers.lock().unwrap().spawn(watcher);
    }
    let router = Router::builder(endpoint.clone())
        .accept(wire::ALPN, Handler(share.clone()))
        .spawn();
    if let Network::Isolated(lookup) = &engine.network {
        lookup.add_endpoint_info(endpoint.addr());
    }
    if t.control() == Control::Run {
        t.update(|i| i.phase = Phase::Waiting);
    }

    // Hors ligne, le code reste utilisable sur le réseau local.
    let (online_t, online_ep) = (t.clone(), endpoint.clone());
    let online = engine.rt.spawn(async move {
        online_ep.online().await;
        online_t.update(|i| i.online = true);
    });

    let lifetime = if kind == Kind::Pair { PAIRING_LIFETIME } else { CODE_LIFETIME };
    let expiry = tokio::time::sleep(lifetime);
    tokio::pin!(expiry);
    let mut expired = false;
    loop {
        tokio::select! {
            _ = share.finished.notified() => break,
            _ = control.changed() => {
                // Sans destinataires multiples, la surveillance du transfert s'en charge.
                if multi && *control.borrow_and_update() == Control::Cancel {
                    close_all(&share, Phase::Cancelled);
                    break;
                }
            }
            _ = &mut expiry, if !expired => {
                expired = true;
                if multi {
                    share.closed.store(true, Ordering::SeqCst);
                } else if share.bound.lock().unwrap().is_none() {
                    t.update(|i| i.phase = Phase::Expired);
                    t.close(wire::CANCEL);
                    engine.record(t);
                    break;
                }
            }
            // Code fermé : on attend la fin des envois en cours.
            _ = tokio::time::sleep(Duration::from_secs(5)), if expired && multi => {
                let working = share.peers.lock().unwrap().values().any(|p| {
                    matches!(p.transfer.phase(), Phase::Running | Phase::Consent | Phase::Paused | Phase::PeerPaused)
                });
                if !working {
                    close_all(&share, Phase::Expired);
                    break;
                }
            }
        }
    }
    online.abort();
    let _ = tokio::time::timeout(Duration::from_secs(3), router.shutdown()).await;
    let mut watchers = std::mem::take(&mut *share.watchers.lock().unwrap());
    watchers.abort_all();
    Ok(())
}

/// Termine un partage à plusieurs et les envois encore ouverts.
fn close_all(share: &Share, phase: Phase) {
    share.closed.store(true, Ordering::SeqCst);
    let peers: Vec<Arc<Peer>> = share.peers.lock().unwrap().values().cloned().collect();
    for peer in peers.iter().filter(|p| !p.transfer.phase().finished()) {
        peer.transfer.update(|i| i.phase = Phase::Cancelled);
        peer.transfer.close(wire::CANCEL);
        share.engine.record(&peer.transfer);
    }
    share.transfer.update(|i| i.phase = phase);
    share.engine.record(&share.transfer);
}

/// Applique la pause, la reprise et l'annulation demandées sur ce PC.
async fn watch_controls(share: Arc<Share>, peer: Arc<Peer>, mut control: watch::Receiver<Control>) {
    let t = &peer.transfer;
    while control.changed().await.is_ok() {
        let wanted = *control.borrow_and_update();
        match wanted {
            Control::Cancel => {
                t.update(|i| i.phase = Phase::Cancelled);
                t.close(wire::CANCEL);
                share.engine.record(t);
                if !share.multi {
                    share.finished.notify_one();
                }
                break;
            }
            Control::Pause => {
                t.update(|i| i.phase = Phase::Paused);
                t.close(wire::PAUSE);
            }
            Control::Run => {
                let accepted = peer.accepted();
                t.update(|i| i.phase = if accepted { Phase::Reconnecting } else { Phase::Waiting });
            }
        }
    }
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

/// Trouve ou crée le transfert de ce destinataire. Vide si le partage n'en veut pas.
fn peer_for(share: &Arc<Share>, remote: EndpointId) -> Option<Arc<Peer>> {
    if !share.multi {
        let taken = share.bound.lock().unwrap().is_some_and(|b| b != remote);
        return (!taken).then(|| share.solo.clone());
    }
    let mut peers = share.peers.lock().unwrap();
    if let Some(peer) = peers.get(&remote) {
        return Some(peer.clone());
    }
    if share.closed.load(Ordering::SeqCst) || peers.len() >= MAX_RECIPIENTS {
        return None;
    }
    let parent = share.transfer.info();
    let child = share.engine.add_recipient(&parent);
    let peer = Peer::new(child);
    let control = peer.transfer.control.subscribe();
    share.watchers.lock().unwrap().spawn(watch_controls(share.clone(), peer.clone(), control));
    peers.insert(remote, peer.clone());
    share.transfer.update(|i| i.recipients = peers.len());
    Some(peer)
}

#[derive(Debug, Clone)]
struct Handler(Arc<Share>);

impl ProtocolHandler for Handler {
    async fn accept(&self, conn: Connection) -> Result<(), AcceptError> {
        let share = &self.0;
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
        let Some(peer) = peer_for(share, remote) else {
            wire::close(&conn, wire::BUSY);
            conn.closed().await;
            return Ok(());
        };
        let t = &peer.transfer;
        // Le même destinataire qui revient remplace sa connexion morte.
        if peer.accepted() {
            t.close(wire::ERROR);
        }
        let Ok(_guard) = tokio::time::timeout(Duration::from_secs(10), peer.serving.lock()).await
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

        let result = serve(share, &peer, &conn, remote, guest).await;
        if result.is_ok() {
            t.update(|i| i.phase = Phase::Done);
            share.engine.record(t);
            wire::close(&conn, wire::DONE);
            if !share.multi {
                share.finished.notify_one();
            }
            return Ok(());
        }

        // La pause et l'annulation locales ont déjà fixé la phase.
        if t.control() == Control::Run && !t.phase().finished() {
            let accepted = peer.accepted();
            let error = result.err().map(|e| e.to_string()).unwrap_or_default();
            let waiting = if accepted { Phase::Reconnecting } else { Phase::Waiting };
            match wire::peer_code(&conn) {
                Some(wire::REJECT) => end(share, t, Phase::Rejected, String::new()),
                Some(wire::CANCEL) if accepted => end(share, t, Phase::Cancelled, String::new()),
                Some(wire::PAUSE) => t.update(|i| i.phase = Phase::PeerPaused),
                Some(wire::ERROR) | None => t.update(|i| i.phase = waiting),
                _ => t.update(|i| i.phase = Phase::Waiting),
            }
            // Un fichier illisible ici ne se réparera pas en réessayant.
            if conn.close_reason().is_none() {
                wire::close(&conn, wire::CANCEL);
                end(share, t, Phase::Failed, error);
            }
        }
        Ok(())
    }
}

fn end(share: &Share, t: &Transfer, phase: Phase, error: String) {
    t.update(|i| {
        i.phase = phase;
        i.error = error;
    });
    share.engine.record(t);
    if !share.multi {
        share.finished.notify_one();
    }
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
async fn serve(
    share: &Share,
    peer: &Peer,
    conn: &Connection,
    remote: EndpointId,
    guest: Guest,
) -> io::Result<()> {
    let t = &peer.transfer;
    let timeout = |_| io::Error::from(io::ErrorKind::TimedOut);
    let Guest { name, mut tx, mut rx } = guest;
    let manifest = Manifest {
        sender: share.engine.name.clone(),
        files: share.files.iter().map(|(_, e)| e.clone()).collect(),
        text: share.text.clone(),
        pair: (share.kind == Kind::Pair).then(|| share.engine.device_id()),
    };
    wire::write(&mut tx, &manifest).await?;
    t.update(|i| {
        i.peer = name.clone();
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
    if !share.multi {
        *share.bound.lock().unwrap() = Some(remote);
    }
    peer.accepted.store(true, Ordering::SeqCst);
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
        share.engine.throttle(block.len()).await;
        tx.write_chunk(block.into()).await.map_err(io::Error::other)?;
        t.done.fetch_add(data, Ordering::Relaxed);
    }
    reader.await.map_err(io::Error::other)??;
    let mut ack = [0u8];
    rx.read_exact(&mut ack).await.map_err(io::Error::other)?;
    if share.kind == Kind::Pair {
        let device = request.device.ok_or_else(|| invalid("demande invalide"))?;
        share.engine.trust(&device, &name)?;
    }
    Ok(())
}
