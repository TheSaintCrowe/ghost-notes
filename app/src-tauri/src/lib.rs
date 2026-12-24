mod apps;
mod commands;
mod foreground;
mod hotkeys;
mod native_window;
mod overlay;
mod placement;
mod store;
mod system;
mod win32;

use overlay::{send, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use store::Store;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use tauri_plugin_global_shortcut::ShortcutState;

static QUITTING: AtomicBool = AtomicBool::new(false);

pub fn quit(app: &AppHandle) {
    QUITTING.store(true, Ordering::SeqCst);
    app.exit(0);
}

fn make_tray(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::with_items(
        app,
        &[
            &item("quick", "New note for any app")?,
            &item("toggle", "Hide or show notes")?,
            &PredefinedMenuItem::separator(app)?,
            &item("open", "Open Ghost Notes")?,
            &item("settings", "Settings")?,
            &PredefinedMenuItem::separator(app)?,
            &item("quit", "Quit")?,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id("tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Ghost Notes")
        .on_tray_icon_event(|_, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                send(Command::OpenMainWindow("notes"));
            }
        })
        .on_menu_event(|app, event| match event.id.as_ref() {
            "quick" => send(Command::OpenQuickNote),
            "toggle" => send(Command::ToggleAllNotes),
            "open" => send(Command::OpenMainWindow("notes")),
            "settings" => send(Command::OpenMainWindow("settings")),
            "quit" => quit(app),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn run() {
    if !system::claim_single_instance() {
        return;
    }
    let store = match Store::open(store::data_dir()) {
        Ok(store) => Arc::new(store),
        Err(e) => return system::show_warning(&format!("Your notes are safe, but another program is using them right now.\n\n{e}\n\nTry again in a minute.")),
    };
    let app = tauri::Builder::default()
        .manage(store.clone())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|_, shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        hotkeys::pressed(shortcut);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let settings = store.settings();
            hotkeys::register(app.handle(), &settings.hotkeys);
            make_tray(app.handle())?;
            let handle = app.handle().clone();
            system::listen_for_quit(move || quit(&handle));
            overlay::start(app.handle().clone(), store.clone());
            let background = std::env::args().any(|a| a == "--background");
            if !background && !settings.start_hidden {
                send(Command::OpenMainWindow("notes"));
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let Some(id) = window.label().strip_prefix("note-") {
                if matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
                    send(Command::NoteMoved(id.to_string()));
                }
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    send(Command::DismissNote(id.to_string()));
                }
            } else if window.label() == "main" && matches!(event, WindowEvent::Destroyed) {
                let app = window.app_handle();
                hotkeys::pause(app, false, &app.state::<Arc<Store>>().settings().hotkeys);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::change_note,
            commands::add_note,
            commands::delete_note,
            commands::put_note_away,
            commands::list_apps,
            commands::app_icon,
            commands::pick_exe,
            commands::save_settings,
            commands::pause_hotkeys,
            commands::add_app,
            commands::forget_apps,
            commands::save_backup,
            commands::load_backup,
            commands::toggle_all,
            commands::close_quick,
            commands::quit,
        ])
        .build(tauri::generate_context!())
        .expect("Ghost Notes could not start");
    app.run(|_, event| {
        if let RunEvent::ExitRequested { api, .. } = event {
            if !QUITTING.load(Ordering::SeqCst) {
                api.prevent_exit();
            }
        }
    });
}
