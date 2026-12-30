//! Lay out, paginate and paint hostile JSON: every outcome is an error, the
//! scenes or a document, without panicking, overflowing the stack or running
//! away, whatever the classes, styles and nesting. What renders is also hit
//! tested, over each page and past its edges.
#![no_main]

use libfuzzer_sys::{fuzz_mutator, fuzz_target};
use otf_treeframe_layout::{LayoutOptions, node_paths};
use otf_treeframe_paint::element_at;
use otf_treeframe_style::{Media, compute};
use otf_typeset::{
    Base, CancelToken, ColorScheme, ErrorCode, ImageFormat, ImageOptions, Limits, PageOptions,
    PdfOptions, PdfProfile, Resources, Sides, SvgOptions, Tree, layout_pages, render_image,
    render_pdf, render_scenes, render_svg, validate,
};
use otf_typeset_fuzz::{Share, Stage, mutate};

static SHARE: Share = Share::new();

/// A 2 × 2 PNG, for `img` and `mask-image`.
const IMAGE: &[u8] = include_bytes!("../image.png");
const FONT: &[u8] = include_bytes!("../../crates/otf-typeset/tests/fonts/Cantarell-VF.otf");

thread_local! {
    static RESOURCES: Resources = {
        let mut r = Resources::new();
        let _ = r.add_font(FONT);
        r.add_image("a", IMAGE);
        r
    };
}

/// Small enough that each input runs in milliseconds; depth still well past
/// what real documents nest.
fn limits() -> Limits {
    Limits::new()
        .max_depth(48)
        .max_nodes(512)
        .max_json_values(4096)
        .max_text_bytes(4096)
}

// One in 32 is cut and spliced as bytes; the `json` target does that more.
fuzz_mutator!(|data: &mut [u8], size: usize, max_size: usize, seed: u32| {
    mutate(data, size, max_size, seed, 32, |json| {
        Tree::from_json_with_limits(json, &limits()).is_ok_and(|tree| {
            let options = PageOptions::new((400.0, 300.0)).base(Base::Tailwind);
            RESOURCES.with(|r| validate(&tree, r, &options).is_empty())
        })
    })
});

/// Looks for the element at points of every page of a tree that renders.
/// Gives whether any point had one.
fn hits(tree: &Tree, r: &Resources, options: &PageOptions) -> bool {
    let m = options.margins;
    let (w, h) = (
        options.width - m.horizontal(),
        options.height - m.vertical(),
    );
    let mut media = Media::new(w, h);
    media.color_scheme = options.color_scheme;
    let styles = compute(tree, &r.theme, options.base, media).expect("it renders");
    // Every image is the one picture.
    let size = |_: usize, _: &_| Ok((2.0, 2.0));
    let layout = LayoutOptions::new(w, h).image_size(&size);
    let laid = layout_pages(tree, &styles, &r.fonts, &layout, m, options.max_pages);
    let laid = laid.expect("it renders");
    let paths = node_paths(tree);
    let (w, h) = (laid.width, laid.height);
    let mut any = false;
    for page in &laid.pages {
        let at = |x, y| element_at(&laid.styles, page, &paths, x, y);
        for i in 0..36u8 {
            let (across, down) = (f32::from(i % 6) + 0.5, f32::from(i / 6) + 0.5);
            let (x, y) = (across * w / 6.0, down * h / 6.0);
            if let Some(hit) = at(x, y) {
                assert_eq!(paths.get(hit.node), Some(hit.path));
                any = true;
            }
        }
        for (x, y) in [
            (-1.0, 1.0),
            (1.0, -1.0),
            (w, 0.0),
            (0.0, h),
            (f32::NAN, 0.0),
        ] {
            assert_eq!(at(x, y), None, "outside the page");
        }
    }
    any
}

fuzz_target!(|data: &[u8]| {
    SHARE.input();
    let Ok(tree) = Tree::from_json_with_limits(data, &limits()) else {
        return;
    };
    SHARE.reached(Stage::Read);
    let mut reached = (false, false);
    // Each input renders on one page and to one format, which its bytes
    // pick: more inputs, rather than one input every way.
    let pick = data.iter().fold(7usize, |a, b| {
        a.wrapping_mul(31).wrapping_add(usize::from(*b))
    });
    let (w, h, base) = [
        (400.0, 300.0, Base::Tailwind),
        (400.0, 300.0, Base::Browser),
        (300.0, 200.0, Base::Tailwind),
        (1.0, 1.0, Base::Browser),
    ][pick % 4];
    let scheme = [ColorScheme::Light, ColorScheme::Dark][pick / 4 % 2];
    RESOURCES.with(|r| {
        // Paginated, with margins; few pages, so a runaway height stops at
        // the limit quickly.
        let pages = PageOptions::new((w, h))
            .base(base)
            .color_scheme(scheme)
            .margins(Sides::new(h / 10.0, 0.0, h / 10.0, w / 20.0))
            .max_pages(16);
        // `validate` finds first what rendering stops at; when it finds
        // nothing, only the page limit can stop rendering.
        let found = validate(&tree, r, &pages);
        reached.0 = found.is_empty();
        match render_scenes(&tree, r, &pages) {
            Err(e) => match found.first() {
                Some(first) => assert_eq!(e.to_string(), first.to_string()),
                // Past every check, only what needs the layout fails.
                None => assert_eq!(e.limit(), Some(otf_typeset::Limit::Pages), "{e}"),
            },
            Ok(_) => {
                assert!(found.is_empty(), "rendered, but {}", found[0]);
                reached.1 = true;
                if hits(&tree, r, &pages) {
                    SHARE.reached(Stage::Hit);
                }
            }
        }
        // The writers read the same scene: whatever they are given, they
        // write a document or fail cleanly.
        match pick / 8 % 3 {
            0 => {
                let svg = SvgOptions::new((w, h)).base(base).color_scheme(scheme);
                if let Err(e) = render_svg(&tree, r, &svg) {
                    let _ = e.to_string();
                }
            }
            1 => {
                // Pixels, at a size the renderer is quick at.
                let image = ImageOptions::new((w, h))
                    .base(base)
                    .color_scheme(scheme)
                    .scale(0.25)
                    .format(ImageFormat::Rgba);
                if let Err(e) = render_image(&tree, r, &image) {
                    let _ = e.to_string();
                }
            }
            _ => {
                // Links, bookmarks, structure and metadata, and one
                // profile's rules.
                let pdf = PdfOptions::new((w, h))
                    .base(base)
                    .color_scheme(scheme)
                    .max_pages(16)
                    .title("Fuzz");
                let profile = PdfProfile::ALL.get(pick / 24 % (PdfProfile::ALL.len() + 1));
                let held = profile.map_or(pdf.clone(), |p| pdf.clone().profile(*p));
                if render_pdf(&tree, r, &held).is_ok() && pick / 240 % 8 == 0 {
                    assert!(render_pdf(&tree, r, &pdf).is_ok(), "a profile allowed more");
                }
                // What a PDF cannot have, `validate` finds.
                if let Err(e) = render_pdf(&tree, r, &pdf)
                    && e.code() == ErrorCode::Unsupported
                {
                    assert!(!validate(&tree, r, &pdf).is_empty(), "not found: {e}");
                }
                // A cancelled render says so, whatever else is wrong.
                let token = CancelToken::new();
                token.cancel();
                let e = render_pdf(&tree, r, &pdf.cancel(token)).err();
                assert_eq!(e.map(|e| e.code()), Some(ErrorCode::Cancelled));
            }
        }
    });
    if reached.0 {
        SHARE.reached(Stage::LaidOut);
    }
    if reached.1 {
        SHARE.reached(Stage::Rendered);
    }
});
