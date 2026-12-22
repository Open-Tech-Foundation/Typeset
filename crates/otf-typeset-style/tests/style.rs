//! End-to-end: trees through `compute`, from classes and `style` objects to
//! computed styles, and the errors unsupported input gives.
// Written with Tailwind classes; `style`-only trees are tested in every build.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_typeset_style::{
    Base, BorderCollapse, BorderSpacing, BorderStyle, BreakBetween, Color, ColorScheme,
    ComputedStyle, Direction, Display, FontWeight, Length, LengthAuto, LineHeight, Media, Size,
    Styles, TableLayout, TextAlign, Theme, VerticalAlign, ZIndex, compute,
};
use otf_typeset_tree::{Element, ErrorCode, Limits, Node, Tag, Tree};

const A4: Media = Media::new(794.0, 1123.0);

fn styles_with(json: &str, theme: &Theme, media: Media) -> Result<Styles, otf_typeset_tree::Error> {
    compute(
        &Tree::from_json(json.as_bytes())?,
        theme,
        Base::Tailwind,
        media,
    )
}

fn styles(json: &str) -> Styles {
    styles_with(json, &Theme::new(), A4).unwrap()
}

/// The style of a lone element with these classes.
fn one(class: &str) -> ComputedStyle {
    styles(&format!(r##"{{"type":"div","className":"{class}"}}"##))
        .get(0)
        .unwrap()
        .clone()
}

fn error(json: &str) -> String {
    styles_with(json, &Theme::new(), A4)
        .unwrap_err()
        .to_string()
}

fn ink(text: &str) -> Color {
    let tree =
        Tree::from_json(format!(r##"{{"type":"div","style":{{"color":"{text}"}}}}"##).as_bytes())
            .unwrap();
    compute(&tree, &Theme::new(), Base::Tailwind, A4)
        .unwrap()
        .get(0)
        .unwrap()
        .color
        .clone()
}

#[test]
fn one_style_per_non_text_node_in_document_order() {
    let s = styles(
        r##"{"type":"div","className":"p-1","children":[
            {"type":"#text","text":"a"},
            {"type":"p","className":"p-2","children":[{"type":"span","className":"p-3"}]},
            {"type":"img","src":"x","className":"p-4"}]}"##,
    );
    assert_eq!(s.len(), 4);
    assert!(!s.is_empty());
    let pads: Vec<_> = s.iter().map(|s| s.padding_top).collect();
    assert_eq!(
        pads,
        [
            Length::Px(4.0),
            Length::Px(8.0),
            Length::Px(12.0),
            Length::Px(16.0)
        ]
    );
}

#[test]
fn page_and_tag_defaults() {
    let s = styles(
        r##"{"type":"div","children":[
            {"type":"h1"},{"type":"th"},{"type":"strong"},{"type":"small"},{"type":"code"},
            {"type":"img","src":"x"},{"type":"span"},{"type":"table"},{"type":"a","href":"https://x.org"}]}"##,
    );
    let root = s.get(0).unwrap();
    assert_eq!(root.display, Display::Block);
    assert_eq!(root.line_height, LineHeight::Number(1.5));
    assert_eq!(root.font_size, Length::Px(16.0));
    assert!(
        root.font_family.iter().any(|f| f == "sans-serif"),
        "{:?}",
        root.font_family
    );
    // Preflight: headings inherit size and weight; Typeset avoids a break after them.
    let h1 = s.get(1).unwrap();
    assert_eq!(
        (h1.font_size, h1.font_weight),
        (Length::Px(16.0), FontWeight::Weight(400))
    );
    assert_eq!(h1.break_after, BreakBetween::Avoid);
    let th = s.get(2).unwrap();
    assert_eq!(
        (th.display, th.font_weight, th.text_align),
        (
            Display::TableCell,
            FontWeight::Weight(700),
            TextAlign::Center
        )
    );
    assert_eq!(s.get(3).unwrap().font_weight, FontWeight::Weight(700));
    assert_eq!(s.get(4).unwrap().font_size, Length::Px(12.8));
    assert!(
        s.get(5)
            .unwrap()
            .font_family
            .iter()
            .any(|f| f == "monospace")
    );
    let img = s.get(6).unwrap();
    assert_eq!(
        (img.display, img.max_width),
        (Display::Block, Size::Length(Length::Percent(100.0)))
    );
    assert_eq!(s.get(7).unwrap().display, Display::Inline);
    assert_eq!(s.get(8).unwrap().display, Display::Table);
    assert!(!s.get(9).unwrap().text_decoration_line.underline);
    // Preflight borders: solid, zero width, the text colour.
    assert_eq!(root.border_top_style, BorderStyle::Solid);
    assert_eq!(root.border_top_width, Length::ZERO);
    assert_eq!(root.border_top_color, root.color);
}

#[test]
fn inheritance_and_relative_values() {
    let s = styles(
        r##"{"type":"div","className":"text-2xl text-red-500 font-semibold border","children":[
            {"type":"p","className":"text-[0.5em] p-[2em]","style":{"fontWeight":"lighter"},"children":[{"type":"b","className":"w-[50vw] h-[10vh]"}]}]}"##,
    );
    let root = s.get(0).unwrap();
    assert_eq!(root.font_size, Length::Px(24.0));
    // `currentcolor` borders take the text colour.
    assert_eq!(root.border_top_color, root.color);
    let p = s.get(1).unwrap();
    assert_eq!(p.font_size, Length::Px(12.0));
    assert_eq!(p.padding_left, Length::Px(24.0));
    assert_eq!(p.color, root.color);
    assert_eq!(
        p.border_top_width,
        Length::ZERO,
        "border widths do not inherit"
    );
    assert_eq!(p.font_weight, FontWeight::Weight(400), "lighter than 600");
    let b = s.get(2).unwrap();
    assert_eq!(b.font_weight, FontWeight::Weight(700), "bolder than 400");
    assert_eq!(b.width, Size::Length(Length::Px(397.0)));
    assert_eq!(b.height, Size::Length(Length::Px(112.3)));
}

#[test]
fn class_order_in_the_attribute_does_not_matter() {
    assert_eq!(one("p-4 pt-0"), one("pt-0 p-4"));
    assert_eq!(one("pt-0 p-4").padding_top, Length::ZERO);
    assert_eq!(
        one("leading-6 text-sm").line_height,
        LineHeight::Length(Length::Px(24.0))
    );
    assert_eq!(one("text-sm leading-6"), one("leading-6 text-sm"));
    assert_eq!(one("block hidden"), one("hidden block"));
    assert_eq!(one("p-4 p-4"), one("p-4"));
}

#[test]
fn space_and_divide_reach_every_child_but_the_last() {
    let s = styles(
        r##"{"type":"div","className":"space-y-4 divide-y divide-dashed","children":[
            {"type":"p"},{"type":"#text","text":"between"},{"type":"p","className":"mb-1"},{"type":"p"},{"type":"#text","text":"after"}]}"##,
    );
    let (first, second, last) = (s.get(1).unwrap(), s.get(2).unwrap(), s.get(3).unwrap());
    assert_eq!(first.margin_bottom, LengthAuto::Length(Length::Px(16.0)));
    assert_eq!(first.border_bottom_width, Length::Px(1.0));
    assert_eq!(first.border_bottom_style, BorderStyle::Dashed);
    // The child's own class wins over its parent's rule.
    assert_eq!(second.margin_bottom, LengthAuto::Length(Length::Px(4.0)));
    assert_eq!(last.margin_bottom, LengthAuto::Length(Length::ZERO));
    assert_eq!(last.border_bottom_width, Length::ZERO);
    assert_eq!(
        s.get(0).unwrap().margin_bottom,
        LengthAuto::Length(Length::ZERO)
    );
}

#[test]
fn style_object_wins_over_classes() {
    let s = styles(
        r##"{"type":"div","className":"p-4 opacity-50 text-sm","style":{"paddingTop":3,"opacity":0.25,"lineHeight":2,"borderTop":"2px dashed #ff0000","margin":"1px 2px"}}"##,
    );
    let d = s.get(0).unwrap();
    assert_eq!(d.padding_top, Length::Px(3.0));
    assert_eq!(d.padding_left, Length::Px(16.0));
    assert_eq!(d.opacity, 0.25);
    assert_eq!(d.line_height, LineHeight::Number(2.0));
    assert_eq!(d.margin_left, LengthAuto::Length(Length::Px(2.0)));
    assert_eq!(d.border_top_style, BorderStyle::Dashed);
    assert_eq!(d.border_top_width, Length::Px(2.0));
    assert_eq!(d.border_left_width, Length::ZERO);
    let e = error(r##"{"type":"div","style":{"borderTop":"2px 3px"}}"##);
    assert!(
        e.starts_with("ERR_TYPESET_INVALID: style property \"borderTop\""),
        "{e}"
    );
}

#[test]
fn breakpoints_follow_the_page_width_and_print_always_applies() {
    let json = r##"{"type":"div","className":"p-1 md:p-2 lg:p-3 print:mt-4"}"##;
    let at = |width| {
        styles_with(json, &Theme::new(), Media::new(width, 500.0))
            .unwrap()
            .get(0)
            .unwrap()
            .clone()
    };
    assert_eq!(at(767.0).padding_top, Length::Px(4.0));
    assert_eq!(at(768.0).padding_top, Length::Px(8.0));
    assert_eq!(at(1024.0).padding_top, Length::Px(12.0));
    assert_eq!(at(10.0).margin_top, LengthAuto::Length(Length::Px(16.0)));
    let mut theme = Theme::new();
    theme.set("--breakpoint-md", "30rem").unwrap();
    let s = styles_with(json, &theme, Media::new(500.0, 500.0)).unwrap();
    assert_eq!(s.get(0).unwrap().padding_top, Length::Px(8.0));
}

#[test]
fn theme_overrides_reach_classes_and_fonts() {
    let mut theme = Theme::new();
    theme.set("--color-brand", "#0f766e").unwrap();
    theme
        .set("--default-font-family", "Inter, sans-serif")
        .unwrap();
    let s = styles_with(
        r##"{"type":"div","className":"text-brand bg-brand/50"}"##,
        &theme,
        A4,
    )
    .unwrap();
    let d = s.get(0).unwrap();
    assert_eq!(d.color, ink("#0f766e"));
    assert_eq!(d.font_family, ["Inter", "sans-serif"]);
    let e = styles_with(
        r##"{"type":"div","className":"text-brand"}"##,
        &Theme::new(),
        A4,
    )
    .unwrap_err();
    assert_eq!(
        e.to_string(),
        "ERR_TYPESET_UNSUPPORTED: class \"text-brand\" at div"
    );
}

#[test]
fn unsupported_input_fails_loudly_with_its_path() {
    let json = r##"{"type":"div","id":"invoice","children":[{"type":"p"},{"type":"p","className":"flex float-left"}]}"##;
    let e = error(json);
    assert!(
        e.starts_with(
            "ERR_TYPESET_UNSUPPORTED: class \"float-left\" at div#invoice > p[2]. Hint: "
        ),
        "{e}"
    );
    let e = error(r##"{"type":"div","className":"hover:p-2"}"##);
    assert!(e.contains("variant \"hover:\""), "{e}");
    // A breakpoint that does not apply is still checked.
    let e = styles_with(
        r##"{"type":"div","className":"2xl:shadow-md"}"##,
        &Theme::new(),
        Media::new(10.0, 10.0),
    )
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Unsupported);
    let e = error(r##"{"type":"div","style":{"cursor":"pointer"}}"##);
    assert_eq!(
        e,
        "ERR_TYPESET_UNSUPPORTED: style property \"cursor\" at div. Hint: It has no effect on a page: remove it."
    );
    // zIndex is supported, in the style object as in classes.
    let s = styles(r##"{"type":"div","style":{"zIndex":"-2"}}"##);
    assert_eq!(s.get(0).unwrap().z_index, ZIndex::Index(-2));
    let e = error(r##"{"type":"div","style":{"width":"wide"}}"##);
    assert!(
        e.starts_with("ERR_TYPESET_INVALID: style property \"width\""),
        "{e}"
    );
    let mut theme = Theme::new();
    theme.remove("--breakpoint-md");
    let e = styles_with(r##"{"type":"div","className":"md:p-2"}"##, &theme, A4).unwrap_err();
    assert!(e.to_string().contains("--breakpoint-md"), "{e}");
}

#[test]
fn transforms_and_gradients_combine_their_classes() {
    let d = one("translate-x-2 -translate-y-1/2 scale-x-150 rotate-45");
    assert_eq!(d.translate.x, Length::Px(8.0));
    assert_eq!(d.translate.y, Length::Percent(-50.0));
    assert_eq!((d.scale.x, d.scale.y), (1.5, 1.0));
    assert_eq!(d.rotate, 45.0);
    assert_eq!(
        one("bg-linear-to-r").background_image,
        otf_typeset_style::BackgroundImage::None
    );
    let otf_typeset_style::BackgroundImage::Linear(g) =
        one("bg-linear-to-r from-current to-red-500/50").background_image
    else {
        panic!()
    };
    assert_eq!(g.stops.len(), 2);
    assert_eq!(g.stops[0].color, ink("black"));
}

#[test]
fn deep_trees_do_not_overflow_the_stack() {
    // Styling keeps its own stack: 1,000 levels (past the default
    // max_depth of 128) on a 256 KiB thread.
    let depth = 1000;
    let mut node: Node = Element::new(Tag::Div).class_name("p-1").into();
    for _ in 1..depth {
        node = Element::new(Tag::Div).class_name("p-1").child(node).into();
    }
    let tree = Tree::with_limits(node, &Limits::new().max_depth(1024)).unwrap();
    let count = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            compute(&tree, &Theme::new(), Base::Tailwind, A4)
                .unwrap()
                .len()
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(count, depth);
}

// ---- dir and lang ----------------------------------------------------------

fn dir_styles(json: &str) -> Vec<ComputedStyle> {
    styles(json).iter().cloned().collect()
}

#[test]
fn dir_sets_direction_and_is_inherited() {
    let s = dir_styles(
        r#"{"type": "div", "dir": "rtl", "children": [
            {"type": "p", "children": [{"type": "span"}]},
            {"type": "p", "dir": "ltr", "children": [{"type": "span"}]}]}"#,
    );
    let d: Vec<Direction> = s.iter().map(|s| s.direction).collect();
    use Direction::{Ltr, Rtl};
    assert_eq!(d, [Rtl, Rtl, Rtl, Ltr, Ltr]);
    // Left to right when nothing sets it; `text-align` starts at the start.
    let plain = one("");
    assert_eq!(plain.direction, Ltr);
    assert_eq!(plain.text_align, TextAlign::Start);
    assert_eq!(one("text-start").text_align, TextAlign::Start);
    assert_eq!(one("text-end").text_align, TextAlign::End);
}

#[test]
fn dir_auto_takes_the_first_strong_character() {
    let dir = |inner: &str| {
        dir_styles(&format!(
            r#"{{"type": "p", "dir": "auto", "children": [{inner}]}}"#
        ))[0]
            .direction
    };
    let t = |text: &str| format!(r##"{{"type": "#text", "text": "{text}"}}"##);
    assert_eq!(dir(&t("שלום world")), Direction::Rtl);
    assert_eq!(dir(&t("مرحبا")), Direction::Rtl);
    assert_eq!(dir(&t("hello שלום")), Direction::Ltr);
    // Digits, punctuation and spaces are weak or neutral: skipped.
    assert_eq!(dir(&t("123, (!) שלום")), Direction::Rtl);
    assert_eq!(dir(&t("2024 Ünïcode")), Direction::Ltr);
    // No strong character: left to right.
    assert_eq!(dir(&t("42 — 7")), Direction::Ltr);
    assert_eq!(dir(""), Direction::Ltr);
    // Text inside children counts, in document order…
    assert_eq!(
        dir(&format!(
            r#"{{"type": "span", "children": [{}]}}, {}"#,
            t(" "),
            t("שלום")
        )),
        Direction::Rtl
    );
    // …but not inside a child with a `dir` of its own.
    assert_eq!(
        dir(&format!(
            r#"{{"type": "span", "dir": "ltr", "children": [{}]}}, {}"#,
            t("abc"),
            t("שלום")
        )),
        Direction::Rtl
    );
    // Children of an `auto` element inherit what it resolved to.
    let s = dir_styles(&format!(
        r#"{{"type": "p", "dir": "auto", "children": [{}, {{"type": "span"}}]}}"#,
        t("שלום")
    ));
    assert_eq!(s[1].direction, Direction::Rtl);
}

#[test]
fn rtl_and_ltr_variants_follow_dir() {
    let json = |dir: &str| {
        format!(
            r#"{{"type": "div", {dir} "children": [{{"type": "p",
                "className": "rtl:text-right ltr:text-left md:rtl:pr-2 rtl:pl-3"}}]}}"#
        )
    };
    let rtl = &dir_styles(&json(r#""dir": "rtl","#))[1];
    assert_eq!(rtl.text_align, TextAlign::Right);
    assert_eq!(rtl.padding_right, Length::Px(8.0));
    assert_eq!(rtl.padding_left, Length::Px(12.0));
    let ltr = &dir_styles(&json(""))[1];
    assert_eq!(ltr.text_align, TextAlign::Left);
    assert_eq!(ltr.padding_right, Length::ZERO);
    assert_eq!(ltr.padding_left, Length::ZERO);
    // md: still needs its width.
    let narrow = styles_with(
        &json(r#""dir": "rtl","#),
        &Theme::new(),
        Media::new(500.0, 800.0),
    )
    .unwrap();
    assert_eq!(narrow.get(1).unwrap().padding_right, Length::ZERO);
}

#[test]
fn logical_classes_flip_in_right_to_left_elements() {
    let both = |class: &str| {
        let json = |dir: &str| {
            format!(
                r#"{{"type": "div", "dir": "{dir}", "className": "{class}", "children": [{{"type": "p"}}, {{"type": "p"}}]}}"#
            )
        };
        (dir_styles(&json("ltr")), dir_styles(&json("rtl")))
    };
    let (ltr, rtl) = both("ps-4 me-2 border-s-2 rounded-ss-lg");
    assert_eq!(ltr[0].padding_left, Length::Px(16.0));
    assert_eq!(rtl[0].padding_right, Length::Px(16.0));
    assert_eq!(rtl[0].padding_left, Length::ZERO);
    assert_eq!(ltr[0].margin_right, LengthAuto::Length(Length::Px(8.0)));
    assert_eq!(rtl[0].margin_left, LengthAuto::Length(Length::Px(8.0)));
    assert_eq!(ltr[0].border_left_width, Length::Px(2.0));
    assert_eq!(rtl[0].border_right_width, Length::Px(2.0));
    assert_eq!(rtl[0].border_right_style, BorderStyle::Solid);
    assert_eq!(rtl[0].border_left_width, Length::ZERO);
    assert_ne!(
        ltr[0].border_top_left_radius,
        ltr[0].border_top_right_radius
    );
    assert_eq!(
        rtl[0].border_top_right_radius,
        ltr[0].border_top_left_radius
    );
    // Physical classes stay put.
    let (ltr, rtl) = both("pl-4 border-r-2");
    assert_eq!(rtl[0].padding_left, ltr[0].padding_left);
    assert_eq!(rtl[0].border_right_width, Length::Px(2.0));
    // space-x and divide-x put the gap on each child's end side.
    let (ltr, rtl) = both("space-x-4 divide-x-2");
    assert_eq!(ltr[1].margin_right, LengthAuto::Length(Length::Px(16.0)));
    assert_eq!(rtl[1].margin_left, LengthAuto::Length(Length::Px(16.0)));
    assert_eq!(rtl[1].margin_right, LengthAuto::Length(Length::ZERO));
    assert_eq!(rtl[1].border_left_width, Length::Px(2.0));
    assert_eq!(rtl[1].border_right_width, Length::ZERO);
    // A `style` direction counts too.
    let s = dir_styles(r#"{"type": "div", "className": "ps-4", "style": {"direction": "rtl"}}"#);
    assert_eq!(s[0].padding_right, Length::Px(16.0));
}

#[test]
fn lang_is_inherited() {
    let s = styles(
        r##"{"type": "div", "lang": "en", "children": [
            {"type": "p", "children": [{"type": "#text", "text": "x"}, {"type": "span"}]},
            {"type": "p", "lang": "he", "children": [{"type": "span"}]}]}"##,
    );
    let langs: Vec<Option<&str>> = (0..s.len()).map(|i| s.lang(i)).collect();
    assert_eq!(
        langs,
        [Some("en"), Some("en"), Some("en"), Some("he"), Some("he")]
    );
    assert_eq!(styles(r#"{"type": "div"}"#).lang(0), None);
}

#[test]
fn rtl_variants_and_logical_classes_check_against_their_parse() {
    // Unknown direction variants are still unsupported.
    let e = error(r#"{"type": "div", "className": "rtl-only:p-1"}"#);
    assert!(e.starts_with("ERR_TYPESET_UNSUPPORTED"), "{e}");
    // Colours starting with s or e are not logical sides.
    let s = dir_styles(
        r#"{"type": "div", "dir": "rtl", "className": "border-2 border-slate-500 border-emerald-500 rounded-sm"}"#,
    );
    assert_eq!(s[0].border_left_width, Length::Px(2.0));
    assert_eq!(s[0].border_top_left_radius, s[0].border_top_right_radius);
}

#[test]
fn tables_collapse_and_cells_inherit_vertical_alignment() {
    let s = dir_styles(
        r#"{"type": "div", "className": "border-red-500", "children": [{"type": "table", "children": [
            {"type": "tbody", "children": [{"type": "tr", "className": "align-top", "children": [
                {"type": "td"}, {"type": "th", "className": "align-bottom"}]}]}]}]}"#,
    );
    let (table, tbody, td, th) = (&s[1], &s[2], &s[4], &s[5]);
    // Preflight: collapsed, border colour from the parent; the browser's
    // 2 px spacing underneath.
    assert_eq!(table.border_collapse, BorderCollapse::Collapse);
    assert_eq!(table.border_top_color, s[0].border_top_color);
    assert_ne!(table.border_top_color, one("").border_top_color);
    let two = BorderSpacing {
        x: Length::Px(2.0),
        y: Length::Px(2.0),
    };
    assert_eq!(table.border_spacing, two);
    // Both inherit.
    assert_eq!(td.border_collapse, BorderCollapse::Collapse);
    assert_eq!(td.border_spacing, two);
    // Groups and rows sit cells in the middle; cells inherit their row's.
    assert_eq!(tbody.vertical_align, VerticalAlign::Middle);
    assert_eq!(td.vertical_align, VerticalAlign::Top);
    assert_eq!(th.vertical_align, VerticalAlign::Bottom);
    assert_eq!(table.table_layout, TableLayout::Auto);
}

#[test]
fn table_classes_set_layout_and_spacing() {
    assert_eq!(one("table-fixed").table_layout, TableLayout::Fixed);
    assert_eq!(
        one("border-separate").border_collapse,
        BorderCollapse::Separate
    );
    // The two axes are separate variables, in either order.
    let s = one("border-spacing-x-3 border-spacing-2");
    assert_eq!(
        s.border_spacing,
        BorderSpacing {
            x: Length::Px(12.0),
            y: Length::Px(8.0)
        }
    );
    let s = one("border-spacing-y-[5px]");
    assert_eq!(
        s.border_spacing,
        BorderSpacing {
            x: Length::ZERO,
            y: Length::Px(5.0)
        }
    );
    // Captions and columns are not supported yet.
    for class in [
        "table-caption",
        "table-column",
        "table-column-group",
        "caption-top",
    ] {
        let json = format!(r#"{{"type": "div", "className": "{class}"}}"#);
        assert!(error(&json).contains("ERR_TYPESET_UNSUPPORTED"), "{class}");
    }
    // Negative spacing is no class.
    assert!(
        error(r#"{"type": "div", "className": "-border-spacing-2"}"#)
            .contains("ERR_TYPESET_UNSUPPORTED")
    );
}

#[test]
fn orphans_and_widows_are_whole_line_counts() {
    // 2 by default, inherited, and set by number or string in `style`.
    let s = styles(
        r##"{"type":"div","style":{"orphans":3,"widows":"4"},
            "children":[{"type":"p"}]}"##,
    );
    let (div, p) = (s.get(0).unwrap(), s.get(1).unwrap());
    assert_eq!((div.orphans, div.widows), (3, 4));
    assert_eq!((p.orphans, p.widows), (3, 4));
    assert_eq!((one("").orphans, one("").widows), (2, 2));
    for bad in [r#"0"#, r#"1.5"#, r#""-2""#, r#""two""#] {
        let e = error(&format!(
            r##"{{"type":"div","style":{{"orphans":{bad}}}}}"##
        ));
        assert!(
            e.starts_with("ERR_TYPESET_INVALID: style property \"orphans\""),
            "{bad}: {e}"
        );
    }
}

#[test]
fn box_decoration_slices_and_refuses_to_clone() {
    use otf_typeset_style::{BoxDecorationBreak, BreakBetween};
    assert_eq!(one("").box_decoration_break, BoxDecorationBreak::Slice);
    assert_eq!(
        one("box-decoration-slice").box_decoration_break,
        BoxDecorationBreak::Slice
    );
    let s = styles(r##"{"type":"div","style":{"boxDecorationBreak":"slice"}}"##);
    assert_eq!(
        s.get(0).unwrap().box_decoration_break,
        BoxDecorationBreak::Slice
    );
    // `clone`, as a class or in `style`, is unsupported, and says why.
    for json in [
        r##"{"type":"div","children":[{"type":"span","className":"box-decoration-clone"}]}"##,
        r##"{"type":"div","children":[{"type":"span","style":{"boxDecorationBreak":"clone"}}]}"##,
    ] {
        let e = styles_with(json, &Theme::new(), A4).unwrap_err();
        assert_eq!(e.code(), ErrorCode::Unsupported, "{e}");
        let text = e.to_string();
        assert!(text.contains("box-decoration-break: clone"), "{text}");
        assert!(text.contains(" at div > span[1]. Hint: "), "{text}");
        assert!(e.hint().is_some_and(|h| h.contains("slice")), "{text}");
    }
    let e = error(r##"{"type":"div","style":{"boxDecorationBreak":"both"}}"##);
    assert!(
        e.starts_with("ERR_TYPESET_INVALID: style property \"boxDecorationBreak\""),
        "{e}"
    );
    // Recto and verso come from `style`; Tailwind has no class for them.
    let s = styles(r##"{"type":"div","style":{"breakBefore":"recto","breakAfter":"verso"}}"##);
    let d = s.get(0).unwrap();
    assert_eq!(
        (d.break_before, d.break_after),
        (BreakBetween::Recto, BreakBetween::Verso)
    );
    for class in ["break-before-recto", "break-after-verso"] {
        let e = styles_with(
            &format!(r##"{{"type":"div","className":"{class}"}}"##),
            &Theme::new(),
            A4,
        )
        .unwrap_err();
        assert_eq!(e.code(), ErrorCode::Unsupported, "{class}: {e}");
    }
}

#[test]
fn semantic_tags_take_the_html_defaults_after_preflight() {
    let blocks = [
        "section",
        "article",
        "header",
        "footer",
        "nav",
        "main",
        "aside",
        "figure",
        "figcaption",
        "blockquote",
        "address",
    ];
    let children: Vec<String> = blocks
        .iter()
        .chain(&[
            "mark", "pre", "code", "small", "strong", "b", "em", "i", "u", "s", "hr", "br",
        ])
        .map(|t| format!(r#"{{"type":"{t}"}}"#))
        .collect();
    let s = styles(&format!(
        r#"{{"type":"div","className":"text-gray-700","children":[{}]}}"#,
        children.join(",")
    ));
    let at = |tag: &str| -> ComputedStyle {
        let all: Vec<&str> = blocks
            .iter()
            .copied()
            .chain([
                "mark", "pre", "code", "small", "strong", "b", "em", "i", "u", "s", "hr", "br",
            ])
            .collect();
        let i = all.iter().position(|t| *t == tag).unwrap();
        s.get(i + 1).unwrap().clone()
    };
    for tag in blocks {
        let style = at(tag);
        assert_eq!(style.display, Display::Block, "{tag}");
        // Preflight drops the browser's blockquote and figure margins.
        assert_eq!(
            (style.margin_top, style.margin_left),
            (
                LengthAuto::Length(Length::ZERO),
                LengthAuto::Length(Length::ZERO)
            ),
            "{tag}"
        );
    }
    use otf_typeset_style::FontStyle;
    assert_eq!(at("address").font_style, FontStyle::Italic);
    assert_eq!(at("section").font_style, FontStyle::Normal);
    // `mark`: yellow behind black, whatever the parent's colour.
    let mark = at("mark");
    assert_eq!(mark.display, Display::Inline);
    assert_eq!(mark.color, Color::black());
    assert_eq!(mark.background_color, ink("yellow"));
    assert_eq!(at("pre").display, Display::Block);
    assert_eq!(at("strong").font_weight, FontWeight::Weight(700));
    assert_eq!(at("b").font_weight, FontWeight::Weight(700));
    assert_eq!(
        (at("em").font_style, at("i").font_style),
        (FontStyle::Italic, FontStyle::Italic)
    );
    assert!(at("u").text_decoration_line.underline);
    assert!(at("s").text_decoration_line.line_through);
    assert_eq!(at("hr").display, Display::Block);
    assert_eq!(at("br").display, Display::Inline);
    // Classes still win over tag defaults.
    let s = styles(r#"{"type":"mark","className":"bg-transparent not-italic block"}"#);
    assert_eq!(s.get(0).unwrap().background_color, Color::transparent());
    assert_eq!(s.get(0).unwrap().display, Display::Block);
}

#[test]
fn table_displays_in_style_objects_and_classes() {
    for (value, want) in [
        ("table", Display::Table),
        ("table-header-group", Display::TableHeaderGroup),
        ("table-row-group", Display::TableRowGroup),
        ("table-footer-group", Display::TableFooterGroup),
        ("table-row", Display::TableRow),
        ("table-cell", Display::TableCell),
    ] {
        let s = styles(&format!(
            r#"{{"type":"div","style":{{"display":"{value}"}}}}"#
        ));
        assert_eq!(s.get(0).unwrap().display, want, "style {value}");
        assert_eq!(one(value).display, want, "class {value}");
    }
    for value in [
        "table-caption",
        "table-column",
        "table-column-group",
        "inline-table",
    ] {
        let e = error(&format!(
            r#"{{"type":"div","style":{{"display":"{value}"}}}}"#
        ));
        assert!(e.contains("ERR_TYPESET_"), "{value}: {e}");
        let e = error(&format!(r#"{{"type":"div","className":"{value}"}}"#));
        assert!(e.contains("ERR_TYPESET_UNSUPPORTED"), "{value}: {e}");
    }
}

#[test]
fn radial_gradient_classes() {
    use otf_typeset_style::{
        BackgroundImage, GradientCenter, Interpolation, RadialExtent, RadialShape, RadialSize,
    };
    let radial = |class: &str| match one(class).background_image {
        BackgroundImage::Radial(g) => g,
        other => panic!("{class}: {other:?}"),
    };
    let g = radial("bg-radial from-red-500 to-blue-500");
    assert_eq!(
        (g.shape, g.size, g.center),
        (
            RadialShape::Ellipse,
            RadialSize::Extent(RadialExtent::FarthestCorner),
            GradientCenter::CENTER
        )
    );
    assert_eq!(g.interpolation, Interpolation::Oklab);
    assert_eq!(g.stops.len(), 2);
    assert_eq!(
        radial("bg-radial/srgb from-red-500 to-blue-500").interpolation,
        Interpolation::Srgb
    );
    assert_eq!(
        radial("bg-radial from-red-500 via-white to-blue-500")
            .stops
            .len(),
        3
    );
    // No `in` in an arbitrary value: Oklab for theme colours, sRGB when
    // every colour is sRGB-interpolating.
    assert_eq!(
        radial("bg-radial-[at_top] from-red-500 to-blue-500").interpolation,
        Interpolation::Oklab
    );
    assert_eq!(
        radial("bg-radial-[at_top] from-white to-black").interpolation,
        Interpolation::Srgb
    );
    assert_eq!(
        radial("bg-radial-[at_top] from-[#f00] to-transparent").interpolation,
        Interpolation::Srgb
    );
    assert_eq!(
        radial("bg-radial-[at_top] from-white/50 to-black").interpolation,
        Interpolation::Oklab
    );
    let g = radial("bg-radial-[circle_closest-side_at_25%_75%] from-[#f00] to-[#00f]");
    assert_eq!(
        (g.shape, g.size),
        (
            RadialShape::Circle,
            RadialSize::Extent(RadialExtent::ClosestSide)
        )
    );
    // Stops alone paint nothing; the last gradient class wins.
    assert_eq!(one("bg-radial").background_image, BackgroundImage::None);
    assert!(matches!(
        one("bg-linear-to-r bg-radial from-red-500").background_image,
        BackgroundImage::Radial(_)
    ));
    for class in [
        "bg-radial-[square]",
        "bg-radial-[circle_10%]",
        "bg-radial/oklch",
        "-bg-radial",
        "bg-radial-big",
        "bg-conic",
        "bg-conic-90",
    ] {
        let e = error(&format!(
            r#"{{"type":"div","className":"{class} from-red-500"}}"#
        ));
        assert!(e.contains("ERR_TYPESET_UNSUPPORTED"), "{class}: {e}");
    }
}

/// `dark:` applies in the dark scheme, and combines with other variants in
/// any order: every one must apply.
#[test]
fn dark_follows_the_colour_scheme() {
    let pad = |class: &str, media: Media| {
        let json = format!(r#"{{"type":"div","dir":"rtl","className":"{class}"}}"#);
        let s = styles_with(&json, &Theme::new(), media).unwrap();
        s.get(0).unwrap().padding_top
    };
    let (wide, narrow) = (Media::new(800.0, 600.0), Media::new(400.0, 600.0));
    let dark = |m: Media| m.color_scheme(ColorScheme::Dark);
    let (on, off) = (Length::Px(16.0), Length::Px(0.0));
    for class in [
        "md:dark:p-4",
        "dark:md:p-4",
        "print:md:dark:p-4",
        "dark:rtl:md:p-4",
    ] {
        assert_eq!(pad(class, dark(wide)), on, "{class}");
        assert_eq!(pad(class, wide), off, "{class}: light");
        assert_eq!(pad(class, dark(narrow)), off, "{class}: narrow");
    }
    assert_eq!(pad("print:dark:p-4", dark(narrow)), on);
    assert_eq!(pad("print:dark:p-4", narrow), off);
    assert_eq!(pad("dark:ltr:p-4", dark(wide)), off);
    // Over the plain class, whatever the order written.
    assert_eq!(pad("dark:p-4 p-2", dark(wide)), on);
    assert_eq!(pad("dark:p-4 p-2", wide), Length::Px(8.0));
    assert_eq!(Media::new(1.0, 1.0).color_scheme, ColorScheme::Light);
    // Interaction states stay refused, inside `dark:` too.
    for class in ["hover:p-2", "dark:hover:p-2", "focus:dark:p-2"] {
        let e = styles_with(
            &format!(r#"{{"type":"div","className":"{class}"}}"#),
            &Theme::new(),
            dark(wide),
        )
        .unwrap_err();
        assert_eq!(e.code(), ErrorCode::Unsupported);
        assert!(
            e.hint().is_some_and(|h| h.contains("not interactive")),
            "{e}"
        );
    }
}
