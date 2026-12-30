//! The deepest tree the default limits allow, in every format, on the stack
//! a spawned thread gets: 2 MiB in a release build.
#![cfg(all(feature = "pdf", feature = "raster", feature = "svg"))]
#![allow(clippy::unwrap_used, clippy::panic)]

use otf_typeset::{
    ImageOptions, Limits, PdfOptions, Resources, SvgOptions, Tree, render_image, render_pdf,
    render_svg,
};

#[test]
fn the_deepest_tree_renders_on_a_thread() {
    // The elements, then the text.
    let depth = Limits::default().max_depth - 1;
    for open in [
        r#"{"type": "div", "children": ["#,
        r#"{"type": "div", "style": {"opacity": 0.99, "overflow": "hidden"}, "children": ["#,
    ] {
        let json = format!(
            r##"{}{{"type": "#text", "text": "deep"}}{}"##,
            open.repeat(depth),
            "]}".repeat(depth)
        );
        std::thread::Builder::new()
            .stack_size(if cfg!(debug_assertions) {
                8 << 20
            } else {
                2 << 20
            })
            .spawn(move || {
                let tree = Tree::from_json(json.as_bytes()).unwrap();
                let (r, size) = (Resources::new(), (200.0, 100.0));
                render_pdf(&tree, &r, &PdfOptions::new(size)).unwrap();
                render_svg(&tree, &r, &SvgOptions::new(size)).unwrap();
                render_image(&tree, &r, &ImageOptions::new(size)).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
