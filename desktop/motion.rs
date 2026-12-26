//! Time based, interruptible transitions. No background frame clock.
use std::time::{Duration, Instant};

#[derive(Copy, Clone)]
pub struct Tween {
    from: f32,
    to: f32,
    start: Instant,
    length: Duration,
}

impl Tween {
    pub fn at(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: Instant::now(),
            length: Duration::ZERO,
        }
    }
    pub fn enter(ms: u64, reduced: bool) -> Self {
        let mut t = Self::at(0.);
        t.retarget(1., ms, reduced);
        t
    }
    pub fn retarget(&mut self, to: f32, ms: u64, reduced: bool) {
        if !reduced && self.to == to {
            return;
        }
        let now = Instant::now();
        self.from = self.sample(now);
        self.to = to;
        self.start = now;
        self.length = Duration::from_millis(if reduced || self.from == to { 0 } else { ms });
    }
    pub fn sample(self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed >= self.length {
            return self.to;
        }
        let t = elapsed.as_secs_f32() / self.length.as_secs_f32();
        let ease = 1.0 - (1.0 - t).powi(3);
        self.from + (self.to - self.from) * ease
    }
    pub fn active(self, now: Instant) -> bool {
        now.saturating_duration_since(self.start) < self.length
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_across_cadences() {
        let t = Tween::enter(240, false);
        for ms in [0, 7, 8, 16, 20, 32, 96, 200, 230, 240, 290] {
            let at = t.start + Duration::from_millis(ms);
            assert!((0.0..=1.0).contains(&t.sample(at)));
            assert!(t.sample(at) <= t.sample(at + Duration::from_millis(1)));
            assert_eq!(t.active(at), ms < 240);
        }
    }
    #[test]
    fn reverses_in_place_and_respects_reduced_motion() {
        let mut t = Tween::enter(250, false);
        t.start -= Duration::from_millis(65);
        let sample = t.sample(Instant::now());
        t.retarget(0., 160, false);
        assert!((t.from - sample).abs() < 0.01);
        t.retarget(1., 200, true);
        assert_eq!(t.sample(Instant::now()), 1.);
        assert!(!t.active(Instant::now()));
    }
}
