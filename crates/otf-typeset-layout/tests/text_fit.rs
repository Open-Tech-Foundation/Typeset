//! The text-fit check: a styled tree's inline content mapped to otf-fonts'
//! `layout_spans`, case by case, against what CSS specifies for the same
//! Tailwind markup. Layout only; nothing is painted.
// Written with Tailwind classes; `style`-only trees are tested in every build.
#![cfg(feature = "tailwind")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::rc::Rc;
use std::sync::Arc;

use otf_fonts::Font;
use otf_fonts_layout::{Layout, Line, PositionedRun};
use otf_typeset_layout::{Content, Fonts, Fragment, LayoutOptions, Page, Rect, Text, layout};
use otf_typeset_style::{Base, ComputedStyle, LineHeight, Media, Styles, Theme, compute};
use otf_typeset_tree::{Error, ErrorCode, ImageSource, Node, Tag, Tree};

const LATIN: &[u8] = include_bytes!("../../otf-typeset/tests/fonts/Cantarell-VF.otf");
const HEBREW: &[u8] = include_bytes!("../../otf-typeset/tests/fonts/NotoSansHebrew-Regular.ttf");

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    fonts.add(LATIN).unwrap();
    fonts.add(HEBREW).unwrap();
    fonts
}

fn images(_: usize, src: &ImageSource) -> Result<(f32, f32), Error> {
    match src {
        ImageSource::Key(k) if k == "icon" => Ok((24.0, 24.0)),
        _ => Err(Error::invalid("image: unknown")),
    }
}

#[derive(Debug)]
struct Laid {
    tree: Tree,
    styles: Styles,
    page: Page,
}

fn try_lay(json: &str) -> Result<Laid, Error> {
    let tree = Tree::from_json(json.as_bytes())?;
    let styles = compute(
        &tree,
        &Theme::new(),
        Base::Tailwind,
        Media::new(400.0, 300.0),
    )?;
    let page = layout(
        &tree,
        &styles,
        &fonts(),
        &LayoutOptions::new(400.0, 300.0).image_size(&images),
    )?;
    Ok(Laid { tree, styles, page })
}

fn lay(json: &str) -> Laid {
    try_lay(json).unwrap()
}

/// `<p class="…">…</p>`; `inner` is a JSON list of children.
fn p(class: &str, inner: &str) -> String {
    format!(r#"{{"type": "p", "className": "{class}", "children": [{inner}]}}"#)
}

fn t(text: &str) -> String {
    format!(r##"{{"type": "#text", "text": {}}}"##, json_string(text))
}

fn el(tag: &str, class: &str, inner: &str) -> String {
    format!(r#"{{"type": "{tag}", "className": "{class}", "children": [{inner}]}}"#)
}

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The first text fragment in the page, with its page position.
fn text(page: &Page) -> (f32, f32, &Text) {
    fn walk(f: &Fragment, x: f32, y: f32) -> Option<(f32, f32, &Text)> {
        let (x, y) = (x + f.rect.x, y + f.rect.y);
        if let Content::Text(text) = &f.content {
            return Some((x + text.x, y + text.y, text));
        }
        f.children.iter().find_map(|c| walk(c, x, y))
    }
    walk(&page.root, 0.0, 0.0).expect("a text fragment")
}

fn lines(page: &Page) -> &[Line] {
    &text(page).2.layout.lines
}

/// The border box of element `node`, in page coordinates.
fn rect(page: &Page, node: usize) -> Rect {
    fn walk(f: &Fragment, x: f32, y: f32, node: usize) -> Option<Rect> {
        let (x, y) = (x + f.rect.x, y + f.rect.y);
        if f.node == Some(node) {
            return Some(Rect::new(x, y, f.rect.width, f.rect.height));
        }
        f.children.iter().find_map(|c| walk(c, x, y, node))
    }
    walk(&page.root, 0.0, 0.0, node).unwrap_or_else(|| panic!("no fragment for node {node}"))
}

/// The index of the span (in `Text::spans`) holding `needle`.
fn span_of(text: &Text, needle: &str) -> usize {
    let at = text
        .text
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} not in {:?}", text.text));
    text.layout
        .lines
        .iter()
        .flat_map(|l| &l.runs)
        .find(|r| r.range.contains(&at) && !r.ellipsis)
        .and_then(|r| r.span)
        .unwrap_or_else(|| panic!("no run holds {needle:?}"))
}

fn runs(layout: &Layout) -> impl Iterator<Item = &PositionedRun> {
    layout.lines.iter().flat_map(|l| &l.runs)
}

/// Glyph x positions from the line's start, in visual order.
fn glyph_xs(layout: &Layout) -> Vec<f32> {
    runs(layout)
        .flat_map(|r| r.glyphs.iter().map(move |g| g.x))
        .collect()
}

fn latin_metrics(size: f32) -> otf_fonts::Metrics {
    Font::from_bytes(Arc::from(LATIN), 0)
        .unwrap()
        .metrics(size)
        .unwrap()
}

/// CSS 2 §10.8.1: an inline box of font `size` and line height `lh` sits
/// `A + L/2` above the baseline and `D + L/2` below it, `L = lh - (A + D)`.
fn half_leading_box(size: f32, lh: f32) -> (f32, f32) {
    let m = latin_metrics(size);
    let (a, d) = (m.ascent, -m.descent);
    let half = (lh - (a + d)) / 2.0;
    (a + half, d + half)
}

fn near(a: f32, b: f32, what: &str) {
    assert!((a - b).abs() < 0.01, "{what}: got {a}, expected {b}");
}

fn style(laid: &Laid, node: usize) -> &ComputedStyle {
    laid.styles.get(node).unwrap()
}

// ---- 1. Mixed sizes with leading-* -------------------------------------

#[test]
fn small_text_keeps_the_paragraph_strut() {
    // <p class="text-base leading-7">… <span class="text-xs">…</span> …</p>:
    // `text-xs` is `line-height: var(--tw-leading, 1.333)`, and Tailwind
    // registers `--tw-leading` with `inherits: false`, so the span's box is
    // 16 px tall (12 px × 1.333). The paragraph's strut (16 px font, 28 px)
    // still makes every line 28 px, the lines with only small text too.
    let laid = lay(&p(
        "w-24 text-base leading-7",
        &[
            t("Read "),
            el("span", "text-xs", &t("the small print, which wraps")),
            t(" ok"),
        ]
        .join(","),
    ));
    assert_eq!(style(&laid, 1).line_height, LineHeight::Number(4.0 / 3.0));
    let lines = lines(&laid.page);
    assert!(lines.len() >= 3, "wraps: {} lines", lines.len());
    for line in lines {
        near(line.height, 28.0, "line height");
    }
    near(
        rect(&laid.page, 0).height,
        28.0 * lines.len() as f32,
        "p height",
    );
}

#[test]
fn a_small_span_alone_on_a_line_still_gets_the_strut() {
    // A line holding only `text-xs` text with its own `leading-4`: the
    // paragraph's strut (16 px font, leading-7) still makes it 28 px.
    let laid = lay(&p(
        "text-base leading-7",
        &el("span", "text-xs leading-4", &t("tiny")),
    ));
    near(lines(&laid.page)[0].height, 28.0, "line height");
}

#[test]
fn a_larger_span_brings_its_own_line_height() {
    // `text-2xl` sets font size 24 px and line height 32 px together; with
    // no `leading-*` above it, its box is 32 px tall around its own text,
    // and the line grows to hold both it and the 16 px / 24 px strut.
    let laid = lay(&p(
        "text-base",
        &[t("A "), el("span", "text-2xl", &t("Big")), t(" b")].join(","),
    ));
    assert_eq!(style(&laid, 1).line_height, LineHeight::Number(2.0 / 1.5));
    let (strut_above, strut_below) = half_leading_box(16.0, 24.0);
    let (big_above, big_below) = half_leading_box(24.0, 32.0);
    let expected = strut_above.max(big_above) + strut_below.max(big_below);
    let line = &lines(&laid.page)[0];
    near(line.height, expected, "line height");
    near(
        line.baseline - line.top,
        strut_above.max(big_above),
        "baseline",
    );
    assert!(line.height > 32.0 - 0.01);
}

// ---- 2. Bold and coloured runs inside a sentence ----------------------

#[test]
fn a_coloured_run_shapes_with_its_neighbours() {
    // Colour is not a shaping property: same stack, so the run joins its
    // neighbours and every glyph sits where it would in plain text.
    let plain = lay(&p("", &t("The red AVAVA words.")));
    let coloured = lay(&p(
        "",
        &[
            t("The "),
            el("span", "text-red-600", &t("red AVA")),
            t("VA words."),
        ]
        .join(","),
    ));
    let (_, _, a) = text(&plain.page);
    let (_, _, b) = text(&coloured.page);
    assert_eq!(a.text, b.text);
    assert_eq!(glyph_xs(&a.layout), glyph_xs(&b.layout));
    let red = span_of(b, "red");
    let after = span_of(b, "VA words");
    assert_ne!(red, after, "the colour keeps its own span");
    assert!(Rc::ptr_eq(
        b.spans[red].stack.as_ref().unwrap(),
        b.spans[after].stack.as_ref().unwrap()
    ));
}

#[test]
fn a_bold_run_has_its_own_stack_at_wght_700() {
    let laid = lay(&p(
        "",
        &[t("The "), el("strong", "", &t("bold")), t(" word")].join(","),
    ));
    let (_, _, text) = text(&laid.page);
    let bold = span_of(text, "bold");
    let plain = span_of(text, "The");
    let bold_stack = text.spans[bold].stack.as_ref().unwrap();
    let plain_stack = text.spans[plain].stack.as_ref().unwrap();
    assert!(!Rc::ptr_eq(bold_stack, plain_stack));
    // Cantarell is variable: bold is its wght axis at 700, not synthesis.
    let face = &bold_stack.faces[0];
    assert!(!face.synthetic_bold);
    let wght = face
        .variations
        .settings()
        .iter()
        .find(|(tag, _)| tag.to_bytes() == *b"wght")
        .map(|(_, v)| *v);
    assert_eq!(wght, Some(700.0));
    // Plain text after the bold run shares the first run's stack.
    assert!(Rc::ptr_eq(
        plain_stack,
        text.spans[span_of(text, " word")].stack.as_ref().unwrap()
    ));
}

// ---- 3. A link --------------------------------------------------------

#[test]
fn a_link_is_a_span_that_names_its_element() {
    // Preflight: `a { color: inherit; text-decoration: inherit }`, so the
    // link shapes as plain text, but keeps a span that leads back to the
    // `<a>` and its href; on two lines it has a run on each.
    let laid = lay(&p(
        "w-28",
        &[
            t("Read "),
            r##"{"type": "a", "href": "https://example.com/docs", "children": [{"type": "#text", "text": "the long docs page"}]}"##.to_owned(),
            t(" now."),
        ]
        .join(","),
    ));
    let (_, _, text) = text(&laid.page);
    let link = span_of(text, "the long");
    let node = text.spans[link].style;
    // Styles are numbered in document order: the <p> is 0, the <a> 1.
    assert_eq!(node, 1);
    let Node::Element(root) = laid.tree.root() else {
        panic!("the root is a <p>");
    };
    let Some(Node::Element(a)) = root.children.get(1) else {
        panic!("the second child is the <a>");
    };
    assert_eq!(a.tag, Tag::A);
    assert!(a.href.is_some());
    assert!(text.spans[link].decorations.is_empty());
    let link_lines = text
        .layout
        .lines
        .iter()
        .filter(|l| l.runs.iter().any(|r| r.span == Some(link)))
        .count();
    assert_eq!(link_lines, 2, "the link wraps onto a second line");
}

// ---- 4. An inline icon (atom) with align-middle -----------------------

#[test]
fn an_icon_with_align_middle_centres_on_the_x_height() {
    // CSS 2 §10.8.1: the box's middle sits half the parent's x-height
    // above the baseline.
    let laid = lay(&p(
        "text-base leading-6",
        &[
            t("Save "),
            r#"{"type": "img", "src": "icon", "className": "inline size-4 align-middle"}"#
                .to_owned(),
            t(" now"),
        ]
        .join(","),
    ));
    let (_, y, text) = text(&laid.page);
    let line = &text.layout.lines[0];
    let x_height = latin_metrics(16.0).x_height.unwrap();
    let icon = rect(&laid.page, 1);
    let middle = icon.y + icon.height / 2.0;
    near(icon.height, 16.0, "icon size");
    near(middle, y + line.baseline - x_height / 2.0, "icon middle");
}

#[test]
fn images_are_align_middle_by_default_as_in_preflight() {
    let icon = |class: &str| {
        let laid = lay(&p(
            "",
            &[
                t("Save "),
                format!(r#"{{"type": "img", "src": "icon", "className": "{class}"}}"#),
            ]
            .join(","),
        ));
        rect(&laid.page, 1)
    };
    assert_eq!(icon("inline size-4"), icon("inline size-4 align-middle"));
    assert_ne!(icon("inline size-4"), icon("inline size-4 align-baseline"));
}

#[test]
fn other_atom_alignments() {
    let at = |align: &str| {
        let laid = lay(&p(
            "",
            &[
                t("Save "),
                format!(
                    r#"{{"type": "img", "src": "icon", "className": "inline size-4 {align}"}}"#
                ),
            ]
            .join(","),
        ));
        let (_, y, text) = text(&laid.page);
        (rect(&laid.page, 1), y + text.layout.lines[0].baseline)
    };
    let m = latin_metrics(16.0);
    let (icon, baseline) = at("align-baseline");
    near(
        icon.y + icon.height,
        baseline,
        "baseline: bottom on the baseline",
    );
    let (icon, baseline) = at("align-text-top");
    near(icon.y, baseline - m.ascent, "text-top");
    let (icon, baseline) = at("align-text-bottom");
    near(icon.y + icon.height, baseline - m.descent, "text-bottom");
    let (icon, baseline) = at("align-[4px]");
    near(icon.y + icon.height, baseline - 4.0, "raised 4 px");
    let (icon, baseline) = at("align-sub");
    near(icon.y + icon.height, baseline + 16.0 / 5.0 + 1.0, "sub");
}

#[test]
fn align_top_and_bottom_fail_loudly() {
    // They align to the line box, which layout_spans settles only after
    // every span and atom is placed on the baseline.
    let top = try_lay(&p(
        "",
        &[
            t("a "),
            r#"{"type": "img", "src": "icon", "className": "inline size-4 align-top"}"#.to_owned(),
        ]
        .join(","),
    ))
    .unwrap_err();
    assert_eq!(top.code(), ErrorCode::Unsupported);
    assert!(top.to_string().contains("align-top"), "{top}");
    assert!(top.to_string().contains("img"), "{top}");

    let span = try_lay(&p("", &el("span", "align-bottom", &t("x")))).unwrap_err();
    assert_eq!(span.code(), ErrorCode::Unsupported);
    assert!(span.to_string().contains("span"), "{span}");

    let text_top = try_lay(&p("", &el("span", "align-text-top", &t("x")))).unwrap_err();
    assert_eq!(text_top.code(), ErrorCode::Unsupported);
}

// ---- Baseline shift on text spans ---------------------------------------

/// The baseline of the run holding `needle`, and its line's.
fn baselines(laid: &Laid, needle: &str) -> (f32, f32) {
    let (_, _, text) = text(&laid.page);
    let at = text.text.find(needle).unwrap();
    for line in &text.layout.lines {
        if let Some(run) = line.runs.iter().find(|r| r.range.contains(&at)) {
            return (run.baseline, line.baseline);
        }
    }
    panic!("no run holds {needle:?}");
}

#[test]
fn text_spans_shift_their_baseline() {
    let shifted = |class: &str| {
        let laid = lay(&p("", &[t("H "), el("span", class, &t("x"))].join(",")));
        let (run, line) = baselines(&laid, "x");
        line - run
    };
    // Chromium's offsets, from the parent's 16 px font: sub lowers by
    // 16/5 + 1, super raises by 16/3 + 1.
    near(shifted("align-sub"), -(16.0 / 5.0 + 1.0), "sub");
    near(shifted("align-super"), 16.0 / 3.0 + 1.0, "super");
    near(shifted("align-[6px]"), 6.0, "length");
    near(shifted("align-[-0.25em]"), -4.0, "em length");
    // 50% of its own 24 px line height.
    near(shifted("align-[50%]"), 12.0, "percentage");
    // Middle: the text's box (ascent + descent) centred on half the
    // x-height above the baseline.
    let m = latin_metrics(16.0);
    let middle = m.x_height.unwrap() / 2.0 - (m.ascent + m.descent) / 2.0;
    near(shifted("align-middle"), middle, "middle");
}

#[test]
fn nested_shifts_add_up_from_the_parents_baseline() {
    // A super inside a super: each from its parent's baseline, the inner
    // one by its parent's 16 px font.
    let laid = lay(&p(
        "",
        &[
            t("H "),
            el(
                "span",
                "align-super",
                &[t("a"), el("span", "align-super", &t("b"))].join(","),
            ),
        ]
        .join(","),
    ));
    let (a, line) = baselines(&laid, "a");
    let (b, _) = baselines(&laid, "b");
    near(line - a, 16.0 / 3.0 + 1.0, "outer");
    near(line - b, 2.0 * (16.0 / 3.0 + 1.0), "inner");
}

#[test]
fn a_shifted_span_makes_its_line_taller() {
    let plain = lay(&p(
        "leading-6",
        &[t("H "), el("span", "", &t("x"))].join(","),
    ));
    let raised = lay(&p(
        "leading-6",
        &[t("H "), el("span", "align-[10px]", &t("x"))].join(","),
    ));
    near(lines(&plain.page)[0].height, 24.0, "plain");
    near(lines(&raised.page)[0].height, 34.0, "raised by 10 px");
}

#[test]
fn sub_and_sup_move_without_growing_the_line() {
    // Preflight: `sub, sup { font-size: 75%; line-height: 0; position:
    // relative }`, `sub { bottom: -0.25em }`, `sup { top: -0.5em }`. They
    // move as painted, at 12 px, and the line stays 24 px.
    let laid = lay(&p(
        "leading-6",
        &[
            t("H"),
            el("sub", "", &t("2")),
            t("O x"),
            el("sup", "", &t("2")),
        ]
        .join(","),
    ));
    near(lines(&laid.page)[0].height, 24.0, "line height");
    let (_, _, text) = text(&laid.page);
    let span = |needle: &str, from: usize| {
        let at = from + text.text[from..].find(needle).unwrap();
        let run = runs(&text.layout).find(|r| r.range.contains(&at)).unwrap();
        &text.spans[run.span.unwrap()]
    };
    let sub = span("2", 0);
    let sup = span("2", text.text.find('x').unwrap());
    assert_eq!(sub.size, 12.0);
    assert_eq!(sub.offset, (0.0, 3.0), "sub: 0.25em of 12 px down");
    assert_eq!(sup.offset, (0.0, -6.0), "sup: 0.5em of 12 px up");
}

#[test]
fn relative_offsets_move_inline_text_when_painted() {
    let laid = lay(&p(
        "",
        &[t("a "), el("span", "relative top-1 left-2", &t("b"))].join(","),
    ));
    let (_, _, text) = text(&laid.page);
    assert_eq!(text.spans[span_of(text, "b")].offset, (8.0, 4.0));
    assert_eq!(text.spans[span_of(text, "a")].offset, (0.0, 0.0));
}

// ---- Inline edges: padding, border and margin on a <span> ---------------

fn boxes(laid: &Laid) -> &[otf_typeset_layout::InlineBox] {
    &text(&laid.page).2.boxes
}

#[test]
fn an_inline_boxs_start_edge_stays_with_its_text() {
    // At w-24 the span's 16 px left padding fits on the first line but
    // "bbbb" does not: CSS keeps the padding with the text.
    let laid = lay(&p(
        "w-24",
        &[t("aaaa aaaa "), el("span", "px-4 bg-red-500", &t("bbbb"))].join(","),
    ));
    let (_, _, text) = text(&laid.page);
    assert_eq!(text.layout.lines.len(), 2);
    let b = &boxes(&laid)[0];
    assert_eq!(b.pieces.len(), 1, "{:?}", b.pieces);
    let piece = &b.pieces[0];
    assert_eq!(piece.line, 1);
    assert!(piece.left && piece.right);
    let glyphs: Vec<_> = text.layout.lines[1]
        .runs
        .iter()
        .flat_map(|r| &r.glyphs)
        .collect();
    let (first, last) = (glyphs[0], glyphs[glyphs.len() - 1]);
    near(piece.x, first.x - 16.0, "padding before the text");
    near(
        piece.x + piece.width,
        last.x + last.advance + 16.0,
        "padding after it",
    );
}

#[test]
fn margins_space_an_inline_box_but_take_no_background() {
    let laid = lay(&p(
        "",
        &[
            t("a"),
            el("span", "mx-3 px-1 border-2 bg-red-500", &t("b")),
            t("c"),
        ]
        .join(","),
    ));
    let (_, _, text) = text(&laid.page);
    let piece = &boxes(&laid)[0].pieces[0];
    let line = &text.layout.lines[0];
    let start = line
        .edges
        .iter()
        .find(|e| e.side == otf_fonts::EdgeSide::Start)
        .unwrap();
    near(
        piece.x,
        start.x + 12.0,
        "border box starts after the margin",
    );
    // Border box: 2 + 4 + text + 4 + 2.
    let b_glyph = line.runs.iter().flat_map(|r| &r.glyphs).nth(1).unwrap();
    near(
        piece.width,
        2.0 + 4.0 + b_glyph.advance + 4.0 + 2.0,
        "border-box width",
    );
    let c_glyph = line.runs.iter().flat_map(|r| &r.glyphs).nth(2).unwrap();
    near(
        c_glyph.x,
        piece.x + piece.width + 12.0,
        "c after the right margin",
    );
}

#[test]
fn a_wrapped_inline_box_is_sliced_across_lines() {
    let laid = lay(&p(
        "w-24",
        &el(
            "span",
            "px-2 border bg-red-500",
            &t("one two three four five"),
        ),
    ));
    let pieces = &boxes(&laid)[0].pieces;
    assert!(pieces.len() >= 2);
    assert!(pieces[0].left && !pieces[0].right, "{:?}", pieces[0]);
    let last = &pieces[pieces.len() - 1];
    assert!(!last.left && last.right, "{last:?}");
    for middle in &pieces[1..pieces.len() - 1] {
        assert!(!middle.left && !middle.right);
    }
}

#[test]
fn nested_inline_boxes_share_one_edge_in_order() {
    // Outer px-2 then inner px-1: the outer's border box starts at the
    // edge, the inner's 8 px later.
    let laid = lay(&p(
        "",
        &[
            t("a"),
            el(
                "span",
                "px-2 bg-red-500",
                &el("span", "px-1 bg-blue-500", &t("b")),
            ),
        ]
        .join(","),
    ));
    let boxes = boxes(&laid);
    let (outer, inner) = (&boxes[0].pieces[0], &boxes[1].pieces[0]);
    near(
        inner.x - outer.x,
        8.0,
        "inner starts after the outer's padding",
    );
    near(
        outer.width - inner.width,
        16.0,
        "outer padding on both sides",
    );
}

#[test]
fn an_empty_inline_box_still_takes_its_edges() {
    let laid = lay(&p(
        "",
        &[t("a"), el("span", "px-3 bg-red-500", ""), t("b")].join(","),
    ));
    let piece = &boxes(&laid)[0].pieces[0];
    near(piece.width, 24.0, "both paddings");
}

// ---- word-break --------------------------------------------------------

#[test]
fn break_all_breaks_inside_words_and_break_keep_keeps_cjk_whole() {
    let word = "Supercalifragilistic expialidocious";
    let normal = lay(&p("w-24", &t(word)));
    let all = lay(&p("w-24 break-all", &t(word)));
    // Without it the long word overflows its 96 px line; with it every
    // line fits.
    assert!(
        lines(&normal.page)[0].width > 96.0,
        "{}",
        lines(&normal.page)[0].width
    );
    for line in lines(&all.page) {
        assert!(line.width <= 96.0 + 0.01, "fits: {}", line.width);
    }
    // break-keep (keep-all) never breaks between CJK letters, so the
    // sentence has no break opportunity and stays one line.
    let cjk = "日本語のテキスト";
    let kept = lay(&p("w-8 break-keep", &t(cjk)));
    assert_eq!(lines(&kept.page).len(), 1);
}

// ---- 5. truncate and line-clamp-2 ---------------------------------------

const LONG: &str = "The quick brown fox jumps over the lazy dog and keeps running";

#[test]
fn truncate_keeps_one_line_and_ends_it_with_an_ellipsis() {
    let laid = lay(&p("w-32 truncate", &t(LONG)));
    let lines = lines(&laid.page);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].ellipsis);
    assert!(lines[0].width <= 128.0 + 0.01, "width {}", lines[0].width);
    near(rect(&laid.page, 0).height, 24.0, "one 24 px line");
}

#[test]
fn line_clamp_2_keeps_two_lines() {
    let laid = lay(&p("w-32 line-clamp-2", &t(LONG)));
    let lines = lines(&laid.page);
    assert_eq!(lines.len(), 2);
    assert!(!lines[0].ellipsis);
    assert!(lines[1].ellipsis);
    near(rect(&laid.page, 0).height, 48.0, "two 24 px lines");
}

#[test]
fn the_ellipsis_is_set_in_the_paragraphs_style() {
    // Cut inside a bold run, the "…" is still the paragraph's (CSS Overflow
    // 3: the ellipsis takes the block container's style).
    let laid = lay(&p(
        "w-32 truncate",
        &[t("Short "), el("strong", "", &t(LONG))].join(","),
    ));
    let (_, _, text) = text(&laid.page);
    let ellipsis = runs(&text.layout)
        .find(|r| r.ellipsis)
        .expect("an ellipsis run");
    assert_eq!(ellipsis.span, None, "the base style, not the bold span's");
}

// ---- 6. whitespace-pre-wrap ---------------------------------------------

#[test]
fn pre_wrap_keeps_spaces_and_breaks_and_still_wraps() {
    let source = "a  b\n  c   d";
    let laid = lay(&p("w-24 whitespace-pre-wrap", &t(source)));
    let (_, _, text) = text(&laid.page);
    assert_eq!(text.text, source);
    assert_eq!(text.layout.lines.len(), 2);
    // The second line keeps its two leading spaces, so "c" (its third
    // glyph) is not at the line's start.
    let c = text.text.find('c').unwrap();
    let line = &text.layout.lines[1];
    assert_eq!(line.content.start, c - 2);
    let glyphs: Vec<_> = line.runs.iter().flat_map(|r| &r.glyphs).collect();
    assert_eq!(glyphs.len(), "  c   d".chars().count());
    assert!(glyphs[2].x > 0.0);

    // And it wraps at the width, which `whitespace-pre` does not.
    let long = lay(&p("w-24 whitespace-pre-wrap", &t(LONG)));
    assert!(lines(&long.page).len() > 1);
    let pre = lay(&p("w-24 whitespace-pre", &t(LONG)));
    assert_eq!(lines(&pre.page).len(), 1);
}

// ---- 7. tracking-wide ---------------------------------------------------

#[test]
fn tracking_wide_adds_spacing_and_turns_off_ligatures() {
    // 0.025em at 16 px is 0.4 px after every character, the last included
    // (as browsers do), with kerning kept.
    let width = |class: &str, s: &str| {
        let laid = lay(&p(class, &t(s)));
        let (_, _, text) = text(&laid.page);
        (
            text.layout.lines[0].width,
            runs(&text.layout).map(|r| r.glyphs.len()).sum::<usize>(),
        )
    };
    let (plain, _) = width("", "AVA wow");
    let (wide, _) = width("tracking-wide", "AVA wow");
    near(wide - plain, 0.4 * 7.0, "added spacing");
    // CSS Text 3: letter spacing turns off optional ligatures.
    let (_, glyphs) = width("tracking-wide", "office fit");
    assert_eq!(glyphs, "office fit".chars().count(), "no ligatures");
}

// ---- 8. uppercase -------------------------------------------------------

#[test]
fn uppercase_changes_the_text_before_its_spans_are_cut() {
    // CSS upper-cases ß as SS, so the text grows; the span's range follows.
    let laid = lay(&p(
        "",
        &[t("a "), el("span", "uppercase", &t("straße")), t(" b")].join(","),
    ));
    let (_, _, text) = text(&laid.page);
    assert_eq!(text.text, "a STRASSE b");
    let upper = span_of(text, "STRASSE");
    let run = runs(&text.layout).find(|r| r.span == Some(upper)).unwrap();
    assert_eq!(&text.text[run.range.clone()], "STRASSE");
}

// ---- 9. Hebrew inside English ---------------------------------------------

#[test]
fn hebrew_inside_english_reads_right_to_left_on_a_left_to_right_line() {
    let laid = lay(&p("", &t("Hello שלום world")));
    let (_, _, text) = text(&laid.page);
    let line = &text.layout.lines[0];
    assert_eq!(line.direction, otf_fonts::Direction::LeftToRight);
    let at = |needle: &str| {
        let i = text.text.find(needle).unwrap();
        line.runs.iter().find(|r| r.range.contains(&i)).unwrap()
    };
    let (hello, shalom, world) = (at("Hello"), at("שלום"), at("world"));
    assert_eq!(shalom.level % 2, 1, "the Hebrew run is right to left");
    let x = |r: &PositionedRun| r.glyphs[0].x;
    assert!(x(hello) < x(shalom) && x(shalom) < x(world), "visual order");
    // In the Hebrew font: Cantarell has no Hebrew.
    let span = text.spans[shalom.span.unwrap()].stack.as_ref().unwrap();
    assert_ne!(shalom.font, 0, "fell back past Cantarell");
    assert!(span.faces.len() > shalom.font);
}

#[test]
fn a_paragraph_that_starts_in_hebrew_is_still_left_to_right() {
    // CSS `direction` is `ltr` unless set: no first-strong detection.
    let laid = lay(&p("", &t("שלום world")));
    let (_, _, text) = text(&laid.page);
    let line = &text.layout.lines[0];
    assert_eq!(line.direction, otf_fonts::Direction::LeftToRight);
    let hebrew = line.runs.iter().find(|r| r.level % 2 == 1).unwrap();
    assert!(
        hebrew.glyphs.iter().all(|g| g.x < 50.0),
        "Hebrew on the left"
    );
}

#[test]
fn a_fallback_font_does_not_make_a_fixed_height_line_taller() {
    // CSS 2 §10.8.1: with a fixed line height, the inline box's height is
    // its line height whatever fonts its glyphs come from; browsers align
    // it by the first available font's metrics. `leading-6` lines are 24 px
    // with or without Hebrew.
    let latin = lay(&p("leading-6", &t("Hello world")));
    let mixed = lay(&p("leading-6", &t("Hello שלום")));
    near(lines(&latin.page)[0].height, 24.0, "Latin line");
    near(lines(&mixed.page)[0].height, 24.0, "mixed line");
}

// ---- dir and lang ----------------------------------------------------------

/// `<p>` with extra JSON attributes (`"dir": "rtl", `).
fn p_with(attrs: &str, class: &str, inner: &str) -> String {
    format!(r#"{{"type": "p", {attrs} "className": "{class}", "children": [{inner}]}}"#)
}

#[test]
fn a_right_to_left_paragraph_starts_on_the_right() {
    let laid = lay(&p_with(r#""dir": "rtl","#, "", &t("שלום world")));
    let (x, _, para) = text(&laid.page);
    let line = &para.layout.lines[0];
    assert_eq!(line.direction, otf_fonts::Direction::RightToLeft);
    // `text-align: start` is the right edge.
    assert!(
        (x + line.x + line.width - 400.0).abs() < 0.01,
        "{} + {}",
        line.x,
        line.width
    );
    // The Hebrew, first in logical order, is on the right of "world".
    let at = |needle: &str| {
        let i = para.text.find(needle).unwrap();
        line.runs
            .iter()
            .find(|r| r.range.contains(&i))
            .unwrap()
            .glyphs[0]
            .x
    };
    assert!(at("world") < at("שלום"));
    // `text-left` still means left; `text-end` is now the left.
    for class in ["text-left", "text-end"] {
        let laid = lay(&p_with(r#""dir": "rtl","#, class, &t("שלום")));
        let (x, _, para) = text(&laid.page);
        assert!((x + para.layout.lines[0].x).abs() < 0.01, "{class}");
    }
    // In a left-to-right paragraph, `text-end` is the right.
    let laid = lay(&p("text-end", &t("Hello")));
    let (x, _, para) = text(&laid.page);
    let line = &para.layout.lines[0];
    assert!((x + line.x + line.width - 400.0).abs() < 0.01);
}

#[test]
fn dir_auto_picks_the_paragraph_direction_from_its_text() {
    let laid = lay(&p_with(r#""dir": "auto","#, "", &t("123 שלום world")));
    assert_eq!(
        lines(&laid.page)[0].direction,
        otf_fonts::Direction::RightToLeft
    );
    let laid = lay(&p_with(r#""dir": "auto","#, "", &t("Hello שלום")));
    assert_eq!(
        lines(&laid.page)[0].direction,
        otf_fonts::Direction::LeftToRight
    );
    // Inherited from a block above.
    let laid = lay(&format!(
        r#"{{"type": "div", "dir": "rtl", "children": [{}]}}"#,
        p("", &t("abc"))
    ));
    assert_eq!(
        lines(&laid.page)[0].direction,
        otf_fonts::Direction::RightToLeft
    );
}

#[test]
fn a_paragraph_language_cases_text_its_way() {
    let upper = |attrs: &str, class: &str, s: &str| {
        let laid = lay(&p_with(attrs, class, &t(s)));
        text(&laid.page).2.text.clone()
    };
    assert_eq!(
        upper(r#""lang": "tr","#, "uppercase", "istanbul"),
        "İSTANBUL"
    );
    assert_eq!(upper(r#""lang": "az-Latn","#, "capitalize", "il"), "İl");
    assert_eq!(
        upper(r#""lang": "tr","#, "lowercase", "ISPARTA İZMİR"),
        "ısparta izmir"
    );
    assert_eq!(
        upper(r#""lang": "en","#, "uppercase", "istanbul"),
        "ISTANBUL"
    );
    assert_eq!(upper("", "uppercase", "istanbul"), "ISTANBUL");
    // Inherited from the root.
    let laid = lay(&format!(
        r#"{{"type": "div", "lang": "tr", "children": [{}]}}"#,
        p("uppercase", &t("i"))
    ));
    assert_eq!(text(&laid.page).2.text, "İ");
}

#[test]
fn an_inline_element_cannot_change_the_paragraph_language_or_direction() {
    let span = |attrs: &str| {
        p_with(
            r#""lang": "en","#,
            "",
            &format!(
                r#"{}, {{"type": "span", {attrs} "children": [{}]}}"#,
                t("a "),
                t("b")
            ),
        )
    };
    let e = try_lay(&span(r#""lang": "fr","#)).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Unsupported);
    assert!(
        e.to_string().contains(r#"lang "fr" on an inline element"#),
        "{e}"
    );
    assert_eq!(
        e.path().map(ToString::to_string).as_deref(),
        Some("p > span[1]")
    );
    assert!(e.hint().is_some_and(|h| h.contains("on a block")), "{e}");
    // The same language, and a block child with its own, are fine.
    lay(&span(r#""lang": "en","#));
    lay(&format!(
        r#"{{"type": "div", "lang": "en", "children": [{}, {}]}}"#,
        t("a"),
        p_with(r#""lang": "he","#, "", &t("שלום"))
    ));
    // `dir` on an inline element: only its paragraph's own direction.
    let e = try_lay(&span(r#""dir": "rtl","#)).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Unsupported);
    assert!(e.to_string().contains("bidi isolation"), "{e}");
    assert!(e.hint().is_some_and(|h| h.contains("on a block")), "{e}");
    lay(&span(r#""dir": "ltr","#));
    // `auto` resolving to the paragraph's direction is fine, too.
    lay(&span(r#""dir": "auto","#));
    let e = try_lay(&p(
        "",
        &format!(
            r#"{{"type": "span", "dir": "auto", "children": [{}]}}"#,
            t("שלום")
        ),
    ))
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Unsupported);
}
