//! Stopping a render from another thread.
#![cfg(all(feature = "pdf", feature = "raster", feature = "svg"))]
#![allow(clippy::unwrap_used, clippy::panic)]

use std::time::{Duration, Instant};

use otf_typeset::{
    CancelToken, ErrorCode, ImageOptions, PageOptions, PageSize, PdfOptions, Resources, SvgOptions,
    Tree, render_image, render_pdf, render_scenes, render_svg, validate,
};

/// A table of `rows` rows of five cells.
fn table(rows: usize) -> Tree {
    let cell = |t: String| {
        format!(r##"{{"type": "td", "children": [{{"type": "#text", "text": "{t}"}}]}}"##)
    };
    let rows: Vec<String> = (0..rows)
        .map(|r| {
            let cells: Vec<String> = (0..5).map(|c| cell(format!("Row {r}, cell {c}"))).collect();
            format!(r#"{{"type": "tr", "children": [{}]}}"#, cells.join(","))
        })
        .collect();
    let json = format!(r#"{{"type": "table", "children": [{}]}}"#, rows.join(","));
    Tree::from_json(json.as_bytes()).unwrap()
}

#[test]
fn a_cancelled_token_stops_every_render() {
    let (tree, r) = (table(3), Resources::new());
    let token = CancelToken::new();
    token.cancel();
    let size = PageSize::A4;
    let page = PageOptions::new(size).cancel(token.clone());
    let errors = [
        render_scenes(&tree, &r, &page).map(|_| ()).unwrap_err(),
        render_pdf(&tree, &r, &PdfOptions::new(size).cancel(token.clone())).unwrap_err(),
        render_image(&tree, &r, &ImageOptions::new(size).cancel(token.clone())).unwrap_err(),
        render_svg(&tree, &r, &SvgOptions::new(size).cancel(token.clone())).unwrap_err(),
    ];
    for e in errors {
        assert_eq!(e.code(), ErrorCode::Cancelled);
        assert_eq!(e.to_string(), "ERR_TREEFRAME_CANCELLED: cancelled");
    }
    let found = validate(&tree, &r, page);
    assert_eq!(found.last().unwrap().code, "ERR_TREEFRAME_CANCELLED");
}

#[test]
fn a_token_nobody_cancels_changes_nothing() {
    let (tree, r) = (table(3), Resources::new());
    let plain = PdfOptions::a4();
    let with = plain.clone().cancel(CancelToken::new());
    assert!(
        render_pdf(&tree, &r, &plain).unwrap() == render_pdf(&tree, &r, &with).unwrap(),
        "the PDFs differ"
    );
}

#[test]
fn a_cancelled_render_says_so_whatever_else_is_wrong() {
    let json = br#"{"type": "div", "style": {"float": "left"}}"#;
    let (tree, r) = (Tree::from_json(json).unwrap(), Resources::new());
    let token = CancelToken::new();
    token.cancel();
    let e = render_pdf(&tree, &r, &PdfOptions::a4().cancel(token)).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Cancelled);
}

/// Cancels a render at moments all through it: it must stop, and soon.
#[test]
fn a_render_under_way_stops_wherever_it_is() {
    let (tree, r) = (table(300), Resources::new());
    let start = Instant::now();
    render_pdf(&tree, &r, &PdfOptions::a4()).unwrap();
    let whole = start.elapsed();
    let mut stopped = 0;
    for part in 1..10u32 {
        let token = CancelToken::new();
        let options = PdfOptions::a4().cancel(token.clone());
        std::thread::scope(|scope| {
            let render = scope.spawn(|| {
                let done = render_pdf(&tree, &r, &options);
                (done, Instant::now())
            });
            std::thread::sleep(whole * part / 10);
            token.cancel();
            let cancelled = Instant::now();
            let (done, end) = render.join().unwrap();
            // It may have finished first on a machine that sped up.
            if let Err(e) = done {
                assert_eq!(e.code(), ErrorCode::Cancelled);
                stopped += 1;
                let late = end.saturating_duration_since(cancelled);
                // Writing fonts is the longest step without a check.
                assert!(
                    late < whole / 2 + Duration::from_millis(500),
                    "cancelled at {part}/10, it stopped {late:?} later of {whole:?}"
                );
            }
        });
    }
    assert!(stopped > 0, "no render was stopped");
}
