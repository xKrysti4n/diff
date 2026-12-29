use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use tokio::sync::mpsc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ShowWindow,
    CheckForUpdates,
    Quit,
}

#[derive(Clone)]
pub struct TrayHandle {
    main_hwnd: Arc<AtomicIsize>,
    tray_hwnd: Arc<AtomicIsize>,
    minimize_to_tray: Arc<AtomicBool>,
    allow_close: Arc<AtomicBool>,
}

impl TrayHandle {
    pub fn disabled() -> Self {
        Self {
            main_hwnd: Arc::new(AtomicIsize::new(0)),
            tray_hwnd: Arc::new(AtomicIsize::new(0)),
            minimize_to_tray: Arc::new(AtomicBool::new(false)),
            allow_close: Arc::new(AtomicBool::new(true)),
        }
    }

    pub fn set_minimize_to_tray(&self, enabled: bool) {
        self.minimize_to_tray.store(enabled, Ordering::Relaxed);
    }

    pub fn minimize_to_tray_enabled(&self) -> bool {
        self.minimize_to_tray.load(Ordering::Relaxed)
    }

    pub fn set_allow_close(&self, allow: bool) {
        self.allow_close.store(allow, Ordering::Relaxed);
    }

    pub fn is_close_allowed(&self) -> bool {
        self.allow_close.load(Ordering::Relaxed)
    }

    pub fn hide_window(&self) {
        #[cfg(windows)]
        {
            let raw = self.main_hwnd.load(Ordering::Relaxed);
            if raw != 0 {
                imp::hide_hwnd(raw);
            }
        }
    }

    pub fn show_window(&self) {
        #[cfg(windows)]
        {
            let raw = self.main_hwnd.load(Ordering::Relaxed);
            if raw != 0 {
                imp::show_hwnd(raw);
            }
        }
    }

    pub fn destroy(&self) {
        #[cfg(windows)]
        {
            let raw = self.tray_hwnd.swap(0, Ordering::Relaxed);
            if raw != 0 {
                imp::post_destroy(raw);
            }
        }
    }
}

pub const DEFAULT_DESKTOP_MUTEX_NAME: &str = "Local\\diff-desktop-single-instance-v1";

/// Per-user Win32 mutex guard ensuring only one `diff-desktop` window runs at a time.
pub struct DesktopSingleInstanceGuard {
    #[cfg(windows)]
    handle: isize,
}

impl DesktopSingleInstanceGuard {
    pub fn try_acquire(name: &str) -> Result<Option<Self>, std::io::Error> {
        #[cfg(windows)]
        {
            imp::try_acquire_mutex(name).map(|opt| opt.map(|handle| Self { handle }))
        }
        #[cfg(not(windows))]
        {
            let _ = name;
            Ok(Some(Self {}))
        }
    }
}

#[cfg(windows)]
impl Drop for DesktopSingleInstanceGuard {
    fn drop(&mut self) {
        if self.handle != 0 {
            imp::close_mutex_handle(self.handle);
            self.handle = 0;
        }
    }
}

/// Applies the embedded native `diff` window icon (big & small) to a desktop HWND
/// without spawning a separate desktop system tray icon.
pub fn apply_window_icon(main_hwnd: isize) {
    #[cfg(windows)]
    {
        if main_hwnd != 0 {
            unsafe {
                imp::apply_window_icons(main_hwnd);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = main_hwnd;
    }
}

/// Restores and brings an existing desktop HWND to the foreground.
pub fn restore_and_focus_window(main_hwnd: isize) {
    #[cfg(windows)]
    {
        if main_hwnd != 0 {
            imp::show_hwnd(main_hwnd);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = main_hwnd;
    }
}

/// Returns true when the native window is visible and not minimized (iconic).
pub fn is_window_visible_and_not_minimized(main_hwnd: isize) -> bool {
    #[cfg(windows)]
    {
        if main_hwnd == 0 {
            return true;
        }
        imp::is_hwnd_visible_and_restored(main_hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = main_hwnd;
        true
    }
}

/// Returns true when the user disabled OS client-area animations (reduced motion)
/// or explicitly set `DIFF_REDUCED_MOTION=1`.
pub fn prefers_reduced_motion() -> bool {
    if let Ok(raw) = std::env::var("DIFF_REDUCED_MOTION") {
        let trimmed = raw.trim();
        if trimmed == "1" || trimmed.eq_ignore_ascii_case("true") {
            return true;
        }
        if trimmed == "0" || trimmed.eq_ignore_ascii_case("false") {
            return false;
        }
    }
    #[cfg(windows)]
    {
        imp::os_prefers_reduced_motion()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
pub fn spawn_tray(
    main_hwnd: isize,
    minimize_to_tray_initial: bool,
) -> (TrayHandle, mpsc::UnboundedReceiver<TrayCommand>) {
    let (tx, rx) = mpsc::unbounded_channel();
    let handle = TrayHandle {
        main_hwnd: Arc::new(AtomicIsize::new(main_hwnd)),
        tray_hwnd: Arc::new(AtomicIsize::new(0)),
        minimize_to_tray: Arc::new(AtomicBool::new(minimize_to_tray_initial)),
        allow_close: Arc::new(AtomicBool::new(false)),
    };
    imp::spawn_tray_thread(handle.clone(), tx);
    (handle, rx)
}

#[cfg(not(windows))]
pub fn spawn_tray(
    _main_hwnd: isize,
    _minimize_to_tray_initial: bool,
) -> (TrayHandle, mpsc::UnboundedReceiver<TrayCommand>) {
    let (_tx, rx) = mpsc::unbounded_channel();
    (TrayHandle::disabled(), rx)
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::atomic::Ordering;
    use std::sync::{Mutex, OnceLock};

    use tokio::sync::mpsc;
    use tracing::{info, warn};
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT,
        WPARAM,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
    use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
    use windows::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, EVENT_SYSTEM_MINIMIZESTART,
        GetCursorPos, GetMessageW, HICON, ICON_BIG, ICON_SMALL, IDI_APPLICATION, IsIconic,
        IsWindowVisible, LR_DEFAULTCOLOR, LoadIconW, MF_SEPARATOR, MF_STRING, MSG, PostMessageW,
        PostQuitMessage, RegisterClassW, SPI_GETCLIENTAREAANIMATION, SW_HIDE, SW_RESTORE, SW_SHOW,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SendMessageW, SetForegroundWindow, ShowWindow,
        SystemParametersInfoW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, TrackPopupMenu,
        TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WINEVENT_OUTOFCONTEXT, WM_APP, WM_CLOSE,
        WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP,
        WM_SETICON, WNDCLASSW,
    };
    use windows::core::PCWSTR;

    use super::{TrayCommand, TrayHandle};

    const WM_TRAYICON: u32 = WM_APP + 1;
    const WM_TRAY_DESTROY: u32 = WM_APP + 2;
    const TRAY_ICON_ID: u32 = 1;

    const CMD_OPEN: usize = 1001;
    const CMD_CHECK_UPDATES: usize = 1002;
    const CMD_QUIT: usize = 1003;

    const APP_ICON_ICO: &[u8] = include_bytes!("../../../assets/icons/icon.ico");

    pub fn try_acquire_mutex(name: &str) -> Result<Option<isize>, std::io::Error> {
        let mut wide: Vec<u16> = name.encode_utf16().collect();
        wide.push(0);
        let handle = unsafe { CreateMutexW(None, true, PCWSTR(wide.as_ptr())) }
            .map_err(|_| std::io::Error::last_os_error())?;
        let last_err = unsafe { GetLastError() };
        if last_err == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(handle);
            }
            return Ok(None);
        }
        Ok(Some(handle.0 as isize))
    }

    pub fn close_mutex_handle(raw: isize) {
        unsafe {
            let _ = CloseHandle(HANDLE(raw as *mut c_void));
        }
    }

    struct TrayThreadState {
        handle: TrayHandle,
        tx: mpsc::UnboundedSender<TrayCommand>,
    }

    static TRAY_STATE: OnceLock<Mutex<Option<TrayThreadState>>> = OnceLock::new();

    fn tray_state_slot() -> &'static Mutex<Option<TrayThreadState>> {
        TRAY_STATE.get_or_init(|| Mutex::new(None))
    }

    pub fn hide_hwnd(raw: isize) {
        unsafe {
            let hwnd = HWND(raw as *mut c_void);
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }

    pub fn show_hwnd(raw: isize) {
        unsafe {
            let hwnd = HWND(raw as *mut c_void);
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }

    pub fn is_hwnd_visible_and_restored(raw: isize) -> bool {
        unsafe {
            let hwnd = HWND(raw as *mut c_void);
            IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool()
        }
    }

    pub fn os_prefers_reduced_motion() -> bool {
        let mut animations_enabled: i32 = 1;
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&mut animations_enabled as *mut i32).cast::<c_void>()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .is_ok()
        };
        ok && animations_enabled == 0
    }

    pub fn post_destroy(tray_raw: isize) {
        unsafe {
            let hwnd = HWND(tray_raw as *mut c_void);
            let _ = PostMessageW(Some(hwnd), WM_TRAY_DESTROY, WPARAM(0), LPARAM(0));
        }
    }

    /// Parses an embedded `.ico` file and creates a Win32 `HICON` closest to `target_px`.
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
        unsafe {
            CreateIconFromResourceEx(
                slice,
                true,
                0x0003_0000,
                target_px,
                target_px,
                LR_DEFAULTCOLOR,
            )
            .ok()
        }
    }

    pub unsafe fn apply_window_icons(main_raw: isize) {
        if main_raw == 0 {
            return;
        }
        let main_hwnd = HWND(main_raw as *mut c_void);
        if let Some(big) = unsafe { load_embedded_icon_sized(32) } {
            unsafe {
                SendMessageW(
                    main_hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_BIG as usize)),
                    Some(LPARAM(big.0 as isize)),
                );
            }
        }
        if let Some(small) = unsafe { load_embedded_icon_sized(16) } {
            unsafe {
                SendMessageW(
                    main_hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_SMALL as usize)),
                    Some(LPARAM(small.0 as isize)),
                );
            }
        }
    }

    unsafe extern "system" fn minimize_event_proc(
        _hook: HWINEVENTHOOK,
        event: u32,
        hwnd: HWND,
        _id_object: i32,
        _id_child: i32,
        _event_thread: u32,
        _event_time: u32,
    ) {
        if event != EVENT_SYSTEM_MINIMIZESTART {
            return;
        }
        if let Ok(guard) = tray_state_slot().lock()
            && let Some(ref st) = *guard
        {
            let main_raw = st.handle.main_hwnd.load(Ordering::Relaxed);
            if main_raw != 0 && hwnd.0 as isize == main_raw && st.handle.minimize_to_tray_enabled()
            {
                hide_hwnd(main_raw);
            }
        }
    }

    fn show_context_menu(tray_hwnd: HWND) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let open_w: Vec<u16> = "Open diff\0".encode_utf16().collect();
            let update_w: Vec<u16> = "Check for updates\0".encode_utf16().collect();
            let quit_w: Vec<u16> = "Quit diff\0".encode_utf16().collect();

            let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN, PCWSTR(open_w.as_ptr()));
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_CHECK_UPDATES,
                PCWSTR(update_w.as_ptr()),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, PCWSTR(quit_w.as_ptr()));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(tray_hwnd);
            let _ = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                Some(0),
                tray_hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_TRAYICON => {
                let mouse_msg = (lparam.0 & 0xFFFF) as u32;
                match mouse_msg {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                        if let Ok(guard) = tray_state_slot().lock()
                            && let Some(ref st) = *guard
                        {
                            st.handle.show_window();
                            let _ = st.tx.send(TrayCommand::ShowWindow);
                        }
                    }
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        show_context_menu(hwnd);
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                let cmd = wparam.0 & 0xFFFF;
                if let Ok(guard) = tray_state_slot().lock()
                    && let Some(ref st) = *guard
                {
                    match cmd {
                        CMD_OPEN => {
                            st.handle.show_window();
                            let _ = st.tx.send(TrayCommand::ShowWindow);
                        }
                        CMD_CHECK_UPDATES => {
                            st.handle.show_window();
                            let _ = st.tx.send(TrayCommand::CheckForUpdates);
                        }
                        CMD_QUIT => {
                            st.handle.set_allow_close(true);
                            let _ = st.tx.send(TrayCommand::Quit);
                        }
                        _ => {}
                    }
                }
                LRESULT(0)
            }
            WM_TRAY_DESTROY | WM_CLOSE => {
                let _ = unsafe { DestroyWindow(hwnd) };
                LRESULT(0)
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    pub fn spawn_tray_thread(handle: TrayHandle, tx: mpsc::UnboundedSender<TrayCommand>) {
        {
            let mut slot = tray_state_slot().lock().unwrap();
            *slot = Some(TrayThreadState {
                handle: handle.clone(),
                tx,
            });
        }

        std::thread::Builder::new()
            .name("diff-tray".into())
            .spawn(move || unsafe {
                let hinstance = GetModuleHandleW(None).unwrap_or_default();
                let class_name: Vec<u16> = "DiffDesktopTrayClass\0".encode_utf16().collect();

                let wc = WNDCLASSW {
                    lpfnWndProc: Some(tray_wnd_proc),
                    hInstance: hinstance.into(),
                    lpszClassName: PCWSTR(class_name.as_ptr()),
                    ..Default::default()
                };
                RegisterClassW(&wc);

                let Ok(tray_hwnd) = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    PCWSTR(class_name.as_ptr()),
                    PCWSTR(class_name.as_ptr()),
                    WINDOW_STYLE(0),
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(hinstance.into()),
                    None,
                ) else {
                    warn!("Failed to create hidden tray window");
                    return;
                };

                handle
                    .tray_hwnd
                    .store(tray_hwnd.0 as isize, Ordering::Relaxed);

                apply_window_icons(handle.main_hwnd.load(Ordering::Relaxed));

                let custom_icon = load_embedded_icon_sized(32);
                let icon = custom_icon
                    .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
                    .unwrap_or_default();

                let mut nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: tray_hwnd,
                    uID: TRAY_ICON_ID,
                    uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                    uCallbackMessage: WM_TRAYICON,
                    hIcon: icon,
                    ..Default::default()
                };
                let tip: Vec<u16> = "diff — League Companion".encode_utf16().collect();
                let copy_len = tip.len().min(nid.szTip.len() - 1);
                nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);

                if Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                    info!("System tray icon registered");
                } else {
                    warn!("Shell_NotifyIconW(NIM_ADD) failed");
                }

                let pid = GetCurrentProcessId();
                let hook = SetWinEventHook(
                    EVENT_SYSTEM_MINIMIZESTART,
                    EVENT_SYSTEM_MINIMIZESTART,
                    None,
                    Some(minimize_event_proc),
                    pid,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                if !hook.is_invalid() {
                    let _ = UnhookWinEvent(hook);
                }
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                if let Some(h) = custom_icon {
                    let _ = DestroyIcon(h);
                }
                handle.tray_hwnd.store(0, Ordering::Relaxed);
                if let Ok(mut slot) = tray_state_slot().lock() {
                    *slot = None;
                }
            })
            .ok();
    }
}
