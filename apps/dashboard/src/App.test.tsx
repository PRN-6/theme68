import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import App from "./App";
import type { CoreApi } from "./api/coreClient";
import type { AppConfig, EngineStateSnapshot } from "./types/theme68";

function createTestConfig(): AppConfig {
  return {
    schema_version: 1,
    general: {
      start_with_windows: false,
      launch_dashboard_on_startup: false,
      active_theme_id: null,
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
        enabled: false,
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
      desktop_companions: {
        enabled: false,
        suspend_when_desktop_hidden: true,
        characters: [],
      },
      widgets: {
        enabled: false,
        grid_size: 16,
        items: [],
      },
      taskbar: {
        enabled: false,
        enable_transparency: true,
        color_prevalence: false,
        experimental_blur_tint: false,
        experimental_tint_hex: null,
      },
      cursor: {
        enabled: false,
        pack_name: null,
        roles: {
          arrow: null,
          hand: null,
          ibeam: null,
          wait: null,
          app_starting: null,
          crosshair: null,
          size_all: null,
        },
        cursor_trail_effect: false,
      },
      sounds: {
        enabled: false,
        pack_name: null,
        events: [],
      },
      desktop_effects: {
        enabled: false,
        effect: "mouse_particles",
        quality: "balanced",
        max_particles: 48,
        fps_limit: 30,
        opacity: 0.75,
        color_hex: "#4CC2FF",
        pause_on_battery: true,
      },
      appearance: {
        enabled: false,
        apps_light_theme: null,
        system_light_theme: null,
        accent_color_hex: null,
        transparency_enabled: null,
        show_desktop_icons: null,
      },
    },
  };
}

function createTestSnapshot(cfg: AppConfig): EngineStateSnapshot {
  return {
    core_version: "0.1.0",
    core_pid: 4242,
    uptime_seconds: 95,
    active_theme_id: null,
    active_theme_name: null,
    animations_paused: false,
    startup_enabled: cfg.general.start_with_windows,
    dashboard_running: true,
    power_state: {
      configured_profile: cfg.performance.profile,
      effective_profile: cfg.performance.profile,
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
      cpu_usage_percent: 4.2,
      ram_used_bytes: 8 * 1024 * 1024 * 1024,
      ram_total_bytes: 16 * 1024 * 1024 * 1024,
      ram_usage_percent: 50.0,
      gpu_usage_percent: null,
      gpu_name: "Integrated Display Adapter",
      battery_percent: null,
      on_ac_power: true,
      battery_saver: false,
      network_rx_kbps: 12.4,
      network_tx_kbps: 3.1,
      storage_volumes: [],
      core_working_set_bytes: 12 * 1024 * 1024,
      dashboard_working_set_bytes: 45 * 1024 * 1024,
      renderer_working_set_bytes: 0,
      measured_at_unix_ms: 1700000000000,
    },
    modules: [
      {
        id: "wallpaper",
        name: "Wallpaper Engine",
        enabled: cfg.modules.wallpaper.enabled,
        state: cfg.modules.wallpaper.enabled ? "active" : "unloaded",
        experimental: false,
        description: "Static and multi-monitor wallpapers",
        active_fps: 0,
        memory_bytes: 0,
        last_error: null,
      },
    ],
    themes: [],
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
    journal: {
      tracked_entries: 0,
      last_modified_unix_ms: null,
      has_restore_point: false,
    },
    last_error: null,
  };
}

function createFakeApi(): CoreApi {
  let cfg = createTestConfig();
  return {
    getInitialRoute: vi.fn().mockResolvedValue(null),
    getSnapshot: vi.fn().mockImplementation(async () => createTestSnapshot(cfg)),
    getMetrics: vi.fn().mockImplementation(async () => createTestSnapshot(cfg).metrics),
    getConfig: vi.fn().mockImplementation(async () => cfg),
    updateConfig: vi.fn().mockImplementation(async (next) => {
      cfg = next;
    }),
    setPerformanceProfile: vi.fn().mockImplementation(async (profile) => {
      cfg = { ...cfg, performance: { ...cfg.performance, profile } };
    }),
    setModuleEnabled: vi.fn().mockImplementation(async (id, enabled) => {
      if (id === "wallpaper") {
        cfg = {
          ...cfg,
          modules: {
            ...cfg.modules,
            wallpaper: { ...cfg.modules.wallpaper, enabled },
          },
        };
      }
    }),
    pauseAnimations: vi.fn().mockResolvedValue(undefined),
    resumeAnimations: vi.fn().mockResolvedValue(undefined),
    listThemes: vi.fn().mockResolvedValue([]),
    applyTheme: vi.fn().mockResolvedValue(undefined),
    previewTheme: vi.fn().mockResolvedValue(undefined),
    revertPreview: vi.fn().mockResolvedValue(undefined),
    editTheme: vi.fn().mockResolvedValue({
      id: "custom-one",
      name: "Renamed",
      author: "tester",
      description: "updated",
      version: "1.0.0",
      schema_version: 1,
      preview_image_path: null,
      enabled_modules: [],
      performance_profile: "balanced",
      is_active: false,
      built_in: false,
    }),
    importTheme: vi.fn(),
    exportTheme: vi.fn().mockResolvedValue(undefined),
    createThemeFromCurrent: vi.fn(),
    duplicateTheme: vi.fn(),
    deleteTheme: vi.fn().mockResolvedValue(undefined),
    restoreWindowsDefaults: vi.fn().mockResolvedValue(undefined),
    setStartupEnabled: vi.fn().mockResolvedValue(undefined),
    previewSound: vi.fn().mockResolvedValue(undefined),
    shutdownCore: vi.fn().mockResolvedValue(undefined),
  };
}

describe("theme68 Dashboard", () => {
  it("renders real telemetry, marks unavailable GPU metrics honestly, and navigates all sections", async () => {
    const api = createFakeApi();
    render(<App api={api} pollIntervalMs={60_000} />);

    await waitFor(() => expect(screen.getByText("4.2%")).toBeInTheDocument());
    expect(screen.getByText("Unavailable")).toBeInTheDocument();
    expect(screen.getByText("Integrated Display Adapter")).toBeInTheDocument();

    // Navigate across all 11 sections cleanly.
    const labels = [
      "Theme Library",
      "Wallpapers",
      "Desktop Companions",
      "Widgets",
      "Taskbar",
      "Cursors",
      "System Sounds",
      "Desktop Effects",
      "Performance",
      "Settings",
      "Overview",
    ];

    for (const label of labels) {
      fireEvent.click(screen.getByRole("button", { name: label }));
      expect(screen.getByRole("heading", { name: label })).toBeInTheDocument();
    }
  });

  it("toggles modules, switches performance profile, and displays IPC errors cleanly", async () => {
    const api = createFakeApi();
    render(<App api={api} pollIntervalMs={60_000} />);

    await waitFor(() =>
      expect(screen.getByLabelText("Toggle Wallpaper Engine")).toBeInTheDocument()
    );

    fireEvent.click(screen.getByLabelText("Toggle Wallpaper Engine"));
    await waitFor(() =>
      expect(api.setModuleEnabled).toHaveBeenCalledWith("wallpaper", true)
    );

    fireEvent.click(screen.getByRole("button", { name: /Eco/i }));
    await waitFor(() =>
      expect(api.setPerformanceProfile).toHaveBeenCalledWith("eco")
    );

    vi.mocked(api.pauseAnimations).mockRejectedValueOnce(new Error("Pipe disconnected"));
    fireEvent.click(screen.getByRole("button", { name: /Pause Animations/i }));
    await waitFor(() =>
      expect(screen.getByRole("alert")).toHaveTextContent("Pipe disconnected")
    );
  });

  it("supports keyboard sidebar navigation, theme library actions, and settings persistence", async () => {
    const api = createFakeApi();
    vi.mocked(api.getSnapshot).mockImplementation(async () => ({
      ...createTestSnapshot(await api.getConfig()),
      themes: [
        {
          id: "nord-midnight",
          name: "Nord Midnight",
          author: "theme68",
          description: "Arctic slate theme",
          version: "1.0.0",
          schema_version: 1,
          preview_image_path: null,
          enabled_modules: ["wallpaper", "appearance"],
          performance_profile: "balanced",
          is_active: false,
          built_in: true,
        },
      ],
    }));

    render(<App api={api} pollIntervalMs={60_000} />);
    await waitFor(() => expect(screen.getByText("Overview", { selector: "h2" })).toBeInTheDocument());

    const overviewNav = screen.getByRole("button", { name: "Overview" });
    fireEvent.keyDown(overviewNav, { key: "ArrowDown" });
    expect(screen.getByRole("heading", { name: "Theme Library" })).toBeInTheDocument();
    expect(screen.getByText("Nord Midnight")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(api.applyTheme).toHaveBeenCalledWith("nord-midnight"));

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    const startupCheckbox = screen.getByLabelText(/Start theme68-core automatically/i);
    fireEvent.click(startupCheckbox);
    await waitFor(() => expect(api.setStartupEnabled).toHaveBeenCalledWith(true));

    fireEvent.click(screen.getByLabelText(/Toggle dashboard color theme/i));
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  it("supports non-destructive theme preview revert, user theme editing, and full module controls", async () => {
    const api = createFakeApi();
    vi.mocked(api.getSnapshot).mockImplementation(async () => ({
      ...createTestSnapshot(await api.getConfig()),
      themes: [
        {
          id: "custom-one",
          name: "Custom One",
          author: "tester",
          description: "Initial",
          version: "1.0.0",
          schema_version: 1,
          preview_image_path: null,
          enabled_modules: ["wallpaper"],
          performance_profile: "balanced",
          is_active: false,
          built_in: false,
        },
      ],
    }));

    render(<App api={api} pollIntervalMs={60_000} />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Theme Library" })).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Theme Library" }));
    fireEvent.click(screen.getByRole("button", { name: "Preview" }));
    await waitFor(() => expect(api.previewTheme).toHaveBeenCalledWith("custom-one"));
    expect(screen.getByRole("status")).toHaveTextContent("Previewing:");

    fireEvent.click(screen.getByRole("button", { name: /Revert Preview/i }));
    await waitFor(() => expect(api.revertPreview).toHaveBeenCalled());

    fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    fireEvent.change(screen.getByLabelText("Edit theme name"), { target: { value: "Renamed" } });
    fireEvent.click(screen.getByRole("button", { name: /Save Theme Metadata/i }));
    await waitFor(() =>
      expect(api.editTheme).toHaveBeenCalledWith("custom-one", "Renamed", "tester", "Initial")
    );

    fireEvent.click(screen.getByRole("button", { name: "Widgets" }));
    fireEvent.click(screen.getByRole("button", { name: /clock/i }));
    await waitFor(() => expect(api.updateConfig).toHaveBeenCalled());

    fireEvent.click(screen.getByRole("button", { name: "Cursors" }));
    fireEvent.click(screen.getByLabelText(/Enable cursor trail overlay/i));
    await waitFor(() =>
      expect(api.updateConfig).toHaveBeenLastCalledWith(
        expect.objectContaining({
          modules: expect.objectContaining({
            cursor: expect.objectContaining({ cursor_trail_effect: true }),
          }),
        })
      )
    );
  });
});
