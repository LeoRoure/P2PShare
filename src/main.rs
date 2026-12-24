// Pas de fenêtre console pour la version distribuée.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod update;

use std::path::PathBuf;
use std::sync::Arc;

use p2pshare::engine::{Control, Engine, Network, Snapshot};
use serde::Serialize;
use tauri::{Manager, RunEvent, State};
use tauri_plugin_dialog::DialogExt;

type App<'a> = State<'a, Arc<Engine>>;

#[tauri::command]
fn snapshot(engine: App, seen: u64) -> Snapshot {
    engine.snapshot(seen)
}

#[tauri::command]
fn share(engine: App, paths: Vec<PathBuf>) -> Result<(), String> {
    engine.share(paths).map(drop).map_err(|e| e.to_string())
}

#[tauri::command]
fn join(engine: App, code: String) -> Result<(), String> {
    engine.join(&code).map(drop).map_err(|e| e.to_string())
}

#[tauri::command]
fn decide(engine: App, id: u64, accept: bool) {
    engine.decide(id, accept)
}

#[tauri::command]
fn control(engine: App, id: u64, action: &str) {
    let control = match action {
        "pause" => Control::Pause,
        "resume" => Control::Run,
        "cancel" => Control::Cancel,
        _ => return,
    };
    engine.control(id, control)
}

#[tauri::command]
fn remove(engine: App, id: u64) {
    engine.remove(id)
}

#[tauri::command]
fn clear_history(engine: App) {
    engine.clear_history()
}

#[derive(Serialize)]
struct Picked {
    path: PathBuf,
    name: String,
    is_dir: bool,
    size: Option<u64>,
}

fn describe_one(path: PathBuf) -> Option<Picked> {
    let meta = std::fs::metadata(&path).ok()?;
    Some(Picked {
        name: path.file_name()?.to_string_lossy().into_owned(),
        is_dir: meta.is_dir(),
        size: meta.is_file().then_some(meta.len()),
        path,
    })
}

#[tauri::command]
fn describe(paths: Vec<PathBuf>) -> Vec<Picked> {
    paths.into_iter().filter_map(describe_one).collect()
}

// Les boîtes de dialogue bloquent : ces commandes tournent hors du fil principal.
#[tauri::command(async)]
fn pick(app: tauri::AppHandle, folder: bool) -> Vec<Picked> {
    let dialog = app.dialog().file();
    let chosen = if folder {
        dialog.blocking_pick_folders()
    } else {
        dialog.blocking_pick_files()
    };
    chosen
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .filter_map(describe_one)
        .collect()
}

#[tauri::command(async)]
fn choose_download_dir(app: tauri::AppHandle, engine: App) {
    if let Some(dir) = app.dialog().file().blocking_pick_folder()
        && let Ok(dir) = dir.into_path()
    {
        engine.set_download_dir(dir);
    }
}

/// N'ouvre que des dossiers connus de l'application, jamais un chemin venu de la page.
#[tauri::command]
fn open_folder(engine: App, id: Option<u64>) -> Result<(), String> {
    let dir = id
        .and_then(|id| {
            engine
                .entries()
                .into_iter()
                .find(|e| e.id == id)
                .and_then(|e| e.folder)
        })
        .unwrap_or_else(|| engine.download_dir());
    std::fs::create_dir_all(&dir)
        .and_then(|_| std::process::Command::new("explorer").arg(&dir).spawn())
        .map(drop)
        .map_err(|e| e.to_string())
}

fn main() {
    let mut builder = tauri::Builder::default();
    // Une seule fenêtre : un second lancement ramène la première devant. Ce module doit
    // rester le premier. Les essais isolés (P2PSHARE_HOME) peuvent en ouvrir plusieurs.
    if std::env::var_os("P2PSHARE_HOME").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }));
    }
    let app = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::Pending::default())
        .setup(|app| {
            // P2PSHARE_HOME isole réglages et réceptions (mode portable, essais).
            let (data, downloads) = match std::env::var_os("P2PSHARE_HOME") {
                Some(home) => {
                    let home = PathBuf::from(home);
                    (home.clone(), home.join("reçus"))
                }
                None => (
                    app.path().app_data_dir()?,
                    dirs::download_dir().unwrap_or_else(|| PathBuf::from(".")),
                ),
            };
            let name = hostname::get()
                .map(|h| h.to_string_lossy().into_owned())
                .unwrap_or_else(|_| "Mon PC".into());
            let engine = tauri::async_runtime::block_on(async {
                Engine::new(data, downloads, name, Network::Internet)
            });
            app.manage(engine);
            if let Some(window) = app.get_webview_window("main")
                && matches!(window.theme(), Ok(tauri::Theme::Dark))
            {
                window.set_background_color(Some(tauri::window::Color(20, 21, 24, 255)))?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            share,
            join,
            decide,
            control,
            remove,
            clear_history,
            describe,
            pick,
            choose_download_dir,
            open_folder,
            update::check_update,
            update::install_update
        ])
        .build(tauri::generate_context!())
        .expect("impossible de démarrer l'application");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            let engine = handle.state::<Arc<Engine>>().inner().clone();
            tauri::async_runtime::block_on(engine.shutdown());
        }
    });
}
