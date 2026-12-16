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
    pub scale: f64,
    pub origin: f64,
}
type Point = [f64; 2];
type Color = [u8; 4];
pub struct Scene {
    pub width: f64,
    pub height: f64,
    pub bg: Color,
    pub layout: Layout,
    pub lines: Vec<(Vec<Point>, Color, f64)>,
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
        let (s, c) = view.angle.clamp(-65., 65.).to_radians().sin_cos();
        let max_r = d.lenses.iter().map(|l| l.diameter * 0.5).fold(0., f64::max);
        let image = d.image();
        let end = (d.length() + max_r * s.abs()).max(image).max(1.);
        let scale = ((width * 0.72 / (end * c + max_r * s.abs())).min((height * 0.45) / max_r))
            * view.zoom.clamp(0.25, 5.);
        let origin = width * 0.59 - end * scale * c / 2.;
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
            },
            lines: vec![],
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
                // Interlace pupil samples so close wavelengths remain individually visible.
                for k in [-3i32, -2, -1, 1, 2, 3] {
                    let h = d.pupil_mm * 0.5 * (k as f64 / 3.3 + (1. - j as f64) * 0.053);
                    if let Some(ray) = d.trace(0., h, d.field_deg, nm, true) {
                        let start = -origin / (scale * c) - 50.;
                        let mut line =
                            vec![pt(start, h + start * d.field_deg.to_radians().tan(), 0.)];
                        line.extend(ray.points.iter().map(|p| pt(p.z, p.y, p.x)));
                        if image >= ray.p.z {
                            let p = ray.at(image);
                            line.push(pt(image, p.y, p.x))
                        }
                        sc.lines.push((line, COLORS[j], 1.12));
                    }
                }
            }
        }
        let h = max_r * 0.38;
        sc.lines.push((
            vec![pt(image, -h, 0.), pt(image, h, 0.)],
            if view.light {
                [41, 55, 71, 255]
            } else {
                [224, 240, 255, 255]
            },
            2.2,
        ));
        sc
    }
    pub fn svg(&self) -> String {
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
        for (line, [r, g, b, a], width) in &self.lines {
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
