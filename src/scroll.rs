//! Turns the steps of a mouse wheel into a soft movement.

use crate::motion::Motion;

/// All steps still in progress. Steps that overlap add up, so fast scrolling is fast.
#[derive(Default)]
pub struct Glide {
    steps: Vec<Step>,
}

struct Step {
    start: f64,
    distance: f32,
    /// How much of the distance has been used.
    done: f32,
    motion: Motion,
}

impl Glide {
    pub fn add(&mut self, distance: f32, now: f64, motion: Motion) {
        // Turning the wheel back should work at once.
        self.steps.retain(|s| s.distance * distance > 0.0);
        self.steps.push(Step {
            start: now,
            distance,
            done: 0.0,
            motion,
        });
    }

    /// How far to move since the last call.
    pub fn advance(&mut self, now: f64) -> f32 {
        let mut moved = 0.0;
        self.steps.retain_mut(|step| {
            let time = (now - step.start) * 1000.0 / f64::from(step.motion.scroll_ms);
            let done = step.distance * step.motion.progress(time) as f32;
            moved += done - step.done;
            step.done = done;
            time < 1.0
        });
        moved
    }

    pub fn is_active(&self) -> bool {
        !self.steps.is_empty()
    }

    pub fn stop(&mut self) {
        self.steps.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_the_whole_distance_at_any_frame_rate() {
        for frames in [7, 60, 1000] {
            let mut glide = Glide::default();
            glide.add(90.0, 5.0, Motion::default());
            glide.add(90.0, 5.1, Motion::default());
            let moved: f32 = (0..=frames)
                .map(|i| glide.advance(5.0 + f64::from(i) / f64::from(frames)))
                .sum();
            assert!((moved - 180.0).abs() < 0.01, "{moved}");
            assert!(!glide.is_active());
        }
    }

    #[test]
    fn turning_back_drops_the_old_movement() {
        let mut glide = Glide::default();
        glide.add(90.0, 0.0, Motion::default());
        glide.add(-90.0, 0.1, Motion::default());
        let moved: f32 = (0..10).map(|i| glide.advance(0.1 * f64::from(i))).sum();
        assert_eq!(moved, -90.0);
    }
}
