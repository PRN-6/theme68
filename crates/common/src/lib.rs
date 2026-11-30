pub mod error;
pub mod fs;
pub mod paths;
pub mod types;

pub use error::{Result, Theme68Error};
pub use fs::write_atomic;
pub use paths::AppPaths;
pub use types::*;

/// Application name used in filesystem paths, registry keys, and UI.
pub const APP_NAME: &str = "theme68";
/// Application tagline.
pub const APP_TAGLINE: &str = "Your Windows. Your Style. Zero Bloat.";
/// Core engine executable filename.
pub const CORE_EXE_NAME: &str = "theme68-core.exe";
/// Dashboard executable filename.
pub const UI_EXE_NAME: &str = "theme68-ui.exe";
/// Theme pack file extension (without leading dot).
pub const THEME_EXTENSION: &str = "theme68";
/// Manifest filename inside a `.theme68` pack.
pub const MANIFEST_FILENAME: &str = "theme.json";
/// Current supported theme manifest schema version.
pub const CURRENT_THEME_SCHEMA_VERSION: u32 = 1;
/// Current application version.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// IPC protocol version.
pub const IPC_PROTOCOL_VERSION: u32 = 1;
/// Maximum allowed IPC message size in bytes (1 MiB).
pub const MAX_IPC_MESSAGE_BYTES: usize = 1024 * 1024;

/// Encodes an RGB accent as the two DWORDs consumed by Windows DWM.
pub fn accent_dwords(hex: &str) -> Result<(u32, u32)> {
    let (r, g, b) = parse_rgb_components(hex)?;
    Ok((
        0xFF00_0000 | ((b as u32) << 16) | ((g as u32) << 8) | r as u32,
        0xC400_0000 | ((r as u32) << 16) | ((g as u32) << 8) | b as u32,
    ))
}

/// Encodes an RGB hex color into Windows 10/11 `Explorer\Accent` registry values:
/// `(AccentColorMenu, StartColorMenu, AccentPalette[32])`.
pub fn explorer_accent_values(hex: &str) -> Result<(u32, u32, [u8; 32])> {
    let (r, g, b) = parse_rgb_components(hex)?;
    let mix_white = |c: u8, t: f32| -> u8 {
        ((c as f32 * (1.0 - t)) + 255.0 * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    let shade = |c: u8, s: f32| -> u8 { (c as f32 * s).round().clamp(0.0, 255.0) as u8 };
    let entries = [
        (mix_white(r, 0.70), mix_white(g, 0.70), mix_white(b, 0.70)),
        (mix_white(r, 0.45), mix_white(g, 0.45), mix_white(b, 0.45)),
        (mix_white(r, 0.22), mix_white(g, 0.22), mix_white(b, 0.22)),
        (r, g, b),
        (shade(r, 0.80), shade(g, 0.80), shade(b, 0.80)),
        (shade(r, 0.62), shade(g, 0.62), shade(b, 0.62)),
        (shade(r, 0.42), shade(g, 0.42), shade(b, 0.42)),
        (shade(b, 0.85), shade(r, 0.65), shade(g, 0.90)),
    ];
    let mut palette = [0u8; 32];
    for (idx, (er, eg, eb)) in entries.into_iter().enumerate() {
        let base = idx * 4;
        palette[base] = er;
        palette[base + 1] = eg;
        palette[base + 2] = eb;
        palette[base + 3] = 0;
    }
    let menu_abgr = 0xFF00_0000 | ((b as u32) << 16) | ((g as u32) << 8) | r as u32;
    let (sr, sg, sb) = entries[4];
    let start_abgr = 0xFF00_0000 | ((sb as u32) << 16) | ((sg as u32) << 8) | sr as u32;
    Ok((menu_abgr, start_abgr, palette))
}

fn parse_rgb_components(hex: &str) -> Result<(u8, u8, u8)> {
    let cleaned = hex.trim().trim_start_matches('#');
    if cleaned.len() != 6 || !cleaned.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(Theme68Error::Validation(format!(
            "accent color '{hex}' must be #RRGGBB"
        )));
    }
    let r = u8::from_str_radix(&cleaned[0..2], 16).unwrap();
    let g = u8::from_str_radix(&cleaned[2..4], 16).unwrap();
    let b = u8::from_str_radix(&cleaned[4..6], 16).unwrap();
    Ok((r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_accent_color_formats() {
        assert_eq!(accent_dwords("#4CC2FF").unwrap().0, 0xFFFF_C24C);
        assert_eq!(accent_dwords("#4CC2FF").unwrap().1, 0xC44C_C2FF);
        let (menu, start, pal) = explorer_accent_values("#22D3EE").unwrap();
        assert_eq!(menu, 0xFFEE_D322);
        assert_eq!((pal[12], pal[13], pal[14]), (0x22, 0xD3, 0xEE));
        assert_ne!(start, 0);
        assert!(accent_dwords("bad").is_err());
    }
}
