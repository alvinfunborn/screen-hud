//! Read window identity only. Never read game memory or install input hooks.
use std::collections::BTreeSet;
use windows::{
    core::{BOOL, PWSTR},
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM},
        System::{StationsAndDesktops::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
};

// System-wide hint only. It cannot tell whether an individual layer is visible.
pub fn exclusive_d3d() -> bool {
    use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN)
}

fn executable(window: HWND) -> Option<String> {
    unsafe {
        if window.0.is_null() || !IsWindowVisible(window).as_bool() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 32768];
        let mut n = buf.len() as u32;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut n,
        );
        let _ = CloseHandle(process);
        result.ok()?;
        String::from_utf16(&buf[..n as usize]).ok()
    }
}
pub fn unlocked() -> bool {
    unsafe {
        let Ok(d) = OpenInputDesktop(
            DESKTOP_CONTROL_FLAGS(0),
            false,
            DESKTOP_ACCESS_FLAGS(DESKTOP_READOBJECTS.0 | DESKTOP_SWITCHDESKTOP.0),
        ) else {
            return false;
        };
        let _ = CloseDesktop(d);
        true
    }
}
pub fn current() -> Option<String> {
    unsafe {
        let h = GetForegroundWindow();
        if IsIconic(h).as_bool() || !unlocked() {
            return None;
        }
        executable(h)
    }
}
pub fn apps() -> Vec<String> {
    unsafe extern "system" fn add(h: HWND, arg: LPARAM) -> BOOL {
        if GetWindowTextLengthW(h) > 0 {
            if let Some(path) = executable(h) {
                (*(arg.0 as *mut BTreeSet<String>)).insert(path);
            }
        }
        BOOL(1)
    }
    let mut apps = BTreeSet::<String>::new();
    unsafe {
        let _ = EnumWindows(
            Some(add),
            LPARAM((&mut apps as *mut BTreeSet<String>) as isize),
        );
    }
    apps.into_iter().collect()
}
