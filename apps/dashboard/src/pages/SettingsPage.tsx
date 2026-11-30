import type { AppConfig, EngineStateSnapshot } from "../types/theme68";

interface SettingsPageProps {
  snapshot: EngineStateSnapshot;
  config: AppConfig;
  busy: boolean;
  onToggleStartup: (enabled: boolean) => void;
  onSaveConfig: (next: AppConfig) => void;
  onRestoreDefaults: () => void;
  onShutdownCore: () => void;
}

export function SettingsPage({
  snapshot,
  config,
  busy,
  onToggleStartup,
  onSaveConfig,
  onRestoreDefaults,
  onShutdownCore,
}: SettingsPageProps) {
  const { capabilities } = snapshot;

  const updateGeneral = (patch: Partial<AppConfig["general"]>) => {
    onSaveConfig({
      ...config,
      general: {
        ...config.general,
        ...patch,
      },
    });
  };

  const updateAppearance = (
    patch: Partial<AppConfig["modules"]["appearance"]>
  ) => {
    onSaveConfig({
      ...config,
      modules: {
        ...config.modules,
        appearance: {
          ...config.modules.appearance,
          ...patch,
        },
      },
    });
  };

  return (
    <div className="space-y-5">
      <div>
        <h2 className="text-xl font-semibold tracking-tight">Settings</h2>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Startup behavior, safety opt-ins, Windows personalization, and restoration controls.
        </p>
      </div>

      {/* Startup & General */}
      <section
        className="rounded-xl border p-4 space-y-3"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <h3 className="text-sm font-semibold">Startup & Lifecycle</h3>
        <label className="flex cursor-pointer items-center justify-between text-sm">
          <span>Start theme68-core automatically at Windows sign-in (HKCU Run, no UAC)</span>
          <input
            type="checkbox"
            checked={snapshot.startup_enabled}
            disabled={busy}
            onChange={(e) => onToggleStartup(e.target.checked)}
            className="h-4 w-4 accent-sky-400"
          />
        </label>

        <label className="flex cursor-pointer items-center justify-between text-sm">
          <span>Also open dashboard automatically on startup</span>
          <input
            type="checkbox"
            checked={config.general.launch_dashboard_on_startup}
            disabled={busy}
            onChange={(e) =>
              updateGeneral({ launch_dashboard_on_startup: e.target.checked })
            }
            className="h-4 w-4 accent-sky-400"
          />
        </label>

        <label className="flex cursor-pointer items-center justify-between text-sm">
          <span>Enable experimental Windows integrations (opt-in)</span>
          <input
            type="checkbox"
            checked={config.general.enable_experimental_features}
            disabled={busy}
            onChange={(e) =>
              updateGeneral({ enable_experimental_features: e.target.checked })
            }
            className="h-4 w-4 accent-sky-400"
          />
        </label>

        <label className="flex cursor-pointer items-center justify-between text-sm">
          <span>Auto-restore original Windows settings when core exits cleanly</span>
          <input
            type="checkbox"
            checked={config.general.auto_restore_on_exit}
            disabled={busy}
            onChange={(e) =>
              updateGeneral({ auto_restore_on_exit: e.target.checked })
            }
            className="h-4 w-4 accent-sky-400"
          />
        </label>

        <label className="flex cursor-pointer items-center justify-between text-sm">
          <span>Allow optional Weather widget network lookups</span>
          <input
            type="checkbox"
            checked={config.general.weather_network_opt_in}
            disabled={busy}
            onChange={(e) =>
              updateGeneral({ weather_network_opt_in: e.target.checked })
            }
            className="h-4 w-4 accent-sky-400"
          />
        </label>

        <label className="block text-xs" style={{ color: "var(--text-secondary)" }}>
          Weather Location Label
          <input
            type="text"
            value={config.general.weather_location}
            disabled={busy}
            placeholder="e.g. Seattle, US"
            onChange={(e) => updateGeneral({ weather_location: e.target.value })}
            className="mt-1 w-full rounded-lg border bg-transparent px-2.5 py-1.5 text-sm text-inherit"
            style={{ borderColor: "var(--border-subtle)" }}
          />
        </label>
      </section>

      {/* Supported Windows Appearance */}
      <section
        className="rounded-xl border p-4 space-y-3"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold">Windows Appearance Module</h3>
          <label className="flex cursor-pointer items-center gap-2 text-xs">
            <span>Enabled</span>
            <input
              type="checkbox"
              checked={config.modules.appearance.enabled}
              disabled={busy}
              onChange={(e) => updateAppearance({ enabled: e.target.checked })}
              className="h-4 w-4 accent-sky-400"
            />
          </label>
        </div>

        <div className="grid gap-3 sm:grid-cols-3">
          <label className="block text-xs" style={{ color: "var(--text-secondary)" }}>
            Apps Mode
            <select
              value={
                config.modules.appearance.apps_light_theme === null
                  ? "unchanged"
                  : config.modules.appearance.apps_light_theme
                  ? "light"
                  : "dark"
              }
              onChange={(e) =>
                updateAppearance({
                  apps_light_theme:
                    e.target.value === "unchanged"
                      ? null
                      : e.target.value === "light",
                })
              }
              className="mt-1 w-full rounded-lg border bg-transparent px-2.5 py-1.5 text-sm text-inherit"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <option value="unchanged">Leave unchanged</option>
              <option value="dark">Dark mode</option>
              <option value="light">Light mode</option>
            </select>
          </label>

          <label className="block text-xs" style={{ color: "var(--text-secondary)" }}>
            Windows Shell Mode
            <select
              value={
                config.modules.appearance.system_light_theme === null
                  ? "unchanged"
                  : config.modules.appearance.system_light_theme
                  ? "light"
                  : "dark"
              }
              onChange={(e) =>
                updateAppearance({
                  system_light_theme:
                    e.target.value === "unchanged"
                      ? null
                      : e.target.value === "light",
                })
              }
              className="mt-1 w-full rounded-lg border bg-transparent px-2.5 py-1.5 text-sm text-inherit"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <option value="unchanged">Leave unchanged</option>
              <option value="dark">Dark shell</option>
              <option value="light">Light shell</option>
            </select>
          </label>

          <label className="block text-xs" style={{ color: "var(--text-secondary)" }}>
            Accent Color (#RRGGBB)
            <input
              type="text"
              value={config.modules.appearance.accent_color_hex ?? ""}
              placeholder="#38BDF8"
              onChange={(e) =>
                updateAppearance({
                  accent_color_hex: e.target.value.trim() || null,
                })
              }
              className="mt-1 w-full rounded-lg border bg-transparent px-2.5 py-1.5 text-sm text-inherit"
              style={{ borderColor: "var(--border-subtle)" }}
            />
          </label>
        </div>

        <label className="block max-w-xs text-xs" style={{ color: "var(--text-secondary)" }}>
          Desktop Icons Visibility
          <select
            value={
              config.modules.appearance.show_desktop_icons === null
                ? "unchanged"
                : config.modules.appearance.show_desktop_icons
                ? "show"
                : "hide"
            }
            onChange={(e) =>
              updateAppearance({
                show_desktop_icons:
                  e.target.value === "unchanged"
                    ? null
                    : e.target.value === "show",
              })
            }
            className="mt-1 w-full rounded-lg border bg-transparent px-2.5 py-1.5 text-sm text-inherit"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <option value="unchanged">Leave unchanged</option>
            <option value="show">Show Desktop Icons</option>
            <option value="hide">Hide Desktop Icons</option>
          </select>
        </label>
      </section>

      {/* OS Compatibility Matrix */}
      <section
        className="rounded-xl border p-4"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <h3 className="text-sm font-semibold">Detected Windows Capabilities</h3>
        <div className="mt-3 grid gap-2 text-xs sm:grid-cols-2">
          <CapRow label="Operating System" value={capabilities.os_name} />
          <CapRow
            label="IDesktopWallpaper COM"
            value={capabilities.desktop_wallpaper_com_supported ? "Supported" : "Unavailable"}
          />
          <CapRow
            label="Light / Dark Personalize"
            value={capabilities.dark_mode_supported ? "Supported" : "Unsupported"}
          />
          <CapRow
            label="Taskbar Transparency Pref"
            value={capabilities.taskbar_transparency_supported ? "Supported" : "Unsupported"}
          />
          <CapRow
            label="Animated Wallpaper Host (Exp)"
            value={
              capabilities.animated_wallpaper_experimental_available
                ? "Available (Opt-in)"
                : "Unavailable"
            }
          />
          <CapRow
            label="Taskbar Blur Tint (Exp)"
            value={
              capabilities.taskbar_blur_experimental_supported
                ? "Experimental"
                : "Unsupported on this build"
            }
          />
        </div>
      </section>

      {/* Recovery & Core Shutdown */}
      <section
        className="flex flex-wrap items-center justify-between gap-3 rounded-xl border p-4"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div className="text-sm">
          <div className="font-semibold">System Recovery & Core Process</div>
          <div className="text-xs" style={{ color: "var(--text-secondary)" }}>
            Restore original Windows settings from the transactional journal or shut down the tray daemon.
          </div>
        </div>
        <div className="flex gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={onRestoreDefaults}
            className="rounded-lg border px-3 py-1.5 text-xs font-medium text-amber-400 hover:bg-amber-500/10 disabled:opacity-50"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            Restore Windows Defaults
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={onShutdownCore}
            className="rounded-lg border px-3 py-1.5 text-xs font-medium text-rose-400 hover:bg-rose-500/10 disabled:opacity-50"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            Stop Core Engine
          </button>
        </div>
      </section>
    </div>
  );
}

function CapRow({ label, value }: { label: string; value: string }) {
  return (
    <div
      className="flex items-center justify-between rounded-lg border px-2.5 py-1.5"
      style={{ borderColor: "var(--border-subtle)" }}
    >
      <span style={{ color: "var(--text-secondary)" }}>{label}</span>
      <span className="font-medium">{value}</span>
    </div>
  );
}
