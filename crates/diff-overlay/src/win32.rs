use std::thread;
use std::time::Duration;

use egui_winit::winit::event_loop::EventLoopProxy;
use egui_winit::winit::window::Window;
use tracing::info;

use crate::state::{OverlayEvent, WindowBounds};

#[cfg(windows)]
mod imp {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_SHIFT, VK_TAB,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW,
        IsIconic, IsWindowVisible, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    fn hwnd_from_window(window: &Window) -> Option<HWND> {
        let handle = window.window_handle().ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut core::ffi::c_void)),
            _ => None,
        }
    }

    fn wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn query_window_bounds(class_name: Option<&str>, title: &str) -> Option<WindowBounds> {
        unsafe {
            let class_w = class_name.map(wide_null);
            let title_w = wide_null(title);
            let class_ptr = class_w
                .as_ref()
                .map(|v| PCWSTR(v.as_ptr()))
                .unwrap_or(PCWSTR::null());
            let hwnd = FindWindowW(class_ptr, PCWSTR(title_w.as_ptr())).ok()?;
            if hwnd.is_invalid() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return None;
            }
            let mut rc = RECT::default();
            if GetClientRect(hwnd, &mut rc).is_err() {
                return None;
            }
            let width = (rc.right - rc.left) as f32;
            let height = (rc.bottom - rc.top) as f32;
            if width < 320.0 || height < 200.0 {
                return None;
            }
            let mut origin = POINT { x: 0, y: 0 };
            if !ClientToScreen(hwnd, &mut origin).as_bool() {
                return None;
            }
            let fg = GetForegroundWindow();
            Some(WindowBounds {
                left: origin.x as f32,
                top: origin.y as f32,
                width,
                height,
                foreground: fg == hwnd,
            })
        }
    }

    pub fn cursor_position() -> Option<(f32, f32)> {
        unsafe {
            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_ok() {
                Some((pt.x as f32, pt.y as f32))
            } else {
                None
            }
        }
    }

    /// Configures Win32 extended styles once (or when click-through lock toggles).
    /// - Clears `WS_EX_APPWINDOW` and sets `WS_EX_TOOLWINDOW` so the overlay NEVER appears on the taskbar.
    /// - Never called on TAB press/release (visibility is handled purely by clearing the swapchain to transparent),
    ///   eliminating DWM window-tree churn and FPS drops.
    pub fn apply_overlay_styles(window: &Window, click_through: bool) {
        let Some(hwnd) = hwnd_from_window(window) else {
            return;
        };
        unsafe {
            let mut ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            ex &= !WS_EX_APPWINDOW.0;
            ex |= WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0;
            if click_through {
                ex |= WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0;
            } else {
                ex &= !(WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0);
            }
            let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex as isize);

            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        let _ = window.set_cursor_hittest(!click_through);
    }

    fn is_down(vk: i32) -> bool {
        unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
    }

    /// Lightweight global key listener using read-only `GetAsyncKeyState` polling (20ms).
    /// - Hold `TAB`: Show overlay while held (syncs cleanly with LoL's scoreboard)
    /// - `Ctrl + Shift + D`: Pin / unpin overlay visible without holding TAB
    /// - `Ctrl + Shift + L`: Toggle click-through lock
    /// - `Ctrl + Shift + A`: Pin + unlock + focus ARAM Mayhem augment search
    /// - `Ctrl + Shift + P`: Toggle augment banner placement (On-Card vs Above-Card)
    pub fn spawn_global_hotkeys(proxy: EventLoopProxy<OverlayEvent>) {
        thread::spawn(move || {
            info!(
                "Global keys active: Hold TAB (show), Ctrl+Shift+D (pin), Ctrl+Shift+L (lock), Ctrl+Shift+A (augments), Ctrl+Shift+P (placement)"
            );

            let mut prev_tab = false;
            let mut prev_d = false;
            let mut prev_l = false;
            let mut prev_a = false;
            let mut prev_p = false;

            loop {
                let cur_tab = is_down(VK_TAB.0 as i32);
                if cur_tab != prev_tab {
                    if proxy.send_event(OverlayEvent::TabHeld(cur_tab)).is_err() {
                        break;
                    }
                    prev_tab = cur_tab;
                }

                let mods = is_down(VK_CONTROL.0 as i32) && is_down(VK_SHIFT.0 as i32);
                let cur_d = mods && is_down(b'D' as i32);
                let cur_l = mods && is_down(b'L' as i32);
                let cur_a = mods && is_down(b'A' as i32);
                let cur_p = mods && is_down(b'P' as i32);

                if cur_d && !prev_d && proxy.send_event(OverlayEvent::HotkeyTogglePin).is_err() {
                    break;
                }
                if cur_l
                    && !prev_l
                    && proxy
                        .send_event(OverlayEvent::HotkeyToggleClickThrough)
                        .is_err()
                {
                    break;
                }
                if cur_a
                    && !prev_a
                    && proxy
                        .send_event(OverlayEvent::HotkeyFocusAugments)
                        .is_err()
                {
                    break;
                }
                if cur_p
                    && !prev_p
                    && proxy
                        .send_event(OverlayEvent::HotkeyTogglePlacement)
                        .is_err()
                {
                    break;
                }

                prev_d = cur_d;
                prev_l = cur_l;
                prev_a = cur_a;
                prev_p = cur_p;

                thread::sleep(Duration::from_millis(20));
            }
        });
    }

    /// Lightweight Win32 window tracker:
    /// - Polls at 16ms (~60 Hz) while League Client or Game is foreground so dragging the window
    ///   keeps the overlay glued with zero lag (< 0.03% CPU).
    /// - Drops to 250ms when neither window is foreground (0% idle CPU).
    pub fn spawn_window_tracker(proxy: EventLoopProxy<OverlayEvent>) {
        thread::spawn(move || {
            let mut last_client: Option<WindowBounds> = None;
            let mut last_game: Option<WindowBounds> = None;

            loop {
                let client = query_window_bounds(Some("RCLIENT"), "League of Legends");
                let game = query_window_bounds(
                    Some("RiotWindowClass"),
                    "League of Legends (TM) Client",
                );

                let any_fg = client.map(|b| b.foreground).unwrap_or(false)
                    || game.map(|b| b.foreground).unwrap_or(false);

                if client != last_client || game != last_game {
                    last_client = client;
                    last_game = game;
                    if proxy
                        .send_event(OverlayEvent::ClientWindowUpdated {
                            league_client: client,
                            league_game: game,
                        })
                        .is_err()
                    {
                        break;
                    }
                }

                thread::sleep(Duration::from_millis(if any_fg { 16 } else { 250 }));
            }
        });
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn apply_overlay_styles(window: &Window, click_through: bool) {
        let _ = window.set_cursor_hittest(!click_through);
    }
    pub fn spawn_global_hotkeys(_proxy: EventLoopProxy<OverlayEvent>) {}
    pub fn spawn_window_tracker(_proxy: EventLoopProxy<OverlayEvent>) {}
    pub fn cursor_position() -> Option<(f32, f32)> {
        None
    }
}

pub use imp::{apply_overlay_styles, cursor_position, spawn_global_hotkeys, spawn_window_tracker};
