use theme68_common::{Result, Theme68Error};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, DestroyIcon, GetSystemMetrics, HICON, LR_DEFAULTCOLOR, SM_CXSMICON,
    SM_CYSMICON,
};

const EMBEDDED_ICO: &[u8] = include_bytes!("../../../assets/icons/theme68.ico");

/// Owned Win32 `HICON` loaded from the embedded multi-resolution `.ico` resource.
pub struct OwnedTrayIcon {
    hicon: HICON,
}

impl OwnedTrayIcon {
    pub fn load_embedded() -> Result<Self> {
        let desired_w = unsafe { GetSystemMetrics(SM_CXSMICON).max(16) };
        let desired_h = unsafe { GetSystemMetrics(SM_CYSMICON).max(16) };
        Self::from_ico_bytes(EMBEDDED_ICO, desired_w, desired_h)
    }

    pub fn from_ico_bytes(ico: &[u8], desired_w: i32, desired_h: i32) -> Result<Self> {
        if ico.len() < 22 {
            return Err(Theme68Error::Windows("embedded ICO data too small".into()));
        }
        let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        if count == 0 || ico.len() < 6 + count * 16 {
            return Err(Theme68Error::Windows("invalid ICO directory header".into()));
        }

        // Select the directory entry closest in size to `desired_w`.
        let mut best_slice: Option<&[u8]> = None;
        let mut best_diff = i32::MAX;
        for i in 0..count {
            let entry = &ico[6 + i * 16..6 + (i + 1) * 16];
            let w = if entry[0] == 0 { 256 } else { entry[0] as i32 };
            let bytes_in_res = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
            let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
            if offset + bytes_in_res <= ico.len() {
                let diff = (w - desired_w).abs();
                if diff < best_diff {
                    best_diff = diff;
                    best_slice = Some(&ico[offset..offset + bytes_in_res]);
                }
            }
        }

        let res_bytes = best_slice
            .ok_or_else(|| Theme68Error::Windows("no valid image entry in ICO".into()))?;

        // SAFETY: `res_bytes` is a valid DIB/PNG icon resource buffer; returned HICON is freed on Drop.
        let hicon = unsafe {
            CreateIconFromResourceEx(
                res_bytes,
                true,
                0x0003_0000,
                desired_w,
                desired_h,
                LR_DEFAULTCOLOR,
            )
            .map_err(|e| Theme68Error::Windows(format!("CreateIconFromResourceEx failed: {e}")))?
        };

        Ok(Self { hicon })
    }

    pub fn hicon(&self) -> HICON {
        self.hicon
    }
}

impl Drop for OwnedTrayIcon {
    fn drop(&mut self) {
        if !self.hicon.is_invalid() {
            unsafe {
                let _ = DestroyIcon(self.hicon);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_embedded_tray_icon() {
        let icon = OwnedTrayIcon::load_embedded().unwrap();
        assert!(!icon.hicon().is_invalid());
    }
}
