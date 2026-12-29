use std::thread;
use std::time::Duration;

use egui_winit::winit::event_loop::EventLoopProxy;
use egui_winit::winit::window::Window;
use tracing::info;

use crate::state::{OverlayEvent, WindowBounds};

#[cfg(windows)]
mod imp {
    use super::*;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_SHIFT, VK_TAB,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, FindWindowW, GetClientRect, GetCursorPos, GetForegroundWindow,
        GetMessageW, GetWindowLongPtrW, IsIconic, IsWindow, IsWindowVisible, SetTimer,
        SetWindowLongPtrW, SetWindowPos, TranslateMessage, EVENT_OBJECT_LOCATIONCHANGE,
        EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
        EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART, GWL_EXSTYLE, HWND_TOPMOST, MSG,
        OBJID_WINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WINEVENT_OUTOFCONTEXT,
        WINEVENT_SKIPOWNPROCESS, WM_TIMER, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    static TRACKED_CLIENT_HWND: AtomicIsize = AtomicIsize::new(0);
    static TRACKED_GAME_HWND: AtomicIsize = AtomicIsize::new(0);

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

    fn load_hwnd(slot: &AtomicIsize) -> Option<HWND> {
        let raw = slot.load(Ordering::Relaxed);
        if raw == 0 {
            None
        } else {
            Some(HWND(raw as *mut core::ffi::c_void))
        }
    }

    fn store_hwnd(slot: &AtomicIsize, hwnd: Option<HWND>) {
        let raw = hwnd.map(|h| h.0 as isize).unwrap_or(0);
        slot.store(raw, Ordering::Relaxed);
    }

    fn query_hwnd_bounds(hwnd: HWND, fg: HWND) -> Option<WindowBounds> {
        unsafe {
            if hwnd.is_invalid()
                || !IsWindow(Some(hwnd)).as_bool()
                || !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
            {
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
            Some(WindowBounds {
                left: origin.x as f32,
                top: origin.y as f32,
                width,
                height,
                foreground: fg == hwnd,
            })
        }
    }

    fn find_window_hwnd(class_name: Option<&str>, title: &str) -> Option<HWND> {
        unsafe {
            let class_w = class_name.map(wide_null);
            let title_w = wide_null(title);
            let class_ptr = class_w
                .as_ref()
                .map(|v| PCWSTR(v.as_ptr()))
                .unwrap_or(PCWSTR::null());
            let hwnd = FindWindowW(class_ptr, PCWSTR(title_w.as_ptr())).ok()?;
            if hwnd.is_invalid() {
                None
            } else {
                Some(hwnd)
            }
        }
    }

    /// Reads the latest exact client-area bounds of the already-discovered League windows
    /// in <2 microseconds (zero `FindWindowW` calls). Called right before rendering a frame
    /// so fast window drags never render stale queued coordinates.
    pub fn sample_tracked_bounds() -> (Option<WindowBounds>, Option<WindowBounds>) {
        let fg = unsafe { GetForegroundWindow() };
        let client = load_hwnd(&TRACKED_CLIENT_HWND).and_then(|h| query_hwnd_bounds(h, fg));
        let game = load_hwnd(&TRACKED_GAME_HWND).and_then(|h| query_hwnd_bounds(h, fg));
        (client, game)
    }

    fn refresh_discovered_hwnds() {
        let client = find_window_hwnd(Some("RCLIENT"), "League of Legends");
        let game = find_window_hwnd(Some("RiotWindowClass"), "League of Legends (TM) Client");
        store_hwnd(&TRACKED_CLIENT_HWND, client);
        store_hwnd(&TRACKED_GAME_HWND, game);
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

    struct TrackerState {
        proxy: EventLoopProxy<OverlayEvent>,
        last_client: Option<WindowBounds>,
        last_game: Option<WindowBounds>,
        closed: bool,
    }

    thread_local! {
        static TRACKER: RefCell<Option<TrackerState>> = const { RefCell::new(None) };
    }

    fn emit_if_changed(rediscover: bool) {
        if rediscover {
            refresh_discovered_hwnds();
        }
        let (client, game) = sample_tracked_bounds();
        TRACKER.with(|cell| {
            let mut borrow = cell.borrow_mut();
            let Some(st) = borrow.as_mut() else {
                return;
            };
            if st.closed {
                return;
            }
            if client != st.last_client || game != st.last_game {
                st.last_client = client;
                st.last_game = game;
                if st
                    .proxy
                    .send_event(OverlayEvent::ClientWindowUpdated {
                        league_client: client,
                        league_game: game,
                    })
                    .is_err()
                {
                    st.closed = true;
                }
            }
        });
    }

    unsafe extern "system" fn win_event_proc(
        _hook: HWINEVENTHOOK,
        event: u32,
        hwnd: HWND,
        id_object: i32,
        id_child: i32,
        _event_thread: u32,
        _event_time: u32,
    ) {
        if event == EVENT_OBJECT_LOCATIONCHANGE {
            // Ignore non-window objects (carets, cursors, child widgets) immediately.
            if id_object != OBJID_WINDOW.0 || id_child != 0 || hwnd.is_invalid() {
                return;
            }
            let raw = hwnd.0 as isize;
            let is_tracked = raw == TRACKED_CLIENT_HWND.load(Ordering::Relaxed)
                || raw == TRACKED_GAME_HWND.load(Ordering::Relaxed);
            if !is_tracked {
                return;
            }
            emit_if_changed(false);
        } else {
            // Foreground, minimize, or move/size start/end: rediscover if needed and update.
            let missing = TRACKED_CLIENT_HWND.load(Ordering::Relaxed) == 0
                || TRACKED_GAME_HWND.load(Ordering::Relaxed) == 0;
            emit_if_changed(missing);
        }
    }

    /// Event-driven Win32 window tracker using `SetWinEventHook` (`WINEVENT_OUTOFCONTEXT`,
    /// 100% Vanguard-safe, no DLL injection):
    /// - Fires synchronously on every `EVENT_OBJECT_LOCATIONCHANGE` of League Client or Game,
    ///   eliminating the ~31ms Windows `sleep(16ms)` polling lag during fast window drags.
    /// - Uses a lightweight 250ms `WM_TIMER` only to discover newly opened/closed League windows.
    pub fn spawn_window_tracker(proxy: EventLoopProxy<OverlayEvent>) {
        thread::spawn(move || {
            TRACKER.with(|cell| {
                *cell.borrow_mut() = Some(TrackerState {
                    proxy,
                    last_client: None,
                    last_game: None,
                    closed: false,
                });
            });

            // Initial discovery before entering the message pump
            emit_if_changed(true);

            unsafe {
                let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
                let hooks = [
                    SetWinEventHook(
                        EVENT_OBJECT_LOCATIONCHANGE,
                        EVENT_OBJECT_LOCATIONCHANGE,
                        None,
                        Some(win_event_proc),
                        0,
                        0,
                        flags,
                    ),
                    SetWinEventHook(
                        EVENT_SYSTEM_FOREGROUND,
                        EVENT_SYSTEM_FOREGROUND,
                        None,
                        Some(win_event_proc),
                        0,
                        0,
                        flags,
                    ),
                    SetWinEventHook(
                        EVENT_SYSTEM_MOVESIZESTART,
                        EVENT_SYSTEM_MOVESIZEEND,
                        None,
                        Some(win_event_proc),
                        0,
                        0,
                        flags,
                    ),
                    SetWinEventHook(
                        EVENT_SYSTEM_MINIMIZESTART,
                        EVENT_SYSTEM_MINIMIZEEND,
                        None,
                        Some(win_event_proc),
                        0,
                        0,
                        flags,
                    ),
                ];

                let _timer = SetTimer(None, 0, 250, None);
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    if msg.message == WM_TIMER {
                        emit_if_changed(true);
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);

                    let should_exit = TRACKER.with(|c| {
                        c.borrow().as_ref().map(|s| s.closed).unwrap_or(true)
                    });
                    if should_exit {
                        break;
                    }
                }

                for hook in hooks {
                    if !hook.is_invalid() {
                        let _ = UnhookWinEvent(hook);
                    }
                }
            }

            TRACKER.with(|cell| {
                *cell.borrow_mut() = None;
            });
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
    pub fn sample_tracked_bounds() -> (Option<WindowBounds>, Option<WindowBounds>) {
        (None, None)
    }
    pub fn cursor_position() -> Option<(f32, f32)> {
        None
    }
}

pub use imp::{
    apply_overlay_styles, cursor_position, sample_tracked_bounds, spawn_global_hotkeys,
    spawn_window_tracker,
};
