use crate::{Document, Ray, V};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Mount {
    #[serde(default)]
    pub preset: Option<String>,
    pub flange_mm: f64,
    pub throat_mm: f64,
}

#[derive(Serialize)]
pub struct MountPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub flange_mm: f64,
    pub throat_mm: f64,
}

pub const MOUNT_PRESETS: &[MountPreset] = &[
    MountPreset {
        id: "canon_rf",
        name: "Canon RF",
        flange_mm: 20.,
        throat_mm: 54.,
    },
    MountPreset {
        id: "canon_ef",
        name: "Canon EF",
        flange_mm: 44.,
        throat_mm: 54.,
    },
    MountPreset {
        id: "nikon_z",
        name: "Nikon Z",
        flange_mm: 16.,
        throat_mm: 55.,
    },
    MountPreset {
        id: "nikon_f",
        name: "Nikon F",
        flange_mm: 46.5,
        throat_mm: 44.,
    },
    MountPreset {
        id: "sony_e",
        name: "Sony E",
        flange_mm: 18.,
        throat_mm: 46.1,
    },
    MountPreset {
        id: "fujifilm_x",
        name: "FUJIFILM X",
        flange_mm: 17.7,
        throat_mm: 44.,
    },
    MountPreset {
        id: "l_mount",
        name: "L-Mount",
        flange_mm: 20.,
        throat_mm: 51.6,
    },
    MountPreset {
        id: "mft",
        name: "Micro Four Thirds",
        flange_mm: 19.25,
        throat_mm: 38.,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum Opening {
    Circle { diameter_mm: f64 },
    Rectangle { width_mm: f64, height_mm: f64 },
}

impl Opening {
    pub(crate) fn half_size(self) -> [f64; 2] {
        match self {
            Self::Circle { diameter_mm } => [diameter_mm / 2.; 2],
            Self::Rectangle {
                width_mm,
                height_mm,
            } => [width_mm / 2., height_mm / 2.],
        }
    }

    fn contains(self, hit: V) -> bool {
        let [w, h] = self.half_size();
        match self {
            Self::Circle { .. } => hit.x.hypot(hit.y) <= w,
            Self::Rectangle { .. } => hit.x.abs() <= w && hit.y.abs() <= h,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShutterPlane {
    /// Distance forward from the image plane, in mm.
    pub distance_mm: f64,
    pub opening: Opening,
}

#[derive(Clone, Copy)]
pub(crate) struct MechanicalPlane {
    pub z: f64,
    pub opening: Opening,
}

#[derive(Clone, Serialize, Debug)]
pub struct MechanicalClearance {
    pub mount_interference: bool,
    pub shutter_interference: bool,
    pub rear_protrusion_mm: Option<f64>,
}

impl Document {
    pub(crate) fn validate_mechanics(&self) -> bool {
        let mount = self.mount.as_ref().is_none_or(|mount| {
            (0.1..=500.).contains(&mount.flange_mm)
                && (0.1..=400.).contains(&mount.throat_mm)
                && mount.preset.as_ref().is_none_or(|id| {
                    MOUNT_PRESETS.iter().any(|preset| {
                        preset.id == id
                            && preset.flange_mm == mount.flange_mm
                            && preset.throat_mm == mount.throat_mm
                    })
                })
        });
        mount
            && self.shutter.plane.is_none_or(|plane| {
                (0.0..=500.).contains(&plane.distance_mm)
                    && plane
                        .opening
                        .half_size()
                        .into_iter()
                        .all(|v| (0.05..=200.).contains(&v))
            })
    }

    // The array order identifies which component causes the first obstruction.
    pub(crate) fn mechanical_planes(&self, image: f64) -> [Option<MechanicalPlane>; 2] {
        [
            self.mount.as_ref().map(|m| MechanicalPlane {
                z: image - m.flange_mm,
                opening: Opening::Circle {
                    diameter_mm: m.throat_mm,
                },
            }),
            self.shutter.plane.map(|s| MechanicalPlane {
                z: image - s.distance_mm,
                opening: s.opening,
            }),
        ]
    }

    pub(crate) fn mechanical_clearance(
        &self,
        planes: [Option<MechanicalPlane>; 2],
    ) -> MechanicalClearance {
        let mut result = MechanicalClearance {
            mount_interference: false,
            shutter_interference: false,
            rear_protrusion_mm: None,
        };
        if planes.iter().all(Option::is_none) {
            return result;
        }
        let mut front_vertex = 0.;
        let mut rear_edge = f64::NEG_INFINITY;
        for lens in &self.lenses {
            let rear_vertex = front_vertex + lens.thickness;
            for index in 0..=128 {
                let r = lens.diameter * 0.5 * index as f64 / 128.;
                let z0 = front_vertex + lens.front.sag(r);
                let z1 = rear_vertex + lens.rear.sag(r);
                rear_edge = rear_edge.max(z1);
                if let Some(plane) = planes[0] {
                    result.mount_interference |=
                        (z0..=z1).contains(&plane.z) && r > plane.opening.half_size()[0];
                }
                if let Some(plane) = planes[1] {
                    result.shutter_interference |= (z0..=z1).contains(&plane.z);
                }
            }
            front_vertex = rear_vertex + lens.gap;
        }
        result.rear_protrusion_mm = planes[0].map(|plane| (rear_edge - plane.z).max(0.));
        result
    }
}

impl Ray {
    pub(crate) fn position_at_plane(&self, z: f64, x: f64, y: f64, field: f64) -> V {
        if z >= self.p.z {
            return self.at(z);
        }
        let first = self.points[0];
        if z <= first.z {
            return V {
                x,
                y: y + z * field.to_radians().tan(),
                z,
            };
        }
        for segment in self.points.windows(2) {
            let [a, b] = [segment[0], segment[1]];
            if z <= b.z && b.z > a.z {
                let fraction = (z - a.z) / (b.z - a.z);
                return a * (1. - fraction) + b * fraction;
            }
        }
        self.at(z)
    }

    pub(crate) fn mechanical_block(
        &self,
        planes: [Option<MechanicalPlane>; 2],
        x: f64,
        y: f64,
        field: f64,
    ) -> Option<(usize, V)> {
        planes
            .into_iter()
            .enumerate()
            .filter_map(|(index, plane)| {
                let plane = plane?;
                let hit = self.position_at_plane(plane.z, x, y, field);
                (!plane.opening.contains(hit)).then_some((index, hit))
            })
            .min_by(|(_, a), (_, b)| a.z.total_cmp(&b.z))
    }
}
