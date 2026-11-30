import type { KeyboardEvent } from "react";
import {
  Activity,
  AppWindow,
  Cpu,
  Image,
  LayoutGrid,
  MousePointer,
  Palette,
  Settings,
  Sparkles,
  Users,
  Volume2,
  Sun,
  Moon,
} from "lucide-react";
import type { NavSectionId } from "../types/theme68";

export interface NavItem {
  id: NavSectionId;
  label: string;
  icon: typeof Activity;
}

export const NAV_ITEMS: NavItem[] = [
  { id: "overview", label: "Overview", icon: Activity },
  { id: "themes", label: "Theme Library", icon: Palette },
  { id: "wallpapers", label: "Wallpapers", icon: Image },
  { id: "companions", label: "Desktop Companions", icon: Users },
  { id: "widgets", label: "Widgets", icon: LayoutGrid },
  { id: "taskbar", label: "Taskbar", icon: AppWindow },
  { id: "cursors", label: "Cursors", icon: MousePointer },
  { id: "sounds", label: "System Sounds", icon: Volume2 },
  { id: "effects", label: "Desktop Effects", icon: Sparkles },
  { id: "performance", label: "Performance", icon: Cpu },
  { id: "settings", label: "Settings", icon: Settings },
];

interface SidebarProps {
  active: NavSectionId;
  onSelect: (id: NavSectionId) => void;
  connected: boolean;
  uiTheme: "dark" | "light";
  onToggleUiTheme: () => void;
  coreVersion?: string;
}

export function Sidebar({
  active,
  onSelect,
  connected,
  uiTheme,
  onToggleUiTheme,
  coreVersion,
}: SidebarProps) {
  function handleKeyDown(e: KeyboardEvent<HTMLElement>, index: number) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      const next = NAV_ITEMS[(index + 1) % NAV_ITEMS.length];
      if (next) onSelect(next.id);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      const prev = NAV_ITEMS[(index - 1 + NAV_ITEMS.length) % NAV_ITEMS.length];
      if (prev) onSelect(prev.id);
    }
  }

  return (
    <aside
      aria-label="Primary navigation"
      className="flex h-full w-60 shrink-0 flex-col border-r px-3 py-4"
      style={{
        backgroundColor: "var(--bg-sidebar)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="mb-4 flex items-center justify-between px-2">
        <div>
          <div className="flex items-center gap-2">
            <span className="inline-flex h-6 w-6 items-center justify-center rounded-md bg-sky-500/20 text-xs font-bold text-sky-400">
              68
            </span>
            <h1 className="text-base font-semibold tracking-tight">theme68</h1>
          </div>
          <p className="mt-0.5 text-[11px]" style={{ color: "var(--text-secondary)" }}>
            Zero Bloat Engine
          </p>
        </div>

        <button
          type="button"
          onClick={onToggleUiTheme}
          title={uiTheme === "dark" ? "Switch UI to light mode" : "Switch UI to dark mode"}
          aria-label="Toggle dashboard color theme"
          className="rounded-md border p-1.5 transition-colors hover:bg-sky-500/10 focus:outline-none focus:ring-2 focus:ring-sky-400"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          {uiTheme === "dark" ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
        </button>
      </div>

      <nav className="flex-1 space-y-0.5 overflow-y-auto pr-1">
        {NAV_ITEMS.map((item, idx) => {
          const Icon = item.icon;
          const isActive = active === item.id;
          return (
            <button
              key={item.id}
              type="button"
              aria-current={isActive ? "page" : undefined}
              onClick={() => onSelect(item.id)}
              onKeyDown={(e) => handleKeyDown(e, idx)}
              className={`flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-sm font-medium transition-colors focus:outline-none focus:ring-2 focus:ring-sky-400 ${
                isActive
                  ? "bg-sky-500/15 text-sky-400"
                  : "hover:bg-slate-500/10"
              }`}
              style={!isActive ? { color: "var(--text-secondary)" } : undefined}
            >
              <Icon className="h-4 w-4 shrink-0" />
              <span className="truncate">{item.label}</span>
            </button>
          );
        })}
      </nav>

      <div
        className="mt-3 rounded-lg border px-2.5 py-2 text-xs"
        style={{
          borderColor: "var(--border-subtle)",
          backgroundColor: "var(--bg-card)",
        }}
      >
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-1.5 font-medium">
            <span
              className={`h-2 w-2 rounded-full ${
                connected ? "bg-emerald-400" : "bg-amber-400"
              }`}
            />
            {connected ? "Core Connected" : "Core Offline"}
          </span>
          {coreVersion && (
            <span style={{ color: "var(--text-secondary)" }}>v{coreVersion}</span>
          )}
        </div>
        <p className="mt-1 text-[11px]" style={{ color: "var(--text-secondary)" }}>
          Closing window releases WebView2.
        </p>
      </div>
    </aside>
  );
}
