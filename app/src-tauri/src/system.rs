use crate::overlay::{send, Command};
use crate::win32::to_wide;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, MessageBoxW, ASFW_ANY, MB_ICONWARNING,
};

fn profile_object_name(what: &str) -> Vec<u16> {
    let copy = crate::store::separate_profile()
        .map(|d| format!("-{}", d.to_string_lossy().replace(['\\', '/', ':'], "-")))
        .unwrap_or_default();
    to_wide(&format!("Local\\{what}{copy}"))
}

pub fn claim_single_instance() -> bool {
    unsafe {
        let event = CreateEventW(std::ptr::null(), 0, 0, profile_object_name("GhostNotes-Open").as_ptr());
        if event.is_null() {
            return true;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            AllowSetForegroundWindow(ASFW_ANY);
            SetEvent(event);
            return false;
        }
        let event = event as isize;
        std::thread::spawn(move || {
            while WaitForSingleObject(event as _, INFINITE) == 0 {
                send(Command::OpenMainWindow("notes"));
            }
        });
        true
    }
}

pub fn listen_for_quit(on_quit: impl FnOnce() + Send + 'static) {
    let name = profile_object_name("StudioApps-Quit-ghostnotes");
    std::thread::spawn(move || unsafe {
        let event = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
        if !event.is_null() && WaitForSingleObject(event, INFINITE) == 0 {
            on_quit();
        }
    });
}

pub fn show_warning(message: &str) {
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            to_wide(message).as_ptr(),
            to_wide("Ghost Notes").as_ptr(),
            MB_ICONWARNING,
        );
    }
}

pub fn start_with_windows(on: bool) -> Result<(), String> {
    if crate::store::separate_profile().is_some() {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let command = to_wide(&format!("\"{}\" --background", exe.display()));
    let (key, name) = (to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), to_wide("GhostNotes"));
    let code = unsafe {
        if on {
            let size = (command.len() * 2) as u32;
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                command.as_ptr() as _,
                size,
            )
        } else {
            match RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) {
                ERROR_FILE_NOT_FOUND => 0,
                code => code,
            }
        }
    };
    if code == 0 {
        Ok(())
    } else {
        Err(format!("Windows refused to change that (code {code})"))
    }
}
