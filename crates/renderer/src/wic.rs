use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use theme68_common::{Result, Theme68Error};
use theme68_security::{validate_asset_bytes, AssetKind};
use theme68_windows_integration::{to_wide_null, ComApartmentGuard};
use windows::core::PCWSTR;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapDecoder, IWICFormatConverter,
    IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapPaletteTypeMedianCut,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

/// Decoded 32bpp premultiplied BGRA bitmap stored in CPU memory for D2D/WIC upload.
#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub pixels_pbgra: Vec<u8>,
}

/// Bounded-memory LRU cache for WIC-decoded sprite sheets and textures.
pub struct TextureCache {
    max_bytes: usize,
    used_bytes: usize,
    tick: u64,
    entries: HashMap<PathBuf, CacheEntry>,
}

struct CacheEntry {
    image: DecodedImage,
    last_used: u64,
}

impl TextureCache {
    pub fn new(max_bytes: usize) -> Self {
        Self {
            max_bytes: max_bytes.max(1024 * 1024),
            used_bytes: 0,
            tick: 0,
            entries: HashMap::new(),
        }
    }

    pub fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.used_bytes = 0;
    }

    /// Returns a cached decoded bitmap or decodes via Windows Imaging Component (WIC),
    /// evicting least-recently-used entries to stay within `max_bytes`.
    pub fn get_or_load(&mut self, path: &Path) -> Result<&DecodedImage> {
        self.tick = self.tick.wrapping_add(1);
        let now_tick = self.tick;

        if self.entries.contains_key(path) {
            if let Some(entry) = self.entries.get_mut(path) {
                entry.last_used = now_tick;
            }
            return Ok(&self.entries.get(path).unwrap().image);
        }

        let decoded = decode_with_budget(path, self.max_bytes)?;
        let size = decoded.pixels_pbgra.len();

        while self.used_bytes + size > self.max_bytes {
            let Some(oldest_key) = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest_key) {
                self.used_bytes = self
                    .used_bytes
                    .saturating_sub(removed.image.pixels_pbgra.len());
            }
        }

        self.used_bytes += size;
        self.entries.insert(
            path.to_path_buf(),
            CacheEntry {
                image: decoded,
                last_used: now_tick,
            },
        );
        Ok(&self.entries.get(path).unwrap().image)
    }
}

/// Decodes an image file via Windows Imaging Component (`IWICImagingFactory`) into `32bppPBGRA`.
pub fn decode_image_with_wic(path: &Path) -> Result<DecodedImage> {
    decode_with_budget(path, 16 * 1024 * 1024)
}

fn decode_with_budget(path: &Path, max_bytes: usize) -> Result<DecodedImage> {
    // The signature validator uses at most the first 14 bytes for image formats.
    let mut raw_bytes = Vec::with_capacity(16);
    std::fs::File::open(path)?
        .take(16)
        .read_to_end(&mut raw_bytes)?;
    validate_asset_bytes(path, &raw_bytes, AssetKind::Image)?;

    let wide = to_wide_null(&path.to_string_lossy());
    unsafe {
        let _apartment = ComApartmentGuard::enter();
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| Theme68Error::Windows(format!("WIC factory creation failed: {e}")))?;

        let decoder: IWICBitmapDecoder = factory
            .CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                windows::Win32::Foundation::GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .map_err(|e| Theme68Error::Windows(format!("WIC decoder failed: {e}")))?;

        let frame = decoder
            .GetFrame(0)
            .map_err(|e| Theme68Error::Windows(format!("WIC GetFrame(0) failed: {e}")))?;

        let mut width = 0u32;
        let mut height = 0u32;
        frame
            .GetSize(&mut width, &mut height)
            .map_err(|e| Theme68Error::Windows(format!("WIC GetSize failed: {e}")))?;

        let (stride, total) = texture_layout(width, height, max_bytes)?;

        let converter: IWICFormatConverter = factory
            .CreateFormatConverter()
            .map_err(|e| Theme68Error::Windows(format!("WIC converter failed: {e}")))?;

        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )
            .map_err(|e| Theme68Error::Windows(format!("WIC Initialize converter failed: {e}")))?;

        let mut pixels_pbgra = vec![0u8; total];
        converter
            .CopyPixels(std::ptr::null(), stride, &mut pixels_pbgra)
            .map_err(|e| Theme68Error::Windows(format!("WIC CopyPixels failed: {e}")))?;

        Ok(DecodedImage {
            width,
            height,
            stride,
            pixels_pbgra,
        })
    }
}

fn texture_layout(width: u32, height: u32, budget: usize) -> Result<(u32, usize)> {
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err(Theme68Error::Security(format!(
            "unsupported texture dimensions {width}x{height}"
        )));
    }
    let stride = width * 4;
    let total = (stride * height) as usize;
    if total > budget {
        return Err(Theme68Error::Validation(format!(
            "texture needs {total} bytes, budget is {budget}"
        )));
    }
    Ok((stride, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_layout_enforces_the_decode_budget() {
        assert_eq!(texture_layout(32, 16, 2048).unwrap(), (128, 2048));
        assert!(texture_layout(32, 16, 2047).is_err());
        assert!(texture_layout(0, 16, usize::MAX).is_err());
    }

    #[test]
    fn decodes_png_via_wic_and_bounds_cache() {
        let sprite = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("characters")
            .join("pixel-fox.png");
        if sprite.exists() {
            let mut cache = TextureCache::new(4 * 1024 * 1024);
            let img = cache.get_or_load(&sprite).unwrap();
            assert_eq!(img.width, 256);
            assert_eq!(img.height, 256);
            assert_eq!(img.pixels_pbgra.len(), 256 * 256 * 4);
            assert_eq!(cache.used_bytes(), 256 * 256 * 4);
        }
    }
}
