//! Layout of trees with `style` objects only, over the browser's base
//! styles: `box-sizing` and list markers. In every build, with or without
//! the `tailwind` feature. Positions are Chrome's for the same HTML.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_typeset_layout::{
    Content, Fonts, Fragment, LayoutOptions, Page, Rect, Sides, layout, layout_pages,
};
use otf_typeset_style::{Base, Media, Styles, Theme, compute};
use otf_typeset_tree::{Error, Tree};

const FONT: &[u8] = include_bytes!("../../otf-typeset/tests/fonts/Cantarell-VF.otf");

fn try_layout<T>(
    json: &str,
    h: f32,
    lay: impl FnOnce(&Tree, &Styles, &LayoutOptions<'_>) -> Result<T, Error>,
) -> Result<T, Error> {
    let tree = Tree::from_json(json.as_bytes())?;
    let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(400.0, h))?;
    lay(&tree, &styles, &LayoutOptions::new(400.0, h))
}

fn pages(json: &str, h: f32) -> Vec<Fragment> {
    try_layout(json, h, |tree, styles, options| {
        layout_pages(tree, styles, &fonts(), options, 100)
    })
    .unwrap()
    .pages
}

fn lay_with(json: &str, fonts: &Fonts) -> Result<Page, Error> {
    try_layout(json, 4000.0, |tree, styles, options| {
        layout(tree, styles, fonts, options)
    })
}

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    fonts.add(FONT).unwrap();
    fonts
}

fn lay(json: &str) -> Page {
    lay_with(json, &fonts()).unwrap()
}

fn find(f: &Fragment, node: usize) -> Option<&Fragment> {
    if f.node == Some(node) {
        return Some(f);
    }
    f.children.iter().find_map(|c| find(c, node))
}

fn size(json: &str, node: usize) -> (f32, f32) {
    let page = lay(json);
    let r = find(&page.root, node).unwrap().rect;
    (r.width, r.height)
}

const PAD: &str = r#""padding":10,"border":"2px solid black""#;

#[test]
fn content_box_sizes_add_padding_and_borders() {
    let block = |s: &str| format!(r#"{{"type":"div","style":{{{PAD},{s}}}}}"#);
    assert_eq!(size(&block(r#""width":100,"height":50"#), 0), (124.0, 74.0));
    assert_eq!(
        size(&block(r#""width":"50%","height":0"#), 0),
        (224.0, 24.0)
    );
    let border = r#""boxSizing":"border-box","width":100,"height":50"#;
    assert_eq!(size(&block(border), 0), (100.0, 50.0));
    // Minimums and maximums are of the content too.
    let clamped = r#""width":300,"maxWidth":200,"height":1,"minHeight":30"#;
    assert_eq!(size(&block(clamped), 0), (224.0, 54.0));
    // An automatic width still fills its container.
    assert_eq!(size(&block(r#""height":0"#), 0).0, 400.0);
}

#[test]
fn content_box_in_flex_and_tables() {
    let flex = |s: &str| {
        format!(
            r#"{{"type":"div","style":{{"display":"flex","width":390}},"children":[
                {{"type":"div","style":{{{PAD},{s}}}}}]}}"#
        )
    };
    assert_eq!(size(&flex(r#""width":100"#), 1).0, 124.0);
    assert_eq!(size(&flex(r#""flexBasis":100"#), 1).0, 124.0);
    assert_eq!(size(&flex(r#""minWidth":60"#), 1).0, 84.0);
    let table = format!(
        r#"{{"type":"table","children":[{{"type":"tr","children":[
            {{"type":"td","style":{{{PAD},"width":100}}}}]}}]}}"#
    );
    assert_eq!(size(&table, 2).0, 124.0);
}

fn list(tag: &str, attrs: &str, items: &str) -> String {
    format!(r#"{{"type":"{tag}"{attrs},"children":[{items}]}}"#)
}

fn li(text: &str) -> String {
    format!(r##"{{"type":"li","children":[{{"type":"#text","text":"{text}"}}]}}"##)
}

fn marker(page: &Page, node: usize) -> &Fragment {
    find(&page.root, node).unwrap().marker.as_deref().unwrap()
}

fn marker_text(f: &Fragment) -> String {
    match &f.content {
        Content::Text(t) => t.text.clone(),
        _ => f.children.iter().map(marker_text).collect(),
    }
}

/// Chrome draws a 16 px Cantarell disc 5 px across, 16 px before the text.
#[test]
fn bullets_sit_where_chrome_draws_them() {
    let page = lay(&list("ul", "", &li("one")));
    let m = marker(&page, 1);
    assert_eq!((m.rect.width, m.rect.height), (5.0, 5.0));
    assert_eq!(m.rect.x, -17.0);
    let circle = lay(&list(
        "ul",
        r#","style":{"listStyleType":"circle"}"#,
        &li("one"),
    ));
    let c = marker(&circle, 1);
    assert_eq!(c.rect, Rect::new(-17.5, m.rect.y - 0.5, 6.0, 6.0));
    assert_eq!(c.border, Sides::all(1.0));
    // Right to left, it mirrors to the other side.
    let rtl = lay(&list("ul", r#","dir":"rtl""#, &li("one")));
    let (item, m) = (find(&rtl.root, 1).unwrap(), marker(&rtl, 1));
    assert_eq!(m.rect.x, item.rect.width + 12.0);
}

#[test]
fn numbers_count_items() {
    let nested = format!(
        r##"{{"type":"li","children":[{{"type":"#text","text":"b"}},{}]}}"##,
        list("ol", "", &[li("x"), li("y")].join(","))
    );
    let hidden = r#"{"type":"li","style":{"display":"none"}}"#;
    let items = [li("a"), nested, hidden.to_owned(), li("c")].join(",");
    let page = lay(&list("ol", "", &items));
    // ol a b ol x y hidden c
    let texts: Vec<_> = [1, 2, 4, 5, 7]
        .map(|n| marker_text(marker(&page, n)).trim_end().to_owned())
        .to_vec();
    assert_eq!(texts, ["1.", "2.", "1.", "2.", "3."]);
    // The number ends a space before the item.
    let m = marker(&page, 1);
    let gap = -(m.rect.x + m.rect.width);
    assert!((2.0..6.0).contains(&gap), "{gap}");
}

#[test]
fn an_empty_item_is_a_line_tall() {
    let page = lay(&list(
        "ul",
        "",
        &[r#"{"type":"li"}"#.to_owned(), li("a")].join(","),
    ));
    let heights = [1, 2].map(|n| find(&page.root, n).unwrap().rect.height);
    assert!((heights[0] - heights[1]).abs() < 0.01, "{heights:?}");
    assert!(heights[0] > 10.0);
    // With no marker it is empty, as in browsers.
    let bare = lay(&list(
        "ul",
        r#","style":{"listStyle":"none"}"#,
        r#"{"type":"li"}"#,
    ));
    let item = find(&bare.root, 1).unwrap();
    assert_eq!(item.rect.height, 0.0);
    assert!(item.marker.is_none());
}

/// A marker is on its item's first line, so on that line's page only.
#[test]
fn a_split_item_keeps_one_marker() {
    let long = "word ".repeat(200);
    let pages = pages(&list("ul", "", &li(&long)), 100.0);
    assert!(pages.len() > 1);
    let on: Vec<bool> = pages
        .iter()
        .filter_map(|p| find(p, 1))
        .map(|f| f.marker.is_some())
        .collect();
    assert!(on[0] && on[1..].iter().all(|m| !m), "{on:?}");
}

/// A bullet is a shape, which needs no font; a number is text, which does.
#[test]
fn only_numbers_need_fonts() {
    let mut empty = Fonts::new();
    empty.set_bundled(false);
    let item = r#"{"type":"li"}"#;
    let ul = lay_with(&list("ul", "", item), &empty).unwrap();
    assert!(find(&ul.root, 1).unwrap().rect.height > 10.0);
    let e = lay_with(&list("ol", "", item), &empty).unwrap_err();
    assert!(e.message().contains("font"), "{e}");
}

const HEBREW: &[u8] = include_bytes!("../../otf-typeset/tests/fonts/NotoSansHebrew-Regular.ttf");

fn text_of(f: &Fragment) -> Option<&otf_typeset_layout::Text> {
    match &f.content {
        Content::Text(t) => Some(t),
        _ => f.children.iter().find_map(text_of),
    }
}

/// The lines of element `node`'s text: top, baseline and height.
fn lines(page: &Page, node: usize) -> Vec<(f32, f32, f32)> {
    let text = text_of(find(&page.root, node).unwrap()).unwrap();
    let lines = text.layout.lines.iter();
    lines.map(|l| (l.top, l.baseline, l.height)).collect()
}

fn para(style: &str, text: &str) -> String {
    format!(
        r##"{{"type":"div","style":{{{style}}},"children":[{{"type":"#text","text":"{text}"}}]}}"##
    )
}

/// `line-height: normal` lines are whole pixels: the heights and baselines
/// Chrome gives Cantarell at each size.
#[test]
fn normal_lines_are_whole_pixels() {
    for (size, height, baseline) in [
        (10.0, 12.0, 10.0),
        (12.0, 15.0, 12.0),
        (13.0, 16.0, 13.0),
        (16.0, 19.0, 16.0),
        (18.72, 22.0, 18.0),
        (20.0, 24.0, 20.0),
        (24.0, 29.0, 24.0),
        (32.0, 38.0, 31.0),
    ] {
        let style = format!(r#""fontSize":{size},"whiteSpace":"pre""#);
        let page = lay(&para(&style, r"one\n\ntwo\nthree"));
        // The empty line too, each below the last.
        let want: Vec<_> = (0u8..4)
            .map(|i| f32::from(i) * height)
            .map(|top| (top, top + baseline, height))
            .collect();
        assert_eq!(lines(&page, 0), want, "{size} px");
        let block = find(&page.root, 0).unwrap();
        assert_eq!(block.rect.height, 4.0 * height, "{size} px");
        // Glyphs move with their line.
        let text = text_of(block).unwrap();
        for line in &text.layout.lines {
            for run in &line.runs {
                assert_eq!(run.baseline, line.baseline);
                assert!(run.glyphs.iter().all(|g| g.y == line.baseline));
            }
        }
    }
}

/// A set line height is untouched, and a line mixing both takes each
/// style's own.
#[test]
fn set_line_heights_keep_their_fractions() {
    let page = lay(&para(
        r#""lineHeight":1.33,"whiteSpace":"pre""#,
        r"one\ntwo",
    ));
    for (_, _, height) in lines(&page, 0) {
        assert!((height - 16.0 * 1.33).abs() < 0.001, "{height}");
    }
    let mixed = r##"{"type":"div","children":[{"type":"#text","text":"a "},
        {"type":"span","style":{"lineHeight":"40px"},"children":[{"type":"#text","text":"b"}]}]}"##;
    let got = lines(&lay(mixed), 0);
    assert!((got[0].2 - 40.0).abs() < 1.0, "{got:?}");
}

/// A fallback font makes a `normal` line taller, by its own rounded
/// metrics, and only the lines it is on.
#[test]
fn fallback_fonts_count_in_normal_lines() {
    let mut fonts = fonts();
    fonts.add(HEBREW).unwrap();
    let json = para(r#""whiteSpace":"pre""#, r"one\nשלום\ntwo");
    let got = lines(&lay_with(&json, &fonts).unwrap(), 0);
    assert_eq!((got[0].2, got[2].2), (19.0, 19.0));
    assert!(got[1].2 > 19.0 && got[1].2.fract() == 0.0, "{got:?}");
    assert_eq!(got[2].0, got[0].2 + got[1].2, "lines stay stacked");
}
