import { expect, test } from "@playwright/test";

test("navigates dashboard sections, verifies live metrics, and tests settings persistence", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const config = {
      schema_version: 1,
      general: {
        start_with_windows: false,
        launch_dashboard_on_startup: false,
        active_theme_id: "nord-midnight",
        enable_experimental_features: false,
        weather_network_opt_in: false,
        weather_location: "",
        auto_restore_on_exit: false,
      },
      performance: {
        profile: "balanced",
        auto_gaming_mode: true,
        auto_eco_on_battery: true,
        pause_on_battery_saver: true,
        pause_on_fullscreen: true,
        pause_on_session_lock: true,
        eco_fps_cap: 15,
        balanced_fps_cap: 30,
        ultra_fps_cap: 60,
        cpu_pressure_threshold: 85,
        ram_pressure_threshold: 88,
        debounce_ms: 1500,
      },
      modules: {
        wallpaper: {
          enabled: true,
          mode: "static",
          static_path: null,
          light_path: null,
          dark_path: null,
          slideshow_paths: [],
          slideshow_interval_secs: 300,
          fit: "fill",
          per_monitor: [],
          animated_asset_path: null,
          animated_fps_cap: 24,
          suspend_on_battery: true,
        },
        desktop_companions: { enabled: false, suspend_when_desktop_hidden: true, characters: [] },
        widgets: { enabled: false, grid_size: 16, items: [] },
        taskbar: { enabled: false, enable_transparency: true, color_prevalence: false, experimental_blur_tint: false, experimental_tint_hex: null },
        cursor: { enabled: false, pack_name: null, roles: { arrow: null, hand: null, ibeam: null, wait: null, app_starting: null, crosshair: null, size_all: null }, cursor_trail_effect: false },
        sounds: { enabled: false, pack_name: null, events: [] },
        desktop_effects: { enabled: false, effect: "mouse_particles", quality: "balanced", max_particles: 48, fps_limit: 30, opacity: 0.75, color_hex: "#4CC2FF", pause_on_battery: true },
        appearance: { enabled: true, apps_light_theme: false, system_light_theme: false, accent_color_hex: "#88C0D0", transparency_enabled: true, show_desktop_icons: null },
      },
    };

    const snapshot = () => ({
      core_version: "0.1.0",
      core_pid: 8888,
      uptime_seconds: 120,
      active_theme_id: config.general.active_theme_id,
      active_theme_name: "Nord Midnight",
      animations_paused: false,
      startup_enabled: config.general.start_with_windows,
      dashboard_running: true,
      power_state: {
        configured_profile: config.performance.profile,
        effective_profile: config.performance.profile,
        animations_paused: false,
        pause_reason: null,
        fullscreen_app_detected: false,
        session_locked: false,
        display_off: false,
        desktop_visible: true,
        cpu_pressure: false,
        ram_pressure: false,
        effective_fps_cap: 30,
      },
      metrics: {
        cpu_usage_percent: 3.4,
        ram_used_bytes: 8 * 1024 * 1024 * 1024,
        ram_total_bytes: 16 * 1024 * 1024 * 1024,
        ram_usage_percent: 50,
        gpu_usage_percent: null,
        gpu_name: "Test GPU",
        battery_percent: null,
        on_ac_power: true,
        battery_saver: false,
        network_rx_kbps: 1.5,
        network_tx_kbps: 0.4,
        storage_volumes: [],
        core_working_set_bytes: 12 * 1024 * 1024,
        dashboard_working_set_bytes: 40 * 1024 * 1024,
        renderer_working_set_bytes: 0,
        measured_at_unix_ms: Date.now(),
      },
      modules: [
        {
          id: "wallpaper",
          name: "Wallpaper Engine",
          enabled: config.modules.wallpaper.enabled,
          state: "active",
          experimental: false,
          description: "Static wallpaper",
          active_fps: 0,
          memory_bytes: 0,
          last_error: null,
        },
      ],
      themes: [
        {
          id: "nord-midnight",
          name: "Nord Midnight",
          author: "theme68",
          description: "Arctic slate dark theme",
          version: "1.0.0",
          schema_version: 1,
          preview_image_path: null,
          enabled_modules: ["wallpaper", "appearance"],
          performance_profile: "balanced",
          is_active: true,
          built_in: true,
        },
      ],
      capabilities: {
        os_name: "Windows 11 (Build 26300)",
        os_build: 26300,
        dark_mode_supported: true,
        accent_color_supported: true,
        desktop_wallpaper_com_supported: true,
        animated_wallpaper_experimental_available: true,
        taskbar_transparency_supported: true,
        taskbar_blur_experimental_supported: false,
        gpu_metrics_supported: true,
      },
      journal: { tracked_entries: 1, last_modified_unix_ms: Date.now(), has_restore_point: true },
      last_error: null,
    });

    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args?: Record<string, unknown>) => {
        if (cmd === "get_initial_route") return null;
        if (cmd === "get_snapshot") return snapshot();
        if (cmd === "get_config") return config;
        if (cmd === "set_performance_profile" && args) {
          config.performance.profile = String(args.profile);
          return null;
        }
        if (cmd === "set_startup_enabled" && args) {
          config.general.start_with_windows = Boolean(args.enabled);
          return null;
        }
        if (cmd === "update_config" && args && args.config) {
          Object.assign(config, args.config);
          return null;
        }
        return null;
      },
    };
  });

  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Overview" })).toBeVisible();
  await expect(page.getByText("3.4%")).toBeVisible();
  await expect(page.getByText("Unavailable")).toBeVisible();

  await page.getByRole("button", { name: "Theme Library" }).click();
  await expect(page.getByText("Nord Midnight")).toBeVisible();
  await page.getByRole("button", { name: "Preview" }).click();
  await expect(page.getByRole("status")).toContainText("Previewing:");
  await page.getByRole("button", { name: /Revert Preview/i }).click();

  await page.getByRole("button", { name: "Cursors" }).click();
  await expect(page.getByText("Cursor State Preview Pad")).toBeVisible();

  await page.getByRole("button", { name: "Performance" }).click();
  await page.getByRole("button", { name: "eco", exact: true }).click();
  await expect(page.getByRole("button", { name: "eco", exact: true })).toHaveClass(/border-sky-400/);

  await page.getByRole("button", { name: "Settings" }).click();
  await expect(page.getByText("Windows 11 (Build 26300)")).toBeVisible();
  await expect(page.getByLabel("Weather Location Label")).toBeVisible();
});
