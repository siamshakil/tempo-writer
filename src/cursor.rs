//! A text cursor that glides to its new place and stretches on the way, like in Neovide.
//!
//! Each corner is on a spring of its own. Those in front are quicker than those behind.

use eframe::egui::{Pos2, Rect, Vec2, pos2};

/// How much quicker the front is, as a part of the duration.
const TRAIL: f32 = 0.7;
/// Steps to a neighbouring letter are quicker, so the cursor keeps up with typing.
const SHORT: f32 = 0.06;
const BLINK: f64 = 0.5;

#[derive(Clone, Copy, Default)]
struct Corner {
    pos: Pos2,
    speed: Vec2,
    duration: f32,
}

#[derive(Default)]
pub struct Cursor {
    corners: [Corner; 4],
    /// The document it was last in, and where.
    target: Option<(u64, Rect)>,
    moved_at: f64,
}

impl Cursor {
    /// Moves on by `dt` seconds. Returns true if it is still moving.
    pub fn update(&mut self, doc: u64, target: Rect, duration: f32, now: f64, dt: f32) -> bool {
        let goals = corners_of(target);
        let same_doc = self.target.is_some_and(|(id, _)| id == doc);
        if self.target != Some((doc, target)) {
            self.moved_at = now;
        }
        if !same_doc || duration <= 0.0 {
            self.target = Some((doc, target));
            for (corner, goal) in self.corners.iter_mut().zip(goals) {
                *corner = Corner {
                    pos: goal,
                    ..Default::default()
                };
            }
            return false;
        }
        if self.target != Some((doc, target)) {
            self.aim(target, duration);
            self.target = Some((doc, target));
        }
        let mut moving = false;
        for (corner, goal) in self.corners.iter_mut().zip(goals) {
            corner.advance(goal, dt);
            moving |= corner.pos != goal;
        }
        moving
    }

    fn aim(&mut self, target: Rect, duration: f32) {
        let from = Rect::from_points(&self.corners.map(|c| c.pos));
        let way = target.center() - from.center();
        let near = way.y.abs() < 1.0 && way.x.abs() < 1.5 * target.height();
        let duration = if near { duration.min(SHORT) } else { duration };
        // By side only, as a narrow cursor's corners are all nearly above or below its centre.
        let reach = (way.x.abs() + way.y.abs()).max(0.001);
        for (corner, goal) in self.corners.iter_mut().zip(corners_of(target)) {
            // 1 in front, 0 behind.
            let side = goal - target.center();
            let side = Vec2::new(side.x.signum(), side.y.signum());
            let front = (side.dot(way) / reach + 1.0) / 2.0;
            corner.duration = duration * (1.0 - TRAIL * front);
        }
    }

    /// The shape to draw.
    pub fn outline(&self) -> Vec<Pos2> {
        hull(self.corners.map(|c| c.pos))
    }

    /// Whether it is in the visible half of blinking, and how long until that changes.
    pub fn blink(&self, now: f64) -> (bool, f64) {
        let half = ((now - self.moved_at) / BLINK).max(0.0);
        (
            (half as u64).is_multiple_of(2),
            (1.0 - half.fract()) * BLINK,
        )
    }
}

impl Corner {
    /// A critically damped spring: as quick as possible without swinging past the goal.
    fn advance(&mut self, goal: Pos2, dt: f32) {
        let stiffness = 6.0 / self.duration.max(0.001);
        let away = self.pos - goal;
        let push = (self.speed + away * stiffness) * dt;
        let decay = (-stiffness * dt).exp();
        let left = (away + push) * decay;
        self.speed = (self.speed - push * stiffness) * decay;
        if left.length() < 0.1 && self.speed.length() < 5.0 {
            self.pos = goal;
            self.speed = Vec2::ZERO;
        } else {
            self.pos = goal + left;
        }
    }
}

fn corners_of(r: Rect) -> [Pos2; 4] {
    [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ]
}

/// The corners in order around the shape. On the way, they can overtake each other.
fn hull(mut points: [Pos2; 4]) -> Vec<Pos2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |points: &mut dyn Iterator<Item = Pos2>| {
        let mut line: Vec<Pos2> = Vec::new();
        for p in points {
            while let [.., a, b] = line[..] {
                let (u, v) = (b - a, p - a);
                if u.x * v.y - u.y * v.x > 0.0 {
                    break;
                }
                line.pop();
            }
            line.push(p);
        }
        line.pop(); // The other half starts with it.
        line
    };
    let mut outline = half(&mut points.iter().copied());
    outline.extend(half(&mut points.iter().rev().copied()));
    outline
}

/// The cursor at rest, from a position without width.
pub fn shape_at(rect: Rect, row_height: f32) -> Rect {
    const WIDTH: f32 = 2.5;
    let height = rect.height().max(row_height);
    let center = pos2(rect.center().x, rect.top() + height / 2.0);
    Rect::from_center_size(center, Vec2::new(WIDTH, height + 2.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn at(x: f32, y: f32) -> Rect {
        shape_at(Rect::from_min_size(pos2(x, y), Vec2::ZERO), 20.0)
    }

    /// Frames until the cursor rests, checking the shape on the way.
    fn frames(cursor: &mut Cursor, target: Rect, duration: f32) -> (usize, f32) {
        let mut widest: f32 = 0.0;
        for i in 1..200 {
            let moving = cursor.update(1, target, duration, 0.0, FRAME);
            let shape = Rect::from_points(&cursor.outline());
            widest = widest.max(shape.width());
            assert!(shape.right() <= target.right() + 0.5, "went too far");
            if !moving {
                assert_eq!(shape, target);
                return (i, widest);
            }
        }
        panic!("never arrived");
    }

    #[test]
    fn stretches_on_a_long_way_and_is_quick_on_a_short_one() {
        let mut cursor = Cursor::default();
        assert!(!cursor.update(1, at(0.0, 0.0), 0.15, 0.0, FRAME));
        let (long, widest) = frames(&mut cursor, at(400.0, 60.0), 0.15);
        assert!(widest > 100.0, "{widest}");
        assert!((6..30).contains(&long), "{long}");
        let (short, _) = frames(&mut cursor, at(410.0, 60.0), 0.15);
        assert!(short < long);
    }

    #[test]
    fn jumps_when_turned_off_or_in_another_document() {
        let mut cursor = Cursor::default();
        cursor.update(1, at(0.0, 0.0), 0.15, 0.0, FRAME);
        assert!(!cursor.update(1, at(300.0, 0.0), 0.0, 0.0, FRAME));
        assert!(!cursor.update(2, at(0.0, 90.0), 0.15, 0.0, FRAME));
        assert_eq!(Rect::from_points(&cursor.outline()), at(0.0, 90.0));
    }

    #[test]
    fn stays_visible_after_moving_then_blinks() {
        let mut cursor = Cursor::default();
        cursor.update(1, at(0.0, 0.0), 0.15, 10.0, FRAME);
        assert!(cursor.blink(10.4).0);
        assert!(!cursor.blink(10.6).0);
        cursor.update(1, at(9.0, 0.0), 0.15, 10.6, FRAME);
        assert!(cursor.blink(10.7).0);
    }

    #[test]
    fn outline_has_no_crossing_lines() {
        let shape = hull([pos2(0., 0.), pos2(4., 4.), pos2(4., 0.), pos2(0., 4.)]);
        assert_eq!(
            shape,
            [pos2(0., 0.), pos2(4., 0.), pos2(4., 4.), pos2(0., 4.)]
        );
        // One corner inside the other three.
        let shape = hull([pos2(0., 0.), pos2(9., 0.), pos2(0., 9.), pos2(2., 2.)]);
        assert_eq!(shape.len(), 3);
    }
}
