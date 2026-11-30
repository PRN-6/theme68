# theme68 Security Audit

Date: **2026-11-30**

## 1. Threat Surface & Mitigations Verified

### Named Pipe IPC (`crates/security/src/pipe_acl.rs`, `crates/ipc/`)
- **Per-User Isolation**: Pipe name `\\.\pipe\theme68-core-<user-sid>` with `PIPE_REJECT_REMOTE_CLIENTS` and protected SDDL `D:P(A;;GA;;;SY)(A;;GA;;;<USER_SID>)`.
- **Aligned Token Query**: `current_user_sid_string` uses a 64-byte pointer-aligned buffer for `GetTokenInformation(TokenUser)`.
- **Squatting Defense**: `NamedPipeServer` uses `FILE_FLAG_FIRST_PIPE_INSTANCE` when binding the initial pipe instance and verifies startup via a synchronous bind channel.
- **Worker Bounding**: `pipe_windows.rs` caps concurrent IPC worker threads (`MAX_CONCURRENT_IPC_WORKERS = 16`) with an RAII drop guard, preventing thread-exhaustion DoS on burst local connections.
- **Strict Protocol Validation**: Length-prefixed JSON frames capped at `MAX_IPC_MESSAGE_BYTES` (1 MiB), `IPC_PROTOCOL_VERSION = 1`, and `IpcRequest::validate()` validating theme IDs, non-empty names/authors, bounded strings, and non-NaN floats.

### Theme Pack Archive & Filesystem Security (`crates/security/`, `crates/theme-engine/`)
- **Data-Only Model**: `.theme68` ZIP archives only allow declarative `theme.json` and validated `.png`, `.jpg`, `.jpeg`, `.bmp`, `.webp`, `.cur`, `.ani`, and `.wav` assets; executables, DLLs, and scripts are forbidden.
- **Zip-Bomb & Resource Limits (`ArchiveSecurityLimits`)**: Max 512 entries, max 32 MiB per uncompressed entry, max 128 MiB total uncompressed size, bounded `take(max_read)` extraction, and 100:1 compression ratio ceiling above 64 KiB.
- **Path & Reparse-Point Defense**:
  - `safe_join_under` & `sanitize_id` reject `..`, root/drive/UNC prefixes, `:`, NUL, trailing dots/spaces, and Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`).
  - `reject_link` rejects symlinks and Windows `FILE_ATTRIBUTE_REPARSE_POINT` (`0x400`) junctions; verified directly in `tests/security/tests/security_suite.rs` with `mklink /J`.
  - `import_theme_archive` uses `File::create_new` to block duplicate entry / case-folding / slash-backslash Windows path aliases and preserves `.previous-<id>` backups across theme replacement.
  - `export_theme_archive` hashes & streams entries without holding all archive payloads simultaneously in memory and blocks exporting directly into the source theme folder.
- **Asset Verification**: Every archive asset is matched against its declared SHA-256 hash and magic-byte header signatures (blocking spoofed PE `MZ` executables disguised as `.png`).
- **Pre-Decode Graphics Budget (`crates/renderer/src/wic.rs`)**: `decode_with_budget` validates `texture_layout(w, h, budget)` from WIC image dimensions prior to allocating RGBA/BGRA buffers.

### UI & Tauri Surface (`apps/dashboard/src-tauri/`)
- Built with `theme68-ui/custom-protocol` CSP restricting `connect-src 'self' ipc: http://ipc.localhost;`, blocking remote origins.
- Offline by default; optional Weather lookups require explicit `general.weather_network_opt_in = true`, and zero telemetry or accounts exist.

### Privilege & OS Integrity
- Runs strictly under standard current-user privileges (`HKCU\Software\...` only); zero UAC prompts, zero `System32` modifications, zero DLL injection into Explorer.
- `WindowsChangeJournal` stores pre-theme68 baselines and `expected_*` markers so external user edits are never overwritten during `restore_all`, while `rollback_added_since` cleans up partial failed theme switches and saves `.before-restore.json` before clearing.
