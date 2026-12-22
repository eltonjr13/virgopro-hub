//! Parametric, stylized product models with material-aware studio shading.
//! A shared mesh and depth ordering drive both drawing and button picking.
use super::{
    studio::{stage, Camera},
    theme::*,
};
use egui::{pos2, vec2, Color32, Pos2, Rect, Sense, Ui, Vec2};
use std::f32::consts::{PI, TAU};

type Point = [f32; 3];
const BODY: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Material {
    /// Smooth satin-matte ABS/PBT (mouse shell, white mic body, headset cup).
    Satin,
    /// Deeper matte polymer (headset arch, dark accents).
    Matte,
    /// Plush acoustic foam with soft velvet rim and subtle micro-grain.
    Foam,
    /// Breathable dark mesh/fabric earpads with micro-grain and soft sheen.
    Fabric,
    /// High-gloss black trim, scroll well, indicator lens.
    Gloss,
    /// Brushed anodized aluminum / machined metal (scroll rim, rivets, collar).
    Metal,
    /// Self-illuminated LED strip or light pipe.
    Emissive,
}

fn diff(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale_pt(a: Point, s: f32) -> Point {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn cross([x, y, z]: Point, [a, b, c]: Point) -> Point {
    [y * c - z * b, z * a - x * c, x * b - y * a]
}

fn normalize(v: Point) -> Point {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-10);
    [v[0] / length, v[1] / length, v[2] / length]
}

fn normal(a: Point, b: Point) -> Point {
    normalize(cross(a, b))
}

fn rounded(v: f32, k: f32) -> f32 {
    v.signum() * v.abs().powf(k)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Deterministic fast spatial grain for foam and fabric materials.
#[inline]
fn grain(x: usize, y: usize) -> f32 {
    let mut n = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    let v = ((n ^ (n >> 16)) & 0xFF) as f32 / 255.;
    v - 0.5
}

struct Vertex {
    point: Point,
    normal: Point,
    color: Color32,
    mat: Material,
}

struct Face {
    indices: [usize; 4],
    part: usize,
    grain_amp: f32,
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
        mat: Material,
        part: usize,
        f: impl Fn(f32, f32) -> Point,
    ) {
        let base = self.vertices.len();
        let grain_amp = match mat {
            Material::Foam => 11.0,
            Material::Fabric => 14.0,
            _ => 0.0,
        };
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
                    mat,
                });
                if i < n && j < m {
                    self.faces.push(Face {
                        indices: [idx, idx + 1, idx + n + 2, idx + n + 1],
                        part,
                        grain_amp,
                    });
                }
            }
        }
        debug_assert_eq!(self.vertices.len() - base, (n + 1) * (m + 1));
    }

    fn oval(
        &mut self,
        center: Point,
        r: Point,
        k: f32,
        color: Color32,
        mat: Material,
        part: usize,
    ) {
        self.patch(28, 16, color, mat, part, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let (a, b) = ((v - 0.5) * PI).sin_cos();
            [
                center[0] + r[0] * rounded(a, k),
                center[1] + r[1] * rounded(b * c, k),
                center[2] + r[2] * rounded(b * s, k),
            ]
        });
    }

    /// Rounded-squircle cylinder along the X axis with chamfered ends.
    #[allow(clippy::too_many_arguments)]
    fn x_capsule(
        &mut self,
        x0: f32,
        x1: f32,
        ry: f32,
        rz: f32,
        corner: f32,
        end_bevel_l: f32,
        end_bevel_r: f32,
        color: Color32,
        mat: Material,
        part: usize,
    ) {
        let len = x1 - x0;
        self.patch(48, 30, color, mat, part, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let sy = rounded(c, corner);
            let sz = rounded(s, corner);
            // v in [0, 1]: 0..0.14 left cap, 0.14..0.86 side wall, 0.86..1.0 right cap
            let (x, rad) = if v < 0.14 {
                let t = v / 0.14;
                let a = t * PI * 0.5;
                (x0 + end_bevel_l * (1. - a.cos()), a.sin().powf(0.65))
            } else if v > 0.86 {
                let t = (1. - v) / 0.14;
                let a = t * PI * 0.5;
                (x1 - end_bevel_r * (1. - a.cos()), a.sin().powf(0.65))
            } else {
                let t = (v - 0.14) / 0.72;
                (
                    x0 + end_bevel_l + t * (len - end_bevel_l - end_bevel_r),
                    1.0,
                )
            };
            [x, ry * rad * sy, rz * rad * sz]
        });
    }

    /// Beveled cylindrical knob protruding along +Y (or -Y) from `base_y` to `top_y`.
    #[allow(clippy::too_many_arguments)]
    fn y_knob(
        &mut self,
        cx: f32,
        cz: f32,
        base_y: f32,
        height: f32,
        radius: f32,
        color: Color32,
        mat: Material,
        part: usize,
    ) {
        self.patch(36, 14, color, mat, part, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let (y, r) = if v < 0.65 {
                let t = v / 0.65;
                // Slight taper and subtle knurl groove
                let groove = 1.0 - 0.012 * (u * TAU * 28.).cos() * smoothstep(0.15, 0.3, t);
                (
                    base_y + height * 0.88 * t,
                    radius * (1.0 - 0.03 * t) * groove,
                )
            } else if v < 0.82 {
                let t = (v - 0.65) / 0.17;
                let a = t * PI * 0.5;
                (
                    base_y + height * (0.88 + 0.12 * a.sin()),
                    radius * (0.97 - 0.10 * (1. - a.cos())),
                )
            } else {
                let t = (v - 0.82) / 0.18;
                (base_y + height, radius * 0.87 * (1. - t))
            };
            [cx + r * c, y, cz + r * s]
        });
    }

    /// Swept rectangular strip with rounded edges along a 3D spine polyline.
    fn swept_strip(
        &mut self,
        spine: &[(Point, f32, f32)],
        corner: f32,
        color: Color32,
        mat: Material,
        part: usize,
    ) {
        let segs = spine.len().saturating_sub(1);
        if segs == 0 {
            return;
        }
        // Precompute smooth tangents and frames along the spine.
        let mut frames = Vec::with_capacity(spine.len());
        for i in 0..spine.len() {
            let prev = spine[i.saturating_sub(1)].0;
            let next = spine[(i + 1).min(segs)].0;
            let tang = normalize(diff(next, prev));
            // Keep width axis aligned with Y (for brackets in the XZ plane)
            let side_y = [0., 1., 0.];
            let mut norm_n = normalize(cross(side_y, tang));
            if dot(norm_n, norm_n) < 0.1 {
                norm_n = [1., 0., 0.];
            }
            let binorm = normalize(cross(tang, norm_n));
            frames.push((spine[i].0, norm_n, binorm, spine[i].1, spine[i].2));
        }
        let m_steps = (segs * 6).max(16);
        self.patch(20, m_steps, color, mat, part, |u, v| {
            let fv = v * segs as f32;
            let idx = (fv.floor() as usize).min(segs - 1);
            let t = fv - idx as f32;
            let (p0, n0, b0, w0, th0) = frames[idx];
            let (p1, n1, b1, w1, th1) = frames[idx + 1];
            let p = [
                lerp(p0[0], p1[0], t),
                lerp(p0[1], p1[1], t),
                lerp(p0[2], p1[2], t),
            ];
            let n = normalize([
                lerp(n0[0], n1[0], t),
                lerp(n0[1], n1[1], t),
                lerp(n0[2], n1[2], t),
            ]);
            let b = normalize([
                lerp(b0[0], b1[0], t),
                lerp(b0[1], b1[1], t),
                lerp(b0[2], b1[2], t),
            ]);
            let hw = lerp(w0, w1, t);
            let ht = lerp(th0, th1, t);
            let (s, c) = (u * TAU).sin_cos();
            let dn = scale_pt(n, ht * rounded(c, corner));
            let db = scale_pt(b, hw * rounded(s, corner));
            add(p, add(dn, db))
        });
    }

    fn render(&self, cam: Camera, selection: Option<usize>, size: [usize; 2]) -> Surface {
        let mut surface = Surface::new(size);
        // 3-point studio lighting directions (camera space: +x right, +y down, +z viewer)
        let key_dir = normalize([-0.42, -0.68, 0.60]);
        let fill_dir = normalize([0.66, 0.12, 0.74]);
        let rim_dir = normalize([0.36, -0.78, -0.51]);
        let half_key = normalize(add(key_dir, [0., 0., 1.]));
        let half_fill = normalize(add(fill_dir, [0., 0., 1.]));

        let vertices: Vec<_> = self
            .vertices
            .iter()
            .map(|vert| {
                let rn = cam.rotate(vert.normal);
                let sign = if rn[2] < 0. { -1. } else { 1. };
                let n = [rn[0] * sign, rn[1] * sign, rn[2] * sign];

                let ndl_key = dot(n, key_dir).max(0.);
                let ndl_fill = dot(n, fill_dir).max(0.);
                let ndl_rim = dot(n, rim_dir).max(0.);
                let ndh_key = dot(n, half_key).max(0.);
                let ndh_fill = dot(n, half_fill).max(0.);
                let fresnel = (1. - n[2].clamp(0., 1.)).powi(3);
                // Hemisphere ambient: brighter from studio softbox above (-y), darker below (+y)
                let hemi = 0.5 - 0.5 * n[1];

                let c = vert.color;
                let base = [c.r() as f32, c.g() as f32, c.b() as f32];
                let color = match vert.mat {
                    Material::Emissive => [
                        (base[0] * 1.15).min(255.),
                        (base[1] * 1.15).min(255.),
                        (base[2] * 1.15).min(255.),
                    ],
                    Material::Satin => {
                        let diff_term = 0.24 + 0.16 * hemi + 0.64 * ndl_key + 0.18 * ndl_fill;
                        let spec = 48. * ndh_key.powi(24) + 12. * ndh_fill.powi(12);
                        let rim = 34. * fresnel * (0.35 + 0.65 * ndl_rim.max(hemi));
                        [
                            base[0] * diff_term + spec * 1.02 + rim * 0.90,
                            base[1] * diff_term + spec * 1.00 + rim * 0.96,
                            base[2] * diff_term + spec * 0.98 + rim * 1.06,
                        ]
                    }
                    Material::Matte => {
                        let diff_term = 0.22 + 0.14 * hemi + 0.58 * ndl_key + 0.18 * ndl_fill;
                        let spec = 20. * ndh_key.powi(14);
                        let rim = 28. * fresnel * (0.4 + 0.6 * hemi);
                        [
                            base[0] * diff_term + spec + rim * 0.88,
                            base[1] * diff_term + spec + rim * 0.94,
                            base[2] * diff_term + spec + rim * 1.04,
                        ]
                    }
                    Material::Foam => {
                        // Ultra-matte acoustic foam with soft velvety edge falloff
                        let diff_term = 0.26 + 0.18 * hemi + 0.52 * ndl_key + 0.16 * ndl_fill;
                        let velvet = 18. * (1. - n[2].clamp(0., 1.)).powi(2) * (0.4 + 0.6 * hemi);
                        [
                            base[0] * diff_term + velvet * 0.90,
                            base[1] * diff_term + velvet * 0.94,
                            base[2] * diff_term + velvet * 1.00,
                        ]
                    }
                    Material::Fabric => {
                        // Breathable mesh earpad: subtle sheen at grazing angles
                        let diff_term = 0.24 + 0.16 * hemi + 0.56 * ndl_key + 0.18 * ndl_fill;
                        let sheen =
                            26. * (1. - n[2].clamp(0., 1.)).powi(2) * (0.35 + 0.65 * ndl_key);
                        [
                            base[0] * diff_term + sheen * 0.92,
                            base[1] * diff_term + sheen * 0.95,
                            base[2] * diff_term + sheen * 1.02,
                        ]
                    }
                    Material::Gloss => {
                        let diff_term = 0.14 + 0.10 * hemi + 0.48 * ndl_key + 0.14 * ndl_fill;
                        let spec = 128. * ndh_key.powi(64) + 32. * ndh_fill.powi(28);
                        let rim = 54. * fresnel * (0.35 + 0.65 * hemi);
                        [
                            base[0] * diff_term + spec + rim * 0.92,
                            base[1] * diff_term + spec + rim * 0.98,
                            base[2] * diff_term + spec + rim * 1.08,
                        ]
                    }
                    Material::Metal => {
                        // High-contrast brushed aluminum response
                        let diff_term = 0.22 + 0.18 * hemi + 0.62 * ndl_key + 0.24 * ndl_fill;
                        let spec = 96. * ndh_key.powi(36) + 40. * ndh_fill.powi(18);
                        let rim = 48. * fresnel;
                        [
                            (base[0] * diff_term + spec * (0.5 + 0.5 * base[0] / 255.) + rim)
                                .min(255.),
                            (base[1] * diff_term + spec * (0.5 + 0.5 * base[1] / 255.) + rim)
                                .min(255.),
                            (base[2] * diff_term + spec * (0.5 + 0.5 * base[2] / 255.) + rim)
                                .min(255.),
                        ]
                    }
                };
                Sample {
                    p: cam.project(vert.point),
                    z: cam.rotate(vert.point)[2],
                    color: [
                        color[0].clamp(0., 255.),
                        color[1].clamp(0., 255.),
                        color[2].clamp(0., 255.),
                    ],
                }
            })
            .collect();

        for face in &self.faces {
            let [a, b, c, d] = face.indices.map(|i| vertices[i]);
            let tint = Some(face.part) == selection
                || (face.part == 2 && matches!(selection, Some(6 | 7)));
            surface.triangle([a, b, c], face.part, tint, face.grain_amp);
            surface.triangle([a, c, d], face.part, tint, face.grain_amp);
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

    fn triangle(&mut self, [a, b, c]: [Sample; 3], part: usize, tint: bool, grain_amp: f32) {
        let [w, h] = self.image.size;
        let r = Rect::from_points(&[a.p, b.p, c.p]);
        let u = b.p - a.p;
        let v = c.p - a.p;
        let det = u.x * v.y - u.y * v.x;
        if det.abs() < 0.0001 {
            return;
        }
        let y0 = r.top().max(0.) as usize;
        let y1 = (r.bottom().ceil().max(0.) as usize).min(h);
        let x0 = r.left().max(0.) as usize;
        let x1 = (r.right().ceil().max(0.) as usize).min(w);
        for y in y0..y1 {
            for x in x0..x1 {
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
                let g = if grain_amp > 0. {
                    grain(x, y) * grain_amp
                } else {
                    0.
                };
                let ch = |n: usize| {
                    (k * a.color[n] + i * b.color[n] + j * c.color[n] + g).clamp(0., 255.) as u8
                };
                let color = Color32::from_rgb(ch(0), ch(1), ch(2));
                self.image.pixels[idx] = if tint {
                    // Preserve 3D shading luminance while shifting cleanly to bright kaoz.hard lime
                    let lum = (0.299 * color.r() as f32
                        + 0.587 * color.g() as f32
                        + 0.114 * color.b() as f32)
                        / 255.;
                    let shade = (0.58 + 0.62 * lum).clamp(0.45, 1.15);
                    Color32::from_rgb(
                        (ACCENT.r() as f32 * shade).min(255.) as u8,
                        (ACCENT.g() as f32 * shade).min(255.) as u8,
                        (ACCENT.b() as f32 * shade).min(255.) as u8,
                    )
                } else {
                    color
                };
            }
        }
    }

    /// 2x2 box-filter resolve for clean anti-aliased silhouettes on transparent background.
    fn downsample_2x(&self) -> egui::ColorImage {
        let [sw, sh] = self.image.size;
        let (dw, dh) = (sw / 2, sh / 2);
        let mut out = egui::ColorImage::new([dw, dh], Color32::TRANSPARENT);
        for y in 0..dh {
            for x in 0..dw {
                let mut r = 0u32;
                let mut g = 0u32;
                let mut b = 0u32;
                let mut a = 0u32;
                for dy in 0..2 {
                    for dx in 0..2 {
                        let px = self.image.pixels[(y * 2 + dy) * sw + (x * 2 + dx)];
                        let pa = px.a() as u32;
                        r += px.r() as u32 * pa;
                        g += px.g() as u32 * pa;
                        b += px.b() as u32 * pa;
                        a += pa;
                    }
                }
                if a > 0 {
                    out.pixels[y * dw + x] = Color32::from_rgba_unmultiplied(
                        (r / a) as u8,
                        (g / a) as u8,
                        (b / a) as u8,
                        (a / 4) as u8,
                    );
                }
            }
        }
        out
    }
}

pub(super) struct Rendered {
    mic: bool,
    angle: Vec2,
    selected: Option<usize>,
    samples: usize,
    texture: egui::TextureHandle,
    parts: Vec<u8>,
    parts_size: [usize; 2],
}

/// AJAZZ AJ139 V2 MC — Vibrant satin-matte crimson red symmetrical esports mouse.
fn mouse() -> Model {
    let mut model = Model::default();

    const RED_SHELL: Color32 = Color32::from_rgb(206, 40, 44);
    const RED_BTN: Color32 = Color32::from_rgb(214, 44, 48);
    const RED_SIDE: Color32 = Color32::from_rgb(188, 34, 38);
    const RED_FLANK: Color32 = Color32::from_rgb(184, 34, 38);
    const DARK_SEAM: Color32 = Color32::from_rgb(18, 16, 18);
    const BASE_BLACK: Color32 = Color32::from_rgb(26, 27, 30);
    const WHEEL_TIRE: Color32 = Color32::from_rgb(42, 44, 48);
    const WHEEL_RIM: Color32 = Color32::from_rgb(186, 192, 200);
    const DPI_CAP: Color32 = Color32::from_rgb(46, 36, 38);

    // Sleek low-profile symmetrical esports contour:
    // -y is the tapered front nose (-2.00), +y is the rounded palm hump (+2.00),
    // -x is the left thumb flank (with side buttons 3 & 4).
    let shell = |y: f32, a: f32| {
        let t = (y / 2.00).clamp(-0.996, 0.996);
        let end_env = (1. - t.powi(4)).max(0.002).powf(0.36);
        // Subtle inward grip waist near the middle, slightly fuller rounded rear palm
        let waist = -0.105 * (-6.5 * (t + 0.08).powi(2)).exp();
        let rear_flare = 0.08 * smoothstep(-0.1, 0.75, t);
        let front_taper = -0.05 * smoothstep(0.25, 0.95, -t);
        let radius = (0.98 + rear_flare + front_taper + waist) * end_env;

        // Low aggressive front nose rising smoothly to mid-rear hump
        let hump = (0.54 + 0.22 * smoothstep(-0.85, 0.35, t) - 0.18 * (t - 0.15).powi(2)) * end_env;
        let ca = a.cos();
        let sa = a.sin();
        // Flat base on the bottom half (ca < 0), smoothly domed top on upper half
        let z_top = if ca >= 0. {
            hump * (1. + rounded(ca, 0.74))
        } else {
            hump * (1. - 0.42 * (-ca).powf(0.55))
        };
        // Subtle comfort finger-groove dip on the front triggers
        let finger_groove = if t < -0.15 && ca > 0.4 {
            let side_peak = (sa.abs() - 0.36).abs();
            -0.028 * (-16. * side_peak * side_peak).exp() * smoothstep(-0.15, -0.7, t)
        } else {
            0.
        };
        [radius * rounded(sa, 0.78), y, -0.54 + z_top + finger_groove]
    };

    // Inner dark seam liner (visible in crisp trigger gaps & transverse seam)
    model.patch(56, 48, DARK_SEAM, Material::Matte, BODY, |u, v| {
        let [x, y, z] = shell(lerp(-1.96, 1.96, v), u * TAU);
        [x * 0.968, y * 0.984, z * 0.960 - 0.010]
    });

    // Rear palm shell (crimson satin-matte) with curved front seam around the DPI island
    model.patch(56, 38, RED_SHELL, Material::Satin, BODY, |u, v| {
        let a = (u - 0.5) * 3.74;
        // Seam sits around y = -0.34 at sides and curves cleanly around center
        let seam_y = -0.34 + 0.12 * (-3.6 * a * a).exp();
        // Ease v near the rear pole so rings stay smooth without any pinch crease
        let vv = 1. - (1. - v).powf(1.12);
        let y = lerp(seam_y, 1.985, vv);
        shell(y, a)
    });
    // Smooth rounded rear endcap closing the palm tail seamlessly without pole artifacts
    let rear_cap_z = shell(1.92, 0.)[2] * 0.5 + shell(1.92, PI)[2] * 0.5;
    model.oval(
        [0., 1.88, rear_cap_z + 0.02],
        [0.44, 0.12, 0.25],
        0.88,
        RED_SHELL,
        Material::Satin,
        BODY,
    );

    // Lower flat stealth black bottom base plate
    model.patch(36, 40, BASE_BLACK, Material::Matte, BODY, |u, v| {
        let y = lerp(-1.95, 1.95, v);
        let a = 2.08 + u * (TAU - 4.16);
        shell(y, a)
    });

    // Separate LMB (part 0, -x) and RMB (part 1, +x) sculpted triggers
    for (id, side) in [(0, -1.), (1, 1.)] {
        model.patch(26, 26, RED_BTN, Material::Satin, id, |u, v| {
            let a_norm = u;
            // Razor-clean narrow transverse seam matching rear palm shell
            let max_a = 1.66;
            let a_abs = 0.020 + a_norm * (max_a - 0.020);
            let rear_y = -0.358 + 0.118 * (-3.6 * a_abs * a_abs).exp();
            // Slight recessed V-notch at the very front center between LMB & RMB
            let nose_y = -1.985 + 0.065 * (-12. * a_abs * a_abs).exp();
            let y = lerp(nose_y, rear_y, v);
            // Tight central cutout hugging the scroll wheel & DPI pill cleanly
            let well_gap = 0.022
                + 0.145 * (-((y + 1.08) / 0.48).powi(6)).exp()
                + 0.068 * (-((y + 0.44) / 0.20).powi(4)).exp();
            let a = side * (well_gap + a_norm * (max_a - well_gap));
            shell(y, a)
        });
        // Lower front flank strip beneath each trigger (seamless matte crimson)
        model.patch(8, 24, RED_FLANK, Material::Satin, BODY, |u, v| {
            let y = -1.94 + 1.66 * v;
            let a = side * (1.68 + 0.40 * u);
            shell(y, a)
        });
    }

    // Gloss-black recessed central scroll/DPI well housing
    model.patch(28, 20, DARK_SEAM, Material::Gloss, BODY, |u, v| {
        let y = lerp(-1.54, -0.22, v);
        let a = (u - 0.5) * 0.29;
        let [x, py, z] = shell(y, a);
        [x, py, z - 0.030]
    });

    // Scroll wheel (part 2): brushed metallic silver side rims + dark knurled rubber tire
    let wheel_surf_z = shell(-1.08, 0.)[2];
    let wheel_cz = wheel_surf_z - 0.105;
    model.patch(10, 88, WHEEL_TIRE, Material::Matte, 2, |u, v| {
        let a = v * TAU;
        let tread = 0.014 * (a * 28.).cos();
        let r = 0.265 + tread;
        let x = (u - 0.5) * 0.155;
        [x, -1.08 + r * a.cos(), wheel_cz + r * a.sin()]
    });
    for sx in [-1., 1.] {
        // Metallic silver rim flanges on both sides of the scroll wheel (as in photo!)
        model.patch(6, 48, WHEEL_RIM, Material::Metal, 2, |u, v| {
            let a = v * TAU;
            let r = lerp(0.11, 0.255, u);
            let x = sx * (0.079 + 0.020 * (1. - u * 0.3));
            [x, -1.08 + r * a.cos(), wheel_cz + r * a.sin()]
        });
    }

    // DPI button (part 5) — sleek low-profile glossy pill right behind the scroll wheel
    let dpi_surf_z = shell(-0.44, 0.)[2];
    model.oval(
        [0., -0.44, dpi_surf_z + 0.008],
        [0.078, 0.135, 0.056],
        0.46,
        DPI_CAP,
        Material::Gloss,
        5,
    );
    // Subtle metallic accent trim on DPI pill
    model.oval(
        [0., -0.44, dpi_surf_z + 0.052],
        [0.036, 0.064, 0.016],
        0.55,
        WHEEL_RIM,
        Material::Metal,
        5,
    );

    // Side button recess channel on the left thumb flank (-x)
    let flank_mid = shell(0.0, -1.52);
    model.oval(
        [flank_mid[0] - 0.005, 0.02, flank_mid[2]],
        [0.050, 0.72, 0.105],
        0.42,
        DARK_SEAM,
        Material::Matte,
        BODY,
    );
    // Two sleek elongated crimson side buttons (part 3 = Back, part 4 = Forward)
    for (id, y) in [(3, 0.32), (4, -0.30)] {
        let p = shell(y, -1.52);
        model.oval(
            [p[0] - 0.032, y, p[2]],
            [0.058, 0.285, 0.072],
            0.46,
            RED_SIDE,
            Material::Satin,
            id,
        );
    }

    model
}

/// Headset L80 — All stealth matte-black minimal wireless headset with sculpted oval
/// earcups, plush dark fabric earpads, wrap-around integrated headband, and side buttons.
fn headset() -> Model {
    let mut model = Model::default();

    const CUP_MATTE: Color32 = Color32::from_rgb(56, 59, 66);
    const CUP_SATIN: Color32 = Color32::from_rgb(66, 70, 78);
    const CUP_BEVEL: Color32 = Color32::from_rgb(86, 91, 102);
    const PAD_FABRIC: Color32 = Color32::from_rgb(62, 64, 70);
    const PAD_CAVITY: Color32 = Color32::from_rgb(16, 17, 20);
    const ARCH_OUTER: Color32 = Color32::from_rgb(62, 66, 74);
    const ARCH_PAD: Color32 = Color32::from_rgb(44, 46, 52);
    const BTN_DARK: Color32 = Color32::from_rgb(98, 104, 114);
    const TRIM_DARK: Color32 = Color32::from_rgb(24, 25, 29);

    // Continuous smooth wrap-around headband arch flowing into the tapered earcup arms
    model.patch(64, 24, ARCH_OUTER, Material::Satin, BODY, |u, v| {
        let t = lerp(-1.82, 1.82, u);
        // Slightly flatter ergonomic arch at the crown, hugging in near the cups
        let arch_r = 1.56 - 0.06 * t.cos().abs();
        let half_w = lerp(0.36, 0.18, smoothstep(0.65, 1.75, t.abs()));
        let half_th = lerp(0.095, 0.062, smoothstep(0.75, 1.75, t.abs()));
        let (s, c) = (v * TAU).sin_cos();
        let r = arch_r + half_th * rounded(c, 0.48);
        // Subtle sweep slightly forward along the lower yoke arms to match the photo
        let y_shift = -0.10 * smoothstep(0.95, 1.82, t.abs());
        [
            r * t.sin(),
            y_shift + half_w * rounded(s, 0.45),
            0.14 + r * t.cos(),
        ]
    });

    // Soft padded fabric cushion under the top headband crown
    model.patch(44, 20, ARCH_PAD, Material::Fabric, BODY, |u, v| {
        let t = lerp(-0.98, 0.98, u);
        let taper = (1. - (t / 0.98).powi(4)).max(0.).powf(0.45);
        let (s, c) = (v * TAU).sin_cos();
        let r = 1.445 + 0.115 * taper * rounded(c, 0.55);
        [
            r * t.sin(),
            0.31 * taper * rounded(s, 0.52),
            0.14 + r * t.cos(),
        ]
    });

    // Earcups: elongated vertical ovals tilted naturally inward at the bottom
    for sign in [-1., 1.] {
        let ear = |x: f32, y: f32, z: f32| {
            // Natural inward toe-in + vertical positioning below the headband
            [sign * (x + 0.15 * z), y, z - 0.68]
        };

        // 1. Sleek outer earcup main housing (elongated vertical oval: height 0.96, depth 0.74)
        model.patch(52, 24, CUP_MATTE, Material::Satin, BODY, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let (a, b) = ((v - 0.5) * PI).sin_cos();
            let rx = 0.29 * rounded(a, 0.55);
            let ry = 0.75 * rounded(c * b, 0.82);
            let rz = 0.97 * rounded(s * b, 0.82);
            ear(1.36 + rx, ry, rz)
        });

        // 2. Subtle satin-gunmetal chamfered waist band around the cup perimeter
        model.patch(56, 14, CUP_BEVEL, Material::Satin, BODY, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let (a, b) = (v * TAU).sin_cos();
            let rad_y = 0.735 + 0.032 * b;
            let rad_z = 0.955 + 0.032 * b;
            ear(
                1.495 + 0.048 * a,
                rad_y * rounded(c, 0.82),
                rad_z * rounded(s, 0.82),
            )
        });

        // 3. Signature sculpted flat-ish beveled shield plateau on the outer cup face
        model.patch(48, 18, CUP_SATIN, Material::Matte, BODY, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let (a, b) = ((v - 0.5) * PI).sin_cos();
            // Slightly tapered toward the bottom like the real L80 faceplate
            let z_norm = s * b;
            let width_taper = 1.0 + 0.07 * z_norm;
            ear(
                1.565 + 0.105 * rounded(a, 0.42),
                0.56 * width_taper * rounded(c * b, 0.68),
                0.76 * rounded(z_norm, 0.68),
            )
        });

        // 4. Recessed dark trim groove separating outer shell and earpad
        model.patch(48, 12, TRIM_DARK, Material::Matte, BODY, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let (a, b) = (v * TAU).sin_cos();
            ear(
                1.175 + 0.045 * a,
                (0.72 + 0.03 * b) * rounded(c, 0.82),
                (0.93 + 0.03 * b) * rounded(s, 0.82),
            )
        });

        // 5. Plush thick dark breathable fabric/mesh earpad (iconic thick rounded torus)
        model.patch(64, 24, PAD_FABRIC, Material::Fabric, BODY, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let (a, b) = (v * TAU).sin_cos();
            let pad_w = 0.255;
            let pad_depth = 0.245;
            let ry = 0.56 + pad_w * b;
            let rz = 0.76 + pad_w * b;
            ear(
                0.965 + pad_depth * a,
                ry * rounded(c, 0.84),
                rz * rounded(s, 0.84),
            )
        });

        // 6. Deep dark inner acoustic cloth cavity inside the earpad
        model.patch(36, 12, PAD_CAVITY, Material::Foam, BODY, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let r = v;
            ear(
                1.07 - 0.05 * (1. - r * r),
                0.44 * r * rounded(c, 0.84),
                0.63 * r * rounded(s, 0.84),
            )
        });

        // 7. Sleek flush wrap-around headband-to-cup slider hugging the upper rim smoothly
        model.patch(28, 14, CUP_BEVEL, Material::Satin, BODY, |u, v| {
            let t = lerp(-0.45, 0.55, u);
            let (s, c) = (v * TAU).sin_cos();
            let y_arm = -0.16 + 0.08 * t + 0.125 * rounded(s, 0.45);
            let z_arm = 0.44 + 0.44 * t + 0.055 * rounded(c, 0.45);
            let x_arm = 1.54 - 0.14 * t + 0.050 * rounded(c, 0.45);
            ear(x_arm, y_arm, z_arm)
        });
    }

    // Physical control buttons along the lower-front outer rim of the left earcup
    // (3 distinct tactile rectangular buttons just like in the real L80 photo!)
    let left_ear = |x: f32, y: f32, z: f32| [-(x + 0.15 * z), y, z - 0.68];
    for &(ang, len_ang) in &[(-0.55_f32, 0.16_f32), (-0.82, 0.16), (-1.10, 0.12)] {
        model.patch(16, 10, BTN_DARK, Material::Satin, BODY, |u, v| {
            let th = ang + (u - 0.5) * len_ang;
            let (s, c) = th.sin_cos();
            let (a, b) = ((v - 0.5) * PI).sin_cos();
            let rx = 0.062 * rounded(a, 0.45);
            let rad_out = 0.062 * b.max(0.);
            left_ear(
                1.41 + rx,
                (0.75 + rad_out) * rounded(c, 0.82),
                (0.97 + rad_out) * rounded(s, 0.82),
            )
        });
    }
    // Subtle dark power/USB port recess near the bottom edge
    let port_center = left_ear(1.40, 0.20, -0.94);
    model.oval(
        port_center,
        [0.05, 0.08, 0.035],
        0.45,
        TRIM_DARK,
        Material::Gloss,
        BODY,
    );

    model
}

/// Horizontal broadcast dynamic microphone — Plush matte-black foam windscreen on the
/// front half, sleek pearl-white squircle rear body, 3 white rotary knobs on the facing
/// side, glowing electric cyan-blue rear LED perimeter ring, and white Z-angled arm mount.
fn microphone() -> Model {
    let mut model = Model::default();

    const FOAM_BLACK: Color32 = Color32::from_rgb(40, 42, 47);
    const BODY_WHITE: Color32 = Color32::from_rgb(234, 237, 242);
    const KNOB_WHITE: Color32 = Color32::from_rgb(244, 246, 250);
    const KNOB_RING: Color32 = Color32::from_rgb(154, 160, 170);
    const KNOB_TICK: Color32 = Color32::from_rgb(108, 114, 124);
    const ARM_WHITE: Color32 = Color32::from_rgb(224, 228, 235);
    const CLAMP_GRAY: Color32 = Color32::from_rgb(106, 110, 118);
    const CLAMP_DARK: Color32 = Color32::from_rgb(52, 55, 62);
    const REAR_CAP: Color32 = Color32::from_rgb(206, 224, 242);
    const LED_BLUE: Color32 = Color32::from_rgb(36, 198, 255);
    const LED_HALO: Color32 = Color32::from_rgb(152, 220, 252);

    // 1. Front plush black acoustic foam windscreen (slightly thicker squircle capsule
    //    covering the front ~53% of the horizontal body, x in [-1.82, 0.06]).
    model.x_capsule(
        -1.82,
        0.06,
        0.59,
        0.59,
        0.60,
        0.24,
        0.08,
        FOAM_BLACK,
        Material::Foam,
        BODY,
    );

    // 2. Rear snow-white rounded-squircle body (x in [0.00, 1.56]).
    model.x_capsule(
        0.00,
        1.56,
        0.545,
        0.545,
        0.52,
        0.04,
        0.05,
        BODY_WHITE,
        Material::Satin,
        BODY,
    );

    // Subtle blue light spill bevel right before the rear RGB ring
    model.patch(48, 4, LED_HALO, Material::Satin, BODY, |u, v| {
        let (s, c) = (u * TAU).sin_cos();
        let x = lerp(1.51, 1.56, v);
        let r = lerp(0.546, 0.548, v);
        [x, r * rounded(c, 0.52), r * rounded(s, 0.52)]
    });

    // 3. Sleek glowing electric cyan-blue RGB perimeter ring framing the rear endcap!
    model.patch(56, 12, LED_BLUE, Material::Emissive, BODY, |u, v| {
        let (s, c) = (u * TAU).sin_cos();
        let (a, b) = (v * TAU).sin_cos();
        let tube = 0.026;
        let ry = 0.538 + tube * b;
        let rz = 0.538 + tube * b;
        [
            1.582 + tube * 1.15 * a,
            ry * rounded(c, 0.52),
            rz * rounded(s, 0.52),
        ]
    });

    // 4. Clean white rear endcap plate with soft cool-blue ambient bounce inside the LED ring
    model.x_capsule(
        1.56,
        1.625,
        0.516,
        0.516,
        0.52,
        0.02,
        0.035,
        REAR_CAP,
        Material::Satin,
        BODY,
    );

    // 5. THREE white cylindrical rotary knobs lined up on the facing (+y) side panel!
    for &kx in &[0.39_f32, 0.84, 1.27] {
        // Delicate narrow shadow ring around each knob base (clean, not heavy!)
        model.patch(36, 4, KNOB_RING, Material::Matte, BODY, |u, v| {
            let (s, c) = (u * TAU).sin_cos();
            let r = lerp(0.148, 0.168, v);
            [kx + r * c, 0.547, r * s]
        });
        // Subtle tiny icon/arc dial marks above and below each knob
        for &ang in &[-2.1_f32, -1.57, -1.04, 1.04, 1.57, 2.1] {
            let (s, c) = ang.sin_cos();
            model.oval(
                [kx + 0.215 * c, 0.548, 0.215 * s],
                [0.011, 0.006, 0.011],
                0.7,
                KNOB_TICK,
                Material::Matte,
                BODY,
            );
        }
        // White cylindrical rotary knob itself
        model.y_knob(
            kx,
            0.0,
            0.545,
            0.160,
            0.148,
            KNOB_WHITE,
            Material::Satin,
            BODY,
        );
    }

    // 6. Smooth CNC-bent white Z-shaped metal mounting bracket underneath the mic!
    let bracket_spine = [
        ([-0.24, 0.0, -0.48], 0.155, 0.052),
        ([-0.24, 0.0, -0.92], 0.155, 0.052),
        ([-0.23, 0.0, -1.00], 0.155, 0.052),
        ([-0.19, 0.0, -1.07], 0.155, 0.052),
        ([0.04, 0.0, -1.30], 0.155, 0.052),
        ([0.09, 0.0, -1.37], 0.155, 0.052),
        ([0.11, 0.0, -1.45], 0.155, 0.052),
        ([0.11, 0.0, -1.62], 0.155, 0.052),
    ];
    model.swept_strip(&bracket_spine, 0.42, ARM_WHITE, Material::Satin, BODY);

    // Small mounting pivot block where the bracket joins the underside of the mic
    model.oval(
        [-0.24, 0.0, -0.56],
        [0.18, 0.20, 0.09],
        0.48,
        ARM_WHITE,
        Material::Satin,
        BODY,
    );

    // White cylindrical swivel collar at the bottom of the Z-bracket
    model.patch(36, 16, BODY_WHITE, Material::Satin, BODY, |u, v| {
        let (s, c) = (u * TAU).sin_cos();
        let (z, r) = if v < 0.15 {
            let t = v / 0.15;
            (lerp(-1.55, -1.58, t), 0.175 * t.sqrt())
        } else if v > 0.85 {
            let t = (1. - v) / 0.15;
            (lerp(-1.90, -1.87, t), 0.175 * t.sqrt())
        } else {
            let t = (v - 0.15) / 0.70;
            (lerp(-1.58, -1.87, t), 0.175)
        };
        [0.11 + r * c, r * s, z]
    });

    // Lower gray boom-arm mount barrel / clamp collar below the white swivel
    model.patch(36, 16, CLAMP_GRAY, Material::Matte, BODY, |u, v| {
        let (s, c) = (u * TAU).sin_cos();
        let (z, r) = if v < 0.15 {
            let t = v / 0.15;
            (lerp(-1.86, -1.90, t), 0.23 * t.sqrt())
        } else if v > 0.85 {
            let t = (1. - v) / 0.15;
            (lerp(-2.22, -2.18, t), 0.23 * t.sqrt())
        } else {
            let t = (v - 0.15) / 0.70;
            (lerp(-1.90, -2.18, t), 0.23)
        };
        [0.08 + r * c, r * s, z]
    });
    // Dark clamp ring accent
    model.oval(
        [-0.08, 0.0, -2.04],
        [0.14, 0.20, 0.17],
        0.52,
        CLAMP_DARK,
        Material::Matte,
        BODY,
    );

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
    // Tuned 3/4 hero camera angles per device
    let (yaw, tilt, scale): (f32, f32, f32) = if is_mouse {
        (-0.76, 0.74, 68.)
    } else if mic {
        (0.36, 1.38, 63.)
    } else {
        (-0.72, 1.30, 58.)
    };

    for i in 0..9 {
        p.add(egui::epaint::EllipseShape::filled(
            pos2(r.center().x, r.bottom() - if is_mouse { 36. } else { 22. }),
            vec2(88. + i as f32 * 6., 4.5 + i as f32 * 1.4),
            Color32::from_black_alpha(20),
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
        let fit_h = 244. / bounds.height().max(0.01);
        let fit_w = 336. / bounds.width().max(0.01);
        let scale = scale.min(fit_h).min(fit_w) * samples as f32;
        let origin =
            pos2(size[0] as f32 * 0.5, size[1] as f32 * 0.5) - bounds.center().to_vec2() * scale;
        let cam = Camera::new(origin, scale, yaw + angle.x, tilt + angle.y, 14.);
        let surface = model.render(cam, selected, size);
        let display_image = if samples == 2 {
            surface.downsample_2x()
        } else {
            surface.image
        };
        let texture = ui
            .ctx()
            .load_texture("device", display_image, egui::TextureOptions::LINEAR);
        *cache = Some(Rendered {
            mic,
            angle: *angle,
            selected,
            samples,
            texture,
            parts: surface.parts,
            parts_size: size,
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
            let [w, h] = cached.parts_size;
            if xy.x < 0. || xy.y < 0. || xy.x >= w as f32 || xy.y >= h as f32 {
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
