use crate::{Answer, Document};
use serde::Serialize;

#[derive(Serialize)]
pub struct LensSnippet {
    pub id: &'static str,
    pub name: &'static str,
    pub patent: &'static str,
    pub source: &'static str,
    #[serde(skip)]
    prescription: &'static str,
}

pub const LENS_SNIPPETS: &[LensSnippet] = &[
    LensSnippet {
        id: "cooke_triplet",
        name: "Cooke Triplet · Study",
        patent: "US2503751A (example 4)",
        source: "https://patents.google.com/patent/US2503751A/en",
        prescription: include_str!("../../../resources/snippets/cooke_triplet.json"),
    },
    LensSnippet {
        id: "clark_double_gauss",
        name: "Clark Double Gauss · Study",
        patent: "US399499A",
        source: "https://patents.google.com/patent/US399499A/en",
        prescription: include_str!("../../../resources/snippets/clark_double_gauss.json"),
    },
    LensSnippet {
        id: "tessar",
        name: "Tessar Type · Air-spaced Study",
        patent: "US721240A",
        source: "https://patents.google.com/patent/US721240A/en",
        prescription: include_str!("../../../resources/snippets/tessar.json"),
    },
];

impl LensSnippet {
    pub fn document(&self) -> Answer<Document> {
        let doc: Document = serde_json::from_str(self.prescription).map_err(|_| "document")?;
        doc.validate()?;
        Ok(doc)
    }
}

pub fn lens_snippet(id: &str) -> Answer<&'static LensSnippet> {
    LENS_SNIPPETS
        .iter()
        .find(|snippet| snippet.id == id)
        .ok_or_else(|| "snippet_missing".into())
}
