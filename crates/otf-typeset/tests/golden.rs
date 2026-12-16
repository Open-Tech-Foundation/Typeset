//! Golden images: whole documents rendered and compared byte for byte with
//! the references in `tests/golden/`. `OTF_BLESS=1 cargo test` writes them
//! anew; look at every changed image before committing it.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_2d_engine_testing::golden::{GoldenCase, GoldenSuite};
use otf_2d_engine_testing::image::Image as Golden;
use otf_typeset::{
    ImageFormat, ImageOptions, Resources, SvgOptions, Tree, render_image, render_svg,
};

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

const LUCIDE: &str = include_str!("fixtures/lucide.json");

/// A Lucide icon's `svg` node, with classes added.
fn icon(name: &str, class: &str) -> String {
    let key = format!("    \"{name}\": ");
    let line = LUCIDE
        .lines()
        .find_map(|l| l.strip_prefix(&key))
        .unwrap_or_else(|| panic!("no icon {name}"));
    let svg = line.trim_end_matches(',');
    format!(r#"{{"className": "{class}", {}"#, &svg[1..])
}

/// An element: tag, classes, children.
fn el(tag: &str, class: &str, children: &[String]) -> String {
    format!(
        r#"{{"type": "{tag}", "className": "{class}", "children": [{}]}}"#,
        children.join(",")
    )
}

/// An element holding text.
fn txt(tag: &str, class: &str, text: &str) -> String {
    el(
        tag,
        class,
        &[format!(r##"{{"type": "#text", "text": "{text}"}}"##)],
    )
}

/// A one-page invoice: header, addresses, a line-item table with a header
/// and footer, totals and notes.
fn invoice() -> String {
    let items = [
        (
            "Typesetting engine licence",
            "Annual, 5 seats",
            "1",
            "1,200.00",
            "1,200.00",
        ),
        (
            "Font subsetting",
            "Per document family",
            "12",
            "15.00",
            "180.00",
        ),
        (
            "Template design",
            "Invoice and report layouts",
            "8",
            "95.00",
            "760.00",
        ),
        (
            "Priority support",
            "Response within one business day",
            "1",
            "450.00",
            "450.00",
        ),
        (
            "Training workshop",
            "Half day, remote",
            "2",
            "320.00",
            "640.00",
        ),
    ];
    let rows: Vec<String> = items
        .iter()
        .map(|(name, note, qty, rate, amount)| {
            el(
                "tr",
                "border-b border-slate-200",
                &[
                    el(
                        "td",
                        "py-3 pr-4",
                        &[
                            txt("p", "font-semibold text-slate-900", name),
                            txt("p", "text-xs text-slate-500", note),
                        ],
                    ),
                    txt("td", "py-3 px-4 text-center", qty),
                    txt("td", "py-3 px-4 text-right", rate),
                    txt(
                        "td",
                        "py-3 pl-4 text-right font-semibold text-slate-900",
                        amount,
                    ),
                ],
            )
        })
        .collect();
    let head = el(
        "thead",
        "",
        &[el(
            "tr",
            "border-b-2 border-slate-900 text-xs uppercase tracking-wider text-slate-500",
            &[
                txt("th", "pb-2 pr-4 text-left", "Description"),
                txt("th", "w-16 pb-2 px-4", "Qty"),
                txt("th", "w-28 pb-2 px-4 text-right", "Rate"),
                txt("th", "w-28 pb-2 pl-4 text-right", "Amount"),
            ],
        )],
    );
    let total = |label: &str, value: &str, class: &str| {
        el(
            "tr",
            class,
            &[
                format!(
                    r##"{{"type": "td", "colSpan": 3, "className": "py-1 pr-4 text-right", "children": [{{"type": "#text", "text": "{label}"}}]}}"##
                ),
                txt("td", "py-1 pl-4 text-right", value),
            ],
        )
    };
    let foot = el(
        "tfoot",
        "",
        &[
            total("Subtotal", "3,230.00", "text-slate-600"),
            total("Tax (8%)", "258.40", "text-slate-600"),
            total(
                "Total due",
                "$3,488.40",
                "border-t-2 border-slate-900 text-lg font-bold text-slate-900",
            ),
        ],
    );
    let address = |title: &str, lines: &[&str]| {
        let mut children = vec![txt(
            "p",
            "mb-1 text-xs font-bold uppercase tracking-wider text-indigo-600",
            title,
        )];
        children.extend(lines.iter().map(|l| txt("p", "", l)));
        el("div", "", &children)
    };
    el(
        "div",
        "flex h-full w-full flex-col bg-white p-14 text-sm text-slate-700",
        &[
            el(
                "div",
                "flex items-start justify-between",
                &[
                    el(
                        "div",
                        "flex items-center gap-3",
                        &[
                            el(
                                "div",
                                "rounded-lg bg-indigo-600 p-2 text-white",
                                &[icon("file-text", "h-7 w-7")],
                            ),
                            el(
                                "div",
                                "",
                                &[
                                    txt("p", "text-xl font-bold text-slate-900", "Northwind Press"),
                                    txt("p", "text-xs text-slate-500", "Type and layout studio"),
                                ],
                            ),
                        ],
                    ),
                    el(
                        "div",
                        "text-right",
                        &[
                            txt(
                                "h1",
                                "text-3xl font-bold tracking-tight text-slate-900",
                                "INVOICE",
                            ),
                            txt("p", "text-slate-500", "No. 2026-0417"),
                        ],
                    ),
                ],
            ),
            el(
                "div",
                "mt-10 grid grid-cols-3 gap-8",
                &[
                    address(
                        "Billed to",
                        &[
                            "Acme Publishing Ltd",
                            "42 Harbour Street",
                            "Portsmouth PO1 2AB",
                        ],
                    ),
                    address(
                        "From",
                        &["Northwind Press", "7 Mill Lane", "Bristol BS1 4XE"],
                    ),
                    address(
                        "Details",
                        &["Issued 16 Dec 2026", "Due 15 Jan 2027", "Terms: net 30"],
                    ),
                ],
            ),
            el(
                "table",
                "mt-10 w-full",
                &[head, el("tbody", "", &rows), foot],
            ),
            el(
                "div",
                "mt-auto flex items-center gap-3 rounded-lg border border-indigo-100 bg-indigo-50 p-4 text-indigo-900",
                &[
                    icon("info", "h-5 w-5 shrink-0 text-indigo-600"),
                    txt(
                        "p",
                        "text-xs leading-5",
                        "Pay by bank transfer to account 12-34-56 78901234, quoting the invoice number. Thank you for your business.",
                    ),
                ],
            ),
        ],
    )
}

/// A one-page report: stat cards on a grid, a bar chart and a bordered,
/// striped table.
fn report() -> String {
    let card = |icon_name: &str, label: &str, value: &str, change: &str, up: bool| {
        let (arrow, tone) = if up {
            ("trending-up", "text-emerald-600")
        } else {
            ("trending-down", "text-rose-600")
        };
        el(
            "div",
            "rounded-xl border border-slate-200 bg-white p-4",
            &[
                el(
                    "div",
                    "flex items-center justify-between text-slate-500",
                    &[
                        txt("p", "text-xs font-semibold uppercase tracking-wide", label),
                        icon(icon_name, "h-4 w-4"),
                    ],
                ),
                txt("p", "mt-2 text-2xl font-bold text-slate-900", value),
                el(
                    "div",
                    &format!("mt-1 flex items-center gap-1 text-xs {tone}"),
                    &[icon(arrow, "h-3 w-3"), txt("span", "", change)],
                ),
            ],
        )
    };
    let bars: Vec<String> = [40, 55, 48, 70, 62, 85, 78, 92, 66, 74, 88, 96]
        .iter()
        .zip(["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"])
        .map(|(h, m)| {
            el(
                "div",
                "flex flex-1 flex-col items-center justify-end gap-1",
                &[
                    el(
                        "div",
                        &format!("w-full rounded-t bg-indigo-500 h-[{}px]", h * 13 / 10),
                        &[],
                    ),
                    txt("span", "text-[10px] text-slate-500", m),
                ],
            )
        })
        .collect();
    let regions = [
        ("North", "1,284", "312", "24.3%", "+4.1%"),
        ("South", "986", "251", "25.5%", "+2.7%"),
        ("East", "1,452", "298", "20.5%", "−1.2%"),
        ("West", "1,103", "287", "26.0%", "+6.8%"),
        ("Online", "2,371", "604", "25.5%", "+11.3%"),
    ];
    let cell = "border border-slate-300 px-3 py-2";
    let rows: Vec<String> = regions
        .iter()
        .enumerate()
        .map(|(i, (region, orders, returns, share, growth))| {
            let stripe = if i % 2 == 1 { "bg-slate-50" } else { "" };
            el(
                "tr",
                stripe,
                &[
                    txt("td", &format!("{cell} font-medium text-slate-900"), region),
                    txt("td", &format!("{cell} text-right"), orders),
                    txt("td", &format!("{cell} text-right"), returns),
                    txt("td", &format!("{cell} text-right"), share),
                    txt("td", &format!("{cell} text-right"), growth),
                ],
            )
        })
        .collect();
    let th = |text: &str, align: &str| {
        txt(
            "th",
            &format!("{cell} bg-slate-100 {align} text-xs uppercase text-slate-600"),
            text,
        )
    };
    let table = el(
        "table",
        "w-full table-fixed text-sm",
        &[
            el(
                "thead",
                "",
                &[el(
                    "tr",
                    "",
                    &[
                        th("Region", "text-left w-1/4"),
                        th("Orders", "text-right"),
                        th("Returns", "text-right"),
                        th("Share", "text-right"),
                        th("Growth", "text-right"),
                    ],
                )],
            ),
            el("tbody", "", &rows),
        ],
    );
    el(
        "div",
        "flex h-full w-full flex-col gap-6 bg-slate-50 p-12 text-slate-700",
        &[
            el(
                "div",
                "flex items-end justify-between border-b border-slate-200 pb-4",
                &[
                    el(
                        "div",
                        "",
                        &[
                            txt(
                                "p",
                                "text-xs font-bold uppercase tracking-widest text-indigo-600",
                                "Quarterly report",
                            ),
                            txt(
                                "h1",
                                "text-3xl font-bold text-slate-900",
                                "Sales overview, 2026",
                            ),
                        ],
                    ),
                    el(
                        "div",
                        "flex items-center gap-2 text-sm text-slate-500",
                        &[
                            icon("calendar", "h-4 w-4"),
                            txt("span", "", "Jan – Dec 2026"),
                        ],
                    ),
                ],
            ),
            el(
                "div",
                "grid grid-cols-4 gap-4",
                &[
                    card("shopping-cart", "Orders", "7,196", "+5.4% on 2025", true),
                    card("undo-2", "Returns", "1,752", "+1.9% on 2025", false),
                    card("users", "Customers", "3,408", "+8.2% on 2025", true),
                    card("wallet", "Revenue", "$1.28M", "+12.6% on 2025", true),
                ],
            ),
            el(
                "div",
                "rounded-xl border border-slate-200 bg-white p-5",
                &[
                    el(
                        "div",
                        "mb-3 flex items-center gap-2",
                        &[
                            icon("chart-column", "h-4 w-4 text-indigo-600"),
                            txt("h2", "font-semibold text-slate-900", "Orders by month"),
                        ],
                    ),
                    el("div", "flex h-[150px] items-end gap-2", &bars),
                ],
            ),
            el(
                "div",
                "rounded-xl border border-slate-200 bg-white p-5",
                &[
                    txt("h2", "mb-3 font-semibold text-slate-900", "By region"),
                    table,
                ],
            ),
            txt(
                "p",
                "mt-auto text-center text-xs text-slate-400",
                "Figures are illustrative. Generated with Typeset.",
            ),
        ],
    )
}

/// A sheet of Lucide icons on a grid, in three colours and two weights.
fn icon_sheet() -> String {
    let names = [
        "house",
        "search",
        "settings",
        "user",
        "mail",
        "phone",
        "calendar",
        "clock",
        "heart",
        "star",
        "bookmark",
        "bell",
        "camera",
        "image",
        "file-text",
        "folder",
        "download",
        "upload",
        "share-2",
        "link",
        "lock",
        "key-round",
        "shield-check",
        "trash",
        "pencil",
        "copy",
        "check",
        "x",
        "plus",
        "minus",
        "arrow-right",
        "refresh-cw",
        "map-pin",
        "globe",
        "cloud",
        "sun",
        "moon",
        "zap",
        "flame",
        "leaf",
        "shopping-cart",
        "credit-card",
        "wallet",
        "gift",
        "truck",
        "package",
        "chart-pie",
        "activity",
    ];
    let tones = ["text-slate-800", "text-indigo-600", "text-rose-600"];
    let cells: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let tone = tones[i / 8 % 3];
            let weight = if i / 8 >= 3 { "stroke-1" } else { "" };
            el(
                "div",
                &format!("flex flex-col items-center gap-1 rounded-lg bg-white p-2 {tone}"),
                &[
                    icon(name, &format!("h-8 w-8 {weight}")),
                    txt("span", "text-[9px] text-slate-500", name),
                ],
            )
        })
        .collect();
    el(
        "div",
        "h-full w-full bg-slate-100 p-4",
        &[el("div", "grid grid-cols-8 gap-2", &cells)],
    )
}

/// Every golden document: its name, JSON and page size.
fn cases() -> Vec<(&'static str, String, f32, f32)> {
    vec![
        ("social-card", SOCIAL_CARD.to_owned(), 1200.0, 630.0),
        ("badge", BADGE.to_owned(), 400.0, 340.0),
        ("certificate", CERTIFICATE.to_owned(), 1056.0, 816.0),
        ("invoice", invoice(), 816.0, 1056.0),
        ("report", report(), 816.0, 1056.0),
        ("icons", icon_sheet(), 640.0, 476.0),
    ]
}

#[test]
fn goldens() {
    let mut suite = GoldenSuite::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden"));
    suite.failure_dir(concat!(env!("CARGO_TARGET_TMPDIR"), "/golden-failures"));
    // Each case renders by its place in `cases()`: the suite takes plain
    // functions, not closures that capture.
    fn case<const I: usize>(_: bool) -> Result<Golden, String> {
        let (_, json, width, height) = cases().swap_remove(I);
        render(&json, width, height)
    }
    let runs: [fn(bool) -> Result<Golden, String>; 6] = [
        case::<0>, case::<1>, case::<2>, case::<3>, case::<4>, case::<5>,
    ];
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
    for (name, json, width, height) in cases() {
        let tree = Tree::from_json(json.as_bytes()).unwrap();
        let options = SvgOptions::new(width, height);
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

/// Chrome's rendering of each SVG golden against its PNG golden, when
/// `scripts/svg-check.sh` has made them (`OTF_SVG_RASTERS` names where).
/// Two renderers never agree pixel for pixel; this asks that they draw the
/// same thing: on average within 1.5 %, and at most 2.5 % of pixels off by
/// more than 48 levels in a channel (edges, anti-aliasing, image filters).
#[test]
fn svg_rasters_match_the_goldens() {
    let Some(dir) = std::env::var_os("OTF_SVG_RASTERS") else {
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
        let mean = sum as f64 / n as f64 / 255.0 * 100.0;
        let off = far as f64 / n as f64 * 100.0;
        println!("{name}: mean {mean:.2} %, {off:.2} % of pixels off by more than 48");
        if mean > 1.5 || off > 2.5 {
            failures.push(format!("{name}: mean {mean:.2} %, {off:.2} % off"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
