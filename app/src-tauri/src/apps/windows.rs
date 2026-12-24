use super::games::game_folders;
use super::{app_id, from_exe};
use crate::native_window::is_cloaked;
use crate::store::App;
use crate::win32::from_wide;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WINDOWS_SHELL_PROCESSES: [&str; 9] = [
    "searchhost.exe",
    "searchapp.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "lockapp.exe",
    "textinputhost.exe",
    "applicationframehost.exe",
    "consent.exe",
    "shellhost.exe",
];

fn exe_of(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

pub fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    from_wide(&buf)
}

fn pid_inside_frame(frame: HWND) -> Option<u32> {
    unsafe extern "system" fn each(child: HWND, found: LPARAM) -> i32 {
        let found = &mut *(found as *mut (u32, u32));
        let pid = pid_of(child);
        if pid != found.0 {
            found.1 = pid;
            return 0;
        }
        1
    }
    let mut found = (pid_of(frame), 0u32);
    unsafe { EnumChildWindows(frame, Some(each), &mut found as *mut _ as LPARAM) };
    (found.1 != 0).then_some(found.1)
}

fn program_of_window(hwnd: HWND) -> Option<(u32, String)> {
    let class = class_of(hwnd);
    let pid = if class == "ApplicationFrameWindow" { pid_inside_frame(hwnd)? } else { pid_of(hwnd) };
    let exe = exe_of(pid)?;
    let file = exe.rsplit('\\').next()?.to_lowercase();
    if WINDOWS_SHELL_PROCESSES.contains(&file.as_str())
        || (file == "explorer.exe" && class != "CabinetWClass")
    {
        return None;
    }
    Some((pid, exe))
}

pub fn app_of_window(hwnd: HWND) -> Option<(u32, App)> {
    program_of_window(hwnd).map(|(pid, exe)| (pid, from_exe(&exe, None)))
}

pub fn is_frame(hwnd: HWND) -> bool {
    class_of(hwnd) == "ApplicationFrameWindow"
}

pub fn open_windows() -> Vec<(u32, String)> {
    let folders = game_folders();
    let is_open = |hwnd: HWND| {
        let class = class_of(hwnd);
        let store = class == "ApplicationFrameWindow" || class == "Windows.UI.Core.CoreWindow";
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            IsWindowVisible(hwnd) != 0
                && GetWindowRect(hwnd, &mut r) != 0
                && r.right - r.left > 1
                && r.bottom - r.top > 1
                && !(store && is_cloaked(hwnd))
        }
    };
    all_windows()
        .into_iter()
        .filter(|h| is_open(*h))
        .filter_map(program_of_window)
        .map(|(pid, exe)| (pid, app_id(&exe, &folders)))
        .collect()
}

fn is_app_window(hwnd: HWND) -> bool {
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        IsWindowVisible(hwnd) != 0
            && GetWindowTextLengthW(hwnd) > 0
            && style & WS_EX_TOOLWINDOW == 0
            && GetWindowRect(hwnd, &mut r) != 0
            && r.right > r.left
            && !is_cloaked(hwnd)
    }
}

fn all_windows() -> Vec<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, list: LPARAM) -> i32 {
        (*(list as *mut Vec<HWND>)).push(hwnd);
        1
    }
    let mut all: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(each), &mut all as *mut _ as LPARAM) };
    all
}

pub fn running() -> Vec<App> {
    let me = std::process::id();
    let windows = all_windows().into_iter().filter(|h| is_app_window(*h) && pid_of(*h) != me);
    windows.filter_map(app_of_window).map(|(_, app)| app).collect()
}
