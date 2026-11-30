import type {
  AppConfig,
  EngineStateSnapshot,
  PerformanceProfile,
} from "../types/theme68";
import { formatBytes, formatPercent } from "../utils/format";

interface PerformancePageProps {
  snapshot: EngineStateSnapshot;
  config: AppConfig;
  busy: boolean;
  onSetProfile: (profile: PerformanceProfile) => void;
  onSaveConfig: (next: AppConfig) => void;
}

export function PerformancePage({
  snapshot,
  config,
  busy,
  onSetProfile,
  onSaveConfig,
}: PerformancePageProps) {
  const { metrics, power_state } = snapshot;
  const totalBytes =
    metrics.core_working_set_bytes +
    (metrics.dashboard_working_set_bytes ?? 0) +
    metrics.renderer_working_set_bytes;

  const updatePerf = (
    patch: Partial<AppConfig["performance"]>
  ) => {
    onSaveConfig({
      ...config,
      performance: {
        ...config.performance,
        ...patch,
      },
    });
  };

  return (
    <div className="space-y-5">
      <div>
        <h2 className="text-xl font-semibold tracking-tight">Performance</h2>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Adaptive rendering budgets, gaming detection, battery automation, and combined process footprint.
        </p>
      </div>

      {/* Live Overhead Summary */}
      <div className="grid gap-3 sm:grid-cols-4">
        <Stat label="Core Engine RAM" value={formatBytes(metrics.core_working_set_bytes)} />
        <Stat
          label="Dashboard RAM"
          value={formatBytes(metrics.dashboard_working_set_bytes)}
        />
        <Stat label="Renderer RAM" value={formatBytes(metrics.renderer_working_set_bytes)} />
        <Stat label="Combined Working Set" value={formatBytes(totalBytes)} />
      </div>

      {/* Detectors & Live State */}
      <section
        className="rounded-xl border p-4"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <h3 className="text-sm font-semibold">Live Environment Detectors</h3>
        <div className="mt-3 grid gap-2 text-xs sm:grid-cols-3">
          <DetectorBadge label="Fullscreen Foreground App" active={power_state.fullscreen_app_detected} />
          <DetectorBadge label="Windows Battery Saver" active={metrics.battery_saver} />
          <DetectorBadge label="Session Locked" active={power_state.session_locked} />
          <DetectorBadge label="CPU Pressure" active={power_state.cpu_pressure} />
          <DetectorBadge label="RAM Pressure" active={power_state.ram_pressure} />
          <DetectorBadge label="Animations Paused" active={power_state.animations_paused} />
        </div>
        <p className="mt-3 text-xs" style={{ color: "var(--text-secondary)" }}>
          CPU: {formatPercent(metrics.cpu_usage_percent)} • RAM:{" "}
          {formatPercent(metrics.ram_usage_percent)} • Effective FPS cap:{" "}
          {power_state.effective_fps_cap} FPS
        </p>
      </section>

      {/* Profile Selector & Caps */}
      <section
        className="rounded-xl border p-4 space-y-4"
        style={{
          backgroundColor: "var(--bg-card)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <h3 className="text-sm font-semibold">Profile & Automation Rules</h3>
        <div className="flex flex-wrap gap-2">
          {(["eco", "balanced", "ultra", "gaming"] as PerformanceProfile[]).map(
            (p) => (
              <button
                key={p}
                type="button"
                disabled={busy}
                onClick={() => onSetProfile(p)}
                className={`rounded-lg border px-3 py-1.5 text-sm font-medium capitalize ${
                  config.performance.profile === p
                    ? "border-sky-400 bg-sky-500/15 text-sky-400"
                    : "hover:bg-slate-500/10"
                }`}
                style={
                  config.performance.profile !== p
                    ? { borderColor: "var(--border-subtle)" }
                    : undefined
                }
              >
                {p}
              </button>
            )
          )}
        </div>

        <div className="grid gap-3 sm:grid-cols-2">
          <ToggleRow
            label="Auto-switch to Gaming mode on fullscreen app"
            checked={config.performance.auto_gaming_mode}
            onChange={(v) => updatePerf({ auto_gaming_mode: v })}
          />
          <ToggleRow
            label="Auto-switch to Eco profile on battery"
            checked={config.performance.auto_eco_on_battery}
            onChange={(v) => updatePerf({ auto_eco_on_battery: v })}
          />
          <ToggleRow
            label="Pause animations when Battery Saver is active"
            checked={config.performance.pause_on_battery_saver}
            onChange={(v) => updatePerf({ pause_on_battery_saver: v })}
          />
          <ToggleRow
            label="Pause animations when session is locked"
            checked={config.performance.pause_on_session_lock}
            onChange={(v) => updatePerf({ pause_on_session_lock: v })}
          />
        </div>

        <div className="grid gap-3 sm:grid-cols-3">
          <NumberField
            label="Eco FPS cap"
            value={config.performance.eco_fps_cap}
            min={1}
            max={30}
            onChange={(n) => updatePerf({ eco_fps_cap: n })}
          />
          <NumberField
            label="Balanced FPS cap"
            value={config.performance.balanced_fps_cap}
            min={10}
            max={60}
            onChange={(n) => updatePerf({ balanced_fps_cap: n })}
          />
          <NumberField
            label="Ultra FPS cap"
            value={config.performance.ultra_fps_cap}
            min={15}
            max={144}
            onChange={(n) => updatePerf({ ultra_fps_cap: n })}
          />
        </div>
      </section>
    </div>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div
      className="rounded-xl border p-3.5"
      style={{
        backgroundColor: "var(--bg-card)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="text-xs" style={{ color: "var(--text-secondary)" }}>
        {label}
      </div>
      <div className="mt-1 text-lg font-semibold tabular-nums">{value}</div>
    </div>
  );
}

function DetectorBadge({ label, active }: { label: string; active: boolean }) {
  return (
    <div
      className="flex items-center justify-between rounded-lg border px-2.5 py-2"
      style={{ borderColor: "var(--border-subtle)" }}
    >
      <span>{label}</span>
      <span
        className={`rounded px-1.5 py-0.5 font-medium ${
          active
            ? "bg-amber-500/20 text-amber-400"
            : "bg-slate-500/15 text-slate-400"
        }`}
      >
        {active ? "Active" : "Clear"}
      </span>
    </div>
  );
}

function ToggleRow({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label className="flex cursor-pointer items-center justify-between gap-3 rounded-lg border px-3 py-2 text-sm" style={{ borderColor: "var(--border-subtle)" }}>
      <span>{label}</span>
      <input
        type="checkbox"
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
        className="h-4 w-4 accent-sky-400"
      />
    </label>
  );
}

function NumberField({
  label,
  value,
  min,
  max,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  onChange: (n: number) => void;
}) {
  return (
    <label className="block text-xs" style={{ color: "var(--text-secondary)" }}>
      {label}
      <input
        type="number"
        min={min}
        max={max}
        value={value}
        onChange={(e) => {
          const parsed = Number(e.target.value);
          if (Number.isFinite(parsed)) onChange(parsed);
        }}
        className="mt-1 w-full rounded-lg border bg-transparent px-3 py-1.5 text-sm text-inherit focus:outline-none focus:ring-2 focus:ring-sky-400"
        style={{ borderColor: "var(--border-subtle)" }}
      />
    </label>
  );
}
