use crate::*;
use regex::Regex;
use serde::Serialize;
#[derive(Serialize, Clone)]
pub struct Candidate {
    pub doc: Document,
    pub metrics: Metrics,
    pub score: f64,
}
impl Document {
    // Least squares image plane for equally weighted on-axis meridional rays.
    pub fn refocus(&mut self) -> Answer<()> {
        self.defocus_mm = 0.;
        if !self.focused() {
            return Err("focus".into());
        }
        let z = self.image();
        let (mut a, mut b) = (0., 0.);
        for i in 0..24 {
            let rho = ((i as f64 + 0.5) / 24.).sqrt() * 0.5;
            for (_, nm) in self.waves() {
                let y = self.effective_pupil_mm(nm) * rho;
                if let Some(ray) = self.trace_optics(0., y, 0., nm, false) {
                    let slope = ray.dir.y / ray.dir.z;
                    a += slope * ray.at(z).y;
                    b += slope * slope;
                }
            }
        }
        if b <= 1e-15 {
            return Err("blocked".into());
        }
        self.defocus_mm = -a / b;
        if !self.focused() {
            return Err("focus".into());
        }
        self.validate()
    }
    fn loss(&mut self) -> Option<f64> {
        self.validate().ok()?;
        self.refocus().ok()?;
        let clearance = self.mechanical_clearance(self.mechanical_planes(self.image()));
        if clearance.mount_interference || clearance.shutter_interference {
            return None;
        }
        let e = self.paraxial(D).0;
        let mut loss = 2000. * (e / self.target.focal_length - 1.).abs()
            + 500. * (e / self.effective_pupil_mm(D) / self.target.f_number - 1.).abs();
        for angle in [0., self.field_deg.max(1.)] {
            let spot = self.spot(angle, 24);
            let missing = spot.launched - spot.dots.len();
            let configured_opening =
                self.aperture.is_some() || self.mount.is_some() || self.shutter.plane.is_some();
            if missing > 0 && (!configured_opening || missing * 2 > spot.launched) {
                return None;
            }
            loss += 500. * missing as f64 / spot.launched as f64;
            loss += spot.rms?;
        }
        Some(loss)
    }
    pub fn optimize(&self, target: Target) -> Answer<Candidate> {
        let mut best = self.clone();
        best.target = target;
        if best.aperture.is_none() {
            best.pupil_mm = best.target.focal_length / best.target.f_number;
        }
        best.validate()?;
        let mut score = best.loss().unwrap_or(f64::INFINITY);
        for stage in 0..9 {
            for _ in 0..3 {
                for i in 0..best.lenses.len() {
                    for side in 0..4 {
                        let base = best.clone();
                        for sign in [-1., 1.] {
                            let mut doc = base.clone();
                            let l = &mut doc.lenses[i];
                            let step = 0.08 * sign * 0.5_f64.powi(stage);
                            match side {
                                0 => l.front.radius *= 1. + step,
                                1 => l.rear.radius *= 1. + step,
                                2 => l.thickness *= 1. + step,
                                _ if i + 1 < best.lenses.len() => l.gap *= 1. + step,
                                _ => continue,
                            }
                            if let Some(s) = doc.loss() {
                                if s < score {
                                    score = s;
                                    best = doc
                                }
                            }
                        }
                    }
                }
            }
        }
        if !score.is_finite() {
            return Err("blocked".into());
        }
        let metrics = best.analyze().metrics;
        Ok(Candidate {
            doc: best,
            score,
            metrics,
        })
    }
    fn scale(&mut self, k: f64) {
        for l in &mut self.lenses {
            l.diameter *= k;
            l.thickness *= k;
            l.gap *= k;
            for f in [&mut l.front, &mut l.rear] {
                f.radius *= k;
                f.a4 /= k.powi(3);
            }
        }
        self.pupil_mm *= k;
    }
    pub fn sensitivity(&self) -> Vec<serde_json::Value> {
        let mut out = vec![];
        for (i, l) in self.lenses.iter().enumerate() {
            for side in ["front", "rear"] {
                let eval = |h: f64| {
                    let mut doc = self.clone();
                    let a = &mut doc.lenses[i];
                    let face = if side == "front" {
                        &mut a.front
                    } else {
                        &mut a.rear
                    };
                    if face.radius == 0. {
                        return None;
                    }
                    face.radius += h;
                    doc.validate().ok()?;
                    Some(doc.paraxial(D).0)
                };
                let derivative = eval(0.001).zip(eval(-0.001)).map(|(p, m)| (p - m) / 0.002);
                out.push(serde_json::json!({"id":l.id,"side":side,"d_efl_d_radius":derivative}))
            }
        }
        out
    }
}
pub fn explore(prompt: &str) -> Answer<Vec<Candidate>> {
    let number = |pat: &str| -> Answer<f64> {
        Regex::new(pat)
            .unwrap()
            .captures(prompt)
            .and_then(|c| c[1].parse().ok())
            .ok_or_else(|| "prompt".into())
    };
    let focal_length = number(r"(?i)([0-9]+(?:\.[0-9]+)?)\s*(?:mm|㎜|ミリ|毫米)")?;
    let f_number = number(r"(?i)f\s*/?\s*([0-9]+(?:\.[0-9]+)?)")?;
    let max = number(r"([0-9]+)\s*(?:枚|片|elements?)").unwrap_or(3.);
    let mut out = vec![];
    for count in 1..=3 {
        if count as f64 > max {
            continue;
        }
        let mut best: Option<Candidate> = None;
        for glass in GLASSES {
            let mut doc = Document::preset(count);
            doc.lenses[count - 1].glass = glass;
            doc.scale(focal_length / doc.paraxial(D).0);
            doc.name = format!("{focal_length} mm f/{f_number} · {}", doc.name);
            let pupil = focal_length / f_number;
            for l in &mut doc.lenses {
                l.diameter = l.diameter.max(pupil * 1.04);
            }
            if let Ok(c) = doc.optimize(Target {
                focal_length,
                f_number,
            }) {
                if best.as_ref().is_none_or(|b| c.score < b.score) {
                    best = Some(c)
                }
            }
        }
        out.extend(best)
    }
    out.sort_by(|a, b| a.score.total_cmp(&b.score));
    if out.is_empty() {
        Err("none".into())
    } else {
        Ok(out)
    }
}

impl Document {
    /// Deterministic uniform perturbations, fixed sensor and pupil, no refocus.
    pub fn tolerance(&self, mm: f64, runs: usize, mut seed: u64) -> Answer<serde_json::Value> {
        if !(0.0..=2.).contains(&mm) || !(1..=1000).contains(&runs) {
            return Err("range".into());
        }
        let initial = seed;
        let mut delta = || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 11) as f64 / (1u64 << 52) as f64 - 1.) * mm
        };
        let mut values = vec![];
        let sensor = self.image();
        for _ in 0..runs {
            let mut sample = self.clone();
            for l in &mut sample.lenses {
                for f in [&mut l.front, &mut l.rear] {
                    if f.radius != 0. {
                        f.radius += delta()
                    }
                }
                l.thickness += delta();
                l.gap += delta();
            }
            sample.defocus_mm = sensor - sample.length() - sample.paraxial(D).1;
            if sample.validate().is_err() || !sample.focused() {
                continue;
            }
            let spot = sample.spot(sample.field_deg, 97);
            if spot.dots.len() == spot.launched {
                if let Some(rms) = spot.rms {
                    values.push(rms)
                }
            }
        }
        values.sort_by(f64::total_cmp);
        let quantile =
            |p: f64| values.get((p * values.len().saturating_sub(1) as f64).round() as usize);
        Ok(
            serde_json::json!({"seed":initial,"uniform_half_width_mm":mm,"runs":runs,"rejected":runs-values.len(),"median_rms_um":quantile(0.5),"p95_rms_um":quantile(0.95)}),
        )
    }
}
