//! Mise à jour depuis les releases GitHub. Le paquet n'est installé que si sa
//! signature correspond à la clé publique inscrite dans l'application.

use std::sync::{Arc, Mutex};

use p2pshare::engine::Engine;
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

#[derive(Serialize)]
pub struct Status {
    current: String,
    available: Option<String>,
    /// Version Store : l'interface masque alors le bouton.
    store: bool,
}

#[tauri::command]
pub async fn check_update(app: AppHandle, pending: State<'_, Pending>) -> Result<Status, String> {
    let current = app.package_info().version.to_string();
    if cfg!(feature = "store") {
        return Ok(Status {
            current,
            available: None,
            store: true,
        });
    }
    let found = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;
    let status = Status {
        current,
        store: false,
        available: found.as_ref().map(|u| u.version.clone()),
    };
    *pending.0.lock().unwrap() = found;
    Ok(status)
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    engine: State<'_, Arc<Engine>>,
    pending: State<'_, Pending>,
) -> Result<(), String> {
    if engine.busy() {
        return Err("Terminez ou annulez les transferts en cours avant de mettre à jour".into());
    }
    let update = pending.0.lock().unwrap().clone();
    let update = update.ok_or("Aucune mise à jour à installer")?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    app.restart()
}
