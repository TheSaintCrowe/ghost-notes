use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

pub const COLORS: [&str; 7] = ["ghost", "yellow", "green", "blue", "purple", "pink", "red"];
pub const MIN_SIZE: (f64, f64) = (160.0, 90.0);
const MAX_TEXT: usize = 200_000;
const MAX_REMEMBERED_APPS: usize = 150;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Line {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub right: bool,
    pub bottom: bool,
    pub dx: f64,
    pub dy: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Note {
    pub id: String,
    pub app_id: String,
    pub lines: Vec<Line>,
    pub checklist: bool,
    pub color: String,
    pub opacity: u8,
    pub ghost: bool,
    pub font_size: u8,
    pub width: f64,
    pub height: f64,
    pub place: Option<Place>,
    pub once: bool,
    pub done: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl Default for Note {
    fn default() -> Self {
        Self {
            id: String::new(),
            app_id: String::new(),
            lines: vec![Line::default()],
            checklist: false,
            color: "ghost".into(),
            opacity: 95,
            ghost: false,
            font_size: 14,
            width: 250.0,
            height: 190.0,
            place: None,
            once: false,
            done: false,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct App {
    pub id: String,
    pub name: String,
    pub exe: String,
    pub last_seen: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Hotkeys {
    pub note_here: String,
    pub quick_note: String,
    pub toggle_all: String,
    pub toggle_ghost: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            note_here: "Ctrl+Alt+N".into(),
            quick_note: "Ctrl+Alt+Q".into(),
            toggle_all: "Ctrl+Alt+H".into(),
            toggle_ghost: "Ctrl+Alt+G".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub hotkeys: Hotkeys,
    pub start_with_windows: bool,
    pub start_hidden: bool,
    pub fade: bool,
    pub hide_from_capture: bool,
    pub remember_apps: bool,
    pub look: String,
    pub default_color: String,
    pub default_font_size: u8,
    pub default_opacity: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkeys: Hotkeys::default(),
            start_with_windows: false,
            start_hidden: false,
            fade: true,
            hide_from_capture: false,
            remember_apps: true,
            look: "dark".into(),
            default_color: "ghost".into(),
            default_font_size: 14,
            default_opacity: 95,
        }
    }
}

impl Settings {
    pub fn cleaned(mut self) -> Self {
        if self.look != "paper" {
            self.look = "dark".into();
        }
        self.default_color = known_color(&self.default_color);
        self.default_font_size = self.default_font_size.clamp(10, 28);
        self.default_opacity = self.default_opacity.clamp(20, 100);
        self
    }
}

fn known_color(c: &str) -> String {
    COLORS.iter().find(|k| **k == c).unwrap_or(&COLORS[0]).to_string()
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotePatch {
    pub lines: Option<Vec<Line>>,
    pub checklist: Option<bool>,
    pub color: Option<String>,
    pub opacity: Option<u8>,
    pub ghost: Option<bool>,
    pub font_size: Option<u8>,
    pub once: Option<bool>,
    pub done: Option<bool>,
    pub app_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub notes: Vec<Note>,
    pub apps: BTreeMap<String, App>,
}

impl Data {
    pub fn note(&self, id: &str) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == id)
    }

    pub fn note_mut(&mut self, id: &str) -> Option<&mut Note> {
        self.notes.iter_mut().find(|n| n.id == id)
    }

    pub fn add_note(&mut self, mut note: Note) -> Note {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        note.id =
            format!("{}-{}", chrono::Local::now().timestamp_millis(), SEQ.fetch_add(1, Ordering::Relaxed));
        note.created_at = now();
        note.updated_at = note.created_at.clone();
        note.color = known_color(&note.color);
        self.notes.insert(0, note.clone());
        note
    }

    pub fn change_note(&mut self, id: &str, patch: NotePatch) -> Result<Note, String> {
        if let Some(app) = &patch.app_id {
            if !self.apps.contains_key(app) {
                return Err("That app isn't known".into());
            }
        }
        let note = self.note_mut(id).ok_or("This note doesn't exist anymore")?;
        if let Some(lines) = patch.lines {
            if lines.iter().map(|l| l.text.len()).sum::<usize>() > MAX_TEXT {
                return Err("That's too much text for one note".into());
            }
            note.lines = if lines.is_empty() { vec![Line::default()] } else { lines };
        }
        if let Some(v) = patch.checklist {
            note.checklist = v;
        }
        if let Some(v) = patch.color {
            note.color = known_color(&v);
        }
        if let Some(v) = patch.opacity {
            note.opacity = v.clamp(20, 100);
        }
        if let Some(v) = patch.ghost {
            note.ghost = v;
        }
        if let Some(v) = patch.font_size {
            note.font_size = v.clamp(10, 28);
        }
        if let Some(v) = patch.once {
            note.once = v;
        }
        if let Some(v) = patch.done {
            note.done = v;
        }
        if let Some(app) = patch.app_id {
            if note.app_id != app {
                note.app_id = app;
                note.place = None;
            }
        }
        note.updated_at = now();
        Ok(note.clone())
    }

    pub fn remember_app(&mut self, app: App) {
        let entry = self.apps.entry(app.id.clone()).or_insert_with(|| App {
            name: app.name.clone(),
            id: app.id.clone(),
            ..App::default()
        });
        if !app.exe.is_empty() {
            entry.exe = app.exe;
        }
        if !app.last_seen.is_empty() {
            entry.last_seen = app.last_seen;
        }
        while self.apps.len() > MAX_REMEMBERED_APPS {
            let used: Vec<&str> = self.notes.iter().map(|n| n.app_id.as_str()).collect();
            let oldest = self
                .apps
                .values()
                .filter(|a| !used.contains(&a.id.as_str()) && a.id != app.id)
                .min_by(|a, b| a.last_seen.cmp(&b.last_seen))
                .map(|a| a.id.clone());
            match oldest {
                Some(id) => self.apps.remove(&id),
                None => break,
            };
        }
    }

    pub fn rename_app(&mut self, old: &str, new: &str, exe: &str) {
        if old == new || self.apps.get(old).is_none_or(|a| !a.exe.eq_ignore_ascii_case(exe)) {
            return;
        }
        if let Some(app) = self.apps.remove(old) {
            self.apps.entry(new.to_string()).or_insert(App { id: new.to_string(), ..app });
        }
        for note in self.notes.iter_mut().filter(|n| n.app_id == old) {
            note.app_id = new.to_string();
        }
    }

    pub fn forget_unused_apps(&mut self) {
        let notes = &self.notes;
        self.apps.retain(|id, _| notes.iter().any(|n| n.app_id == *id));
    }

    pub fn add_backup(&mut self, other: Data) -> usize {
        let mut added = 0;
        for note in other.notes {
            if note.id.is_empty() || self.note(&note.id).is_some() {
                continue;
            }
            let Some(app) = other.apps.get(&note.app_id) else { continue };
            self.apps.entry(app.id.clone()).or_insert_with(|| app.clone());
            self.notes.push(Note { color: known_color(&note.color), ..note });
            added += 1;
        }
        added
    }
}

pub fn now() -> String {
    chrono::Local::now().to_rfc3339()
}

pub fn separate_profile() -> Option<PathBuf> {
    std::env::var_os("GHOSTNOTES_DATA_DIR").map(PathBuf::from).filter(|p| p.is_absolute())
}

pub fn data_dir() -> PathBuf {
    separate_profile()
        .unwrap_or_else(|| dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")).join("GhostNotes"))
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let write = || -> std::io::Result<()> {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(&text)?;
        file.sync_all()?;
        drop(file);
        for _ in 0..4 {
            if fs::rename(&tmp, path).is_ok() {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        fs::rename(&tmp, path)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Could not save {}: {}", path.display(), e)
    })
}

fn read_json<T: for<'a> Deserialize<'a>>(path: &Path) -> Result<Option<T>, String> {
    let mut tries = 0;
    let text = loop {
        match fs::read(path) {
            Ok(text) => break text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) if tries == 25 => return Err(format!("Could not read {}: {}", path.display(), e)),
            Err(_) => tries += 1,
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    };
    Ok(match serde_json::from_slice(&text) {
        Ok(v) => Some(v),
        Err(_) => {
            let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
            let _ = fs::rename(path, path.with_extension(format!("broken-{stamp}.json")));
            None
        }
    })
}

pub struct Store {
    dir: PathBuf,
    pub data: Mutex<Data>,
    pub settings: Mutex<Settings>,
}

impl Store {
    pub fn open(dir: PathBuf) -> Result<Self, String> {
        let _ = fs::create_dir_all(&dir);
        let notes = dir.join("notes.json");
        let backup = dir.join("notes.backup.json");
        let data = match read_json::<Data>(&notes)? {
            Some(d) => {
                let _ = fs::copy(&notes, &backup);
                d
            }
            None => read_json(&backup)?.unwrap_or_default(),
        };
        let settings = read_json::<Settings>(&dir.join("settings.json"))?.unwrap_or_default();
        Ok(Self { dir, data: Mutex::new(data), settings: Mutex::new(settings.cleaned()) })
    }

    pub fn read<T>(&self, f: impl FnOnce(&Data) -> T) -> T {
        f(&self.data.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn change<T>(&self, f: impl FnOnce(&mut Data) -> T) -> Result<T, String> {
        let mut data = self.data.lock().unwrap_or_else(|e| e.into_inner());
        let before = data.clone();
        let out = f(&mut data);
        if *data != before {
            if let Err(e) = write_json(&self.dir.join("notes.json"), &*data) {
                *data = before;
                return Err(e);
            }
        }
        Ok(out)
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn save_settings(&self, next: Settings) -> Result<Settings, String> {
        let next = next.cleaned();
        write_json(&self.dir.join("settings.json"), &next)?;
        *self.settings.lock().unwrap_or_else(|e| e.into_inner()) = next.clone();
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, seen: &str) -> App {
        App { id: id.into(), name: id.into(), last_seen: seen.into(), ..App::default() }
    }

    fn with_note(app_id: &str) -> (Data, String) {
        let mut d = Data::default();
        d.remember_app(app(app_id, "1"));
        let n = d.add_note(Note { app_id: app_id.into(), ..Note::default() });
        (d, n.id)
    }

    #[test]
    fn everything_is_there_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(dir.path().into()).unwrap();
        let id = s
            .change(|d| {
                d.remember_app(app("game.exe", "1"));
                d.add_note(Note { app_id: "game.exe".into(), ..Note::default() }).id
            })
            .unwrap();
        let lines = vec![Line { text: "Süß 👻".into(), done: true }];
        s.change(|d| d.change_note(&id, NotePatch { lines: Some(lines.clone()), ..Default::default() }))
            .unwrap()
            .unwrap();
        s.save_settings(Settings { look: "paper".into(), ..Settings::default() }).unwrap();
        let again = Store::open(dir.path().into()).unwrap();
        assert_eq!(again.read(|d| d.note(&id).unwrap().lines.clone()), lines);
        assert_eq!(again.settings().look, "paper");
    }

    #[test]
    fn a_broken_file_is_kept_and_the_backup_used() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(dir.path().into()).unwrap();
        s.change(|d| d.add_note(Note::default())).unwrap();
        Store::open(dir.path().into()).unwrap();
        fs::write(dir.path().join("notes.json"), "{ half").unwrap();
        let again = Store::open(dir.path().into()).unwrap();
        assert_eq!(again.read(|d| d.notes.len()), 1);
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert!(names.iter().any(|n| n.contains("broken")), "{names:?}");
    }

    #[test]
    fn a_locked_file_is_never_replaced() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(dir.path().into()).unwrap();
        s.change(|d| d.add_note(Note::default())).unwrap();
        let lock =
            fs::OpenOptions::new().read(true).share_mode(0).open(dir.path().join("notes.json")).unwrap();
        assert!(Store::open(dir.path().into()).is_err());
        assert!(s.change(|d| d.add_note(Note::default())).is_err());
        assert_eq!(s.read(|d| d.notes.len()), 1);
        drop(lock);
        assert_eq!(Store::open(dir.path().into()).unwrap().read(|d| d.notes.len()), 1);
    }

    #[test]
    fn notes_move_when_a_game_gets_its_real_name() {
        let (mut d, id) = with_note("x.exe");
        d.apps.get_mut("x.exe").unwrap().exe = r"D:\G\x.exe".into();
        d.rename_app("x.exe", r"dir:d:\g", r"C:\other\x.exe");
        assert_eq!(d.note(&id).unwrap().app_id, "x.exe");
        d.rename_app("x.exe", r"dir:d:\g", r"d:\g\x.exe");
        assert_eq!(d.note(&id).unwrap().app_id, r"dir:d:\g");
        assert!(d.apps.contains_key(r"dir:d:\g") && !d.apps.contains_key("x.exe"));
    }

    #[test]
    fn silly_values_are_corrected() {
        let (mut d, id) = with_note("a");
        let n = d
            .change_note(
                &id,
                NotePatch {
                    color: Some("plaid".into()),
                    opacity: Some(0),
                    font_size: Some(200),
                    lines: Some(vec![]),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!((n.color.as_str(), n.opacity, n.font_size, n.lines.len()), ("ghost", 20, 28, 1));
        assert!(d.change_note(&id, NotePatch { app_id: Some("nope".into()), ..Default::default() }).is_err());
    }

    #[test]
    fn old_apps_are_forgotten_but_never_ones_with_notes() {
        let (mut d, _) = with_note("keep.exe");
        for i in 0..MAX_REMEMBERED_APPS + 20 {
            d.remember_app(app(&format!("{i}.exe"), &format!("2{i:05}")));
        }
        assert_eq!(d.apps.len(), MAX_REMEMBERED_APPS);
        assert!(d.apps.contains_key("keep.exe") && !d.apps.contains_key("0.exe"));
        d.forget_unused_apps();
        assert_eq!(d.apps.len(), 1);
    }

    #[test]
    fn a_backup_adds_only_what_is_missing() {
        let (mut d, _) = with_note("a");
        let (other, id) = with_note("b");
        assert_eq!(d.add_backup(d.clone()), 0);
        assert_eq!(d.add_backup(other), 1);
        assert_eq!(d.note(&id).unwrap().app_id, "b");
        assert!(d.apps.contains_key("b"));
    }
}
