use single_instance::SingleInstance;

pub struct SingleInstanceGuard {
    _inner: SingleInstance,
    pub is_primary: bool,
}

pub fn acquire_gui_lock() -> Option<SingleInstanceGuard> {
    let instance = SingleInstance::new("BackPaint_SingleInstance").ok()?;
    let is_primary = instance.is_single();
    Some(SingleInstanceGuard {
        _inner: instance,
        is_primary,
    })
}

/// Process-wide named mutex protecting wallpaper update operations.
#[cfg(target_os = "windows")]
pub struct ApplyMutex {
    handle: windows::Win32::Foundation::HANDLE,
}

#[cfg(target_os = "windows")]
impl ApplyMutex {
    pub fn try_acquire() -> Option<Self> {
        use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
        use windows::Win32::System::Threading::CreateMutexW;
        use windows::core::w;

        unsafe {
            let handle = CreateMutexW(None, true, w!(r"Local\BackPaint_Apply_Mutex")).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = windows::Win32::Foundation::CloseHandle(handle);
                return None;
            }
            Some(Self { handle })
        }
    }
}

#[cfg(target_os = "windows")]
impl Drop for ApplyMutex {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Threading::ReleaseMutex(self.handle);
            let _ = windows::Win32::Foundation::CloseHandle(self.handle);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub struct ApplyMutex {
    _file: std::fs::File,
}

#[cfg(not(target_os = "windows"))]
impl ApplyMutex {
    pub fn try_acquire() -> Option<Self> {
        let lock_path = crate::logger::app_data_dir().join("apply.lock");
        let file = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&lock_path)
            .ok()?;
        match file.try_lock() {
            Ok(()) => Some(Self { _file: file }),
            Err(_) => None,
        }
    }
}
