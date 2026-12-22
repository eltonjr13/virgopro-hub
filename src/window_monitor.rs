#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveWindowApp {
    pub exe_name: String,
    pub full_path: String,
}

#[cfg(windows)]
pub fn get_foreground_app() -> Option<ActiveWindowApp> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };

    struct HandleGuard(HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }

        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let _guard = HandleGuard(handle);

        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        if ok == 0 || len == 0 {
            return None;
        }

        let full_path = OsString::from_wide(&buf[..len as usize])
            .to_string_lossy()
            .into_owned();
        let exe_name = full_path
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(&full_path)
            .to_string();

        if exe_name.is_empty() {
            None
        } else {
            Some(ActiveWindowApp {
                exe_name,
                full_path,
            })
        }
    }
}

#[cfg(not(windows))]
pub fn get_foreground_app() -> Option<ActiveWindowApp> {
    None
}
