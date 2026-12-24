//! Transferts réels entre deux moteurs, sur ce PC et sans Internet.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use iroh::Endpoint;
use iroh::address_lookup::memory::MemoryLookup;
use iroh::endpoint::presets;
use p2pshare::engine::{Content, Control, Engine, Network, Phase, Transfer};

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

#[tokio::test(flavor = "multi_thread")]
async fn sends_text_without_writing_it_to_disk() {
    let tmp = tempfile::tempdir().unwrap();
    let (a, b) = isolated(tmp.path());
    let out = a.open(Content::Text("mot-de-passe-wifi-123".into()), false).unwrap();
    phase(&out, Phase::Waiting).await;
    let inc = b.join(&out.info().code).unwrap();
    phase(&inc, Phase::Consent).await;
    assert!(b.texts().is_empty(), "rien avant l'accord");
    b.decide(inc.id, true);
    phase(&inc, Phase::Done).await;
    phase(&out, Phase::Done).await;
    assert_eq!(b.texts()[0].text, "mot-de-passe-wifi-123");
    wait("historique", || !b.entries().is_empty()).await;
    for side in ["a", "b"] {
        let saved = fs::read_to_string(tmp.path().join(format!("data-{side}/p2pshare.json"))).unwrap();
        assert!(!saved.contains("mot-de-passe"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_code_serves_several_recipients() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("x.bin");
    let data = pattern(3_000_000);
    fs::write(&file, &data).unwrap();
    let lookup = MemoryLookup::new();
    let (a, b) = pair(tmp.path(), Network::Isolated(lookup.clone()));
    let c = Engine::new(tmp.path().join("data-c"), tmp.path().join("dl-c"), "c".into(), Network::Isolated(lookup));
    let out = a.open(Content::Files(vec![file]), true).unwrap();
    phase(&out, Phase::Waiting).await;
    for (engine, dir) in [(&b, "dl-b"), (&c, "dl-c")] {
        let inc = engine.join(&out.info().code).unwrap();
        phase(&inc, Phase::Consent).await;
        engine.decide(inc.id, true);
        phase(&inc, Phase::Done).await;
        assert_eq!(fs::read(tmp.path().join(dir).join("x.bin")).unwrap(), data);
    }
    assert_eq!(out.info().recipients, 2);
    assert_eq!(out.phase(), Phase::Waiting);
    wait("historique", || a.entries().len() == 2).await;
    a.control(out.id, Control::Cancel);
    phase(&out, Phase::Cancelled).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn paired_devices_send_without_typing_a_code() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("x.txt");
    fs::write(&file, "bonjour").unwrap();
    let (a, b) = isolated(tmp.path());

    let out = a.open(Content::Pairing, false).unwrap();
    phase(&out, Phase::Waiting).await;
    let inc = b.join(&out.info().code).unwrap();
    phase(&inc, Phase::Consent).await;
    assert!(a.devices().is_empty() && b.devices().is_empty());
    b.decide(inc.id, true);
    phase(&out, Phase::Done).await;
    wait("appairage", || a.devices().len() == 1 && b.devices().len() == 1).await;
    assert_eq!(a.devices()[0].name, "b");
    assert_eq!(b.devices()[0].name, "a");

    tokio::time::sleep(Duration::from_millis(500)).await;
    let out = a.send_to(Content::Files(vec![file.clone()]), &a.devices()[0].id).unwrap();
    wait("invitation", || out.info().reached.is_some()).await;
    assert_eq!(out.info().reached, Some(true));
    let mut invited = 0;
    wait("demande chez b", || {
        let waiting = b.snapshot(0).transfers;
        invited = waiting.iter().find(|t| t.info.phase == Phase::Consent).map_or(0, |t| t.id);
        invited != 0
    })
    .await;
    b.decide(invited, true);
    phase(&out, Phase::Done).await;

    // Un appareil oublié n'est plus écouté.
    b.forget(&b.devices()[0].id);
    let out = a.send_to(Content::Files(vec![file]), &a.devices()[0].id).unwrap();
    wait("refus", || out.info().reached.is_some()).await;
    assert_eq!(out.info().reached, Some(false));
    assert!(b.snapshot(0).transfers.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_upload_limit_is_respected() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("x.bin");
    fs::write(&file, pattern(3_000_000)).unwrap();
    let (a, b) = isolated(tmp.path());
    a.set_limit(2_000_000);
    let (_out, inc) = offer(&a, &b, vec![file]).await;
    let start = Instant::now();
    b.decide(inc.id, true);
    phase(&inc, Phase::Done).await;
    assert!(start.elapsed() > Duration::from_millis(1200), "{:?}", start.elapsed());
}
