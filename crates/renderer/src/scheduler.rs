use std::time::{Duration, Instant};

/// Adaptive frame scheduler that halts completely (`next_wait_ms() == None`) when paused
/// or when no active animated layers request periodic ticks.
#[derive(Debug)]
pub struct AdaptiveFrameScheduler {
    paused: bool,
    target_fps: u32,
    dirty: bool,
    last_frame_at: Instant,
    skipped_frames: u64,
}

impl AdaptiveFrameScheduler {
    pub fn new(target_fps: u32) -> Self {
        Self {
            paused: false,
            target_fps,
            dirty: true,
            last_frame_at: Instant::now() - Duration::from_secs(1),
            skipped_frames: 0,
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        if self.paused && !paused {
            self.dirty = true;
        }
        self.paused = paused;
    }

    pub fn set_target_fps(&mut self, fps: u32) {
        self.target_fps = fps;
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn target_fps(&self) -> u32 {
        if self.paused {
            0
        } else {
            self.target_fps
        }
    }

    pub fn skipped_frames(&self) -> u64 {
        self.skipped_frames
    }

    /// Returns `Some(Duration::ZERO)` if a frame should be rendered now,
    /// `Some(wait)` for the next scheduled frame, or `None` when idle/paused (blocking wait).
    pub fn next_wait(&self, now: Instant) -> Option<Duration> {
        if self.paused {
            return None;
        }
        if self.dirty {
            return Some(Duration::ZERO);
        }
        if self.target_fps == 0 {
            return None;
        }
        let interval = Duration::from_secs_f64(1.0 / f64::from(self.target_fps.max(1)));
        let next_due = self.last_frame_at + interval;
        Some(next_due.saturating_duration_since(now))
    }

    /// Records completion of a rendered frame and counts skipped frames if behind budget.
    pub fn record_frame_presented(&mut self, now: Instant) -> f32 {
        let dt = now
            .saturating_duration_since(self.last_frame_at)
            .as_secs_f32()
            .clamp(0.0, 0.25);

        if self.target_fps > 0 {
            let interval_secs = 1.0 / (self.target_fps as f32);
            if dt > interval_secs * 1.75 {
                let missed = ((dt / interval_secs) as u64).saturating_sub(1);
                self.skipped_frames = self.skipped_frames.saturating_add(missed);
            }
        }

        self.last_frame_at = now;
        self.dirty = false;
        dt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_state_updates_respect_frame_budget() {
        let mut scheduler = AdaptiveFrameScheduler::new(30);
        let start = Instant::now();
        let mut frames = 0;
        for ms in 0..1000 {
            let now = start + Duration::from_millis(ms);
            scheduler.set_paused(false);
            scheduler.set_target_fps(30);
            if scheduler.next_wait(now) == Some(Duration::ZERO) {
                scheduler.record_frame_presented(now);
                frames += 1;
            }
        }
        assert_eq!(frames, 30);
    }

    #[test]
    fn stops_completely_when_paused_or_zero_fps() {
        let mut sched = AdaptiveFrameScheduler::new(0);
        let t0 = Instant::now();
        // Initial dirty frame renders once, then scheduler returns None (infinite block).
        assert_eq!(sched.next_wait(t0), Some(Duration::ZERO));
        sched.record_frame_presented(t0);
        assert_eq!(sched.next_wait(t0), None);

        sched.set_target_fps(30);
        assert!(sched.next_wait(t0).is_some());
        sched.set_paused(true);
        assert_eq!(sched.next_wait(t0), None);
    }
}
