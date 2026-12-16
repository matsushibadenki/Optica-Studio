use crate::{Answer, Document};
use serde::Deserialize;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LensDragKind {
    Position,
    Diameter,
    Thickness,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LensDrag {
    pub id: u32,
    pub revision: u64,
    pub kind: LensDragKind,
    pub delta_mm: f64,
}

impl LensDrag {
    pub fn from_path(path: &[&str]) -> Option<Self> {
        let [id, revision, kind, delta] = path else {
            return None;
        };
        let kind = match *kind {
            "position" => LensDragKind::Position,
            "diameter" => LensDragKind::Diameter,
            "thickness" => LensDragKind::Thickness,
            _ => return None,
        };
        Some(Self {
            id: id.parse().ok()?,
            revision: revision.parse().ok()?,
            delta_mm: delta.parse().ok()?,
            kind,
        })
    }

    pub(crate) fn apply(self, doc: &mut Document) -> Answer<(usize, f64)> {
        if !(-1000. ..=1000.).contains(&self.delta_mm) {
            return Err("range".into());
        }
        let index = doc
            .lenses
            .iter()
            .position(|lens| lens.id == self.id)
            .ok_or("lens")?;
        let next = index + 1 < doc.lenses.len();
        let mut preview_shift = 0.;
        let delta = self.delta_mm;
        match self.kind {
            LensDragKind::Thickness => doc.lenses[index].thickness += delta,
            LensDragKind::Diameter => {
                doc.lenses[index].diameter += delta;
                if index == 0 {
                    doc.pupil_mm = doc.pupil_mm.min(doc.lenses[index].diameter);
                }
            }
            LensDragKind::Position => {
                if index > 0 {
                    doc.lenses[index - 1].gap += delta;
                } else {
                    // The first vertex is the coordinate origin in the prescribed document.
                    preview_shift = delta;
                }
                if next {
                    doc.lenses[index].gap -= delta;
                } else if index == 0 {
                    doc.defocus_mm -= delta;
                }
            }
        }
        doc.validate()?;
        Ok((index, preview_shift))
    }
}
