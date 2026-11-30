import { Plus, Trash2, Volume2 } from "lucide-react";
import type {
  AppConfig,
  CapabilitySupport,
  EffectKind,
  WallpaperFitMode,
  WallpaperMode,
  WidgetKind,
} from "../types/theme68";

interface ModulePageProps {
  config: AppConfig;
  capabilities: CapabilitySupport;
  busy: boolean;
  onSaveConfig: (next: AppConfig) => void;
  onPreviewSound: (wavPath: string) => void;
}

export function WallpapersPage({
  config,
  capabilities,
  busy,
  onSaveConfig,
}: ModulePageProps) {
  const wp = config.modules.wallpaper;
  const update = (patch: Partial<AppConfig["modules"]["wallpaper"]>) =>
    onSaveConfig({
      ...config,
      modules: { ...config.modules, wallpaper: { ...wp, ...patch } },
    });

  return (
    <div className="space-y-5">
      <PageHeader
        title="Wallpapers"
        subtitle="Static, slideshow, light/dark auto-switching, multi-monitor, and opt-in animated hosting."
        enabled={wp.enabled}
        busy={busy}
        onToggle={(v) => update({ enabled: v })}
      />

      <Card>
        <div className="grid gap-3 sm:grid-cols-2">
          <SelectField
            label="Mode"
            value={wp.mode}
            options={[
              { value: "static", label: "Static Wallpaper" },
              { value: "slideshow", label: "Slideshow" },
              { value: "light_dark_auto", label: "Light / Dark Auto Switch" },
              {
                value: "animated_experimental",
                label: "Animated Host (Experimental)",
              },
            ]}
            onChange={(v) => update({ mode: v as WallpaperMode })}
          />
          <SelectField
            label="Fit Mode"
            value={wp.fit}
            options={[
              { value: "fill", label: "Fill" },
              { value: "fit", label: "Fit" },
              { value: "stretch", label: "Stretch" },
              { value: "center", label: "Center" },
              { value: "tile", label: "Tile" },
              { value: "span", label: "Span" },
            ]}
            onChange={(v) => update({ fit: v as WallpaperFitMode })}
          />
        </div>

        {wp.mode === "animated_experimental" && (
          <div className="mt-3 rounded-lg border border-amber-500/30 bg-amber-500/10 p-3 text-xs text-amber-300">
            Experimental Desktop Host:{" "}
            {capabilities.animated_wallpaper_experimental_available
              ? "WorkerW/Progman host is available when Experimental Features are enabled in Settings."
              : "WorkerW desktop host is not available on this shell session; falling back safely to static wallpaper."}
          </div>
        )}

        <div className="mt-3 grid gap-3">
          <TextField
            label="Static / Primary Wallpaper Path"
            value={wp.static_path ?? ""}
            placeholder="C:\Users\...\wallpaper.png"
            onChange={(val) => update({ static_path: val || null })}
          />
          {wp.mode === "light_dark_auto" && (
            <div className="grid gap-3 sm:grid-cols-2">
              <TextField
                label="Light Theme Wallpaper"
                value={wp.light_path ?? ""}
                placeholder="C:\Users\...\light.png"
                onChange={(val) => update({ light_path: val || null })}
              />
              <TextField
                label="Dark Theme Wallpaper"
                value={wp.dark_path ?? ""}
                placeholder="C:\Users\...\dark.png"
                onChange={(val) => update({ dark_path: val || null })}
              />
            </div>
          )}
          {wp.mode === "animated_experimental" && (
            <div className="grid gap-3 sm:grid-cols-2">
              <TextField
                label="Animated Wallpaper Asset Path"
                value={wp.animated_asset_path ?? ""}
                placeholder="C:\Users\...\animated.png"
                onChange={(val) => update({ animated_asset_path: val || null })}
              />
              <NumberField
                label="Animated FPS Cap (5..60)"
                value={wp.animated_fps_cap}
                onChange={(n) => update({ animated_fps_cap: n })}
              />
            </div>
          )}
          {wp.mode === "slideshow" && (
            <div className="grid gap-3">
              <NumberField
                label="Slideshow Interval (seconds)"
                value={wp.slideshow_interval_secs}
                onChange={(n) => update({ slideshow_interval_secs: n })}
              />
              <label className="block text-xs" style={{ color: "var(--text-secondary)" }}>
                Slideshow Image Paths (one path per line)
                <textarea
                  rows={3}
                  value={wp.slideshow_paths.join("\n")}
                  placeholder={"C:\\Users\\...\\slide1.png\nC:\\Users\\...\\slide2.jpg"}
                  onChange={(e) =>
                    update({
                      slideshow_paths: e.target.value
                        .split(/\r?\n/)
                        .map((s) => s.trim())
                        .filter(Boolean),
                    })
                  }
                  className="mt-1 w-full rounded-lg border bg-transparent px-3 py-1.5 text-sm text-inherit focus:outline-none focus:ring-2 focus:ring-sky-400"
                  style={{ borderColor: "var(--border-subtle)" }}
                />
              </label>
            </div>
          )}
          <label className="flex cursor-pointer items-center justify-between text-sm">
            <span>Suspend animated wallpaper on battery</span>
            <input
              type="checkbox"
              checked={wp.suspend_on_battery}
              onChange={(e) => update({ suspend_on_battery: e.target.checked })}
              className="h-4 w-4 accent-sky-400"
            />
          </label>
        </div>

        {/* Multi-Monitor Overrides */}
        <div
          className="mt-4 border-t pt-4"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between">
            <span className="text-xs font-semibold uppercase tracking-wide" style={{ color: "var(--text-secondary)" }}>
              Per-Monitor Wallpapers ({wp.per_monitor.length})
            </span>
            <button
              type="button"
              disabled={busy}
              onClick={() =>
                update({
                  per_monitor: [
                    ...wp.per_monitor,
                    { monitor_id: "\\\\.\\DISPLAY1", image_path: "", fit: wp.fit },
                  ],
                })
              }
              className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-xs font-medium hover:bg-sky-500/10"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <Plus className="h-3.5 w-3.5" />
              Add Monitor Override
            </button>
          </div>
          {wp.per_monitor.length > 0 && (
            <div className="mt-2.5 space-y-2">
              {wp.per_monitor.map((pm, idx) => (
                <div
                  key={`${pm.monitor_id}-${idx}`}
                  className="grid items-end gap-2 rounded-lg border p-2.5 sm:grid-cols-12"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div className="sm:col-span-3">
                    <TextField
                      label="Monitor ID"
                      value={pm.monitor_id}
                      onChange={(val) => {
                        const next = [...wp.per_monitor];
                        next[idx] = { ...pm, monitor_id: val };
                        update({ per_monitor: next });
                      }}
                    />
                  </div>
                  <div className="sm:col-span-6">
                    <TextField
                      label="Wallpaper Path"
                      value={pm.image_path}
                      placeholder="C:\Users\...\monitor.png"
                      onChange={(val) => {
                        const next = [...wp.per_monitor];
                        next[idx] = { ...pm, image_path: val };
                        update({ per_monitor: next });
                      }}
                    />
                  </div>
                  <div className="sm:col-span-2">
                    <SelectField
                      label="Fit"
                      value={pm.fit}
                      options={[
                        { value: "fill", label: "Fill" },
                        { value: "fit", label: "Fit" },
                        { value: "stretch", label: "Stretch" },
                        { value: "center", label: "Center" },
                      ]}
                      onChange={(v) => {
                        const next = [...wp.per_monitor];
                        next[idx] = { ...pm, fit: v as WallpaperFitMode };
                        update({ per_monitor: next });
                      }}
                    />
                  </div>
                  <div className="flex justify-end pb-1 sm:col-span-1">
                    <button
                      type="button"
                      aria-label={`Remove monitor ${pm.monitor_id}`}
                      onClick={() =>
                        update({
                          per_monitor: wp.per_monitor.filter((_, i) => i !== idx),
                        })
                      }
                      className="text-rose-400 hover:text-rose-300"
                    >
                      <Trash2 className="h-4 w-4" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </Card>
    </div>
  );
}

export function CompanionsPage({ config, busy, onSaveConfig }: ModulePageProps) {
  const dc = config.modules.desktop_companions;
  const update = (
    patch: Partial<AppConfig["modules"]["desktop_companions"]>
  ) =>
    onSaveConfig({
      ...config,
      modules: { ...config.modules, desktop_companions: { ...dc, ...patch } },
    });

  const addCharacter = () => {
    const idx = dc.characters.length + 1;
    update({
      characters: [
        ...dc.characters,
        {
          id: `companion-${idx}`,
          name: `Companion ${idx}`,
          sprite_sheet_path: null,
          enabled: true,
          x: 140 + idx * 40,
          y: 160,
          scale: 1.0,
          fps_limit: 24,
          click_through: false,
          allow_cursor_interaction: true,
          confine_to_work_area: true,
        },
      ],
    });
  };

  return (
    <div className="space-y-5">
      <PageHeader
        title="Desktop Companions"
        subtitle="Sprite-sheet desktop characters with state machines, per-character FPS limits, and click-through support."
        enabled={dc.enabled}
        busy={busy}
        onToggle={(v) => update({ enabled: v })}
      />

      <Card>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <label className="flex cursor-pointer items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={dc.suspend_when_desktop_hidden}
              onChange={(e) =>
                update({ suspend_when_desktop_hidden: e.target.checked })
              }
              className="h-4 w-4 accent-sky-400"
            />
            <span>Suspend companions when desktop is covered or locked</span>
          </label>
          <button
            type="button"
            disabled={busy}
            onClick={addCharacter}
            className="inline-flex items-center gap-1.5 rounded-lg bg-sky-500 px-3 py-1.5 text-xs font-medium text-slate-950 hover:bg-sky-400"
          >
            <Plus className="h-3.5 w-3.5" />
            Add Companion
          </button>
        </div>

        <div className="mt-4 space-y-3">
          {dc.characters.length === 0 ? (
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              No desktop companions configured. Click Add Companion to spawn a character.
            </p>
          ) : (
            dc.characters.map((ch, i) => (
              <div
                key={ch.id}
                className="rounded-lg border p-3 space-y-2"
                style={{ borderColor: "var(--border-subtle)" }}
              >
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={ch.enabled}
                      onChange={(e) => {
                        const next = [...dc.characters];
                        next[i] = { ...ch, enabled: e.target.checked };
                        update({ characters: next });
                      }}
                      className="h-4 w-4 accent-sky-400"
                    />
                    <span className="text-sm font-semibold">{ch.name}</span>
                  </div>
                  <button
                    type="button"
                    aria-label={`Remove ${ch.name}`}
                    onClick={() =>
                      update({
                        characters: dc.characters.filter((_, idx) => idx !== i),
                      })
                    }
                    className="text-rose-400 hover:text-rose-300"
                  >
                    <Trash2 className="h-4 w-4" />
                  </button>
                </div>
                <div className="grid gap-2 text-xs sm:grid-cols-4">
                  <NumberField
                    label="FPS Limit"
                    value={ch.fps_limit}
                    onChange={(n) => {
                      const next = [...dc.characters];
                      next[i] = { ...ch, fps_limit: n };
                      update({ characters: next });
                    }}
                  />
                  <NumberField
                    label="Scale"
                    value={ch.scale}
                    onChange={(n) => {
                      const next = [...dc.characters];
                      next[i] = { ...ch, scale: n };
                      update({ characters: next });
                    }}
                  />
                  <NumberField
                    label="Position X"
                    value={ch.x}
                    onChange={(n) => {
                      const next = [...dc.characters];
                      next[i] = { ...ch, x: Math.round(n) };
                      update({ characters: next });
                    }}
                  />
                  <NumberField
                    label="Position Y"
                    value={ch.y}
                    onChange={(n) => {
                      const next = [...dc.characters];
                      next[i] = { ...ch, y: Math.round(n) };
                      update({ characters: next });
                    }}
                  />
                </div>
                <TextField
                  label="Sprite Sheet Path (.png, leave empty for bundled Pixel Fox)"
                  value={ch.sprite_sheet_path ?? ""}
                  placeholder="C:\Users\...\sprite.png"
                  onChange={(val) => {
                    const next = [...dc.characters];
                    next[i] = { ...ch, sprite_sheet_path: val || null };
                    update({ characters: next });
                  }}
                />
                <div className="flex flex-wrap gap-4 pt-1 text-xs">
                  <label className="flex cursor-pointer items-center gap-2">
                    <input
                      type="checkbox"
                      checked={ch.click_through}
                      onChange={(e) => {
                        const next = [...dc.characters];
                        next[i] = { ...ch, click_through: e.target.checked };
                        update({ characters: next });
                      }}
                      className="h-4 w-4 accent-sky-400"
                    />
                    <span>Click-through</span>
                  </label>
                  <label className="flex cursor-pointer items-center gap-2">
                    <input
                      type="checkbox"
                      checked={ch.allow_cursor_interaction}
                      onChange={(e) => {
                        const next = [...dc.characters];
                        next[i] = { ...ch, allow_cursor_interaction: e.target.checked };
                        update({ characters: next });
                      }}
                      className="h-4 w-4 accent-sky-400"
                    />
                    <span>Cursor interaction</span>
                  </label>
                  <label className="flex cursor-pointer items-center gap-2">
                    <input
                      type="checkbox"
                      checked={ch.confine_to_work_area}
                      onChange={(e) => {
                        const next = [...dc.characters];
                        next[i] = { ...ch, confine_to_work_area: e.target.checked };
                        update({ characters: next });
                      }}
                      className="h-4 w-4 accent-sky-400"
                    />
                    <span>Confine to work area</span>
                  </label>
                </div>
              </div>
            ))
          )}
        </div>
      </Card>
    </div>
  );
}

export function WidgetsPage({ config, busy, onSaveConfig }: ModulePageProps) {
  const wmod = config.modules.widgets;
  const update = (patch: Partial<AppConfig["modules"]["widgets"]>) =>
    onSaveConfig({
      ...config,
      modules: { ...config.modules, widgets: { ...wmod, ...patch } },
    });

  const addWidget = (kind: WidgetKind) => {
    const id = `${kind}-${wmod.items.length + 1}`;
    update({
      items: [
        ...wmod.items,
        {
          id,
          kind,
          enabled: true,
          x: 48 + wmod.items.length * 24,
          y: 48 + wmod.items.length * 24,
          width: 220,
          height: 100,
          scale: 1.0,
          opacity: 0.9,
          font_family: "Segoe UI Variable Display",
          font_size: 24,
          text_color: "#F8FAFC",
          background_color: "#0F172ACC",
          accent_color: "#38BDF8",
          snap_to_grid: true,
          click_through: false,
          custom_text: "theme68",
        },
      ],
    });
  };

  return (
    <div className="space-y-5">
      <PageHeader
        title="Widgets"
        subtitle="Lightweight desktop overlays sharing one central metrics collector."
        enabled={wmod.enabled}
        busy={busy}
        onToggle={(v) => update({ enabled: v })}
      />

      <Card>
        <div className="mb-3 flex flex-wrap items-end justify-between gap-3">
          <div className="w-40">
            <NumberField
              label="Snap Grid Size (px)"
              value={wmod.grid_size}
              onChange={(n) => update({ grid_size: Math.max(1, Math.round(n)) })}
            />
          </div>
          <span className="text-xs" style={{ color: "var(--text-secondary)" }}>
            Tip: disable Click-through on a widget to drag it directly on the desktop.
          </span>
        </div>

        <div className="flex flex-wrap gap-2">
          {(
            [
              "clock",
              "date",
              "calendar",
              "cpu",
              "ram",
              "gpu",
              "battery",
              "storage",
              "network",
              "custom_text",
              "weather",
            ] as WidgetKind[]
          ).map((kind) => (
            <button
              key={kind}
              type="button"
              disabled={busy}
              onClick={() => addWidget(kind)}
              className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-xs font-medium capitalize hover:bg-sky-500/10"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <Plus className="h-3 w-3" />
              {kind.replace("_", " ")}
            </button>
          ))}
        </div>

        <div className="mt-4 space-y-3">
          {wmod.items.length === 0 ? (
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              No desktop widgets added yet. Pick any widget type above to create one.
            </p>
          ) : (
            wmod.items.map((item, idx) => {
              const patchItem = (
                patch: Partial<AppConfig["modules"]["widgets"]["items"][number]>
              ) => {
                const next = [...wmod.items];
                next[idx] = { ...item, ...patch };
                update({ items: next });
              };
              return (
                <div
                  key={item.id}
                  className="space-y-2.5 rounded-lg border p-3 text-xs"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="flex items-center gap-2">
                      <input
                        type="checkbox"
                        checked={item.enabled}
                        onChange={(e) => patchItem({ enabled: e.target.checked })}
                        className="h-4 w-4 accent-sky-400"
                      />
                      <span className="text-sm font-medium capitalize">
                        {item.kind.replace("_", " ")}
                      </span>
                      <span style={{ color: "var(--text-secondary)" }}>
                        ({item.x}, {item.y}) • {item.width}x{item.height}
                      </span>
                    </div>

                    <div className="flex items-center gap-3">
                      <label className="flex items-center gap-1.5">
                        <span>Opacity</span>
                        <input
                          type="range"
                          min={0.2}
                          max={1}
                          step={0.05}
                          value={item.opacity}
                          onChange={(e) =>
                            patchItem({ opacity: Number(e.target.value) })
                          }
                        />
                      </label>
                      <button
                        type="button"
                        aria-label={`Remove ${item.id}`}
                        onClick={() =>
                          update({
                            items: wmod.items.filter((_, i) => i !== idx),
                          })
                        }
                        className="text-rose-400 hover:text-rose-300"
                      >
                        <Trash2 className="h-4 w-4" />
                      </button>
                    </div>
                  </div>

                  <div className="grid gap-2 sm:grid-cols-5">
                    <NumberField label="X" value={item.x} onChange={(n) => patchItem({ x: Math.round(n) })} />
                    <NumberField label="Y" value={item.y} onChange={(n) => patchItem({ y: Math.round(n) })} />
                    <NumberField label="Width" value={item.width} onChange={(n) => patchItem({ width: Math.max(64, Math.round(n)) })} />
                    <NumberField label="Height" value={item.height} onChange={(n) => patchItem({ height: Math.max(40, Math.round(n)) })} />
                    <NumberField label="Scale" value={item.scale} onChange={(n) => patchItem({ scale: n })} />
                  </div>

                  <div className="grid gap-2 sm:grid-cols-5">
                    <TextField label="Font Family" value={item.font_family} onChange={(v) => patchItem({ font_family: v })} />
                    <NumberField label="Font Size" value={item.font_size} onChange={(n) => patchItem({ font_size: n })} />
                    <TextField label="Text Color" value={item.text_color} onChange={(v) => patchItem({ text_color: v })} />
                    <TextField label="Background" value={item.background_color} onChange={(v) => patchItem({ background_color: v })} />
                    <TextField label="Accent Color" value={item.accent_color} onChange={(v) => patchItem({ accent_color: v })} />
                  </div>

                  {item.kind === "custom_text" && (
                    <TextField
                      label="Custom Widget Text"
                      value={item.custom_text}
                      onChange={(v) => patchItem({ custom_text: v })}
                    />
                  )}

                  <div className="flex flex-wrap gap-4 pt-1">
                    <label className="flex cursor-pointer items-center gap-2">
                      <input
                        type="checkbox"
                        checked={item.snap_to_grid}
                        onChange={(e) => patchItem({ snap_to_grid: e.target.checked })}
                        className="h-4 w-4 accent-sky-400"
                      />
                      <span>Snap to grid</span>
                    </label>
                    <label className="flex cursor-pointer items-center gap-2">
                      <input
                        type="checkbox"
                        checked={item.click_through}
                        onChange={(e) => patchItem({ click_through: e.target.checked })}
                        className="h-4 w-4 accent-sky-400"
                      />
                      <span>Click-through</span>
                    </label>
                  </div>
                </div>
              );
            })
          )}
        </div>
      </Card>
    </div>
  );
}

export function TaskbarPage({
  config,
  capabilities,
  busy,
  onSaveConfig,
}: ModulePageProps) {
  const tb = config.modules.taskbar;
  const update = (patch: Partial<AppConfig["modules"]["taskbar"]>) =>
    onSaveConfig({
      ...config,
      modules: { ...config.modules, taskbar: { ...tb, ...patch } },
    });

  return (
    <div className="space-y-5">
      <PageHeader
        title="Taskbar"
        subtitle="Supported Windows personalization flags without Explorer patching or DLL injection."
        enabled={tb.enabled}
        busy={busy}
        onToggle={(v) => update({ enabled: v })}
      />

      <Card>
        <div className="space-y-3 text-sm">
          <label className="flex cursor-pointer items-center justify-between">
            <span>
              Enable Windows Transparency Effects (
              {capabilities.taskbar_transparency_supported ? "Supported" : "Unsupported"})
            </span>
            <input
              type="checkbox"
              checked={tb.enable_transparency}
              onChange={(e) => update({ enable_transparency: e.target.checked })}
              className="h-4 w-4 accent-sky-400"
            />
          </label>
          <label className="flex cursor-pointer items-center justify-between">
            <span>Show Accent Color on Start & Taskbar (ColorPrevalence)</span>
            <input
              type="checkbox"
              checked={tb.color_prevalence}
              onChange={(e) => update({ color_prevalence: e.target.checked })}
              className="h-4 w-4 accent-sky-400"
            />
          </label>
          <div className="rounded-lg border border-amber-500/30 bg-amber-500/10 p-3 text-xs text-amber-300">
            Arbitrary custom taskbar acrylic overrides are marked{" "}
            <strong>
              {capabilities.taskbar_blur_experimental_supported
                ? "Experimental"
                : "Unsupported on this Windows build"}
            </strong>{" "}
            and never inject code into Explorer.
          </div>
        </div>
      </Card>
    </div>
  );
}

export function CursorsPage({ config, busy, onSaveConfig }: ModulePageProps) {
  const cur = config.modules.cursor;
  const update = (patch: Partial<AppConfig["modules"]["cursor"]>) =>
    onSaveConfig({
      ...config,
      modules: { ...config.modules, cursor: { ...cur, ...patch } },
    });

  return (
    <div className="space-y-5">
      <PageHeader
        title="Cursors"
        subtitle="Validated .cur / .ani role mappings with safe Windows cursor restoration."
        enabled={cur.enabled}
        busy={busy}
        onToggle={(v) => update({ enabled: v })}
      />

      <Card>
        <div className="grid gap-3 sm:grid-cols-2">
          <TextField
            label="Arrow Cursor (.cur / .ani)"
            value={cur.roles.arrow ?? ""}
            placeholder="C:\Users\...\arrow.cur"
            onChange={(val) =>
              update({ roles: { ...cur.roles, arrow: val || null } })
            }
          />
          <TextField
            label="Pointer / Hand Cursor"
            value={cur.roles.hand ?? ""}
            placeholder="C:\Users\...\hand.cur"
            onChange={(val) =>
              update({ roles: { ...cur.roles, hand: val || null } })
            }
          />
          <TextField
            label="Text Select (IBeam)"
            value={cur.roles.ibeam ?? ""}
            placeholder="C:\Users\...\ibeam.cur"
            onChange={(val) =>
              update({ roles: { ...cur.roles, ibeam: val || null } })
            }
          />
          <TextField
            label="Busy (Wait)"
            value={cur.roles.wait ?? ""}
            placeholder="C:\Users\...\wait.ani"
            onChange={(val) =>
              update({ roles: { ...cur.roles, wait: val || null } })
            }
          />
          <TextField
            label="Working in Background (AppStarting)"
            value={cur.roles.app_starting ?? ""}
            placeholder="C:\Users\...\starting.ani"
            onChange={(val) =>
              update({ roles: { ...cur.roles, app_starting: val || null } })
            }
          />
          <TextField
            label="Precision Select (Crosshair)"
            value={cur.roles.crosshair ?? ""}
            placeholder="C:\Users\...\cross.cur"
            onChange={(val) =>
              update({ roles: { ...cur.roles, crosshair: val || null } })
            }
          />
          <TextField
            label="Move (SizeAll)"
            value={cur.roles.size_all ?? ""}
            placeholder="C:\Users\...\move.cur"
            onChange={(val) =>
              update({ roles: { ...cur.roles, size_all: val || null } })
            }
          />
        </div>

        <label className="mt-4 flex cursor-pointer items-center justify-between text-sm">
          <span>Enable cursor trail overlay integration</span>
          <input
            type="checkbox"
            checked={cur.cursor_trail_effect}
            onChange={(e) => update({ cursor_trail_effect: e.target.checked })}
            className="h-4 w-4 accent-sky-400"
          />
        </label>

        <div className="mt-4">
          <div className="mb-2 text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
            Cursor State Preview Pad (hover targets below to verify Windows cursor states)
          </div>
          <div className="grid grid-cols-2 gap-2 text-xs sm:grid-cols-4">
            <div className="cursor-default rounded-lg border px-3 py-2 text-center" style={{ borderColor: "var(--border-subtle)" }}>
              Arrow (Default)
            </div>
            <div className="cursor-pointer rounded-lg border px-3 py-2 text-center" style={{ borderColor: "var(--border-subtle)" }}>
              Hand (Link)
            </div>
            <div className="cursor-text rounded-lg border px-3 py-2 text-center" style={{ borderColor: "var(--border-subtle)" }}>
              IBeam (Text)
            </div>
            <div className="cursor-crosshair rounded-lg border px-3 py-2 text-center" style={{ borderColor: "var(--border-subtle)" }}>
              Crosshair
            </div>
          </div>
        </div>
      </Card>
    </div>
  );
}

export function SoundsPage({
  config,
  busy,
  onSaveConfig,
  onPreviewSound,
}: ModulePageProps) {
  const snd = config.modules.sounds;
  const update = (patch: Partial<AppConfig["modules"]["sounds"]>) =>
    onSaveConfig({
      ...config,
      modules: { ...config.modules, sounds: { ...snd, ...patch } },
    });

  return (
    <div className="space-y-5">
      <PageHeader
        title="System Sounds"
        subtitle="Custom WAV sound scheme mappings with instant preview and rollback."
        enabled={snd.enabled}
        busy={busy}
        onToggle={(v) => update({ enabled: v })}
      />

      <Card>
        <div className="flex justify-between items-center">
          <span className="text-sm font-medium">Sound Event Mappings</span>
          <button
            type="button"
            onClick={() =>
              update({
                events: [
                  ...snd.events,
                  { event_name: "SystemNotification", wav_path: "" },
                ],
              })
            }
            className="inline-flex items-center gap-1 rounded-lg bg-sky-500 px-2.5 py-1 text-xs font-medium text-slate-950"
          >
            <Plus className="h-3.5 w-3.5" /> Add Event
          </button>
        </div>
        <div className="mt-3 space-y-2">
          {snd.events.length === 0 ? (
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              No custom sound events configured.
            </p>
          ) : (
            snd.events.map((ev, i) => (
              <div key={`${ev.event_name}-${i}`} className="flex flex-wrap gap-2">
                <input
                  type="text"
                  value={ev.event_name}
                  onChange={(e) => {
                    const next = [...snd.events];
                    next[i] = { ...ev, event_name: e.target.value };
                    update({ events: next });
                  }}
                  placeholder="SystemNotification"
                  className="w-44 rounded-lg border bg-transparent px-2.5 py-1.5 text-sm"
                  style={{ borderColor: "var(--border-subtle)" }}
                />
                <input
                  type="text"
                  value={ev.wav_path}
                  onChange={(e) => {
                    const next = [...snd.events];
                    next[i] = { ...ev, wav_path: e.target.value };
                    update({ events: next });
                  }}
                  placeholder="C:\Users\...\notify.wav"
                  className="flex-1 rounded-lg border bg-transparent px-2.5 py-1.5 text-sm"
                  style={{ borderColor: "var(--border-subtle)" }}
                />
                <button
                  type="button"
                  disabled={!ev.wav_path}
                  onClick={() => onPreviewSound(ev.wav_path)}
                  className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-xs hover:bg-sky-500/10 disabled:opacity-40"
                  style={{ borderColor: "var(--border-subtle)" }}
                >
                  <Volume2 className="h-3.5 w-3.5" /> Preview
                </button>
                <button
                  type="button"
                  aria-label={`Remove sound ${ev.event_name}`}
                  onClick={() =>
                    update({
                      events: snd.events.filter((_, idx) => idx !== i),
                    })
                  }
                  className="text-rose-400 hover:text-rose-300"
                >
                  <Trash2 className="h-4 w-4" />
                </button>
              </div>
            ))
          )}
        </div>
      </Card>
    </div>
  );
}

export function EffectsPage({ config, busy, onSaveConfig }: ModulePageProps) {
  const fx = config.modules.desktop_effects;
  const update = (patch: Partial<AppConfig["modules"]["desktop_effects"]>) =>
    onSaveConfig({
      ...config,
      modules: { ...config.modules, desktop_effects: { ...fx, ...patch } },
    });

  return (
    <div className="space-y-5">
      <PageHeader
        title="Desktop Effects"
        subtitle="Bounded-particle mouse trails and ambient effects with automatic battery & gaming suspension."
        enabled={fx.enabled}
        busy={busy}
        onToggle={(v) => update({ enabled: v })}
      />

      <Card>
        <div className="grid gap-3 sm:grid-cols-2">
          <SelectField
            label="Effect Preset"
            value={fx.effect}
            options={[
              { value: "mouse_particles", label: "Mouse Particles" },
              { value: "cursor_trails", label: "Cursor Trails" },
              { value: "ambient_dust", label: "Ambient Dust" },
              { value: "seasonal_snow", label: "Seasonal Snow" },
              { value: "seasonal_sakura", label: "Seasonal Sakura" },
            ]}
            onChange={(v) => update({ effect: v as EffectKind })}
          />
          <TextField
            label="Accent Color (#RRGGBB)"
            value={fx.color_hex}
            onChange={(v) => update({ color_hex: v })}
          />
          <NumberField
            label="Max Particles (4..240)"
            value={fx.max_particles}
            onChange={(n) => update({ max_particles: n })}
          />
          <NumberField
            label="FPS Limit (5..60)"
            value={fx.fps_limit}
            onChange={(n) => update({ fps_limit: n })}
          />
          <SelectField
            label="Quality"
            value={fx.quality}
            options={[
              { value: "low", label: "Low" },
              { value: "balanced", label: "Balanced" },
              { value: "high", label: "High" },
            ]}
            onChange={(v) => update({ quality: v })}
          />
          <label className="block text-xs" style={{ color: "var(--text-secondary)" }}>
            Opacity ({Math.round(fx.opacity * 100)}%)
            <input
              type="range"
              min={0.1}
              max={1}
              step={0.05}
              value={fx.opacity}
              onChange={(e) => update({ opacity: Number(e.target.value) })}
              className="mt-2.5 w-full"
            />
          </label>
        </div>
        <label className="mt-3 flex cursor-pointer items-center justify-between text-sm">
          <span>Pause particle effects on battery</span>
          <input
            type="checkbox"
            checked={fx.pause_on_battery}
            onChange={(e) => update({ pause_on_battery: e.target.checked })}
            className="h-4 w-4 accent-sky-400"
          />
        </label>
      </Card>
    </div>
  );
}

function PageHeader({
  title,
  subtitle,
  enabled,
  busy,
  onToggle,
}: {
  title: string;
  subtitle: string;
  enabled: boolean;
  busy: boolean;
  onToggle: (enabled: boolean) => void;
}) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h2 className="text-xl font-semibold tracking-tight">{title}</h2>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          {subtitle}
        </p>
      </div>
      <label className="flex cursor-pointer items-center gap-2 rounded-lg border px-3 py-1.5 text-sm font-medium" style={{ borderColor: "var(--border-subtle)" }}>
        <span>{enabled ? "Enabled" : "Disabled"}</span>
        <input
          type="checkbox"
          checked={enabled}
          disabled={busy}
          onChange={(e) => onToggle(e.target.checked)}
          className="h-4 w-4 accent-sky-400"
        />
      </label>
    </div>
  );
}

function Card({ children }: { children: React.ReactNode }) {
  return (
    <section
      className="rounded-xl border p-4"
      style={{
        backgroundColor: "var(--bg-card)",
        borderColor: "var(--border-subtle)",
      }}
    >
      {children}
    </section>
  );
}

function TextField({
  label,
  value,
  placeholder,
  onChange,
}: {
  label: string;
  value: string;
  placeholder?: string;
  onChange: (value: string) => void;
}) {
  return (
    <label className="block text-xs" style={{ color: "var(--text-secondary)" }}>
      {label}
      <input
        type="text"
        value={value}
        placeholder={placeholder}
        onChange={(e) => onChange(e.target.value)}
        className="mt-1 w-full rounded-lg border bg-transparent px-3 py-1.5 text-sm text-inherit focus:outline-none focus:ring-2 focus:ring-sky-400"
        style={{ borderColor: "var(--border-subtle)" }}
      />
    </label>
  );
}

function NumberField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: number;
  onChange: (value: number) => void;
}) {
  return (
    <TextField
      label={label}
      value={String(value)}
      onChange={(raw) => {
        const n = Number(raw);
        if (Number.isFinite(n)) onChange(n);
      }}
    />
  );
}

function SelectField({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: { value: string; label: string }[];
  onChange: (value: string) => void;
}) {
  return (
    <label className="block text-xs" style={{ color: "var(--text-secondary)" }}>
      {label}
      <select
        value={value}
        onChange={(e) => onChange(e.target.value)}
        className="mt-1 w-full rounded-lg border bg-transparent px-3 py-1.5 text-sm text-inherit focus:outline-none focus:ring-2 focus:ring-sky-400"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        {options.map((o) => (
          <option key={o.value} value={o.value} className="bg-slate-900 text-slate-100">
            {o.label}
          </option>
        ))}
      </select>
    </label>
  );
}
