//! `role` and `aria-*` in a tagged PDF: PDF has elements for some roles, and
//! what is in the others is still read.
#![cfg(all(feature = "pdf", feature = "raster"))]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod structure;

use otf_pdf::{Document, OpenOptions};
use otf_typeset::{PdfOptions, PdfProfile, Resources, Tree, render_pdf, validate};
use structure::outline;

fn resources() -> Resources {
    let mut r = Resources::new();
    r.add_font(&include_bytes!("fonts/Cantarell-VF.otf")[..])
        .unwrap();
    r.fonts.set_generic("sans-serif", &["Cantarell"]);
    r
}

/// The structure of a PDF/UA-1 document, which the writer checks.
fn structure_of(json: &str) -> String {
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    let options = PdfOptions::new((400.0, 400.0))
        .title("Test")
        .profile(PdfProfile::Ua1);
    assert_eq!(validate(&tree, &resources(), &options), []);
    let pdf = render_pdf(&tree, &resources(), &options).unwrap();
    outline(&Document::open(pdf, OpenOptions::default()).unwrap())
}

#[test]
fn roles_pdf_has_are_its_elements() {
    assert_eq!(
        structure_of(
            r##"{"type": "div", "lang": "en", "children": [
                {"type": "h1", "children": [{"type": "#text", "text": "Title"}]},
                {"type": "div", "role": "heading", "children": [{"type": "#text", "text": "Part"}]},
                {"type": "div", "role": "list", "children": [
                    {"type": "div", "role": "listitem", "children": [{"type": "#text", "text": "One"}]}]},
                {"type": "ul", "role": "none", "style": {"listStyleType": "none"}, "children": [
                    {"type": "li", "children": [{"type": "#text", "text": "Loose"}]}]}]}"##
        ),
        "H1(Title) H2(Part) L(LI(LBody(One))) P(Loose)"
    );
}

#[test]
fn text_in_roles_pdf_has_not_is_a_paragraph() {
    assert_eq!(
        structure_of(
            r##"{"type": "div", "lang": "en", "children": [
                {"type": "div", "role": "button", "aria-pressed": "true",
                 "children": [{"type": "#text", "text": "Save"}]},
                {"type": "p", "children": [{"type": "#text", "text": "Go "},
                    {"type": "span", "role": "switch", "children": [{"type": "#text", "text": "on"}]}]}]}"##
        ),
        "P(Save) P(Go on)"
    );
}

#[test]
fn what_is_hidden_is_no_content_and_a_label_describes_a_figure() {
    assert_eq!(
        structure_of(
            r##"{"type": "div", "lang": "en", "children": [
                {"type": "p", "children": [
                    {"type": "svg", "viewBox": "0 0 1 1", "aria-hidden": true, "children": [
                        {"type": "rect", "width": 1, "height": 1}]},
                    {"type": "#text", "text": "Read"}]},
                {"type": "p", "aria-hidden": "true", "children": [{"type": "#text", "text": "Not"}]}]}"##
        ),
        "P(Read)"
    );
    // An `svg` without `alt` breaks PDF/UA; its label is words enough.
    let labelled = structure_of(
        r##"{"type": "div", "lang": "en", "children": [
            {"type": "svg", "viewBox": "0 0 1 1", "aria-label": "A square", "children": [
                {"type": "rect", "width": 1, "height": 1}]}]}"##,
    );
    assert!(
        labelled.contains("Figure") && labelled.contains("A square"),
        "{labelled}"
    );
}
