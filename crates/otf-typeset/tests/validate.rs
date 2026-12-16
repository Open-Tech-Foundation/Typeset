//! `validate`: every problem before layout, in document order, each with
//! its hint where there is one; in step with what rendering returns.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::Path;

use otf_typeset::{
    Diagnostic, ImageOptions, Limits, PageOptions, PageSize, PdfOptions, Sides, SvgOptions, Tree,
    render_image, render_pdf, render_scenes, render_svg, validate, validate_json,
};

mod documents;

use documents::*;

fn tree(json: &str) -> Tree {
    Tree::from_json(json.as_bytes()).unwrap()
}

/// A template with one of each kind of mistake, spread through the tree.
const MISTAKES: &str = r##"{"type": "div", "id": "invoice", "className": "float-right p-4 container", "children": [
    {"type": "header", "className": "flex hover:bg-sky-100", "children": [
        {"type": "h1", "className": "text-2xl shadow-md", "children": [{"type": "#text", "text": "Invoice"}]},
        {"type": "p", "style": {"boxShadow": "0 1px 2px black", "color": "teal"}}
    ]},
    {"type": "div", "className": "grid grid-cols-3", "children": [
        {"type": "div", "className": "col-start-2 bg-sky-500"},
        {"type": "div", "className": "p-4 p-4 dark:text-white", "style": {"width": "wide"}}
    ]},
    {"type": "img", "src": "logo", "className": "w-10"},
    {"type": "span", "className": "box-decoration-clone w-[40ch] frobnicate-3"}
]}"##;

#[test]
fn a_tree_with_several_mistakes_reports_all_of_them_in_document_order() {
    let found = validate(
        &tree(MISTAKES),
        &resources(),
        PageOptions::new(PageSize::A4),
    );
    let rows: Vec<(&str, &str, &str, bool)> = found
        .iter()
        .map(|d| {
            (
                d.code,
                d.path.as_deref().unwrap_or(""),
                d.subject.as_deref().unwrap_or(""),
                d.hint.is_some(),
            )
        })
        .collect();
    const U: &str = "ERR_TYPESET_UNSUPPORTED";
    const I: &str = "ERR_TYPESET_INVALID";
    assert_eq!(
        rows,
        [
            // Classes in the order written, not Tailwind's.
            (U, "div#invoice", "float-right", true),
            (U, "div#invoice", "container", true),
            (U, "div#invoice > header[1]", "hover:bg-sky-100", true),
            (U, "div#invoice > header[1] > h1[1]", "shadow-md", true),
            (U, "div#invoice > header[1] > p[1]", "boxShadow", true),
            (U, "div#invoice > div[1] > div[1]", "col-start-2", true),
            (U, "div#invoice > div[1] > div[2]", "dark:text-white", true),
            // A bad value: no alternative to suggest.
            (I, "div#invoice > div[1] > div[2]", "width", false),
            (U, "div#invoice > span[1]", "box-decoration-clone", true),
            (U, "div#invoice > span[1]", "w-[40ch]", true),
            // Not a Tailwind class at all: no gap covers it.
            (U, "div#invoice > span[1]", "frobnicate-3", false),
            // Images come after styles, as rendering decodes them.
            (I, "div#invoice > img[1]", "logo", false),
        ],
        "{found:#?}"
    );
    // The hints say what to do.
    let hint = |subject: &str| {
        found
            .iter()
            .find(|d| d.subject.as_deref() == Some(subject))
            .and_then(|d| d.hint.clone())
            .unwrap()
    };
    assert!(hint("float-right").contains("`flex`"));
    assert!(hint("shadow-md").contains("not supported yet"));
    assert!(hint("boxShadow").contains("not supported yet"));
    assert!(hint("col-start-2").contains("source order"));
    assert!(hint("box-decoration-clone").contains("Not supported"));
    assert!(hint("hover:bg-sky-100").contains("not interactive"));
    // Every render returns the first.
    let first = found[0].to_string();
    let r = resources();
    let t = tree(MISTAKES);
    assert_eq!(
        render_scenes(&t, &r, &PageOptions::new(PageSize::A4))
            .unwrap_err()
            .to_string(),
        first
    );
    assert_eq!(
        render_image(&t, &r, &ImageOptions::new(PageSize::A4))
            .unwrap_err()
            .to_string(),
        first
    );
    assert_eq!(
        render_svg(&t, &r, &SvgOptions::new(PageSize::A4))
            .unwrap_err()
            .to_string(),
        first
    );
    assert_eq!(
        render_pdf(&t, &r, &PdfOptions::new(PageSize::A4))
            .unwrap_err()
            .to_string(),
        first
    );
}

#[test]
fn valid_trees_report_nothing() {
    let r = resources();
    for (name, json, width, height) in cases() {
        let found = validate(&tree(&json), &r, PageOptions::new((width, height)));
        assert!(found.is_empty(), "{name}: {found:#?}");
    }
    for json in [invoice(), report()] {
        assert_eq!(validate(&tree(&json), &r, PdfOptions::letter()), []);
    }
}

#[test]
fn options_are_checked_first() {
    let r = resources();
    let t = tree(r##"{"type": "div", "className": "float-left"}"##);
    // A page with no size: nothing else can be checked.
    let found = validate(&t, &r, PageOptions::new((0.0, 100.0)));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].code, "ERR_TYPESET_INVALID");
    assert_eq!(found[0].path, None);
    assert!(found[0].message.starts_with("page size"), "{}", found[0]);
    // A bad scale and a bad size are both reported.
    let found = validate(&t, &r, ImageOptions::new((f32::NAN, 10.0)).scale(-1.0));
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(found[0].message.starts_with("scale"));
    // Too many output pixels, then the tree's problems.
    let mut options = ImageOptions::new((100.0, 100.0));
    options.max_output_pixels = 10;
    let found = validate(&t, &r, &options);
    assert_eq!(found[0].code, "ERR_TYPESET_LIMIT");
    assert_eq!(found[0].limit, Some("max_output_pixels"));
    assert_eq!(found[1].subject.as_deref(), Some("float-left"));
    assert_eq!(
        render_image(&t, &r, &options).unwrap_err().to_string(),
        found[0].to_string()
    );
    // Margins that leave no page: the classes are not checked against it.
    let options = PageOptions::new((100.0, 100.0)).margins(Sides::new(60.0, 0.0, 60.0, 0.0));
    let found = validate(&t, &r, &options);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.contains("leave no page area"));
}

#[test]
fn breakpoints_are_checked_whether_or_not_they_apply() {
    let t = tree(r##"{"type": "div", "className": "2xl:shadow-md"}"##);
    let found = validate(&t, &resources(), PageOptions::new((10.0, 10.0)));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].subject.as_deref(), Some("2xl:shadow-md"));
    assert!(found[0].hint.as_deref().unwrap().contains("Shadows"));
}

#[test]
fn images_past_the_limit_are_reported_once() {
    let mut r = resources();
    r.add_image("avatar", avatar());
    let img = r##"{"type": "img", "src": "avatar"}"##;
    let json = format!(
        r##"{{"type": "div", "children": [{img}, {img}, {{"type": "img", "src": "missing"}}, {{"type": "img", "src": "other"}}]}}"##
    );
    // Each key decodes once, so the pixel total counts it once.
    assert_eq!(
        validate(&tree(&json), &r, PageOptions::new(PageSize::A4)).len(),
        2
    );
    let mut options = PageOptions::new(PageSize::A4);
    options.max_image_pixels = 1;
    let found = validate(&tree(&json), &r, options.clone());
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].limit, Some("max_image_pixels"));
    assert_eq!(found[0].path.as_deref(), Some("div > img[1]"));
    assert_eq!(
        render_scenes(&tree(&json), &r, &options)
            .unwrap_err()
            .to_string(),
        found[0].to_string()
    );
}

#[test]
fn tree_errors_come_through_validate_json() {
    let r = resources();
    let found = validate_json(
        br##"{"type": "div", "children": [{"type": "button"}]}"##,
        &r,
        PageOptions::new(PageSize::A4),
    );
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].subject.as_deref(), Some("button"));
    assert!(
        found[0]
            .hint
            .as_deref()
            .unwrap()
            .contains("not interactive")
    );
    let found = validate_json(b"{", &r, PageOptions::new(PageSize::A4));
    assert_eq!(found[0].code, "ERR_TYPESET_INVALID");
    let found = validate_json(
        br##"{"type": "div", "className": "shadow"}"##,
        &r,
        PageOptions::new(PageSize::A4),
    );
    assert_eq!(found[0].subject.as_deref(), Some("shadow"));
}

#[test]
fn diagnostics_serialize_to_json() {
    let found = validate(
        &tree(r##"{"type": "div", "id": "a\"b", "className": "float-left"}"##),
        &resources(),
        PageOptions::new(PageSize::A4),
    );
    let json = Diagnostic::list_to_json(&found);
    // Parsed back by an independent reader, field by field.
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    let d = &value[0];
    assert_eq!(d["code"], "ERR_TYPESET_UNSUPPORTED");
    assert_eq!(d["path"], "div#a\"b");
    assert_eq!(d["subject"], "float-left");
    assert_eq!(d["message"], "class \"float-left\"");
    assert_eq!(d["hint"], found[0].hint.as_deref().unwrap());
    assert_eq!(d["limit"], serde_json::Value::Null);
    assert_eq!(value.as_array().unwrap().len(), 1);
}

/// The fuzz seeds and corpus: whatever `validate` finds first is what every
/// render returns, and when it finds nothing, styling succeeds.
#[test]
fn validate_and_render_agree_on_the_fuzz_corpus() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz");
    let mut inputs = Vec::new();
    for dir in ["seeds/render", "corpus/render", "seeds/json", "corpus/json"] {
        if let Ok(entries) = std::fs::read_dir(root.join(dir)) {
            inputs.extend(entries.flatten().map(|e| e.path()));
        }
    }
    inputs.sort();
    assert!(inputs.len() >= 3, "no fuzz inputs under {}", root.display());
    // The fuzz target's limits.
    let limits = Limits::new()
        .max_depth(48)
        .max_nodes(512)
        .max_json_values(4096)
        .max_text_bytes(4096);
    let r = resources();
    let (mut checked, mut refused) = (0, 0);
    for input in &inputs {
        let data = std::fs::read(input).unwrap();
        let Ok(t) = Tree::from_json_with_limits(&data, &limits) else {
            continue;
        };
        checked += 1;
        for (w, h) in [(400.0, 300.0), (1.0, 1.0)] {
            let pages = PageOptions::new((w, h))
                .margins(Sides::new(h / 10.0, 0.0, h / 10.0, w / 20.0))
                .max_pages(16);
            let found = validate(&t, &r, pages.clone());
            match found.first() {
                Some(first) => {
                    refused += 1;
                    let e = render_scenes(&t, &r, &pages)
                        .err()
                        .unwrap_or_else(|| panic!("{}: rendered, but {first}", input.display()));
                    assert_eq!(e.to_string(), first.to_string(), "{}", input.display());
                    assert_eq!(Diagnostic::from(&e), *first, "{}", input.display());
                }
                None => {
                    // The checks before layout pass when rendering too.
                    let area = (w - w / 20.0, h - h / 5.0);
                    otf_typeset_style::compute(
                        &t,
                        &r.theme,
                        otf_typeset_style::Media::new(area.0, area.1),
                    )
                    .unwrap_or_else(|e| panic!("{}: validate passed, but {e}", input.display()));
                }
            }
        }
        let svg = SvgOptions::new((400.0, 300.0));
        if let Some(first) = validate(&t, &r, &svg).first() {
            let e = render_svg(&t, &r, &svg).unwrap_err();
            assert_eq!(e.to_string(), first.to_string(), "{}", input.display());
        }
    }
    assert!(
        checked > 0 && refused > 0,
        "{checked} trees, {refused} refused"
    );
}

/// What only layout or drawing refuses passes `validate`, and the render
/// error carries its hint all the same.
#[test]
fn layout_errors_carry_hints_too() {
    let r = resources();
    let page = PageOptions::new((400.0, 300.0));
    for (json, subject_in_hint) in [
        (
            r##"{"type": "p", "children": [{"type": "span", "className": "align-top", "children": [{"type": "#text", "text": "a"}]}]}"##,
            "align-middle",
        ),
        (
            r##"{"type": "p", "lang": "en", "children": [{"type": "span", "lang": "fr", "children": [{"type": "#text", "text": "a"}]}]}"##,
            "block",
        ),
        (
            r##"{"type": "table", "children": [{"type": "#text", "text": "a"}]}"##,
            "anonymous",
        ),
        (
            r##"{"type": "div", "className": "mix-blend-multiply h-4 bg-red-500"}"##,
            "normal blending",
        ),
    ] {
        let t = tree(json);
        assert_eq!(validate(&t, &r, &page), [], "{json}");
        let e = render_scenes(&t, &r, &page).unwrap_err();
        let hint = e.hint().unwrap_or_else(|| panic!("no hint: {e}"));
        assert!(hint.contains(subject_in_hint), "{json}: {hint}");
    }
}
