pub mod assets;
pub mod hash;
pub mod paths;
#[cfg(windows)]
pub mod pipe_acl;

pub use assets::{read_bounded, validate_asset_bytes, validate_asset_extension, AssetKind};
pub use hash::{sha256_hex, verify_sha256};
pub use paths::{reject_link, safe_join_under, sanitize_id, ArchiveSecurityLimits};
#[cfg(windows)]
pub use pipe_acl::{current_user_sid_string, PipeSecurityDescriptor};
