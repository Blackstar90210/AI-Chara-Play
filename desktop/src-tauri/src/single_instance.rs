#[cfg(windows)]
mod win32 {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    const MUTEX_NAME: &str = r"Local\AI_Chara_Play_V2_SingleInstance_Mutex";

    pub struct SingleInstanceGuard {
        handle: HANDLE,
    }

    impl SingleInstanceGuard {
        fn empty() -> Self {
            Self {
                handle: ptr::null_mut(),
            }
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
                self.handle = ptr::null_mut();
            }
        }
    }

    fn to_wide_null(value: &str) -> Vec<u16> {
        OsStr::new(value)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn focus_existing_window(window_title: &str) {
        let title_wide = to_wide_null(window_title);
        unsafe {
            let hwnd = FindWindowW(ptr::null(), title_wide.as_ptr());
            if !hwnd.is_null() {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                } else {
                    ShowWindow(hwnd, SW_SHOW);
                }
                SetForegroundWindow(hwnd);
            }
        }
    }

    /// Acquisisce un Mutex Win32 per impedire l'avvio di istanze duplicate.
    /// Se un'istanza di AI Chara-Play è già attiva, porta in primo piano
    /// la sua finestra e restituisce `None`.
    pub fn acquire_or_focus_existing(window_title: &str) -> Option<SingleInstanceGuard> {
        let mutex_wide = to_wide_null(MUTEX_NAME);
        unsafe {
            let handle = CreateMutexW(ptr::null(), 0, mutex_wide.as_ptr());
            if handle.is_null() {
                // In caso di errore di sistema imprevisto, non blocca l'avvio dell'app.
                return Some(SingleInstanceGuard::empty());
            }

            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                focus_existing_window(window_title);
                return None;
            }

            Some(SingleInstanceGuard { handle })
        }
    }
}

#[cfg(not(windows))]
mod win32 {
    pub struct SingleInstanceGuard;

    pub fn acquire_or_focus_existing(_window_title: &str) -> Option<SingleInstanceGuard> {
        Some(SingleInstanceGuard)
    }
}

pub use win32::{acquire_or_focus_existing, SingleInstanceGuard};
