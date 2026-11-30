#[cfg(windows)]
mod windows_core_tests {
    use std::path::PathBuf;
    use std::process::Command;
    use std::thread;
    use std::time::{Duration, Instant};
    use theme68_ipc::{IpcCommand, IpcPayload, IpcRequest, NamedPipeClient};

    fn sibling_binary_path(name: &str) -> PathBuf {
        let mut dir = std::env::current_exe().unwrap();
        dir.pop(); // test binary
        if dir.ends_with("deps") {
            dir.pop();
        }
        dir.join(name)
    }

    #[test]
    fn core_single_instance_ipc_snapshot_and_graceful_shutdown() {
        let core_exe = sibling_binary_path("theme68-core.exe");
        let ui_exe = sibling_binary_path("theme68-ui.exe");
        if !core_exe.exists() {
            panic!(
                "theme68-core.exe must be built before running integration test: {}",
                core_exe.display()
            );
        }

        let mut primary = Command::new(&core_exe)
            .spawn()
            .expect("failed to launch theme68-core.exe");

        let client = NamedPipeClient::default_for_current_user().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let pong = loop {
            if let Ok(resp) = client.send(&IpcRequest::new(1, IpcCommand::Ping)) {
                break resp;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for theme68-core IPC pipe"
            );
            thread::sleep(Duration::from_millis(40));
        };

        assert!(pong.ok);
        match pong.payload.unwrap() {
            IpcPayload::Pong { core_pid, .. } => assert_eq!(core_pid, primary.id()),
            other => panic!("unexpected ping payload: {other:?}"),
        }

        // Launch duplicate instance: must exit cleanly due to single-instance mutex.
        let duplicate = Command::new(&core_exe)
            .output()
            .expect("failed to spawn duplicate instance check");
        assert!(duplicate.status.success());

        // Verify GetSnapshot returns real system metrics and OS capabilities.
        let snap_resp = client
            .send(&IpcRequest::new(2, IpcCommand::GetSnapshot))
            .unwrap();
        assert!(snap_resp.ok);
        match snap_resp.payload.unwrap() {
            IpcPayload::Snapshot { snapshot } => {
                assert_eq!(snapshot.core_pid, primary.id());
                assert!(snapshot.metrics.ram_total_bytes > 0);
                assert!(snapshot.metrics.core_working_set_bytes > 0);
                assert!(snapshot.capabilities.os_build > 0);
            }
            other => panic!("unexpected snapshot payload: {other:?}"),
        }

        // Launch separate Tauri dashboard process and verify it terminates while core survives.
        if ui_exe.exists() {
            let mut ui = Command::new(&ui_exe)
                .args(["--smoke-exit-ms", "800"])
                .spawn()
                .expect("failed to launch theme68-ui.exe");

            let ui_deadline = Instant::now() + Duration::from_secs(12);
            loop {
                if let Some(status) = ui.try_wait().unwrap() {
                    assert!(
                        status.success(),
                        "theme68-ui.exe exited with non-zero status: {status}"
                    );
                    break;
                }
                assert!(
                    Instant::now() < ui_deadline,
                    "theme68-ui.exe did not terminate after smoke timeout"
                );
                thread::sleep(Duration::from_millis(50));
            }

            let after_ui_close = client
                .send(&IpcRequest::new(3, IpcCommand::GetSnapshot))
                .expect("core did not survive dashboard termination");
            assert!(after_ui_close.ok);
            match after_ui_close.payload.unwrap() {
                IpcPayload::Snapshot { snapshot } => {
                    assert_eq!(snapshot.core_pid, primary.id());
                    assert!(!snapshot.dashboard_running);
                }
                other => panic!("unexpected snapshot payload: {other:?}"),
            }
        }

        // Verify built-in sample themes are discovered by theme68-core.
        let list_resp = client
            .send(&IpcRequest::new(4, IpcCommand::ListThemes))
            .unwrap();
        assert!(list_resp.ok);
        match list_resp.payload.unwrap() {
            IpcPayload::Themes { themes } => {
                let ids: Vec<&str> = themes.iter().map(|t| t.id.as_str()).collect();
                assert!(ids.contains(&"nord-midnight"));
                assert!(ids.contains(&"solar-daylight"));
                assert!(ids.contains(&"cyber-slate"));
            }
            other => panic!("unexpected themes payload: {other:?}"),
        }

        // Verify duplicate + export + delete theme lifecycle over IPC without mutating user desktop.
        let dup_id = format!("test-dup-{}", std::process::id());
        let dup_resp = client
            .send(&IpcRequest::new(
                5,
                IpcCommand::DuplicateTheme {
                    source_theme_id: "solar-daylight".to_string(),
                    new_theme_id: dup_id.clone(),
                    new_name: "Test Duplicate".to_string(),
                },
            ))
            .unwrap();
        assert!(dup_resp.ok, "duplicate failed: {:?}", dup_resp.error);

        let export_file = std::env::temp_dir().join(format!("{dup_id}.theme68"));
        let export_resp = client
            .send(&IpcRequest::new(
                6,
                IpcCommand::ExportTheme {
                    theme_id: dup_id.clone(),
                    destination_path: export_file.to_string_lossy().to_string(),
                },
            ))
            .unwrap();
        assert!(export_resp.ok, "export failed: {:?}", export_resp.error);
        assert!(export_file.exists());

        let del_resp = client
            .send(&IpcRequest::new(
                7,
                IpcCommand::DeleteTheme {
                    theme_id: dup_id.clone(),
                },
            ))
            .unwrap();
        assert!(del_resp.ok);

        let import_resp = client
            .send(&IpcRequest::new(
                8,
                IpcCommand::ImportTheme {
                    archive_path: export_file.to_string_lossy().to_string(),
                },
            ))
            .unwrap();
        assert!(import_resp.ok, "re-import failed: {:?}", import_resp.error);
        let _ = client.send(&IpcRequest::new(
            9,
            IpcCommand::DeleteTheme { theme_id: dup_id },
        ));
        let _ = std::fs::remove_file(&export_file);

        // Verify pause/resume & performance profile switching over IPC.
        let pause_resp = client
            .send(&IpcRequest::new(10, IpcCommand::PauseAnimations))
            .unwrap();
        assert!(pause_resp.ok);
        let paused_snap = client
            .send(&IpcRequest::new(11, IpcCommand::GetSnapshot))
            .unwrap();
        match paused_snap.payload.unwrap() {
            IpcPayload::Snapshot { snapshot } => assert!(snapshot.animations_paused),
            other => panic!("unexpected payload: {other:?}"),
        }
        let _ = client.send(&IpcRequest::new(12, IpcCommand::ResumeAnimations));

        // Request graceful shutdown via IPC.
        let shutdown_resp = client
            .send(&IpcRequest::new(13, IpcCommand::ShutdownCore))
            .unwrap();
        assert!(shutdown_resp.ok);

        let wait_deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = primary.try_wait().unwrap() {
                assert!(
                    status.success(),
                    "core exited with non-zero status: {status}"
                );
                break;
            }
            assert!(
                Instant::now() < wait_deadline,
                "theme68-core.exe did not exit after ShutdownCore"
            );
            thread::sleep(Duration::from_millis(40));
        }
    }
}
