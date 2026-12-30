//! A tagged PDF's structure, read back with what each element draws.

use std::collections::HashMap;

use otf_pdf::content::{Device, FontCache, Glyph, GraphicsState, Image, run_page};
use otf_pdf::{Dict, Document, Name, ObjId, StructureElement, StructureNode};

/// What each marked-content sequence of a page draws: its text, and `*` for
/// an image or path.
#[derive(Default)]
pub struct Marked {
    page: Option<ObjId>,
    forms: Vec<Option<ObjId>>,
    open: Vec<Option<(Option<ObjId>, u32)>>,
    drawn: HashMap<(Option<ObjId>, Option<ObjId>, u32), String>,
    /// Text drawn in no element.
    pub loose: String,
}

impl Marked {
    fn put(&mut self, text: &str) {
        match self.open.last().copied().flatten() {
            Some((form, mcid)) => {
                let key = (self.page, form, mcid);
                self.drawn.entry(key).or_default().push_str(text);
            }
            None => self.loose.push_str(text),
        }
    }
}

impl Device for Marked {
    fn draw_glyph(&mut self, glyph: &Glyph, _: &GraphicsState) {
        self.put(glyph.unicode.as_deref().unwrap_or("?"));
    }
    fn draw_image(&mut self, _: &Image, _: &GraphicsState) {
        self.put("*");
    }
    fn begin_marked_content(&mut self, _: &Name, properties: Option<&Dict>) {
        let mcid = properties
            .and_then(|p| p.get(b"MCID"))
            .and_then(|m| m.as_int());
        let form = self.forms.last().copied().flatten();
        self.open
            .push(mcid.map(|m| (form, u32::try_from(m).unwrap())));
    }
    fn end_marked_content(&mut self) {
        self.open.pop();
    }
    fn begin_group(&mut self, form: Option<ObjId>, _: &Dict, _: &GraphicsState) {
        self.forms.push(form);
    }
    fn end_group(&mut self) {
        self.forms.pop();
    }
}

pub fn marked(doc: &Document) -> Marked {
    let fonts = FontCache::new();
    let mut out = Marked::default();
    for page in doc.pages().unwrap().iter() {
        out.page = page.id;
        run_page(doc.store(), page, &fonts, &mut out).unwrap();
    }
    out
}

/// The structure in reading order: `H1(Title) P(Some Link(text))`, with
/// what the elements draw.
pub fn outline(doc: &Document) -> String {
    fn element(e: &StructureElement, drawn: &Marked) -> String {
        let mut inside = String::new();
        for child in &e.children {
            match child {
                StructureNode::Element(e) => {
                    if !inside.is_empty() && !inside.ends_with(' ') {
                        inside.push(' ');
                    }
                    inside.push_str(&element(e, drawn));
                }
                StructureNode::Content { page, stream, mcid } => {
                    let key = (*page, *stream, *mcid);
                    inside.push_str(drawn.drawn.get(&key).map_or("", String::as_str));
                }
                StructureNode::Object { .. } => inside.push('@'),
                _ => {}
            }
        }
        let mut name = e.role.clone();
        if let Some(lang) = &e.lang {
            name = format!("{name}:{lang}");
        }
        if let Some(alt) = &e.alt {
            name = format!("{name}[{alt}]");
        }
        format!("{name}({inside})")
    }
    assert!(doc.is_tagged());
    let drawn = marked(doc);
    let roots = doc.structure().unwrap();
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].role, "Document");
    let parts: Vec<String> = roots[0].elements().map(|e| element(e, &drawn)).collect();
    parts.join(" ")
}
