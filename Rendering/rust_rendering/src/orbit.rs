use std::{f32::consts::PI, time::Duration};

use glam::{
    Mat4, Vec2, Vec3,
    camera::rh::{proj::directx::perspective, view::look_at_mat4},
};
use web_time::Instant;

const DRAG_THRESHOLD: f32 = 6.0;
const MAX_PITCH: f32 = PI / 2.0;
const FOCUSED_ORBIT_LIMIT: f32 = PI / 6.0;
const RETURN_DURATION: Duration = Duration::from_millis(200);
const FOCUS_DURATION: Duration = Duration::from_millis(450);

pub(crate) struct OrbitCamera {
    target: Vec3,
    radius: f32,
    inspection_scale: f32,
    control_zoom: f32,
    controls_target: bool,
    controls_animation: Option<(f32, Instant)>,
    half_extents: Vec3,
    angles: Vec2,
    returning: Option<(Vec2, Instant)>,
    screen_center: Vec3,
    screen_size: Vec2,
    focus: f32,
    focus_target: bool,
    focus_animation: Option<(f32, Instant)>,
    portrait_phone: bool,
}

impl OrbitCamera {
    // Stable camera positions for screenshot comparisons. Normal interaction is unchanged.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn inspection_view(&mut self, view: &str) {
        self.angles = match view {
            "front" => Vec2::ZERO,
            "front-angle" => Vec2::new(-0.65, 0.22),
            "front-right" => Vec2::new(1.0, 0.10),
            "side" => Vec2::new(-1.35, 0.15),
            "rear-angle" => Vec2::new(2.55, 0.18),
            "rear" => Vec2::new(PI, 0.0),
            _ => return,
        };
    }

    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn set_inspection_scale(&mut self, scale: f32) {
        if scale.is_finite() {
            self.inspection_scale = scale.clamp(1.0, 1.8);
        }
    }

    // One bounded turn for inspecting reflection movement and transition seams.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn inspection_turn(&mut self, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        self.angles = Vec2::new(2.0 * PI * progress, 0.15 * (PI * progress).sin());
    }

    pub(crate) fn background_plane(&self) -> [f32; 4] {
        let (sin_yaw, cos_yaw) = self.angles.x.sin_cos();
        let (sin_pitch, cos_pitch) = self.angles.y.sin_cos();
        let normal = Vec3::new(sin_yaw * cos_pitch, sin_pitch, cos_yaw * cos_pitch);
        let distance = normal.abs().dot(self.half_extents) + 5.0;
        let point = self.target - normal * distance;
        [normal.x, normal.y, normal.z, normal.dot(point)]
    }

    pub(crate) fn light_direction(&self) -> Vec3 {
        // The studio key is fixed to the device's world, not the camera.
        Vec3::new(-0.5, 0.75, 1.0).normalize()
    }
    pub(crate) fn new(min: Vec3, max: Vec3, screen_min: Vec3, screen_max: Vec3) -> Self {
        Self {
            target: (min + max) * 0.5,
            radius: (max - min).length() * 0.5,
            inspection_scale: 1.0,
            control_zoom: 0.0,
            controls_target: false,
            controls_animation: None,
            half_extents: (max - min) * 0.5,
            angles: Vec2::ZERO,
            returning: None,
            screen_center: (screen_min + screen_max) * 0.5,
            screen_size: (screen_max - screen_min).truncate(),
            focus: 0.0,
            focus_target: false,
            focus_animation: None,
            portrait_phone: false,
        }
    }

    pub(crate) fn view_projection(&self, viewport: Vec2) -> Mat4 {
        let aspect = viewport.x / viewport.y;
        let half_vertical_fov = 17.5_f32.to_radians();
        let half_horizontal_fov = (half_vertical_fov.tan() * aspect).atan();
        let limiting_half_fov = half_vertical_fov.min(half_horizontal_fov);
        let full_distance = 1.1 * self.radius
            / limiting_half_fov.sin()
            / (self.inspection_scale * (1.0 + 0.20 * self.control_zoom))
            * if self.portrait_phone { 0.8 } else { 1.0 };
        let screen_width_fraction = if self.portrait_phone { 0.98 } else { 0.75 };
        let screen_distance = (self.screen_size.y / (2.0 * half_vertical_fov.tan() * 0.60))
            .max(self.screen_size.x / (2.0 * half_horizontal_fov.tan() * screen_width_fraction));
        // Perspective scale is proportional to inverse distance. Interpolating
        // that scale avoids a late acceleration as the camera nears the screen.
        let full_screen_distance = full_distance + self.target.z - self.screen_center.z;
        let apparent_distance =
            1.0 / ((1.0 - self.focus) / full_screen_distance + self.focus / screen_distance);
        let target = self.screen_center
            + (self.target - self.screen_center)
                * ((1.0 - self.focus) * apparent_distance / full_screen_distance);
        let distance = apparent_distance - target.z + self.screen_center.z;
        let (sin_yaw, cos_yaw) = self.angles.x.sin_cos();
        let (sin_pitch, cos_pitch) = self.angles.y.sin_cos();
        let direction = Vec3::new(sin_yaw * cos_pitch, sin_pitch, cos_yaw * cos_pitch);
        let up = Vec3::new(-sin_yaw * sin_pitch, cos_pitch, -cos_yaw * sin_pitch);
        let view = look_at_mat4(target + direction * distance, target, up);
        let projection = perspective(
            2.0 * half_vertical_fov,
            aspect,
            (distance - 1.2 * self.radius).max(0.1),
            distance + 2.0 * self.radius,
        );
        projection * view
    }

    pub(crate) fn set_controls_view(&mut self, enabled: bool, now: Instant) {
        if self.controls_target != enabled {
            self.controls_target = enabled;
            self.controls_animation = Some((self.control_zoom, now));
        }
    }

    pub(crate) fn set_portrait_phone(&mut self, portrait_phone: bool) {
        self.portrait_phone = portrait_phone;
    }

    pub(crate) fn interrupt_return(&mut self) {
        self.returning = None;
    }

    pub(crate) fn is_focused(&self) -> bool {
        self.focus_target
    }

    pub(crate) fn set_focused(&mut self, focused: bool, now: Instant) {
        if focused {
            self.set_controls_view(false, now);
        }
        self.focus_target = focused;
        self.focus_animation = Some((self.focus, now));
        self.return_to_front(now);
    }

    pub(crate) fn orbit(&mut self, delta: Vec2, viewport: Vec2) {
        let yaw_limit = if self.focus_target {
            FOCUSED_ORBIT_LIMIT
        } else {
            PI
        };
        let pitch_limit = if self.focus_target {
            FOCUSED_ORBIT_LIMIT
        } else {
            MAX_PITCH
        };
        self.angles.x =
            (self.angles.x - delta.x * 2.0 * PI / viewport.x).clamp(-yaw_limit, yaw_limit);
        self.angles.y =
            (self.angles.y + delta.y * PI / (2.0 * viewport.y)).clamp(-pitch_limit, pitch_limit);
    }

    pub(crate) fn return_to_front(&mut self, now: Instant) {
        if self.angles != Vec2::ZERO {
            self.returning = Some((self.angles, now));
        }
    }

    pub(crate) fn advance(&mut self, now: Instant) -> bool {
        let mut animating = false;
        if let Some((from, start)) = self.controls_animation {
            let progress = (now.duration_since(start).as_secs_f32() / 0.35).min(1.0);
            let eased = 1.0 - (1.0 - progress).powi(3);
            self.control_zoom = from + (f32::from(self.controls_target) - from) * eased;
            if progress >= 1.0 {
                self.controls_animation = None;
            } else {
                animating = true;
            }
        }
        if let Some((from, start)) = self.focus_animation {
            let progress =
                (now.duration_since(start).as_secs_f32() / FOCUS_DURATION.as_secs_f32()).min(1.0);
            let eased = 1.0 - (1.0 - progress).powi(3);
            self.focus = from + (f32::from(self.focus_target) - from) * eased;
            if progress >= 1.0 {
                self.focus_animation = None;
            } else {
                animating = true;
            }
        }
        let Some((from, start)) = self.returning else {
            return animating;
        };
        let progress = now.duration_since(start).as_secs_f32() / RETURN_DURATION.as_secs_f32();
        if progress >= 1.0 {
            self.angles = Vec2::ZERO;
            self.returning = None;
            return animating;
        }
        self.angles = from * (1.0 - progress).powi(3);
        true
    }
}

pub(crate) struct OrbitDrag {
    last_position: Vec2,
    dragged: bool,
}

impl OrbitDrag {
    pub(crate) fn has_dragged(&self) -> bool {
        self.dragged
    }
    pub(crate) fn new(position: Vec2) -> Self {
        Self {
            last_position: position,
            dragged: false,
        }
    }

    pub(crate) fn moved_to(&mut self, position: Vec2) -> Option<Vec2> {
        let delta = position - self.last_position;
        if self.dragged {
            self.last_position = position;
            return Some(delta);
        }

        let distance = delta.length();
        if distance <= DRAG_THRESHOLD {
            return None;
        }
        self.last_position = position;
        self.dragged = true;
        Some(delta * ((distance - DRAG_THRESHOLD) / distance))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portrait_phone_focus_fills_width_without_changing_landscape() {
        let mut camera = OrbitCamera::new(
            Vec3::new(-60.0, -82.5, -20.0),
            Vec3::new(60.0, 82.5, 3.0),
            Vec3::new(-45.0, 7.5, 0.0),
            Vec3::new(45.0, 67.5, 0.0),
        );
        let start = Instant::now();
        camera.set_focused(true, start);
        camera.advance(start + FOCUS_DURATION);
        let portrait = Vec2::new(390.0, 844.0);
        let right = Vec3::new(45.0, 37.5, 0.0);
        let normal_width = camera.view_projection(portrait).project_point3(right).x;
        camera.set_portrait_phone(true);
        let phone_width = camera.view_projection(portrait).project_point3(right).x;
        assert!(phone_width > normal_width);
        assert!((phone_width - 0.98).abs() < 0.01);
        camera.set_portrait_phone(false);
        assert!((camera.view_projection(portrait).project_point3(right).x - normal_width).abs() < 1e-6);
    }

    #[test]
    fn control_zoom_enlarges_and_restores_the_device_view() {
        let mut camera = OrbitCamera::new(
            Vec3::new(-60.0, -82.5, -20.0),
            Vec3::new(60.0, 82.5, 3.0),
            Vec3::new(-45.0, 7.5, 0.0),
            Vec3::new(45.0, 67.5, 0.0),
        );
        let viewport = Vec2::new(1280.0, 720.0);
        let point = Vec3::new(60.0, 0.0, 0.0);
        let initial = camera.view_projection(viewport).project_point3(point).x;
        let start = Instant::now();
        camera.set_controls_view(true, start);
        camera.advance(start + Duration::from_millis(400));
        let enlarged = camera.view_projection(viewport).project_point3(point).x;
        assert!(enlarged > initial);
        camera.advance(start + Duration::from_secs(1));
        assert_eq!(
            camera.view_projection(viewport).project_point3(point).x,
            enlarged
        );
        camera.set_controls_view(false, start + Duration::from_secs(1));
        camera.advance(start + Duration::from_millis(1400));
        assert!((camera.view_projection(viewport).project_point3(point).x - initial).abs() < 1e-6);
    }

    #[test]
    fn inspection_scale_rejects_nonfinite_and_clamps_extremes() {
        let mut camera = OrbitCamera::new(-Vec3::ONE, Vec3::ONE, -Vec3::ONE, Vec3::ONE);
        camera.set_inspection_scale(f32::NAN);
        assert_eq!(camera.inspection_scale, 1.0);
        camera.set_inspection_scale(10.0);
        assert_eq!(camera.inspection_scale, 1.8);
        camera.set_inspection_scale(0.5);
        assert_eq!(camera.inspection_scale, 1.0);
    }

    #[test]
    fn inspection_turn_makes_a_bounded_full_rotation() {
        let mut camera = OrbitCamera::new(-Vec3::ONE, Vec3::ONE, -Vec3::ONE, Vec3::ONE);
        camera.inspection_turn(0.5);
        assert!((camera.angles.x - PI).abs() < 1e-6);
        assert!((camera.angles.y - 0.15).abs() < 1e-6);
        camera.inspection_turn(2.0);
        assert!((camera.angles.x - 2.0 * PI).abs() < 1e-6);
        assert!(camera.angles.y.abs() < 1e-6);
    }

    #[test]
    fn studio_light_does_not_follow_the_camera() {
        let mut camera = OrbitCamera::new(-Vec3::ONE, Vec3::ONE, -Vec3::ONE, Vec3::ONE);
        let direction = camera.light_direction();
        camera.inspection_view("rear-angle");
        assert_eq!(camera.light_direction(), direction);
        camera.inspection_view("side");
        assert_eq!(camera.light_direction(), direction);
    }

    #[test]
    fn inspection_views_are_stable_and_ignore_unknown_names() {
        let mut camera = OrbitCamera::new(-Vec3::ONE, Vec3::ONE, -Vec3::ONE, Vec3::ONE);
        camera.inspection_view("rear-angle");
        assert_eq!(camera.angles, Vec2::new(2.55, 0.18));
        camera.inspection_view("unknown");
        assert_eq!(camera.angles, Vec2::new(2.55, 0.18));
        camera.inspection_view("front");
        assert_eq!(camera.angles, Vec2::ZERO);
    }

    #[test]
    fn centers_and_fits_the_device_throughout_the_orbit() {
        let min = Vec3::new(-60.0, -82.5, -22.0);
        let max = Vec3::new(60.0, 82.5, 3.0);
        let mut camera = OrbitCamera::new(min, max, min, max);
        for viewport in [Vec2::new(960.0, 540.0), Vec2::new(320.0, 400.0)] {
            for yaw in [0.0, PI / 2.0, -PI, PI] {
                for pitch in [0.0, MAX_PITCH, -MAX_PITCH] {
                    camera.angles = Vec2::new(yaw, pitch);
                    let projection = camera.view_projection(viewport);
                    let center = projection.project_point3((min + max) * 0.5);
                    assert!(center.truncate().length() < 1e-5);
                    for x in [min.x, max.x] {
                        for y in [min.y, max.y] {
                            for z in [min.z, max.z] {
                                let corner = projection.project_point3(Vec3::new(x, y, z));
                                assert!(corner.truncate().abs().max_element() < 1.0);
                                assert!((0.0..=1.0).contains(&corner.z));
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn clamps_the_orbit_and_returns_to_front_in_200_ms() {
        let mut camera = OrbitCamera::new(-Vec3::ONE, Vec3::ONE, -Vec3::ONE, Vec3::ONE);
        camera.orbit(Vec2::splat(1000.0), Vec2::splat(100.0));
        assert_eq!(camera.angles, Vec2::new(-PI, MAX_PITCH));
        let start = Instant::now();
        camera.return_to_front(start);
        assert!(camera.advance(start + RETURN_DURATION / 2));
        assert_eq!(camera.angles, Vec2::new(-PI, MAX_PITCH) * 0.125);
        camera.interrupt_return();
        assert!(!camera.advance(start + RETURN_DURATION));
        assert_ne!(camera.angles, Vec2::ZERO);
        camera.return_to_front(start);
        assert!(!camera.advance(start + RETURN_DURATION));
        assert_eq!(camera.angles, Vec2::ZERO);
    }

    #[test]
    fn focused_orbit_is_limited_in_both_directions() {
        let mut camera = OrbitCamera::new(-Vec3::ONE, Vec3::ONE, -Vec3::ONE, Vec3::ONE);
        camera.set_focused(true, Instant::now());
        camera.orbit(Vec2::splat(1000.0), Vec2::splat(100.0));
        assert_eq!(
            camera.angles,
            Vec2::new(-FOCUSED_ORBIT_LIMIT, FOCUSED_ORBIT_LIMIT)
        );
        camera.orbit(Vec2::splat(-2000.0), Vec2::splat(100.0));
        assert_eq!(
            camera.angles,
            Vec2::new(FOCUSED_ORBIT_LIMIT, -FOCUSED_ORBIT_LIMIT)
        );
    }

    #[test]
    fn drag_starts_after_six_logical_pixels_and_stays_a_drag() {
        let mut drag = OrbitDrag::new(Vec2::ZERO);
        assert_eq!(drag.moved_to(Vec2::new(4.0, 4.0)), None);
        assert_eq!(drag.moved_to(Vec2::new(6.0, 0.0)), None);
        assert_eq!(drag.moved_to(Vec2::new(8.0, 0.0)), Some(Vec2::X * 2.0));
        assert_eq!(drag.moved_to(Vec2::ZERO), Some(Vec2::NEG_X * 8.0));
    }
}
