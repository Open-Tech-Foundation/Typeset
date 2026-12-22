//! Pagination (docs/PLAN.md §5): where documents break into pages, what
//! repeats, and what page placeholders read.
// Written with Tailwind classes; `style`-only trees are tested in every build.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_typeset_layout::{
    Content, Fonts, Fragment, LayoutOptions, Pages, Rect, Sides, layout_pages,
};
use otf_typeset_style::{Base, Media, Theme, compute};
use otf_typeset_tree::{Error, ErrorCode, Limit, Tree};

const FONT: &[u8] = include_bytes!("../../otf-typeset/tests/fonts/Cantarell-VF.otf");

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
    layout_pages(
        &tree,
        &styles,
        &fonts(),
        &LayoutOptions::new(200.0, 300.0).margins(margins),
        max_pages,
    )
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

/// A paragraph of `n` 20 px lines, `a`, `b`, `c`… broken by `br`.
fn lines(n: usize, style: &str) -> String {
    let mut kids = Vec::new();
    for i in 0..n {
        if i > 0 {
            kids.push(r#"{"type": "br"}"#.to_owned());
        }
        let c = char::from(b'a' + u8::try_from(i).unwrap());
        kids.push(format!(r##"{{"type": "#text", "text": "{c}"}}"##));
    }
    format!(
        r#"{{"type": "p", "className": "text-[12px] leading-[20px]"{style}, "children": [{}]}}"#,
        kids.join(",")
    )
}

/// The lines of the paragraph `node` on each page it shows on.
fn line_ranges(pages: &Pages, node: usize) -> Vec<(usize, std::ops::Range<usize>)> {
    pieces(pages, node)
        .into_iter()
        .filter_map(|(page, _, f)| match &f.content {
            Content::Text(t) => Some((page, t.lines.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn blocks_flow_onto_the_next_page() {
    let json = div("", &boxes(&["h-[100px]"; 5]));
    let pages = paginate(&json);
    assert_eq!(pages.pages.len(), 2);
    assert_eq!(at(&pages, 3), (0, 200.0));
    assert_eq!(at(&pages, 4), (1, 0.0));
    assert_eq!(at(&pages, 5), (1, 100.0));
}

#[test]
fn content_that_fits_is_one_page() {
    let pages = paginate(&div("h-full", &boxes(&["h-[100px]"])));
    assert_eq!(pages.pages.len(), 1);
    let pages = paginate(&div("", ""));
    assert_eq!(pages.pages.len(), 1, "an empty document is a blank page");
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
fn a_margin_at_a_break_is_dropped() {
    let json = div(
        "",
        &boxes(&["h-[100px] mb-[50px]", "h-[100px] mb-[50px]", "h-[100px]"]),
    );
    let pages = paginate(&json);
    assert_eq!(at(&pages, 2), (0, 150.0));
    assert_eq!(at(&pages, 3), (1, 0.0));
}

#[test]
fn forced_breaks_start_a_page() {
    let before = div("", &boxes(&["h-[50px]", "h-[50px] break-before-page"]));
    let pages = paginate(&before);
    assert_eq!(pages.pages.len(), 2);
    assert_eq!(at(&pages, 2), (1, 0.0));

    let after = div("", &boxes(&["h-[50px] break-after-page", "h-[50px]"]));
    assert_eq!(at(&paginate(&after), 2), (1, 0.0));

    // A break before a box's first child is a break before the box.
    let nested = div(
        "",
        &format!(
            "{},{}",
            div("h-[50px]", ""),
            div("p-0", &boxes(&["h-[20px] break-before-page"]))
        ),
    );
    assert_eq!(at(&paginate(&nested), 2), (1, 0.0));

    // No blank first page for a break before the first box.
    let first = div("", &boxes(&["h-[50px] break-before-page"]));
    assert_eq!(paginate(&first).pages.len(), 1);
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
fn break_inside_avoid_moves_a_box_whole() {
    let inner = boxes(&["h-[50px]"; 3]);
    let split = div("", &format!("{},{}", div("h-[200px]", ""), div("", &inner)));
    let pages = paginate(&split);
    // Without avoid, it breaks inside: two of three fit.
    assert_eq!(at(&pages, 4), (0, 250.0));
    assert_eq!(at(&pages, 5), (1, 0.0));

    let whole = div(
        "",
        &format!(
            "{},{}",
            div("h-[200px]", ""),
            div("break-inside-avoid", &inner)
        ),
    );
    let pages = paginate(&whole);
    assert_eq!(at(&pages, 2), (1, 0.0));
    assert_eq!(at(&pages, 3), (1, 0.0));
}

#[test]
fn a_heading_keeps_with_what_follows() {
    let json = div(
        "",
        &format!(
            r##"{},{{"type": "h2", "className": "text-[16px] leading-[20px]", "children": [{{"type": "#text", "text": "Next"}}]}},{}"##,
            div("h-[260px]", ""),
            div("h-[100px]", "")
        ),
    );
    let pages = paginate(&json);
    assert_eq!(at(&pages, 2), (1, 0.0), "the heading moves with its block");
    assert_eq!(at(&pages, 3), (1, 20.0));
}

#[test]
fn orphans_and_widows_default_to_two() {
    // 80 px left: 4 of 6 lines, leaving 2.
    let p =
        |before: &str, style: &str| div("", &format!("{},{}", div(before, ""), lines(6, style)));
    assert_eq!(
        line_ranges(&paginate(&p("h-[220px]", "")), 2),
        vec![(0, 0..4), (1, 4..6)]
    );
    // 40 px left: 2 lines, enough for orphans.
    assert_eq!(
        line_ranges(&paginate(&p("h-[260px]", "")), 2),
        vec![(0, 0..2), (1, 2..6)]
    );
    // 20 px left: 1 line would be an orphan, so the paragraph moves.
    assert_eq!(
        line_ranges(&paginate(&p("h-[280px]", "")), 2),
        vec![(1, 0..6)]
    );
    // 100 px left: 5 lines would leave a widow, so 4.
    assert_eq!(
        line_ranges(&paginate(&p("h-[200px]", "")), 2),
        vec![(0, 0..4), (1, 4..6)]
    );
    // `orphans: 3` from a style object: 2 lines are too few.
    assert_eq!(
        line_ranges(
            &paginate(&p("h-[260px]", r#", "style": {"orphans": 3}"#)),
            2
        ),
        vec![(1, 0..6)]
    );
    // `widows` is inherited.
    let inherited = div(
        "",
        &format!(
            r#"{},{{"type": "div", "style": {{"widows": 3}}, "children": [{}]}}"#,
            div("h-[220px]", ""),
            lines(6, "")
        ),
    );
    assert_eq!(
        line_ranges(&paginate(&inherited), 3),
        vec![(0, 0..3), (1, 3..6)]
    );
}

fn row(cell: &str, text: &str, n: usize) -> String {
    format!(
        r##"{{"type": "tr", "children": [{{"type": "td", "className": "{cell}", "children": [{{"type": "#text", "text": "{text} {n}"}}]}}]}}"##
    )
}

/// A table: a header row, `n` 40 px body rows and a footer row.
fn table(n: usize) -> String {
    let body: Vec<String> = (0..n).map(|i| row("h-[40px] p-0", "Row", i)).collect();
    format!(
        r#"{{"type": "table", "className": "w-full", "children": [
            {{"type": "thead", "children": [{}]}},
            {{"type": "tbody", "children": [{}]}},
            {{"type": "tfoot", "children": [{}]}}]}}"#,
        row("h-[40px] p-0", "Head", 0),
        body.join(","),
        row("h-[40px] p-0", "Foot", 0)
    )
}

#[test]
fn table_rows_break_and_headers_repeat() {
    // root 0, table 1, thead 2, tr 3, td 4, tbody 5, rows 6, 8, … (each
    // with its cell), then tfoot and its row.
    let pages = paginate(&div("", &table(12)));
    // Page 1: head, 5 rows, foot (280 px); pages after: head, rows, foot.
    assert_eq!(pages.pages.len(), 3);
    let row_at = |i: usize| at(&pages, 6 + 2 * i);
    assert_eq!(row_at(0), (0, 40.0));
    assert_eq!(row_at(4), (0, 200.0));
    assert_eq!(row_at(5), (1, 40.0), "below the repeated header");
    assert_eq!(row_at(9), (1, 200.0));
    assert_eq!(row_at(10), (2, 40.0));
    assert_eq!(row_at(11), (2, 80.0));
    let heads: Vec<(usize, f32)> = pieces(&pages, 3)
        .iter()
        .map(|(p, r, _)| (*p, r.y))
        .collect();
    assert_eq!(heads, vec![(0, 0.0), (1, 0.0), (2, 0.0)]);
    let tfoot = 6 + 2 * 12 + 1;
    let feet: Vec<(usize, f32)> = pieces(&pages, tfoot)
        .iter()
        .map(|(p, r, _)| (*p, r.y))
        .collect();
    assert_eq!(feet, vec![(0, 240.0), (1, 240.0), (2, 120.0)]);
    // Rows stay whole.
    for i in 0..12 {
        for (_, r, _) in pieces(&pages, 6 + 2 * i) {
            assert_eq!(r.height, 40.0);
        }
    }
    // The table ends after its footer on each page, not at the page's end.
    let tables: Vec<(usize, f32, f32)> = pieces(&pages, 1)
        .iter()
        .map(|(p, r, f)| {
            assert_eq!(f.cut_before, *p > 0);
            assert_eq!(f.cut_after, *p < 2);
            (*p, r.y, r.height)
        })
        .collect();
    assert_eq!(
        tables,
        vec![(0, 0.0, 280.0), (1, 0.0, 280.0), (2, 0.0, 160.0)]
    );
}

#[test]
fn a_row_taller_than_a_page_breaks_inside() {
    let tall = format!(
        r#"{{"type": "table", "children": [{{"type": "tr", "children": [{{"type": "td", "className": "p-0", "children": [{}]}}]}}]}}"#,
        lines(20, "")
    );
    let pages = paginate(&div("", &tall));
    assert_eq!(pages.pages.len(), 2);
    // Every line shows, once.
    let shown: usize = pieces(&pages, 4)
        .iter()
        .map(|(_, _, f)| match &f.content {
            Content::Text(t) => t.lines.len(),
            _ => 0,
        })
        .sum();
    assert_eq!(shown, 20);
}

#[test]
fn flex_columns_break_between_items_and_rows_move_whole() {
    let column = div(
        "",
        &format!(
            "{},{}",
            div("h-[200px]", ""),
            div("flex flex-col", &boxes(&["h-[60px]"; 3]))
        ),
    );
    let pages = paginate(&column);
    assert_eq!(at(&pages, 3), (0, 200.0));
    assert_eq!(at(&pages, 4), (1, 0.0));

    let row = div(
        "",
        &format!(
            "{},{}",
            div("h-[250px]", ""),
            div("flex gap-2", &boxes(&["h-[100px] w-10"; 2]))
        ),
    );
    let pages = paginate(&row);
    assert_eq!(at(&pages, 2), (1, 0.0));
    assert_eq!(at(&pages, 3), (1, 0.0));
    assert_eq!(at(&pages, 4), (1, 0.0));
}

#[test]
fn a_box_cut_by_a_break_reaches_the_page_end() {
    let json = div("border-4 p-2", &boxes(&["h-[200px]", "h-[200px]"]));
    let pages = paginate(&json);
    let cut: Vec<(usize, Rect, bool, bool)> = pieces(&pages, 0)
        .iter()
        .map(|(p, r, f)| (*p, *r, f.cut_before, f.cut_after))
        .collect();
    assert_eq!(cut.len(), 2);
    assert_eq!(cut[0].0, 0);
    assert_eq!((cut[0].1.y, cut[0].1.height), (0.0, 300.0));
    assert_eq!((cut[0].2, cut[0].3), (false, true));
    // The second piece starts at the top: the first box's bottom (212)
    // ended page 1.
    assert_eq!((cut[1].1.y, cut[1].2, cut[1].3), (0.0, true, false));
    assert_eq!(at(&pages, 2), (1, 0.0));
}

#[test]
fn content_with_no_break_is_cut_at_the_page_end() {
    let pages = paginate(&div("", &boxes(&["h-[700px]"])));
    assert_eq!(pages.pages.len(), 3);
    let tops: Vec<(usize, f32, f32)> = pieces(&pages, 1)
        .iter()
        .map(|(p, r, _)| (*p, r.y, r.height))
        .collect();
    assert_eq!(
        tops,
        vec![(0, 0.0, 300.0), (1, 0.0, 300.0), (2, 0.0, 100.0)]
    );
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
