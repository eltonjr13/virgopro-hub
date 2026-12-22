//! Parametric, stylized models. A shared mesh and depth ordering drive drawing and picking.
use super::{
    studio::{stage, Camera},
    theme::*,
};
use egui::{pos2, vec2, Color32, Pos2, Rect, Sense, Ui, Vec2};
use std::f32::consts::{PI, TAU};

type Point = [f32; 3];
const SHELL: Color32 = Color32::from_rgb(91, 96, 106);
const RUBBER: Color32 = Color32::from_rgb(40, 42, 46);
const METAL: Color32 = Color32::from_rgb(157, 164, 172);
const SEAM: Color32 = Color32::from_rgb(15, 16, 19);
const BODY: usize = 8;

fn diff(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn normal([x, y, z]: Point, [a, b, c]: Point) -> Point {
    let n = [y * c - z * b, z * a - x * c, x * b - y * a];
    let length = n.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-10);
    n.map(|v| v / length)
}
fn rounded(v: f32, k: f32) -> f32 {
    v.signum() * v.abs().powf(k)
}

struct Vertex {
    point: Point,
    normal: Point,
    color: Color32,
}
struct Face {
    indices: [usize; 4],
    part: usize,
}
#[derive(Default)]
struct Model {
    vertices: Vec<Vertex>,
    faces: Vec<Face>,
}
impl Model {
    fn patch(
        &mut self,
        n: usize,
        m: usize,
        color: Color32,
        part: usize,
        f: impl Fn(f32, f32) -> Point,
    ) {
        let base = self.vertices.len();
        for j in 0..=m {
            let v = j as f32 / m as f32;
            for i in 0..=n {
                let u = i as f32 / n as f32;
                let d = 0.0006;
                let a = diff(f((u + d).min(1.), v), f((u - d).max(0.), v));
                let b = diff(f(u, (v + d).min(1.)), f(u, (v - d).max(0.)));
                let idx = self.vertices.len();
                self.vertices.push(Vertex {
                    point: f(u, v),
                    normal: normal(a, b),
                    color,
                });
                if i < n && j < m {
                    self.faces.push(Face {
                        indices: [idx, idx + 1, idx + n + 2, idx + n + 1],
                        part,
                    });
                }
            }
        }
        debug_assert_eq!(self.vertices.len() - base, (n + 1) * (m + 1));
    }
    fn oval(&mut self, center: Point, r: Point, k: f32, color: Color32, part: usize) {
        self.patch(32, 16, color, part, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let (a, b) = ((v - 0.5) * PI).sin_cos();
            [
                center[0] + r[0] * rounded(a, k),
                center[1] + r[1] * rounded(b * c, k),
                center[2] + r[2] * rounded(b * s, k),
            ]
        });
    }
    fn render(&self, cam: Camera, selection: Option<usize>, size: [usize; 2]) -> Surface {
        let mut surface = Surface::new(size);
        let vertices: Vec<_> = self
            .vertices
            .iter()
            .map(|vert| {
                let [x, y, z] = cam.rotate(vert.normal);
                let sign = if z < 0. { -1. } else { 1. };
                let diffuse = ((-0.48 * x - 0.72 * y + 0.50 * z) * sign).max(0.);
                let shine = ((-0.32 * x - 0.38 * y + 0.868 * z) * sign).max(0.).powi(30);
                let edge = (1. - z.abs()).powi(4);
                let channel = |v: u8| v as f32 * (0.35 + 0.72 * diffuse) + 39. * shine + 52. * edge;
                let c = vert.color;
                let color = if c == ACCENT {
                    [191., 246., 83.]
                } else {
                    [channel(c.r()), channel(c.g()), channel(c.b())]
                };
                Sample {
                    p: cam.project(vert.point),
                    z: cam.rotate(vert.point)[2],
                    color,
                }
            })
            .collect();
        for face in &self.faces {
            let [a, b, c, d] = face.indices.map(|i| vertices[i]);
            let tint = Some(face.part) == selection
                || (face.part == 2 && matches!(selection, Some(6 | 7)));
            surface.triangle([a, b, c], face.part, tint);
            surface.triangle([a, c, d], face.part, tint);
        }
        surface
    }
}

#[derive(Clone, Copy)]
struct Sample {
    p: Pos2,
    z: f32,
    color: Point,
}

// The depth and part buffers use exactly the same samples as the displayed image.
struct Surface {
    image: egui::ColorImage,
    depth: Vec<f32>,
    parts: Vec<u8>,
}
impl Surface {
    fn new(size: [usize; 2]) -> Self {
        let count = size[0] * size[1];
        Self {
            image: egui::ColorImage::new(size, Color32::TRANSPARENT),
            depth: vec![f32::NEG_INFINITY; count],
            parts: vec![BODY as u8; count],
        }
    }
    fn triangle(&mut self, [a, b, c]: [Sample; 3], part: usize, tint: bool) {
        let [w, h] = self.image.size;
        let r = Rect::from_points(&[a.p, b.p, c.p]);
        let u = b.p - a.p;
        let v = c.p - a.p;
        let det = u.x * v.y - u.y * v.x;
        if det.abs() < 0.0001 {
            return;
        }
        for y in r.top() as usize..(r.bottom().ceil() as usize).min(h) {
            for x in r.left() as usize..(r.right().ceil() as usize).min(w) {
                let q = pos2(x as f32 + 0.5, y as f32 + 0.5) - a.p;
                let i = (q.x * v.y - q.y * v.x) / det;
                let j = (q.y * u.x - q.x * u.y) / det;
                let k = 1. - i - j;
                if i < -0.00001 || j < -0.00001 || k < -0.00001 {
                    continue;
                }
                let z = k * a.z + i * b.z + j * c.z;
                let idx = y * w + x;
                if z <= self.depth[idx] {
                    continue;
                }
                self.depth[idx] = z;
                self.parts[idx] = part as u8;
                let ch = |n: usize| (k * a.color[n] + i * b.color[n] + j * c.color[n]) as u8;
                let color = Color32::from_rgb(ch(0), ch(1), ch(2));
                self.image.pixels[idx] = if tint {
                    color.lerp_to_gamma(ACCENT, 0.49)
                } else {
                    color
                };
            }
        }
    }
}

pub(super) struct Rendered {
    mic: bool,
    angle: Vec2,
    selected: Option<usize>,
    samples: usize,
    texture: egui::TextureHandle,
    parts: Vec<u8>,
}

fn mouse() -> Model {
    let mut model = Model::default();
    // Cross sections taper towards the nose, with the palm hump behind the center.
    let shell = |y: f32, a: f32| {
        let t = y / 1.94;
        let w = (1. - t.powi(4)).max(0.).powf(0.34);
        let radius = (0.97 + 0.06 * t - 0.10 * (-7. * t * t).exp()) * w;
        let h = (0.59 + 0.16 * t - 0.16 * t * t) * w;
        [
            radius * rounded(a.sin(), 0.73),
            y,
            -0.58 + h * (1. + rounded(a.cos(), 0.70)),
        ]
    };
    model.patch(56, 48, SEAM, BODY, |u, v| {
        let [x, y, z] = shell(v * 3.88 - 1.94, u * TAU);
        [x * 0.955, y * 0.974, z * 0.94 - 0.016]
    });
    model.patch(48, 28, SHELL, BODY, |u, v| {
        shell(-0.065 + 2.005 * v, (u - 0.5) * 3.88)
    });
    model.patch(40, 40, RUBBER, BODY, |u, v| {
        shell(-1.94 + v * 3.88, 1.96 + u * (TAU - 3.92))
    });
    for (id, side) in [(0, -1.), (1, 1.)] {
        model.patch(
            24,
            24,
            if id == 0 {
                SHELL
            } else {
                Color32::from_gray(99)
            },
            id,
            |u, v| {
                let y = -1.94 + 1.843 * v;
                let gap = 0.022 + 0.105 * (-((y + 1.05) / 0.52).powi(6)).exp();
                shell(y, side * (gap + u * (1.69 - gap)))
            },
        );
        model.patch(5, 24, RUBBER, BODY, |u, v| {
            shell(-1.94 + 1.85 * v, side * (1.72 + 0.22 * u))
        });
    }
    model.oval([0., -1.04, 0.305], [0.131, 0.362, 0.305], 0.55, SEAM, 2);
    model.patch(8, 96, RUBBER, 2, |u, v| {
        let a = v * TAU;
        let r = 0.296 + 0.015 * (a * 32.).cos();
        [(u - 0.5) * 0.22, -1.04 + r * a.cos(), 0.31 + r * a.sin()]
    });
    model.oval([0., -0.31, 0.566], [0.089, 0.155, 0.065], 0.53, METAL, 5);
    for (id, y) in [(3, 0.35), (4, -0.29)] {
        model.oval([-0.879, y, 0.175], [0.073, 0.28, 0.089], 0.51, METAL, id);
    }
    model.patch(16, 1, ACCENT, BODY, |u, v| {
        let [x, y, z] = shell(1.18 + 0.045 * v, (u - 0.5) * 0.47);
        [x, y, z + 0.016]
    });
    model
}

fn headset() -> Model {
    let mut model = Model::default();
    for (start, end, rad, width, col) in [
        (-1.74, 1.74, 1.55, 0.085, METAL),
        (-1.34, 1.34, 1.59, 0.128, SHELL),
        (-1.05, 1.05, 1.406, 0.151, RUBBER),
    ] {
        model.patch(52, 24, col, BODY, |u, v| {
            let t = start + (end - start) * u;
            let r = rad + width * rounded((v * TAU).cos(), 0.50);
            [
                r * t.sin(),
                0.355 * rounded((v * TAU).sin(), 0.50),
                0.055 + r * t.cos(),
            ]
        });
    }
    for sign in [-1., 1.] {
        let ear = |x: f32, y: f32, z: f32| [sign * (x + 0.12 * z), y, z - 0.74];
        for (x, r, l, col) in [
            (1.35, 0.87, 0.28, SHELL),
            (1.555, 0.782, 0.128, SEAM),
            (1.614, 0.735, 0.116, SHELL),
            (1.683, 0.635, 0.078, RUBBER),
            (1.02, 0.685, 0.142, SEAM),
        ] {
            model.patch(48, 18, col, BODY, |u, v| {
                let (s, c) = (TAU * u).sin_cos();
                let (a, b) = ((v - 0.5) * PI).sin_cos();
                ear(
                    x + l * rounded(a, 0.56),
                    r * 0.84 * rounded(c * b, 0.85),
                    r * rounded(s * b, 0.85),
                )
            });
        }
        for (x, r, w, col) in [
            (0.955, 0.661, 0.225, RUBBER),
            (1.747, 0.575, 0.018, ACCENT),
            (1.514, 0.805, 0.026, METAL),
        ] {
            model.patch(64, 22, col, BODY, |u, v| {
                let (s, c) = (TAU * u).sin_cos();
                let (a, b) = (TAU * v).sin_cos();
                let radius = r + w * b;
                ear(
                    x + w * a,
                    0.84 * radius * rounded(c, 0.90),
                    radius * rounded(s, 0.90),
                )
            });
        }
        model.oval(
            [1.52 * sign, 0., -0.14],
            [0.14, 0.245, 0.322],
            0.53,
            RUBBER,
            BODY,
        );
        model.oval(
            [1.66 * sign, 0., -0.205],
            [0.035, 0.084, 0.084],
            1.,
            METAL,
            BODY,
        );
    }
    model
}

fn microphone() -> Model {
    let mut model = Model::default();
    // Desktop condenser with a perforated capsule, mounting yoke and weighted foot.
    for (z, r, h, k, col) in [
        (-1.60, 1.04, 0.115, 0.43, RUBBER),
        (-1.50, 0.96, 0.065, 0.52, SHELL),
        (-1.14, 0.113, 0.38, 0.36, METAL),
        (-0.815, 0.21, 0.145, 0.46, RUBBER),
        (0.02, 0.602, 0.614, 0.37, SHELL),
        (0.58, 0.613, 0.072, 0.45, ACCENT),
        (0.65, 0.63, 0.066, 0.56, RUBBER),
        (1.18, 0.596, 0.576, 0.65, RUBBER),
    ] {
        model.patch(52, 24, col, BODY, |u, v| {
            let (a, b) = ((v - 0.5) * PI).sin_cos();
            let radius = r * rounded(b, k);
            [
                radius * (TAU * u).cos(),
                radius * (TAU * u).sin(),
                z + h * rounded(a, k),
            ]
        });
    }
    for n in 0..13 {
        let f = 0.21 + n as f32 * 0.051;
        model.patch(52, 2, METAL, BODY, |u, v| {
            let (a, b) = ((f + 0.012 * v - 0.5) * PI).sin_cos();
            let radius = 0.603 * rounded(b, 0.65);
            [
                radius * (TAU * u).cos(),
                radius * (TAU * u).sin(),
                1.18 + 0.576 * rounded(a, 0.65),
            ]
        });
    }
    model.patch(48, 12, SHELL, BODY, |u, v| {
        let t = PI * (u - 0.5);
        let r = 0.875 + 0.065 * rounded((v * TAU).cos(), 0.42);
        [
            r * t.sin(),
            0.17 * rounded((v * TAU).sin(), 0.42),
            0.18 - r * rounded(t.cos(), 0.52),
        ]
    });
    for x in [-0.84, 0.84] {
        model.oval([x, 0., 0.19], [0.257, 0.186, 0.186], 0.47, RUBBER, BODY);
        model.oval(
            [x * 1.32, 0., 0.19],
            [0.04, 0.117, 0.117],
            0.47,
            METAL,
            BODY,
        );
    }
    model.oval([0., 0.61, 0.04], [0.171, 0.124, 0.171], 0.74, SEAM, BODY);
    model.oval([0., 0.728, 0.11], [0.013, 0.02, 0.051], 0.72, ACCENT, BODY);
    model
}

pub(super) fn device_view(
    ui: &mut Ui,
    angle: &mut Vec2,
    cache: &mut Option<Rendered>,
    mic: bool,
    selected: Option<usize>,
) -> Option<usize> {
    static MIC: std::sync::OnceLock<Model> = std::sync::OnceLock::new();
    static MOUSE: std::sync::OnceLock<Model> = std::sync::OnceLock::new();
    static HEADSET: std::sync::OnceLock<Model> = std::sync::OnceLock::new();
    let (r, resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), 275.), Sense::click_and_drag());
    let p = ui.painter_at(r);
    stage(&p, r);
    let is_mouse = selected.is_some();
    let model = if is_mouse {
        MOUSE.get_or_init(mouse)
    } else if mic {
        MIC.get_or_init(microphone)
    } else {
        HEADSET.get_or_init(headset)
    };
    if resp.dragged() {
        let d = resp.drag_delta();
        angle.x += d.x * 0.012;
        angle.y = (angle.y + d.y * 0.008).clamp(-0.55, 0.58);
    }
    if resp.double_clicked() {
        *angle = Vec2::ZERO;
    }
    let (yaw, tilt, scale) = if is_mouse {
        (-0.76, 0.74, 68.)
    } else if mic {
        (-0.58, 1.33, 61.)
    } else {
        (-0.78, 1.33, 59.)
    };

    for i in 0..9 {
        p.add(egui::epaint::EllipseShape::filled(
            pos2(r.center().x, r.bottom() - if is_mouse { 40. } else { 23. }),
            vec2(90. + i as f32 * 6., 5. + i as f32 * 1.4),
            Color32::from_black_alpha(21),
        ));
    }
    let view = Rect::from_center_size(r.center(), vec2(368., 275.));
    let samples = if resp.dragged() { 1 } else { 2 };
    if !cache.as_ref().is_some_and(|c| {
        c.mic == mic && c.angle == *angle && c.selected == selected && c.samples == samples
    }) {
        let size = [368 * samples, 275 * samples];
        let orientation = Camera::new(Pos2::ZERO, 1., yaw + angle.x, tilt + angle.y, 14.);
        let mut bounds = Rect::NOTHING;
        for v in &model.vertices {
            bounds.extend_with(orientation.project(v.point));
        }
        let scale = f32::min(scale, 247. / bounds.height()) * samples as f32;
        let origin =
            pos2(size[0] as f32 * 0.5, size[1] as f32 * 0.5) - bounds.center().to_vec2() * scale;
        let cam = Camera::new(origin, scale, yaw + angle.x, tilt + angle.y, 14.);
        let surface = model.render(cam, selected, size);
        let texture = ui
            .ctx()
            .load_texture("device", surface.image, egui::TextureOptions::LINEAR);
        *cache = Some(Rendered {
            mic,
            angle: *angle,
            selected,
            samples,
            texture,
            parts: surface.parts,
        });
    }
    let cached = cache.as_ref().unwrap();
    p.image(
        cached.texture.id(),
        view,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
    let hit = resp
        .interact_pointer_pos()
        .or(resp.hover_pos())
        .and_then(|pt| {
            if !view.contains(pt) {
                return None;
            }
            let xy = (pt - view.min) * samples as f32;
            let [w, h] = cached.texture.size();
            if xy.x >= w as f32 || xy.y >= h as f32 {
                return None;
            }
            let id = cached.parts[xy.y as usize * w + xy.x as usize] as usize;
            (id != BODY).then_some(id)
        });
    let clicked = resp.clicked();
    let cursor = if resp.dragged() {
        egui::CursorIcon::Grabbing
    } else if hit.is_some() {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Grab
    };
    resp.on_hover_cursor(cursor).on_hover_text(
        hit.map(|i| crate::mouse_protocol::MOUSE_BUTTON_NAMES[i])
            .unwrap_or("Arraste para girar. Clique duas vezes para restaurar a vista."),
    );
    if clicked {
        hit
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mouse_buttons_are_pickable_and_occluded_surfaces_are_hidden() {
        let model = mouse();
        let size = [368, 275];
        let render = |yaw| {
            model.render(
                Camera::new(pos2(184., 137.), 65., yaw, 0.74, 14.),
                None,
                size,
            )
        };
        let front = render(-0.76);
        for button in 0..6 {
            let count = front.parts.iter().filter(|&&part| part == button).count();
            assert!(count > 25, "button {button} has {count} visible pixels");
        }
        let back = render(0.92);
        assert!(!back.parts.contains(&3));
        assert_eq!(front.image.pixels[0], Color32::TRANSPARENT);
    }
}
