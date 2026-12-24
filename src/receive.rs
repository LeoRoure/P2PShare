//! Côté destinataire : se connecte, demande le consentement, reçoit et reprend.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use iroh::endpoint::{Connection, RecvStream, SendStream};
use tokio::fs;
use tokio::sync::mpsc;

use crate::engine::{Control, Engine, Kind, MAX_TEXT, Phase, Transfer};
use crate::files::{self, FileEntry};
use crate::pipe::{self, Job};
use crate::wire::{self, Hello, Manifest, Request};
use crate::code;

/// Petits blocs : la progression reste fluide même sur une liaison lente.
const BLOCK: usize = 128 * 1024;
const PARTIAL: &str = ".p2pshare-partial";
/// Sans aucune connexion réussie pendant ce temps, on abandonne.
const FIRST_CONNECT: Duration = Duration::from_secs(45);
const RECONNECT: Duration = Duration::from_secs(10 * 60);

enum Stop {
    /// Coupure réseau : on réessaie.
    Network,
    Fatal(Phase, String),
}

impl From<io::Error> for Stop {
    /// Les erreurs de disque sont définitives.
    fn from(e: io::Error) -> Stop {
        Stop::Fatal(Phase::Failed, e.to_string())
    }
}

fn network<E>(_: E) -> Stop {
    Stop::Network
}

/// Ce qui survit d'une tentative à l'autre.
#[derive(Default)]
struct Session {
    /// Ensemble de fichiers accepté : une reconnexion ne redemande pas.
    accepted: Option<String>,
    staging: Option<PathBuf>,
    connected: bool,
}

pub(crate) async fn run(engine: Arc<Engine>, t: Arc<Transfer>) {
    let mut session = Session::default();
    let (phase, error) = drive(&engine, &t, &mut session).await;

    t.update(|i| {
        i.phase = phase;
        i.error = error;
    });
    if let Some(staging) = &session.staging
        && matches!(phase, Phase::Cancelled | Phase::Rejected)
    {
        let _ = fs::remove_dir_all(staging).await;
        remove_if_empty(staging.parent()).await;
    }
    if let Some(id) = &session.accepted {
        engine.receiving.lock().unwrap().remove(id);
    }
    engine.record(&t);
}

async fn drive(engine: &Arc<Engine>, t: &Arc<Transfer>, session: &mut Session) -> (Phase, String) {
    let text = t.info().code;
    let keys = match tokio::task::spawn_blocking(move || code::derive(&text)).await {
        Ok(Ok(keys)) => keys,
        _ => return (Phase::Failed, "code illisible".into()),
    };
    let mut control = t.control.subscribe();
    let mut since = Instant::now();
    let mut delay = Duration::from_secs(1);
    loop {
        let wanted = *control.borrow_and_update();
        match wanted {
            Control::Cancel => return (Phase::Cancelled, String::new()),
            Control::Pause => {
                t.update(|i| i.phase = Phase::Paused);
                let _ = control.changed().await;
                since = Instant::now();
                continue;
            }
            Control::Run => {}
        }

        let before = t.done.load(Ordering::Relaxed);
        let result = {
            let attempt = attempt(engine, t, &keys, session);
            tokio::pin!(attempt);
            let mut watching = t.control.subscribe();
            loop {
                tokio::select! {
                    r = &mut attempt => break Some(r),
                    _ = watching.changed() => {
                        let code = match *watching.borrow_and_update() {
                            Control::Cancel => wire::CANCEL,
                            Control::Pause => wire::PAUSE,
                            Control::Run => continue,
                        };
                        // Connecté : fermer fait sortir proprement, fichiers vidés sur disque.
                        if t.conn.lock().unwrap().is_some() {
                            t.close(code);
                        } else {
                            break None;
                        }
                    }
                }
            }
        };
        let conn = t.conn.lock().unwrap().take();
        match result {
            Some(Ok(())) => return (Phase::Done, String::new()),
            _ if t.control() != Control::Run => continue,
            None => continue,
            Some(Err(Stop::Fatal(phase, error))) => {
                if let Some(conn) = &conn {
                    wire::close(conn, wire::CANCEL);
                }
                return (phase, error);
            }
            Some(Err(Stop::Network)) => {}
        }

        match conn.as_ref().and_then(wire::peer_code) {
            Some(wire::CANCEL) => {
                return (Phase::Cancelled, "annulé par l'expéditeur".into());
            }
            Some(wire::BUSY) => {
                return (Phase::Failed, "quelqu'un d'autre utilise déjà ce code".into());
            }
            Some(wire::PAUSE) => {
                t.update(|i| i.phase = Phase::PeerPaused);
                since = Instant::now();
                delay = Duration::from_secs(2);
            }
            _ => {
                // Des données sont passées : le délai d'abandon repart.
                if t.done.load(Ordering::Relaxed) > before {
                    since = Instant::now();
                    delay = Duration::from_secs(1);
                }
                let limit = if session.connected { RECONNECT } else { FIRST_CONNECT };
                if since.elapsed() > limit {
                    return if session.accepted.is_some() {
                        (Phase::Interrupted, "expéditeur injoignable".into())
                    } else {
                        (
                            Phase::Failed,
                            "aucun partage trouvé avec ce code : vérifiez-le, ou demandez-en un nouveau"
                                .into(),
                        )
                    };
                }
                t.update(|i| {
                    i.phase = if session.connected { Phase::Reconnecting } else { Phase::Connecting };
                });
            }
        }
        tokio::select! {
            _ = tokio::time::sleep(delay) => {}
            _ = control.changed() => {}
        }
        delay = (delay * 2).min(Duration::from_secs(8));
    }
}

async fn attempt(
    engine: &Arc<Engine>,
    t: &Arc<Transfer>,
    keys: &code::Keys,
    session: &mut Session,
) -> Result<(), Stop> {
    let endpoint = engine.receiver().await?;
    let target = keys.secret.public();
    let conn = tokio::time::timeout(
        Duration::from_secs(20),
        endpoint.connect(target, wire::ALPN),
    )
    .await
    .map_err(network)?
    .map_err(network)?;
    *t.conn.lock().unwrap() = Some(conn.clone());

    let (mut tx, mut rx) = conn.open_bi().await.map_err(network)?;
    let hello = Hello {
        name: engine.name.clone(),
        proof: *keys.proof(target, endpoint.id()).as_bytes(),
    };
    wire::write(&mut tx, &hello).await.map_err(network)?;
    let manifest: Manifest = tokio::time::timeout(
        Duration::from_secs(60),
        wire::read(&mut rx, usize::MAX),
    )
    .await
    .map_err(network)?
    .map_err(network)?;
    session.connected = true;

    let sender: String = files::clean_name(&manifest.sender);
    if manifest.text.is_some() || manifest.pair.is_some() {
        return take_message(engine, t, &conn, &mut tx, manifest, sender).await;
    }
    let total = files::validate(&manifest.files)?;
    let content = files::content_id(&manifest.files);
    t.update(|i| {
        i.peer = sender;
        i.count = manifest.files.len();
        i.total = total;
        i.label = label(&manifest.files);
        i.preview = manifest.files.iter().take(50).map(|f| (f.path.clone(), f.size)).collect();
    });

    if session.accepted.as_ref() != Some(&content) {
        consent(t, &conn).await?;
        if !engine.receiving.lock().unwrap().insert(content.clone()) {
            return Err(Stop::Fatal(Phase::Failed, "ces fichiers sont déjà en cours de réception".into()));
        }
        if let Some(old) = session.accepted.replace(content.clone()) {
            engine.receiving.lock().unwrap().remove(&old);
        }
    }

    let dir = engine.download_dir();
    let staging = dir.join(PARTIAL).join(&content);
    fs::create_dir_all(&staging).await?;
    session.staging = Some(staging.clone());
    t.update(|i| i.folder = Some(dir.clone()));

    let mut offsets = Vec::with_capacity(manifest.files.len());
    for entry in &manifest.files {
        let have = match fs::metadata(staged(&staging, entry)?).await {
            Ok(m) if m.len() <= entry.size => m.len(),
            _ => 0,
        };
        offsets.push(have);
    }
    t.done.store(offsets.iter().sum(), Ordering::Relaxed);
    wire::write(&mut tx, &Request { offsets: offsets.clone(), device: None })
        .await
        .map_err(network)?;
    t.update(|i| i.phase = Phase::Running);
    engine.record(t);

    let mut jobs = Vec::with_capacity(offsets.len());
    for (entry, offset) in manifest.files.iter().zip(offsets) {
        jobs.push(Job {
            path: staged(&staging, entry)?,
            size: entry.size,
            offset,
        });
    }
    receive_data(t, &mut rx, jobs).await?;

    publish(&staging, &dir, &manifest.files).await?;
    finish(&conn, &mut tx).await;
    Ok(())
}

/// Un texte ou un appairage : rien à écrire sur le disque.
async fn take_message(
    engine: &Arc<Engine>,
    t: &Arc<Transfer>,
    conn: &Connection,
    tx: &mut SendStream,
    manifest: Manifest,
    sender: String,
) -> Result<(), Stop> {
    let invalid = || Stop::Fatal(Phase::Failed, "demande invalide".into());
    let kind = if manifest.pair.is_some() { Kind::Pair } else { Kind::Text };
    let text = manifest.text.unwrap_or_default();
    if !manifest.files.is_empty() || text.len() > MAX_TEXT {
        return Err(invalid());
    }
    t.update(|i| {
        i.kind = kind;
        i.peer = sender.clone();
    });
    consent(t, conn).await?;
    let device = (kind == Kind::Pair).then(|| engine.device_id());
    wire::write(tx, &Request { offsets: Vec::new(), device })
        .await
        .map_err(network)?;
    match manifest.pair {
        Some(id) => engine.trust(&id, &sender).map_err(|_| invalid())?,
        None => engine.deliver_text(t, sender, text),
    }
    finish(conn, tx).await;
    Ok(())
}

async fn consent(t: &Transfer, conn: &Connection) -> Result<(), Stop> {
    let mut decision = t.decision.subscribe();
    t.decision.send_replace(None);
    t.update(|i| i.phase = Phase::Consent);
    let accepted = tokio::select! {
        r = decision.wait_for(|d| d.is_some()) => r.ok().and_then(|d| *d).unwrap_or(false),
        _ = conn.closed() => return Err(Stop::Network),
    };
    if accepted {
        return Ok(());
    }
    wire::close(conn, wire::REJECT);
    Err(Stop::Fatal(Phase::Rejected, String::new()))
}

fn staged(staging: &Path, entry: &FileEntry) -> io::Result<PathBuf> {
    let mut path = staging.to_path_buf();
    path.extend(files::safe_components(&entry.path)?);
    Ok(path)
}

/// Reçoit le flux pendant qu'un fil dédié écrit et vérifie les fichiers.
async fn receive_data(t: &Transfer, rx: &mut RecvStream, jobs: Vec<Job>) -> Result<(), Stop> {
    let mut left = pipe::stream_len(&jobs);
    let (blocks, ready) = mpsc::channel(pipe::DEPTH);
    let done = t.done.clone();
    let writer = tokio::task::spawn_blocking(move || pipe::write_files(jobs, ready, done));
    let mut cut = false;
    while left > 0 && !cut {
        let mut block = vec![0u8; left.min(BLOCK as u64) as usize];
        let mut filled = 0;
        while filled < block.len() && !cut {
            match rx.read(&mut block[filled..]).await {
                Ok(Some(n)) => filled += n,
                _ => cut = true,
            }
        }
        block.truncate(filled);
        left -= filled as u64;
        // L'écriture s'est arrêtée : son erreur est lue juste après.
        if blocks.send(block).await.is_err() {
            break;
        }
    }
    drop(blocks);
    // Toujours attendre : tout doit être sur le disque avant une reprise ou une suppression.
    let complete = writer.await.map_err(io::Error::other)??;
    match (complete, cut) {
        (true, false) => Ok(()),
        (_, true) => Err(Stop::Network),
        (false, false) => Err(Stop::Fatal(Phase::Failed, "réception incomplète".into())),
    }
}

/// Sort les fichiers vérifiés de la zone d'attente, sans rien écraser.
async fn publish(staging: &Path, dir: &Path, entries: &[FileEntry]) -> io::Result<()> {
    let mut seen = HashSet::new();
    for entry in entries {
        let root = entry.path.split(['/', '\\']).next().unwrap_or("");
        if seen.insert(root.to_lowercase()) {
            fs::rename(staging.join(root), files::free_path(dir, root)).await?;
        }
    }
    let _ = fs::remove_dir_all(staging).await;
    remove_if_empty(staging.parent()).await;
    Ok(())
}

async fn remove_if_empty(dir: Option<&Path>) {
    if let Some(dir) = dir {
        let _ = fs::remove_dir(dir).await;
    }
}

/// Confirme la réception et laisse l'expéditeur fermer, pour que la confirmation arrive.
async fn finish(conn: &Connection, tx: &mut SendStream) {
    if tx.write_all(&[1]).await.is_ok() {
        let _ = tx.finish();
        let _ = tokio::time::timeout(Duration::from_secs(5), conn.closed()).await;
    }
}

fn label(entries: &[FileEntry]) -> String {
    let mut roots: Vec<&str> = entries
        .iter()
        .map(|e| e.path.split('/').next().unwrap_or(""))
        .collect();
    roots.dedup();
    match roots.as_slice() {
        [] => String::new(),
        [one] => one.to_string(),
        [first, rest @ ..] => format!("{first} et {} autre(s)", rest.len()),
    }
}
