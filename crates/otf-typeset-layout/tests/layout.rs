//! Layout from JSON trees and Tailwind classes to boxes, checked against
//! what a browser lays out for the same markup.
// Written with Tailwind classes; `style`-only trees are tested in every build.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_typeset_layout::{Content, Fonts, Fragment, LayoutOptions, Page, Rect, layout};
use otf_typeset_style::{Base, Media, Theme, compute};
use otf_typeset_tree::{Error, ErrorCode, ImageSource, Tree};

const FONT: &[u8] = include_bytes!("../../otf-typeset/tests/fonts/Cantarell-VF.otf");

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    fonts.add(FONT).unwrap();
    fonts
}

fn images(_: usize, src: &ImageSource) -> Result<(f32, f32), Error> {
    match src {
        ImageSource::Key(k) if k == "wide" => Ok((200.0, 100.0)),
        ImageSource::Key(k) if k == "square" => Ok((50.0, 50.0)),
        _ => Err(Error::invalid("image: unknown")),
    }
}

fn try_lay(json: &str, w: f32, h: f32) -> Result<Page, Error> {
    let tree = Tree::from_json(json.as_bytes())?;
    let styles = compute(&tree, &Theme::new(), Base::Tailwind, Media::new(w, h))?;
    layout(
        &tree,
        &styles,
        &fonts(),
        &LayoutOptions::new(w, h).image_size(&images),
    )
}

fn lay(json: &str) -> Page {
    try_lay(json, 400.0, 300.0).unwrap()
}

/// The fragment of element `node` (document order), with its border box in
/// page coordinates.
fn find(page: &Page, node: usize) -> (Rect, &Fragment) {
    fn walk(f: &Fragment, x: f32, y: f32, node: usize) -> Option<(Rect, &Fragment)> {
        let (x, y) = (x + f.rect.x, y + f.rect.y);
        if f.node == Some(node) {
            return Some((Rect::new(x, y, f.rect.width, f.rect.height), f));
        }
        f.children.iter().find_map(|c| walk(c, x, y, node))
    }
    walk(&page.root, 0.0, 0.0, node).unwrap_or_else(|| panic!("no fragment for node {node}"))
}

fn rect(page: &Page, node: usize) -> (f32, f32, f32, f32) {
    let (r, _) = find(page, node);
    (r.x, r.y, r.width, r.height)
}

fn close(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) {
    let ok = [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)]
        .iter()
        .all(|(x, y)| (x - y).abs() < 0.01);
    assert!(ok, "got {a:?}, expected {b:?}");
}

fn div(class: &str, children: &str) -> String {
    format!(r#"{{"type": "div", "className": "{class}", "children": [{children}]}}"#)
}

#[test]
fn blocks_stack_and_fill_the_line() {
    let page = lay(&div(
        "p-4",
        &[div("h-10", ""), div("h-6 mx-8", "")].join(","),
    ));
    close(rect(&page, 0), (0.0, 0.0, 400.0, 16.0 + 40.0 + 24.0 + 16.0));
    close(rect(&page, 1), (16.0, 16.0, 368.0, 40.0));
    close(rect(&page, 2), (48.0, 56.0, 304.0, 24.0));
}

#[test]
fn sibling_margins_collapse_to_the_larger() {
    let page = lay(&div(
        "",
        &[div("h-10 mb-4", ""), div("h-10 mt-8", "")].join(","),
    ));
    close(rect(&page, 2), (0.0, 72.0, 400.0, 40.0));
}

#[test]
fn negative_margins_collapse_with_positive_ones() {
    let page = lay(&div(
        "",
        &[div("h-10 mb-8", ""), div("h-10 -mt-2", "")].join(","),
    ));
    // 32 + (−8) = 24.
    close(rect(&page, 2), (0.0, 64.0, 400.0, 40.0));
}

#[test]
fn a_first_child_margin_collapses_through_its_parent() {
    // No border or padding on the parent: the child's top margin is the
    // parent's (CSS 2 §8.3.1).
    let page = lay(&div("", &[div("mt-4", &div("h-10 mt-8", ""))].join(",")));
    close(rect(&page, 1), (0.0, 32.0, 400.0, 40.0));
    close(rect(&page, 2), (0.0, 32.0, 400.0, 40.0));
    // A border stops it.
    let page = lay(&div(
        "",
        &[div("mt-4 border-t", &div("h-10 mt-8", ""))].join(","),
    ));
    close(rect(&page, 1), (0.0, 16.0, 400.0, 1.0 + 32.0 + 40.0));
    close(rect(&page, 2), (0.0, 49.0, 400.0, 40.0));
}

#[test]
fn auto_margins_centre_a_block() {
    let page = lay(&div("", &div("mx-auto w-40 h-4", "")));
    close(rect(&page, 1), (120.0, 0.0, 160.0, 16.0));
    let page = lay(&div("", &div("ml-auto w-40 h-4", "")));
    close(rect(&page, 1), (240.0, 0.0, 160.0, 16.0));
}

#[test]
fn sizes_are_border_box_and_clamped() {
    let page = lay(&div("", &div("w-20 h-10 p-2 border-4", "")));
    close(rect(&page, 1), (0.0, 0.0, 80.0, 40.0));
    let page = lay(&div("", &div("w-1/2 max-w-24 min-h-12", "")));
    close(rect(&page, 1), (0.0, 0.0, 96.0, 48.0));
    // Padding and border win over a smaller width.
    let page = lay(&div("", &div("w-2 px-4", "")));
    close(rect(&page, 1), (0.0, 0.0, 32.0, 0.0));
}

#[test]
fn percent_heights_resolve_against_a_definite_parent() {
    let page = lay(&div("h-40", &div("h-1/2", "")));
    close(rect(&page, 1), (0.0, 0.0, 400.0, 80.0));
    // `h-full` on the root is the page.
    let page = lay(&div("h-full", ""));
    close(rect(&page, 0), (0.0, 0.0, 400.0, 300.0));
}

#[test]
fn flex_row_grows_and_shrinks() {
    let page = lay(&div(
        "flex w-[300px]",
        &[
            div("w-20 h-4", ""),
            div("grow h-4", ""),
            div("w-10 h-4", ""),
        ]
        .join(","),
    ));
    close(rect(&page, 1), (0.0, 0.0, 80.0, 16.0));
    close(rect(&page, 2), (80.0, 0.0, 180.0, 16.0));
    close(rect(&page, 3), (260.0, 0.0, 40.0, 16.0));
    // Too wide: shrink in proportion to size × shrink.
    let page = lay(&div(
        "flex w-[100px]",
        &[div("w-[100px] h-4", ""), div("w-[100px] h-4", "")].join(","),
    ));
    close(rect(&page, 1), (0.0, 0.0, 50.0, 16.0));
    close(rect(&page, 2), (50.0, 0.0, 50.0, 16.0));
    // `shrink-0` holds.
    let page = lay(&div(
        "flex w-[100px]",
        &[div("w-[80px] shrink-0 h-4", ""), div("w-[100px] h-4", "")].join(","),
    ));
    close(rect(&page, 1), (0.0, 0.0, 80.0, 16.0));
    close(rect(&page, 2), (80.0, 0.0, 20.0, 16.0));
}

#[test]
fn flex_grow_respects_max_width() {
    let page = lay(&div(
        "flex w-[300px]",
        &[div("grow max-w-20 h-4", ""), div("grow h-4", "")].join(","),
    ));
    close(rect(&page, 1), (0.0, 0.0, 80.0, 16.0));
    close(rect(&page, 2), (80.0, 0.0, 220.0, 16.0));
}

#[test]
fn flex_justify_and_align() {
    let items = [div("w-10 h-4", ""), div("w-10 h-8", "")].join(",");
    let page = lay(&div(
        "flex h-20 w-[200px] justify-between items-center",
        &items,
    ));
    close(rect(&page, 1), (0.0, 32.0, 40.0, 16.0));
    close(rect(&page, 2), (160.0, 24.0, 40.0, 32.0));
    let page = lay(&div("flex w-[200px] justify-center gap-4", &items));
    close(rect(&page, 1), (52.0, 0.0, 40.0, 16.0));
    close(rect(&page, 2), (108.0, 0.0, 40.0, 32.0));
    // Stretch is the default: an item without a height fills the line.
    let page = lay(&div(
        "flex h-20",
        &[div("w-10", ""), div("w-10 h-8", "")].join(","),
    ));
    close(rect(&page, 1), (0.0, 0.0, 40.0, 80.0));
    let page = lay(&div("flex w-[200px] justify-end", &items));
    close(rect(&page, 2), (160.0, 0.0, 40.0, 32.0));
}

#[test]
fn flex_auto_margins_take_free_space() {
    let page = lay(&div(
        "flex w-[200px]",
        &[div("w-10 h-4", ""), div("ml-auto w-10 h-4", "")].join(","),
    ));
    close(rect(&page, 2), (160.0, 0.0, 40.0, 16.0));
}

#[test]
fn flex_wrap_breaks_lines() {
    let items: Vec<String> = (0..5).map(|_| div("w-20 h-4", "")).collect();
    let page = lay(&div("flex flex-wrap w-[200px] gap-2", &items.join(",")));
    // 80 + 8 + 80 = 168 fits, a third does not.
    close(rect(&page, 2), (88.0, 0.0, 80.0, 16.0));
    close(rect(&page, 3), (0.0, 24.0, 80.0, 16.0));
    close(rect(&page, 5), (0.0, 48.0, 80.0, 16.0));
    close(rect(&page, 0), (0.0, 0.0, 200.0, 64.0));
}

#[test]
fn flex_column_with_reverse_and_grow() {
    let page = lay(&div(
        "flex flex-col h-40",
        &[div("h-10", ""), div("grow", ""), div("h-10", "")].join(","),
    ));
    close(rect(&page, 2), (0.0, 40.0, 400.0, 80.0));
    close(rect(&page, 3), (0.0, 120.0, 400.0, 40.0));
    let page = lay(&div(
        "flex flex-col-reverse h-40",
        &[div("h-10", ""), div("h-4", "")].join(","),
    ));
    close(rect(&page, 1), (0.0, 120.0, 400.0, 40.0));
    close(rect(&page, 2), (0.0, 104.0, 400.0, 16.0));
    // Items centred across a column fit their content.
    let page = lay(&div("flex flex-col items-center", &div("w-10 h-4", "")));
    close(rect(&page, 1), (180.0, 0.0, 40.0, 16.0));
}

#[test]
fn absolute_boxes_sit_in_their_positioned_ancestor() {
    let page = lay(&div(
        "p-10",
        &div(
            "relative h-40 w-40 m-4",
            &[
                div("absolute top-2 right-2 w-4 h-4", ""),
                div("absolute inset-0", ""),
            ]
            .join(","),
        ),
    ));
    close(rect(&page, 1), (56.0, 56.0, 160.0, 160.0));
    close(
        rect(&page, 2),
        (56.0 + 160.0 - 8.0 - 16.0, 64.0, 16.0, 16.0),
    );
    // `inset-0` stretches to the padding box.
    close(rect(&page, 3), (56.0, 56.0, 160.0, 160.0));
    assert!(find(&page, 2).1.positioned);
}

#[test]
fn absolute_without_offsets_stays_where_it_would_have_been() {
    let page = lay(&div(
        "relative",
        &[div("h-10", ""), div("absolute w-4 h-4", ""), div("h-2", "")].join(","),
    ));
    close(rect(&page, 2), (0.0, 40.0, 16.0, 16.0));
    // It takes no room in the flow.
    close(rect(&page, 3), (0.0, 40.0, 400.0, 8.0));
}

#[test]
fn fixed_boxes_sit_on_the_page() {
    let page = lay(&div(
        "relative m-10 h-20",
        &div("fixed bottom-0 left-0 w-8 h-8", ""),
    ));
    close(rect(&page, 1), (0.0, 268.0, 32.0, 32.0));
}

#[test]
fn absolute_auto_width_shrinks_to_fit() {
    let page = lay(&div(
        "relative h-20",
        &div("absolute left-4 top-0 px-2", &div("w-10 h-4", "")),
    ));
    close(rect(&page, 1), (16.0, 0.0, 56.0, 16.0));
}

#[test]
fn relative_offsets_move_without_reflow() {
    let page = lay(&div(
        "",
        &[div("relative top-2 left-4 h-4", ""), div("h-4", "")].join(","),
    ));
    close(rect(&page, 1), (16.0, 8.0, 400.0, 16.0));
    close(rect(&page, 2), (0.0, 16.0, 400.0, 16.0));
}

#[test]
fn display_none_takes_no_room() {
    let page = lay(&div(
        "",
        &[div("hidden h-10", &div("h-4", "")), div("h-4", "")].join(","),
    ));
    close(rect(&page, 3), (0.0, 0.0, 400.0, 16.0));
}

#[test]
fn images_keep_their_ratio() {
    let img = |class: &str, src: &str| {
        format!(r#"{{"type": "img", "src": "{src}", "className": "{class}"}}"#)
    };
    // Preflight: block, max-width 100%.
    let page = lay(&div("w-[100px]", &img("", "wide")));
    close(rect(&page, 1), (0.0, 0.0, 100.0, 50.0));
    let page = lay(&div("", &img("h-10", "wide")));
    close(rect(&page, 1), (0.0, 0.0, 80.0, 40.0));
    let page = lay(&div("", &img("w-20 h-20 object-cover", "wide")));
    close(rect(&page, 1), (0.0, 0.0, 80.0, 80.0));
    let Content::Image { dest, clip, .. } = &find(&page, 1).1.content else {
        panic!("not an image")
    };
    // Covered: the height fills, the width overflows and is clipped.
    assert!(
        (dest.height - 80.0).abs() < 0.01 && (dest.width - 160.0).abs() < 0.01,
        "{dest:?}"
    );
    assert!((dest.x + 40.0).abs() < 0.01, "{dest:?}");
    assert_eq!(*clip, Rect::new(0.0, 0.0, 80.0, 80.0));
    let page = lay(&div("", &img("w-20 h-20 object-contain", "wide")));
    let Content::Image { dest, .. } = &find(&page, 1).1.content else {
        panic!("not an image")
    };
    assert_eq!(*dest, Rect::new(0.0, 20.0, 80.0, 40.0));
}

#[test]
fn text_wraps_and_sets_the_height() {
    let text = r##"{"type": "#text", "text": "The quick brown fox jumps over the lazy dog, again and again and again."}"##;
    let page = lay(&div("w-[120px] text-base leading-6", text));
    let (r, f) = find(&page, 0);
    let Content::Text(t) = &f.content else {
        panic!("no text")
    };
    let lines = t.layout.lines.len();
    assert!(lines >= 3, "{lines} lines");
    assert!((r.height - 24.0 * lines as f32).abs() < 0.01, "{r:?}");
    // One line, no wrapping, as wide as the page.
    let page = lay(&div("whitespace-nowrap", text));
    let Content::Text(t) = &find(&page, 0).1.content else {
        panic!("no text")
    };
    assert_eq!(t.layout.lines.len(), 1);
}

#[test]
fn line_clamp_and_truncate_end_with_an_ellipsis() {
    let text = r##"{"type": "#text", "text": "The quick brown fox jumps over the lazy dog, again and again and again."}"##;
    let page = lay(&div("w-[120px] line-clamp-2 leading-6", text));
    let (r, f) = find(&page, 0);
    let Content::Text(t) = &f.content else {
        panic!("no text")
    };
    assert_eq!(t.layout.lines.len(), 2);
    assert!(t.layout.truncated);
    assert!((r.height - 48.0).abs() < 0.01);
    let page = lay(&div("w-[120px] truncate", text));
    let Content::Text(t) = &find(&page, 0).1.content else {
        panic!("no text")
    };
    assert_eq!(t.layout.lines.len(), 1);
    assert!(t.layout.lines[0].ellipsis);
}

#[test]
fn text_inside_a_paragraph_follows_css_white_space() {
    let text = r##"{"type": "#text", "text": "  a   b\n c  "}"##;
    let page = lay(&div("", text));
    let Content::Text(t) = &find(&page, 0).1.content else {
        panic!("no text")
    };
    assert_eq!(t.text, "a b c ");
}

#[test]
fn inline_blocks_sit_on_the_line() {
    let children = [
        r##"{"type": "#text", "text": "ab "}"##.to_owned(),
        div("inline-block w-10 h-10", ""),
        r##"{"type": "#text", "text": " cd"}"##.to_owned(),
    ]
    .join(",");
    let page = lay(&div("leading-4", &children));
    let (r, _) = find(&page, 1);
    // On the baseline: its bottom edge on the text's baseline.
    let Content::Text(t) = &find(&page, 0).1.content else {
        panic!("no text")
    };
    let baseline = t.layout.lines[0].baseline;
    assert!(
        (r.y + r.height - baseline).abs() < 0.01,
        "{r:?} baseline {baseline}"
    );
    assert!(r.x > 0.0);
}

#[test]
fn inline_box_padding_takes_room_on_the_line() {
    let plain = lay(&div("", r##"{"type": "#text", "text": "ab"}"##));
    let padded = lay(&div(
        "",
        r##"{"type": "span", "className": "px-4", "children": [{"type": "#text", "text": "ab"}]}"##,
    ));
    let width = |p: &Page| {
        let Content::Text(t) = &find(p, 0).1.content else {
            panic!("no text")
        };
        t.layout.lines[0].width
    };
    assert!((width(&padded) - width(&plain) - 32.0).abs() < 0.01);
}

#[test]
fn unsupported_layout_is_an_error_with_a_path() {
    // A table caption: not laid out yet.
    let e = try_lay(&div("", &div("table-caption", "")), 400.0, 300.0).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Unsupported, "{e}");
    assert!(e.path().is_some(), "{e}");
}

/// An element with a tag, classes and children.
fn el(tag: &str, class: &str, children: &str) -> String {
    format!(r#"{{"type": "{tag}", "className": "{class}", "children": [{children}]}}"#)
}

/// A cell holding a block `w` × `h` px.
fn td(class: &str, w: u32, h: u32) -> String {
    el("td", class, &div(&format!("w-[{w}px] h-[{h}px]"), ""))
}

#[test]
fn fixed_tables_take_the_first_rows_widths() {
    // Nodes: table 0, tr 1, td 2 (div 3), td 4, td 6; second row from 8.
    let page = lay(&el(
        "table",
        "table-fixed w-[300px]",
        &[
            el(
                "tr",
                "",
                &[td("w-[60px]", 10, 16), td("", 10, 16), td("", 10, 16)].join(","),
            ),
            el(
                "tr",
                "",
                &[td("w-[200px]", 250, 8), td("", 10, 8), td("", 10, 8)].join(","),
            ),
        ]
        .join(","),
    ));
    // 60, then (300 - 60) / 2 each; the second row's widths don't count,
    // and its wide content overflows its cell.
    close(rect(&page, 2), (0.0, 0.0, 60.0, 16.0));
    close(rect(&page, 4), (60.0, 0.0, 120.0, 16.0));
    close(rect(&page, 6), (180.0, 0.0, 120.0, 16.0));
    close(rect(&page, 9), (0.0, 16.0, 60.0, 8.0));
    close(rect(&page, 0), (0.0, 0.0, 300.0, 24.0));
}

#[test]
fn automatic_tables_size_columns_from_their_content() {
    let row = el("tr", "", &[td("", 50, 10), td("", 150, 10)].join(","));
    // No width: shrinks to its columns.
    let page = lay(&el("table", "", &row));
    close(rect(&page, 0), (0.0, 0.0, 200.0, 10.0));
    close(rect(&page, 4), (50.0, 0.0, 150.0, 10.0));
    // Wider: extra in proportion to each column's max-content width.
    let page = lay(&el("table", "w-[400px]", &row));
    close(rect(&page, 2), (0.0, 0.0, 100.0, 10.0));
    close(rect(&page, 4), (100.0, 0.0, 300.0, 10.0));
    // A cell's own width holds its column; the others take the extra.
    let row = el(
        "tr",
        "",
        &[td("w-[80px]", 50, 10), td("", 150, 10)].join(","),
    );
    let page = lay(&el("table", "w-[400px]", &row));
    close(rect(&page, 2), (0.0, 0.0, 80.0, 10.0));
    close(rect(&page, 4), (80.0, 0.0, 320.0, 10.0));
    // Narrower than the content wants: min-content (words wrap), never
    // narrower; the table overflows a narrow page.
    let words = el("td", "", r##"{"type": "#text", "text": "aa bb cc"}"##);
    let page = lay(&div("w-[1px]", &el("table", "", &el("tr", "", &words))));
    let (_, w) = (rect(&page, 1).0, rect(&page, 1).2);
    assert!(w > 1.0 && w < 40.0, "{w}");
}

#[test]
fn spanning_cells_widen_their_columns() {
    // Row 1: one cell over both columns, 300 wide; row 2: two 50s.
    let page = lay(&el(
        "table",
        "",
        &[
            el("tr", "", r#"{"type": "td", "colSpan": 2, "children": [{"type": "div", "className": "w-[300px] h-4"}]}"#),
            el("tr", "", &[td("", 50, 8), td("", 50, 8)].join(",")),
        ]
        .join(","),
    ));
    close(rect(&page, 2), (0.0, 0.0, 300.0, 16.0));
    close(rect(&page, 5), (0.0, 16.0, 150.0, 8.0));
    close(rect(&page, 7), (150.0, 16.0, 150.0, 8.0));
}

#[test]
fn collapsing_borders_merge_and_take_room() {
    // Table 2 px, cells 1 px: 2 + 50 + 1 + 50 + 2, the outer lines wholly
    // inside the table's box, as Chrome and Firefox draw them.
    let page = lay(&el(
        "table",
        "border-2 border-black",
        &el(
            "tr",
            "",
            &[td("border", 50, 10), td("border", 50, 10)].join(","),
        ),
    ));
    close(rect(&page, 0), (0.0, 0.0, 105.0, 14.0));
    close(rect(&page, 2), (2.0, 2.0, 50.0, 10.0));
    close(rect(&page, 4), (53.0, 2.0, 50.0, 10.0));
    let (_, table) = find(&page, 0);
    let Content::TableBorders(borders) = &table.content else {
        panic!("no borders: {:?}", table.content);
    };
    // Three vertical lines in the row, two horizontal per column.
    assert_eq!(borders.iter().filter(|b| b.vertical).count(), 3);
    assert_eq!(borders.iter().filter(|b| !b.vertical).count(), 4);
    let middle = borders
        .iter()
        .find(|b| b.vertical && b.rect.x > 10.0 && b.rect.x < 90.0);
    let middle = middle.map(|b| (b.rect.x, b.rect.width));
    assert_eq!(middle, Some((52.0, 1.0)));
    // The outer lines start at the table's edge.
    let left = borders
        .iter()
        .filter(|b| b.vertical)
        .map(|b| b.rect.x)
        .fold(f32::MAX, f32::min);
    let top = borders
        .iter()
        .filter(|b| !b.vertical)
        .map(|b| b.rect.y)
        .fold(f32::MAX, f32::min);
    assert_eq!((left, top), (0.0, 0.0));
    // Cells keep their padding; their own borders become lines.
    let page = lay(&el("table", "", &el("tr", "", &td("border-4 p-2", 50, 10))));
    close(rect(&page, 0), (0.0, 0.0, 74.0, 34.0));
    // The 4 px line, then the 8 px padding.
    close(rect(&page, 3), (12.0, 12.0, 50.0, 10.0));
    // A set width is the border box, the lines inside it: 300 wide.
    let page = lay(&el(
        "table",
        "w-[300px] border-4",
        &el("tr", "", &[td("", 10, 10), td("", 10, 10)].join(",")),
    ));
    close(rect(&page, 0), (0.0, 0.0, 300.0, 18.0));
    let (left, right) = (rect(&page, 2), rect(&page, 4));
    assert_eq!((left.0, right.0 + right.2), (4.0, 296.0));
    // A row's border: Tailwind's `border-b` on a `tr`.
    let page = lay(&el(
        "table",
        "",
        &[
            el("tr", "border-b-2", &td("", 50, 10)),
            el("tr", "", &td("", 50, 10)),
        ]
        .join(","),
    ));
    close(rect(&page, 4), (0.0, 12.0, 50.0, 10.0));
}

#[test]
fn separate_borders_keep_their_spacing() {
    let page = lay(&el(
        "table",
        "border-separate border-spacing-2",
        &el(
            "tr",
            "",
            &[td("border", 50, 10), td("border", 50, 10)].join(","),
        ),
    ));
    // 8 + (1 + 50 + 1) + 8 + 52 + 8.
    close(rect(&page, 0), (0.0, 0.0, 128.0, 28.0));
    close(rect(&page, 2), (8.0, 8.0, 52.0, 12.0));
    close(rect(&page, 4), (68.0, 8.0, 52.0, 12.0));
    // The browser's own 2 px when no class sets it.
    let page = lay(&el(
        "table",
        "border-separate",
        &el("tr", "", &td("", 50, 10)),
    ));
    close(rect(&page, 0), (0.0, 0.0, 54.0, 14.0));
}

#[test]
fn cells_align_vertically_in_their_row() {
    let tall = td("", 20, 40);
    let page = lay(&el(
        "table",
        "",
        &el(
            "tr",
            "",
            &[
                tall,
                td("", 20, 10),
                td("align-top", 20, 10),
                td("align-bottom", 20, 10),
            ]
            .join(","),
        ),
    ));
    // Cells stretch to the row; their content sits middle by default.
    close(rect(&page, 4), (20.0, 0.0, 20.0, 40.0));
    close(rect(&page, 5), (20.0, 15.0, 20.0, 10.0));
    close(rect(&page, 7), (40.0, 0.0, 20.0, 10.0));
    close(rect(&page, 9), (60.0, 30.0, 20.0, 10.0));
}

#[test]
fn row_groups_put_the_header_first_and_footer_last() {
    let page = lay(&el(
        "table",
        "",
        &[
            el("tfoot", "", &el("tr", "", &td("", 10, 4))),
            el("tbody", "", &el("tr", "", &td("", 10, 8))),
            el("thead", "", &el("tr", "", &td("", 10, 16))),
        ]
        .join(","),
    ));
    // tfoot 1 (tr 2, td 3), tbody 5, thead 9.
    close(rect(&page, 9), (0.0, 0.0, 10.0, 16.0));
    close(rect(&page, 5), (0.0, 16.0, 10.0, 8.0));
    close(rect(&page, 1), (0.0, 24.0, 10.0, 4.0));
    close(rect(&page, 3), (0.0, 24.0, 10.0, 4.0));
}

#[test]
fn table_columns_run_right_to_left_in_rtl() {
    let json = format!(
        r#"{{"type": "table", "dir": "rtl", "className": "w-[300px] table-fixed", "children": [{}]}}"#,
        el(
            "tr",
            "",
            &[td("w-[100px]", 10, 10), td("", 10, 10)].join(",")
        )
    );
    let page = lay(&json);
    close(rect(&page, 2), (200.0, 0.0, 100.0, 10.0));
    close(rect(&page, 4), (0.0, 0.0, 200.0, 10.0));
}

#[test]
fn misplaced_table_content_is_an_error_with_a_path() {
    // Text or a block straight in a row: CSS would make anonymous cells.
    for child in [
        r##"{"type": "#text", "text": "loose"}"##.to_owned(),
        div("", ""),
    ] {
        let e = try_lay(&el("table", "", &el("tr", "", &child)), 400.0, 300.0).unwrap_err();
        assert_eq!(e.code(), ErrorCode::Unsupported, "{e}");
        assert!(e.to_string().contains("table > tr"), "{e}");
    }
    // A cell straight in a table, and dashed collapsed borders.
    let e = try_lay(&el("table", "", &td("", 1, 1)), 400.0, 300.0).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Unsupported, "{e}");
    let e = try_lay(
        &el(
            "table",
            "",
            &el("tr", "", &td("border border-dashed", 1, 1)),
        ),
        400.0,
        300.0,
    )
    .unwrap_err();
    assert!(e.to_string().contains("dashed"), "{e}");
    // Whitespace between parts is fine; an empty table is too.
    lay(&el(
        "table",
        "",
        &[
            r##"{"type": "#text", "text": " "}"##.to_owned(),
            el("tr", "", &td("", 1, 1)),
        ]
        .join(","),
    ));
    close(rect(&lay(&el("table", "", "")), 0), (0.0, 0.0, 0.0, 0.0));
}

#[test]
fn inline_svg_sizes_like_a_browser() {
    let svg = |attrs: &str, class: &str| {
        let json = format!(
            r#"{{"type": "div", "className": "w-[200px]", "children": [{{"type": "svg", {attrs} "className": "{class}"}}]}}"#
        );
        rect(&lay(&json), 1)
    };
    // Its attributes, or the viewBox ratio for a missing one.
    close(
        svg(r#""width": 24, "height": 24, "viewBox": "0 0 24 24","#, ""),
        (0.0, 0.0, 24.0, 24.0),
    );
    close(
        svg(r#""width": 48, "viewBox": "0 0 24 12","#, ""),
        (0.0, 0.0, 48.0, 24.0),
    );
    close(
        svg(r#""height": 30, "viewBox": "0 0 20 10","#, ""),
        (0.0, 0.0, 60.0, 30.0),
    );
    // Only a viewBox: as wide as the line.
    close(svg(r#""viewBox": "0 0 4 1","#, ""), (0.0, 0.0, 200.0, 50.0));
    // Neither: 300 × 150, as in browsers.
    close(svg("", ""), (0.0, 0.0, 300.0, 150.0));
    // Classes beat the attributes.
    close(
        svg(
            r#""width": 24, "height": 24, "viewBox": "0 0 24 24","#,
            "size-4",
        ),
        (0.0, 0.0, 16.0, 16.0),
    );
    close(
        svg(
            r#""width": 24, "height": 24, "viewBox": "0 0 24 24","#,
            "w-10 h-auto",
        ),
        (0.0, 0.0, 40.0, 40.0),
    );
}

#[test]
fn bad_input_is_an_error() {
    let e = try_lay(&div("", ""), 0.0, 300.0).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
    let e = try_lay(&div("", ""), f32::NAN, 300.0).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
    // An image the sizer refuses names the image's node.
    let e = try_lay(
        &div("", r#"{"type": "img", "src": "missing"}"#),
        400.0,
        300.0,
    )
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
    assert!(e.to_string().contains("img"), "{e}");
    // Text with no fonts at all (the bundled ones, if built in, off).
    let tree = Tree::from_json(br##"{"type": "p", "children": [{"type": "#text", "text": "x"}]}"##)
        .unwrap();
    let styles = compute(
        &tree,
        &Theme::new(),
        Base::Tailwind,
        Media::new(100.0, 100.0),
    )
    .unwrap();
    let mut none = Fonts::new();
    none.set_bundled(false);
    let e = layout(&tree, &styles, &none, &LayoutOptions::new(100.0, 100.0)).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
    assert!(e.to_string().contains("no fonts"), "{e}");
}

#[test]
fn deep_trees_lay_out() {
    // At the tree's default depth limit (128), every kind of box nests.
    // Layout recurses once per level: a release build fits in Rust's
    // default 2 MiB thread stack, a debug build in 4 MiB.
    let run = || {
        for class in [
            "p-px",
            "flex",
            "flex flex-col items-center",
            "relative",
            "inline-block",
        ] {
            let mut json = String::new();
            for _ in 0..127 {
                json.push_str(&format!(
                    r#"{{"type": "div", "className": "{class}", "children": ["#
                ));
            }
            json.push_str(r##"{"type": "#text", "text": "x"}"##);
            for _ in 0..127 {
                json.push_str("]}");
            }
            let started = std::time::Instant::now();
            try_lay(&json, 1000.0, 1000.0).unwrap();
            // Polynomial, not exponential, in the depth: a flex item laid
            // out twice per level would take years here.
            assert!(
                started.elapsed().as_secs() < 30,
                "{class}: {:?}",
                started.elapsed()
            );
        }
    };
    std::thread::Builder::new()
        .stack_size(if cfg!(debug_assertions) {
            4 << 20
        } else {
            2 << 20
        })
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn absolute_boxes_in_measured_flex_items_are_placed_once() {
    // A column flex item is laid out to measure it and again at its final
    // size; the absolute box inside must come out once.
    let page = lay(&div(
        "flex flex-col h-40",
        &div("relative h-10", &div("absolute top-0 right-0 w-4 h-4", "")),
    ));
    fn count(f: &Fragment, node: usize) -> usize {
        usize::from(f.node == Some(node)) + f.children.iter().map(|c| count(c, node)).sum::<usize>()
    }
    assert_eq!(count(&page.root, 2), 1);
    close(rect(&page, 2), (384.0, 0.0, 16.0, 16.0));
    // And through an inline-block, which is measured before it is placed.
    let page = lay(&div(
        "relative",
        &div("inline-block", &div("absolute bottom-0 left-0 w-4 h-4", "")),
    ));
    assert_eq!(count(&page.root, 2), 1);
}

#[test]
fn fixed_boxes_inside_absolute_ones_reach_the_page() {
    let page = lay(&div(
        "relative m-8 h-20",
        &div(
            "absolute top-2 left-2 w-10 h-10",
            &div("fixed top-0 right-0 w-4 h-4", ""),
        ),
    ));
    close(rect(&page, 2), (384.0, 0.0, 16.0, 16.0));
}

#[test]
fn images_as_flex_items_keep_their_ratio() {
    let img =
        |class: &str| format!(r#"{{"type": "img", "src": "square", "className": "{class}"}}"#);
    let page = lay(&div("flex", &[img("w-[8px]"), img("h-[2px]")].join(",")));
    close(rect(&page, 1), (0.0, 0.0, 8.0, 8.0));
    close(rect(&page, 2), (8.0, 0.0, 2.0, 2.0));
}

// ---- Right to left ----------------------------------------------------------

/// `div` with `dir="rtl"`.
fn rtl(class: &str, children: &str) -> String {
    format!(r#"{{"type": "div", "dir": "rtl", "className": "{class}", "children": [{children}]}}"#)
}

#[test]
fn a_fixed_width_block_sits_at_the_right_in_rtl() {
    // CSS 2 §10.3.3: over-constrained, the end margin (left) gives way.
    let page = lay(&rtl("", &div("w-20 h-4", "")));
    close(rect(&page, 1), (320.0, 0.0, 80.0, 16.0));
    let page = lay(&rtl("", &div("w-20 h-4 mr-4", "")));
    close(rect(&page, 1), (304.0, 0.0, 80.0, 16.0));
    // Auto margins still centre, and a left auto margin still pushes right.
    let page = lay(&rtl("", &div("w-20 h-4 mx-auto", "")));
    close(rect(&page, 1), (160.0, 0.0, 80.0, 16.0));
    // It's the parent's direction that counts.
    let page = lay(&rtl(
        "",
        r#"{"type": "div", "dir": "ltr", "className": "w-20 h-4"}"#,
    ));
    close(rect(&page, 1), (320.0, 0.0, 80.0, 16.0));
    let page = lay(&div("", &rtl("w-20 h-4", "")));
    close(rect(&page, 1), (0.0, 0.0, 80.0, 16.0));
}

#[test]
fn flex_rows_run_right_to_left_in_rtl() {
    let items = [div("w-10 h-4", ""), div("w-20 h-4", "")].join(",");
    let page = lay(&rtl("flex w-[200px] gap-2", &items));
    close(rect(&page, 1), (160.0, 0.0, 40.0, 16.0));
    close(rect(&page, 2), (72.0, 0.0, 80.0, 16.0));
    // justify-end packs them at the left, still in right-to-left order;
    // row-reverse runs left to right again.
    let page = lay(&rtl("flex w-[200px] justify-end", &items));
    close(rect(&page, 2), (0.0, 0.0, 80.0, 16.0));
    close(rect(&page, 1), (80.0, 0.0, 40.0, 16.0));
    let page = lay(&rtl("flex flex-row-reverse w-[200px]", &items));
    close(rect(&page, 1), (0.0, 0.0, 40.0, 16.0));
    // `ms-auto` (margin-inline-start) pushes the item to the left end.
    let page = lay(&rtl(
        "flex w-[200px]",
        &[div("w-10 h-4", ""), div("ms-auto w-10 h-4", "")].join(","),
    ));
    close(rect(&page, 2), (0.0, 0.0, 40.0, 16.0));
    // A physical margin keeps its side.
    let page = lay(&rtl("flex w-[200px]", &div("mr-4 w-10 h-4", "")));
    close(rect(&page, 1), (144.0, 0.0, 40.0, 16.0));
    // Wrapped lines start at the right, too.
    let wrapped: Vec<String> = (0..3).map(|_| div("w-20 h-4", "")).collect();
    let page = lay(&rtl("flex flex-wrap w-[200px]", &wrapped.join(",")));
    close(rect(&page, 3), (120.0, 16.0, 80.0, 16.0));
}

#[test]
fn flex_columns_align_to_the_right_in_rtl() {
    let page = lay(&rtl(
        "flex flex-col items-start w-[200px]",
        &div("w-10 h-4", ""),
    ));
    close(rect(&page, 1), (160.0, 0.0, 40.0, 16.0));
    let page = lay(&rtl(
        "flex flex-col items-end w-[200px]",
        &div("w-10 h-4", ""),
    ));
    close(rect(&page, 1), (0.0, 0.0, 40.0, 16.0));
    let page = lay(&rtl(
        "flex flex-col items-start w-[200px]",
        &div("w-10 h-4 mr-2", ""),
    ));
    close(rect(&page, 1), (152.0, 0.0, 40.0, 16.0));
}

#[test]
fn reversed_flex_axes_take_the_margin_on_their_start_side() {
    // flex-row-reverse: main start is the right, so `mr-4` is the start
    // margin, between the item and the right edge.
    let page = lay(&div(
        "flex flex-row-reverse w-[200px]",
        &div("mr-4 w-10 h-4", ""),
    ));
    close(rect(&page, 1), (144.0, 0.0, 40.0, 16.0));
    let page = lay(&div(
        "flex flex-row-reverse w-[200px]",
        &div("ml-4 w-10 h-4", ""),
    ));
    close(rect(&page, 1), (160.0, 0.0, 40.0, 16.0));
    // flex-col-reverse: `mb-4` lifts the item off the bottom.
    let page = lay(&div("flex flex-col-reverse h-20", &div("mb-4 h-4", "")));
    close(rect(&page, 1), (0.0, 48.0, 400.0, 16.0));
    // flex-wrap-reverse: cross start is the bottom.
    let page = lay(&div(
        "flex flex-wrap-reverse h-20 items-start",
        &div("mb-2 w-10 h-4", ""),
    ));
    close(rect(&page, 1), (0.0, 56.0, 40.0, 16.0));
}

// ---- Grid -------------------------------------------------------------------

#[test]
fn grid_columns_share_the_width_and_items_flow_in_rows() {
    let items: Vec<String> = (0..5).map(|_| div("h-4", "")).collect();
    let page = lay(&div("grid grid-cols-3 gap-4 w-[332px]", &items.join(",")));
    // (332 - 2 × 16) / 3 = 100.
    close(rect(&page, 1), (0.0, 0.0, 100.0, 16.0));
    close(rect(&page, 3), (232.0, 0.0, 100.0, 16.0));
    close(rect(&page, 4), (0.0, 32.0, 100.0, 16.0));
    close(rect(&page, 5), (116.0, 32.0, 100.0, 16.0));
    close(rect(&page, 0), (0.0, 0.0, 332.0, 48.0));
    // No columns: one, every item a row.
    let page = lay(&div("grid gap-2", &items[..2].join(",")));
    close(rect(&page, 2), (0.0, 24.0, 400.0, 16.0));
}

#[test]
fn grid_items_span_columns_and_rows() {
    let page = lay(&div(
        "grid grid-cols-3 w-[300px]",
        &[
            div("col-span-2 h-4", ""),
            div("row-span-2 h-4", ""),
            div("h-10", ""),
            div("h-4", ""),
            div("col-span-full h-2", ""),
        ]
        .join(","),
    ));
    close(rect(&page, 1), (0.0, 0.0, 200.0, 16.0));
    // The row-span item stretches over both rows: 16 + 40.
    close(rect(&page, 2), (200.0, 0.0, 100.0, 16.0));
    close(rect(&page, 3), (0.0, 16.0, 100.0, 40.0));
    close(rect(&page, 4), (100.0, 16.0, 100.0, 16.0));
    close(rect(&page, 5), (0.0, 56.0, 300.0, 8.0));
    // Without a height of its own, a spanning item fills its area.
    let page = lay(&div(
        "grid grid-cols-2 w-[200px]",
        &[div("row-span-2", ""), div("h-4", ""), div("h-6", "")].join(","),
    ));
    close(rect(&page, 1), (0.0, 0.0, 100.0, 40.0));
}

#[test]
fn grid_tracks_of_lengths_fr_and_auto() {
    let page = lay(&div(
        "grid grid-cols-[100px_1fr_auto] w-[400px]",
        &[
            div("h-4", ""),
            div("h-4", ""),
            r##"{"type": "p", "children": [{"type": "#text", "text": "Total"}]}"##.to_owned(),
        ]
        .join(","),
    ));
    let (x, _, w, _) = rect(&page, 3);
    // The auto column fits its text; the fr column takes the rest.
    assert!(w > 20.0 && w < 60.0, "{w}");
    // It has its own height, so it doesn't stretch to the 24 px row.
    close(rect(&page, 2), (100.0, 0.0, 300.0 - w, 16.0));
    assert!((x + w - 400.0).abs() < 0.01);
    // Rows: auto, then a fixed one; items stretch to their row.
    let page = lay(&div(
        "grid grid-rows-[auto_40px] grid-cols-2 w-[200px]",
        &[div("h-4", ""), div("", ""), div("", ""), div("h-2", "")].join(","),
    ));
    close(rect(&page, 2), (100.0, 0.0, 100.0, 16.0));
    close(rect(&page, 3), (0.0, 16.0, 100.0, 40.0));
    // fr rows in a definite height.
    let page = lay(&div(
        "grid grid-rows-[1fr_3fr] h-[100px] w-[200px]",
        &[div("", ""), div("", "")].join(","),
    ));
    close(rect(&page, 1), (0.0, 0.0, 200.0, 25.0));
    close(rect(&page, 2), (0.0, 25.0, 200.0, 75.0));
}

#[test]
fn grid_items_align_in_their_area() {
    // The second item's height is `auto`: 16 px of content.
    let row = |class: &str| {
        let page = lay(&div(
            &format!("grid grid-cols-2 w-[200px] {class}"),
            &[div("h-10", ""), div("", &div("h-4", ""))].join(","),
        ));
        rect(&page, 2)
    };
    close(row(""), (100.0, 0.0, 100.0, 40.0));
    close(row("items-start"), (100.0, 0.0, 100.0, 16.0));
    close(row("items-center"), (100.0, 12.0, 100.0, 16.0));
    close(row("items-end"), (100.0, 24.0, 100.0, 16.0));
    // A fixed width sits at the start of its area.
    let page = lay(&div(
        "grid grid-cols-2 w-[200px]",
        &[div("w-10 h-4", ""), div("w-10 h-4", "")].join(","),
    ));
    close(rect(&page, 2), (100.0, 0.0, 40.0, 16.0));
}

#[test]
fn grid_columns_run_right_to_left_in_rtl() {
    let page = lay(&rtl(
        "grid grid-cols-3 w-[300px]",
        &[
            div("h-4", ""),
            div("w-10 h-4", ""),
            div("col-span-2 h-4", ""),
        ]
        .join(","),
    ));
    close(rect(&page, 1), (200.0, 0.0, 100.0, 16.0));
    close(rect(&page, 2), (160.0, 0.0, 40.0, 16.0));
    close(rect(&page, 3), (100.0, 16.0, 200.0, 16.0));
}

#[test]
fn a_grid_measures_its_content() {
    // An absolutely positioned grid shrinks to fit its columns.
    let page = lay(&div(
        "relative",
        &div(
            "absolute grid grid-cols-[auto_auto] gap-2",
            &[div("w-10 h-4", ""), div("w-20 h-4", "")].join(","),
        ),
    ));
    close(rect(&page, 1), (0.0, 0.0, 128.0, 16.0));
}

#[test]
fn rows_straight_in_a_table_get_an_implied_tbody() {
    // table 0; thead 1 > tr 2 > td 3 > div 4; tr 5, tr 8; tfoot 11.
    let page = lay(&el(
        "table",
        "",
        &[
            el("thead", "", &el("tr", "", &td("", 10, 4))),
            el("tr", "", &td("", 10, 8)),
            el("tr", "", &td("", 10, 8)),
            el("tfoot", "", &el("tr", "", &td("", 10, 2))),
        ]
        .join(","),
    ));
    let (_, table) = find(&page, 0);
    let parts: Vec<(Option<usize>, usize)> = table
        .children
        .iter()
        .map(|c| (c.node, c.children.len()))
        .collect();
    // thead, one anonymous group with both rows, tfoot.
    assert_eq!(parts, [(Some(1), 1), (None, 2), (Some(11), 1)]);
    let group = &table.children[1];
    assert_eq!(
        page.styles[group.style].vertical_align,
        otf_typeset_style::VerticalAlign::Middle
    );
    close(rect(&page, 5), (0.0, 4.0, 10.0, 8.0));
    close(rect(&page, 8), (0.0, 12.0, 10.0, 8.0));
    close(rect(&page, 11), (0.0, 20.0, 10.0, 2.0));
}

#[test]
fn table_displays_make_tables_of_any_element() {
    // The same table from tags, from classes on divs and from `style`
    // objects on divs: nodes table 0, tbody 1, tr 2, cells 3 and 5, a
    // second row 7 with cells 8 and 10.
    let cell = |w: u32, h: u32| div(&format!("w-[{w}px] h-[{h}px]"), "");
    let make = |table: &str, group: &str, row: &str, cell_of: &dyn Fn(&str) -> String| {
        let tr = |a: String, b: String| row.replace("{}", &[a, b].join(","));
        let rows = [
            tr(cell_of(&cell(50, 10)), cell_of(&cell(150, 12))),
            tr(cell_of(&cell(80, 6)), cell_of(&cell(20, 6))),
        ];
        table.replace("{}", &group.replace("{}", &rows.join(",")))
    };
    let tags = make(
        &el("table", "border-separate border-spacing-0", "{}"),
        &el("tbody", "", "{}"),
        &el("tr", "", "{}"),
        &|c| el("td", "", c),
    );
    let classes = make(
        &div("table border-separate border-spacing-0", "{}"),
        &div("table-row-group", "{}"),
        &div("table-row", "{}"),
        &|c| div("table-cell align-middle", c),
    );
    let styled = |display: &str, extra: &str, children: &str| {
        format!(
            r#"{{"type": "div", "className": "{extra}", "style": {{"display": "{display}"}}, "children": [{children}]}}"#
        )
    };
    let objects = make(
        &styled("table", "border-separate border-spacing-0", "{}"),
        &styled("table-row-group", "", "{}"),
        &styled("table-row", "", "{}"),
        &|c| styled("table-cell", "align-middle", c),
    );
    let want = lay(&tags);
    // Columns as wide as their widest cells: 80 and 150.
    close(rect(&want, 3), (0.0, 0.0, 80.0, 12.0));
    close(rect(&want, 5), (80.0, 0.0, 150.0, 12.0));
    close(rect(&want, 0), (0.0, 0.0, 230.0, 18.0));
    for json in [classes, objects] {
        let got = lay(&json);
        for node in [0, 1, 2, 3, 5, 7, 8, 10] {
            close(rect(&got, node), rect(&want, node));
        }
    }
}
