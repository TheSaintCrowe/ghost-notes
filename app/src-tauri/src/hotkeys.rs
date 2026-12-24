use crate::overlay::{send, Command};
use crate::store::Hotkeys;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Action {
    NoteHere,
    QuickNote,
    ToggleAll,
    ToggleGhost,
}

impl Action {
    const ALL: [Action; 4] = [Action::NoteHere, Action::QuickNote, Action::ToggleAll, Action::ToggleGhost];

    fn id(self) -> &'static str {
        match self {
            Action::NoteHere => "noteHere",
            Action::QuickNote => "quickNote",
            Action::ToggleAll => "toggleAll",
            Action::ToggleGhost => "toggleGhost",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Action::NoteHere => "Note on this app",
            Action::QuickNote => "Note for any app",
            Action::ToggleAll => "Hide or show notes",
            Action::ToggleGhost => "Click through notes",
        }
    }

    fn combo(self, keys: &Hotkeys) -> &str {
        match self {
            Action::NoteHere => &keys.note_here,
            Action::QuickNote => &keys.quick_note,
            Action::ToggleAll => &keys.toggle_all,
            Action::ToggleGhost => &keys.toggle_ghost,
        }
    }

    fn command(self) -> Command {
        match self {
            Action::NoteHere => Command::AddNoteToCurrentApp,
            Action::QuickNote => Command::OpenQuickNote,
            Action::ToggleAll => Command::ToggleAllNotes,
            Action::ToggleGhost => Command::ToggleClickThrough,
        }
    }
}

static ACTIVE: Mutex<Vec<(u32, Action)>> = Mutex::new(Vec::new());
static REFUSED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static PAUSED: AtomicBool = AtomicBool::new(false);

fn works_alone(key: Code) -> bool {
    use Code::*;
    matches!(key, F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12 | Pause | ScrollLock)
}

fn parse(combo: &str) -> Result<Shortcut, String> {
    let names: Vec<&str> = combo
        .split('+')
        .map(|p| if p.trim().eq_ignore_ascii_case("win") { "Super" } else { p.trim() })
        .collect();
    let s = Shortcut::from_str(&names.join("+"))
        .map_err(|_| format!("\"{combo}\" can't be used as a shortcut"))?;
    let held = s.mods - Modifiers::SHIFT;
    if (held.is_empty() || s.mods == Modifiers::CONTROL) && !works_alone(s.key) {
        return Err(format!(
            "{combo} would get in the way of other programs. Use two of Ctrl, Shift, Alt and Win"
        ));
    }
    Ok(s)
}

pub fn check(keys: &Hotkeys) -> Result<(), String> {
    let mut seen: Vec<(u32, &str)> = Vec::new();
    for action in Action::ALL {
        let (label, combo) = (action.label(), action.combo(keys));
        if combo.is_empty() {
            continue;
        }
        let id = parse(combo)?.id();
        if let Some((_, other)) = seen.iter().find(|(i, _)| *i == id) {
            return Err(format!("\"{other}\" and \"{label}\" can't both use {combo}"));
        }
        seen.push((id, label));
    }
    Ok(())
}

pub fn register(app: &AppHandle, keys: &Hotkeys) -> Vec<String> {
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister_all();
    let (mut active, mut refused) = (Vec::new(), Vec::new());
    for action in Action::ALL {
        let combo = action.combo(keys);
        if combo.is_empty() {
            continue;
        }
        match parse(combo) {
            Ok(shortcut) if shortcuts.register(shortcut).is_ok() => active.push((shortcut.id(), action)),
            _ => refused.push(action.id().to_string()),
        }
    }
    *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) = active;
    *REFUSED.lock().unwrap_or_else(|e| e.into_inner()) = refused.clone();
    refused
}

pub fn refused() -> Vec<String> {
    REFUSED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn pause(app: &AppHandle, paused: bool, keys: &Hotkeys) {
    if PAUSED.swap(paused, Ordering::SeqCst) == paused {
        return;
    }
    if paused {
        let _ = app.global_shortcut().unregister_all();
    } else {
        register(app, keys);
    }
}

pub fn combo_changed(id: &str, before: &Hotkeys, after: &Hotkeys) -> bool {
    Action::ALL.iter().any(|action| action.id() == id && action.combo(before) != action.combo(after))
}

pub fn pressed(shortcut: &Shortcut) {
    let active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, action)) = active.iter().find(|(id, _)| *id == shortcut.id()) {
        send(action.command());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_are_checked() {
        assert!(check(&Hotkeys::default()).is_ok());
        let with = |c: &str| check(&Hotkeys { note_here: c.into(), ..Hotkeys::default() });
        assert!(with("").is_ok() && with("F9").is_ok() && with("Win+Shift+N").is_ok());
        for bad in ["N", "Shift+N", "Ctrl+C", "Ctrl+Alt", "Ctrl+Alt+Nope"] {
            assert!(with(bad).is_err(), "{bad}");
        }
        let both = with("Alt+Ctrl+Q").unwrap_err();
        assert!(both.contains("this app") && both.contains("any app"), "{both}");
    }
}
