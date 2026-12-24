use crate::apps::pid_of;
use crate::overlay::{send, Command};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static WATCHER_THREAD: AtomicU32 = AtomicU32::new(0);
static TARGET: AtomicIsize = AtomicIsize::new(0);
const FOLLOW_PID: u32 = WM_APP + 1;

unsafe extern "system" fn front_changed(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    send(Command::CheckForeground);
}

unsafe extern "system" fn target_changed(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if object != OBJID_WINDOW || child != 0 || hwnd as isize != TARGET.load(Ordering::SeqCst) {
        return;
    }
    match event {
        EVENT_OBJECT_LOCATIONCHANGE => send(Command::FollowTarget),
        EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE | EVENT_OBJECT_SHOW => send(Command::CheckForeground),
        _ => {}
    }
}

pub fn watch() {
    unsafe {
        let flags = WINEVENT_OUTOFCONTEXT;
        let none = std::ptr::null_mut();
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            none,
            Some(front_changed),
            0,
            0,
            flags,
        );
        SetWinEventHook(
            EVENT_SYSTEM_MINIMIZESTART,
            EVENT_SYSTEM_MINIMIZEEND,
            none,
            Some(front_changed),
            0,
            0,
            flags,
        );
        let mut msg: MSG = std::mem::zeroed();
        PeekMessageW(&mut msg, none, 0, 0, PM_NOREMOVE);
        WATCHER_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
        let mut following: HWINEVENTHOOK = std::ptr::null_mut();
        while GetMessageW(&mut msg, none, 0, 0) > 0 {
            if msg.message == FOLLOW_PID {
                if !following.is_null() {
                    UnhookWinEvent(following);
                    following = std::ptr::null_mut();
                }
                if msg.wParam != 0 {
                    following = SetWinEventHook(
                        EVENT_OBJECT_DESTROY,
                        EVENT_OBJECT_LOCATIONCHANGE,
                        none,
                        Some(target_changed),
                        msg.wParam as u32,
                        0,
                        flags,
                    );
                }
            } else {
                DispatchMessageW(&msg);
            }
        }
    }
}

pub fn follow_window(hwnd: isize) {
    TARGET.store(hwnd, Ordering::SeqCst);
    let pid = if hwnd == 0 { 0 } else { pid_of(hwnd as HWND) };
    unsafe { PostThreadMessageW(WATCHER_THREAD.load(Ordering::SeqCst), FOLLOW_PID, pid as usize, 0) };
}
