use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use theme68_common::SystemMetrics;
use theme68_configuration::{AppConfig, WidgetItemConfig};
use theme68_mod_companions::CompanionActor;
use theme68_mod_effects::ParticleSystem;
use theme68_mod_widgets::{format_widget_content, snap_to_grid, RenderedWidgetContent};
use theme68_renderer::overlay::{
    draw_bitmap_frame, draw_dwrite_text, draw_particle_circle, draw_rounded_panel,
};
use theme68_renderer::{
    AdaptiveFrameScheduler, ColorRgba, GraphicsContext, LayeredOverlaySurface, OverlayWindowConfig,
    TextureCache,
};
use theme68_windows_integration::enumerate_monitors;
use tracing::{error, info, warn};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetCursorPos, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
};

/// Shared snapshot pushed from CoreRuntime to the lazy overlay host thread.
#[derive(Debug, Clone)]
pub struct OverlayDesiredState {
    pub config: AppConfig,
    pub metrics: SystemMetrics,
    pub paused: bool,
    pub effective_fps_cap: u32,
    pub default_companion_sprite: Option<PathBuf>,
}

/// Manages lazy startup, adaptive frame rendering, and complete resource teardown
/// of native Direct2D transparent desktop overlays (widgets, companions, effects).
pub struct OverlayHostManager {
    desired: Arc<Mutex<Arc<OverlayDesiredState>>>,
    stop_flag: Arc<AtomicBool>,
    renderer_bytes: Arc<AtomicU64>,
    worker: Option<JoinHandle<()>>,
}

impl OverlayHostManager {
    pub fn new(initial: OverlayDesiredState) -> Self {
        Self {
            desired: Arc::new(Mutex::new(Arc::new(initial))),
            stop_flag: Arc::new(AtomicBool::new(false)),
            renderer_bytes: Arc::new(AtomicU64::new(0)),
            worker: None,
        }
    }

    pub fn cached_bytes(&self) -> u64 {
        self.renderer_bytes.load(Ordering::Relaxed)
    }

    /// Synchronizes desired visual state; starts the overlay thread lazily when needed
    /// and shuts down/releases all Direct2D/D3D11/WIC resources when inactive.
    pub fn sync(&mut self, next: OverlayDesiredState) {
        let should_run =
            needs_overlay_host(&next.config) && !next.paused && next.effective_fps_cap > 0;
        if should_run {
            *self.desired.lock().unwrap() = Arc::new(next);
            if let Some(worker) = &self.worker {
                worker.thread().unpark();
            }
        }

        if should_run && self.worker.is_none() {
            self.stop_flag.store(false, Ordering::SeqCst);
            let desired = Arc::clone(&self.desired);
            let stop = Arc::clone(&self.stop_flag);
            let bytes = Arc::clone(&self.renderer_bytes);
            match thread::Builder::new()
                .name("theme68-overlay-host".to_string())
                .spawn(move || run_overlay_loop(desired, stop, bytes))
            {
                Ok(handle) => {
                    info!("Lazily started native Direct2D overlay host thread.");
                    self.worker = Some(handle);
                }
                Err(err) => {
                    error!("Failed spawning overlay host thread: {err}");
                }
            }
        } else if !should_run && self.worker.is_some() {
            self.stop();
        }
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(handle) = self.worker.take() {
            handle.thread().unpark();
            let _ = handle.join();
            info!("Stopped Direct2D overlay host and released graphics resources.");
        }
        self.renderer_bytes.store(0, Ordering::Relaxed);
    }
}

impl Drop for OverlayHostManager {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn needs_overlay_host(cfg: &AppConfig) -> bool {
    let widgets_active =
        cfg.modules.widgets.enabled && cfg.modules.widgets.items.iter().any(|w| w.enabled);
    let companions_active = cfg.modules.desktop_companions.enabled
        && cfg
            .modules
            .desktop_companions
            .characters
            .iter()
            .any(|c| c.enabled);
    let effects_active = cfg.modules.desktop_effects.enabled;
    widgets_active || companions_active || effects_active
}

struct WidgetOverlaySlot {
    cfg: WidgetItemConfig,
    surface: LayeredOverlaySurface,
    last_rendered: Option<RenderedWidgetContent>,
}

struct CompanionOverlaySlot {
    actor: CompanionActor,
    surface: LayeredOverlaySurface,
    sprite_path: Option<PathBuf>,
    bitmap: Option<ID2D1Bitmap>,
}

fn run_overlay_loop(
    desired: Arc<Mutex<Arc<OverlayDesiredState>>>,
    stop: Arc<AtomicBool>,
    renderer_bytes: Arc<AtomicU64>,
) {
    let mut gfx = match GraphicsContext::initialize() {
        Ok(g) => g,
        Err(err) => {
            error!("GraphicsContext initialization failed: {err}");
            return;
        }
    };

    let mut tex_cache = TextureCache::new(16 * 1024 * 1024);
    let mut scheduler = AdaptiveFrameScheduler::new(30);
    let mut widget_slots: HashMap<String, WidgetOverlaySlot> = HashMap::new();
    let mut companion_slots: HashMap<String, CompanionOverlaySlot> = HashMap::new();
    let mut effects_surface: Option<LayeredOverlaySurface> = None;
    let mut particle_sys = ParticleSystem::new(240);
    let mut last_widget_tick = Instant::now() - Duration::from_secs(2);

    let mut geometry_state = Arc::clone(&desired.lock().unwrap());
    let mut work_area = primary_work_area();
    while !stop.load(Ordering::SeqCst) {
        // Drain any Win32 window messages belonging to overlay windows owned by this thread.
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        if gfx.is_device_lost() {
            warn!("DXGI/D3D11 device lost; recreating Direct2D surfaces.");
            widget_slots.clear();
            companion_slots.clear();
            effects_surface = None;
            tex_cache.clear();
            match GraphicsContext::initialize() {
                Ok(new_gfx) => gfx = new_gfx,
                Err(err) => {
                    error!("Failed recovering lost graphics device: {err}");
                    break;
                }
            }
        }

        let state = desired.lock().unwrap().clone();
        scheduler.set_paused(state.paused);

        let target_fps = compute_target_fps(&state);
        scheduler.set_target_fps(target_fps);

        let now = Instant::now();
        if let Some(wait) = scheduler.next_wait(now) {
            if !wait.is_zero() {
                thread::park_timeout(wait.min(Duration::from_millis(50)));
                continue;
            }
        } else {
            // Nothing animated; sleep gently without burning CPU until state/config changes.
            thread::park();
            continue;
        }

        if !Arc::ptr_eq(&geometry_state, &state) {
            work_area = primary_work_area();
            geometry_state = Arc::clone(&state);
        }
        let dt = scheduler.record_frame_presented(now);
        let cursor = read_cursor_pos();

        // Sync & render Widgets (only repaints when content or config actually changed!).
        if state.config.modules.widgets.enabled {
            let active_ids: Vec<String> = state
                .config
                .modules
                .widgets
                .items
                .iter()
                .filter(|w| w.enabled)
                .map(|w| w.id.clone())
                .collect();
            widget_slots.retain(|id, _| active_ids.contains(id));

            let allow_tick = last_widget_tick.elapsed() >= Duration::from_secs(1);
            if allow_tick {
                last_widget_tick = now;
            }

            for item in state
                .config
                .modules
                .widgets
                .items
                .iter()
                .filter(|w| w.enabled)
            {
                let (sx, sy) = snap_to_grid(
                    item.x,
                    item.y,
                    state.config.modules.widgets.grid_size,
                    item.snap_to_grid,
                );
                let w = ((item.width as f32) * item.scale).round() as i32;
                let h = ((item.height as f32) * item.scale).round() as i32;

                if !widget_slots.contains_key(&item.id) {
                    if let Ok(surface) = LayeredOverlaySurface::create(
                        &gfx,
                        &OverlayWindowConfig {
                            x: sx,
                            y: sy,
                            width: w,
                            height: h,
                            click_through: item.click_through,
                            topmost: false,
                        },
                        &format!("theme68 Widget {}", item.id),
                    ) {
                        widget_slots.insert(
                            item.id.clone(),
                            WidgetOverlaySlot {
                                cfg: item.clone(),
                                surface,
                                last_rendered: None,
                            },
                        );
                    }
                }

                if let Some(slot) = widget_slots.get_mut(&item.id) {
                    let _ = slot.surface.rebind_after_resize(sx, sy, w, h);
                    let content = format_widget_content(
                        item,
                        &state.metrics,
                        state.config.general.weather_network_opt_in,
                        &state.config.general.weather_location,
                    );
                    let needs_draw = allow_tick
                        || slot.last_rendered.as_ref() != Some(&content)
                        || slot.cfg.x != item.x
                        || slot.cfg.y != item.y
                        || (slot.cfg.opacity - item.opacity).abs() > 0.01;
                    if needs_draw {
                        let bg = ColorRgba::from_hex(&item.background_color, item.opacity);
                        let fg = ColorRgba::from_hex(&item.text_color, item.opacity);
                        let accent = ColorRgba::from_hex(&item.accent_color, item.opacity);
                        let fw = w as f32;
                        let fh = h as f32;
                        let _ = slot.surface.render_and_present(sx, sy, |rt| {
                            draw_rounded_panel(
                                rt,
                                D2D_RECT_F {
                                    left: 1.0,
                                    top: 1.0,
                                    right: fw - 1.0,
                                    bottom: fh - 1.0,
                                },
                                12.0,
                                bg,
                                ColorRgba::new(accent.r, accent.g, accent.b, 0.35),
                            )?;
                            draw_dwrite_text(
                                rt,
                                &gfx,
                                &content.title,
                                &item.font_family,
                                11.0 * item.scale,
                                D2D_RECT_F {
                                    left: 12.0,
                                    top: 8.0,
                                    right: fw - 12.0,
                                    bottom: 26.0,
                                },
                                accent,
                            )?;
                            draw_dwrite_text(
                                rt,
                                &gfx,
                                &content.primary,
                                &item.font_family,
                                item.font_size * item.scale,
                                D2D_RECT_F {
                                    left: 12.0,
                                    top: 26.0,
                                    right: fw - 12.0,
                                    bottom: fh - 24.0,
                                },
                                fg,
                            )?;
                            draw_dwrite_text(
                                rt,
                                &gfx,
                                &content.secondary,
                                &item.font_family,
                                12.0 * item.scale,
                                D2D_RECT_F {
                                    left: 12.0,
                                    top: (fh - 24.0).max(40.0),
                                    right: fw - 12.0,
                                    bottom: fh - 6.0,
                                },
                                ColorRgba::new(fg.r, fg.g, fg.b, fg.a * 0.75),
                            )
                        });
                        slot.last_rendered = Some(content);
                        slot.cfg = item.clone();
                    }
                }
            }
        } else {
            widget_slots.clear();
        }

        // Sync & render Desktop Companions.
        if state.config.modules.desktop_companions.enabled {
            let active_ids: Vec<String> = state
                .config
                .modules
                .desktop_companions
                .characters
                .iter()
                .filter(|c| c.enabled)
                .map(|c| c.id.clone())
                .collect();
            companion_slots.retain(|id, _| active_ids.contains(id));

            for ch in state
                .config
                .modules
                .desktop_companions
                .characters
                .iter()
                .filter(|c| c.enabled)
            {
                let sprite_size = (64.0 * ch.scale).round() as i32;
                let sprite_path = ch
                    .sprite_sheet_path
                    .as_ref()
                    .map(PathBuf::from)
                    .or_else(|| state.default_companion_sprite.clone());

                if !companion_slots.contains_key(&ch.id) {
                    if let Ok(surface) = LayeredOverlaySurface::create(
                        &gfx,
                        &OverlayWindowConfig {
                            x: ch.x,
                            y: ch.y,
                            width: sprite_size,
                            height: sprite_size,
                            click_through: ch.click_through,
                            topmost: true,
                        },
                        &format!("theme68 Companion {}", ch.name),
                    ) {
                        let bitmap = sprite_path
                            .as_ref()
                            .and_then(|p| tex_cache.get_or_load(p).ok())
                            .and_then(|img| surface.upload_bitmap(img).ok());
                        companion_slots.insert(
                            ch.id.clone(),
                            CompanionOverlaySlot {
                                actor: CompanionActor::from_config(ch.clone()),
                                surface,
                                sprite_path,
                                bitmap,
                            },
                        );
                    }
                }

                if let Some(slot) = companion_slots.get_mut(&ch.id) {
                    slot.actor.config = ch.clone();
                    slot.actor
                        .step(dt, cursor, work_area, state.effective_fps_cap);
                    let _ = slot.surface.rebind_after_resize(
                        slot.actor.x as i32,
                        slot.actor.y as i32,
                        sprite_size,
                        sprite_size,
                    );

                    if slot.bitmap.is_none() {
                        if let Some(p) = &slot.sprite_path {
                            if let Ok(img) = tex_cache.get_or_load(p) {
                                slot.bitmap = slot.surface.upload_bitmap(img).ok();
                            }
                        }
                    }

                    let col = slot.actor.frame_index as f32;
                    let row = slot.actor.behavior.sprite_row() as f32;
                    let sx = col * 64.0;
                    let sy = row * 64.0;
                    let dst_sz = sprite_size as f32;
                    let ax = slot.actor.x as i32;
                    let ay = slot.actor.y as i32;
                    let bmp_ref = slot.bitmap.as_ref();

                    let _ = slot.surface.render_and_present(ax, ay, |rt| {
                        if let Some(bmp) = bmp_ref {
                            draw_bitmap_frame(
                                rt,
                                bmp,
                                D2D_RECT_F {
                                    left: 0.0,
                                    top: 0.0,
                                    right: dst_sz,
                                    bottom: dst_sz,
                                },
                                D2D_RECT_F {
                                    left: sx,
                                    top: sy,
                                    right: sx + 64.0,
                                    bottom: sy + 64.0,
                                },
                                1.0,
                            );
                        } else {
                            draw_particle_circle(
                                rt,
                                dst_sz * 0.5,
                                dst_sz * 0.5,
                                dst_sz * 0.35,
                                ColorRgba::new(0.98, 0.45, 0.09, 0.9),
                            )?;
                        }
                        Ok(())
                    });
                }
            }
        } else {
            companion_slots.clear();
        }

        // Sync & render Desktop Effects.
        let fx_cfg = &state.config.modules.desktop_effects;
        let battery_blocks_fx = fx_cfg.pause_on_battery && state.metrics.on_ac_power == Some(false);
        if fx_cfg.enabled && !battery_blocks_fx {
            let w = (work_area.2 - work_area.0).max(64);
            let h = (work_area.3 - work_area.1).max(64);
            if effects_surface.is_none() {
                effects_surface = LayeredOverlaySurface::create(
                    &gfx,
                    &OverlayWindowConfig {
                        x: work_area.0,
                        y: work_area.1,
                        width: w,
                        height: h,
                        click_through: true,
                        topmost: true,
                    },
                    "theme68 Desktop Effects",
                )
                .ok();
            }
            if let Some(surface) = effects_surface.as_mut() {
                let _ = surface.rebind_after_resize(work_area.0, work_area.1, w, h);
                particle_sys.step(dt, cursor, work_area, fx_cfg);
                let base_color = ColorRgba::from_hex(&fx_cfg.color_hex, fx_cfg.opacity);
                let _ = surface.render_and_present(work_area.0, work_area.1, |rt| {
                    for p in particle_sys.particles() {
                        let alpha_fade = (1.0 - (p.life / p.max_life)).clamp(0.0, 1.0);
                        let c = ColorRgba::new(
                            base_color.r,
                            base_color.g,
                            base_color.b,
                            base_color.a * alpha_fade,
                        );
                        draw_particle_circle(
                            rt,
                            p.x - work_area.0 as f32,
                            p.y - work_area.1 as f32,
                            p.size,
                            c,
                        )?;
                    }
                    Ok(())
                });
            }
        } else {
            effects_surface = None;
            particle_sys.clear();
        }

        renderer_bytes.store(tex_cache.used_bytes() as u64, Ordering::Relaxed);
    }

    drop(widget_slots);
    drop(companion_slots);
    drop(effects_surface);
    tex_cache.clear();
    renderer_bytes.store(0, Ordering::Relaxed);
}

fn compute_target_fps(state: &OverlayDesiredState) -> u32 {
    let mut fps = 0u32;
    if state.config.modules.widgets.enabled
        && state.config.modules.widgets.items.iter().any(|w| w.enabled)
    {
        fps = fps.max(1);
    }
    if state.config.modules.desktop_companions.enabled {
        let comp_fps = state
            .config
            .modules
            .desktop_companions
            .characters
            .iter()
            .filter(|c| c.enabled)
            .map(|c| c.fps_limit)
            .max()
            .unwrap_or(0);
        fps = fps.max(comp_fps);
    }
    if state.config.modules.desktop_effects.enabled {
        fps = fps.max(state.config.modules.desktop_effects.fps_limit);
    }
    if state.effective_fps_cap > 0 && fps > 0 {
        fps.min(state.effective_fps_cap)
    } else if state.effective_fps_cap == 0 {
        0
    } else {
        fps
    }
}

fn primary_work_area() -> (i32, i32, i32, i32) {
    let monitors = enumerate_monitors();
    if let Some(m) = monitors
        .iter()
        .find(|m| m.primary)
        .or_else(|| monitors.first())
    {
        (
            m.work_area.left,
            m.work_area.top,
            m.work_area.right,
            m.work_area.bottom,
        )
    } else {
        (0, 0, 1920, 1080)
    }
}

fn read_cursor_pos() -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_ok() {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}
