# `.theme68` Theme Pack Format Specification

A `.theme68` file is a standard deflated ZIP archive containing a validated `theme.json` manifest at the root and declarative media assets under relative subdirectories (typically `assets/`).

## Manifest Fields (`theme.json`)

```json
{
  "schema_version": 1,
  "id": "nord-midnight",
  "name": "Nord Midnight",
  "author": "theme68",
  "description": "Arctic slate dark desktop with subtle cyan horizon accent.",
  "version": "1.0.0",
  "preview_image": "assets/wallpaper.png",
  "min_app_version": "0.1.0",
  "supported_windows": ["win10", "win11"],
  "enabled_modules": ["wallpaper", "appearance", "taskbar", "sounds"],
  "module_configs": {
    "wallpaper": { "enabled": true, "mode": "static", "static_path": "assets/wallpaper.png", "fit": "fill" },
    "taskbar": { "enabled": true, "enable_transparency": true, "color_prevalence": false },
    "appearance": { "enabled": true, "apps_light_theme": false, "system_light_theme": false, "accent_color_hex": "#88C0D0" },
    "sounds": { "enabled": true, "pack_name": "nord-midnight", "events": [{ "event_name": "SystemNotification", "wav_path": "assets/notify.wav" }] }
  },
  "performance_profile": "balanced",
  "assets": [
    {
      "relative_path": "assets/wallpaper.png",
      "kind": "image",
      "sha256": "<64-char lowercase hex>",
      "size_bytes": 56012
    }
  ]
}
```

## Security & Migration Rules

1. **Data-Only**: No executables, batch files, PowerShell scripts, DLLs, or symlinks may appear anywhere in the archive.
2. **Relative Paths Only**: All paths must resolve cleanly under the theme directory without `..`, drive letters, UNC paths, NUL bytes, `:`, or Windows reserved names.
3. **Permitted Asset Kinds**:
   - `image`: `.png`, `.jpg`, `.jpeg`, `.bmp`, `.webp`
   - `cursor`: `.cur`, `.ani`, `.ico`
   - `sound`: `.wav`
4. **Integrity**: Every entry in `assets` is verified with SHA-256 and magic-byte header validation during import.
5. **Version Migration**: Legacy `schema_version: 0` manifests (`theme_id` / `theme_name`) are automatically migrated to `schema_version: 1` upon load/import (`crates/theme-engine/src/manifest.rs`).
