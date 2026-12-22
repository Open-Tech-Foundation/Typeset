//! The CSS core alone: base styles and `style` objects, in every build, with
//! or without the `tailwind` feature.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_typeset_style::{
    Base, BorderStyle, BoxSizing, ComputedStyle, Display, FontStyle, FontWeight, Length,
    LengthAuto, ListStyleType, Media, Styles, TextAlign, Theme, compute,
};
use otf_typeset_tree::{Error, ErrorCode, Tree};

fn compute_with(json: &str, base: Base) -> Result<Styles, Error> {
    let tree = Tree::from_json(json.as_bytes())?;
    compute(&tree, &Theme::new(), base, Media::new(800.0, 600.0))
}

fn browser(json: &str) -> Vec<ComputedStyle> {
    let styles = compute_with(json, Base::Browser).unwrap();
    styles.iter().cloned().collect()
}

fn tag(tag: &str) -> ComputedStyle {
    browser(&format!(
        r#"{{"type":"div","children":[{{"type":"{tag}"}}]}}"#
    ))
    .swap_remove(1)
}

fn margins(s: &ComputedStyle) -> (LengthAuto, LengthAuto) {
    (s.margin_top, s.margin_bottom)
}

fn px(v: f32) -> LengthAuto {
    LengthAuto::Length(Length::Px(v))
}

/// The HTML spec's sizes and margins: §15.3.6 (headings), §15.3.3 (flow
/// content).
#[test]
fn headings_and_paragraphs() {
    for (name, size, margin) in [
        ("h1", 2.0, 0.67),
        ("h2", 1.5, 0.83),
        ("h3", 1.17, 1.0),
        ("h4", 1.0, 1.33),
        ("h5", 0.83, 1.67),
        ("h6", 0.67, 2.33),
    ] {
        let s = tag(name);
        let (Length::Px(got), LengthAuto::Length(Length::Px(m))) = (s.font_size, s.margin_top)
        else {
            panic!("{name}: {:?} {:?}", s.font_size, s.margin_top)
        };
        assert!((got - 16.0 * size).abs() < 0.01, "{name}: {got}");
        assert!((m - got * margin).abs() < 0.01, "{name}: {m}");
        assert_eq!(s.font_weight, FontWeight::Weight(700), "{name}");
    }
    assert_eq!(margins(&tag("p")), (px(16.0), px(16.0)));
    assert_eq!(tag("p").font_weight, FontWeight::Weight(400));
    let quote = tag("blockquote");
    assert_eq!(margins(&quote), (px(16.0), px(16.0)));
    assert_eq!(
        (quote.margin_left, quote.margin_right),
        (px(40.0), px(40.0))
    );
    assert_eq!(margins(&tag("section")), (px(0.0), px(0.0)));
    assert_eq!(tag("address").font_style, FontStyle::Italic);
}

#[test]
fn lists_nest() {
    let li = r#"{"type":"li"}"#;
    let inner = format!(r#"{{"type":"ul","children":[{li}]}}"#);
    let middle = format!(r#"{{"type":"ul","children":[{{"type":"li","children":[{inner}]}}]}}"#);
    let s = browser(&format!(
        r#"{{"type":"ul","children":[{{"type":"li","children":[{middle}]}}]}}"#
    ));
    // ul li ul li ul li
    assert_eq!(s[1].display, Display::ListItem);
    let types: Vec<_> = [1, 3, 5].map(|i| s[i].list_style_type).to_vec();
    assert_eq!(
        types,
        [
            ListStyleType::Disc,
            ListStyleType::Circle,
            ListStyleType::Square
        ]
    );
    assert_eq!(margins(&s[0]), (px(16.0), px(16.0)));
    assert_eq!(margins(&s[2]), (px(0.0), px(0.0)), "nested lists have none");
    assert_eq!(s[0].padding_left, Length::Px(40.0));
    let s = browser(&format!(r#"{{"type":"ol","dir":"rtl","children":[{li}]}}"#));
    assert_eq!(s[1].list_style_type, ListStyleType::Decimal);
    assert_eq!(s[0].padding_right, Length::Px(40.0), "the start side");
    assert_eq!(s[0].padding_left, Length::Px(0.0));
}

#[test]
fn links_and_cells() {
    let s = browser(
        r##"{"type":"div","children":[
            {"type":"a","href":"https://example.com/"}, {"type":"a"}]}"##,
    );
    assert_ne!(s[1].color, s[0].color, "a link is blue");
    assert_eq!(s[2].color, s[0].color, "an a without href is not a link");
    let table = r#"{"type":"table","style":{ALIGN},"children":[{"type":"tr","children":[{"type":"th"},{"type":"td"}]}]}"#;
    let s = browser(&table.replace("ALIGN", ""));
    let th = s
        .iter()
        .find(|s| s.font_weight == FontWeight::Weight(700))
        .unwrap();
    assert_eq!(th.text_align, TextAlign::Center);
    assert_eq!(th.padding_top, Length::Px(1.0));
    let s = browser(&table.replace("ALIGN", r#""textAlign":"right""#));
    let th = s
        .iter()
        .find(|s| s.font_weight == FontWeight::Weight(700))
        .unwrap();
    assert_eq!(
        th.text_align,
        TextAlign::Right,
        "th takes an alignment set above it"
    );
}

/// `font-family: monospace` alone starts from 13 px. Every size is what
/// Chrome computes for the same HTML.
#[test]
fn monospace_starts_from_13_px() {
    let code = |style: &str, children: &str| {
        format!(r#"{{"type":"code","style":{{{style}}},"children":[{children}]}}"#)
    };
    let span = |style: &str| format!(r#"{{"type":"span","style":{{{style}}}}}"#);
    let under = |tag: &str, style: &str, child: &str| {
        format!(r#"{{"type":"{tag}","style":{{{style}}},"children":[{child}]}}"#)
    };
    let plain = code("", "");
    // The last node's font size.
    let cases = [
        (plain.clone(), 13.0),
        (under("div", "", &plain), 13.0),
        // Once, however deep.
        (under("pre", "", &plain), 13.0),
        (under("h1", "", &plain), 26.0),
        (under("div", r#""fontSize":"150%""#, &plain), 19.5),
        // A set size stays, set above it or on it.
        (under("div", r#""fontSize":20"#, &plain), 20.0),
        (under("div", r#""fontSize":"1rem""#, &plain), 16.0),
        (code(r#""fontSize":20"#, ""), 20.0),
        (
            code(r#""fontSize":20"#, &span(r#""fontFamily":"serif""#)),
            20.0,
        ),
        // A relative one scales.
        (code(r#""fontSize":"1em""#, ""), 13.0),
        (code(r#""fontSize":"50%""#, ""), 6.5),
        (code("", &span(r#""fontSize":"2em""#)), 26.0),
        (code("", r#"{"type":"small"}"#), 13.0 / 1.2),
        // Leaving monospace undoes it.
        (code("", &span(r#""fontFamily":"sans-serif""#)), 16.0),
        // Exactly the one generic name, in any case.
        (span(r#""fontFamily":"MONOSPACE""#), 13.0),
        (span(r#""fontFamily":"monospace, monospace""#), 16.0),
        (span(r#""fontFamily":"Arial, monospace""#), 16.0),
    ];
    for (json, want) in cases {
        let Length::Px(got) = browser(&json).pop().unwrap().font_size else {
            panic!("{json}");
        };
        assert!((got - want).abs() < 0.001, "{json}: {got}, not {want}");
    }
    // `em` lengths follow the computed size.
    assert_eq!(margins(&tag("pre")), (px(13.0), px(13.0)));
    // Tailwind's base keeps 16 px.
    let s = compute_with(&under("div", "", &plain), Base::Tailwind).unwrap();
    assert_eq!(s.get(1).unwrap().font_size, Length::Px(16.0));
}

/// `Base::Tailwind` is in every build: the preflight's resets.
#[test]
fn the_tailwind_base_resets() {
    let json =
        r#"{"type":"div","children":[{"type":"p"},{"type":"ul","children":[{"type":"li"}]}]}"#;
    let s = compute_with(json, Base::Tailwind).unwrap();
    let s: Vec<_> = s.iter().collect();
    assert_eq!(margins(s[1]), (px(0.0), px(0.0)));
    assert_eq!(s[3].list_style_type, ListStyleType::None);
    assert_eq!(s[1].box_sizing, BoxSizing::BorderBox);
    assert_eq!(browser(json)[1].box_sizing, BoxSizing::ContentBox);
    assert_eq!(Base::default(), Base::Browser);
}

/// CSS's initial border is `medium none`: a style alone draws 3 px, a width
/// alone nothing.
#[test]
fn borders_start_medium_none() {
    let one = |style: &str| browser(&format!(r#"{{"type":"div","style":{{{style}}}}}"#)).remove(0);
    let s = one(r#""borderStyle":"solid""#);
    assert_eq!(
        (s.border_top_style, s.border_top_width),
        (BorderStyle::Solid, Length::Px(3.0))
    );
    let s = one(r#""borderWidth":4"#);
    assert_eq!(
        (s.border_top_style, s.border_top_width),
        (BorderStyle::None, Length::Px(0.0))
    );
}

#[test]
fn list_and_box_properties() {
    let s = browser(
        r#"{"type":"div","style":{"boxSizing":"border-box","listStyle":"square outside"},
            "children":[{"type":"p"}]}"#,
    );
    assert_eq!(s[0].box_sizing, BoxSizing::BorderBox);
    assert_eq!(s[1].box_sizing, BoxSizing::ContentBox, "not inherited");
    assert_eq!(s[1].list_style_type, ListStyleType::Square, "inherited");
    let e = compute_with(
        r#"{"type":"ul","style":{"listStylePosition":"inside"}}"#,
        Base::Browser,
    )
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Unsupported);
    assert!(e.hint().is_some(), "{e}");
}

#[test]
fn marker_text() {
    let text = |t: ListStyleType, n| t.text(n).unwrap();
    assert_eq!(text(ListStyleType::Decimal, 10), "10. ");
    assert_eq!(text(ListStyleType::LowerAlpha, 1), "a. ");
    assert_eq!(text(ListStyleType::LowerAlpha, 27), "aa. ");
    assert_eq!(text(ListStyleType::UpperAlpha, 26), "Z. ");
    assert_eq!(text(ListStyleType::LowerRoman, 1994), "mcmxciv. ");
    assert_eq!(text(ListStyleType::UpperRoman, 4), "IV. ");
    // Past 3999 roman numerals fall back to decimal (CSS Counter Styles 3).
    assert_eq!(text(ListStyleType::UpperRoman, 4000), "4000. ");
    assert_eq!(ListStyleType::Disc.text(1), None);
}

#[cfg(not(feature = "tailwind"))]
#[test]
fn a_class_name_needs_the_feature() {
    let e = compute_with(r#"{"type":"div","className":"p-4"}"#, Base::Browser).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Unsupported);
    assert!(e.to_string().contains("\"p-4\""), "{e}");
    assert!(e.hint().unwrap().contains("`style`"), "{:?}", e.hint());
    assert!(compute_with(r#"{"type":"div","className":""}"#, Base::Tailwind).is_ok());
}
