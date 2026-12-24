//! État de l'application : transferts en cours, réglages et historique.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use iroh::address_lookup::memory::MemoryLookup;
use iroh::endpoint::{Connection, QuicTransportConfig, VarInt, presets};
use iroh::{Endpoint, SecretKey};
use iroh_mdns_address_lookup::MdnsAddressLookup;
use serde::{Deserialize, Serialize};
use tokio::runtime::Handle;
use tokio::sync::{OnceCell, watch};

use crate::{code, receive, send, wire};

const MAX_HISTORY: usize = 200;

#[derive(Clone)]
pub enum Network {
    /// Internet (découverte et relais publics d'iroh) et réseau local.
    Internet,
    /// Isolé, pour les tests : les adresses passent par un annuaire en mémoire.
    Isolated(MemoryLookup),
    /// Aucune liaison directe, pour vérifier le relais de secours.
    RelayOnly,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Preparing,
    /// Envoi : le code est prêt, personne ne l'a encore utilisé.
    Waiting,
    Connecting,
    /// Réception : à accepter ou refuser. Envoi : le destinataire décide.
    Consent,
    Running,
    Paused,
    PeerPaused,
    Reconnecting,
    Done,
    Cancelled,
    Rejected,
    Expired,
    /// Réception coupée, reprise possible avec le même code.
    Interrupted,
    Failed,
}

impl Phase {
    pub fn finished(self) -> bool {
        use Phase::*;
        matches!(
            self,
            Done | Cancelled | Rejected | Expired | Interrupted | Failed
        )
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Control {
    Run,
    Pause,
    Cancel,
}

#[derive(Clone, Serialize)]
pub struct Info {
    pub phase: Phase,
    pub peer: String,
    pub code: String,
    pub label: String,
    /// Premiers chemins, pour l'écran de consentement.
    pub preview: Vec<(String, u64)>,
    pub count: usize,
    pub total: u64,
    pub error: String,
    /// Envoi : faux tant que le code n'est joignable que sur le réseau local.
    pub online: bool,
    /// Réception : dossier de destination.
    pub folder: Option<PathBuf>,
}

pub struct Transfer {
    pub id: u64,
    pub incoming: bool,
    pub created: u64,
    info: Mutex<Info>,
    pub done: Arc<AtomicU64>,
    pub(crate) control: watch::Sender<Control>,
    pub(crate) decision: watch::Sender<Option<bool>>,
    pub(crate) conn: Mutex<Option<Connection>>,
    sample: Mutex<(Instant, u64, f64)>,
}

impl Transfer {
    pub fn info(&self) -> Info {
        self.info.lock().unwrap().clone()
    }

    pub fn phase(&self) -> Phase {
        self.info.lock().unwrap().phase
    }

    pub(crate) fn update(&self, f: impl FnOnce(&mut Info)) {
        f(&mut self.info.lock().unwrap())
    }

    pub fn control(&self) -> Control {
        *self.control.borrow()
    }

    pub(crate) fn close(&self, code: u32) {
        if let Some(conn) = self.conn.lock().unwrap().as_ref() {
            wire::close(conn, code);
        }
    }

    /// Octets par seconde, lissés.
    fn speed(&self) -> f64 {
        let mut s = self.sample.lock().unwrap();
        let done = self.done.load(Ordering::Relaxed);
        if self.phase() != Phase::Running {
            *s = (Instant::now(), done, 0.0);
            return 0.0;
        }
        let dt = s.0.elapsed().as_secs_f64();
        if dt >= 0.4 {
            let now = done.saturating_sub(s.1) as f64 / dt;
            let speed = if s.2 == 0.0 { now } else { 0.7 * s.2 + 0.3 * now };
            *s = (Instant::now(), done, speed);
        }
        s.2
    }

    /// Vrai si les données passent par un relais, faux en direct.
    fn relayed(&self) -> Option<bool> {
        let conn = self.conn.lock().unwrap();
        let conn = conn.as_ref().filter(|c| c.close_reason().is_none())?;
        let paths = conn.paths();
        paths.iter().find(|p| p.is_selected()).map(|p| p.is_relay())
    }
}

#[derive(Serialize)]
pub struct View {
    pub id: u64,
    pub incoming: bool,
    pub created: u64,
    #[serde(flatten)]
    pub info: Info,
    pub done: u64,
    pub speed: f64,
    pub eta: Option<u64>,
    pub relayed: Option<bool>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub incoming: bool,
    pub created: u64,
    pub peer: String,
    pub label: String,
    pub total: u64,
    pub phase: Phase,
    #[serde(default)]
    pub error: String,
    /// Gardé seulement pour une réception à reprendre.
    pub code: Option<String>,
    pub folder: Option<PathBuf>,
}

#[derive(Serialize)]
pub struct Snapshot {
    pub name: String,
    pub download_dir: PathBuf,
    pub transfers: Vec<View>,
    pub revision: u64,
    /// Absent si la page a déjà cette révision.
    pub history: Option<Vec<Entry>>,
}

#[derive(Serialize, Deserialize, Default)]
struct Store {
    download_dir: Option<PathBuf>,
    history: Vec<Entry>,
}

pub struct Engine {
    pub name: String,
    pub(crate) network: Network,
    pub(crate) rt: Handle,
    store: Mutex<Store>,
    store_path: PathBuf,
    default_dir: PathBuf,
    transfers: Mutex<Vec<Arc<Transfer>>>,
    next_id: AtomicU64,
    revision: AtomicU64,
    /// Ensembles de fichiers en cours de réception.
    pub(crate) receiving: Mutex<HashSet<String>>,
    receiver: OnceCell<Endpoint>,
}

pub(crate) async fn bind(network: &Network, key: Option<SecretKey>) -> io::Result<Endpoint> {
    // Fenêtres élargies : sinon le débit s'effondre sur les liaisons lointaines.
    let transport = QuicTransportConfig::builder().send_window(32 * 1024 * 1024);
    let transport = if key.is_some() {
        transport
            .stream_receive_window(VarInt::from_u32(1024 * 1024))
            .receive_window(VarInt::from_u32(1024 * 1024))
            .max_concurrent_bidi_streams(VarInt::from_u32(1))
            .max_concurrent_uni_streams(VarInt::from_u32(0))
    } else {
        transport
            .stream_receive_window(VarInt::from_u32(16 * 1024 * 1024))
            .receive_window(VarInt::from_u32(32 * 1024 * 1024))
    }
    .build();
    let mut builder = match network {
        Network::Internet => Endpoint::builder(presets::N0),
        Network::RelayOnly => Endpoint::builder(presets::N0).clear_ip_transports(),
        Network::Isolated(lookup) => {
            Endpoint::builder(presets::Minimal).address_lookup(lookup.clone())
        }
    }
    .transport_config(transport);
    if let Some(key) = key {
        builder = builder.secret_key(key);
    }
    let endpoint = builder.bind().await.map_err(io::Error::other)?;
    // Réseau local sans Internet. Son échec ne bloque pas le reste.
    if matches!(network, Network::Internet)
        && let Ok(mdns) = MdnsAddressLookup::builder().build(endpoint.id())
        && let Ok(lookup) = endpoint.address_lookup()
    {
        lookup.add(mdns);
    }
    Ok(endpoint)
}

impl Engine {
    /// Doit être appelé depuis un runtime tokio.
    pub fn new(
        data_dir: PathBuf,
        default_dir: PathBuf,
        name: String,
        network: Network,
    ) -> Arc<Engine> {
        let store_path = data_dir.join("p2pshare.json");
        let mut store: Store = fs::read(&store_path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        // Une réception restée ouverte à la fermeture peut être reprise.
        for e in &mut store.history {
            if !e.phase.finished() {
                e.phase = Phase::Interrupted;
            }
        }
        let next_id = store.history.iter().map(|e| e.id).max().unwrap_or(0) + 1;
        Arc::new(Engine {
            name,
            network,
            rt: Handle::current(),
            store: Mutex::new(store),
            store_path,
            default_dir,
            transfers: Mutex::default(),
            next_id: AtomicU64::new(next_id),
            revision: AtomicU64::new(1),
            receiving: Mutex::default(),
            receiver: OnceCell::new(),
        })
    }

    pub(crate) async fn receiver(&self) -> io::Result<Endpoint> {
        self.receiver
            .get_or_try_init(|| bind(&self.network, None))
            .await
            .cloned()
    }

    fn add(&self, incoming: bool, code: String, phase: Phase) -> Arc<Transfer> {
        let t = Arc::new(Transfer {
            id: self.next_id.fetch_add(1, Ordering::SeqCst),
            incoming,
            created: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            info: Mutex::new(Info {
                phase,
                peer: String::new(),
                code,
                label: String::new(),
                preview: Vec::new(),
                count: 0,
                total: 0,
                error: String::new(),
                online: false,
                folder: None,
            }),
            done: Arc::default(),
            control: watch::Sender::new(Control::Run),
            decision: watch::Sender::new(None),
            conn: Mutex::new(None),
            sample: Mutex::new((Instant::now(), 0, 0.0)),
        });
        self.transfers.lock().unwrap().push(t.clone());
        t
    }

    pub fn get(&self, id: u64) -> Option<Arc<Transfer>> {
        self.transfers
            .lock()
            .unwrap()
            .iter()
            .find(|t| t.id == id)
            .cloned()
    }

    /// Crée un partage et son code. La suite se passe en arrière-plan.
    pub fn share(self: &Arc<Self>, paths: Vec<PathBuf>) -> io::Result<Arc<Transfer>> {
        if paths.is_empty() {
            return Err(crate::files::invalid("aucun fichier à envoyer"));
        }
        let t = self.add(false, code::generate()?, Phase::Preparing);
        self.rt.spawn(send::run(self.clone(), t.clone(), paths));
        Ok(t)
    }

    /// Rejoint un partage à partir de son code.
    pub fn join(self: &Arc<Self>, input: &str) -> io::Result<Arc<Transfer>> {
        let code = code::normalize(input)
            .ok_or_else(|| crate::files::invalid("Un code compte 10 caractères"))?;
        let busy = self
            .transfers
            .lock()
            .unwrap()
            .iter()
            .any(|t| t.info().code == code && !t.phase().finished());
        if busy {
            return Err(crate::files::invalid("Ce code est déjà ouvert"));
        }
        let t = self.add(true, code, Phase::Connecting);
        self.rt.spawn(receive::run(self.clone(), t.clone()));
        Ok(t)
    }

    pub fn decide(&self, id: u64, accept: bool) {
        if let Some(t) = self.get(id) {
            t.decision.send_replace(Some(accept));
        }
    }

    pub fn control(&self, id: u64, control: Control) {
        let Some(t) = self.get(id) else { return };
        // Une annulation est définitive.
        if !t.phase().finished() && t.control() != Control::Cancel {
            t.control.send_replace(control);
        }
    }

    pub fn download_dir(&self) -> PathBuf {
        let store = self.store.lock().unwrap();
        store.download_dir.clone().unwrap_or(self.default_dir.clone())
    }

    pub fn set_download_dir(&self, dir: PathBuf) {
        self.store.lock().unwrap().download_dir = Some(dir);
        self.save();
    }

    /// Note l'état d'un transfert dans l'historique.
    pub(crate) fn record(&self, t: &Transfer) {
        let info = t.info();
        if info.count == 0 {
            // Un échec précoce reste visible dans la liste sans être enregistré.
            self.revision.fetch_add(1, Ordering::SeqCst);
            return;
        }
        let resumable = t.incoming && (info.phase == Phase::Interrupted || !info.phase.finished());
        let entry = Entry {
            id: t.id,
            incoming: t.incoming,
            created: t.created,
            peer: info.peer,
            label: info.label,
            total: info.total,
            phase: info.phase,
            error: info.error,
            code: resumable.then_some(info.code),
            folder: info.folder,
        };
        {
            let mut store = self.store.lock().unwrap();
            // Reprendre une réception remplace son ancienne ligne.
            store.history.retain(|e| {
                e.id != entry.id && !(e.code.is_some() && e.code == entry.code)
            });
            store.history.insert(0, entry);
            store.history.truncate(MAX_HISTORY);
        }
        self.save();
    }

    fn save(&self) {
        self.revision.fetch_add(1, Ordering::SeqCst);
        let store = self.store.lock().unwrap();
        let result = serde_json::to_vec(&*store)
            .map_err(io::Error::from)
            .and_then(|bytes| {
                if let Some(parent) = self.store_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                let tmp = self.store_path.with_extension("tmp");
                fs::write(&tmp, bytes)?;
                fs::rename(tmp, &self.store_path)
            });
        if let Err(e) = result {
            eprintln!("historique non enregistré : {e}");
        }
    }

    /// Retire un transfert terminé de la liste et de l'historique.
    pub fn remove(&self, id: u64) {
        self.transfers
            .lock()
            .unwrap()
            .retain(|t| t.id != id || !t.phase().finished());
        self.store
            .lock()
            .unwrap()
            .history
            .retain(|e| e.id != id || !e.phase.finished());
        self.save();
    }

    pub fn clear_history(&self) {
        self.transfers
            .lock()
            .unwrap()
            .retain(|t| !t.phase().finished());
        self.store
            .lock()
            .unwrap()
            .history
            .retain(|e| !e.phase.finished());
        self.save();
    }

    pub fn snapshot(&self, seen: u64) -> Snapshot {
        // Lue avant les données : au pire la page les redemande.
        let revision = self.revision.load(Ordering::SeqCst);
        let live: Vec<Arc<Transfer>> = self.transfers.lock().unwrap().clone();
        let transfers: Vec<View> = live
            .iter()
            .filter(|t| !t.phase().finished())
            .map(|t| {
                let info = t.info();
                let done = t.done.load(Ordering::Relaxed);
                let speed = t.speed();
                let eta = (speed > 1.0)
                    .then(|| (info.total.saturating_sub(done) as f64 / speed).ceil() as u64);
                View {
                    id: t.id,
                    incoming: t.incoming,
                    created: t.created,
                    info,
                    done,
                    speed,
                    eta,
                    relayed: t.relayed(),
                }
            })
            .collect();
        let history = (seen != revision).then(|| self.history(&live));
        Snapshot {
            name: self.name.clone(),
            download_dir: self.download_dir(),
            transfers,
            revision,
            history,
        }
    }

    pub fn entries(&self) -> Vec<Entry> {
        let live = self.transfers.lock().unwrap().clone();
        self.history(&live)
    }

    fn history(&self, live: &[Arc<Transfer>]) -> Vec<Entry> {
        let mut history = self.store.lock().unwrap().history.clone();
        history.retain(|e| e.phase.finished());
        // Les échecs sans liste de fichiers ne sont pas enregistrés, mais restent visibles.
        for t in live {
            let info = t.info();
            if info.phase.finished() && info.count == 0 {
                history.insert(
                    0,
                    Entry {
                        id: t.id,
                        incoming: t.incoming,
                        created: t.created,
                        peer: String::new(),
                        error: info.error,
                        label: info.code,
                        total: 0,
                        phase: info.phase,
                        code: None,
                        folder: None,
                    },
                );
            }
        }
        history
    }

    /// Vrai tant qu'un transfert ou un partage est ouvert.
    pub fn busy(&self) -> bool {
        self.transfers
            .lock()
            .unwrap()
            .iter()
            .any(|t| !t.phase().finished())
    }

    /// Ferme proprement les connexions avant de quitter.
    pub async fn shutdown(&self) {
        let live: Vec<Arc<Transfer>> = self.transfers.lock().unwrap().clone();
        for t in live.iter().filter(|t| !t.phase().finished()) {
            t.close(wire::ERROR);
        }
        if let Some(endpoint) = self.receiver.get() {
            let _ = tokio::time::timeout(Duration::from_secs(2), endpoint.close()).await;
        }
    }
}
