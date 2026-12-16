use crate::{scene::*, *};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Preset {
        count: usize,
    },
    Load {
        doc: Document,
    },
    Select {
        index: usize,
    },
    Add,
    Remove,
    Move {
        index: usize,
        to: usize,
    },
    Edit {
        id: u32,
        field: String,
        value: Value,
    },
    Setting {
        field: String,
        value: Value,
    },
    View {
        view: View,
    },
    Workspace {
        mode: String,
    },
    Locale {
        lang: String,
    },
    Undo,
    Redo,
    Focus,
    Optimize {
        target: Target,
    },
    Explore {
        prompt: String,
    },
    Apply {
        index: usize,
    },
}
#[derive(Clone, Serialize)]
pub struct Studio {
    pub doc: Document,
    pub analysis: Analysis,
    pub view: View,
    pub selected: usize,
    pub mode: String,
    pub lang: String,
    pub revision: u64,
    pub psf: Option<Vec<[f64; 2]>>,
    pub candidates: Vec<Candidate>,
    pub floating: Vec<String>,
    #[serde(skip)]
    past: Vec<Document>,
    #[serde(skip)]
    future: Vec<Document>,
}
impl Default for Studio {
    fn default() -> Self {
        let doc = Document::preset(3);
        let analysis = doc.analyze();
        Self {
            doc,
            analysis,
            view: View::default(),
            selected: 0,
            mode: "design".into(),
            lang: "ja".into(),
            candidates: vec![],
            revision: 0,
            psf: None,
            past: vec![],
            future: vec![],
            floating: vec![],
        }
    }
}
impl Studio {
    pub fn snapshot(&self) -> Value {
        let mut value = json!(self);
        value["undo"] = json!(!self.past.is_empty());
        value["redo"] = json!(!self.future.is_empty());
        value["catalog"] = catalog();
        value
    }
    pub fn scene(&self, w: f64, h: f64) -> Scene {
        Scene::new(
            &self.doc,
            self.view,
            self.selected,
            w.clamp(1., 8192.),
            h.clamp(1., 8192.),
        )
    }
    pub fn commit(&mut self, doc: Document) -> Answer<()> {
        doc.validate()?;
        if doc != self.doc {
            self.future.clear();
            if self.past.len() >= 100 {
                self.past.remove(0);
            }
            self.past.push(std::mem::replace(&mut self.doc, doc));
            self.recompute();
        }
        Ok(())
    }
    fn recompute(&mut self) {
        self.candidates.clear();
        self.selected = self.selected.min(self.doc.lenses.len() - 1);
        self.analysis = self.doc.analyze();
        self.revision += 1;
        self.psf = if self.mode == "analysis" {
            self.doc.psf(D).ok()
        } else {
            None
        };
    }
    pub fn dispatch(&mut self, action: Action) -> Answer<()> {
        use Action::*;
        let mut d = self.doc.clone();
        let mut selected = self.selected;
        match action {
            Preset { count } if (1..=3).contains(&count) => {
                d = Document::preset(count);
                selected = 0
            }
            Load { doc } => {
                d = doc;
                selected = 0
            }
            Select { index } if index < d.lenses.len() => selected = index,
            Add => {
                let id = d.lenses.iter().map(|l| l.id).max().unwrap() + 1;
                let diameter = d.pupil_mm.max(24.);
                d.lenses.push(Lens::new(
                    id,
                    [diameter * 3., -diameter * 3.],
                    diameter / 6.,
                    diameter,
                    3.,
                    Glass::Bk7,
                ));
                selected = d.lenses.len() - 1;
            }
            Remove if d.lenses.len() > 1 => {
                d.lenses.remove(selected);
                selected = selected.min(d.lenses.len() - 1);
            }
            Move { index, to } if index < d.lenses.len() && to < d.lenses.len() => {
                let lens = d.lenses.remove(index);
                d.lenses.insert(to, lens);
                selected = to;
            }
            Edit { id, field, value } => {
                let lens = d.lenses.iter_mut().find(|l| l.id == id).ok_or("lens")?;
                let mut obj = json!(lens);
                if !matches!(
                    field.as_str(),
                    "thickness"
                        | "diameter"
                        | "gap"
                        | "glass"
                        | "front/radius"
                        | "rear/radius"
                        | "front/a4"
                        | "rear/a4"
                        | "front/conic"
                        | "rear/conic"
                ) {
                    return Err("field".into());
                }
                *obj.pointer_mut(&format!("/{field}")).ok_or("field")? = value;
                *lens = serde_json::from_value(obj).map_err(|_| "range")?;
            }
            Setting { field, value }
                if matches!(
                    field.as_str(),
                    "name" | "enabled" | "field_deg" | "defocus_mm" | "pupil_mm"
                ) =>
            {
                let mut obj = json!(d);
                obj[&field] = value;
                d = serde_json::from_value(obj).map_err(|_| "range")?;
            }
            Undo => {
                if let Some(prev) = self.past.pop() {
                    self.future.push(std::mem::replace(&mut self.doc, prev));
                    self.recompute()
                }
                return Ok(());
            }
            Redo => {
                if let Some(next) = self.future.pop() {
                    self.past.push(std::mem::replace(&mut self.doc, next));
                    self.recompute()
                }
                return Ok(());
            }
            View { view } => self.view = view,
            Workspace { mode }
                if ["design", "analysis", "optimize", "ai"].contains(&mode.as_str()) =>
            {
                self.mode = mode;
                self.candidates.clear()
            }
            Locale { lang } if ["ja", "en", "zh"].contains(&lang.as_str()) => self.lang = lang,
            Focus => d.refocus()?,
            Optimize { target } => self.candidates = vec![d.optimize(target)?],
            Explore { prompt } => self.candidates = explore(&prompt)?,
            Apply { index } => {
                d = self.candidates.get(index).ok_or("candidate")?.doc.clone();
                self.mode = "design".into();
                selected = 0;
            }
            _ => return Err("range".into()),
        }
        self.commit(d)?;
        self.selected = selected;
        if self.mode == "analysis" && self.psf.is_none() {
            self.psf = self.doc.psf(D).ok();
        }
        Ok(())
    }
    pub fn export(&self, kind: &str) -> Answer<String> {
        match kind {
            "json" => serde_json::to_string_pretty(&self.doc).map_err(|_| "document".into()),
            "csv" => Ok(self.analysis.csv()),
            "svg" => Ok(self.scene(1200., 540.).svg()),
            _ => Err("format".into()),
        }
    }
}
pub fn catalog() -> Value {
    json!(GLASSES.map(|g| json!({"name":g,"nd":g.index(D),"vd":g.abbe()})))
}
pub fn schema() -> Value {
    json!(schemars::schema_for!(Document))
}

#[derive(Serialize, Deserialize)]
struct Session {
    doc: Document,
    past: Vec<Document>,
    future: Vec<Document>,
    lang: String,
    view: View,
    selected: usize,
}
impl Studio {
    pub fn session(&self) -> Answer<Vec<u8>> {
        serde_json::to_vec(&Session {
            doc: self.doc.clone(),
            past: self.past.clone(),
            future: self.future.clone(),
            lang: self.lang.clone(),
            view: self.view,
            selected: self.selected,
        })
        .map_err(|_| "document".into())
    }
    pub fn restore(data: &[u8]) -> Answer<Self> {
        let saved: Session = serde_json::from_slice(data).map_err(|_| "document")?;
        if saved.past.len() + saved.future.len() > 100
            || !["ja", "en", "zh"].contains(&saved.lang.as_str())
        {
            return Err("document".into());
        }
        for doc in saved.past.iter().chain(&saved.future).chain([&saved.doc]) {
            doc.validate()?
        }
        Ok(Self {
            analysis: saved.doc.analyze(),
            selected: saved.selected.min(saved.doc.lenses.len() - 1),
            doc: saved.doc,
            past: saved.past,
            future: saved.future,
            lang: saved.lang,
            view: saved.view,
            ..Self::default()
        })
    }
}
