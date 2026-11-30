import { invoke } from "@tauri-apps/api/core";
import type {
  AppConfig,
  EngineStateSnapshot,
  ModuleId,
  PerformanceProfile,
  SystemMetrics,
  ThemeSummary,
} from "../types/theme68";

export interface CoreApi {
  getInitialRoute(): Promise<string | null>;
  getSnapshot(): Promise<EngineStateSnapshot>;
  getMetrics(): Promise<SystemMetrics>;
  getConfig(): Promise<AppConfig>;
  updateConfig(config: AppConfig): Promise<void>;
  setPerformanceProfile(profile: PerformanceProfile): Promise<void>;
  setModuleEnabled(module: ModuleId, enabled: boolean): Promise<void>;
  pauseAnimations(): Promise<void>;
  resumeAnimations(): Promise<void>;
  listThemes(): Promise<ThemeSummary[]>;
  applyTheme(themeId: string): Promise<void>;
  previewTheme(themeId: string): Promise<void>;
  revertPreview(): Promise<void>;
  editTheme(
    themeId: string,
    name: string,
    author: string,
    description: string
  ): Promise<ThemeSummary>;
  importTheme(archivePath: string): Promise<ThemeSummary>;
  exportTheme(themeId: string, destinationPath: string): Promise<void>;
  createThemeFromCurrent(
    themeId: string,
    name: string,
    author: string,
    description: string
  ): Promise<ThemeSummary>;
  duplicateTheme(
    sourceThemeId: string,
    newThemeId: string,
    newName: string
  ): Promise<ThemeSummary>;
  deleteTheme(themeId: string): Promise<void>;
  restoreWindowsDefaults(): Promise<void>;
  setStartupEnabled(enabled: boolean): Promise<void>;
  previewSound(wavPath: string): Promise<void>;
  shutdownCore(): Promise<void>;
}

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in window
  );
}

export const tauriCoreClient: CoreApi = {
  getInitialRoute: () => invoke<string | null>("get_initial_route"),
  getSnapshot: () => invoke<EngineStateSnapshot>("get_snapshot"),
  getMetrics: () => invoke<SystemMetrics>("get_metrics"),
  getConfig: () => invoke<AppConfig>("get_config"),
  updateConfig: (config) => invoke<void>("update_config", { config }),
  setPerformanceProfile: (profile) =>
    invoke<void>("set_performance_profile", { profile }),
  setModuleEnabled: (module, enabled) =>
    invoke<void>("set_module_enabled", { module, enabled }),
  pauseAnimations: () => invoke<void>("pause_animations"),
  resumeAnimations: () => invoke<void>("resume_animations"),
  listThemes: () => invoke<ThemeSummary[]>("list_themes"),
  applyTheme: (themeId) => invoke<void>("apply_theme", { themeId }),
  previewTheme: (themeId) => invoke<void>("preview_theme", { themeId }),
  revertPreview: () => invoke<void>("revert_preview"),
  editTheme: (themeId, name, author, description) =>
    invoke<ThemeSummary>("edit_theme", {
      themeId,
      name,
      author,
      description,
    }),
  importTheme: (archivePath) =>
    invoke<ThemeSummary>("import_theme", { archivePath }),
  exportTheme: (themeId, destinationPath) =>
    invoke<void>("export_theme", { themeId, destinationPath }),
  createThemeFromCurrent: (themeId, name, author, description) =>
    invoke<ThemeSummary>("create_theme_from_current", {
      themeId,
      name,
      author,
      description,
    }),
  duplicateTheme: (sourceThemeId, newThemeId, newName) =>
    invoke<ThemeSummary>("duplicate_theme", {
      sourceThemeId,
      newThemeId,
      newName,
    }),
  deleteTheme: (themeId) => invoke<void>("delete_theme", { themeId }),
  restoreWindowsDefaults: () => invoke<void>("restore_windows_defaults"),
  setStartupEnabled: (enabled) =>
    invoke<void>("set_startup_enabled", { enabled }),
  previewSound: (wavPath) => invoke<void>("preview_sound", { wavPath }),
  shutdownCore: () => invoke<void>("shutdown_core"),
};
