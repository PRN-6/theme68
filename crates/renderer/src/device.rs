use theme68_common::{Result, Theme68Error};
use tracing::warn;
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory1, D2D1_FACTORY_OPTIONS, D2D1_FACTORY_TYPE_SINGLE_THREADED,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_10_1,
    D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED,
};

/// Lazily initialized Direct3D 11 + Direct2D 1.1 + DirectWrite graphics context
/// with automatic WARP software fallback and GPU device-loss detection.
pub struct GraphicsContext {
    pub d3d_device: ID3D11Device,
    pub d3d_context: ID3D11DeviceContext,
    pub d2d_factory: ID2D1Factory1,
    pub dwrite_factory: IDWriteFactory,
    pub hardware_accelerated: bool,
}

impl GraphicsContext {
    pub fn initialize() -> Result<Self> {
        let levels = [
            D3D_FEATURE_LEVEL_11_1,
            D3D_FEATURE_LEVEL_11_0,
            D3D_FEATURE_LEVEL_10_1,
            D3D_FEATURE_LEVEL_10_0,
        ];

        let mut d3d_device = None;
        let mut d3d_context = None;
        let mut hardware_accelerated = true;

        unsafe {
            if D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                Some(&mut d3d_context),
            )
            .is_err()
            {
                warn!("Hardware D3D11 initialization failed; falling back to WARP software rasterizer.");
                hardware_accelerated = false;
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_WARP,
                    Default::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&levels),
                    D3D11_SDK_VERSION,
                    Some(&mut d3d_device),
                    None,
                    Some(&mut d3d_context),
                )
                .map_err(|e| {
                    Theme68Error::Windows(format!("D3D11CreateDevice(WARP) failed: {e}"))
                })?;
            }

            let d2d_factory: ID2D1Factory1 = D2D1CreateFactory(
                D2D1_FACTORY_TYPE_SINGLE_THREADED,
                Some(&D2D1_FACTORY_OPTIONS::default()),
            )
            .map_err(|e| Theme68Error::Windows(format!("D2D1CreateFactory failed: {e}")))?;

            let dwrite_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| Theme68Error::Windows(format!("DWriteCreateFactory failed: {e}")))?;

            Ok(Self {
                d3d_device: d3d_device.unwrap(),
                d3d_context: d3d_context.unwrap(),
                d2d_factory,
                dwrite_factory,
                hardware_accelerated,
            })
        }
    }

    pub fn is_device_lost(&self) -> bool {
        unsafe { self.d3d_device.GetDeviceRemovedReason().is_err() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_d3d11_d2d_and_dwrite_cleanly() {
        let ctx = GraphicsContext::initialize().unwrap();
        assert!(!ctx.is_device_lost());
    }
}
