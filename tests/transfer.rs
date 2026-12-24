//! Transferts réels entre deux moteurs, sur ce PC et sans Internet.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use iroh::Endpoint;
use iroh::address_lookup::memory::MemoryLookup;
use iroh::endpoint::presets;
use p2pshare::engine::{Control, Engine, Network, Phase, Transfer};

fn pair(tmp: &Path, network: Network) -> (Arc<Engine>, Arc<Engine>) {
    let engine = |name: &str| {
        Engine::new(
            tmp.join(format!("data-{name}")),
            tmp.join(format!("dl-{name}")),
            name.into(),
            network.clone(),
        )
    };
    (engine("a"), engine("b"))
}

fn isolated(tmp: &Path) -> (Arc<Engine>, Arc<Engine>) {
    pair(tmp, Network::Isolated(MemoryLookup::new()))
}

async fn wait(what: &str, mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(60), "délai : {what}");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

async fn phase(t: &Transfer, wanted: Phase) {
    let start = Instant::now();
    while t.phase() != wanted {
        let info = t.info();
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "attendu {wanted:?}, obtenu {:?} {}",
            info.phase,
            info.error
        );
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

/// Partage puis rejoint, jusqu'à la demande de consentement.
async fn offer(a: &Arc<Engine>, b: &Arc<Engine>, paths: Vec<PathBuf>) -> (Arc<Transfer>, Arc<Transfer>) {
    let out = a.share(paths).unwrap();
    phase(&out, Phase::Waiting).await;
    let inc = b.join(&out.info().code).unwrap();
    phase(&inc, Phase::Consent).await;
    (out, inc)
}

#[tokio::test(flavor = "multi_thread")]
async fn sends_folders_without_overwriting_and_keeps_history() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    fs::create_dir_all(src.join("album/sous")).unwrap();
    let big = pattern(5_000_000);
    fs::write(src.join("gros.bin"), &big).unwrap();
    fs::write(src.join("vide.txt"), b"").unwrap();
    fs::write(src.join("album/sous/é.txt"), "bonjour").unwrap();
    let (a, b) = isolated(tmp.path());
    let dest = tmp.path().join("dl-b");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("gros.bin"), "ancien").unwrap();

    let paths = ["gros.bin", "vide.txt", "album"].map(|p| src.join(p)).to_vec();
    let (out, inc) = offer(&a, &b, paths).await;
    assert_eq!(inc.info().count, 3);
    b.decide(inc.id, true);
    phase(&inc, Phase::Done).await;
    phase(&out, Phase::Done).await;

    assert_eq!(fs::read(dest.join("gros.bin")).unwrap(), b"ancien");
    assert_eq!(fs::read(dest.join("gros (1).bin")).unwrap(), big);
    #[cfg(windows)]
    assert!(
        fs::read_to_string(dest.join("album/sous/é.txt:Zone.Identifier"))
            .unwrap()
            .contains("ZoneId=3")
    );
    assert_eq!(fs::read_to_string(dest.join("album/sous/é.txt")).unwrap(), "bonjour");
    assert!(!dest.join(".p2pshare-partial").exists());
    wait("historique", || !b.entries().is_empty()).await;
    assert_eq!(b.entries()[0].phase, Phase::Done);
    assert!(b.entries()[0].code.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn pause_on_each_side_then_resume() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("video.bin");
    let data = pattern(60_000_000);
    fs::write(&file, &data).unwrap();
    let (a, b) = isolated(tmp.path());
    let (out, inc) = offer(&a, &b, vec![file]).await;
    b.decide(inc.id, true);

    wait("début", || inc.done.load(Ordering::Relaxed) > 0).await;
    b.control(inc.id, Control::Pause);
    phase(&inc, Phase::Paused).await;
    phase(&out, Phase::PeerPaused).await;
    let partial = inc.done.load(Ordering::Relaxed);
    assert!(partial < data.len() as u64, "la pause est arrivée trop tard");
    b.control(inc.id, Control::Run);
    wait("reprise", || inc.done.load(Ordering::Relaxed) > partial).await;

    a.control(out.id, Control::Pause);
    phase(&out, Phase::Paused).await;
    if inc.phase() != Phase::Done {
        phase(&inc, Phase::PeerPaused).await;
        a.control(out.id, Control::Run);
    }
    phase(&inc, Phase::Done).await;
    assert_eq!(fs::read(tmp.path().join("dl-b/video.bin")).unwrap(), data);
}

#[tokio::test(flavor = "multi_thread")]
async fn resumes_after_both_apps_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("video.bin");
    let data = pattern(60_000_000);
    fs::write(&file, &data).unwrap();
    let lookup = MemoryLookup::new();
    let (a, b) = pair(tmp.path(), Network::Isolated(lookup.clone()));
    let (out, inc) = offer(&a, &b, vec![file.clone()]).await;
    b.decide(inc.id, true);
    wait("début", || inc.done.load(Ordering::Relaxed) > 1_000_000).await;
    b.control(inc.id, Control::Pause);
    phase(&inc, Phase::Paused).await;
    a.control(out.id, Control::Cancel);
    let partial = inc.done.load(Ordering::Relaxed);

    // Nouveaux moteurs, nouveau code, mêmes dossiers.
    let (a2, b2) = pair(tmp.path(), Network::Isolated(lookup));
    assert_eq!(b2.entries()[0].phase, Phase::Interrupted);
    let (_out, inc) = offer(&a2, &b2, vec![file]).await;
    b2.decide(inc.id, true);
    wait("reprise", || inc.done.load(Ordering::Relaxed) >= partial).await;
    phase(&inc, Phase::Done).await;
    assert_eq!(fs::read(tmp.path().join("dl-b/video.bin")).unwrap(), data);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_partial_file_is_detected() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("x.bin");
    fs::write(&file, pattern(100_000)).unwrap();
    let (a, b) = isolated(tmp.path());
    let (_out, inc) = offer(&a, &b, vec![file.clone()]).await;
    let entries: Vec<_> = p2pshare::files::collect(&[file])
        .unwrap()
        .into_iter()
        .map(|(_, e)| e)
        .collect();
    let staging = tmp
        .path()
        .join("dl-b/.p2pshare-partial")
        .join(p2pshare::files::content_id(&entries));
    fs::create_dir_all(&staging).unwrap();
    fs::write(staging.join("x.bin"), vec![0xFF; 50_000]).unwrap();
    b.decide(inc.id, true);
    phase(&inc, Phase::Failed).await;
    assert!(!tmp.path().join("dl-b/x.bin").exists());
    assert!(!staging.join("x.bin").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn refusal_and_cancel_reach_the_other_side() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("x.txt");
    fs::write(&file, "x").unwrap();
    let (a, b) = isolated(tmp.path());

    let (out, inc) = offer(&a, &b, vec![file.clone()]).await;
    b.decide(inc.id, false);
    phase(&inc, Phase::Rejected).await;
    phase(&out, Phase::Rejected).await;
    assert!(!tmp.path().join("dl-b/x.txt").exists());

    let (out, inc) = offer(&a, &b, vec![file]).await;
    a.control(out.id, Control::Cancel);
    phase(&out, Phase::Cancelled).await;
    phase(&inc, Phase::Cancelled).await;
}

/// Un voisin qui voit l'identifiant du partage, mais ne connaît pas le code.
#[tokio::test(flavor = "multi_thread")]
async fn knowing_the_share_id_is_not_enough() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("secret.txt");
    fs::write(&file, "secret").unwrap();
    let lookup = MemoryLookup::new();
    let (a, b) = pair(tmp.path(), Network::Isolated(lookup.clone()));
    let out = a.share(vec![file]).unwrap();
    phase(&out, Phase::Waiting).await;
    let id = p2pshare::code::derive(&out.info().code).unwrap().secret.public();

    let spy = Endpoint::builder(presets::Minimal)
        .address_lookup(lookup)
        .bind()
        .await
        .unwrap();
    for proof in [None, Some([0u8; 32])] {
        let conn = spy.connect(id, b"p2pshare/3").await.unwrap();
        let (mut tx, mut rx) = conn.open_bi().await.unwrap();
        let hello = match proof {
            Some(p) => serde_json::json!({ "name": "espion", "proof": p }),
            None => serde_json::json!({ "name": "espion" }),
        };
        let json = serde_json::to_vec(&hello).unwrap();
        tx.write_all(&(json.len() as u32).to_be_bytes()).await.unwrap();
        tx.write_all(&json).await.unwrap();
        let mut answer = [0u8; 1];
        let got = tokio::time::timeout(Duration::from_secs(30), rx.read(&mut answer))
            .await
            .expect("le partage doit fermer la connexion");
        assert!(!matches!(got, Ok(Some(_))), "rien ne doit être envoyé");
    }
    assert_eq!(out.phase(), Phase::Waiting);

    // Le vrai destinataire passe toujours.
    let inc = b.join(&out.info().code).unwrap();
    phase(&inc, Phase::Consent).await;
}

/// Passe par les serveurs publics d'iroh. À lancer à la main :
/// `cargo test --release -- --ignored --nocapture`
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn over_the_internet() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("x.bin");
    let data = pattern(20_000_000);
    fs::write(&file, &data).unwrap();
    let (a, b) = pair(tmp.path(), Network::Internet);
    let out = a.share(vec![file]).unwrap();
    wait("en ligne", || out.info().online).await;
    let start = Instant::now();
    let inc = b.join(&out.info().code).unwrap();
    phase(&inc, Phase::Consent).await;
    println!("connexion par code : {:?}", start.elapsed());
    let start = Instant::now();
    b.decide(inc.id, true);
    phase(&inc, Phase::Done).await;
    println!("20 Mo en {:?}", start.elapsed());
    assert_eq!(fs::read(tmp.path().join("dl-b/x.bin")).unwrap(), data);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn falls_back_to_the_relay() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("x.bin");
    let data = pattern(2_000_000);
    fs::write(&file, &data).unwrap();
    let (a, b) = pair(tmp.path(), Network::RelayOnly);
    let out = a.share(vec![file]).unwrap();
    wait("en ligne", || out.info().online).await;
    let inc = b.join(&out.info().code).unwrap();
    phase(&inc, Phase::Consent).await;
    let start = Instant::now();
    b.decide(inc.id, true);
    wait("route", || b.snapshot(0).transfers.first().is_none_or(|t| t.relayed == Some(true))).await;
    phase(&inc, Phase::Done).await;
    println!("2 Mo par relais en {:?}", start.elapsed());
    assert_eq!(fs::read(tmp.path().join("dl-b/x.bin")).unwrap(), data);
}

/// Mesure de débit, sans Internet : `cargo test --release bench -- --ignored --nocapture`
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn bench_large_and_small_files() {
    let tmp = tempfile::tempdir().unwrap();
    let large = tmp.path().join("grand.bin");
    fs::write(&large, pattern(1 << 30)).unwrap();
    let small = tmp.path().join("petits");
    fs::create_dir_all(&small).unwrap();
    for i in 0..4000 {
        fs::write(small.join(format!("{i}.txt")), pattern(4096)).unwrap();
    }
    let (a, b) = isolated(tmp.path());
    for (name, path) in [("1 Go en un fichier", large), ("4000 petits fichiers", small)] {
        let (_out, inc) = offer(&a, &b, vec![path]).await;
        let start = Instant::now();
        b.decide(inc.id, true);
        phase(&inc, Phase::Done).await;
        println!("BENCH {name} : {:.2} s", start.elapsed().as_secs_f64());
    }
}
