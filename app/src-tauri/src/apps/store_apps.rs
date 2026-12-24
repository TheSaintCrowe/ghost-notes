use super::from_exe;
use super::shortcuts::behind_helper;
use crate::store::App;
use crate::win32::{from_wide, registry_text, to_wide};
use std::collections::HashMap;
use std::path::PathBuf;
use windows::core::PWSTR;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem, KF_FLAG_DEFAULT,
    SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows_sys::Win32::System::Registry::*;

fn executable_in_manifest(manifest: &str, id: &str) -> Option<String> {
    manifest.split("<Application ").skip(1).find_map(|part| {
        let tag = part.split('>').next()?;
        let get = |name: &str| {
            let at = tag.find(&format!("{name}=\""))? + name.len() + 2;
            tag[at..].split('"').next().map(str::to_string)
        };
        (get("Id")? == id).then(|| get("Executable"))?
    })
}

fn package_folders() -> HashMap<String, PathBuf> {
    const KEY: &str = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\Repository\\Packages";
    let mut out = HashMap::new();
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, to_wide(KEY).as_ptr(), 0, KEY_READ, &mut key) != 0 {
            return out;
        }
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            let null = std::ptr::null_mut();
            if RegEnumKeyExW(key, i, name.as_mut_ptr(), &mut len, null as _, null as _, null as _, null as _)
                != 0
            {
                break;
            }
            let full = from_wide(&name);
            let parts: Vec<&str> = full.split('_').collect();
            if let ([first, .., last], Some(folder)) =
                (&parts[..], registry_text(HKEY_CURRENT_USER, &format!("{KEY}\\{full}"), "PackageRootFolder"))
            {
                out.insert(format!("{first}_{last}").to_lowercase(), PathBuf::from(folder));
            }
        }
        RegCloseKey(key);
    }
    out
}

pub fn store_apps() -> Vec<App> {
    let packages = package_folders();
    let label = |item: &IShellItem, kind: SIGDN| -> Option<String> {
        unsafe {
            let raw: PWSTR = item.GetDisplayName(kind).ok()?;
            let s = raw.to_string().ok();
            CoTaskMemFree(Some(raw.0 as _));
            s
        }
    };
    let mut out = Vec::new();
    let items: Option<IEnumShellItems> = unsafe {
        SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)
            .and_then(|f| f.BindToHandler(None, &BHID_EnumItems))
            .ok()
    };
    let Some(items) = items else { return out };
    loop {
        let mut next = [None];
        if unsafe { items.Next(&mut next, None) }.is_err() {
            break;
        }
        let Some(item) = next[0].take() else { break };
        let Some(name) = label(&item, SIGDN_NORMALDISPLAY) else { continue };
        let Some(key) = label(&item, SIGDN_PARENTRELATIVEPARSING) else { continue };
        let Some((family, id)) = key.split_once('!') else { continue };
        let Some(folder) = packages.get(&family.to_lowercase()) else { continue };
        let manifest = std::fs::read_to_string(folder.join("AppxManifest.xml")).unwrap_or_default();
        if let Some(exe) = executable_in_manifest(&manifest, id) {
            out.push(from_exe(&behind_helper(folder.join(exe)).to_string_lossy(), Some(&name)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_executable_from_a_manifest() {
        let xml = r#"<Applications><Application Id="A" Executable="a.exe"/><Application Id="App" Executable="N\Notepad.exe" X="1">"#;
        assert_eq!(executable_in_manifest(xml, "App").as_deref(), Some("N\\Notepad.exe"));
        assert_eq!(executable_in_manifest(xml, "Nope"), None);
    }
}
