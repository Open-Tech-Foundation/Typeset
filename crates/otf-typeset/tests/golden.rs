//! Golden images: whole documents rendered and compared byte for byte with
//! the references in `tests/golden/`. `OTF_BLESS=1 cargo test` writes them
//! anew; look at every changed image before committing it.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_2d_engine_testing::golden::{GoldenCase, GoldenSuite};
use otf_2d_engine_testing::image::Image as Golden;
use otf_typeset::{ImageFormat, ImageOptions, Resources, Tree, render_image};

const FONT: &[u8] = include_bytes!("fonts/Cantarell-VF.otf");

fn resources() -> Resources {
    let mut r = Resources::new();
    r.add_font(FONT).unwrap();
    // Every family a template asks for falls back to the one test font.
    r.fonts.set_generic("sans-serif", &["Cantarell"]);
    r.add_image("avatar.png", avatar());
    r
}

/// A 96 × 64 test picture: a diagonal ramp with a disc, wider than tall so
/// `object-cover` has to crop it.
fn avatar() -> Vec<u8> {
    use otf_pixels::{EncodeOptions, Format, Image, ImageDescriptor, PixelFormat};
    let (w, h) = (96u32, 64u32);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f32 - 48.0, y as f32 - 30.0);
            let inside = dx * dx + dy * dy < 18.0 * 18.0;
            let t = (x + y) as f32 / (w + h) as f32;
            let (r, g, b) = if inside {
                (250, 204, 21)
            } else {
                (
                    (20.0 + 60.0 * t) as u8,
                    (90.0 + 80.0 * t) as u8,
                    (160.0 + 80.0 * t) as u8,
                )
            };
            px.extend_from_slice(&[r, g, b, 255]);
        }
    }
    let descriptor = ImageDescriptor::new(w, h, PixelFormat::Rgba8).unwrap();
    Image::from_raw(descriptor, px)
        .unwrap()
        .output(Format::Png, EncodeOptions::default())
        .bytes()
        .unwrap()
}

fn render(json: &str, width: f32, height: f32) -> Result<Golden, String> {
    let tree = Tree::from_json(json.as_bytes()).map_err(|e| e.to_string())?;
    let options = ImageOptions::new(width, height).format(ImageFormat::Rgba);
    let rgba = render_image(&tree, &resources(), &options).map_err(|e| e.to_string())?;
    Golden::from_rgba8(width.ceil() as u32, height.ceil() as u32, rgba)
        .map_err(|e| format!("{e:?}"))
}

const SOCIAL_CARD: &str = r##"{"type": "div",
  "className": "flex h-full w-full flex-col justify-between bg-linear-to-br from-indigo-600 to-purple-700 p-16 text-white",
  "children": [
    {"type": "div", "className": "flex items-center gap-4", "children": [
      {"type": "div", "className": "h-12 w-12 rounded-full border-2 border-white bg-white/20"},
      {"type": "span", "className": "text-2xl font-semibold uppercase tracking-wide",
       "children": [{"type": "#text", "text": "Open Tech Foundation"}]}]},
    {"type": "h1", "className": "text-7xl font-bold leading-tight",
     "children": [{"type": "#text", "text": "Typeset: Tailwind layouts to pixels, in pure Rust"}]},
    {"type": "div", "className": "flex justify-between text-xl text-white/80", "children": [
      {"type": "p", "children": [{"type": "#text", "text": "opentechf.org"}]},
      {"type": "p", "className": "rounded-md bg-white px-4 py-1 font-bold text-indigo-700",
       "children": [{"type": "#text", "text": "v0.1"}]}]}]}"##;

const BADGE: &str = r##"{"type": "div", "className": "flex h-full w-full items-center justify-center bg-slate-100 p-6",
  "children": [
    {"type": "div", "className": "relative w-full overflow-hidden rounded-2xl border border-slate-200 bg-white",
     "children": [
      {"type": "div", "className": "h-20 bg-linear-to-r from-sky-500 to-emerald-400"},
      {"type": "div", "className": "absolute top-3 right-3 rounded-full bg-white/90 px-3 py-1 text-xs font-bold uppercase tracking-wider text-sky-700",
       "children": [{"type": "#text", "text": "Speaker"}]},
      {"type": "div", "className": "flex gap-4 px-6 pb-6", "children": [
        {"type": "img", "src": "avatar.png",
         "className": "-mt-10 h-20 w-20 shrink-0 rounded-full border-4 border-white object-cover"},
        {"type": "div", "className": "min-w-0 flex-1 pt-3", "children": [
          {"type": "h2", "className": "truncate text-xl font-bold text-slate-900",
           "children": [{"type": "#text", "text": "Grace Brewster Murray Hopper"}]},
          {"type": "p", "className": "text-sm text-slate-500",
           "children": [{"type": "#text", "text": "Compilers · Navy · COBOL"}]}]}]},
      {"type": "p", "className": "line-clamp-2 px-6 text-sm leading-5 text-slate-700", "children": [
        {"type": "#text", "text": "Wrote the first compiler, popularised the word "},
        {"type": "em", "className": "font-semibold text-slate-900", "children": [{"type": "#text", "text": "debugging"}]},
        {"type": "#text", "text": " and argued, all her life, that it is easier to ask forgiveness than permission. This line is cut off."}]},
      {"type": "div", "className": "flex flex-wrap gap-2 px-6 pt-4 pb-6", "children": [
        {"type": "span", "className": "rounded-full bg-sky-100 px-2.5 py-0.5 text-xs font-semibold text-sky-800", "children": [{"type": "#text", "text": "Keynote"}]},
        {"type": "span", "className": "rounded-full bg-emerald-100 px-2.5 py-0.5 text-xs font-semibold text-emerald-800", "children": [{"type": "#text", "text": "Hall A"}]},
        {"type": "span", "className": "rounded-full border border-dashed border-slate-400 px-2.5 py-0.5 text-xs text-slate-600", "children": [{"type": "#text", "text": "09:30"}]},
        {"type": "span", "className": "rounded-full bg-amber-100 px-2.5 py-0.5 text-xs font-semibold text-amber-800", "children": [{"type": "#text", "text": "Recorded"}]}]}]}]}"##;

const CERTIFICATE: &str = r##"{"type": "div", "className": "relative h-full w-full bg-amber-50 p-10",
  "children": [
    {"type": "div", "className": "h-full border-4 border-amber-800 p-2", "children": [
      {"type": "div", "className": "flex h-full flex-col items-center border-2 border-dashed border-amber-700 px-16 py-12 text-center", "children": [
        {"type": "p", "className": "text-sm font-semibold uppercase tracking-[0.3em] text-amber-700",
         "children": [{"type": "#text", "text": "Certificate of completion"}]},
        {"type": "h1", "className": "mt-6 text-5xl font-bold text-slate-900",
         "children": [{"type": "#text", "text": "Ada Lovelace"}]},
        {"type": "div", "className": "mt-4 h-px w-64 bg-amber-800"},
        {"type": "p", "className": "mt-6 max-w-xl text-lg leading-relaxed text-slate-700", "children": [
          {"type": "#text", "text": "has completed the course "},
          {"type": "strong", "className": "rounded bg-amber-200 px-1 text-slate-900", "children": [{"type": "#text", "text": "Typesetting with Tailwind"}]},
          {"type": "#text", "text": " with distinction, showing "},
          {"type": "em", "className": "underline", "children": [{"type": "#text", "text": "exceptional care"}]},
          {"type": "#text", "text": " for alignment, rhythm and the details that make a page read well."}]},
        {"type": "div", "className": "mt-auto flex w-full items-end justify-between", "children": [
          {"type": "div", "className": "w-48 text-left", "children": [
            {"type": "p", "className": "truncate border-b border-slate-400 pb-1 text-base text-slate-900",
             "children": [{"type": "#text", "text": "Charles Babbage, Analytical Engines Ltd."}]},
            {"type": "p", "className": "mt-1 text-xs text-slate-500", "children": [{"type": "#text", "text": "Director"}]}]},
          {"type": "div", "className": "flex h-24 w-24 rotate-12 items-center justify-center rounded-full border-4 border-amber-700 opacity-80", "children": [
            {"type": "span", "className": "text-xs leading-none font-bold uppercase text-amber-800", "children": [{"type": "#text", "text": "Seal"}]}]},
          {"type": "div", "className": "w-48 text-right", "children": [
            {"type": "p", "className": "border-b border-slate-400 pb-1 text-base text-slate-900",
             "children": [{"type": "#text", "text": "15 December 2026"}]},
            {"type": "p", "className": "mt-1 text-xs text-slate-500", "children": [{"type": "#text", "text": "Date"}]}]}]}]}]},
    {"type": "div", "className": "absolute top-14 right-14 rounded-sm bg-amber-800 px-2 py-0.5 text-[10px] font-bold text-amber-50",
     "children": [{"type": "#text", "text": "No. 0042"}]}]}"##;

#[test]
fn goldens() {
    let mut suite = GoldenSuite::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden"));
    suite.failure_dir(concat!(env!("CARGO_TARGET_TMPDIR"), "/golden-failures"));
    suite
        .register(GoldenCase::new("social-card", |_| {
            render(SOCIAL_CARD, 1200.0, 630.0)
        }))
        .register(GoldenCase::new("badge", |_| render(BADGE, 400.0, 340.0)))
        .register(GoldenCase::new("certificate", |_| {
            render(CERTIFICATE, 1056.0, 816.0)
        }));
    suite.run_or_panic();
}
