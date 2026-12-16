use crate::*;
use serde::{Deserialize, Serialize};
use std::{f64::consts::TAU, fmt::Write};
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub grid: bool,
    pub rays: bool,
    pub angle: f64,
    pub zoom: f64,
    pub light: bool,
}
impl Default for View {
    fn default() -> Self {
        Self {
            grid: true,
            rays: true,
            angle: 0.,
            zoom: 1.,
            light: false,
        }
    }
}
#[derive(Serialize, Clone)]
pub struct Layout {
    pub centers: Vec<f64>,
    pub handles: Vec<LensHandles>,
    pub scale: f64,
    pub origin: f64,
}
#[derive(Serialize, Clone)]
pub struct LensHandles {
    pub position: Point,
    pub diameter: Point,
    pub thickness: Point,
    pub outline: Vec<Point>,
}
type Point = [f64; 2];
type Color = [u8; 4];
pub struct Scene {
    pub width: f64,
    pub height: f64,
    pub bg: Color,
    pub layout: Layout,
    pub lines: Vec<(Vec<Point>, Color, f64)>,
    pub controls: Vec<(Vec<Point>, Color, f64)>,
    pub glass: Vec<(Vec<[Point; 2]>, bool)>,
}
const COLORS: [Color; 3] = [[52, 130, 255, 240], [38, 223, 113, 230], [255, 77, 88, 236]];
pub const STOPS: [(f32, [u8; 3]); 7] = [
    (0., [128, 216, 255]),
    (0.045, [49, 134, 197]),
    (0.21, [21, 64, 101]),
    (0.5, [11, 31, 53]),
    (0.79, [21, 64, 101]),
    (0.955, [49, 134, 197]),
    (1., [128, 216, 255]),
];
impl Scene {
    pub fn new(d: &Document, view: View, selected: usize, width: f64, height: f64) -> Self {
        Self::with_reference(d, d, view, selected, width, height, 0.)
    }

    pub(crate) fn with_reference(
        d: &Document,
        reference: &Document,
        view: View,
        selected: usize,
        width: f64,
        height: f64,
        shift: f64,
    ) -> Self {
        let (s, c) = view.angle.clamp(-65., 65.).to_radians().sin_cos();
        let max_r = reference
            .lenses
            .iter()
            .map(|l| l.diameter * 0.5)
            .fold(0., f64::max);
        let image = d.image();
        let mechanics = d.mechanical_planes(image);
        let reference_image = reference.image();
        let reference_mechanics = reference.mechanical_planes(reference_image);
        let hardware_radius = reference_mechanics
            .iter()
            .flatten()
            .map(|p| p.opening.half_size()[1] + 4.)
            .fold(0., f64::max);
        let [image_x, image_y] = d.image_plane.size().map(|dimension| dimension / 2.);
        let stop = d.stop_plane();
        let stop_edge = stop.map_or(0., |stop| (stop.radius + 2.).max(max_r));
        let reference_stop = reference.stop_plane();
        let reference_edge = reference_stop.map_or(0., |stop| (stop.radius + 2.).max(max_r));
        let left = reference_stop
            .map_or(0., |stop| stop.z * c)
            .min(-max_r * s.abs())
            .min(reference_image * c - image_x * s.abs());
        let (left, right) = reference_mechanics.iter().flatten().fold(
            (
                left,
                (reference.length() * c + max_r * s.abs())
                    .max(reference_image * c + image_x * s.abs()),
            ),
            |(left, right), p| {
                let extent = p.opening.half_size()[0] * s.abs();
                (left.min(p.z * c - extent), right.max(p.z * c + extent))
            },
        );
        let scale = (width * 0.78 / (right - left).max(1.))
            .min(height * 0.44 / max_r.max(image_y).max(reference_edge).max(hardware_radius))
            * view.zoom.clamp(0.25, 5.);
        let origin = width * 0.58 - (left + right) * scale / 2. + shift * scale * c;
        let pt =
            |z: f64, y: f64, x: f64| [origin + scale * (z * c + x * s), height / 2. - y * scale];
        let mut sc = Self {
            width,
            height,
            bg: if view.light {
                [241, 246, 251, 255]
            } else {
                [7, 11, 16, 255]
            },
            layout: Layout {
                scale: scale * c,
                origin,
                centers: vec![],
                handles: vec![],
            },
            lines: vec![],
            controls: vec![],
            glass: vec![],
        };
        if view.grid {
            let color = if view.light {
                [201, 215, 228, 255]
            } else {
                [24, 34, 45, 255]
            };
            for i in -200..=200 {
                let x = origin % 24. + 24. * i as f64;
                let y = height / 2. + 24. * i as f64;
                if x >= 0. && x <= width {
                    sc.lines.push((vec![[x, 0.], [x, height]], color, 0.7))
                }
                if y >= 0. && y <= height {
                    sc.lines.push((vec![[0., y], [width, y]], color, 0.7))
                }
            }
        }
        for j in 0..=(width / 12.) as i32 {
            let x = j as f64 * 12.;
            sc.lines.push((
                vec![[x, height / 2.], [x + 6., height / 2.]],
                [153, 167, 183, 210],
                1.,
            ))
        }
        let mut z = 0.;
        for (i, l) in d.lenses.iter().enumerate() {
            sc.layout.centers.push(pt(z + l.thickness / 2., 0., 0.)[0]);
            let ap = l.diameter / 2.;
            if view.angle == 0. {
                let position = pt(z + l.thickness / 2., 0., 0.);
                let top = (l.front.sag(ap) + l.thickness + l.rear.sag(ap)) / 2.;
                let mut diameter = pt(z + top, ap, 0.);
                diameter[1] = (diameter[1] - 8.).max(8.);
                let y = ap * 0.52;
                let mut thickness = pt(z + l.thickness + l.rear.sag(y), y, 0.);
                thickness[0] += 8.;
                sc.layout.handles.push(LensHandles {
                    position,
                    diameter,
                    thickness,
                    outline: vec![],
                });
            }
            let color = if i == selected {
                [148, 224, 255, 255]
            } else {
                [95, 184, 237, 255]
            };
            let mut rows = vec![];
            for j in 0..=128 {
                let y = ap * (j as f64 / 64. - 1.);
                let span = (ap * ap - y * y).max(0.).sqrt();
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                // Orthographic projection of a solid of revolution, sampled along the chord.
                let samples = if s == 0. { 1 } else { 48 };
                for t in 0..=samples {
                    let x = if s == 0. {
                        0.
                    } else {
                        span * (2. * t as f64 / samples as f64 - 1.)
                    };
                    let r = x.hypot(y);
                    lo = lo.min(pt(z + l.front.sag(r), y, x)[0]);
                    hi = hi.max(pt(z + l.thickness + l.rear.sag(r), y, x)[0]);
                }
                let h = pt(0., y, 0.)[1];
                rows.push([[lo, h], [hi, h]])
            }
            let mut edge: Vec<_> = rows
                .iter()
                .map(|p| p[0])
                .chain(rows.iter().rev().map(|p| p[1]))
                .collect();
            if let Some(handles) = sc.layout.handles.get_mut(i) {
                handles.outline = rows
                    .iter()
                    .step_by(8)
                    .map(|row| row[0])
                    .chain(rows.iter().rev().step_by(8).map(|row| row[1]))
                    .collect();
            }
            edge.push(edge[0]);
            sc.lines
                .push((edge, color, if i == selected { 1.6 } else { 1.15 }));
            sc.glass.push((rows, i == selected));
            if s != 0. {
                for (side, f) in [(0., &l.front), (l.thickness, &l.rear)] {
                    for k in 1..=9 {
                        let r = ap * k as f64 / 9.;
                        let ring = (0..=96)
                            .map(|m| {
                                let (a, b) = (TAU * m as f64 / 96.).sin_cos();
                                pt(z + side + f.sag(r), a * r, b * r)
                            })
                            .collect();
                        sc.lines
                            .push((ring, [123, 203, 255, if k == 9 { 220 } else { 64 }], 0.85))
                    }
                }
            }
            z += l.thickness + l.gap;
        }
        if view.rays {
            for (j, nm) in d.waves() {
                let (diameter, center) = d.pupil_footprint(nm, d.field_deg);
                // Interlace pupil samples so close wavelengths remain individually visible.
                for k in [-3i32, -2, -1, 1, 2, 3] {
                    let h = center + diameter * 0.5 * (k as f64 / 3.3 + (1. - j as f64) * 0.053);
                    if let Some(ray) = d.trace_optics(0., h, d.field_deg, nm, true) {
                        let blocked = ray.mechanical_block(mechanics, 0., h, d.field_deg);
                        let end = blocked.map_or(image, |(_, hit)| hit.z);
                        let start = (-origin / (scale * c) - 50.)
                            .min(ray.points.first().map_or(0., |p| p.z).min(end) - 1.);
                        let mut line =
                            vec![pt(start, h + start * d.field_deg.to_radians().tan(), 0.)];
                        line.extend(
                            ray.points
                                .iter()
                                .filter(|p| p.z <= end)
                                .map(|p| pt(p.z, p.y, p.x)),
                        );
                        if let Some((_, hit)) = blocked {
                            line.push(pt(hit.z, hit.y, hit.x));
                        } else if image >= ray.p.z {
                            let p = ray.at(image);
                            if d.image_plane.contains(p) {
                                line.push(pt(image, p.y, p.x));
                            } else {
                                let [r, g, b, _] = COLORS[j];
                                sc.lines.push((
                                    vec![pt(ray.p.z, ray.p.y, ray.p.x), pt(image, p.y, p.x)],
                                    [r, g, b, 95],
                                    0.85,
                                ));
                            }
                        }
                        sc.lines.push((line, COLORS[j], 1.12));
                    }
                }
            }
        }
        let hardware_colors = if view.light {
            [[51, 101, 160, 255], [150, 49, 110, 255]]
        } else {
            [[98, 173, 250, 255], [233, 120, 190, 255]]
        };
        for (i, plane) in mechanics.into_iter().enumerate() {
            if let Some(plane) = plane {
                let [half_width, half_height] = plane.opening.half_size();
                let edge_len = 4.;
                for sign in [-1., 1.] {
                    sc.lines.push((
                        vec![
                            pt(plane.z, sign * half_height, 0.),
                            pt(plane.z, sign * (half_height + edge_len), 0.),
                        ],
                        hardware_colors[i],
                        2.2,
                    ));
                }
                if view.angle != 0. {
                    let outline = match plane.opening {
                        Opening::Circle { .. } => (0..=64)
                            .map(|j| {
                                let (sin, cos) = (TAU * j as f64 / 64.).sin_cos();
                                pt(plane.z, half_height * sin, half_width * cos)
                            })
                            .collect(),
                        Opening::Rectangle { .. } => {
                            [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.], [-1., -1.]]
                                .map(|[x, y]| pt(plane.z, y * half_height, x * half_width))
                                .to_vec()
                        }
                    };
                    sc.lines.push((outline, hardware_colors[i], 1.1));
                }
            }
        }
        if let Some(stop) = stop {
            let color = if view.light {
                [147, 86, 13, 255]
            } else {
                [255, 190, 96, 255]
            };
            for side in [-1., 1.] {
                sc.lines.push((
                    vec![
                        pt(stop.z, side * stop.radius, 0.),
                        pt(stop.z, side * stop_edge, 0.),
                    ],
                    color,
                    2.3,
                ));
            }
        }
        let frame = if s == 0. {
            vec![pt(image, -image_y, 0.), pt(image, image_y, 0.)]
        } else {
            [
                [-image_x, -image_y],
                [-image_x, image_y],
                [image_x, image_y],
                [image_x, -image_y],
                [-image_x, -image_y],
            ]
            .map(|[x, y]| pt(image, y, x))
            .to_vec()
        };
        sc.lines.push((
            frame,
            if view.light {
                [41, 55, 71, 255]
            } else {
                [224, 240, 255, 255]
            },
            2.2,
        ));
        if let Some(handles) = sc.layout.handles.get(selected) {
            let color = if view.light {
                [28, 79, 132, 255]
            } else {
                [204, 231, 255, 255]
            };
            for (handle, vertical) in [(handles.diameter, true), (handles.thickness, false)] {
                let [x, y] = handle;
                let point = |a: f64, b: f64| {
                    if vertical {
                        [x + b, y + a]
                    } else {
                        [x + a, y + b]
                    }
                };
                for path in [
                    vec![point(-6., 0.), point(6., 0.)],
                    vec![point(-3., -3.), point(-6., 0.), point(-3., 3.)],
                    vec![point(3., -3.), point(6., 0.), point(3., 3.)],
                ] {
                    sc.controls.push((path, color, 1.3));
                }
            }
        }
        sc
    }
    pub fn svg(&self) -> String {
        self.render_svg(&[])
    }
    pub fn editor_svg(&self) -> String {
        self.render_svg(&self.controls)
    }
    fn render_svg(&self, controls: &[(Vec<Point>, Color, f64)]) -> String {
        let mut out = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}"><rect width="100%" height="100%" fill="rgb({},{},{})"/><defs><linearGradient id="g">"#,
            self.width, self.height, self.bg[0], self.bg[1], self.bg[2]
        );
        for (t, [r, g, b]) in STOPS {
            write!(out, r#"<stop offset="{t}" stop-color="rgb({r},{g},{b})"/>"#).unwrap()
        }
        out.push_str("</linearGradient></defs>");
        for (rows, _) in &self.glass {
            for pair in rows.windows(2) {
                let [[x, y], [u, _]] = pair[0];
                let [[v, w], [p, _]] = pair[1];
                write!(
                    out,
                    r##"<path fill="url(#g)" d="M{x:.2} {y:.2} H{u:.2} L{p:.2} {:.2} H{v:.2}Z"/>"##,
                    w - 0.65
                )
                .unwrap();
            }
        }
        for (line, [r, g, b, a], width) in self.lines.iter().chain(controls) {
            write!(out,r#"<polyline fill="none" stroke="rgb({r},{g},{b})" opacity="{:.3}" stroke-width="{width}" points=""#, *a as f32/255.).unwrap();
            for [x, y] in line {
                write!(out, "{x:.2},{y:.2} ").unwrap()
            }
            out.push_str("\"/>")
        }
        out.push_str("</svg>");
        out
    }
}
