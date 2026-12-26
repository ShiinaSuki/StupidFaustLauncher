//! User-initiated window visibility and single-instance activation.
#[cfg(windows)]
mod win {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ptr::null;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{
            FindWindowW, IsIconic, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
        },
    };

    pub struct Instance(HANDLE);

    impl Drop for Instance {
        fn drop(&mut self) {
            // SAFETY: the successful CreateMutexW call gave us ownership of this handle.
            if !self.0.is_null() {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    pub fn instance() -> Option<Instance> {
        // Isolated renderer tests must not activate or manipulate an open user window.
        #[cfg(feature = "preview")]
        if std::env::var_os("FAUST_PREVIEW_DIR").is_some() {
            return Some(Instance(std::ptr::null_mut()));
        }
        let name: Vec<u16> = "Local\\FaustLauncher.GPUI.SingleInstance\0"
            .encode_utf16()
            .collect();
        // SAFETY: NUL-terminated strings live across each Win32 call, no pointers are retained.
        unsafe {
            let instance = Instance(CreateMutexW(null(), 0, name.as_ptr()));
            if !instance.0.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                let title: Vec<u16> = "FaustLauncher\0".encode_utf16().collect();
                let hwnd = FindWindowW(null(), title.as_ptr());
                if !hwnd.is_null() {
                    ShowWindow(
                        hwnd,
                        if IsIconic(hwnd) != 0 {
                            SW_RESTORE
                        } else {
                            SW_SHOW
                        },
                    );
                    SetForegroundWindow(hwnd);
                }
                return None;
            }
            Some(instance)
        }
    }

    pub fn show(window: &gpui::Window, visible: bool) -> bool {
        let Ok(handle) = HasWindowHandle::window_handle(window) else {
            return false;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return false;
        };
        let hwnd = handle.hwnd.get() as HWND;
        // SAFETY: the raw handle is borrowed from this live window on its own thread.
        unsafe {
            ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
        }
        if visible {
            window.activate_window()
        }
        true
    }
}
#[cfg(windows)]
pub use win::*;

#[cfg(not(windows))]
pub fn instance() -> Option<()> {
    Some(())
}
#[cfg(not(windows))]
pub fn show(_window: &gpui::Window, _visible: bool) -> bool {
    false
}
