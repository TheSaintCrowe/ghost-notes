use crate::apps::{self, app_of_window, pid_of};
use crate::foreground::{self, follow_window};
use crate::native_window::{
    is_visible_window, raise, screen_of, set_click_through, visible_area, window_area,
};
use crate::placement::{area_of, first_place, place_of, Area};
use crate::store::{now, App, Note, NotePatch, Store, MIN_SIZE};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const FADE: Duration = Duration::from_millis(140);
const KEEP_LOADED: Duration = Duration::from_secs(120);
const CLOSED_AFTER: Duration = Duration::from_secs(10);
const READ_AFTER: Duration = Duration::from_secs(10);

#[derive(PartialEq)]
pub enum Command {
    CheckForeground,
    FollowTarget,
    RefreshNotes,
    NoteMoved(String),
    SaveNotePosition(String),
    FinishHiding(String, u64),
    UnloadNote(String, u64),
    CheckClosedApps,
    AddNoteToCurrentApp,
    OpenQuickNote,
    OpenMainWindow(&'static str),
    CloseQuickNote,
    ToggleAllNotes,
    ToggleClickThrough,
    DismissNote(String),
}

static COMMANDS: OnceLock<Sender<Command>> = OnceLock::new();
static ALL_HIDDEN: AtomicBool = AtomicBool::new(false);

pub fn send(msg: Command) {
    if let Some(commands) = COMMANDS.get() {
        let _ = commands.send(msg);
    }
}

pub fn all_hidden() -> bool {
    ALL_HIDDEN.load(Ordering::SeqCst)
}

struct Target {
    hwnd: isize,
    pid: u32,
    app: App,
}

struct Session {
    exe: String,
    pids: HashSet<u32>,
    dismissed: HashSet<String>,
    seen: HashMap<String, Duration>,
    missing_since: Option<Instant>,
}

struct NoteWindow {
    window: WebviewWindow,
    hwnd: isize,
    app_id: String,
    visible: bool,
    visible_since: Instant,
    area: Option<Area>,
    generation: u64,
    ghost: bool,
}

struct Overlay {
    app: AppHandle,
    store: Arc<Store>,
    target: Option<Target>,
    sessions: HashMap<String, Session>,
    shown: HashMap<String, NoteWindow>,
    generation: u64,
    retried_window: Option<isize>,
    timers: Vec<(Instant, Command)>,
}

pub fn start(app: AppHandle, store: Arc<Store>) {
    let (tx, rx) = channel();
    let _ = COMMANDS.set(tx);
    std::thread::spawn(foreground::watch);
    std::thread::Builder::new()
        .name("overlay".into())
        .spawn(move || {
            let overlay = Overlay {
                app,
                store,
                target: None,
                sessions: HashMap::new(),
                shown: HashMap::new(),
                generation: 0,
                retried_window: None,
                timers: Vec::new(),
            };
            overlay.run(rx);
        })
        .expect("the overlay thread starts");
    send(Command::CheckForeground);
}

impl Overlay {
    fn run(mut self, messages: Receiver<Command>) {
        loop {
            let first = match self.timers.iter().map(|(at, _)| *at).min() {
                None => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(at) => messages.recv_timeout(at.saturating_duration_since(Instant::now())),
            };
            if first == Err(RecvTimeoutError::Disconnected) {
                return;
            }
            let now = Instant::now();
            let mut due = Vec::new();
            for (at, msg) in std::mem::take(&mut self.timers) {
                if at <= now {
                    due.push(msg)
                } else {
                    self.timers.push((at, msg))
                }
            }
            let (mut look, mut follow, mut refresh) = (false, false, false);
            let mut rest = Vec::new();
            for msg in first.ok().into_iter().chain(due).chain(messages.try_iter()) {
                match msg {
                    Command::CheckForeground => look = true,
                    Command::FollowTarget => follow = true,
                    Command::RefreshNotes => refresh = true,
                    other => rest.push(other),
                }
            }
            let work = std::panic::AssertUnwindSafe(|| {
                if look {
                    self.update_target();
                }
                for msg in rest {
                    self.handle(msg);
                }
                if look || refresh {
                    self.sync_windows();
                } else if follow {
                    self.reposition_notes();
                }
            });
            let _ = std::panic::catch_unwind(work);
        }
    }

    fn schedule(&mut self, wait: Duration, msg: Command) {
        self.timers.retain(|(_, m)| *m != msg);
        self.timers.push((Instant::now() + wait, msg));
    }

    fn handle(&mut self, msg: Command) {
        match msg {
            Command::CheckForeground | Command::FollowTarget | Command::RefreshNotes => {}
            Command::NoteMoved(id) => {
                self.schedule(Duration::from_millis(250), Command::SaveNotePosition(id))
            }
            Command::SaveNotePosition(id) => self.save_position(&id),
            Command::FinishHiding(id, generation) => {
                if let Some(s) = self.shown.get(&id).filter(|s| s.generation == generation && !s.visible) {
                    unsafe { ShowWindow(s.hwnd as HWND, SW_HIDE) };
                    self.schedule(KEEP_LOADED, Command::UnloadNote(id, generation));
                }
            }
            Command::UnloadNote(id, generation) => {
                if self.shown.get(&id).is_some_and(|s| s.generation == generation && !s.visible) {
                    self.close_window(&id);
                }
            }
            Command::CheckClosedApps => self.check_closed(),
            Command::AddNoteToCurrentApp => self.add_note_to_current_app(),
            Command::OpenQuickNote => self.open_quick_note(),
            Command::CloseQuickNote => {
                if let Some(w) = self.app.get_webview_window("quick") {
                    let _ = w.destroy();
                }
            }
            Command::OpenMainWindow(view) => self.open_main_window(view),
            Command::ToggleAllNotes => {
                ALL_HIDDEN.fetch_xor(true, Ordering::SeqCst);
                let _ = self.app.emit("changed", "overlay");
                self.sync_windows();
            }
            Command::ToggleClickThrough => self.toggle_ghost(),
            Command::DismissNote(id) => {
                let app = self.store.read(|d| d.note(&id).map(|n| n.app_id.clone()));
                if let Some(session) = app.and_then(|a| self.sessions.get_mut(&a)) {
                    session.dismissed.insert(id);
                }
                self.sync_windows();
            }
        }
    }

    fn update_target(&mut self) {
        let front = unsafe {
            let front = GetForegroundWindow();
            let owner = GetAncestor(front, GA_ROOTOWNER);
            if !owner.is_null() && is_visible_window(owner) && visible_area(owner).is_some() {
                owner
            } else {
                front
            }
        };
        let gone = self
            .target
            .as_ref()
            .is_some_and(|t| !is_visible_window(t.hwnd as HWND) || unsafe { IsIconic(t.hwnd as HWND) } != 0);
        if gone {
            self.set_target(None);
        }
        if front.is_null() && self.retried_window != Some(0) {
            self.retried_window = Some(0);
            return self.schedule(Duration::from_millis(200), Command::CheckForeground);
        }
        apps::refresh_game_folders();
        if !front.is_null() && pid_of(front) == std::process::id() {
            let quick = self.app.get_webview_window("quick").and_then(|w| w.hwnd().ok());
            let ours = self.shown.values().any(|s| s.hwnd == front as isize)
                || quick.is_some_and(|q| q.0 as isize == front as isize);
            if !ours {
                self.set_target(None);
            }
        } else {
            let app =
                (!front.is_null() && unsafe { IsIconic(front) } == 0).then(|| app_of_window(front)).flatten();
            if app.is_none() && apps::is_frame(front) && self.retried_window != Some(front as isize) {
                self.retried_window = Some(front as isize);
                self.schedule(Duration::from_millis(400), Command::CheckForeground);
            } else if !front.is_null() {
                self.retried_window = None;
            }
            self.set_target(app.map(|(pid, app)| Target { hwnd: front as isize, pid, app }));
            self.stay_on_top();
        }
        if !self.sessions.is_empty() {
            self.schedule(Duration::from_millis(1500), Command::CheckClosedApps);
        }
    }

    fn set_target(&mut self, target: Option<Target>) {
        let same = match (&self.target, &target) {
            (Some(a), Some(b)) => a.hwnd == b.hwnd && a.app.id == b.app.id,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        if let Some(t) = &target {
            let replaced = self.sessions.get(&t.app.id).is_some_and(|s| {
                s.exe == t.app.exe
                    && !s.pids.contains(&t.pid)
                    && !apps::open_windows().iter().any(|(pid, _)| s.pids.contains(pid))
            });
            if replaced {
                self.end_session(&t.app.id);
            }
            let session = self.sessions.entry(t.app.id.clone()).or_insert_with(|| Session {
                exe: String::new(),
                pids: HashSet::new(),
                dismissed: HashSet::new(),
                seen: HashMap::new(),
                missing_since: None,
            });
            session.exe = t.app.exe.clone();
            session.pids.insert(t.pid);
            session.missing_since = None;
            if t.app.id.starts_with("dir:") {
                let plain = apps::app_id(&t.app.exe, &[]);
                let _ = self.store.change(|d| d.rename_app(&plain, &t.app.id, &t.app.exe));
            }
            let known = self.store.read(|d| d.apps.contains_key(&t.app.id));
            if known || self.store.settings().remember_apps {
                let app = App { last_seen: now(), ..t.app.clone() };
                let _ = self.store.change(|d| d.remember_app(app));
            }
        }
        follow_window(target.as_ref().map_or(0, |t| t.hwnd));
        self.target = target;
    }

    fn check_closed(&mut self) {
        let mut again = false;
        let open = apps::open_windows();
        let mut closed = Vec::new();
        for (id, s) in &mut self.sessions {
            if open.iter().any(|(_, app)| app == id) {
                s.missing_since = None;
            } else if s.missing_since.get_or_insert_with(Instant::now).elapsed() >= CLOSED_AFTER {
                closed.push(id.clone());
            } else {
                again = true;
            }
        }
        for id in closed {
            self.end_session(&id);
        }
        if again {
            self.schedule(CLOSED_AFTER + Duration::from_millis(200), Command::CheckClosedApps);
        }
    }

    fn end_session(&mut self, app_id: &str) {
        let ids: Vec<String> =
            self.shown.iter().filter(|(_, s)| s.app_id == app_id).map(|(id, _)| id.clone()).collect();
        for id in ids {
            self.add_visible_time(&id);
            self.close_window(&id);
        }
        let Some(session) = self.sessions.remove(app_id) else { return };
        let read: Vec<String> =
            session.seen.into_iter().filter(|(_, t)| *t >= READ_AFTER).map(|(id, _)| id).collect();
        let done = self.store.change(|d| {
            let mut any = false;
            for note in d.notes.iter_mut().filter(|n| n.once && !n.done && read.contains(&n.id)) {
                note.done = true;
                any = true;
            }
            any
        });
        if done == Ok(true) {
            let _ = self.app.emit("changed", "overlay");
        }
    }

    fn stay_on_top(&self) {
        let Some(t) = &self.target else { return };
        unsafe {
            if GetWindowLongPtrW(t.hwnd as HWND, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 {
                for s in self.shown.values().filter(|s| s.visible) {
                    raise(s.hwnd as HWND);
                }
            }
        }
    }

    fn add_visible_time(&mut self, id: &str) {
        let Some(s) = self.shown.get_mut(id).filter(|s| s.visible) else { return };
        let time = s.visible_since.elapsed();
        s.visible_since = Instant::now();
        if let Some(session) = self.sessions.get_mut(&s.app_id) {
            *session.seen.entry(id.to_string()).or_default() += time;
        }
    }

    fn sync_windows(&mut self) {
        let mut wanted: Vec<Note> = Vec::new();
        if let Some(t) = self.target.as_ref().filter(|_| !all_hidden()) {
            let session = self.sessions.get(&t.app.id);
            wanted = self.store.read(|d| {
                let of_app = d.notes.iter().filter(|n| n.app_id == t.app.id && !n.done);
                of_app.filter(|n| !session.is_some_and(|s| s.dismissed.contains(&n.id))).cloned().collect()
            });
        }
        let exists: HashSet<String> = self.store.read(|d| d.notes.iter().map(|n| n.id.clone()).collect());
        for id in self.shown.keys().cloned().collect::<Vec<_>>() {
            if !exists.contains(&id) {
                self.close_window(&id);
            } else if !wanted.iter().any(|n| n.id == id) {
                self.hide(&id);
            }
        }
        for note in wanted.iter().rev() {
            if let Err(e) = self.show(note) {
                eprintln!("[ghostnotes] {e}");
            }
        }
        let capture = self.store.settings().hide_from_capture;
        for s in self.shown.values() {
            let _ = s.window.set_content_protected(capture);
        }
    }

    fn show(&mut self, note: &Note) -> Result<(), String> {
        if self.shown.get(&note.id).is_some_and(|s| unsafe { IsWindow(s.hwnd as HWND) } == 0) {
            self.shown.remove(&note.id);
        }
        if !self.shown.contains_key(&note.id) {
            let window = WebviewWindowBuilder::new(
                &self.app,
                format!("note-{}", note.id),
                WebviewUrl::App(format!("index.html?view=note&id={}", note.id).into()),
            )
            .title("Ghost Note")
            .inner_size(note.width, note.height)
            .min_inner_size(MIN_SIZE.0, MIN_SIZE.1)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .maximizable(false)
            .minimizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .visible(false)
            .build()
            .map_err(|e| format!("a note could not open: {e}"))?;
            let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
            let shown = NoteWindow {
                window,
                hwnd,
                app_id: note.app_id.clone(),
                visible: false,
                visible_since: Instant::now(),
                area: None,
                generation: 0,
                ghost: false,
            };
            self.shown.insert(note.id.clone(), shown);
        }
        self.position_window(note);
        let Some(s) = self.shown.get_mut(&note.id) else { return Ok(()) };
        s.app_id = note.app_id.clone();
        if s.ghost != note.ghost {
            s.ghost = note.ghost;
            set_click_through(s.hwnd as HWND, note.ghost);
        }
        if !s.visible {
            self.generation += 1;
            s.generation = self.generation;
            s.visible = true;
            s.visible_since = Instant::now();
            let _ = s.window.emit_to(s.window.label(), "fade", true);
            unsafe {
                ShowWindow(s.hwnd as HWND, SW_SHOWNOACTIVATE);
                raise(s.hwnd as HWND);
            }
        }
        Ok(())
    }

    fn hide(&mut self, id: &str) {
        self.add_visible_time(id);
        let fade = self.store.settings().fade;
        let Some(s) = self.shown.get_mut(id).filter(|s| s.visible) else { return };
        self.generation += 1;
        s.generation = self.generation;
        s.visible = false;
        let _ = s.window.emit_to(s.window.label(), "fade", false);
        let msg = Command::FinishHiding(id.to_string(), s.generation);
        self.schedule(if fade { FADE } else { Duration::ZERO }, msg);
    }

    fn close_window(&mut self, id: &str) {
        if let Some(s) = self.shown.remove(id) {
            let _ = s.window.destroy();
        }
    }

    fn reposition_notes(&mut self) {
        let Some(app_id) = self.target.as_ref().map(|t| t.app.id.clone()) else { return };
        let notes =
            self.store.read(|d| d.notes.iter().filter(|n| n.app_id == app_id).cloned().collect::<Vec<_>>());
        for note in &notes {
            if self.shown.get(&note.id).is_some_and(|s| s.visible) {
                self.position_window(note);
            }
        }
    }

    fn position_window(&mut self, note: &Note) {
        let Some(target) = self.target.as_ref().map(|t| t.hwnd as HWND) else { return };
        let Some(app) = visible_area(target) else { return };
        let (screen, scale) = screen_of(target);
        let place = note.place.unwrap_or_else(|| {
            let taken = self.store.read(|d| {
                d.notes.iter().filter(|n| n.app_id == note.app_id && !n.done && n.place.is_some()).count()
            });
            let place = first_place(taken);
            let _ = self.store.change(|d| {
                if let Some(n) = d.note_mut(&note.id) {
                    n.place = Some(place);
                }
            });
            place
        });
        let to = area_of(place, (note.width, note.height), app, screen, scale);
        let Some(s) = self.shown.get_mut(&note.id) else { return };
        if s.area == Some(to) && window_area(s.hwnd as HWND) == Some(to) {
            return;
        }
        s.area = Some(to);
        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        unsafe {
            SetWindowPos(s.hwnd as HWND, std::ptr::null_mut(), to.x, to.y, to.w, to.h, flags);
            if window_area(s.hwnd as HWND) != Some(to) {
                SetWindowPos(s.hwnd as HWND, std::ptr::null_mut(), to.x, to.y, to.w, to.h, flags);
            }
        }
    }

    fn save_position(&mut self, id: &str) {
        let Some(t) = &self.target else { return };
        let target = t.hwnd as HWND;
        let Some(s) = self.shown.get_mut(id).filter(|s| s.visible && s.app_id == t.app.id) else { return };
        if unsafe { IsIconic(s.hwnd as HWND) != 0 || IsZoomed(s.hwnd as HWND) != 0 } {
            return;
        }
        let (Some(is), Some(app), Some(at)) = (window_area(s.hwnd as HWND), visible_area(target), s.area)
        else {
            return;
        };
        if is == at {
            return;
        }
        s.area = Some(is);
        let (_, scale) = screen_of(s.hwnd as HWND);
        let _ = self.store.change(|d| {
            if let Some(n) = d.note_mut(id) {
                n.place = Some(place_of(app, is, scale));
                if (is.w, is.h) != (at.w, at.h) {
                    n.width = (is.w as f64 / scale).max(MIN_SIZE.0);
                    n.height = (is.h as f64 / scale).max(MIN_SIZE.1);
                }
            }
        });
    }

    fn add_note_to_current_app(&mut self) {
        self.update_target();
        let Some(app) = self.target.as_ref().map(|t| t.app.clone()) else {
            return self.open_quick_note();
        };
        let set = self.store.settings();
        let made = self.store.change(|d| {
            d.remember_app(app.clone());
            d.add_note(Note {
                app_id: app.id.clone(),
                color: set.default_color,
                font_size: set.default_font_size,
                opacity: set.default_opacity,
                ..Note::default()
            })
        });
        let Ok(note) = made else { return };
        ALL_HIDDEN.store(false, Ordering::SeqCst);
        self.sync_windows();
        if let Some(s) = self.shown.get(&note.id) {
            unsafe { SetForegroundWindow(s.hwnd as HWND) };
        }
        let _ = self.app.emit("changed", "overlay");
    }

    fn toggle_ghost(&mut self) {
        let Some(app_id) = self.target.as_ref().map(|t| t.app.id.clone()) else { return };
        let _ = self.store.change(|d| {
            let ids: Vec<(String, bool)> = d
                .notes
                .iter()
                .filter(|n| n.app_id == app_id && !n.done)
                .map(|n| (n.id.clone(), n.ghost))
                .collect();
            let ghost = !ids.iter().any(|(_, g)| *g);
            for (id, _) in ids {
                let _ = d.change_note(&id, NotePatch { ghost: Some(ghost), ..NotePatch::default() });
            }
        });
        let _ = self.app.emit("changed", "overlay");
        self.sync_windows();
    }

    fn open_quick_note(&mut self) {
        if let Some(w) = self.app.get_webview_window("quick") {
            let _ = w.set_focus();
            return;
        }
        self.update_target();
        let app = self.target.as_ref().map(|t| t.app.id.clone()).unwrap_or_default();
        let made = WebviewWindowBuilder::new(
            &self.app,
            "quick",
            WebviewUrl::App(format!("index.html?view=quick&app={}", percent_encode(&app)).into()),
        )
        .title("New Ghost Note")
        .inner_size(480.0, 430.0)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .center()
        .background_color(tauri::window::Color(0x11, 0x11, 0x16, 0xFF))
        .build();
        if let Ok(w) = made {
            let _ = w.set_focus();
        }
    }

    fn open_main_window(&mut self, view: &str) {
        let window = match self.app.get_webview_window("main") {
            Some(w) => {
                let _ = w.emit_to("main", "go", view);
                Some(w)
            }
            None => WebviewWindowBuilder::new(
                &self.app,
                "main",
                WebviewUrl::App(format!("index.html?go={view}").into()),
            )
            .title("Ghost Notes")
            .inner_size(1040.0, 700.0)
            .min_inner_size(760.0, 480.0)
            .decorations(false)
            .center()
            .background_color(tauri::window::Color(0x0B, 0x0B, 0x0D, 0xFF))
            .build()
            .ok(),
        };
        if let Some(w) = window {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
    }
}

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}
