//! Lay out, paginate and paint hostile JSON: every outcome is an error, the
//! scenes or a document, without panicking, overflowing the stack or running
//! away, whatever the classes, styles and nesting.
#![no_main]

use libfuzzer_sys::fuzz_target;
use otf_typeset::{
    Base, ColorScheme, Limits, PageOptions, PdfOptions, Resources, Sides, SvgOptions, Tree,
    render_pdf, render_scenes, render_svg, validate,
};

const FONT: &[u8] = include_bytes!("../../crates/otf-typeset/tests/fonts/Cantarell-VF.otf");

thread_local! {
    static RESOURCES: Resources = {
        let mut r = Resources::new();
        let _ = r.add_font(FONT);
        r
    };
}

fuzz_target!(|data: &[u8]| {
    // Small enough that each input runs in milliseconds; depth still well
    // past what real documents nest.
    let limits = Limits::new()
        .max_depth(48)
        .max_nodes(512)
        .max_json_values(4096)
        .max_text_bytes(4096);
    let Ok(tree) = Tree::from_json_with_limits(data, &limits) else {
        return;
    };
    RESOURCES.with(|r| {
        for (w, h, base) in [
            (400.0, 300.0, Base::Tailwind),
            (300.0, 200.0, Base::Browser),
            (1.0, 1.0, Base::Browser),
        ] {
            // Paginated, with margins; few pages, so a runaway height stops
            // at the limit quickly.
            let pages = PageOptions::new((w, h))
                .base(base)
                .color_scheme(if w == 400.0 {
                    ColorScheme::Dark
                } else {
                    ColorScheme::Light
                })
                .margins(Sides::new(h / 10.0, 0.0, h / 10.0, w / 20.0))
                .max_pages(16);
            // `validate` finds first what rendering stops at; when it finds
            // nothing, only the page limit can stop rendering.
            let found = validate(&tree, r, &pages);
            match render_scenes(&tree, r, &pages) {
                Err(e) => match found.first() {
                    Some(first) => assert_eq!(e.to_string(), first.to_string()),
                    // Past every check, only what needs the layout fails.
                    None => assert_eq!(e.limit(), Some(otf_typeset::Limit::Pages), "{e}"),
                },
                Ok(_) => assert!(found.is_empty(), "rendered, but {}", found[0]),
            }
            // The SVG writer reads the same scene: whatever it is given, it
            // writes a document or fails cleanly.
            if let Err(e) = render_svg(&tree, r, &SvgOptions::new((w, h)).base(base)) {
                let _ = e.to_string();
            }
        }
        // The PDF writer, with its links, bookmarks and metadata.
        if let Err(e) = render_pdf(&tree, r, &PdfOptions::new((400.0, 300.0)).max_pages(16)) {
            let _ = e.to_string();
        }
    });
});
