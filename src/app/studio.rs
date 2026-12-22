//! Device coordinates are x right, y towards the user and z up.
use super::theme::*;
use egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

#[derive(Default)]
pub(super) struct Studio {
    pub cache: Option<super::models::Rendered>,
    pub top: bool,
    pub orbit: bool,
    pub keyboard: Vec2,
    pub mouse: Vec2,
    pub headset: Vec2,
    pub mic: Vec2,
    pub show_mic: bool,
    pub button: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Camera {
    center: Pos2,
    scale: f32,
    yaw: (f32, f32),
    tilt: (f32, f32),
    distance: f32,
}
impl Camera {
    pub fn new(center: Pos2, scale: f32, yaw: f32, tilt: f32, distance: f32) -> Self {
        Self {
            center,
            scale,
            yaw: yaw.sin_cos(),
            tilt: tilt.sin_cos(),
            distance,
        }
    }
    pub fn rotate(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let (s, c) = self.yaw;
        let (u, v) = self.tilt;
        let depth = x * s + y * c;
        [x * c - y * s, depth * v - z * u, depth * u + z * v]
    }
    pub fn project(&self, point: [f32; 3]) -> Pos2 {
        let [x, y, z] = self.rotate(point);
        self.center + vec2(x, y) * (self.scale / (1. - z / self.distance))
    }
    pub fn face(&self, r: Rect, z: f32) -> [Pos2; 4] {
        [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ]
        .map(|p| self.project([p.x, p.y, z]))
    }
}

pub(super) fn stage(p: &Painter, r: Rect) {
    // A restrained overhead light, with registration marks at the edges.
    let mut m = egui::Mesh::default();
    for i in 0..=12 {
        let t = i as f32 / 12.;
        let value = (18. + 14. * (1. - (2. * t - 1.).powi(2))) as u8;
        for y in [r.top(), r.bottom()] {
            m.colored_vertex(
                pos2(r.left() + r.width() * t, y),
                Color32::from_rgb(value, value + 1, value + 3),
            );
        }
        if i > 0 {
            let n = i * 2;
            m.add_triangle(n - 2, n - 1, n);
            m.add_triangle(n - 1, n + 1, n);
        }
    }
    p.add(m);
    let dots = (r.width() / 48.) as i32;
    for x in -dots..=dots {
        for y in 0..(r.height() / 24.) as i32 {
            p.circle_filled(
                pos2(
                    r.center().x + x as f32 * 24.,
                    r.top() + 14. + y as f32 * 24.,
                ),
                0.8,
                Color32::from_white_alpha(22),
            );
        }
    }
    for (x, y) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
        let a = r.center() + vec2(x * (r.width() * 0.5 - 13.), y * (r.height() * 0.5 - 13.));
        p.add(Shape::line(
            vec![a - vec2(x * 9., 0.), a, a - vec2(0., y * 9.)],
            Stroke::new(1.0_f32, BORDER_ACTIVE),
        ));
    }
}
