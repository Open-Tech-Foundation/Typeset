//! `validate`: every problem before layout, in document order, each with
//! its hint where there is one; in step with what rendering returns.
// Written with Tailwind classes; `style`-only trees are tested in every build.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::Path;

use otf_typeset::{
    Base, ColorScheme, Diagnostic, ImageOptions, Limits, PageOptions, PageSize, PdfOptions, Sides,
    SvgOptions, Tree, render_image, render_pdf, render_scenes, render_svg, validate, validate_json,
};

mod documents;

use documents::*;

fn tree(json: &str) -> Tree {
    Tree::from_json(json.as_bytes()).unwrap()
}

/// A template with one of each kind of mistake, spread through the tree.
const MISTAKES: &str = r##"{"type": "div", "id": "invoice", "className": "float-right p-4 container", "children": [
    {"type": "header", "className": "flex hover:bg-sky-100", "children": [
        {"type": "h1", "className": "text-2xl blur-md", "children": [{"type": "#text", "text": "Invoice"}]},
        {"type": "p", "style": {"backdropFilter": "blur(2px)", "color": "teal"}}
    ]},
    {"type": "div", "className": "grid grid-cols-3", "children": [
        {"type": "div", "className": "col-start-2 bg-sky-500"},
        {"type": "div", "className": "p-4 p-4 focus:text-white", "style": {"width": "wide"}}
    ]},
    {"type": "img", "src": "logo", "className": "w-10"},
    {"type": "span", "className": "outline-2 w-[40ch] frobnicate-3"}
]}"##;

#[test]
fn a_tree_with_several_mistakes_reports_all_of_them_in_document_order() {
    let found = validate(
        &tree(MISTAKES),
        &resources(),
        PageOptions::new(PageSize::A4).base(Base::Tailwind),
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
    const U: &str = "ERR_TREEFRAME_UNSUPPORTED";
    const I: &str = "ERR_TREEFRAME_INVALID";
    assert_eq!(
        rows,
        [
            // Classes in the order written, not Tailwind's.
            (U, "div#invoice", "float-right", true),
            (U, "div#invoice", "container", true),
            (U, "div#invoice > header[1]", "hover:bg-sky-100", true),
            (U, "div#invoice > header[1] > h1[1]", "blur-md", true),
            (U, "div#invoice > header[1] > p[1]", "backdropFilter", true),
            (U, "div#invoice > div[1] > div[1]", "col-start-2", true),
            (U, "div#invoice > div[1] > div[2]", "focus:text-white", true),
            // A bad value: no alternative to suggest.
            (I, "div#invoice > div[1] > div[2]", "width", false),
            (U, "div#invoice > span[1]", "outline-2", true),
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
    assert!(hint("blur-md").contains("only filter"));
    assert!(hint("backdropFilter").contains("only filter"));
    assert!(hint("col-start-2").contains("source order"));
    assert!(hint("hover:bg-sky-100").contains("not interactive"));
    // Every render returns the first.
    let first = found[0].to_string();
    let r = resources();
    let t = tree(MISTAKES);
    assert_eq!(
        render_scenes(&t, &r, &PageOptions::new(PageSize::A4).base(Base::Tailwind))
            .unwrap_err()
            .to_string(),
        first
    );
    assert_eq!(
        render_image(
            &t,
            &r,
            &ImageOptions::new(PageSize::A4).base(Base::Tailwind)
        )
        .unwrap_err()
        .to_string(),
        first
    );
    assert_eq!(
        render_svg(&t, &r, &SvgOptions::new(PageSize::A4).base(Base::Tailwind))
            .unwrap_err()
            .to_string(),
        first
    );
    assert_eq!(
        render_pdf(&t, &r, &PdfOptions::new(PageSize::A4).base(Base::Tailwind))
            .unwrap_err()
            .to_string(),
        first
    );
}

#[test]
fn valid_trees_report_nothing() {
    let r = resources();
    for (name, json, width, height, look) in cases() {
        let found = validate(
            &tree(&json),
            &r,
            PageOptions::new((width, height))
                .base(look.0)
                .color_scheme(look.1),
        );
        assert!(found.is_empty(), "{name}: {found:#?}");
    }
    for json in [invoice(), report()] {
        assert_eq!(
            validate(&tree(&json), &r, PdfOptions::letter().base(Base::Tailwind)),
            []
        );
    }
}

#[test]
fn options_are_checked_first() {
    let r = resources();
    let t = tree(r##"{"type": "div", "className": "float-left"}"##);
    // A page with no size: nothing else can be checked.
    let found = validate(&t, &r, PageOptions::new((0.0, 100.0)).base(Base::Tailwind));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].code, "ERR_TREEFRAME_INVALID");
    assert_eq!(found[0].path, None);
    assert!(found[0].message.starts_with("page size"), "{}", found[0]);
    // A bad scale and a bad size are both reported.
    let found = validate(
        &t,
        &r,
        ImageOptions::new((f32::NAN, 10.0))
            .base(Base::Tailwind)
            .scale(-1.0),
    );
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(found[0].message.starts_with("scale"));
    // Too many output pixels, then the tree's problems.
    let mut options = ImageOptions::new((100.0, 100.0)).base(Base::Tailwind);
    options.max_output_pixels = 10;
    let found = validate(&t, &r, &options);
    assert_eq!(found[0].code, "ERR_TREEFRAME_LIMIT");
    assert_eq!(found[0].limit, Some("max_output_pixels"));
    assert_eq!(found[1].subject.as_deref(), Some("float-left"));
    assert_eq!(
        render_image(&t, &r, &options).unwrap_err().to_string(),
        found[0].to_string()
    );
    // Margins that leave no page: the classes are not checked against it.
    let options = PageOptions::new((100.0, 100.0))
        .base(Base::Tailwind)
        .margins(Sides::new(60.0, 0.0, 60.0, 0.0));
    let found = validate(&t, &r, &options);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.contains("leave no page area"));
}

#[test]
fn breakpoints_are_checked_whether_or_not_they_apply() {
    let t = tree(r##"{"type": "div", "className": "2xl:blur-md"}"##);
    let found = validate(
        &t,
        &resources(),
        PageOptions::new((10.0, 10.0)).base(Base::Tailwind),
    );
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].subject.as_deref(), Some("2xl:blur-md"));
    assert!(found[0].hint.as_deref().unwrap().contains("only filter"));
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
        validate(
            &tree(&json),
            &r,
            PageOptions::new(PageSize::A4).base(Base::Tailwind)
        )
        .len(),
        2
    );
    let mut options = PageOptions::new(PageSize::A4).base(Base::Tailwind);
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
        PageOptions::new(PageSize::A4).base(Base::Tailwind),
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
    let found = validate_json(
        b"{",
        &r,
        PageOptions::new(PageSize::A4).base(Base::Tailwind),
    );
    assert_eq!(found[0].code, "ERR_TREEFRAME_INVALID");
    let found = validate_json(
        br##"{"type": "div", "className": "blur"}"##,
        &r,
        PageOptions::new(PageSize::A4).base(Base::Tailwind),
    );
    assert_eq!(found[0].subject.as_deref(), Some("blur"));
}

#[test]
fn diagnostics_serialize_to_json() {
    let found = validate(
        &tree(r##"{"type": "div", "id": "a\"b", "className": "float-left"}"##),
        &resources(),
        PageOptions::new(PageSize::A4).base(Base::Tailwind),
    );
    let json = Diagnostic::list_to_json(&found);
    // Parsed back by an independent reader, field by field.
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    let d = &value[0];
    assert_eq!(d["code"], "ERR_TREEFRAME_UNSUPPORTED");
    assert_eq!(d["path"], "div#a\"b");
    assert_eq!(d["subject"], "float-left");
    assert_eq!(d["message"], "class \"float-left\"");
    assert_eq!(d["hint"], found[0].hint.as_deref().unwrap());
    assert_eq!(d["limit"], serde_json::Value::Null);
    assert_eq!(value.as_array().unwrap().len(), 1);
}

/// Checks `inputs` for the test below, giving how many were trees and how
/// often one was refused.
fn agree_on(inputs: &[std::path::PathBuf], limits: &Limits) -> (usize, usize) {
    let r = resources();
    let (mut checked, mut refused) = (0, 0);
    for input in inputs {
        let data = std::fs::read(input).unwrap();
        let Ok(t) = Tree::from_json_with_limits(&data, limits) else {
            continue;
        };
        checked += 1;
        for (w, h) in [(400.0, 300.0), (1.0, 1.0)] {
            let pages = PageOptions::new((w, h))
                .base(Base::Tailwind)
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
                    // Rendering gets past every check: only what needs
                    // the layout is left, here the page limit.
                    if let Err(e) = render_scenes(&t, &r, &pages) {
                        assert_eq!(
                            e.limit(),
                            Some(otf_typeset::Limit::Pages),
                            "{}: validate passed, but {e}",
                            input.display()
                        );
                    }
                }
            }
        }
        let svg = SvgOptions::new((400.0, 300.0)).base(Base::Tailwind);
        if let Some(first) = validate(&t, &r, &svg).first() {
            let e = render_svg(&t, &r, &svg).unwrap_err();
            assert_eq!(e.to_string(), first.to_string(), "{}", input.display());
        }
    }
    (checked, refused)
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
    // Laying out and drawing hundreds of trees: shared among threads.
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let size = inputs.len().div_ceil(threads);
    let counts: Vec<(usize, usize)> = std::thread::scope(|scope| {
        let running: Vec<_> = inputs
            .chunks(size)
            .map(|inputs| scope.spawn(|| agree_on(inputs, &limits)))
            .collect();
        running
            .into_iter()
            .map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    let checked: usize = counts.iter().map(|c| c.0).sum();
    let refused: usize = counts.iter().map(|c| c.1).sum();
    eprintln!("{checked} trees, {refused} refused");
    assert!(
        checked > 0 && refused > 0,
        "{checked} trees, {refused} refused"
    );
}

/// What layout decides from the tree and its styles (inline alignment,
/// table structure and borders, a paragraph's language and direction,
/// blending, fonts) is reported by `validate` too, with its hint, and is
/// the error rendering stops at.
#[test]
fn layout_checks_are_validated() {
    let r = resources();
    let page = PageOptions::new((400.0, 300.0)).base(Base::Tailwind);
    let span = |attrs: &str| {
        format!(
            r##"{{"type": "p", "lang": "en", "children": [{{"type": "span", {attrs} "children": [{{"type": "#text", "text": "a"}}]}}]}}"##
        )
    };
    let cases: Vec<(String, &str, &str)> = vec![
        (span(r#""className": "align-top","#), "p > span[1]", "align-middle"),
        (
            r##"{"type": "p", "children": [{"type": "span", "className": "inline-block h-4 w-4 align-bottom"}]}"##.into(),
            "p > span[1]",
            "align-middle",
        ),
        (
            r##"{"type": "p", "children": [{"type": "span", "className": "align-super", "children": [{"type": "span", "className": "align-middle", "children": [{"type": "#text", "text": "x"}]}]}]}"##.into(),
            "p > span[1] > span[1]",
            "outermost",
        ),
        (span(r#""className": "align-text-top","#), "p > span[1]", "align-super"),
        (
            r##"{"type": "table", "children": [{"type": "#text", "text": "a"}]}"##.into(),
            "table > #text[1]",
            "anonymous",
        ),
        (
            r##"{"type": "table", "className": "border-collapse", "children": [{"type": "tr", "children": [{"type": "td", "className": "border border-dashed"}]}]}"##.into(),
            "table",
            "border-separate",
        ),
        (
            span(r#""className": "mask-t-from-50%","#),
            "p > span[1]",
            "inline-block",
        ),
        (
            r##"{"type": "p", "children": [{"type": "span", "className": "opacity-50", "children": [{"type": "div", "className": "absolute h-4 w-4"}]}]}"##.into(),
            "p > span[1] > div[1]",
            "inline-block",
        ),
    ];
    for (json, path, in_hint) in &cases {
        let t = tree(json);
        let found = validate(&t, &r, &page);
        assert_eq!(found.len(), 1, "{json}: {found:#?}");
        assert_eq!(found[0].path.as_deref(), Some(*path), "{json}");
        let hint = found[0]
            .hint
            .as_deref()
            .unwrap_or_else(|| panic!("no hint: {json}"));
        assert!(hint.contains(in_hint), "{json}: {hint}");
        let e = render_scenes(&t, &r, &page).unwrap_err();
        assert_eq!(e.to_string(), found[0].to_string(), "{json}");
        let e = render_pdf(
            &t,
            &r,
            &PdfOptions::new((400.0, 300.0)).base(Base::Tailwind),
        )
        .unwrap_err();
        assert_eq!(e.to_string(), found[0].to_string(), "{json}");
    }
    // All of them in one tree: every one reported, in document order.
    let all = format!(
        r##"{{"type": "div", "children": [{}]}}"##,
        cases
            .iter()
            .map(|(j, ..)| j.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let found = validate(&tree(&all), &r, &page);
    assert_eq!(found.len(), cases.len(), "{found:#?}");
    assert_eq!(
        render_scenes(&tree(&all), &r, &page)
            .unwrap_err()
            .to_string(),
        found[0].to_string()
    );
}

/// Text with no font to set it in: one diagnostic for the document, not
/// one per paragraph.
#[test]
fn no_fonts_is_validated_once() {
    let mut r = otf_typeset::Resources::new();
    r.fonts.set_bundled(false);
    let page = PageOptions::new((400.0, 300.0)).base(Base::Tailwind);
    let t = tree(
        r##"{"type": "div", "children": [{"type": "p", "children": [{"type": "#text", "text": "a"}]},
            {"type": "p", "children": [{"type": "#text", "text": "b"}]}]}"##,
    );
    let found = validate(&t, &r, &page);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.starts_with("no fonts"));
    assert_eq!(found[0].path, None);
    assert_eq!(
        render_scenes(&t, &r, &page).unwrap_err().to_string(),
        found[0].to_string()
    );
    // Boxes with no text need no font.
    let t = tree(
        r##"{"type": "div", "className": "h-4 bg-red-500", "children": [{"type": "#text", "text": "  "}]}"##,
    );
    assert_eq!(validate(&t, &r, &page), []);
    assert!(render_scenes(&t, &r, &page).is_ok());
}

/// Only what needs the layout is left to rendering: more pages than
/// `max_pages`, and a link to an id that lands on no page.
#[test]
fn only_layout_results_are_render_only() {
    let r = resources();
    let tall = r##"{"type": "div", "className": "h-[2000px]"}"##;
    let options = PdfOptions::new((400.0, 300.0))
        .base(Base::Tailwind)
        .max_pages(2);
    assert_eq!(validate(&tree(tall), &r, &options), []);
    let e = render_pdf(&tree(tall), &r, &options).unwrap_err();
    assert_eq!(e.limit(), Some(otf_typeset::Limit::Pages));
    let hidden = r##"{"type": "div", "children": [{"type": "a", "href": "#x", "children": [{"type": "#text", "text": "go"}]},
        {"type": "div", "id": "x", "className": "hidden"}]}"##;
    assert_eq!(
        validate(&tree(hidden), &r, PdfOptions::letter().base(Base::Tailwind)),
        []
    );
    assert!(
        render_pdf(
            &tree(hidden),
            &r,
            &PdfOptions::letter().base(Base::Tailwind)
        )
        .is_err()
    );
}

/// `dark:` classes are checked in both schemes, applying or not.
#[test]
fn dark_classes_are_validated_in_every_scheme() {
    let r = resources();
    let t = tree(r#"{"type":"div","className":"dark:blur-md dark:hover:p-2 dark:p-4"}"#);
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let options = PageOptions::new(PageSize::A4).color_scheme(scheme);
        let found = validate(&t, &r, options);
        let subjects: Vec<_> = found.iter().filter_map(|d| d.subject.as_deref()).collect();
        assert_eq!(subjects, ["dark:blur-md", "dark:hover:p-2"], "{scheme:?}");
        assert!(found.iter().all(|d| d.hint.is_some()), "{found:?}");
    }
}

/// Shadows: `validate` and every render refuse the same ones with the same
/// words, and every render takes the ones it passes.
#[test]
fn validate_and_render_agree_on_shadows() {
    let r = resources();
    let shadowed = |class: &str, style: &str| {
        tree(&format!(
            r##"{{"type":"div","className":"p-8","children":[{{"type":"div","className":"h-8 {class}","style":{{{style}}}}},{{"type":"p","children":[{{"type":"span","className":"{class}","style":{{{style}}},"children":[{{"type":"#text","text":"a b"}}]}}]}}]}}"##
        ))
    };
    let style = |value: &str| format!(r##""boxShadow":"{value}""##);
    let bad = [
        ("", style("1px"), "ERR_TREEFRAME_INVALID"),
        ("", style("0 0 -1px red"), "ERR_TREEFRAME_INVALID"),
        ("", style("0 0 10% red"), "ERR_TREEFRAME_INVALID"),
        ("", style("0 0 5px var(--x)"), "ERR_TREEFRAME_INVALID"),
        ("", style("0 0 5px red blue"), "ERR_TREEFRAME_INVALID"),
        (
            "",
            r##""backdropFilter":"blur(2px)""##.into(),
            "ERR_TREEFRAME_UNSUPPORTED",
        ),
        ("shadow-huge", String::new(), "ERR_TREEFRAME_UNSUPPORTED"),
        ("shadow-[1px]", String::new(), "ERR_TREEFRAME_UNSUPPORTED"),
        ("shadow-inherit", String::new(), "ERR_TREEFRAME_UNSUPPORTED"),
        ("ring-[1em]", String::new(), "ERR_TREEFRAME_UNSUPPORTED"),
        ("ring-2/50", String::new(), "ERR_TREEFRAME_UNSUPPORTED"),
        ("inset-shadow", String::new(), "ERR_TREEFRAME_UNSUPPORTED"),
        (
            "drop-shadow-huge",
            String::new(),
            "ERR_TREEFRAME_UNSUPPORTED",
        ),
    ];
    for (class, style, code) in &bad {
        let t = shadowed(class, style);
        let what = format!("{class} {style}");
        let found = validate(
            &t,
            &r,
            PageOptions::new((200.0, 200.0)).base(Base::Tailwind),
        );
        // The box and the span each.
        assert_eq!(found.len(), 2, "{what}: {found:#?}");
        assert_eq!(found[0].code, *code, "{what}");
        assert!(found[0].subject.is_some(), "{what}");
        let first = found[0].to_string();
        let errors = [
            render_image(
                &t,
                &r,
                &ImageOptions::new((200.0, 200.0)).base(Base::Tailwind),
            )
            .err(),
            render_svg(
                &t,
                &r,
                &SvgOptions::new((200.0, 200.0)).base(Base::Tailwind),
            )
            .err(),
            render_pdf(
                &t,
                &r,
                &PdfOptions::new((200.0, 200.0)).base(Base::Tailwind),
            )
            .err(),
        ];
        for e in errors {
            assert_eq!(e.unwrap().to_string(), first, "{what}");
        }
    }
    let good = [
        ("shadow-md", String::new()),
        (
            "shadow-2xl shadow-red-500/50 inset-shadow-sm ring-4 ring-inset inset-ring",
            String::new(),
        ),
        ("ring-2 ring-offset-2 dark:shadow-lg", String::new()),
        ("", style("none")),
        (
            "",
            style("0 0 0 -100px red, inset 0 0 0 -5px blue, -3px 2em 1vw 1rem"),
        ),
        (
            "",
            style("0 0 1e38px 1e38px red, 1e38px 0 0 red, inset 1e38px 0 0 1e38px"),
        ),
    ];
    for (class, style) in &good {
        let t = shadowed(class, style);
        let what = format!("{class} {style}");
        let found = validate(
            &t,
            &r,
            PageOptions::new((200.0, 200.0)).base(Base::Tailwind),
        );
        assert_eq!(found, [], "{what}");
        render_image(
            &t,
            &r,
            &ImageOptions::new((200.0, 200.0)).base(Base::Tailwind),
        )
        .unwrap();
        render_svg(
            &t,
            &r,
            &SvgOptions::new((200.0, 200.0)).base(Base::Tailwind),
        )
        .unwrap();
        render_pdf(
            &t,
            &r,
            &PdfOptions::new((200.0, 200.0)).base(Base::Tailwind),
        )
        .unwrap();
    }
}

/// PDF has no conic gradients: each is named under PDF output, and only there.
#[cfg(all(feature = "pdf", feature = "svg", feature = "raster"))]
#[test]
fn conic_gradients_are_unsupported_in_pdf_only() {
    use otf_typeset::Resources;
    let json = r##"{"type": "div", "children": [
        {"type": "p", "className": "h-9 bg-conic from-red-500 to-blue-500"},
        {"type": "p", "className": "h-9 bg-linear-to-r from-red-500 to-blue-500"},
        {"type": "div", "className": "hidden", "children": [
            {"type": "p", "className": "h-9 bg-conic from-red-500"}]},
        {"type": "p", "children": [{"type": "#text", "text": "a"}, {"type": "span",
            "style": {"backgroundImage": "repeating-conic-gradient(red, blue 9deg)"},
            "children": [{"type": "#text", "text": "b"}]}]},
        {"type": "div", "style": {"height": 9, "backgroundColor": "red",
            "maskImage": "conic-gradient(black, transparent)"}}]}"##;
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    let r = Resources::new();
    let size = (200.0, 200.0);
    let pdf = PdfOptions::new(size).base(Base::Tailwind);
    let found = validate(&tree, &r, &pdf);
    let paths: Vec<_> = found.iter().filter_map(|d| d.path.as_deref()).collect();
    assert_eq!(
        paths,
        ["div > p[1]", "div > p[3] > span[1]", "div > div[2]"]
    );
    for d in &found {
        assert_eq!(d.code, "ERR_TREEFRAME_UNSUPPORTED");
        assert_eq!(d.subject.as_deref(), Some("conic-gradient"));
        assert!(d.hint.is_some());
    }
    let e = render_pdf(&tree, &r, &pdf).unwrap_err();
    assert_eq!(e.to_string(), found[0].to_string());
    // Images and SVG draw them.
    let image = ImageOptions::new(size).base(Base::Tailwind);
    assert!(validate(&tree, &r, &image).is_empty());
    assert!(render_image(&tree, &r, &image).is_ok());
    let svg = SvgOptions::new(size).base(Base::Tailwind);
    assert!(validate(&tree, &r, &svg).is_empty());
    // What is not displayed is not refused.
    let hidden = r#"{"type": "p", "className": "hidden bg-conic from-red-500"}"#;
    let hidden = Tree::from_json(hidden.as_bytes()).unwrap();
    assert!(validate(&hidden, &r, &pdf).is_empty());
    assert!(render_pdf(&hidden, &r, &pdf).is_ok());
}
