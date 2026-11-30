import { useCallback, useEffect, useRef, useState } from "react";
import { tauriCoreClient, type CoreApi } from "./api/coreClient";
import { Sidebar } from "./components/Sidebar";
import {
  CompanionsPage,
  CursorsPage,
  EffectsPage,
  SoundsPage,
  TaskbarPage,
  WallpapersPage,
  WidgetsPage,
} from "./pages/ModulePages";
import { OverviewPage } from "./pages/OverviewPage";
import { PerformancePage } from "./pages/PerformancePage";
import { SettingsPage } from "./pages/SettingsPage";
import { ThemeLibraryPage } from "./pages/ThemeLibraryPage";
import type {
  AppConfig,
  EngineStateSnapshot,
  ModuleId,
  NavSectionId,
  PerformanceProfile,
} from "./types/theme68";

interface AppProps {
  api?: CoreApi;
  pollIntervalMs?: number;
}

function routeToSection(route: string | null): NavSectionId {
  if (!route) return "overview";
  const cleaned = route.replace(/^\/+/, "").toLowerCase();
  const valid: NavSectionId[] = [
    "overview",
    "themes",
    "wallpapers",
    "companions",
    "widgets",
    "taskbar",
    "cursors",
    "sounds",
    "effects",
    "performance",
    "settings",
  ];
  return valid.includes(cleaned as NavSectionId)
    ? (cleaned as NavSectionId)
    : "overview";
}

export function App({ api = tauriCoreClient, pollIntervalMs = 2000 }: AppProps) {
  const [section, setSection] = useState<NavSectionId>("overview");
  const [snapshot, setSnapshot] = useState<EngineStateSnapshot | null>(null);
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [uiTheme, setUiTheme] = useState<"dark" | "light">("dark");
  const [previewingThemeId, setPreviewingThemeId] = useState<string | null>(null);

  useEffect(() => {
    document.documentElement.dataset.theme = uiTheme;
  }, [uiTheme]);

  const revision = useRef(0);
  const refreshAll = useCallback(async () => {
    const request = ++revision.current;
    try {
      const [snap, cfg] = await Promise.all([
        api.getSnapshot(),
        api.getConfig(),
      ]);
      if (request !== revision.current) return;
      setSnapshot(snap);
      setConfig(cfg);
      setError(null);
    } catch (err) {
      if (request !== revision.current) return;
      setError(err instanceof Error ? err.message : String(err));
    }
  }, [api]);

  useEffect(() => {
    let active = true;
    api
      .getInitialRoute()
      .then((r) => {
        if (active && r) setSection(routeToSection(r));
      })
      .catch(() => {});

    let timer: number | undefined;
    let polling = false;
    const poll = async () => {
      window.clearTimeout(timer);
      if (!active || document.hidden || polling) return;
      polling = true;
      try {
        await refreshAll();
      } finally {
        polling = false;
        if (active && !document.hidden) timer = window.setTimeout(poll, pollIntervalMs);
      }
    };
    void poll();
    document.addEventListener("visibilitychange", poll);
    return () => {
      active = false;
      revision.current++;
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", poll);
    };
  }, [api, pollIntervalMs, refreshAll]);

  const runAction = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await fn();
      await refreshAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleSetProfile = (profile: PerformanceProfile) =>
    void runAction(() => api.setPerformanceProfile(profile));

  const handleTogglePause = (paused: boolean) =>
    void runAction(() =>
      paused ? api.pauseAnimations() : api.resumeAnimations()
    );

  const handleToggleModule = (id: ModuleId, enabled: boolean) =>
    void runAction(() => api.setModuleEnabled(id, enabled));

  const handleSaveConfig = (next: AppConfig) =>
    void runAction(() => api.updateConfig(next));

  const handleRestoreDefaults = () =>
    void runAction(() => api.restoreWindowsDefaults());

  return (
    <div className="flex h-screen w-screen overflow-hidden">
      <Sidebar
        active={section}
        onSelect={setSection}
        connected={snapshot !== null && error === null}
        uiTheme={uiTheme}
        onToggleUiTheme={() =>
          setUiTheme((t) => (t === "dark" ? "light" : "dark"))
        }
        coreVersion={snapshot?.core_version}
      />

      <main className="flex-1 overflow-y-auto p-6">
        {error && (
          <div
            role="alert"
            className="mb-4 rounded-xl border border-rose-500/40 bg-rose-500/10 px-4 py-2.5 text-sm text-rose-300"
          >
            {error}
          </div>
        )}

        {!snapshot || !config ? (
          <div
            className="rounded-xl border p-6 text-sm"
            style={{
              backgroundColor: "var(--bg-card)",
              borderColor: "var(--border-subtle)",
              color: "var(--text-secondary)",
            }}
          >
            Connecting to theme68-core.exe over secure Windows Named Pipe...
          </div>
        ) : (
          <>
            {section === "overview" && (
              <OverviewPage
                snapshot={snapshot}
                config={config}
                busy={busy}
                onSetProfile={handleSetProfile}
                onTogglePause={handleTogglePause}
                onToggleModule={handleToggleModule}
                onRestoreDefaults={handleRestoreDefaults}
              />
            )}

            {section === "themes" && (
              <ThemeLibraryPage
                themes={snapshot.themes}
                activeThemeId={snapshot.active_theme_id}
                previewingThemeId={previewingThemeId}
                busy={busy}
                onApply={(id) =>
                  void runAction(async () => {
                    await api.applyTheme(id);
                    setPreviewingThemeId(null);
                  })
                }
                onPreview={(id) =>
                  void runAction(async () => {
                    await api.previewTheme(id);
                    setPreviewingThemeId(id);
                  })
                }
                onRevertPreview={() =>
                  void runAction(async () => {
                    await api.revertPreview();
                    setPreviewingThemeId(null);
                  })
                }
                onEdit={(id, name, author, desc) =>
                  void runAction(async () => {
                    await api.editTheme(id, name, author, desc);
                  })
                }
                onImport={(path) =>
                  void runAction(async () => {
                    await api.importTheme(path);
                  })
                }
                onExport={(id, dest) =>
                  void runAction(() => api.exportTheme(id, dest))
                }
                onCreate={(id, name, author, desc) =>
                  void runAction(async () => {
                    await api.createThemeFromCurrent(id, name, author, desc);
                  })
                }
                onDuplicate={(src, newId, newName) =>
                  void runAction(async () => {
                    await api.duplicateTheme(src, newId, newName);
                  })
                }
                onDelete={(id) => void runAction(() => api.deleteTheme(id))}
              />
            )}

            {section === "wallpapers" && (
              <WallpapersPage
                config={config}
                capabilities={snapshot.capabilities}
                busy={busy}
                onSaveConfig={handleSaveConfig}
                onPreviewSound={(p) => void runAction(() => api.previewSound(p))}
              />
            )}

            {section === "companions" && (
              <CompanionsPage
                config={config}
                capabilities={snapshot.capabilities}
                busy={busy}
                onSaveConfig={handleSaveConfig}
                onPreviewSound={(p) => void runAction(() => api.previewSound(p))}
              />
            )}

            {section === "widgets" && (
              <WidgetsPage
                config={config}
                capabilities={snapshot.capabilities}
                busy={busy}
                onSaveConfig={handleSaveConfig}
                onPreviewSound={(p) => void runAction(() => api.previewSound(p))}
              />
            )}

            {section === "taskbar" && (
              <TaskbarPage
                config={config}
                capabilities={snapshot.capabilities}
                busy={busy}
                onSaveConfig={handleSaveConfig}
                onPreviewSound={(p) => void runAction(() => api.previewSound(p))}
              />
            )}

            {section === "cursors" && (
              <CursorsPage
                config={config}
                capabilities={snapshot.capabilities}
                busy={busy}
                onSaveConfig={handleSaveConfig}
                onPreviewSound={(p) => void runAction(() => api.previewSound(p))}
              />
            )}

            {section === "sounds" && (
              <SoundsPage
                config={config}
                capabilities={snapshot.capabilities}
                busy={busy}
                onSaveConfig={handleSaveConfig}
                onPreviewSound={(p) => void runAction(() => api.previewSound(p))}
              />
            )}

            {section === "effects" && (
              <EffectsPage
                config={config}
                capabilities={snapshot.capabilities}
                busy={busy}
                onSaveConfig={handleSaveConfig}
                onPreviewSound={(p) => void runAction(() => api.previewSound(p))}
              />
            )}

            {section === "performance" && (
              <PerformancePage
                snapshot={snapshot}
                config={config}
                busy={busy}
                onSetProfile={handleSetProfile}
                onSaveConfig={handleSaveConfig}
              />
            )}

            {section === "settings" && (
              <SettingsPage
                snapshot={snapshot}
                config={config}
                busy={busy}
                onToggleStartup={(enabled) =>
                  void runAction(() => api.setStartupEnabled(enabled))
                }
                onSaveConfig={handleSaveConfig}
                onRestoreDefaults={handleRestoreDefaults}
                onShutdownCore={() =>
                  void runAction(() => api.shutdownCore())
                }
              />
            )}
          </>
        )}
      </main>
    </div>
  );
}

export default App;
