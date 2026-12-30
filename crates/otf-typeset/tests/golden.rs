//! Golden images: whole documents rendered and compared byte for byte with
//! the references in `tests/golden/`. `OTF_BLESS=1 cargo test` writes them
//! anew; look at every changed image before committing it.
// Written with Tailwind classes; `style`-only trees are tested in every build.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_2d_engine_testing::golden::{GoldenCase, GoldenSuite};
use otf_2d_engine_testing::image::Image as Golden;
use otf_typeset::{
    Base, ImageFormat, ImageOptions, PageSize, SvgOptions, Tree, render_image, render_svg,
};

mod documents;

use documents::*;

fn render(json: &str, width: f32, height: f32, look: Look) -> Result<Golden, String> {
    let tree = Tree::from_json(json.as_bytes()).map_err(|e| e.to_string())?;
    let options = ImageOptions::new((width, height))
        .base(look.0)
        .color_scheme(look.1)
        .format(ImageFormat::Rgba);
    let rgba = render_image(&tree, &resources(), &options).map_err(|e| e.to_string())?;
    Golden::from_rgba8(width.ceil() as u32, height.ceil() as u32, rgba)
        .map_err(|e| format!("{e:?}"))
}

#[test]
fn goldens() {
    let mut suite = GoldenSuite::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden"));
    suite.failure_dir(concat!(env!("CARGO_TARGET_TMPDIR"), "/golden-failures"));
    // Each case renders by its place in `cases()`: the suite takes plain
    // functions, not closures that capture.
    fn case<const I: usize>(_: bool) -> Result<Golden, String> {
        let (_, json, width, height, look) = cases().swap_remove(I);
        render(&json, width, height, look)
    }
    macro_rules! runs {
        ($($i:literal)*) => { [$(case::<$i>),*] };
    }
    let runs: [fn(bool) -> Result<Golden, String>; 21] =
        runs!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20);
    assert_eq!(runs.len(), cases().len(), "a case for every document");
    for ((name, ..), run) in cases().into_iter().zip(runs) {
        suite.register(GoldenCase::new(name, run));
    }
    suite.run_or_panic();
}

/// Where `svg_goldens` writes each document as SVG, for
/// `scripts/svg-check.sh` to validate and rasterize.
const SVG_DIR: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/svg-goldens");

/// Every golden document as SVG: whole, the same bytes each time, text as
/// outlines and images inline. Written to `SVG_DIR`.
#[test]
fn svg_goldens() {
    std::fs::create_dir_all(SVG_DIR).unwrap();
    let resources = resources();
    for (name, json, width, height, look) in cases() {
        let tree = Tree::from_json(json.as_bytes()).unwrap();
        let options = SvgOptions::new((width, height))
            .base(look.0)
            .color_scheme(look.1);
        let svg = render_svg(&tree, &resources, &options).unwrap();
        assert_eq!(
            svg,
            render_svg(&tree, &resources, &options).unwrap(),
            "{name}: not deterministic"
        );
        assert!(
            svg.contains(&format!(r#"width="{width}""#)),
            "{name}: {}",
            &svg[..200]
        );
        assert!(!svg.contains("<text") && !svg.contains("<script"), "{name}");
        assert!(svg.trim_end().ends_with("</svg>"), "{name}");
        std::fs::write(format!("{SVG_DIR}/{name}.svg"), &svg).unwrap();
    }
}

/// Compares the rasters in the directory `var` names with the goldens: on
/// average within `mean` %, and at most `off` % of pixels more than 48
/// levels off in a channel (edges, anti-aliasing, image filters).
fn compare_rasters(var: &str, mean: f64, off: impl Fn(&str) -> f64) {
    let Some(dir) = std::env::var_os(var) else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let golden_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden");
    let mut failures = Vec::new();
    for (name, ..) in cases() {
        let chrome = Golden::read_png(dir.join(format!("{name}.png"))).unwrap();
        let golden = Golden::read_png(format!("{golden_dir}/{name}.png")).unwrap();
        assert_eq!(
            (chrome.width(), chrome.height()),
            (golden.width(), golden.height()),
            "{name}: size"
        );
        let (mut sum, mut far) = (0u64, 0u64);
        for (a, b) in chrome
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(golden.data().as_chunks::<4>().0)
        {
            let d = (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap_or(0);
            sum += u64::from(d);
            far += u64::from(d > 48);
        }
        let n = u64::from(golden.width()) * u64::from(golden.height());
        let average = sum as f64 / n as f64 / 255.0 * 100.0;
        let share = far as f64 / n as f64 * 100.0;
        println!("{name}: mean {average:.2} %, {share:.2} % of pixels off by more than 48");
        if average > mean || share > off(name) {
            failures.push(format!("{name}: mean {average:.2} %, {share:.2} % off"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

/// Chrome's rendering of each SVG golden against its PNG golden, when
/// `scripts/svg-check.sh` has made them. Two renderers never agree pixel
/// for pixel; this asks that they draw the same thing.
#[test]
fn svg_rasters_match_the_goldens() {
    compare_rasters("OTF_SVG_RASTERS", 1.5, |_| 2.5);
}

/// Chrome's rendering of each document as HTML with the real Tailwind
/// against its golden, when `scripts/chrome-check.sh` has made them. Text
/// is hinted and placed by another engine, so small text counts for more
/// than in the SVG check.
#[test]
fn html_rasters_match_the_goldens() {
    compare_rasters("OTF_HTML_RASTERS", 2.0, |_| 4.0);
}

/// Writes each document as JSON for `scripts/chrome/render.mjs`.
#[test]
fn html_documents() {
    const DIR: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/html-goldens");
    let _ = std::fs::remove_dir_all(DIR);
    std::fs::create_dir_all(DIR).unwrap();
    let images = html_images();
    for (name, json, width, height, look) in cases() {
        let document = html_document(&json, width, height, look, &images);
        std::fs::write(format!("{DIR}/{name}.json"), document.to_string()).unwrap();
    }
}

/// A3 turned landscape: 420 × 297 mm, 1587.4 × 1122.5 CSS px, drawn on
/// 1588 × 1123 pixels.
#[test]
fn landscape_a3_golden() {
    fn run(_: bool) -> Result<Golden, String> {
        let options = ImageOptions::new(PageSize::A3)
            .base(Base::Tailwind)
            .landscape()
            .format(ImageFormat::Rgba);
        let (w, h) = (options.page.width, options.page.height);
        if !(w > h && (w - 1587.4).abs() < 0.1 && (h - 1122.5).abs() < 0.1) {
            return Err(format!("A3 landscape is {w} × {h}"));
        }
        let tree = Tree::from_json(landscape_board().as_bytes()).map_err(|e| e.to_string())?;
        let rgba = render_image(&tree, &resources(), &options).map_err(|e| e.to_string())?;
        Golden::from_rgba8(w.ceil() as u32, h.ceil() as u32, rgba).map_err(|e| format!("{e:?}"))
    }
    let mut suite = GoldenSuite::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden"));
    suite.failure_dir(concat!(env!("CARGO_TARGET_TMPDIR"), "/golden-failures"));
    suite.register(GoldenCase::new("a3-landscape", run));
    suite.run_or_panic();
}
