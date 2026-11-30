# theme68 Security & Privacy

## Privacy Commitments

- **Zero Telemetry**: `theme68` collects no analytics, crash telemetry, or user behavioral data.
- **Offline by Default**: Core engine, theme management, and desktop modules operate fully offline without accounts or external servers.
- **Opt-In Weather**: The `Weather` widget makes no network calls unless `weather_network_opt_in` is explicitly enabled in Settings.

## Privilege & Isolation Model

- **Standard User Execution**: Both `theme68-core.exe` and `theme68-ui.exe` run unprivileged (no administrator elevation or UAC prompts; HKCU per-user registry scope only).
- **No System File Modification or Process Injection**: `theme68` never modifies `System32`, patches `uxtheme.dll`, replaces `explorer.exe`, or injects DLLs into Explorer or other processes.
- **Authorized Local IPC (`crates/security/src/pipe_acl.rs`, `crates/ipc`)**:
  - Windows Named Pipe `\\.\pipe\theme68-core-<user-sid>` is created with `PIPE_REJECT_REMOTE_CLIENTS`.
  - Security descriptor uses protected SDDL `D:P(A;;GA;;;SY)(A;;GA;;;<USER_SID>)`, granting access solely to LocalSystem and the current user's SID.
  - All frames use 4-byte length prefixes bounded by `MAX_IPC_MESSAGE_BYTES` (`1 MiB`), strict protocol versioning (`IPC_PROTOCOL_VERSION = 1`), and `IpcRequest::validate()`.

## Theme Pack & Asset Hardening

- **Data-Only Packs**: `.theme68` packs contain only declarative `theme.json` manifests and validated media assets (`.png`, `.jpg`, `.jpeg`, `.bmp`, `.webp`, `.cur`, `.ani`, `.ico`, `.wav`). No scripts or executables are permitted or launched.
- **Archive Limits (`ArchiveSecurityLimits`)**:
  - Max 512 entries per archive
  - Max 32 MiB per uncompressed entry
  - Max 128 MiB total uncompressed archive size
  - Compression ratio capped at 100:1 (above 64 KiB) to defeat zip bombs
  - Symlinks rejected unconditionally
- **Path Traversal & Filename Guards (`safe_join_under`, `sanitize_id`)**:
  - Rejects `..`, leading `/`, drive prefixes, UNC paths, NUL bytes, NTFS alternate data streams (`:`), trailing dots/spaces, and Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`).
- **Asset Verification**:
  - Every declared asset is checked against its manifest SHA-256 digest (`verify_sha256`).
  - File headers are verified against expected magic bytes (`\x89PNG`, `\xFF\xD8\xFF`, `RIFF...WAVE`, `CUR`/`ANI` headers), rejecting PE (`MZ`) or ELF headers regardless of file extension.

## Unsafe Rust Boundaries

`unsafe` code is isolated to `crates/windows-integration`, `crates/security` (`pipe_acl`), `crates/ipc` (`pipe_windows`), `crates/tray`, `crates/renderer`, and the Win32 message loop in `apps/core`. Every Win32 handle/descriptor/GDI object is wrapped in RAII `Drop` guards (`SingleInstanceGuard`, `PipeSecurityDescriptor`, `OwnedTrayIcon`, `TrayController`, `LayeredOverlaySurface`, `PdhGpuProbe`).
