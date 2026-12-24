use crate::store::App;
use crate::win32::registry_text;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;

static GAME_FOLDERS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

pub fn game_folders() -> Vec<(String, String)> {
    GAME_FOLDERS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn steam_values(file: &str, key: &str) -> Vec<String> {
    file.lines()
        .filter_map(|line| {
            let mut quoted = line.split('"').skip(1).step_by(2);
            (quoted.next()?.eq_ignore_ascii_case(key)).then(|| quoted.next())?
        })
        .map(|v| v.replace("\\\\", "\\"))
        .collect()
}

fn biggest_exe(folder: &Path) -> Option<PathBuf> {
    let mut level = vec![folder.to_path_buf()];
    for _ in 0..4 {
        let entries: Vec<_> =
            level.iter().take(60).filter_map(|f| std::fs::read_dir(f).ok()).flatten().flatten().collect();
        let exes =
            entries.iter().filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")));
        if let Some(e) = exes.max_by_key(|e| e.metadata().map(|m| m.len()).unwrap_or(0)) {
            return Some(e.path());
        }
        level =
            entries.iter().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect();
    }
    None
}

fn steam_games(steam: &Path) -> Vec<App> {
    let list =
        std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    let mut libraries: Vec<PathBuf> = steam_values(&list, "path").into_iter().map(PathBuf::from).collect();
    if libraries.is_empty() {
        libraries.push(steam.to_path_buf());
    }
    let mut out = Vec::new();
    for library in libraries {
        let apps = library.join("steamapps");
        for file in std::fs::read_dir(&apps).into_iter().flatten().flatten() {
            if file.path().extension().is_none_or(|x| x != "acf") {
                continue;
            }
            let info = std::fs::read_to_string(file.path()).unwrap_or_default();
            let (Some(name), Some(dir)) = (
                steam_values(&info, "name").into_iter().next(),
                steam_values(&info, "installdir").into_iter().next(),
            ) else {
                continue;
            };
            if name.starts_with("Steamworks") || name.starts_with("Proton") {
                continue;
            }
            let folder = apps.join("common").join(&dir);
            out.push(App {
                id: format!("steam:{}", dir.to_lowercase()),
                name,
                exe: biggest_exe(&folder).map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
                last_seen: String::new(),
            });
        }
    }
    out
}

fn epic_games(manifests: &Path) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for file in std::fs::read_dir(manifests).into_iter().flatten().flatten() {
        let Ok(info) = std::fs::read(file.path()) else { continue };
        let Ok(info) = serde_json::from_slice::<serde_json::Value>(&info) else { continue };
        let get = |k: &str| info[k].as_str().unwrap_or_default().replace('/', "\\");
        let folder = get("InstallLocation").trim_end_matches('\\').to_lowercase();
        if folder.len() > 3 && !get("DisplayName").is_empty() {
            let exe =
                format!("{}\\{}", get("InstallLocation").trim_end_matches('\\'), get("LaunchExecutable"));
            out.push((folder, get("DisplayName"), exe));
        }
    }
    out
}

pub fn games() -> Vec<App> {
    let mut out = Vec::new();
    if let Some(steam) = registry_text(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath") {
        out.extend(steam_games(Path::new(&steam.replace('/', "\\"))));
    }
    let epic = epic_games(&epic_folder());
    let folders = epic.iter().map(|(folder, name, _)| (folder.clone(), name.clone())).collect();
    *GAME_FOLDERS.lock().unwrap_or_else(|e| e.into_inner()) = folders;
    out.extend(epic.into_iter().map(|(folder, name, exe)| App {
        id: format!("dir:{folder}"),
        name,
        exe,
        last_seen: String::new(),
    }));
    out
}

fn epic_folder() -> PathBuf {
    let data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    Path::new(&data).join("Epic\\EpicGamesLauncher\\Data\\Manifests")
}

pub fn refresh_game_folders() {
    static SEEN: Mutex<Option<std::time::SystemTime>> = Mutex::new(None);
    let changed = std::fs::metadata(epic_folder()).and_then(|m| m.modified()).ok();
    if std::mem::replace(&mut *SEEN.lock().unwrap_or_else(|e| e.into_inner()), changed) != changed {
        games();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::app_id;

    #[test]
    fn reads_steams_files() {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("steamapps");
        std::fs::create_dir_all(apps.join("common/Half Life")).unwrap();
        std::fs::write(apps.join("common/Half Life/hl.exe"), "x").unwrap();
        let path = dir.path().to_string_lossy().replace('\\', "\\\\");
        std::fs::write(apps.join("libraryfolders.vdf"), format!("\"0\"\n{{\n\t\"path\"\t\t\"{path}\"\n}}"))
            .unwrap();
        std::fs::write(
            apps.join("appmanifest_70.acf"),
            "\"AppState\"\n{\n\t\"name\"\t\t\"Half-Life\"\n\t\"installdir\"\t\t\"Half Life\"\n}",
        )
        .unwrap();
        let games = steam_games(dir.path());
        assert_eq!((games[0].id.as_str(), games[0].name.as_str()), ("steam:half life", "Half-Life"));
        assert!(games[0].exe.ends_with("hl.exe"));
        assert_eq!(app_id(&games[0].exe, &[]), games[0].id);
    }
}
