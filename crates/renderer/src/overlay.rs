use crate::device::GraphicsContext;
use crate::wic::DecodedImage;
use crate::ColorRgba;
use theme68_common::{Result, Theme68Error};
use theme68_windows_integration::to_wide_null;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap, ID2D1DCRenderTarget, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassExW, SetWindowPos,
    UpdateLayeredWindow, HWND_BOTTOM, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, ULW_ALPHA,
    WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

#[derive(Debug, Clone)]
pub struct OverlayWindowConfig {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub click_through: bool,
    pub topmost: bool,
}

/// Transparent layered desktop overlay surface backed by a 32bpp premultiplied DIB
/// and a Direct2D `ID2D1DCRenderTarget` for crisp alpha-blended vector, text, and sprite rendering.
pub struct LayeredOverlaySurface {
    hwnd: HWND,
    mem_dc: HDC,
    dib: HBITMAP,
    old_obj: HGDIOBJ,
    width: i32,
    height: i32,
    render_target: ID2D1DCRenderTarget,
}

impl LayeredOverlaySurface {
    pub fn create(gfx: &GraphicsContext, cfg: &OverlayWindowConfig, title: &str) -> Result<Self> {
        let w = cfg.width.max(16);
        let h = cfg.height.max(16);

        unsafe {
            let hinstance = GetModuleHandleW(PCWSTR::null())
                .map_err(|e| Theme68Error::Windows(format!("GetModuleHandleW failed: {e}")))?;

            let class_name = to_wide_null("theme68_LayeredOverlay");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(overlay_wndproc),
                hInstance: hinstance.into(),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);

            let mut ex_style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            if cfg.click_through {
                ex_style |= WS_EX_TRANSPARENT;
            }
            if cfg.topmost {
                ex_style |= WS_EX_TOPMOST;
            }

            let title_w = to_wide_null(title);
            let hwnd = CreateWindowExW(
                ex_style,
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title_w.as_ptr()),
                WS_POPUP,
                cfg.x,
                cfg.y,
                w,
                h,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
            .map_err(|e| Theme68Error::Windows(format!("overlay CreateWindowExW failed: {e}")))?;

            let mem_dc = CreateCompatibleDC(None);
            if mem_dc.is_invalid() {
                let _ = DestroyWindow(hwnd);
                return Err(Theme68Error::Windows("CreateCompatibleDC failed".into()));
            }

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                .map_err(|e| {
                    let _ = DeleteDC(mem_dc);
                    let _ = DestroyWindow(hwnd);
                    Theme68Error::Windows(format!("CreateDIBSection failed: {e}"))
                })?;

            let old_obj = SelectObject(mem_dc, HGDIOBJ(dib.0));

            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };

            let render_target = gfx
                .d2d_factory
                .CreateDCRenderTarget(&rt_props)
                .map_err(|e| Theme68Error::Windows(format!("CreateDCRenderTarget failed: {e}")))?;

            let bind_rect = RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            };
            render_target
                .BindDC(mem_dc, &bind_rect)
                .map_err(|e| Theme68Error::Windows(format!("D2D BindDC failed: {e}")))?;

            let insert_after = if cfg.topmost {
                HWND_TOPMOST
            } else {
                HWND_BOTTOM
            };
            let _ = SetWindowPos(
                hwnd,
                Some(insert_after),
                cfg.x,
                cfg.y,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );

            Ok(Self {
                hwnd,
                mem_dc,
                dib,
                old_obj,
                width: w,
                height: h,
                render_target,
            })
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    /// Begins a Direct2D frame cleared to transparent `[0, 0, 0, 0]`, invokes `draw_fn`,
    /// and presents atomically via `UpdateLayeredWindow` (`ULW_ALPHA`).
    pub fn render_and_present<F>(&self, x: i32, y: i32, draw_fn: F) -> Result<()>
    where
        F: FnOnce(&ID2D1DCRenderTarget) -> Result<()>,
    {
        unsafe {
            self.render_target.BeginDraw();
            self.render_target.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            let draw_res = draw_fn(&self.render_target);
            let end_res = self.render_target.EndDraw(None, None);
            draw_res?;
            end_res.map_err(|e| Theme68Error::Windows(format!("D2D EndDraw failed: {e}")))?;

            let dst_pt = POINT { x, y };
            let size = SIZE {
                cx: self.width,
                cy: self.height,
            };
            let src_pt = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };

            UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&dst_pt),
                Some(&size),
                Some(self.mem_dc),
                Some(&src_pt),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
            .map_err(|e| Theme68Error::Windows(format!("UpdateLayeredWindow failed: {e}")))?;
        }
        Ok(())
    }

    /// Uploads a decoded WIC image into a Direct2D bitmap for sprite or texture rendering.
    pub fn upload_bitmap(&self, img: &DecodedImage) -> Result<ID2D1Bitmap> {
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        unsafe {
            self.render_target
                .CreateBitmap(
                    windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U {
                        width: img.width,
                        height: img.height,
                    },
                    Some(img.pixels_pbgra.as_ptr().cast()),
                    img.stride,
                    &props,
                )
                .map_err(|e| Theme68Error::Windows(format!("D2D CreateBitmap failed: {e}")))
        }
    }

    pub fn rebind_after_resize(&mut self, x: i32, y: i32, new_w: i32, new_h: i32) -> Result<()> {
        let w = new_w.max(16);
        let h = new_h.max(16);
        if w == self.width && h == self.height {
            return Ok(());
        }
        unsafe {
            let _ = SelectObject(self.mem_dc, self.old_obj);
            let _ = DeleteObject(HGDIOBJ(self.dib.0));

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(self.mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                .map_err(|e| {
                    Theme68Error::Windows(format!("resize CreateDIBSection failed: {e}"))
                })?;
            self.old_obj = SelectObject(self.mem_dc, HGDIOBJ(dib.0));
            self.dib = dib;
            self.width = w;
            self.height = h;

            let rect = RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            };
            self.render_target
                .BindDC(self.mem_dc, &rect)
                .map_err(|e| Theme68Error::Windows(format!("BindDC resize failed: {e}")))?;

            let _ = SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOACTIVATE);
        }
        Ok(())
    }
}

impl Drop for LayeredOverlaySurface {
    fn drop(&mut self) {
        unsafe {
            let _ = SelectObject(self.mem_dc, self.old_obj);
            let _ = DeleteObject(HGDIOBJ(self.dib.0));
            let _ = DeleteDC(self.mem_dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

pub fn draw_rounded_panel(
    rt: &ID2D1DCRenderTarget,
    rect: D2D_RECT_F,
    radius: f32,
    fill: ColorRgba,
    border: ColorRgba,
) -> Result<()> {
    unsafe {
        let fill_brush = rt
            .CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: fill.r,
                    g: fill.g,
                    b: fill.b,
                    a: fill.a,
                },
                None,
            )
            .map_err(|e| Theme68Error::Windows(e.to_string()))?;
        let border_brush = rt
            .CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: border.r,
                    g: border.g,
                    b: border.b,
                    a: border.a,
                },
                None,
            )
            .map_err(|e| Theme68Error::Windows(e.to_string()))?;

        let rrect = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };
        rt.FillRoundedRectangle(&rrect, &fill_brush);
        rt.DrawRoundedRectangle(&rrect, &border_brush, 1.0, None);
    }
    Ok(())
}

pub fn draw_dwrite_text(
    rt: &ID2D1DCRenderTarget,
    gfx: &GraphicsContext,
    text: &str,
    font_family: &str,
    font_size: f32,
    rect: D2D_RECT_F,
    color: ColorRgba,
) -> Result<()> {
    let family_w = to_wide_null(font_family);
    let locale_w = to_wide_null("en-US");
    let text_utf16: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let format = gfx
            .dwrite_factory
            .CreateTextFormat(
                PCWSTR(family_w.as_ptr()),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                font_size,
                PCWSTR(locale_w.as_ptr()),
            )
            .map_err(|e| Theme68Error::Windows(e.to_string()))?;

        let brush = rt
            .CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: color.r,
                    g: color.g,
                    b: color.b,
                    a: color.a,
                },
                None,
            )
            .map_err(|e| Theme68Error::Windows(e.to_string()))?;

        rt.DrawText(
            &text_utf16,
            &format,
            &rect,
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            Default::default(),
        );
    }
    Ok(())
}

pub fn draw_bitmap_frame(
    rt: &ID2D1DCRenderTarget,
    bitmap: &ID2D1Bitmap,
    dst: D2D_RECT_F,
    src: D2D_RECT_F,
    opacity: f32,
) {
    unsafe {
        rt.DrawBitmap(
            bitmap,
            Some(&dst),
            opacity,
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            Some(&src),
        );
    }
}

pub fn draw_particle_circle(
    rt: &ID2D1DCRenderTarget,
    cx: f32,
    cy: f32,
    radius: f32,
    color: ColorRgba,
) -> Result<()> {
    unsafe {
        let brush = rt
            .CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: color.r,
                    g: color.g,
                    b: color.b,
                    a: color.a,
                },
                None,
            )
            .map_err(|e| Theme68Error::Windows(e.to_string()))?;
        rt.FillEllipse(
            &D2D1_ELLIPSE {
                point: windows_numerics::Vector2 { X: cx, Y: cy },
                radiusX: radius,
                radiusY: radius,
            },
            &brush,
        );
    }
    Ok(())
}

unsafe extern "system" fn overlay_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wic::decode_image_with_wic;
    use std::path::Path;

    #[test]
    fn renders_d2d_panel_dwrite_text_and_wic_sprite_onto_layered_surface() {
        let gfx = GraphicsContext::initialize().unwrap();
        let surface = LayeredOverlaySurface::create(
            &gfx,
            &OverlayWindowConfig {
                x: -4000,
                y: -4000,
                width: 200,
                height: 120,
                click_through: true,
                topmost: false,
            },
            "theme68_test_overlay",
        )
        .unwrap();

        let sprite_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("characters")
            .join("pixel-fox.png");
        let bmp = if sprite_path.exists() {
            let decoded = decode_image_with_wic(&sprite_path).unwrap();
            Some(surface.upload_bitmap(&decoded).unwrap())
        } else {
            None
        };

        surface
            .render_and_present(-4000, -4000, |rt| {
                draw_rounded_panel(
                    rt,
                    D2D_RECT_F {
                        left: 1.0,
                        top: 1.0,
                        right: 199.0,
                        bottom: 119.0,
                    },
                    12.0,
                    ColorRgba::new(0.06, 0.09, 0.16, 0.85),
                    ColorRgba::new(0.22, 0.74, 0.97, 0.6),
                )?;
                draw_dwrite_text(
                    rt,
                    &gfx,
                    "theme68",
                    "Segoe UI",
                    18.0,
                    D2D_RECT_F {
                        left: 12.0,
                        top: 12.0,
                        right: 180.0,
                        bottom: 60.0,
                    },
                    ColorRgba::new(0.95, 0.97, 1.0, 1.0),
                )?;
                draw_particle_circle(rt, 150.0, 80.0, 6.0, ColorRgba::new(0.22, 0.74, 0.97, 0.9))?;
                if let Some(ref b) = bmp {
                    draw_bitmap_frame(
                        rt,
                        b,
                        D2D_RECT_F {
                            left: 12.0,
                            top: 52.0,
                            right: 76.0,
                            bottom: 116.0,
                        },
                        D2D_RECT_F {
                            left: 0.0,
                            top: 0.0,
                            right: 64.0,
                            bottom: 64.0,
                        },
                        1.0,
                    );
                }
                Ok(())
            })
            .unwrap();
    }
}
