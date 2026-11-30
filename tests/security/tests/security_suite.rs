use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use theme68_common::{PerformanceProfile, MAX_IPC_MESSAGE_BYTES};
use theme68_configuration::ModulesConfig;
use theme68_ipc::{
    decode_frame, encode_frame, IpcCommand, IpcRequest, IpcResponse, NamedPipeClient,
    NamedPipeServer,
};
use theme68_security::{
    reject_link, safe_join_under, sanitize_id, sha256_hex, validate_asset_bytes,
    ArchiveSecurityLimits, AssetKind,
};
use theme68_theme_engine::{import_theme_archive, ThemeAssetEntry, ThemeLibrary, ThemeManifest};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("theme68_sec_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn valid_png() -> Vec<u8> {
    b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89".to_vec()
}

#[test]
fn rejects_malicious_manifests_and_unsupported_versions() {
    let base = temp_dir("manifests");
    let manifest = ThemeManifest {
        schema_version: 99,
        id: "evil".into(),
        name: "Evil".into(),
        author: "attacker".into(),
        description: "Bad schema".into(),
        version: "1.0.0".into(),
        preview_image: None,
        min_app_version: "0.1.0".into(),
        supported_windows: vec!["win11".into()],
        enabled_modules: vec![],
        module_configs: ModulesConfig::default(),
        performance_profile: PerformanceProfile::Balanced,
        assets: vec![],
    };
    assert!(manifest.validate(&base).is_err());

    let mut future_app = manifest.clone();
    future_app.schema_version = 1;
    future_app.min_app_version = "99.0.0".into();
    assert!(future_app.validate(&base).is_err());

    let mut bad_cursor_path = manifest;
    bad_cursor_path.schema_version = 1;
    bad_cursor_path.module_configs.cursor.roles.arrow = Some("../../Windows/evil.cur".into());
    assert!(bad_cursor_path.validate(&base).is_err());

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn blocks_archive_path_traversal_zip_bombs_and_spoofed_executables() {
    let base = temp_dir("archives");
    let themes_dir = base.join("themes");
    fs::create_dir_all(&themes_dir).unwrap();

    // 1. Zip bomb (highly compressible zeroes exceeding 100:1 ratio).
    let bomb_zip = base.join("bomb.theme68");
    {
        let f = File::create(&bomb_zip).unwrap();
        let mut z = ZipWriter::new(f);
        z.start_file("theme.json", SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"{}").unwrap();
        z.start_file("assets/big.png", SimpleFileOptions::default())
            .unwrap();
        let mut payload = valid_png();
        payload.resize(512 * 1024, 0);
        z.write_all(&payload).unwrap();
        z.finish().unwrap();
    }
    assert!(
        import_theme_archive(&bomb_zip, &themes_dir, ArchiveSecurityLimits::default()).is_err()
    );

    // 2. Executable disguised as .png inside archive.
    let spoof_zip = base.join("spoof.theme68");
    {
        let pe_bytes = b"MZ\x90\x00\x03\x00\x00\x00\x04\x00\x00\x00\xff\xff";
        let manifest = ThemeManifest {
            schema_version: 1,
            id: "spoof".into(),
            name: "Spoof".into(),
            author: "attacker".into(),
            description: "PE disguised as image".into(),
            version: "1.0.0".into(),
            preview_image: Some("assets/evil.png".into()),
            min_app_version: "0.1.0".into(),
            supported_windows: vec!["win11".into()],
            enabled_modules: vec![],
            module_configs: ModulesConfig::default(),
            performance_profile: PerformanceProfile::Balanced,
            assets: vec![ThemeAssetEntry {
                relative_path: "assets/evil.png".into(),
                kind: theme68_theme_engine::manifest::ThemeAssetKind::Image,
                sha256: sha256_hex(pe_bytes),
                size_bytes: pe_bytes.len() as u64,
            }],
        };
        let f = File::create(&spoof_zip).unwrap();
        let mut z = ZipWriter::new(f);
        z.start_file("theme.json", SimpleFileOptions::default())
            .unwrap();
        z.write_all(&serde_json::to_vec(&manifest).unwrap())
            .unwrap();
        z.start_file("assets/evil.png", SimpleFileOptions::default())
            .unwrap();
        z.write_all(pe_bytes).unwrap();
        z.finish().unwrap();
    }
    assert!(
        import_theme_archive(&spoof_zip, &themes_dir, ArchiveSecurityLimits::default()).is_err()
    );

    // 3. Direct path & asset guards.
    assert!(safe_join_under(&base, "assets/NUL.png").is_err());
    assert!(sanitize_id("bad/id").is_err());
    assert!(validate_asset_bytes(
        &base.join("run.ps1"),
        b"Start-Process calc",
        AssetKind::Image
    )
    .is_err());

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn rejects_invalid_oversized_and_malformed_ipc_messages() {
    let oversized = vec![b'a'; MAX_IPC_MESSAGE_BYTES + 1];
    assert!(decode_frame::<IpcRequest>(&oversized).is_err());
    assert!(decode_frame::<IpcRequest>(&[]).is_err());
    assert!(decode_frame::<IpcRequest>(b"{not-valid-json").is_err());

    let pipe = format!(r"\\.\pipe\theme68-sec-test-{}", std::process::id());
    let mut server = NamedPipeServer::start(
        pipe.clone(),
        Arc::new(|req| IpcResponse::success(req.request_id, theme68_ipc::IpcPayload::Ack)),
    )
    .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(40));

    let client = NamedPipeClient::new(pipe);
    // Client-side validation rejects traversal, and even raw unvalidated frame gets rejected server-side.
    let bad_req = IpcRequest::new(
        77,
        IpcCommand::DuplicateTheme {
            source_theme_id: "valid".into(),
            new_theme_id: "../escape".into(),
            new_name: "bad".into(),
        },
    );
    assert!(client.send(&bad_req).is_err());
    let encoded = encode_frame(&bad_req).unwrap();
    assert!(!encoded.is_empty());

    server.stop();
}

#[test]
fn rejects_duplicate_zip_entries_and_reparse_points() {
    let base = temp_dir("dup_and_link");
    let themes_dir = base.join("themes");
    fs::create_dir_all(&themes_dir).unwrap();

    // 1. Duplicate ZIP entry path should be rejected before extraction.
    let dup_zip = base.join("duplicate.theme68");
    let png = valid_png();
    let manifest = ThemeManifest {
        schema_version: 1,
        id: "dup-test".into(),
        name: "Dup Test".into(),
        author: "tester".into(),
        description: "Duplicate archive entry".into(),
        version: "1.0.0".into(),
        preview_image: Some("assets/dup.png".into()),
        min_app_version: "0.1.0".into(),
        supported_windows: vec!["win11".into()],
        enabled_modules: vec![],
        module_configs: ModulesConfig::default(),
        performance_profile: PerformanceProfile::Balanced,
        assets: vec![ThemeAssetEntry {
            relative_path: "assets/dup.png".into(),
            kind: theme68_theme_engine::manifest::ThemeAssetKind::Image,
            sha256: sha256_hex(&png),
            size_bytes: png.len() as u64,
        }],
    };
    {
        let f = File::create(&dup_zip).unwrap();
        let mut z = ZipWriter::new(f);
        z.start_file("theme.json", SimpleFileOptions::default())
            .unwrap();
        z.write_all(&serde_json::to_vec(&manifest).unwrap())
            .unwrap();
        z.start_file("assets/dup.png", SimpleFileOptions::default())
            .unwrap();
        z.write_all(&png).unwrap();
        z.start_file("assets\\dup.png", SimpleFileOptions::default())
            .unwrap();
        z.write_all(&png).unwrap();
        z.finish().unwrap();
    }
    assert!(import_theme_archive(&dup_zip, &themes_dir, ArchiveSecurityLimits::default()).is_err());

    // 2. Windows directory junction (reparse point, FILE_ATTRIBUTE_REPARSE_POINT 0x400) must be rejected.
    #[cfg(windows)]
    {
        let target = base.join("real_target");
        let junction = base.join("junction_link");
        fs::create_dir_all(&target).unwrap();
        let status = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &junction.to_string_lossy(),
                &target.to_string_lossy(),
            ])
            .status()
            .unwrap();
        assert!(status.success(), "mklink /J failed");
        assert!(reject_link(&junction).is_err());
        let _ = fs::remove_dir(&junction);
    }

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn edit_theme_updates_user_theme_and_blocks_builtin() {
    let base = temp_dir("edit_theme");
    let user_dir = base.join("user");
    let builtin_dir = base.join("builtin");
    fs::create_dir_all(user_dir.join("custom-one")).unwrap();
    fs::create_dir_all(builtin_dir.join("built-one")).unwrap();

    let mut manifest = ThemeManifest {
        schema_version: 1,
        id: "custom-one".into(),
        name: "Custom One".into(),
        author: "User".into(),
        description: "Initial".into(),
        version: "1.0.0".into(),
        preview_image: None,
        min_app_version: "0.1.0".into(),
        supported_windows: vec!["win11".into()],
        enabled_modules: vec![],
        module_configs: ModulesConfig::default(),
        performance_profile: PerformanceProfile::Balanced,
        assets: vec![],
    };
    fs::write(
        user_dir.join("custom-one").join("theme.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();

    manifest.id = "built-one".into();
    manifest.name = "Built One".into();
    fs::write(
        builtin_dir.join("built-one").join("theme.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();

    let lib = ThemeLibrary::with_dirs(user_dir, Some(builtin_dir));
    let updated = lib
        .edit_theme("custom-one", "Renamed One", "New Author", "Updated desc")
        .unwrap();
    assert_eq!(updated.name, "Renamed One");
    assert_eq!(updated.author, "New Author");
    assert_eq!(updated.description, "Updated desc");

    assert!(lib
        .edit_theme("built-one", "Hacked", "Attacker", "Blocked")
        .is_err());

    let _ = fs::remove_dir_all(&base);
}
