use glam::{Mat4, Vec2, Vec3};
use web_time::Instant;

pub(crate) const SLIDER: usize = 11;
pub(crate) const TOP: usize = 16;
const SLIDER_BOTTOM: f32 = -65.0;
// Keep the knob center one radius inside the rounded top of the track.
const SLIDER_TOP: f32 = -25.0;
const PRESS_SECONDS: f32 = 0.09;
const RELEASE_SECONDS: f32 = 0.13;

#[derive(Default)]
pub(crate) struct PressAnimation {
    start: Option<Instant>,
    release: Option<Instant>,
}

impl PressAnimation {
    pub(crate) fn press(&mut self, now: Instant) {
        self.start = Some(now);
        self.release = None;
    }
    pub(crate) fn release(&mut self, now: Instant) {
        if self.start.is_some() {
            self.release = Some(now);
        }
    }
    pub(crate) fn sample(&mut self, now: Instant) -> (f32, bool) {
        let Some(start) = self.start else {
            return (0.0, false);
        };
        let elapsed = now.duration_since(start).as_secs_f32();
        let rising = (elapsed / PRESS_SECONDS).clamp(0.0, 1.0);
        let Some(release) = self.release else {
            return (smooth(rising), rising < 1.0);
        };
        // Even a very quick click reaches the bottom before returning.
        let release_start = release
            .duration_since(start)
            .as_secs_f32()
            .max(PRESS_SECONDS);
        if elapsed < release_start {
            return (smooth(rising), true);
        }
        let falling = ((elapsed - release_start) / RELEASE_SECONDS).clamp(0.0, 1.0);
        if falling >= 1.0 {
            self.start = None;
            self.release = None;
            return (0.0, false);
        }
        (1.0 - smooth(falling), true)
    }
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn slider_animation_value(from: f32, target: f32, elapsed: f32) -> (f32, bool) {
    let progress = (elapsed / 0.3).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - progress).powi(3);
    (from + (target - from) * eased, progress < 1.0)
}

pub(crate) fn slider_offset(value: f32) -> f32 {
    (SLIDER_TOP - SLIDER_BOTTOM) * value.clamp(0.0, 1.0)
}
pub(crate) fn slider_value(y: f32) -> f32 {
    ((y - SLIDER_BOTTOM) / (SLIDER_TOP - SLIDER_BOTTOM)).clamp(0.0, 1.0)
}

// Intersect the pointer ray with the front plane, preserving the grab offset.
pub(crate) fn pointer_on_front(projection: Mat4, viewport: Vec2, point: Vec2) -> Option<Vec3> {
    let ndc = point / viewport * Vec2::new(2.0, -2.0) + Vec2::new(-1.0, 1.0);
    let inverse = projection.inverse();
    let near = inverse.project_point3(ndc.extend(0.0));
    let far = inverse.project_point3(ndc.extend(1.0));
    let direction = far - near;
    if direction.z.abs() < 1e-5 {
        return None;
    }
    let t = (1.0 - near.z) / direction.z;
    (t >= 0.0 && t <= 1.0).then_some(near + direction * t)
}

// Arrow caps travel straight into the matching wells in the case.
pub(crate) fn control_transform(control: usize, amount: f32, slider: f32) -> Mat4 {
    match control {
        SLIDER => Mat4::from_translation(Vec3::Y * slider_offset(slider)),
        0..=3 => Mat4::from_translation(Vec3::NEG_Z * (2.8 * amount)),
        4..=10 => Mat4::from_translation(Vec3::NEG_Z * (0.35 * amount)),
        _ => Mat4::from_translation(Vec3::NEG_Z * amount),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn quick_press_finishes_before_returning() {
        let start = Instant::now();
        let mut press = PressAnimation::default();
        press.press(start);
        press.release(start + Duration::from_millis(20));
        assert!((press.sample(start + Duration::from_millis(90)).0 - 1.0).abs() < 1e-5);
        assert_eq!(
            press.sample(start + Duration::from_millis(220)),
            (0.0, false)
        );
    }

    #[test]
    fn slider_eases_to_its_new_position() {
        assert_eq!(slider_animation_value(1.0, 0.0, 0.0), (1.0, true));
        let (middle, active) = slider_animation_value(1.0, 0.0, 0.15);
        assert!(active && middle > 0.0 && middle < 0.5);
        assert_eq!(slider_animation_value(1.0, 0.0, 0.3), (0.0, false));
    }

    #[test]
    fn slider_clamps_and_arrows_move_straight_inwards() {
        assert_eq!(slider_value(-100.0), 0.0);
        assert_eq!(slider_value(0.0), 1.0);
        assert!((slider_value(-45.0) - 0.5).abs() < 1e-6);
        assert_eq!(slider_offset(1.0), 40.0);
        assert_eq!(slider_value(-25.0), 1.0);
        for (id, tip) in [
            (0, Vec3::new(-27.5, -16.65, 0.0)),
            (1, Vec3::new(-50.85, -40.0, 0.0)),
            (2, Vec3::new(-27.5, -63.35, 0.0)),
            (3, Vec3::new(-4.15, -40.0, 0.0)),
        ] {
            let moved = control_transform(id, 1.0, 0.5).transform_point3(tip);
            assert_eq!(moved.x, tip.x);
            assert_eq!(moved.y, tip.y);
            assert!((moved.z + 2.8).abs() < 1e-5);
        }
    }
}
