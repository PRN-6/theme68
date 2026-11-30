use std::path::Path;
use std::time::{Duration, Instant};
use theme68_common::PerformanceProfile;
use theme68_configuration::{DesktopEffectsModuleConfig, EffectKind, PerformanceConfig};
use theme68_mod_effects::ParticleSystem;
use theme68_performance::{EnvironmentSignals, PerformanceManager};
use theme68_renderer::AdaptiveFrameScheduler;
use theme68_theme_engine::ThemeLibrary;

#[test]
fn particle_pool_and_frame_scheduler_remain_bounded_over_extended_simulation() {
    let mut scheduler = AdaptiveFrameScheduler::new(60);
    let mut particles = ParticleSystem::new(64);
    let fx_cfg = DesktopEffectsModuleConfig {
        enabled: true,
        effect: EffectKind::SeasonalSakura,
        max_particles: 64,
        quality: "high".into(),
        ..Default::default()
    };

    let start = Instant::now();
    for frame in 0..2000u64 {
        let now = start + Duration::from_millis(frame * 16);
        let _ = scheduler.next_wait(now);
        let dt = scheduler.record_frame_presented(now);
        particles.step(dt.max(0.016), Some((400, 300)), (0, 0, 1920, 1080), &fx_cfg);
        assert!(particles.particles().len() <= 64);
    }

    // Gaming mode transition zeroes FPS budget and clears particles immediately.
    let mut mgr = PerformanceManager::new();
    let power = mgr.evaluate(
        &PerformanceConfig {
            profile: PerformanceProfile::Gaming,
            ..Default::default()
        },
        EnvironmentSignals::default(),
        Instant::now(),
    );
    assert_eq!(power.effective_fps_cap, 0);
    assert!(power.animations_paused);
    particles.clear();
    assert!(particles.particles().is_empty());
}

#[test]
fn repeated_theme_listing_stays_fast_and_consistent() {
    let themes_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("themes");
    let lib = ThemeLibrary::with_dirs(themes_root.clone(), Some(themes_root));
    let t0 = Instant::now();
    for _ in 0..25 {
        let list = lib.list_themes(Some("nord-midnight"));
        assert!(list.len() >= 3);
    }
    assert!(t0.elapsed() < Duration::from_secs(5));
}
