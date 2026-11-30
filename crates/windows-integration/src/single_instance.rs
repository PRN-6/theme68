use crate::to_wide_null;
use theme68_common::{Result, Theme68Error};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;

/// Named Win32 mutex guard ensuring only one instance of a process runs per user session.
pub struct SingleInstanceGuard {
    handle: HANDLE,
}

unsafe impl Send for SingleInstanceGuard {}
unsafe impl Sync for SingleInstanceGuard {}

impl SingleInstanceGuard {
    /// Attempts to acquire a named mutex (`Local\<name>`).
    /// Returns `Ok(Some(guard))` if acquired, `Ok(None)` if another instance already holds it.
    pub fn try_acquire(mutex_name: &str) -> Result<Option<Self>> {
        let wide = to_wide_null(mutex_name);
        // SAFETY: `wide` is NUL-terminated UTF-16 and owned for the call duration.
        unsafe {
            let handle = CreateMutexW(None, true, PCWSTR(wide.as_ptr())).map_err(|e| {
                Theme68Error::Windows(format!("CreateMutexW('{mutex_name}') failed: {e}"))
            })?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return Ok(None);
            }
            Ok(Some(Self { handle }))
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            // SAFETY: handle was created by CreateMutexW and is closed once on Drop.
            unsafe {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_single_instance_per_mutex_name() {
        let name = format!("Local\\theme68_test_mutex_{}", std::process::id());
        let first = SingleInstanceGuard::try_acquire(&name).unwrap();
        assert!(first.is_some());
        let second = SingleInstanceGuard::try_acquire(&name).unwrap();
        assert!(second.is_none());
        drop(first);
        let third = SingleInstanceGuard::try_acquire(&name).unwrap();
        assert!(third.is_some());
    }
}
