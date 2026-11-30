use crate::to_wide_null;
use theme68_common::{Result, Theme68Error};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_BINARY, REG_DWORD, REG_EXPAND_SZ,
    REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};

struct RegKeyGuard(HKEY);
impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

pub fn hkcu_read_dword(subkey: &str, value_name: &str) -> Result<Option<u32>> {
    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        );
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if status != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegOpenKeyExW('{subkey}') failed: {:?}",
                status
            )));
        }
        let _guard = RegKeyGuard(hkey);

        let mut data = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let mut kind = REG_VALUE_TYPE::default();
        let q = RegQueryValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            None,
            Some(&mut kind),
            Some((&mut data as *mut u32).cast()),
            Some(&mut size),
        );
        if q == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if q != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegQueryValueExW('{value_name}') failed: {:?}",
                q
            )));
        }
        Ok(Some(data))
    }
}

pub fn hkcu_write_dword(subkey: &str, value_name: &str, value: u32) -> Result<()> {
    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            Some(0),
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        );
        if status != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegCreateKeyExW('{subkey}') failed: {:?}",
                status
            )));
        }
        let _guard = RegKeyGuard(hkey);

        let bytes = value.to_le_bytes();
        let s = RegSetValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            Some(0),
            REG_DWORD,
            Some(&bytes),
        );
        if s != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegSetValueExW('{value_name}') failed: {:?}",
                s
            )));
        }
        Ok(())
    }
}

pub fn hkcu_read_string(subkey: &str, value_name: &str) -> Result<Option<String>> {
    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        );
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if status != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegOpenKeyExW('{subkey}') failed: {:?}",
                status
            )));
        }
        let _guard = RegKeyGuard(hkey);

        let mut size = 0u32;
        let mut kind = REG_VALUE_TYPE::default();
        let probe = RegQueryValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        );
        if probe == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if probe != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegQueryValueExW('{value_name}') failed: {:?}",
                probe
            )));
        }
        if size == 0 {
            return Ok(Some(String::new()));
        }

        let mut buf = vec![0u8; size as usize];
        let read = RegQueryValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            None,
            Some(&mut kind),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        );
        if read != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegQueryValueExW('{value_name}') read failed: {:?}",
                read
            )));
        }

        if kind != REG_SZ && kind != REG_EXPAND_SZ {
            return Err(Theme68Error::Windows(format!(
                "Registry value '{value_name}' has non-string type {:?}",
                kind
            )));
        }

        let u16_slice: Vec<u16> = buf[..size as usize]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        let end = u16_slice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(u16_slice.len());
        Ok(Some(String::from_utf16_lossy(&u16_slice[..end])))
    }
}

pub fn hkcu_write_string(subkey: &str, value_name: &str, value: &str) -> Result<()> {
    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    let data_w = to_wide_null(value);
    let bytes: Vec<u8> = data_w.iter().flat_map(|c| c.to_le_bytes()).collect();

    unsafe {
        let mut hkey = HKEY::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            Some(0),
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        );
        if status != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegCreateKeyExW('{subkey}') failed: {:?}",
                status
            )));
        }
        let _guard = RegKeyGuard(hkey);

        let s = RegSetValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            Some(0),
            REG_SZ,
            Some(&bytes),
        );
        if s != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegSetValueExW('{value_name}') failed: {:?}",
                s
            )));
        }
        Ok(())
    }
}

pub fn hkcu_delete_value(subkey: &str, value_name: &str) -> Result<()> {
    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            Some(0),
            KEY_WRITE,
            &mut hkey,
        );
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        if status != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegOpenKeyExW('{subkey}') failed: {:?}",
                status
            )));
        }
        let _guard = RegKeyGuard(hkey);

        let del = RegDeleteValueW(hkey, PCWSTR(value_w.as_ptr()));
        if del != ERROR_SUCCESS && del != ERROR_FILE_NOT_FOUND {
            return Err(Theme68Error::Windows(format!(
                "RegDeleteValueW('{value_name}') failed: {:?}",
                del
            )));
        }
        Ok(())
    }
}

pub fn hkcu_read_binary(subkey: &str, value_name: &str) -> Result<Option<Vec<u8>>> {
    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        );
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if status != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegOpenKeyExW('{subkey}') failed: {:?}",
                status
            )));
        }
        let _guard = RegKeyGuard(hkey);

        let mut size = 0u32;
        let mut kind = REG_VALUE_TYPE::default();
        let probe = RegQueryValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        );
        if probe == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if probe != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegQueryValueExW('{value_name}') failed: {:?}",
                probe
            )));
        }
        let mut buf = vec![0u8; size as usize];
        if size > 0 {
            let read = RegQueryValueExW(
                hkey,
                PCWSTR(value_w.as_ptr()),
                None,
                Some(&mut kind),
                Some(buf.as_mut_ptr()),
                Some(&mut size),
            );
            if read != ERROR_SUCCESS {
                return Err(Theme68Error::Windows(format!(
                    "RegQueryValueExW('{value_name}') read failed: {:?}",
                    read
                )));
            }
            buf.truncate(size as usize);
        }
        Ok(Some(buf))
    }
}

pub fn hkcu_write_binary(subkey: &str, value_name: &str, bytes: &[u8]) -> Result<()> {
    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            Some(0),
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        );
        if status != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegCreateKeyExW('{subkey}') failed: {:?}",
                status
            )));
        }
        let _guard = RegKeyGuard(hkey);

        let s = RegSetValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            Some(0),
            REG_BINARY,
            Some(bytes),
        );
        if s != ERROR_SUCCESS {
            return Err(Theme68Error::Windows(format!(
                "RegSetValueExW('{value_name}') failed: {:?}",
                s
            )));
        }
        Ok(())
    }
}
