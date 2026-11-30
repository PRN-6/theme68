use theme68_common::{Result, Theme68Error};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
    TOKEN_USER,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Returns the current process user's Windows SID string (e.g. `S-1-5-21-...`).
pub fn current_user_sid_string() -> Result<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)
            .map_err(|e| Theme68Error::Windows(format!("OpenProcessToken failed: {e}")))?;

        let _token_guard = HandleCloser(token);

        let mut needed_len = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed_len);
        if needed_len == 0 {
            return Err(Theme68Error::Windows(
                "GetTokenInformation returned zero size".to_string(),
            ));
        }

        // TOKEN_USER contains a pointer and requires pointer-aligned storage.
        let mut buffer = vec![0usize; (needed_len as usize).div_ceil(std::mem::size_of::<usize>())];
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            needed_len,
            &mut needed_len,
        )
        .map_err(|e| Theme68Error::Windows(format!("GetTokenInformation failed: {e}")))?;

        let token_user = &*(buffer.as_ptr().cast::<TOKEN_USER>());
        let mut sid_pwstr = windows::core::PWSTR::null();
        ConvertSidToStringSidW(token_user.User.Sid, &mut sid_pwstr)
            .map_err(|e| Theme68Error::Windows(format!("ConvertSidToStringSidW failed: {e}")))?;

        let _sid_guard = LocalFreeGuard(HLOCAL(sid_pwstr.0.cast()));
        sid_pwstr
            .to_string()
            .map_err(|e| Theme68Error::Windows(format!("SID UTF-16 decode failed: {e}")))
    }
}

/// Owned Windows `SECURITY_DESCRIPTOR` restricting Named Pipe access to LocalSystem
/// and the current user SID.
pub struct PipeSecurityDescriptor {
    descriptor: PSECURITY_DESCRIPTOR,
}

impl PipeSecurityDescriptor {
    /// Builds a restrictive DACL allowing only `SY` (LocalSystem) and the current user SID.
    pub fn for_current_user() -> Result<Self> {
        let sid = current_user_sid_string()?;
        // D:P(A;;GA;;;SY)(A;;GA;;;<USER_SID>) — Protected DACL, Generic All for SYSTEM and current user only.
        let sddl = format!("D:P(A;;GA;;;SY)(A;;GA;;;{sid})");
        let wide: Vec<u16> = sddl.encode_utf16().chain(std::iter::once(0)).collect();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();

        // SAFETY: `wide` is NUL-terminated UTF-16 and `descriptor` is freed via `LocalFree` on Drop.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(wide.as_ptr()),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
            .map_err(|e| Theme68Error::Security(format!("failed to build pipe DACL: {e}")))?;
        }

        Ok(Self { descriptor })
    }

    /// Returns `SECURITY_ATTRIBUTES` borrowing the owned descriptor.
    pub fn as_security_attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.descriptor.0,
            bInheritHandle: false.into(),
        }
    }
}

impl Drop for PipeSecurityDescriptor {
    fn drop(&mut self) {
        if !self.descriptor.0.is_null() {
            // SAFETY: descriptor was allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW.
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.descriptor.0)));
            }
        }
    }
}

struct HandleCloser(HANDLE);
impl Drop for HandleCloser {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

struct LocalFreeGuard(HLOCAL);
impl Drop for LocalFreeGuard {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            unsafe {
                let _ = LocalFree(Some(self.0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_current_user_sid_and_pipe_dacl() {
        let sid = current_user_sid_string().unwrap();
        assert!(sid.starts_with("S-1-"));
        let sd = PipeSecurityDescriptor::for_current_user().unwrap();
        let sa = sd.as_security_attributes();
        assert!(!sa.lpSecurityDescriptor.is_null());
    }
}
