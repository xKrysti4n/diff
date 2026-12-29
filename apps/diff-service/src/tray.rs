//! Lightweight native Win32 system tray icon for `diff-service`.
//! Runs on a dedicated Win32 message-loop thread with zero extra GUI runtime overhead:
//! - Left click / double click / "Open diff": spawns or restores `diff-desktop`
//! - "Toggle Overlay HUD": starts or stops `diff-overlay`
//! - "Exit diff": triggers full service shutdown (closes overlay, UI, and service)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    OpenUi,
    ToggleOverlay,
    ExitService,
}

#[cfg(windows)]
mod win32_tray {
    use std::sync::OnceLock;

    use tokio::sync::mpsc;
    use tracing::{info, warn};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
        HICON, IDI_APPLICATION, LR_DEFAULTCOLOR, LoadIconW, MF_SEPARATOR, MF_STRING, MSG,
        PostMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow, TPM_BOTTOMALIGN,
        TPM_LEFTALIGN, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_COMMAND,
        WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
    };

    use super::TrayAction;

    const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
    const WM_TRAY_SHUTDOWN: u32 = WM_APP + 2;

    const CMD_OPEN_UI: usize = 1001;
    const CMD_TOGGLE_OVERLAY: usize = 1002;
    const CMD_EXIT: usize = 1003;

    const APP_ICON_ICO: &[u8] = include_bytes!("../../../assets/icons/icon.ico");

    unsafe fn load_embedded_icon_sized(target_px: i32) -> Option<HICON> {
        let data = APP_ICON_ICO;
        if data.len() < 6 {
            return None;
        }
        let count = u16::from_le_bytes([data[4], data[5]]) as usize;
        if count == 0 || data.len() < 6 + count * 16 {
            return None;
        }

        let mut best_idx = 0usize;
        let mut best_score = i32::MAX;
        for i in 0..count {
            let entry = 6 + i * 16;
            let w = if data[entry] == 0 {
                256
            } else {
                data[entry] as i32
            };
            let score = (w - target_px).abs();
            if score < best_score {
                best_score = score;
                best_idx = i;
            }
        }

        let entry = 6 + best_idx * 16;
        let bytes_in_res = u32::from_le_bytes([
            data[entry + 8],
            data[entry + 9],
            data[entry + 10],
            data[entry + 11],
        ]) as usize;
        let image_offset = u32::from_le_bytes([
            data[entry + 12],
            data[entry + 13],
            data[entry + 14],
            data[entry + 15],
        ]) as usize;

        if image_offset + bytes_in_res > data.len() {
            return None;
        }

        let slice = &data[image_offset..image_offset + bytes_in_res];
        let icon = unsafe {
            CreateIconFromResourceEx(
                slice.as_ptr(),
                slice.len() as u32,
                1,
                0x0003_0000,
                target_px,
                target_px,
                LR_DEFAULTCOLOR,
            )
        };
        if icon != 0 { Some(icon) } else { None }
    }

    static ACTION_TX: OnceLock<mpsc::UnboundedSender<TrayAction>> = OnceLock::new();

    pub struct TrayHandle {
        hwnd: isize,
        join: Option<std::thread::JoinHandle<()>>,
    }

    impl TrayHandle {
        pub fn shutdown(mut self) {
            if self.hwnd != 0 {
                unsafe {
                    PostMessageW(self.hwnd as HWND, WM_TRAY_SHUTDOWN, 0, 0);
                }
            }
            if let Some(j) = self.join.take() {
                let _ = j.join();
            }
        }
    }

    impl Drop for TrayHandle {
        fn drop(&mut self) {
            if self.hwnd != 0 {
                unsafe {
                    PostMessageW(self.hwnd as HWND, WM_TRAY_SHUTDOWN, 0, 0);
                }
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        let mut v: Vec<u16> = s.encode_utf16().collect();
        v.push(0);
        v
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_TRAY_CALLBACK => {
                let ev = (lparam as u32) & 0xffff;
                match ev {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                        if let Some(tx) = ACTION_TX.get() {
                            let _ = tx.send(TrayAction::OpenUi);
                        }
                    }
                    WM_RBUTTONUP => unsafe {
                        let menu = CreatePopupMenu();
                        if menu != 0 {
                            let open_lbl = wide("Open diff");
                            let hud_lbl = wide("Toggle Overlay HUD");
                            let exit_lbl = wide("Exit diff");
                            AppendMenuW(menu, MF_STRING, CMD_OPEN_UI, open_lbl.as_ptr());
                            AppendMenuW(menu, MF_STRING, CMD_TOGGLE_OVERLAY, hud_lbl.as_ptr());
                            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                            AppendMenuW(menu, MF_STRING, CMD_EXIT, exit_lbl.as_ptr());

                            let mut pt = POINT { x: 0, y: 0 };
                            GetCursorPos(&mut pt);
                            SetForegroundWindow(hwnd);
                            TrackPopupMenu(
                                menu,
                                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                                pt.x,
                                pt.y,
                                0,
                                hwnd,
                                std::ptr::null(),
                            );
                            DestroyMenu(menu);
                        }
                    },
                    _ => {}
                }
                0
            }
            WM_COMMAND => {
                let cmd = wparam & 0xffff;
                if let Some(tx) = ACTION_TX.get() {
                    match cmd {
                        CMD_OPEN_UI => {
                            let _ = tx.send(TrayAction::OpenUi);
                        }
                        CMD_TOGGLE_OVERLAY => {
                            let _ = tx.send(TrayAction::ToggleOverlay);
                        }
                        CMD_EXIT => {
                            let _ = tx.send(TrayAction::ExitService);
                        }
                        _ => {}
                    }
                }
                0
            }
            WM_TRAY_SHUTDOWN => {
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_DESTROY => {
                unsafe {
                    PostQuitMessage(0);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    pub fn spawn_tray(tx: mpsc::UnboundedSender<TrayAction>) -> Option<TrayHandle> {
        let _ = ACTION_TX.set(tx);
        let (hwnd_tx, hwnd_rx) = std::sync::mpsc::channel::<isize>();

        let join = std::thread::Builder::new()
            .name("diff-service-tray".into())
            .spawn(move || unsafe {
                let hinstance = GetModuleHandleW(std::ptr::null());
                let class_name = wide("DiffServiceTrayWindow");
                let wc = WNDCLASSW {
                    style: 0,
                    lpfnWndProc: Some(tray_wnd_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hinstance,
                    hIcon: LoadIconW(0, IDI_APPLICATION),
                    hCursor: 0,
                    hbrBackground: 0,
                    lpszMenuName: std::ptr::null(),
                    lpszClassName: class_name.as_ptr(),
                };
                RegisterClassW(&wc);

                let win_title = wide("diff service");
                let hwnd = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    win_title.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    hinstance,
                    std::ptr::null(),
                );
                let _ = hwnd_tx.send(hwnd as isize);
                if hwnd == 0 {
                    warn!("Failed to create Win32 hidden tray window");
                    return;
                }

                let custom_icon = load_embedded_icon_sized(32);
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = 1;
                nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
                nid.uCallbackMessage = WM_TRAY_CALLBACK;
                nid.hIcon = custom_icon.unwrap_or_else(|| LoadIconW(0, IDI_APPLICATION));
                let tip = wide("diff — League Companion (running in background)");
                let copy_len = tip.len().min(nid.szTip.len());
                nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);

                if Shell_NotifyIconW(NIM_ADD, &nid) == 0 {
                    warn!("Shell_NotifyIconW(NIM_ADD) failed");
                } else {
                    info!("System tray icon registered");
                }

                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                Shell_NotifyIconW(NIM_DELETE, &nid);
                if let Some(icon) = custom_icon {
                    DestroyIcon(icon);
                }
                info!("System tray icon removed");
            })
            .ok()?;

        let hwnd = hwnd_rx.recv().unwrap_or(0);
        if hwnd == 0 {
            let _ = join.join();
            return None;
        }
        Some(TrayHandle {
            hwnd,
            join: Some(join),
        })
    }
}

#[cfg(not(windows))]
mod win32_tray {
    use super::TrayAction;
    use tokio::sync::mpsc;

    pub struct TrayHandle;
    impl TrayHandle {
        pub fn shutdown(self) {}
    }

    pub fn spawn_tray(_tx: mpsc::UnboundedSender<TrayAction>) -> Option<TrayHandle> {
        None
    }
}

pub use win32_tray::{TrayHandle, spawn_tray};
