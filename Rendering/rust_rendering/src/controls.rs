use glam::{Mat4, Vec2, Vec3};
use web_time::Instant;

pub(crate) const SLIDER: usize = 11;
const SLIDER_BOTTOM: f32 = -65.0;
const SLIDER_TOP: f32 = -20.0;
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

// The four arrow caps rock about their inner edge like a directional pad.
pub(crate) fn control_transform(control: usize, amount: f32, slider: f32) -> Mat4 {
    let (pivot, rotation) = match control {
        0 => (
            Vec3::new(-27.5, -31.28, 0.0),
            Mat4::from_rotation_x(-0.12 * amount),
        ),
        1 => (
            Vec3::new(-36.22, -40.0, 0.0),
            Mat4::from_rotation_y(-0.12 * amount),
        ),
        2 => (
            Vec3::new(-27.5, -48.72, 0.0),
            Mat4::from_rotation_x(0.12 * amount),
        ),
        3 => (
            Vec3::new(-18.78, -40.0, 0.0),
            Mat4::from_rotation_y(0.12 * amount),
        ),
        SLIDER => return Mat4::from_translation(Vec3::Y * slider_offset(slider)),
        _ => return Mat4::from_translation(Vec3::NEG_Z * amount),
    };
    Mat4::from_translation(pivot) * rotation * Mat4::from_translation(-pivot)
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
    fn slider_clamps_and_arrows_rock_inwards() {
        assert_eq!(slider_value(-100.0), 0.0);
        assert_eq!(slider_value(0.0), 1.0);
        assert!((slider_value(-42.5) - 0.5).abs() < 1e-6);
        for (id, tip) in [
            (0, Vec3::new(-27.5, -16.65, 0.0)),
            (1, Vec3::new(-50.85, -40.0, 0.0)),
            (2, Vec3::new(-27.5, -63.35, 0.0)),
            (3, Vec3::new(-4.15, -40.0, 0.0)),
        ] {
            assert!(control_transform(id, 1.0, 0.5).transform_point3(tip).z < -1.0);
        }
    }
}
