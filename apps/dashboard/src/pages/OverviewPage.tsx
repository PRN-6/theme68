import { Pause, Play, RotateCcw, ShieldCheck, Zap } from "lucide-react";
import type {
  AppConfig,
  EngineStateSnapshot,
  ModuleId,
  PerformanceProfile,
} from "../types/theme68";
import {
  formatBytes,
  formatKbps,
  formatPercent,
  formatUptime,
} from "../utils/format";

interface OverviewPageProps {
  snapshot: EngineStateSnapshot;
  config: AppConfig | null;
  busy: boolean;
  onSetProfile: (profile: PerformanceProfile) => void;
  onTogglePause: (paused: boolean) => void;
  onToggleModule: (id: ModuleId, enabled: boolean) => void;
  onRestoreDefaults: () => void;
}

const PROFILES: { id: PerformanceProfile; label: string; hint: string }[] = [
  { id: "eco", label: "Eco", hint: "<=15 FPS, low overhead" },
  { id: "balanced", label: "Balanced", hint: "Adaptive <=30 FPS" },
  { id: "ultra", label: "Ultra", hint: "Up to 60 FPS" },
  { id: "gaming", label: "Gaming", hint: "All effects suspended" },
];

export function OverviewPage({
  snapshot,
  config,
  busy,
  onSetProfile,
  onTogglePause,
  onToggleModule,
  onRestoreDefaults,
}: OverviewPageProps) {
  const { metrics, power_state, modules, capabilities } = snapshot;
  const activeModulesCount = modules.filter((m) => m.enabled).length;

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-semibold tracking-tight">Overview</h2>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Live telemetry and engine controls from theme68-core.exe (PID{" "}
            <span className="tabular-nums">{snapshot.core_pid}</span>)
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={() => onTogglePause(!snapshot.animations_paused)}
            className="inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-sm font-medium transition-colors hover:bg-sky-500/10 disabled:opacity-50"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            {snapshot.animations_paused ? (
              <>
                <Play className="h-4 w-4 text-emerald-400" />
                Resume Animations
              </>
            ) : (
              <>
                <Pause className="h-4 w-4 text-amber-400" />
                Pause Animations
              </>
            )}
          </button>

          <button
            type="button"
            disabled={busy}
            onClick={onRestoreDefaults}
            className="inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-sm font-medium transition-colors hover:bg-rose-500/10 disabled:opacity-50"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <RotateCcw className="h-4 w-4 text-rose-400" />
            Restore Windows Defaults
          </button>
        </div>
      </div>

      {/* Top Grid: Active Theme & Desktop Preview + Core Engine Status */}
      <div className="grid gap-4 lg:grid-cols-3">
        <section
          className="rounded-xl border p-4 lg:col-span-2"
          style={{
            backgroundColor: "var(--bg-card)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="flex items-start justify-between gap-4">
            <div>
              <span
                className="text-xs font-medium uppercase tracking-wider"
                style={{ color: "var(--text-secondary)" }}
              >
                Active Theme & Desktop Preview
              </span>
              <h3 className="mt-1 text-lg font-semibold">
                {snapshot.active_theme_name ?? "Default Windows Appearance"}
              </h3>
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                {activeModulesCount} of {modules.length} modules enabled •{" "}
                {power_state.animations_paused
                  ? `Paused (${power_state.pause_reason ?? "manual"})`
                  : `Running at <= ${power_state.effective_fps_cap} FPS cap`}
              </p>
            </div>
            <span className="inline-flex items-center gap-1 rounded-full bg-sky-500/15 px-2.5 py-1 text-xs font-medium text-sky-400">
              <Zap className="h-3.5 w-3.5" />
              {power_state.effective_profile.toUpperCase()}
            </span>
          </div>

          {/* Live Desktop Configuration Preview */}
          <div
            aria-label="Desktop configuration preview"
            className="relative mt-4 h-36 overflow-hidden rounded-lg border p-3"
            style={{
              borderColor: "var(--border-subtle)",
              background:
                config?.modules.appearance.apps_light_theme === true
                  ? "linear-gradient(135deg, #dbeafe 0%, #f1f5f9 100%)"
                  : "linear-gradient(135deg, #0f172a 0%, #1e293b 60%, #0c4a6e 100%)",
            }}
          >
            <div className="flex items-center justify-between text-xs">
              <span className="rounded bg-black/40 px-2 py-0.5 text-white backdrop-blur-sm">
                Wallpaper:{" "}
                {config?.modules.wallpaper.enabled
                  ? config.modules.wallpaper.mode
                  : "System"}
              </span>
              {config?.modules.widgets.enabled && (
                <span className="rounded bg-black/45 px-2 py-0.5 text-sky-300">
                  {config.modules.widgets.items.filter((w) => w.enabled).length}{" "}
                  widget(s)
                </span>
              )}
            </div>

            {config?.modules.desktop_companions.enabled && (
              <div className="mt-4 inline-flex items-center gap-1.5 rounded-full bg-emerald-500/20 px-2.5 py-1 text-xs text-emerald-300">
                Companions active:{" "}
                {config.modules.desktop_companions.characters
                  .filter((c) => c.enabled)
                  .map((c) => c.name)
                  .join(", ") || "None"}
              </div>
            )}

            <div
              className="absolute inset-x-0 bottom-0 flex h-7 items-center justify-between px-3 text-[11px]"
              style={{
                backgroundColor: config?.modules.taskbar.enable_transparency
                  ? "rgba(15, 23, 42, 0.72)"
                  : "rgba(15, 23, 42, 0.94)",
                color: "#e2e8f0",
              }}
            >
              <span>Taskbar ({capabilities.os_name})</span>
              <span>
                {snapshot.startup_enabled ? "Auto-start ON" : "Manual start"}
              </span>
            </div>
          </div>
        </section>

        <section
          className="rounded-xl border p-4"
          style={{
            backgroundColor: "var(--bg-card)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <span
            className="text-xs font-medium uppercase tracking-wider"
            style={{ color: "var(--text-secondary)" }}
          >
            Core Engine Health
          </span>
          <dl className="mt-3 space-y-2 text-sm">
            <div className="flex justify-between">
              <dt style={{ color: "var(--text-secondary)" }}>Uptime</dt>
              <dd className="tabular-nums font-medium">
                {formatUptime(snapshot.uptime_seconds)}
              </dd>
            </div>
            <div className="flex justify-between">
              <dt style={{ color: "var(--text-secondary)" }}>Core RAM</dt>
              <dd className="tabular-nums font-medium">
                {formatBytes(metrics.core_working_set_bytes)}
              </dd>
            </div>
            <div className="flex justify-between">
              <dt style={{ color: "var(--text-secondary)" }}>Dashboard RAM</dt>
              <dd className="tabular-nums font-medium">
                {formatBytes(metrics.dashboard_working_set_bytes)}
              </dd>
            </div>
            <div className="flex justify-between">
              <dt style={{ color: "var(--text-secondary)" }}>Renderer RAM</dt>
              <dd className="tabular-nums font-medium">
                {formatBytes(metrics.renderer_working_set_bytes)}
              </dd>
            </div>
            <div className="flex justify-between">
              <dt style={{ color: "var(--text-secondary)" }}>Restore Journal</dt>
              <dd className="flex items-center gap-1 font-medium text-emerald-400">
                <ShieldCheck className="h-3.5 w-3.5" />
                {snapshot.journal.tracked_entries} tracked
              </dd>
            </div>
          </dl>
        </section>
      </div>

      {/* Real Hardware Metrics */}
      <section className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <MetricCard
          label="CPU Usage"
          value={formatPercent(metrics.cpu_usage_percent)}
          detail={power_state.cpu_pressure ? "High load detected" : "Measured via GetSystemTimes"}
        />
        <MetricCard
          label="Memory Usage"
          value={formatPercent(metrics.ram_usage_percent)}
          detail={`${formatBytes(metrics.ram_used_bytes)} / ${formatBytes(metrics.ram_total_bytes)}`}
        />
        <MetricCard
          label="GPU Usage"
          value={
            metrics.gpu_usage_percent !== null
              ? formatPercent(metrics.gpu_usage_percent)
              : "Unavailable"
          }
          detail={metrics.gpu_name ?? "No DXGI adapter reported"}
        />
        <MetricCard
          label="Power & Network"
          value={
            metrics.battery_percent !== null
              ? `${metrics.battery_percent}% ${metrics.on_ac_power ? "(AC)" : "(Battery)"}`
              : "AC Desktop"
          }
          detail={`RX ${formatKbps(metrics.network_rx_kbps)} • TX ${formatKbps(metrics.network_tx_kbps)}`}
        />
      </section>

      {/* Performance Profile Quick Switcher */}
      <section
        className="rounded-xl border p-4"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <h3 className="text-sm font-semibold">Active Performance Profile</h3>
        <div className="mt-3 grid gap-2 sm:grid-cols-4">
          {PROFILES.map((p) => {
            const active = power_state.configured_profile === p.id;
            return (
              <button
                key={p.id}
                type="button"
                disabled={busy}
                onClick={() => onSetProfile(p.id)}
                className={`rounded-lg border px-3 py-2 text-left transition-colors focus:outline-none focus:ring-2 focus:ring-sky-400 ${
                  active
                    ? "border-sky-400 bg-sky-500/15"
                    : "hover:bg-slate-500/10"
                }`}
                style={!active ? { borderColor: "var(--border-subtle)" } : undefined}
              >
                <div className="text-sm font-semibold">{p.label}</div>
                <div className="text-xs" style={{ color: "var(--text-secondary)" }}>
                  {p.hint}
                </div>
              </button>
            );
          })}
        </div>
      </section>

      {/* Enabled Customization Modules */}
      <section
        className="rounded-xl border p-4"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold">Customization Modules</h3>
          <span className="text-xs" style={{ color: "var(--text-secondary)" }}>
            Disabled modules remain unloaded to save RAM
          </span>
        </div>

        <div className="mt-3 grid gap-2.5 md:grid-cols-2">
          {modules.map((m) => (
            <div
              key={m.id}
              className="flex items-center justify-between rounded-lg border px-3 py-2.5"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div className="min-w-0 pr-3">
                <div className="flex items-center gap-2">
                  <span className="text-sm font-medium">{m.name}</span>
                  <span
                    className="rounded px-1.5 py-0.5 text-[10px] font-medium uppercase"
                    style={{
                      backgroundColor: "rgba(56, 189, 248, 0.12)",
                      color: "var(--accent)",
                    }}
                  >
                    {m.state}
                  </span>
                  {m.experimental && (
                    <span className="rounded bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-medium text-amber-400">
                      Experimental
                    </span>
                  )}
                </div>
                <p
                  className="truncate text-xs"
                  style={{ color: "var(--text-secondary)" }}
                >
                  {m.last_error ?? m.description}
                </p>
              </div>

              <label className="inline-flex cursor-pointer items-center gap-2 text-xs">
                <input
                  type="checkbox"
                  aria-label={`Toggle ${m.name}`}
                  checked={m.enabled}
                  disabled={busy}
                  onChange={(e) => onToggleModule(m.id, e.target.checked)}
                  className="h-4 w-4 accent-sky-400"
                />
              </label>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}

function MetricCard({
  label,
  value,
  detail,
}: {
  label: string;
  value: string;
  detail: string;
}) {
  return (
    <div
      className="rounded-xl border p-4"
      style={{
        backgroundColor: "var(--bg-card)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
        {label}
      </div>
      <div className="mt-1 text-2xl font-semibold tabular-nums">{value}</div>
      <div
        className="mt-1 truncate text-xs"
        style={{ color: "var(--text-secondary)" }}
        title={detail}
      >
        {detail}
      </div>
    </div>
  );
}
