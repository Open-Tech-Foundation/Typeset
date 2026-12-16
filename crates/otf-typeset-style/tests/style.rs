//! End-to-end: trees through `compute`, from classes and `style` objects to
//! computed styles, and the errors unsupported input gives.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_typeset_style::{
    BorderStyle, BreakBetween, Color, ComputedStyle, Display, FontWeight, Length, LengthAuto,
    LineHeight, Media, Size, Styles, TextAlign, Theme, ZIndex, compute,
};
use otf_typeset_tree::{Element, ErrorCode, Limits, Node, Tag, Tree};

const A4: Media = Media::new(794.0, 1123.0);

fn styles_with(json: &str, theme: &Theme, media: Media) -> Result<Styles, otf_typeset_tree::Error> {
    compute(&Tree::from_json(json.as_bytes())?, theme, media)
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
    compute(&tree, &Theme::new(), A4)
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
    assert_eq!(
        error(json),
        "ERR_TYPESET_UNSUPPORTED: class \"float-left\" at div#invoice > p[2]"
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
        "ERR_TYPESET_UNSUPPORTED: style property \"cursor\" at div"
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
        .spawn(move || compute(&tree, &Theme::new(), A4).unwrap().len())
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(count, depth);
}
