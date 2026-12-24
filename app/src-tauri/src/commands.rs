use crate::overlay::{self, send, Command};
use crate::store::{write_json, App, Data, Line, Note, NotePatch, Settings, Store};
use crate::{apps, hotkeys, system};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

type SharedStore<'a> = State<'a, Arc<Store>>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    data: Data,
    settings: Settings,
    refused_hotkeys: Vec<String>,
    all_hidden: bool,
    version: &'static str,
}

#[tauri::command]
pub fn get_state(store: SharedStore) -> AppState {
    AppState {
        data: store.read(|d| d.clone()),
        settings: store.settings(),
        refused_hotkeys: hotkeys::refused(),
        all_hidden: overlay::all_hidden(),
        version: env!("CARGO_PKG_VERSION"),
    }
}

fn notify_changed(app: &AppHandle, from: &WebviewWindow) {
    let _ = app.emit("changed", from.label());
    send(Command::RefreshNotes);
}

#[tauri::command]
pub fn change_note(
    app: AppHandle,
    window: WebviewWindow,
    store: SharedStore,
    id: String,
    patch: NotePatch,
) -> Result<Note, String> {
    let note = store.change(|d| d.change_note(&id, patch))??;
    notify_changed(&app, &window);
    Ok(note)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewNote {
    app: App,
    lines: Vec<Line>,
    checklist: bool,
    color: String,
    once: bool,
}

#[tauri::command]
pub fn add_note(
    app: AppHandle,
    window: WebviewWindow,
    store: SharedStore,
    note: NewNote,
) -> Result<Note, String> {
    if note.app.id.is_empty() {
        return Err("Pick an app first".into());
    }
    let set = store.settings();
    let made = store.change(|d| {
        d.remember_app(note.app.clone());
        let new = d.add_note(Note {
            app_id: note.app.id.clone(),
            checklist: note.checklist,
            color: note.color,
            once: note.once,
            font_size: set.default_font_size,
            opacity: set.default_opacity,
            ..Note::default()
        });
        d.change_note(&new.id, NotePatch { lines: Some(note.lines), ..NotePatch::default() })
    })??;
    notify_changed(&app, &window);
    Ok(made)
}

#[tauri::command]
pub fn delete_note(
    app: AppHandle,
    window: WebviewWindow,
    store: SharedStore,
    id: String,
) -> Result<(), String> {
    store.change(|d| d.notes.retain(|n| n.id != id))?;
    notify_changed(&app, &window);
    Ok(())
}

#[tauri::command]
pub fn put_note_away(id: String) {
    send(Command::DismissNote(id));
}

async fn in_background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_apps(store: SharedStore<'_>) -> Result<Vec<apps::AppChoice>, String> {
    let known = store.read(|d| d.apps.values().cloned().collect());
    in_background(move || apps::list_choices(known)).await
}

#[tauri::command]
pub async fn app_icon(exe: String) -> Result<Option<String>, String> {
    in_background(move || apps::icon(&exe)).await
}

#[tauri::command]
pub async fn pick_exe(window: WebviewWindow) -> Result<Option<App>, String> {
    in_background(move || {
        let file = window
            .dialog()
            .file()
            .set_parent(&window)
            .add_filter("Programs", &["exe"])
            .blocking_pick_file()?;
        let path = file.into_path().ok()?;
        Some(apps::from_exe(&path.to_string_lossy(), None))
    })
    .await
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    window: WebviewWindow,
    store: SharedStore,
    next: Settings,
) -> Result<Settings, String> {
    let before = store.settings();
    let new_keys = next.hotkeys != before.hotkeys;
    if new_keys {
        hotkeys::check(&next.hotkeys)?;
        let refused = hotkeys::register(&app, &next.hotkeys);
        if refused.iter().any(|id| hotkeys::combo_changed(id, &before.hotkeys, &next.hotkeys)) {
            hotkeys::register(&app, &before.hotkeys);
            return Err("That shortcut is already used by another program".into());
        }
    }
    if next.start_with_windows != before.start_with_windows {
        system::start_with_windows(next.start_with_windows)?;
    }
    let saved = store.save_settings(next)?;
    notify_changed(&app, &window);
    Ok(saved)
}

#[tauri::command]
pub fn pause_hotkeys(app: AppHandle, store: SharedStore, paused: bool) {
    hotkeys::pause(&app, paused, &store.settings().hotkeys);
}

#[tauri::command]
pub fn add_app(store: SharedStore, known: App) -> Result<(), String> {
    store.change(|d| d.remember_app(known))
}

#[tauri::command]
pub fn forget_apps(app: AppHandle, window: WebviewWindow, store: SharedStore) -> Result<(), String> {
    store.change(|d| d.forget_unused_apps())?;
    notify_changed(&app, &window);
    Ok(())
}

#[tauri::command]
pub async fn save_backup(window: WebviewWindow, store: SharedStore<'_>) -> Result<bool, String> {
    let data = store.read(|d| d.clone());
    in_background(move || {
        let name = format!("Ghost Notes {}.json", chrono::Local::now().format("%Y-%m-%d"));
        let file = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_file_name(name)
            .add_filter("Backup", &["json"])
            .blocking_save_file();
        match file.and_then(|f| f.into_path().ok()) {
            Some(path) => write_json(&path, &data).map(|_| true),
            None => Ok(false),
        }
    })
    .await?
}

#[tauri::command]
pub async fn load_backup(
    app: AppHandle,
    window: WebviewWindow,
    store: SharedStore<'_>,
) -> Result<Option<usize>, String> {
    let store = store.inner().clone();
    in_background(move || {
        let picked =
            window.dialog().file().set_parent(&window).add_filter("Backup", &["json"]).blocking_pick_file();
        let Some(path) = picked.and_then(|f| f.into_path().ok()) else { return Ok(None) };
        let text = std::fs::read(path).map_err(|e| format!("Could not read it: {e}"))?;
        let data =
            serde_json::from_slice::<Data>(&text).map_err(|_| "That file isn't a Ghost Notes backup")?;
        let added = store.change(|d| d.add_backup(data))?;
        notify_changed(&app, &window);
        Ok(Some(added))
    })
    .await?
}

#[tauri::command]
pub fn toggle_all() {
    send(Command::ToggleAllNotes);
}

#[tauri::command]
pub fn close_quick() {
    send(Command::CloseQuickNote);
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    crate::quit(&app);
}
