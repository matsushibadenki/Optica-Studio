use crate::{Answer, Document, ShutterPlane, V};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Aperture {
    pub diameter_mm: f64,
    /// Stable ID of the lens before the stop. Null places it in front of the first lens.
    pub after_lens: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Shutter {
    pub exposure_s: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plane: Option<ShutterPlane>,
}

impl Default for Shutter {
    fn default() -> Self {
        Self {
            exposure_s: 1. / 125.,
            plane: None,
        }
    }
}

impl Shutter {
    pub fn ev(&self, f_number: f64) -> Option<f64> {
        (f_number.is_finite() && f_number > 0.).then(|| (f_number.powi(2) / self.exposure_s).log2())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "format", rename_all = "snake_case", deny_unknown_fields)]
pub enum ImagePlane {
    #[default]
    FullFrame,
    MicroFourThirds,
    ApsC,
    LargeFormat4x5,
    Custom {
        width_mm: f64,
        height_mm: f64,
    },
}

impl ImagePlane {
    pub fn size(&self) -> [f64; 2] {
        match *self {
            Self::FullFrame => [36., 24.],
            Self::MicroFourThirds => [17.3, 13.],
            Self::ApsC => [23.5, 15.7],
            Self::LargeFormat4x5 => [120., 95.],
            Self::Custom {
                width_mm,
                height_mm,
            } => [width_mm, height_mm],
        }
    }

    pub fn contains(&self, hit: V) -> bool {
        let [width, height] = self.size();
        hit.x.abs() <= width / 2. && hit.y.abs() <= height / 2.
    }
}

#[derive(Clone, Copy)]
pub(crate) struct StopPlane {
    pub z: f64,
    pub radius: f64,
}

impl Document {
    pub(crate) fn validate_camera(&self) -> Answer<()> {
        if !self.validate_mechanics()
            || !(1. / 32000. ..=3600.).contains(&self.shutter.exposure_s)
            || self
                .image_plane
                .size()
                .into_iter()
                .any(|d| !(0.1..=400.).contains(&d))
            || self
                .aperture
                .as_ref()
                .is_some_and(|a| !(0.1..=300.).contains(&a.diameter_mm))
        {
            return Err("range".into());
        }
        if self.aperture.is_some() && self.stop_plane().is_none() {
            return Err("stop_gap".into());
        }
        Ok(())
    }

    pub(crate) fn stop_plane(&self) -> Option<StopPlane> {
        let aperture = self.aperture.as_ref()?;
        let z = if let Some(id) = aperture.after_lens {
            let index = self.lenses.iter().position(|lens| lens.id == id)?;
            let lens = &self.lenses[index];
            let next = self.lenses.get(index + 1)?;
            let rear = lens.rear.sag_bounds(lens.diameter / 2.).1;
            let front = lens.gap + next.front.sag_bounds(next.diameter / 2.).0;
            if front - rear <= 1e-8 {
                return None;
            }
            let vertex = self.lenses[..index]
                .iter()
                .map(|l| l.thickness + l.gap)
                .sum::<f64>();
            vertex + lens.thickness + (rear + front) / 2.
        } else {
            let lens = self.lenses.first()?;
            lens.front.sag_bounds(lens.diameter / 2.).0 - 0.5
        };
        Some(StopPlane {
            z,
            radius: aperture.diameter_mm / 2.,
        })
    }

    /// Diameter and meridional center of the paraxial pupil footprint at the front vertex.
    pub(crate) fn pupil_footprint(&self, nm: f64, field: f64) -> (f64, f64) {
        let Some(stop) = self.stop_plane() else {
            return (self.pupil_mm, 0.);
        };
        let aperture = self.aperture.as_ref().unwrap();
        let (mut a, mut b) = (1., stop.z);
        if let Some(id) = aperture.after_lens {
            let mut axial = (1., 0.);
            let mut angular = (0., 1.);
            let mut z = 0.;
            for lens in &self.lenses {
                axial = lens.paraxial(axial, nm);
                angular = lens.paraxial(angular, nm);
                z += lens.thickness;
                if lens.id == id {
                    a = axial.0 + (stop.z - z) * axial.1;
                    b = angular.0 + (stop.z - z) * angular.1;
                    break;
                }
                axial.0 += lens.gap * axial.1;
                angular.0 += lens.gap * angular.1;
                z += lens.gap;
            }
        }
        if a.abs() < 1e-8 {
            return (self.pupil_mm, 0.);
        }
        let diameter = self.pupil_mm.min(aperture.diameter_mm / a.abs());
        let center = if diameter < self.pupil_mm {
            -b / a * field.to_radians().tan()
        } else {
            0.
        };
        (diameter, center)
    }

    pub fn effective_pupil_mm(&self, nm: f64) -> f64 {
        self.pupil_footprint(nm, 0.).0
    }
}
