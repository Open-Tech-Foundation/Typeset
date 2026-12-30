//! Pages: margins, sides and blank pages, `fixed` boxes on every sheet, page
//! numbers and the page limit. From `otf-typeset-layout`'s `tests/pages.rs`;
//! the other 17 tests there are TreeFrame's `tests/breaks.rs` now.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_treeframe_layout::{Content, Fragment, LayoutOptions, Rect};
use otf_treeframe_style::{Base, Media, Theme, compute};
use otf_typeset::{Error, ErrorCode, Fonts, Limit, Pages, Sides, Tree, layout_pages};

const FONT: &[u8] = include_bytes!("fonts/Cantarell-VF.otf");

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    fonts.add(FONT).unwrap();
    fonts
}

/// Pages with a 200 × 300 page area and these margins.
fn try_paginate(json: &str, margins: Sides, max_pages: usize) -> Result<Pages, Error> {
    let tree = Tree::from_json(json.as_bytes())?;
    let styles = compute(
        &tree,
        &Theme::new(),
        Base::Tailwind,
        Media::new(200.0, 300.0),
    )?;
    let options = LayoutOptions::new(200.0, 300.0);
    layout_pages(&tree, &styles, &fonts(), &options, margins, max_pages)
}

fn paginate(json: &str) -> Pages {
    try_paginate(json, Sides::default(), 100).unwrap()
}

/// Every piece of element `node` (document order): its page and border box
/// on the page.
fn pieces(pages: &Pages, node: usize) -> Vec<(usize, Rect, &Fragment)> {
    fn walk<'f>(
        f: &'f Fragment,
        x: f32,
        y: f32,
        node: usize,
        page: usize,
        out: &mut Vec<(usize, Rect, &'f Fragment)>,
    ) {
        let (x, y) = (x + f.rect.x, y + f.rect.y);
        if f.node == Some(node) {
            out.push((page, Rect::new(x, y, f.rect.width, f.rect.height), f));
        }
        for c in &f.children {
            walk(c, x, y, node, page, out);
        }
    }
    let mut out = Vec::new();
    for (i, page) in pages.pages.iter().enumerate() {
        walk(page, 0.0, 0.0, node, i, &mut out);
    }
    out
}

/// The page of element `node`'s only piece, and its top.
fn at(pages: &Pages, node: usize) -> (usize, f32) {
    let found = pieces(pages, node);
    assert_eq!(found.len(), 1, "node {node} should show once: {found:?}");
    (found[0].0, found[0].1.y)
}

fn div(class: &str, children: &str) -> String {
    format!(r#"{{"type": "div", "className": "{class}", "children": [{children}]}}"#)
}

fn boxes(classes: &[&str]) -> String {
    classes
        .iter()
        .map(|c| div(c, ""))
        .collect::<Vec<_>>()
        .join(",")
}

/// Boxes 50 px tall with these `style` objects, one per entry.
fn styled(styles: &[&str]) -> String {
    styles
        .iter()
        .map(|st| format!(r#"{{"type": "div", "className": "h-[50px]", "style": {{{st}}}}}"#))
        .collect::<Vec<_>>()
        .join(",")
}

/// The pages each box (elements 1, 2, …) starts on.
fn starts(pages: &Pages, n: usize) -> Vec<usize> {
    (1..=n).map(|node| pieces(pages, node)[0].0).collect()
}

/// Which pages have content beyond the root's box.
fn blank(pages: &Pages) -> Vec<bool> {
    pages
        .pages
        .iter()
        .map(|p| {
            p.children
                .iter()
                .all(|c| c.node == Some(0) && c.children.is_empty())
        })
        .collect()
}

fn text_of(pages: &Pages, page: usize, node: usize) -> String {
    pieces(pages, node)
        .iter()
        .filter(|(p, _, _)| *p == page)
        .find_map(|(_, _, f)| match &f.content {
            Content::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

#[test]
fn the_area_sits_inside_the_margins() {
    let json = div("", &boxes(&["h-[200px]", "h-[200px]"]));
    let pages = try_paginate(&json, Sides::new(10.0, 20.0, 30.0, 40.0), 10).unwrap();
    assert_eq!((pages.width, pages.height), (260.0, 340.0));
    assert_eq!(pages.area, Rect::new(40.0, 10.0, 200.0, 300.0));
    let (_, r, _) = pieces(&pages, 2)[0];
    assert_eq!((r.x, r.y), (40.0, 10.0));
    assert_eq!(at(&pages, 2).0, 1, "the second box starts page 2");
}

#[test]
fn side_breaks_add_a_blank_page_when_needed() {
    // Left to right, page 1 is a right page, page 2 a left one.
    let json = div(
        "",
        &boxes(&[
            "h-[50px]",
            "h-[50px] break-before-right", // page 2 is left: blank, then 3
            "h-[50px] break-before-left",  // page 4 is left: no blank
            "h-[50px] break-after-left",   // also on page 4; page 5 is right: blank
            "h-[50px]",
        ]),
    );
    let pages = paginate(&json);
    assert_eq!(starts(&pages, 5), vec![0, 2, 3, 3, 5]);
    assert_eq!(pages.pages.len(), 6);
    assert_eq!(blank(&pages), vec![false, true, false, false, true, false]);
    // A blank page has the root's box only: nothing cut and nothing drawn.
    assert!(
        pieces(&pages, 0)
            .iter()
            .all(|(_, _, f)| f.children.is_empty() || f.node == Some(0))
    );
}

#[test]
fn recto_and_verso_follow_the_direction() {
    let boxes = styled(&["", r#""breakBefore": "recto""#, r#""breakBefore": "verso""#]);
    // Left to right, recto is right: page 2 (left) is skipped.
    let ltr = paginate(&div("", &boxes));
    assert_eq!(starts(&ltr, 3), vec![0, 2, 3]);
    // Right to left, page 1 is a left page and recto is left.
    let rtl = paginate(&format!(
        r#"{{"type": "div", "dir": "rtl", "children": [{boxes}]}}"#
    ));
    assert_eq!(starts(&rtl, 3), vec![0, 2, 3]);
    // Left to right, a recto break after page 1 skips one; right to left,
    // left is verso, so a break to the left lands on page 3 there too.
    let right = paginate(&format!(
        r#"{{"type": "div", "dir": "rtl", "children": [{}]}}"#,
        styled(&["", r#""breakBefore": "left""#])
    ));
    assert_eq!(starts(&right, 2), vec![0, 2]);
    // Side breaks count against the page limit.
    let err = try_paginate(&div("", &boxes), Sides::default(), 3).unwrap_err();
    assert_eq!(err.code(), ErrorCode::Limit);
}

#[test]
fn a_side_break_before_the_first_box_sets_the_first_page_side() {
    // The document starts on a left page, with no blank page before it;
    // pages then alternate from there.
    let json = div(
        "",
        &boxes(&["h-[50px] break-before-left", "h-[50px] break-before-left"]),
    );
    let pages = paginate(&json);
    assert_eq!(starts(&pages, 2), vec![0, 2]);
    assert_eq!(blank(&pages), vec![false, true, false]);
    // The side propagates from the first box's first child (CSS
    // Fragmentation 3 §3.1.1), and recto is left right to left: a document
    // starting on a recto page there begins on a left page, unchanged.
    let nested = div(
        "",
        &format!(
            "{},{}",
            div("p-0", &boxes(&["h-[50px] break-before-left"])),
            div("h-[50px] break-before-left", "")
        ),
    );
    let pages = paginate(&nested);
    assert_eq!(blank(&pages), vec![false, true, false]);
    let rtl = paginate(&format!(
        r#"{{"type": "div", "dir": "rtl", "children": [{}]}}"#,
        styled(&[r#""breakBefore": "recto""#, r#""breakBefore": "left""#])
    ));
    assert_eq!(starts(&rtl, 2), vec![0, 2]);
    assert_eq!(blank(&rtl), vec![false, true, false]);
    // A plain page break never adds a blank page.
    let plain = paginate(&div(
        "",
        &boxes(&["h-[50px]", "h-[50px] break-before-page"]),
    ));
    assert_eq!(blank(&plain), vec![false, false]);
}

#[test]
fn page_numbers_count_blank_pages() {
    let footer = r##"{"type": "div", "className": "fixed bottom-0 left-0", "children": [
        {"type": "#text", "text": "Page "}, {"type": "PageNumber"},
        {"type": "#text", "text": " of "}, {"type": "PageCount"}]}"##;
    let json = div(
        "",
        &format!(
            "{footer},{}",
            boxes(&["h-[50px]", "h-[50px] break-before-right"])
        ),
    );
    let pages = paginate(&json);
    assert_eq!(pages.pages.len(), 3);
    // The blank page keeps its footer.
    for page in 0..3 {
        assert_eq!(text_of(&pages, page, 1), format!("Page {} of 3", page + 1));
    }
}

#[test]
fn fixed_boxes_repeat_on_the_whole_sheet() {
    let json = div(
        "",
        &format!(
            "{},{}",
            div("fixed top-0 left-0 h-[10px] w-full", ""),
            boxes(&["h-[200px]"; 3])
        ),
    );
    let pages = try_paginate(&json, Sides::all(20.0), 10).unwrap();
    assert_eq!(pages.pages.len(), 3);
    let fixed: Vec<(usize, Rect)> = pieces(&pages, 1).iter().map(|(p, r, _)| (*p, *r)).collect();
    let sheet = Rect::new(0.0, 0.0, 240.0, 10.0);
    assert_eq!(fixed, vec![(0, sheet), (1, sheet), (2, sheet)]);
}

#[test]
fn page_placeholders_are_filled_in() {
    let footer = r##"{"type": "div", "className": "fixed bottom-0 left-0", "children": [
        {"type": "#text", "text": "Page "}, {"type": "PageNumber"},
        {"type": "#text", "text": " of "}, {"type": "PageCount"}]}"##;
    let inline = r##"{"type": "p", "children": [{"type": "#text", "text": "Here: "}, {"type": "PageNumber"}]}"##;
    let json = div(
        "",
        &format!(
            "{footer},{},{inline},{}",
            boxes(&["h-[250px]"; 3]),
            div("h-[250px]", "")
        ),
    );
    let pages = paginate(&json);
    assert_eq!(pages.pages.len(), 4);
    for page in 0..4 {
        assert_eq!(text_of(&pages, page, 1), format!("Page {} of 4", page + 1));
    }
    // The paragraph lands on page 3, under the third box.
    assert_eq!(text_of(&pages, 2, 5), "Here: 3");
}

#[test]
fn the_page_count_is_limited() {
    let json = div("", &boxes(&["h-[250px]"; 4]));
    let pages = try_paginate(&json, Sides::default(), 4).unwrap();
    assert_eq!(pages.pages.len(), 4);
    let err = try_paginate(&json, Sides::default(), 3).unwrap_err();
    assert_eq!(err.code(), ErrorCode::Limit);
    assert_eq!(err.limit(), Some(Limit::Pages));
    assert_eq!(
        err.to_string(),
        "ERR_TYPESET_LIMIT: the document breaks into more than 3 pages (limit max_pages)"
    );
    let err = try_paginate(&json, Sides::default(), 0).unwrap_err();
    assert_eq!(err.limit(), Some(Limit::Pages));
    // A runaway height stops at the limit rather than making pages.
    let err = try_paginate(
        &div("", &boxes(&["h-[100000000px]"])),
        Sides::default(),
        1000,
    )
    .unwrap_err();
    assert_eq!(err.limit(), Some(Limit::Pages));
}

#[test]
fn margins_must_be_finite_and_not_negative() {
    let json = div("", "");
    let err = try_paginate(&json, Sides::new(-1.0, 0.0, 0.0, 0.0), 10).unwrap_err();
    assert_eq!(err.code(), ErrorCode::Invalid);
    let err = try_paginate(&json, Sides::all(f32::NAN), 10).unwrap_err();
    assert_eq!(err.code(), ErrorCode::Invalid);
}
