use super::from_exe;
use crate::store::App;
use crate::win32::{from_wide, to_wide};
use std::path::{Path, PathBuf};
use windows::core::{Interface, HSTRING};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH};
use windows_sys::Win32::System::ApplicationInstallationAndServicing::{
    MsiGetComponentPathW, MsiGetShortcutTargetW,
};
use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;

fn started_by_updater(arguments: &str) -> Option<String> {
    let mut words = arguments.split_whitespace();
    words.find(|w| w.eq_ignore_ascii_case("--processStart"))?;
    words.next().map(|w| w.trim_matches('"').to_string()).filter(|w| w.to_lowercase().ends_with(".exe"))
}

pub fn behind_helper(exe: PathBuf) -> PathBuf {
    let real = || {
        let folder = exe.parent()?;
        let stem = exe.file_stem()?.to_string_lossy().to_lowercase();
        if stem == "gamelaunchhelper" {
            let config = std::fs::read_to_string(folder.join("MicrosoftGame.config")).ok()?;
            let tag = config.split("<Executable ").nth(1)?.split('>').next()?;
            return Some(folder.join(tag.split("Name=\"").nth(1)?.split('"').next()?));
        }
        let name = stem.strip_suffix("launcher")?.trim_end_matches(['-', '_', ' ']);
        Some(folder.join(format!("{name}.exe"))).filter(|p| p.is_file())
    };
    real().unwrap_or(exe)
}

fn is_only_a_host(target: &str, arguments: &str) -> bool {
    let path = target.to_lowercase();
    let file = path.rsplit('\\').next().unwrap_or_default();
    let in_windows = std::env::var("SystemRoot").is_ok_and(|w| path.starts_with(&w.to_lowercase()));
    (in_windows && !arguments.trim().is_empty())
        || ["chrome_proxy.exe", "msedge_proxy.exe"].contains(&file)
        || arguments.contains("--launch-product")
}

fn installed_target(lnk: &Path) -> Option<String> {
    let (mut product, mut feature, mut component) = ([0u16; 39], [0u16; 39], [0u16; 39]);
    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    unsafe {
        let from = to_wide(&lnk.to_string_lossy());
        let (p, f, c) = (product.as_mut_ptr(), feature.as_mut_ptr(), component.as_mut_ptr());
        if MsiGetShortcutTargetW(from.as_ptr(), p, f, c) != 0 {
            return None;
        }
        MsiGetComponentPathW(p, c, buf.as_mut_ptr(), &mut len);
    }
    Some(from_wide(&buf)).filter(|p| Path::new(p).is_file())
}

fn read_shortcut(lnk: &Path) -> Option<App> {
    let (target, arguments) = unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(lnk.as_os_str()), STGM_READ).ok()?;
        let (mut target, mut arguments) = ([0u16; 1024], [0u16; 1024]);
        link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        let _ = link.GetArguments(&mut arguments);
        (expand(&from_wide(&target)), from_wide(&arguments))
    };
    let target = match target.to_lowercase().contains("\\installer\\{") {
        true => installed_target(lnk)?,
        false => target,
    };
    if !target.to_lowercase().ends_with(".exe") || is_only_a_host(&target, &arguments) {
        return None;
    }
    let name = lnk.file_stem()?.to_string_lossy().trim_end_matches(" - Shortcut").to_string();
    if let Some(real) = started_by_updater(&arguments) {
        let home = Path::new(&target).parent()?;
        let exe = std::fs::read_dir(home)
            .ok()?
            .flatten()
            .map(|e| e.path().join(&real))
            .filter(|p| p.is_file())
            .max();
        let exe = exe.unwrap_or_else(|| home.join(&real));
        return Some(from_exe(&exe.to_string_lossy(), Some(&name)));
    }
    Some(from_exe(&behind_helper(target.into()).to_string_lossy(), Some(&name)))
}

fn expand(path: &str) -> String {
    let mut buf = vec![0u16; 1024];
    let n = unsafe { ExpandEnvironmentStringsW(to_wide(path).as_ptr(), buf.as_mut_ptr(), buf.len() as u32) };
    if n == 0 {
        path.to_string()
    } else {
        from_wide(&buf)
    }
}

fn is_clutter(name: &str, exe: &str) -> bool {
    let (name, file) = (name.to_lowercase(), exe.rsplit('\\').next().unwrap_or_default().to_lowercase());
    ["uninstall", "deinstall", "readme", "manual", "website", "release notes"]
        .iter()
        .any(|w| name.contains(w))
        || file.starts_with("unins")
        || file == "msiexec.exe"
}

pub fn shortcuts() -> Vec<App> {
    let env = |k: &str| std::env::var(k).map(PathBuf::from).ok();
    let menu = "Microsoft\\Windows\\Start Menu\\Programs";
    let roots = [
        env("APPDATA").map(|p| p.join(menu)),
        env("ProgramData").map(|p| p.join(menu)),
        dirs::desktop_dir(),
        env("PUBLIC").map(|p| p.join("Desktop")),
    ];
    let mut folders: Vec<(PathBuf, u8)> = roots.into_iter().flatten().map(|p| (p, 0)).collect();
    let desktop = dirs::desktop_dir();
    let mut out = Vec::new();
    while let Some((folder, depth)) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let kind = entry.file_type().ok();
            if kind.is_some_and(|k| k.is_dir()) {
                if depth < 4 && !desktop.as_ref().is_some_and(|d| folder.starts_with(d)) {
                    folders.push((path, depth + 1));
                }
            } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
                out.extend(read_shortcut(&path).filter(|a| !is_clutter(&a.name, &a.exe)));
            }
        }
    }
    out.sort_by_key(|a| a.name.len());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_lead_to_the_real_program() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        for f in ["blender.exe", "blender-launcher.exe", "launcher.exe", "GameLaunchHelper.exe"] {
            std::fs::write(at(f), "x").unwrap();
        }
        assert_eq!(behind_helper(at("blender-launcher.exe")), at("blender.exe"));
        assert_eq!(behind_helper(at("launcher.exe")), at("launcher.exe"));
        assert_eq!(behind_helper(at("GameLaunchHelper.exe")), at("GameLaunchHelper.exe"));
        let config =
            r#"<Game><ExecutableList><Executable Name="Bin\Halo.exe" Id="Game"/></ExecutableList></Game>"#;
        std::fs::write(at("MicrosoftGame.config"), config).unwrap();
        assert_eq!(behind_helper(at("GameLaunchHelper.exe")), at("Bin\\Halo.exe"));
        assert!(is_only_a_host(r"C:\Windows\explorer.exe", "D:\\stuff"));
        assert!(!is_only_a_host(r"C:\Windows\regedit.exe", "") && !is_only_a_host(r"C:\a\b.exe", "--x"));
    }

    #[test]
    fn reads_updater_arguments_and_skips_clutter() {
        assert_eq!(started_by_updater("--processStart Discord.exe").as_deref(), Some("Discord.exe"));
        assert_eq!(started_by_updater("--foo bar"), None);
        assert!(is_clutter("Uninstall Foo", r"C:\x.exe") && !is_clutter("Foo", r"C:\foo.exe"));
    }
}
