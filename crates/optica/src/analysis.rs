use crate::*;
use serde::Serialize;
use std::f64::consts::TAU;

#[derive(Serialize, Clone, Debug)]
pub struct Metrics {
    pub efl: f64,
    pub bfl: f64,
    pub f_number: f64,
    pub effective_pupil_mm: f64,
    pub exposure_ev: Option<f64>,
    pub captured: usize,
    pub image_size_mm: [f64; 2],
    pub image_field_deg: Option<[f64; 2]>,
    pub power: f64,
    pub rms: Option<f64>,
    pub transmission: f64,
    pub passed: usize,
    pub launched: usize,
    pub focused: bool,
    pub mechanical_clearance: MechanicalClearance,
    pub mount_blocked: usize,
    pub shutter_blocked: usize,
}
#[derive(Serialize, Clone, Debug)]
pub struct Spot {
    pub angle: f64,
    pub dots: Vec<(usize, f64, f64)>,
    pub rms: Option<f64>,
    pub throughput: f64,
    pub captured: usize,
    pub launched: usize,
    pub mechanical_blocked: [usize; 2],
}
#[derive(Serialize, Clone, Debug)]
pub struct Analysis {
    pub metrics: Metrics,
    pub spots: Vec<Spot>,
    pub mtf: [Vec<f64>; 3],
    pub limit: f64,
    pub chromatic: Vec<(f64, f64)>,
}
impl Document {
    pub fn spot(&self, field: f64, count: usize) -> Spot {
        let mut dots = Vec::new();
        let mut energy = 0.;
        let mut captured = 0;
        let z = self.image();
        let planes = self.mechanical_planes(z);
        let record = planes.iter().any(Option::is_some);
        let mut mechanical_blocked = [0, 0];
        let pupils = WAVES.map(|nm| self.pupil_footprint(nm, field));
        for i in 0..count {
            // Equal area Fibonacci spiral, uniform weighting at the entrance pupil.
            let rho = ((i as f64 + 0.5) / count as f64).sqrt() * 0.5;
            let (a, b) = (i as f64 * 2.399963229728653).sin_cos();
            for (j, nm) in self.waves() {
                let (diameter, center) = pupils[j];
                let r = diameter * rho;
                let (x, y) = (a * r, center + b * r);
                if let Some(ray) = self.trace_optics(x, y, field, nm, record) {
                    if z < ray.p.z {
                        continue;
                    }
                    if let Some((index, _)) = ray.mechanical_block(planes, x, y, field) {
                        mechanical_blocked[index] += 1;
                        continue;
                    }
                    let p = ray.at(z);
                    captured += usize::from(self.image_plane.contains(p));
                    dots.push((j, p.x * 1000., p.y * 1000.));
                    energy += ray.transmission;
                }
            }
        }
        let n = dots.len() as f64;
        let mean = dots
            .iter()
            .fold((0., 0.), |(x, y), (_, a, b)| (x + a / n, y + b / n));
        let mut sum = 0.;
        for (_, x, y) in &mut dots {
            *x -= mean.0;
            *y -= mean.1;
            sum += *x * *x + *y * *y;
        }
        let launched = count * self.waves().count();
        Spot {
            angle: field,
            dots,
            rms: (n > 0.).then(|| (sum / n).sqrt()),
            throughput: if launched == 0 {
                0.
            } else {
                energy / launched as f64
            },
            captured,
            launched,
            mechanical_blocked,
        }
    }
    pub fn metrics(&self, s: &Spot) -> Metrics {
        let (efl, bfl) = self.paraxial(D);
        let effective_pupil_mm = self.effective_pupil_mm(D);
        let f_number = efl.abs() / effective_pupil_mm;
        let image_size_mm = self.image_plane.size();
        let focused = self.focused();
        Metrics {
            efl,
            bfl,
            f_number,
            effective_pupil_mm,
            exposure_ev: focused.then(|| self.shutter.ev(f_number)).flatten(),
            captured: s.captured,
            image_size_mm,
            image_field_deg: focused
                .then(|| image_size_mm.map(|side| 2. * (side / (2. * efl)).atan().to_degrees())),
            power: 1000. / efl,
            rms: s.rms,
            transmission: s.throughput,
            passed: s.dots.len(),
            launched: s.launched,
            focused,
            mechanical_clearance: self.mechanical_clearance(self.mechanical_planes(self.image())),
            mount_blocked: s.mechanical_blocked[0],
            shutter_blocked: s.mechanical_blocked[1],
        }
    }
    pub fn analyze(&self) -> Analysis {
        let spots: Vec<_> = [self.field_deg, self.field_deg + 0.5, self.field_deg + 1.]
            .into_iter()
            .map(|a| self.spot(a, 193))
            .collect();
        let metrics = self.metrics(&spots[0]);
        let limit = (1000. / metrics.rms.unwrap_or(1.).max(0.1)).clamp(0.1, 200.);
        let mut mtf: [Vec<f64>; 3] = Default::default();
        for (j, _) in self.waves() {
            let ys: Vec<_> = spots[0]
                .dots
                .iter()
                .filter(|d| d.0 == j)
                .map(|d| d.2 * 0.001)
                .collect();
            if ys.is_empty() {
                continue;
            }
            for i in 0..=80 {
                let freq = i as f64 * limit / 80.;
                let (s, c) = ys.iter().fold((0., 0.), |(a, b), y| {
                    let (s, c) = (TAU * freq * y).sin_cos();
                    (a + s, b + c)
                });
                mtf[j].push(s.hypot(c) / ys.len() as f64)
            }
        }
        let chromatic = (0..=90)
            .filter_map(|i| {
                let nm = 480. + i as f64 * 2.;
                let dz = self.paraxial(nm).1 - metrics.bfl;
                dz.is_finite().then_some((dz, nm))
            })
            .collect();
        Analysis {
            metrics,
            spots,
            mtf,
            limit,
            chromatic,
        }
    }
    // Scalar, rotationally symmetric pupil integral relative to an axial reference sphere.
    pub fn psf(&self, nm: f64) -> Answer<Vec<[f64; 2]>> {
        if !self.focused() || !(450.0..=700.).contains(&nm) {
            return Err("focus".into());
        }
        let z = self.image();
        let image = V { x: 0., y: 0., z };
        let lambda = nm * 1e-6;
        let pupil = self.effective_pupil_mm(nm);
        let mut planes = self.mechanical_planes(z);
        let rectangular = planes[1].filter(|p| matches!(p.opening, Opening::Rectangle { .. }));
        if rectangular.is_some() {
            planes[1] = None;
        }
        let record = rectangular.is_some() || planes.iter().any(Option::is_some);
        let mut samples = vec![];
        for i in 0..1024 {
            let rho = ((i as f64 + 0.5) / 1024.).sqrt();
            let y = rho * pupil * 0.5;
            if let Some(ray) = self.trace_optics(0., y, 0., nm, record) {
                if ray.mechanical_block(planes, 0., y, 0.).is_some() {
                    continue;
                }
                if let Some(plane) = rectangular {
                    let [w, h] = plane.opening.half_size();
                    let hit = ray.position_at_plane(plane.z, 0., y, 0.);
                    let r = hit.x.hypot(hit.y);
                    if r > w.hypot(h) {
                        continue;
                    }
                    if r > w.min(h) {
                        return Err("psf_asymmetric".into());
                    }
                }
                let opl = ray.optical_path + (image + ray.p * (-1.)).norm();
                let (a, b) = (TAU * opl / lambda).sin_cos();
                let amp = ray.transmission.sqrt();
                samples.push((rho, a * amp, b * amp))
            }
        }
        if samples.is_empty() {
            return Err("blocked".into());
        }
        let mut result = vec![];
        for i in 0..=120 {
            let r = i as f64 / 20.;
            let (s, c) = samples.iter().fold((0., 0.), |(s, c), (rho, a, b)| {
                let j = libm::j0(std::f64::consts::PI * r * rho);
                (s + a * j, c + b * j)
            });
            result.push([
                r * lambda * self.paraxial(nm).0 / pupil * 1000.,
                (s * s + c * c) / 1024_f64.powi(2),
            ])
        }
        Ok(result)
    }
}
impl Analysis {
    pub fn csv(&self) -> String {
        let mut data = "frequency_lp_mm,486.13_nm,587.56_nm,656.27_nm\n".to_owned();
        for i in 0..=80 {
            data.push_str(&(self.limit * i as f64 / 80.).to_string());
            for wave in &self.mtf {
                data.push(',');
                if let Some(n) = wave.get(i) {
                    data.push_str(&n.to_string())
                }
            }
            data.push('\n');
        }
        data
    }
}
