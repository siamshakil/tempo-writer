//! How scrolling and the cursor move. Can be changed in the Motion window.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Motion {
    /// Lines per step of the mouse wheel.
    pub lines: f32,
    /// Duration of a scroll movement in milliseconds.
    pub scroll_ms: f32,
    /// Part of that time spent speeding up, in percent.
    pub start: f32,
    /// Part of that time spent slowing down, in percent.
    pub stop: f32,
    /// How long the cursor takes to a new place, in milliseconds. 0 is at once.
    pub cursor_ms: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            lines: 3.0,
            scroll_ms: 350.0,
            start: 40.0,
            stop: 45.0,
            cursor_ms: 150.0,
        }
    }
}

impl Motion {
    pub const LINES: std::ops::RangeInclusive<f32> = 1.0..=10.0;
    pub const SCROLL_MS: std::ops::RangeInclusive<f32> = 50.0..=1000.0;
    pub const PERCENT: std::ops::RangeInclusive<f32> = 5.0..=95.0;
    pub const CURSOR_MS: std::ops::RangeInclusive<f32> = 0.0..=500.0;

    pub fn load(text: &str) -> Self {
        let motion: Self = serde_json::from_str(text).unwrap_or_default();
        let limit = |v: f32, r: std::ops::RangeInclusive<f32>| v.clamp(*r.start(), *r.end());
        Self {
            lines: limit(motion.lines, Self::LINES),
            scroll_ms: limit(motion.scroll_ms, Self::SCROLL_MS),
            start: limit(motion.start, Self::PERCENT),
            stop: limit(motion.stop, Self::PERCENT),
            cursor_ms: limit(motion.cursor_ms, Self::CURSOR_MS),
        }
    }

    pub fn save(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Speeding up and slowing down as parts of the time. If they need more than all of it,
    /// both get shorter.
    fn ramps(&self) -> (f64, f64) {
        let (start, stop) = (f64::from(self.start) / 100.0, f64::from(self.stop) / 100.0);
        let scale = (start + stop).max(1.0);
        (start / scale, stop / scale)
    }

    /// Speed after a part of the time, from 0 to 1.
    pub fn speed(&self, time: f64) -> f64 {
        let (start, stop) = self.ramps();
        let smooth = |x: f64| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        smooth(time / start).min(smooth((1.0 - time) / stop))
    }

    /// Part of the distance covered after a part of the time.
    pub fn progress(&self, time: f64) -> f64 {
        /// Distance while speeding up: the integral of the speed.
        fn area(x: f64) -> f64 {
            x.powi(3) - x.powi(4) / 2.0
        }
        let time = time.clamp(0.0, 1.0);
        let (start, stop) = self.ramps();
        let fall = 1.0 - stop;
        let speeding_up = start * area((time / start).min(1.0));
        let steady = (time.min(fall) - start).max(0.0);
        let x = ((time - fall) / stop).clamp(0.0, 1.0);
        // The same shape backwards.
        let slowing_down = stop * (0.5 - area(1.0 - x));
        let total = start / 2.0 + (fall - start) + stop / 2.0;
        (speeding_up + steady + slowing_down) / total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(start: f32, stop: f32) -> Motion {
        Motion {
            start,
            stop,
            ..Default::default()
        }
    }

    #[test]
    fn progress_matches_the_speed_for_all_settings() {
        for start in [5.0, 40.0, 95.0] {
            for stop in [5.0, 45.0, 95.0] {
                let motion = with(start, stop);
                assert!(motion.progress(0.0).abs() < 1e-9);
                assert!((motion.progress(1.0) - 1.0).abs() < 1e-9);
                let sum: f64 = (0..1000)
                    .map(|i| motion.speed((f64::from(i) + 0.5) / 1000.0) / 1000.0)
                    .sum();
                let mut covered = 0.0;
                for i in 0..1000 {
                    covered += motion.speed((f64::from(i) + 0.5) / 1000.0) / 1000.0 / sum;
                    let expected = motion.progress(f64::from(i + 1) / 1000.0);
                    assert!((covered - expected).abs() < 1e-3, "{start} {stop} {i}");
                }
            }
        }
    }

    #[test]
    fn a_softer_stop_is_slower_near_the_end() {
        assert!(with(40.0, 60.0).speed(0.85) < 0.5 * with(40.0, 10.0).speed(0.85));
    }

    #[test]
    fn settings_survive_and_bad_ones_are_repaired() {
        let motion = with(20.0, 70.0);
        assert_eq!(Motion::load(&motion.save()), motion);
        assert_eq!(Motion::load("nonsense"), Motion::default());
        // From another version, or edited by hand.
        let odd = Motion::load(r#"{"stop": 900, "lines": -3, "new": 1}"#);
        assert_eq!((odd.stop, odd.lines), (95.0, 1.0));
        assert_eq!(odd.scroll_ms, Motion::default().scroll_ms);
    }
}
