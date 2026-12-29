//! Single-instance process guard preventing duplicate `diff-service` background processes.

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    pub const DEFAULT_MUTEX_NAME: &str = "Local\\diff-service-single-instance-v1";

    pub struct SingleInstanceGuard {
        handle: HANDLE,
    }

    // SAFETY: Win32 mutex handles can be closed from any thread when the guard drops.
    unsafe impl Send for SingleInstanceGuard {}
    unsafe impl Sync for SingleInstanceGuard {}

    impl SingleInstanceGuard {
        /// Attempts to acquire a named Windows mutex. Returns `Ok(Some(guard))` if this process
        /// is the sole owner, or `Ok(None)` if another `diff-service` instance is already running.
        pub fn try_acquire(name: &str) -> Result<Option<Self>, std::io::Error> {
            let mut wide: Vec<u16> = name.encode_utf16().collect();
            wide.push(0);
            let handle = unsafe { CreateMutexW(std::ptr::null(), 1, wide.as_ptr()) };
            if handle == 0 {
                return Err(std::io::Error::last_os_error());
            }
            let last_err = unsafe { GetLastError() };
            if last_err == ERROR_ALREADY_EXISTS {
                unsafe {
                    CloseHandle(handle);
                }
                return Ok(None);
            }
            Ok(Some(Self { handle }))
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if self.handle != 0 {
                unsafe {
                    CloseHandle(self.handle);
                }
                self.handle = 0;
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub const DEFAULT_MUTEX_NAME: &str = "diff-service-single-instance-v1";

    pub struct SingleInstanceGuard;

    impl SingleInstanceGuard {
        pub fn try_acquire(_name: &str) -> Result<Option<Self>, std::io::Error> {
            Ok(Some(Self))
        }
    }
}

pub use imp::{DEFAULT_MUTEX_NAME, SingleInstanceGuard};
