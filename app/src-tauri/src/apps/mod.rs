mod games;
mod icons;
mod shortcuts;
mod store_apps;
mod windows;

pub use games::refresh_game_folders;
pub use icons::icon;
pub use windows::{app_of_window, is_frame, open_windows, pid_of};

use crate::store::App;
use crate::win32::{from_wide, to_wide};
use ::windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use games::{game_folders, games};
use serde::Serialize;
use shortcuts::shortcuts;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use store_apps::store_apps;
use windows::running;
use windows_sys::Win32::Storage::FileSystem::*;

const AMBIGUOUS_EXE_NAMES: [&str; 16] = [
    "game.exe",
    "launcher.exe",
    "main.exe",
    "app.exe",
    "start.exe",
    "client.exe",
    "play.exe",
    "nw.exe",
    "java.exe",
    "javaw.exe",
    "electron.exe",
    "python.exe",
    "pythonw.exe",
    "update.exe",
    "setup.exe",
    "editor.exe",
];

pub fn app_id(exe: &str, game_folders: &[(String, String)]) -> String {
    let path = exe.to_lowercase().replace('/', "\\");
    if let Some(rest) = path.split("\\steamapps\\common\\").nth(1) {
        if let Some((game, _)) = rest.split_once('\\') {
            return format!("steam:{game}");
        }
    }
    for (folder, _) in game_folders {
        if path.strip_prefix(folder.as_str()).is_some_and(|r| r.starts_with('\\')) {
            return format!("dir:{folder}");
        }
    }
    let mut parts = path.rsplit('\\');
    let file = parts.next().unwrap_or_default().to_string();
    match parts.next() {
        Some(folder) if AMBIGUOUS_EXE_NAMES.contains(&file.as_str()) => format!("{folder}\\{file}"),
        _ => file,
    }
}

pub fn from_exe(exe: &str, name: Option<&str>) -> App {
    let folders = game_folders();
    let id = app_id(exe, &folders);
    let game = folders.iter().find(|(f, _)| id == format!("dir:{f}")).map(|(_, n)| n.clone());
    let steam = || {
        let at = exe.to_lowercase().find("\\steamapps\\common\\")? + "\\steamapps\\common\\".len();
        exe.get(at..)?.split('\\').next().map(str::to_string)
    };
    let name = (id == "explorer.exe")
        .then(|| "File Explorer".to_string())
        .or(name.map(str::to_string))
        .or(game)
        .or_else(steam)
        .or_else(|| description(exe))
        .unwrap_or_else(|| {
            Path::new(exe).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
        });
    App { id, name, exe: exe.to_string(), last_seen: String::new() }
}

fn description(exe: &str) -> Option<String> {
    let path = to_wide(exe);
    unsafe {
        let mut unused = 0;
        let size = GetFileVersionInfoSizeW(path.as_ptr(), &mut unused);
        if size == 0 {
            return None;
        }
        let mut info = vec![0u8; size as usize];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, info.as_mut_ptr() as _) == 0 {
            return None;
        }
        let query = |what: &str, unit: u32| {
            let (mut at, mut len) = (std::ptr::null_mut(), 0u32);
            (VerQueryValueW(info.as_ptr() as _, to_wide(what).as_ptr(), &mut at, &mut len) != 0 && len > 0)
                .then(|| std::slice::from_raw_parts(at as *const u16, (len / unit) as usize))
        };
        let lang = query("\\VarFileInfo\\Translation", 2).filter(|l| l.len() >= 2)?;
        let name = query(&format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", lang[0], lang[1]), 1)?;
        Some(from_wide(name).trim().to_string()).filter(|s| !s.is_empty())
    }
}

struct Com;
impl Com {
    fn new() -> Self {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Com
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppChoice {
    #[serde(flatten)]
    pub app: App,
    pub running: bool,
    pub used: bool,
}

pub fn list_choices(known: Vec<App>) -> Vec<AppChoice> {
    let _com = Com::new();
    let games = games();
    let running = running();
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let explorer = from_exe(&format!("{windows}\\explorer.exe"), None);
    let open: HashSet<String> = running.iter().map(|a| a.id.clone()).collect();
    let used: HashSet<String> = known.iter().map(|a| a.id.clone()).collect();
    let mut all: HashMap<String, App> = HashMap::new();
    for app in
        known.into_iter().chain(games).chain(store_apps()).chain(shortcuts()).chain(running).chain([explorer])
    {
        if app.id.is_empty() || app.name.is_empty() || app.id == "ghostnotes.exe" {
            continue;
        }
        let entry = all.entry(app.id.clone()).or_insert_with(|| app.clone());
        if entry.exe.is_empty() {
            entry.exe = app.exe;
        }
    }
    let mut out: Vec<AppChoice> = all
        .into_values()
        .map(|app| AppChoice { running: open.contains(&app.id), used: used.contains(&app.id), app })
        .collect();
    out.sort_by(|a, b| {
        (b.running, &b.app.last_seen)
            .cmp(&(a.running, &a.app.last_seen))
            .then_with(|| a.app.name.to_lowercase().cmp(&b.app.name.to_lowercase()))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_or_another_folder_does_not_lose_the_notes() {
        let id = |p: &str| app_id(p, &[]);
        assert_eq!(id(r"C:\Users\x\AppData\Local\Discord\app-1.0.9001\Discord.exe"), "discord.exe");
        assert_eq!(id(r"C:\Users\x\AppData\Local\Discord\app-1.0.9002\Discord.exe"), "discord.exe");
        assert_eq!(id(r"C:\Games\Foo\game.exe"), "foo\\game.exe");
        assert_ne!(id(r"C:\Games\Foo\game.exe"), id(r"C:\Games\Bar\game.exe"));
    }

    #[test]
    fn a_game_is_one_app_with_all_its_programs() {
        let steam = |p: &str| app_id(p, &[]);
        let a = steam(r"D:\SteamLibrary\steamapps\common\Elden Ring\Game\eldenring.exe");
        assert_eq!(a, "steam:elden ring");
        assert_eq!(a, steam(r"D:/SteamLibrary/steamapps/common/Elden Ring/start_protected_game.exe"));
        let epic = [(r"d:\epic\fortnite".to_string(), "Fortnite".to_string())];
        assert_eq!(app_id(r"D:\Epic\Fortnite\Bin\Client-Win64.exe", &epic), r"dir:d:\epic\fortnite");
        assert_eq!(app_id(r"D:\Epic\FortniteTools\x.exe", &epic), "x.exe");
    }

    #[test]
    fn finds_real_apps_and_icons_on_this_pc() {
        let all = list_choices(vec![]);
        assert!(all.len() > 5, "{}", all.len());
        let ids: HashSet<_> = all.iter().map(|c| &c.app.id).collect();
        assert_eq!(ids.len(), all.len());
        assert!(icon(r"C:\Windows\explorer.exe").unwrap().starts_with("data:image/png"));
        let name = |id: &str| all.iter().find(|c| c.app.id == id).map(|c| c.app.name.as_str());
        assert_eq!(name("explorer.exe"), Some("File Explorer"));
        assert_eq!(name("gamelaunchhelper.exe"), None);
    }
}
