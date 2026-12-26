//! Handing things over to Windows: open a folder in Explorer, open a URL.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FlashWindowEx, GetForegroundWindow, GetWindowRect, SetWindowPos, FLASHWINFO, FLASHW_TIMERNOFG,
    FLASHW_TRAY, SWP_NOACTIVATE, SWP_NOZORDER,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn open_in_explorer(path: &Path) {
    let explorer = std::env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join("explorer.exe"))
        .unwrap_or_else(|| "explorer.exe".into());
    let _ = Command::new(explorer).arg(path).spawn();
}

/// Lights up the window's button in the taskbar, unless the user is looking at
/// the window: what takes a while is waited for somewhere else. (egui's own
/// command does nothing for a window that was opened behind another one.)
pub fn call_for_attention(window: HWND) {
    let flash = FLASHWINFO {
        cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
        hwnd: window,
        dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
        uCount: 0,
        dwTimeout: 0,
    };
    // SAFETY: both only read what they are given; Windows checks the handle.
    unsafe {
        if !window.is_null() && GetForegroundWindow() != window {
            FlashWindowEx(&flash);
        }
    }
}

/// The window moved, and made smaller where needed, so that all of it is in
/// `room`. Each is left, top, right, bottom.
fn inside(window: [i32; 4], room: [i32; 4]) -> [i32; 4] {
    let along = |from: i32, to: i32, first: i32, last: i32| {
        let size = (to - from).min(last - first);
        let from = from.clamp(first, last - size);
        (from, from + size)
    };
    let (left, right) = along(window[0], window[2], room[0], room[2]);
    let (top, bottom) = along(window[1], window[3], room[1], room[3]);
    [left, top, right, bottom]
}

/// Keeps the whole window above the taskbar, also on a small screen with
/// large letters. Counts in the screen's own dots, so scaling does not matter.
pub fn fit_on_screen(window: HWND) {
    let nothing = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mut at = nothing;
    let mut screen = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        rcMonitor: nothing,
        rcWork: nothing,
        dwFlags: 0,
    };
    // SAFETY: Windows checks the handles, and fills in what it is given.
    unsafe {
        if window.is_null()
            || GetWindowRect(window, &mut at) == 0
            || GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut screen) == 0
        {
            return;
        }
        let list = |r: RECT| [r.left, r.top, r.right, r.bottom];
        let [left, top, right, bottom] = inside(list(at), list(screen.rcWork));
        if [left, top, right, bottom] != list(at) {
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(window, std::ptr::null_mut(), left, top, right - left, bottom - top, flags);
        }
    }
}

pub fn open_url(url: &str) {
    let cmd = std::env::var_os("ComSpec").map(PathBuf::from).unwrap_or_else(|| "cmd.exe".into());
    let _ = Command::new(cmd).args(["/c", "start", "", url]).creation_flags(CREATE_NO_WINDOW).spawn();
}

#[cfg(test)]
mod tests {
    use super::inside;

    #[test]
    fn the_window_starts_above_the_taskbar() {
        let full_hd = [0, 0, 1920, 1032];
        let usual = [104, 104, 1240, 943];
        assert_eq!(inside(usual, full_hd), usual, "there is room for it");
        // 1120 x 800 points and the frame, at 150 % and at 200 %.
        assert_eq!(inside([78, 78, 1782, 1336], [0, 0, 1920, 1008]), [78, 0, 1782, 1008]);
        assert_eq!(inside([104, 104, 2376, 1781], [0, 0, 1920, 984]), [0, 0, 1920, 984]);
        // A second screen on the left, with the taskbar at its top.
        assert_eq!(inside([-300, 0, 820, 800], [-1280, 40, 0, 720]), [-1120, 40, 0, 720]);
    }
}
