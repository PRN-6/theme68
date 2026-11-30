#[cfg(windows)]
pub mod device;
#[cfg(windows)]
pub mod overlay;
pub mod scheduler;
#[cfg(windows)]
pub mod wic;
#[cfg(windows)]
pub mod workerw;

#[cfg(windows)]
pub use device::GraphicsContext;
#[cfg(windows)]
pub use overlay::{LayeredOverlaySurface, OverlayWindowConfig};
pub use scheduler::AdaptiveFrameScheduler;
#[cfg(windows)]
pub use wic::{DecodedImage, TextureCache};
#[cfg(windows)]
pub use workerw::probe_workerw_host;

/// Normalized RGBA color `[0.0, 1.0]` used across Direct2D drawing helpers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorRgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ColorRgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Parses `#RRGGBB` or `#RRGGBBAA` into normalized RGBA floats.
    pub fn from_hex(hex: &str, default_alpha: f32) -> Self {
        let s = hex.trim().trim_start_matches('#');
        if (s.len() == 6 || s.len() == 8) && s.bytes().all(|b| b.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(255) as f32 / 255.0;
            let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(255) as f32 / 255.0;
            let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(255) as f32 / 255.0;
            let a = if s.len() == 8 {
                u8::from_str_radix(&s[6..8], 16).unwrap_or(255) as f32 / 255.0
            } else {
                default_alpha
            };
            Self { r, g, b, a }
        } else {
            Self::new(0.22, 0.74, 0.97, default_alpha)
        }
    }
}
