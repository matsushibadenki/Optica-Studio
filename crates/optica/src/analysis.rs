use crate::*;
use serde::Serialize;
use std::f64::consts::TAU;

#[derive(Serialize, Clone, Debug)]
pub struct Metrics {
    pub efl: f64,
    pub bfl: f64,
    pub f_number: f64,
    pub power: f64,
    pub rms: Option<f64>,
    pub transmission: f64,
    pub passed: usize,
    pub launched: usize,
    pub focused: bool,
}
#[derive(Serialize, Clone, Debug)]
pub struct Spot {
    pub angle: f64,
    pub dots: Vec<(usize, f64, f64)>,
    pub rms: Option<f64>,
    pub throughput: f64,
    pub launched: usize,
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
        let z = self.image();
        for i in 0..count {
            // Equal area Fibonacci spiral, uniform weighting at the entrance pupil.
            let r = self.pupil_mm * 0.5 * ((i as f64 + 0.5) / count as f64).sqrt();
            let (a, b) = (i as f64 * 2.399963229728653).sin_cos();
            for (j, nm) in self.waves() {
                if let Some(ray) = self.trace(a * r, b * r, field, nm, false) {
                    if z < ray.p.z {
                        continue;
                    }
                    let p = ray.at(z);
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
            throughput: energy / launched as f64,
            launched,
        }
    }
    pub fn metrics(&self, s: &Spot) -> Metrics {
        let (efl, bfl) = self.paraxial(D);
        Metrics {
            efl,
            bfl,
            f_number: efl.abs() / self.pupil_mm,
            power: 1000. / efl,
            rms: s.rms,
            transmission: s.throughput,
            passed: s.dots.len(),
            launched: s.launched,
            focused: self.focused(),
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
        let mut samples = vec![];
        for i in 0..1024 {
            let rho = ((i as f64 + 0.5) / 1024.).sqrt();
            if let Some(ray) = self.trace(0., rho * self.pupil_mm * 0.5, 0., nm, false) {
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
                r * lambda * self.paraxial(D).0 / self.pupil_mm * 1000.,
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
