use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use theme68_common::SystemMetrics;
use theme68_configuration::{AppConfig, WallpaperMode, WidgetItemConfig};
use theme68_mod_companions::{CompanionActor, CompanionBehavior};
use theme68_mod_effects::ParticleSystem;
use theme68_mod_widgets::{format_widget_content, snap_to_grid, RenderedWidgetContent};
use theme68_renderer::overlay::{
    draw_bitmap_frame, draw_dwrite_text, draw_particle_circle, draw_rounded_panel,
};
use theme68_renderer::workerw::WorkerWProbeResult;
use theme68_renderer::{
    probe_workerw_host, AdaptiveFrameScheduler, ColorRgba, GraphicsContext, LayeredOverlaySurface,
    OverlayWindowConfig, TextureCache,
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

pub const WM_CORE_APPLY_OVERLAY_MOVES: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 205;

#[derive(Debug, Clone)]
pub enum OverlayPositionUpdate {
    WidgetMoved { id: String, x: i32, y: i32 },
    CompanionMoved { id: String, x: i32, y: i32 },
}

/// Manages lazy startup, adaptive frame rendering, and complete resource teardown
/// of native Direct2D transparent desktop overlays (widgets, companions, effects).
pub struct OverlayHostManager {
    desired: Arc<Mutex<Arc<OverlayDesiredState>>>,
    stop_flag: Arc<AtomicBool>,
    renderer_bytes: Arc<AtomicU64>,
    notify_hwnd: Arc<AtomicIsize>,
    pending_moves: Arc<Mutex<Vec<OverlayPositionUpdate>>>,
    worker: Option<JoinHandle<()>>,
}

impl OverlayHostManager {
    pub fn new(initial: OverlayDesiredState) -> Self {
        Self {
            desired: Arc::new(Mutex::new(Arc::new(initial))),
            stop_flag: Arc::new(AtomicBool::new(false)),
            renderer_bytes: Arc::new(AtomicU64::new(0)),
            notify_hwnd: Arc::new(AtomicIsize::new(0)),
            pending_moves: Arc::new(Mutex::new(Vec::new())),
            worker: None,
        }
    }

    pub fn set_notify_hwnd(&self, hwnd: isize) {
        self.notify_hwnd.store(hwnd, Ordering::Relaxed);
    }

    pub fn take_pending_moves(&self) -> Vec<OverlayPositionUpdate> {
        let mut guard = self.pending_moves.lock().unwrap();
        std::mem::take(&mut *guard)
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
            let notify_hwnd = Arc::clone(&self.notify_hwnd);
            let pending_moves = Arc::clone(&self.pending_moves);
            match thread::Builder::new()
                .name("theme68-overlay-host".to_string())
                .spawn(move || run_overlay_loop(desired, stop, bytes, notify_hwnd, pending_moves))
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
    let animated_wp = cfg.general.enable_experimental_features
        && cfg.modules.wallpaper.enabled
        && cfg.modules.wallpaper.mode == WallpaperMode::AnimatedExperimental;
    widgets_active || companions_active || effects_active || animated_wp
}

struct WidgetOverlaySlot {
    cfg: WidgetItemConfig,
    surface: LayeredOverlaySurface,
    last_rendered: Option<RenderedWidgetContent>,
    last_pos: (i32, i32),
}

struct CompanionOverlaySlot {
    actor: CompanionActor,
    surface: LayeredOverlaySurface,
    sprite_path: Option<PathBuf>,
    bitmap: Option<ID2D1Bitmap>,
}

struct AnimatedWallpaperSlot {
    surface: LayeredOverlaySurface,
    asset_path: Option<PathBuf>,
    bitmap: Option<ID2D1Bitmap>,
    phase: f32,
}

fn push_overlay_move(
    pending: &Mutex<Vec<OverlayPositionUpdate>>,
    notify_hwnd: &AtomicIsize,
    ev: OverlayPositionUpdate,
) {
    pending.lock().unwrap().push(ev);
    let hwnd = notify_hwnd.load(Ordering::Relaxed);
    if hwnd != 0 {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(windows::Win32::Foundation::HWND(
                    hwnd as *mut core::ffi::c_void,
                )),
                WM_CORE_APPLY_OVERLAY_MOVES,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            );
        }
    }
}

fn is_animated_wallpaper_active(cfg: &AppConfig, metrics: &SystemMetrics) -> bool {
    cfg.general.enable_experimental_features
        && cfg.modules.wallpaper.enabled
        && cfg.modules.wallpaper.mode == WallpaperMode::AnimatedExperimental
        && !(cfg.modules.wallpaper.suspend_on_battery && metrics.on_ac_power == Some(false))
}

fn run_overlay_loop(
    desired: Arc<Mutex<Arc<OverlayDesiredState>>>,
    stop: Arc<AtomicBool>,
    renderer_bytes: Arc<AtomicU64>,
    notify_hwnd: Arc<AtomicIsize>,
    pending_moves: Arc<Mutex<Vec<OverlayPositionUpdate>>>,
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
    let mut wallpaper_slot: Option<AnimatedWallpaperSlot> = None;
    let mut workerw_probe: Option<WorkerWProbeResult> = None;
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
                                last_pos: (sx, sy),
                            },
                        );
                    }
                }

                if let Some(slot) = widget_slots.get_mut(&item.id) {
                    if item.click_through != slot.cfg.click_through {
                        slot.surface.set_click_through(item.click_through);
                    }
                    let interaction = slot.surface.poll_interaction();
                    let (mut draw_x, mut draw_y) = (sx, sy);
                    let mut moved_drop = false;
                    if let Some((nx, ny)) = interaction.dropped_pos {
                        let (fx, fy) = snap_to_grid(
                            nx,
                            ny,
                            state.config.modules.widgets.grid_size,
                            item.snap_to_grid,
                        );
                        draw_x = fx;
                        draw_y = fy;
                        moved_drop = true;
                        push_overlay_move(
                            &pending_moves,
                            &notify_hwnd,
                            OverlayPositionUpdate::WidgetMoved {
                                id: item.id.clone(),
                                x: fx,
                                y: fy,
                            },
                        );
                    } else if let Some((cx, cy)) = interaction.current_pos {
                        draw_x = cx;
                        draw_y = cy;
                    }

                    if !interaction.dragging {
                        let _ = slot.surface.rebind_after_resize(draw_x, draw_y, w, h);
                    }
                    let content = if allow_tick
                        || slot.last_rendered.is_none()
                        || slot.cfg.custom_text != item.custom_text
                        || slot.cfg.kind != item.kind
                    {
                        format_widget_content(
                            item,
                            &state.metrics,
                            state.config.general.weather_network_opt_in,
                            &state.config.general.weather_location,
                        )
                    } else {
                        slot.last_rendered.clone().unwrap()
                    };
                    let style_changed = slot.cfg.width != item.width
                        || slot.cfg.height != item.height
                        || (slot.cfg.scale - item.scale).abs() > 0.01
                        || slot.cfg.font_family != item.font_family
                        || (slot.cfg.font_size - item.font_size).abs() > 0.1
                        || slot.cfg.text_color != item.text_color
                        || slot.cfg.background_color != item.background_color
                        || slot.cfg.accent_color != item.accent_color
                        || (slot.cfg.opacity - item.opacity).abs() > 0.01
                        || slot.cfg.click_through != item.click_through
                        || slot.last_pos != (draw_x, draw_y)
                        || moved_drop;
                    let needs_draw = slot.last_rendered.as_ref() != Some(&content) || style_changed;
                    if needs_draw {
                        let bg = ColorRgba::from_hex(&item.background_color, item.opacity);
                        let fg = ColorRgba::from_hex(&item.text_color, item.opacity);
                        let accent = ColorRgba::from_hex(&item.accent_color, item.opacity);
                        let fw = w as f32;
                        let fh = h as f32;
                        let _ = slot.surface.render_and_present(draw_x, draw_y, |rt| {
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
                        slot.last_pos = (draw_x, draw_y);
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
                    if ch.click_through != slot.actor.config.click_through {
                        slot.surface.set_click_through(ch.click_through);
                    }
                    slot.actor.config = ch.clone();
                    let interaction = slot.surface.poll_interaction();
                    if interaction.dragging {
                        slot.actor.begin_drag();
                        if let Some((cx, cy)) = interaction.current_pos {
                            slot.actor.drag_to(cx as f32, cy as f32);
                        }
                    } else if let Some((nx, ny)) = interaction.dropped_pos {
                        let (fx, fy) = if ch.confine_to_work_area {
                            (
                                nx.clamp(work_area.0, (work_area.2 - sprite_size).max(work_area.0)),
                                ny.clamp(work_area.1, (work_area.3 - sprite_size).max(work_area.1)),
                            )
                        } else {
                            (nx, ny)
                        };
                        slot.actor.drag_to(fx as f32, fy as f32);
                        slot.actor.end_drag();
                        push_overlay_move(
                            &pending_moves,
                            &notify_hwnd,
                            OverlayPositionUpdate::CompanionMoved {
                                id: ch.id.clone(),
                                x: fx,
                                y: fy,
                            },
                        );
                    } else if interaction.clicked {
                        slot.actor.behavior = CompanionBehavior::Running;
                        slot.actor.state_timer_secs = 0.0;
                    }
                    slot.actor
                        .step(dt, cursor, work_area, state.effective_fps_cap);
                    if !interaction.dragging {
                        let _ = slot.surface.rebind_after_resize(
                            slot.actor.x as i32,
                            slot.actor.y as i32,
                            sprite_size,
                            sprite_size,
                        );
                    }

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

        // Sync & render experimental WorkerW animated wallpaper when opted in & supported.
        if is_animated_wallpaper_active(&state.config, &state.metrics) {
            let probe = workerw_probe.get_or_insert_with(|| {
                let res = probe_workerw_host();
                if !res.supported {
                    warn!("WorkerW animated wallpaper unavailable ({}); static fallback remains active.", res.reason);
                }
                res
            });
            if let (true, Some(ww_hwnd)) = (probe.supported, probe.host_hwnd) {
                let w = (work_area.2 - work_area.0).max(64);
                let h = (work_area.3 - work_area.1).max(64);
                let desired_asset = state
                    .config
                    .modules
                    .wallpaper
                    .animated_asset_path
                    .as_deref()
                    .or(state.config.modules.wallpaper.static_path.as_deref())
                    .map(PathBuf::from);
                if wallpaper_slot.is_none() {
                    if let Ok(mut surface) = LayeredOverlaySurface::create(
                        &gfx,
                        &OverlayWindowConfig {
                            x: 0,
                            y: 0,
                            width: w,
                            height: h,
                            click_through: true,
                            topmost: false,
                        },
                        "theme68 Animated Wallpaper",
                    ) {
                        if surface.attach_to_workerw(ww_hwnd).is_ok() {
                            let bitmap = desired_asset
                                .as_deref()
                                .and_then(|p| tex_cache.get_or_load(p).ok())
                                .and_then(|img| surface.upload_bitmap(img).ok());
                            wallpaper_slot = Some(AnimatedWallpaperSlot {
                                surface,
                                asset_path: desired_asset,
                                bitmap,
                                phase: 0.0,
                            });
                        }
                    }
                } else if let Some(slot) = wallpaper_slot.as_mut() {
                    if slot.asset_path != desired_asset {
                        slot.asset_path = desired_asset;
                        slot.bitmap = slot
                            .asset_path
                            .as_deref()
                            .and_then(|p| tex_cache.get_or_load(p).ok())
                            .and_then(|img| slot.surface.upload_bitmap(img).ok());
                    }
                }
                if let Some(slot) = wallpaper_slot.as_mut() {
                    let _ = slot.surface.rebind_after_resize(0, 0, w, h);
                    slot.phase = (slot.phase + dt * 0.65) % std::f32::consts::TAU;
                    let fw = w as f32;
                    let fh = h as f32;
                    let drift_x = slot.phase.sin() * 14.0;
                    let drift_y = (slot.phase * 0.5).cos() * 10.0;
                    let bmp_ref = slot.bitmap.as_ref();
                    let _ = slot.surface.render_and_present(0, 0, |rt| {
                        draw_rounded_panel(
                            rt,
                            D2D_RECT_F {
                                left: 0.0,
                                top: 0.0,
                                right: fw,
                                bottom: fh,
                            },
                            0.0,
                            ColorRgba::new(0.05, 0.08, 0.15, 0.92),
                            ColorRgba::new(0.0, 0.0, 0.0, 0.0),
                        )?;
                        if let Some(bmp) = bmp_ref {
                            let bmp_sz = unsafe { bmp.GetSize() };
                            draw_bitmap_frame(
                                rt,
                                bmp,
                                D2D_RECT_F {
                                    left: -18.0 + drift_x,
                                    top: -14.0 + drift_y,
                                    right: fw + 18.0 + drift_x,
                                    bottom: fh + 14.0 + drift_y,
                                },
                                D2D_RECT_F {
                                    left: 0.0,
                                    top: 0.0,
                                    right: bmp_sz.width.max(1.0),
                                    bottom: bmp_sz.height.max(1.0),
                                },
                                0.88,
                            );
                        }
                        draw_particle_circle(
                            rt,
                            fw * (0.5 + 0.18 * slot.phase.cos()),
                            fh * (0.45 + 0.14 * slot.phase.sin()),
                            (fw.min(fh) * 0.28).max(80.0),
                            ColorRgba::new(0.22, 0.74, 0.97, 0.09),
                        )
                    });
                }
            }
        } else {
            wallpaper_slot = None;
            workerw_probe = None;
        }

        renderer_bytes.store(tex_cache.used_bytes() as u64, Ordering::Relaxed);
    }

    drop(wallpaper_slot);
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
    if is_animated_wallpaper_active(&state.config, &state.metrics) {
        fps = fps.max(state.config.modules.wallpaper.animated_fps_cap.clamp(5, 60));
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
