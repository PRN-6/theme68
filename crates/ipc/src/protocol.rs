use serde::{Deserialize, Serialize};
use theme68_common::{
    EngineStateSnapshot, ModuleId, PerformanceProfile, Result, SystemMetrics, Theme68Error,
    ThemeSummary, IPC_PROTOCOL_VERSION, MAX_IPC_MESSAGE_BYTES,
};
use theme68_configuration::AppConfig;
use theme68_security::sanitize_id;

/// Framed IPC request envelope sent from dashboard/CLI to `theme68-core.exe`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcRequest {
    pub protocol_version: u32,
    pub request_id: u64,
    pub command: IpcCommand,
}

impl IpcRequest {
    pub fn new(request_id: u64, command: IpcCommand) -> Self {
        Self {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id,
            command,
        }
    }

    /// Validates protocol version, identifier formats, and payload invariants.
    pub fn validate(&self) -> Result<()> {
        if self.protocol_version != IPC_PROTOCOL_VERSION {
            return Err(Theme68Error::Ipc(format!(
                "unsupported IPC protocol version {} (expected {})",
                self.protocol_version, IPC_PROTOCOL_VERSION
            )));
        }
        match &self.command {
            IpcCommand::ApplyTheme { theme_id }
            | IpcCommand::PreviewTheme { theme_id }
            | IpcCommand::DeleteTheme { theme_id } => {
                sanitize_id(theme_id)?;
            }
            IpcCommand::EditTheme {
                theme_id,
                name,
                author,
                description,
            } => {
                sanitize_id(theme_id)?;
                if name.trim().is_empty() || name.len() > 80 {
                    return Err(Theme68Error::Validation(
                        "theme name must be 1..=80 characters".to_string(),
                    ));
                }
                if author.trim().is_empty() || author.len() > 80 {
                    return Err(Theme68Error::Validation(
                        "theme author must be 1..=80 characters".to_string(),
                    ));
                }
                if description.len() > 512 {
                    return Err(Theme68Error::Validation(
                        "theme description exceeds 512 characters".to_string(),
                    ));
                }
            }
            IpcCommand::DuplicateTheme {
                source_theme_id,
                new_theme_id,
                new_name,
            } => {
                sanitize_id(source_theme_id)?;
                sanitize_id(new_theme_id)?;
                if new_name.trim().is_empty() || new_name.len() > 80 {
                    return Err(Theme68Error::Validation(
                        "new theme name must be 1..=80 characters".to_string(),
                    ));
                }
            }
            IpcCommand::ImportTheme { archive_path }
            | IpcCommand::PreviewSound {
                wav_path: archive_path,
            } => {
                if archive_path.trim().is_empty() || archive_path.len() > 512 {
                    return Err(Theme68Error::Validation("invalid file path".to_string()));
                }
            }
            IpcCommand::ExportTheme {
                theme_id,
                destination_path,
            } => {
                sanitize_id(theme_id)?;
                if destination_path.trim().is_empty() || destination_path.len() > 512 {
                    return Err(Theme68Error::Validation(
                        "invalid export destination path".to_string(),
                    ));
                }
            }
            IpcCommand::CreateThemeFromCurrent { theme_id, name, .. } => {
                sanitize_id(theme_id)?;
                if name.trim().is_empty() || name.len() > 80 {
                    return Err(Theme68Error::Validation(
                        "theme name must be 1..=80 characters".to_string(),
                    ));
                }
            }
            IpcCommand::RegisterDashboardPid { pid } if *pid == 0 => {
                return Err(Theme68Error::Validation("PID cannot be 0".to_string()));
            }
            _ => {}
        }
        Ok(())
    }
}

/// Supported commands accepted by `theme68-core.exe`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IpcCommand {
    Ping,
    GetSnapshot,
    GetMetrics,
    GetConfig,
    UpdateConfig {
        config: Box<AppConfig>,
    },
    SetPerformanceProfile {
        profile: PerformanceProfile,
    },
    SetModuleEnabled {
        module: ModuleId,
        enabled: bool,
    },
    PauseAnimations,
    ResumeAnimations,
    ListThemes,
    ApplyTheme {
        theme_id: String,
    },
    PreviewTheme {
        theme_id: String,
    },
    RevertPreview,
    EditTheme {
        theme_id: String,
        name: String,
        author: String,
        description: String,
    },
    ImportTheme {
        archive_path: String,
    },
    ExportTheme {
        theme_id: String,
        destination_path: String,
    },
    CreateThemeFromCurrent {
        theme_id: String,
        name: String,
        author: String,
        description: String,
    },
    DuplicateTheme {
        source_theme_id: String,
        new_theme_id: String,
        new_name: String,
    },
    DeleteTheme {
        theme_id: String,
    },
    RestoreWindowsDefaults,
    SetStartupEnabled {
        enabled: bool,
    },
    PreviewSound {
        wav_path: String,
    },
    RegisterDashboardPid {
        pid: u32,
    },
    UnregisterDashboardPid {
        pid: u32,
    },
    OpenDashboard {
        route: Option<String>,
    },
    ShutdownCore,
}

/// Framed IPC response returned by `theme68-core.exe`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcResponse {
    pub protocol_version: u32,
    pub request_id: u64,
    pub ok: bool,
    pub error: Option<String>,
    pub payload: Option<IpcPayload>,
}

impl IpcResponse {
    pub fn success(request_id: u64, payload: IpcPayload) -> Self {
        Self {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id,
            ok: true,
            error: None,
            payload: Some(payload),
        }
    }

    pub fn err(request_id: u64, message: impl Into<String>) -> Self {
        Self {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id,
            ok: false,
            error: Some(message.into()),
            payload: None,
        }
    }
}

/// Typed response payloads for IPC queries and mutations.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IpcPayload {
    Pong { core_pid: u32, core_version: String },
    Ack,
    Snapshot { snapshot: Box<EngineStateSnapshot> },
    Metrics { metrics: SystemMetrics },
    Config { config: Box<AppConfig> },
    Themes { themes: Vec<ThemeSummary> },
    ThemeSummary { theme: ThemeSummary },
}

/// Encodes a message with a 4-byte little-endian length prefix bounded by [`MAX_IPC_MESSAGE_BYTES`].
pub fn encode_frame<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    let json = serde_json::to_vec(value)?;
    if json.is_empty() || json.len() > MAX_IPC_MESSAGE_BYTES {
        return Err(Theme68Error::Ipc(format!(
            "encoded IPC frame length {} out of bounds",
            json.len()
        )));
    }
    let len = json.len() as u32;
    let mut frame = Vec::with_capacity(4 + json.len());
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(&json);
    Ok(frame)
}

/// Validates and decodes an IPC frame header + JSON body.
pub fn decode_frame<T: for<'de> Deserialize<'de>>(frame_body: &[u8]) -> Result<T> {
    if frame_body.is_empty() || frame_body.len() > MAX_IPC_MESSAGE_BYTES {
        return Err(Theme68Error::Ipc(format!(
            "IPC frame length {} exceeds limit",
            frame_body.len()
        )));
    }
    serde_json::from_slice(frame_body)
        .map_err(|e| Theme68Error::Ipc(format!("invalid IPC JSON payload: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_roundtrips_frames() {
        let req = IpcRequest::new(7, IpcCommand::Ping);
        req.validate().unwrap();
        let bytes = encode_frame(&req).unwrap();
        let len = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        assert_eq!(len, bytes.len() - 4);
        let decoded: IpcRequest = decode_frame(&bytes[4..]).unwrap();
        assert_eq!(decoded.request_id, 7);
    }

    #[test]
    fn rejects_invalid_version_and_traversal_theme_id() {
        let mut bad_ver = IpcRequest::new(1, IpcCommand::Ping);
        bad_ver.protocol_version = 99;
        assert!(bad_ver.validate().is_err());

        let bad_id = IpcRequest::new(
            2,
            IpcCommand::ApplyTheme {
                theme_id: "../escape".to_string(),
            },
        );
        assert!(bad_id.validate().is_err());
    }
}
