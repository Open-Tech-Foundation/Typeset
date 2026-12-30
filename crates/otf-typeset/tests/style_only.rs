//! Trees with `style` objects only, end to end to PDF, in every build with
//! the `pdf` feature: what `--no-default-features --features pdf` still does.
#![cfg(feature = "pdf")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_pdf::{Document, OpenOptions, TextExtractor};
use otf_typeset::{
    Base, ColorScheme, PageOptions, PdfOptions, Resources, Tree, render_pdf, validate,
};

const FONT: &[u8] = include_bytes!("fonts/Cantarell-VF.otf");

const DOC: &str = r##"{"type": "div", "style": {"padding": 24}, "children": [
  {"type": "h1", "children": [{"type": "#text", "text": "Notes"}]},
  {"type": "ol", "children": [
    {"type": "li", "children": [{"type": "#text", "text": "First"}]},
    {"type": "li", "children": [{"type": "#text", "text": "Second"}]}]},
  {"type": "a", "href": "https://opentechf.org/", "style": {"fontWeight": 700},
   "children": [{"type": "#text", "text": "A link"}]}]}"##;

fn resources() -> Resources {
    let mut r = Resources::new();
    r.add_font(FONT).unwrap();
    r
}

fn tree(json: &str) -> Tree {
    Tree::from_json(json.as_bytes()).unwrap()
}

#[test]
fn a_style_only_tree_renders() {
    let r = resources();
    assert_eq!(validate(&tree(DOC), &r, PdfOptions::a4()), []);
    let pdf = render_pdf(&tree(DOC), &r, &PdfOptions::a4()).unwrap();
    let doc = Document::open(pdf, OpenOptions::default()).unwrap();
    let text = TextExtractor::new(&doc).page_text(0).unwrap();
    let words: Vec<&str> = text.split_whitespace().collect();
    // Markers read before their items.
    assert_eq!(words, ["Notes", "1.", "First", "2.", "Second", "A", "link"]);
}

#[test]
fn the_browser_base_is_the_default() {
    assert_eq!(PageOptions::new((10.0, 10.0)).base, Base::Browser);
    assert_eq!(PdfOptions::a4().page.base, Base::Browser);
    assert_eq!(
        PdfOptions::a4().base(Base::Tailwind).page.base,
        Base::Tailwind
    );
    let r = resources();
    let render = |o: PdfOptions| render_pdf(&tree(DOC), &r, &o).unwrap();
    assert_ne!(
        render(PdfOptions::a4()),
        render(PdfOptions::a4().base(Base::Tailwind))
    );
}

#[cfg(not(feature = "tailwind"))]
#[test]
fn a_class_name_is_an_error_with_a_hint() {
    let t = tree(r#"{"type":"div","children":[{"type":"p","className":"p-4"}]}"#);
    let found = validate(&t, &resources(), PdfOptions::a4());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].hint.as_deref().unwrap().contains("`style`"));
    let e = render_pdf(&t, &resources(), &PdfOptions::a4()).unwrap_err();
    assert_eq!(e.to_string(), found[0].to_string());
    let s = otf_typeset::reference::supported();
    assert_eq!(s.tailwind, None);
    assert!(!s.to_markdown().contains("## Classes"));
    assert!(s.to_json().contains("\"tailwind\": null"));
}

/// The scheme changes no style of its own: only `dark:` classes read it.
#[test]
fn every_output_takes_a_colour_scheme() {
    assert_eq!(
        PageOptions::new((10.0, 10.0)).color_scheme,
        ColorScheme::Light
    );
    let dark = PdfOptions::a4().color_scheme(ColorScheme::Dark);
    assert_eq!(dark.page.color_scheme, ColorScheme::Dark);
    let r = resources();
    assert_eq!(
        render_pdf(&tree(DOC), &r, &dark).unwrap(),
        render_pdf(&tree(DOC), &r, &PdfOptions::a4()).unwrap()
    );
}

/// `boxShadow` needs no Tailwind: it draws, and a bad one is refused.
#[test]
fn box_shadows_work_in_style_objects() {
    let doc = |shadow: &str| {
        tree(&format!(
            r##"{{"type":"div","style":{{"height":40,"boxShadow":"{shadow}"}}}}"##
        ))
    };
    let r = resources();
    let render = |shadow: &str| render_pdf(&doc(shadow), &r, &PdfOptions::a4());
    let plain = render("none").unwrap();
    for shadow in [
        "0 0 0 2px red",
        "0 4px 6px -1px #0003, inset 0 1px 2px blue",
    ] {
        assert_eq!(validate(&doc(shadow), &r, PdfOptions::a4()), []);
        assert_ne!(render(shadow).unwrap(), plain, "{shadow}");
    }
    let found = validate(&doc("0 0 -2px"), &r, PdfOptions::a4());
    assert_eq!(found[0].code, "ERR_TREEFRAME_INVALID");
    assert_eq!(
        render("0 0 -2px").unwrap_err().to_string(),
        found[0].to_string()
    );
}
