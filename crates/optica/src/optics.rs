use crate::{Aperture, ImagePlane, Mount, Shutter};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul};

pub const WAVES: [f64; 3] = [486.13, 587.56, 656.27];
pub const D: f64 = WAVES[1];
pub type Answer<T> = Result<T, String>;
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub enum Glass {
    #[serde(rename = "N-BK7")]
    Bk7,
    #[serde(rename = "N-F2")]
    F2,
    #[serde(rename = "N-SF11")]
    Sf11,
}
pub const GLASSES: [Glass; 3] = [Glass::Bk7, Glass::F2, Glass::Sf11];
impl Glass {
    // SCHOTT Sellmeier coefficients. Wavelength input nm, formula uses µm.
    pub fn index(self, nm: f64) -> f64 {
        let (b, c) = match self {
            Self::Bk7 => (
                [1.03961212, 0.231792344, 1.01046945],
                [0.00600069867, 0.0200179144, 103.560653],
            ),
            Self::F2 => (
                [1.39757037, 0.159201403, 1.2686543],
                [0.00995906143, 0.0546931752, 119.248346],
            ),
            Self::Sf11 => (
                [1.73759695, 0.313747346, 1.89878101],
                [0.013188707, 0.0623068142, 155.23629],
            ),
        };
        let l = (nm * 0.001).powi(2);
        (1. + (0..3).map(|i| b[i] * l / (l - c[i])).sum::<f64>()).sqrt()
    }
    pub fn abbe(self) -> f64 {
        (self.index(D) - 1.) / (self.index(WAVES[0]) - self.index(WAVES[2]))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Face {
    /// Signed radius in mm. Zero means plane.
    pub radius: f64,
    #[serde(default)]
    pub conic: f64,
    /// Fourth-order aspheric coefficient in mm^-3.
    #[serde(default)]
    pub a4: f64,
}
impl Face {
    pub fn new(radius: f64) -> Self {
        Self {
            radius,
            conic: 0.,
            a4: 0.,
        }
    }
    fn curvature(&self) -> f64 {
        if self.radius == 0. {
            0.
        } else {
            1. / self.radius
        }
    }
    // Sag and (dz/dr)/r, including the limit at the vertex.
    fn profile(&self, r2: f64) -> (f64, f64) {
        let c = self.curvature();
        let q = (1. - (1. + self.conic) * c * c * r2).sqrt();
        (
            c * r2 / (1. + q) + self.a4 * r2 * r2,
            c / q + 4. * self.a4 * r2,
        )
    }
    pub fn sag(&self, r: f64) -> f64 {
        self.profile(r * r).0
    }
    // Conservative bounds. The conic and fourth-order terms are each monotonic in r.
    pub(crate) fn sag_bounds(&self, r: f64) -> (f64, f64) {
        let a4 = self.a4 * r.powi(4);
        let conic = self.sag(r) - a4;
        (conic.min(0.) + a4.min(0.), conic.max(0.) + a4.max(0.))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lens {
    pub id: u32,
    pub front: Face,
    pub rear: Face,
    pub thickness: f64,
    pub diameter: f64,
    pub gap: f64,
    pub glass: Glass,
}
impl Lens {
    pub(crate) fn paraxial(&self, (mut y, mut u): (f64, f64), nm: f64) -> (f64, f64) {
        let n = self.glass.index(nm);
        u -= (n - 1.) * self.front.curvature() * y;
        y += self.thickness * u / n;
        u -= (1. - n) * self.rear.curvature() * y;
        (y, u)
    }

    pub fn new(
        id: u32,
        r: [f64; 2],
        thickness: f64,
        diameter: f64,
        gap: f64,
        glass: Glass,
    ) -> Self {
        Self {
            id,
            front: Face::new(r[0]),
            rear: Face::new(r[1]),
            thickness,
            diameter,
            gap,
            glass,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub focal_length: f64,
    pub f_number: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub schema_version: String,
    pub name: String,
    pub target: Target,
    pub lenses: Vec<Lens>,
    pub pupil_mm: f64,
    pub field_deg: f64,
    pub defocus_mm: f64,
    pub enabled: [bool; 3],
    #[serde(default)]
    pub aperture: Option<Aperture>,
    #[serde(default)]
    pub shutter: Shutter,
    #[serde(default)]
    pub image_plane: ImagePlane,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mount: Option<Mount>,
}
impl Document {
    pub fn preset(n: usize) -> Self {
        use Glass::*;
        let (name, mut lenses) = match n {
            1 => (
                "Classic Singlet",
                vec![Lens::new(1, [50., -50.], 7., 28., 3., Bk7)],
            ),
            2 => (
                "Air Doublet",
                vec![
                    Lens::new(1, [30., -25.], 9., 26., 2., Bk7),
                    Lens::new(2, [-27., -150.], 4., 24., 3., F2),
                ],
            ),
            _ => (
                "Studio Triplet",
                vec![
                    Lens::new(1, [25., -56.885], 9., 32., 6., Bk7),
                    Lens::new(2, [-24., 24.877], 3., 26., 6., F2),
                    Lens::new(3, [24.539, -30.895], 8., 28., 3., Bk7),
                ],
            ),
        };
        if lenses.len() == 3 {
            lenses[0].front.a4 = -0.000002971;
        }
        Self {
            schema_version: "1.0".into(),
            name: name.into(),
            target: Target {
                focal_length: 50.,
                f_number: 2.8,
            },
            lenses,
            pupil_mm: 18.,
            field_deg: 0.,
            defocus_mm: match n {
                1 => -1.8,
                2 => -2.9,
                _ => 0.056,
            },
            enabled: [true; 3],
            aperture: None,
            shutter: Shutter::default(),
            image_plane: ImagePlane::default(),
            mount: None,
        }
    }
    pub fn validate(&self) -> Answer<()> {
        if self.schema_version != "1.0"
            || self.name.trim().is_empty()
            || self.name.len() > 120
            || !(1..=12).contains(&self.lenses.len())
        {
            return Err("document".into());
        }
        if !(0.1..=300.).contains(&self.pupil_mm)
            || self.pupil_mm > self.lenses[0].diameter
            || !(0.01..=2000.).contains(&self.target.focal_length)
            || !(0.5..=64.).contains(&self.target.f_number)
            || !(-30.0..=30.).contains(&self.field_deg)
            || !(-100.0..=100.).contains(&self.defocus_mm)
            || !self.enabled.contains(&true)
        {
            return Err("range".into());
        }
        for (i, l) in self.lenses.iter().enumerate() {
            if self.lenses[..i].iter().any(|o| o.id == l.id)
                || l.id == 0
                || l.id > 1_000_000
                || !(0.1..=300.).contains(&l.diameter)
                || !(0.05..=300.).contains(&l.thickness)
                || !(0.0..=500.).contains(&l.gap)
            {
                return Err("range".into());
            }
            for f in [&l.front, &l.rear] {
                if !(0.0..=1e7).contains(&f.radius.abs())
                    || !(0.0..=100.).contains(&f.conic.abs())
                    || !(0.0..=0.01).contains(&f.a4.abs())
                {
                    return Err("range".into());
                }
                let (s, p) = f.profile((l.diameter / 2.).powi(2));
                if !s.is_finite() || s.abs() > 300. || !p.is_finite() {
                    return Err("radius".into());
                }
            }
            for j in 0..=64 {
                let r = l.diameter * 0.5 * j as f64 / 64.;
                if l.thickness + l.rear.sag(r) - l.front.sag(r) < 0.01 {
                    return Err("cross".into());
                }
                if let Some(next) = self.lenses.get(i + 1) {
                    let y = r.min(next.diameter / 2.);
                    if l.gap + next.front.sag(y) - l.rear.sag(y) < -1e-8 {
                        return Err("cross".into());
                    }
                }
            }
        }
        self.validate_camera()
    }
    pub fn waves(&self) -> impl Iterator<Item = (usize, f64)> + '_ {
        WAVES
            .into_iter()
            .enumerate()
            .filter(|(i, _)| self.enabled[*i])
    }
    pub fn length(&self) -> f64 {
        self.lenses.iter().map(|l| l.thickness + l.gap).sum::<f64>()
            - self.lenses.last().unwrap().gap
    }
    pub fn paraxial(&self, nm: f64) -> (f64, f64) {
        let (mut y, mut u) = (1., 0.);
        for (i, l) in self.lenses.iter().enumerate() {
            (y, u) = l.paraxial((y, u), nm);
            if i + 1 < self.lenses.len() {
                y += l.gap * u
            }
        }
        (-1. / u, -y / u)
    }
    pub fn image(&self) -> f64 {
        let b = self.paraxial(D).1;
        self.length()
            + if b.is_finite() && b > 0. && b < 5000. {
                b + self.defocus_mm
            } else {
                30. + self.defocus_mm
            }
    }
    pub fn focused(&self) -> bool {
        let (e, b) = self.paraxial(D);
        e > 0. && e.is_finite() && b > 0. && b < 5000. && b + self.defocus_mm > 0.
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct V {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}
impl Add for V {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self {
            x: self.x + b.x,
            y: self.y + b.y,
            z: self.z + b.z,
        }
    }
}
impl Mul<f64> for V {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        Self {
            x: self.x * k,
            y: self.y * k,
            z: self.z * k,
        }
    }
}
impl V {
    pub fn dot(self, b: Self) -> f64 {
        self.x * b.x + self.y * b.y + self.z * b.z
    }
    pub fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }
    fn unit(self) -> Self {
        self * (1. / self.norm())
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Ray {
    pub p: V,
    pub dir: V,
    pub optical_path: f64,
    pub transmission: f64,
    pub points: Vec<V>,
}
impl Ray {
    pub fn at(&self, z: f64) -> V {
        self.p + self.dir * ((z - self.p.z) / self.dir.z)
    }
    fn refract(&mut self, face: &Face, z: f64, ap: f64, n: [f64; 2], record: bool) -> Option<()> {
        let mut t = (z - self.p.z) / self.dir.z;
        for _ in 0..20 {
            let p = self.p + self.dir * t;
            let (s, k) = face.profile(p.x * p.x + p.y * p.y);
            let residual = p.z - z - s;
            let normal = V {
                x: -k * p.x,
                y: -k * p.y,
                z: 1.,
            };
            if !residual.is_finite() || !k.is_finite() {
                return None;
            }
            if residual.abs() < 1e-10 {
                if p.x * p.x + p.y * p.y > ap * ap + 1e-8 || t < -1e-8 {
                    return None;
                }
                let norm = normal.unit();
                let ci = norm.dot(self.dir);
                let eta = n[0] / n[1];
                let ct = (1. - eta * eta * (1. - ci * ci)).sqrt();
                if ci <= 0. || !ct.is_finite() {
                    return None;
                }
                let rs = (eta * ci - ct) / (eta * ci + ct);
                let rp = (ci - eta * ct) / (ci + eta * ct);
                self.transmission *= 1. - (rs * rs + rp * rp) * 0.5;
                self.dir = (self.dir * eta + norm * (ct - eta * ci)).unit();
                if self.dir.z <= 1e-7 {
                    return None;
                }
                self.optical_path += t * n[0];
                self.p = p;
                if record {
                    self.points.push(p)
                }
                return Some(());
            }
            t -= residual / normal.dot(self.dir);
        }
        None
    }
}
impl Document {
    pub fn trace(&self, x: f64, y: f64, field: f64, nm: f64, record: bool) -> Option<Ray> {
        if self.mount.is_none() && self.shutter.plane.is_none() {
            return self.trace_optics(x, y, field, nm, record);
        }
        let mut ray = self.trace_optics(x, y, field, nm, true)?;
        if ray
            .mechanical_block(self.mechanical_planes(self.image()), x, y, field)
            .is_some()
        {
            return None;
        }
        if !record {
            ray.points.clear();
        }
        Some(ray)
    }

    pub(crate) fn trace_optics(
        &self,
        x: f64,
        y: f64,
        field: f64,
        nm: f64,
        record: bool,
    ) -> Option<Ray> {
        let (sin, cos) = field.to_radians().sin_cos();
        let dir = V {
            x: 0.,
            y: sin,
            z: cos,
        };
        let start = V { x, y, z: 0. } + dir * (-500.);
        let mut ray = Ray {
            p: start,
            dir,
            points: vec![],
            optical_path: -500.,
            transmission: 1.,
        };
        let stop = self.stop_plane();
        let after_lens = self.aperture.as_ref().and_then(|a| a.after_lens);
        if let Some(stop) = stop.filter(|_| after_lens.is_none()) {
            ray.pass_stop(stop, record)?;
        }
        let mut z = 0.;
        for l in &self.lenses {
            let n = l.glass.index(nm);
            ray.refract(&l.front, z, l.diameter / 2., [1., n], record)?;
            z += l.thickness;
            ray.refract(&l.rear, z, l.diameter / 2., [n, 1.], record)?;
            if let Some(stop) = stop.filter(|_| after_lens == Some(l.id)) {
                ray.pass_stop(stop, record)?;
            }
            z += l.gap;
        }
        Some(ray)
    }
}

impl Ray {
    fn pass_stop(&mut self, stop: crate::camera::StopPlane, record: bool) -> Option<()> {
        let hit = self.at(stop.z);
        if hit.x.hypot(hit.y) > stop.radius || hit.z < self.p.z - 1e-8 {
            return None;
        }
        self.optical_path += (stop.z - self.p.z) / self.dir.z;
        self.p = hit;
        if record {
            self.points.push(hit);
        }
        Some(())
    }
}
