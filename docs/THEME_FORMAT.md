# `.theme68` Theme Pack Format Specification

A `.theme68` file is a standard deflated ZIP archive containing a root `theme.json` manifest (`CURRENT_THEME_SCHEMA_VERSION = 1`) and declarative media assets under relative paths (typically `assets/`).

## Manifest Structure (`theme.json`)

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

## Validation, Security & Lifecycle Rules

1. **Data-Only Content**: No `.exe`, `.dll`, `.ps1`, `.bat`, `.cmd`, `.vbs`, `.js`, symlinks, or NTFS reparse points/junctions (`FILE_ATTRIBUTE_REPARSE_POINT`) are permitted anywhere inside a theme folder or ZIP archive.
2. **Safe Relative Paths**: Every `relative_path`, `preview_image`, cursor role path, wallpaper path, companion sprite path, and WAV path must resolve inside the theme pack root without `..`, drive letters, UNC prefixes, `:`, trailing spaces/dots, or Windows reserved filenames (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`).
3. **Allowed Asset Kinds & Magic Bytes**:
   - `image`: `.png`, `.jpg`, `.jpeg`, `.bmp`, `.webp`
   - `cursor`: `.cur`, `.ani`, `.ico`
   - `sound`: `.wav` (`RIFF....WAVE`)
4. **Archive Integrity**: `import_theme_archive` verifies declared SHA-256 digests, blocks zip bombs (`<= 100:1` ratio above 64 KiB, `<= 512` entries, `<= 32 MiB` per entry, `<= 128 MiB` total), and rejects duplicate/aliased ZIP entries via exclusive creation (`File::create_new`).
5. **Migration & Editing**:
   - Legacy `schema_version: 0` manifests (`theme_id` / `theme_name`) migrate automatically to `schema_version: 1` (`crates/theme-engine/src/manifest.rs`).
   - Built-in packs (`assets/themes/`) are read-only; `DuplicateTheme` clones a built-in pack into the user theme directory where `EditTheme` (`ThemeLibrary::edit_theme`) updates metadata (`name`, `author`, `description`) atomically.
6. **Non-Destructive Preview**: `PreviewTheme` captures the current `AppConfig` and `WindowsChangeJournal` without overwriting `config.toml`; `RevertPreview` restores them cleanly if discarded, and `ApplyTheme` commits changes (or rolls back newly touched OS entries via `WindowsChangeJournal::rollback_added_since` on failure).
