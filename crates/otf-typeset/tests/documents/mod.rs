//! The documents the golden tests render, shared by `golden.rs` and
//! `pdf.rs`.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use otf_typeset::{Base, ColorScheme, Resources};

pub const FONT: &[u8] = include_bytes!("../fonts/Cantarell-VF.otf");

pub fn resources() -> Resources {
    let mut r = Resources::new();
    r.add_font(FONT).unwrap();
    // Every family a template asks for falls back to the one test font.
    r.fonts.set_generic("sans-serif", &["Cantarell"]);
    r.add_image("avatar.png", avatar());
    r
}

/// A 96 × 64 test picture: a diagonal ramp with a disc, wider than tall so
/// `object-cover` has to crop it.
pub fn avatar() -> Vec<u8> {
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

pub const SOCIAL_CARD: &str = r##"{"type": "div",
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

pub const BADGE: &str = r##"{"type": "div", "className": "flex h-full w-full items-center justify-center bg-slate-100 p-6",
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

pub const CERTIFICATE: &str = r##"{"type": "div", "className": "relative h-full w-full bg-amber-50 p-10",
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

pub const LUCIDE: &str = include_str!("../fixtures/lucide.json");

/// A Lucide icon's `svg` node, with classes added.
pub fn icon(name: &str, class: &str) -> String {
    let key = format!("    \"{name}\": ");
    let line = LUCIDE
        .lines()
        .find_map(|l| l.strip_prefix(&key))
        .unwrap_or_else(|| panic!("no icon {name}"));
    let svg = line.trim_end_matches(',');
    format!(r#"{{"className": "{class}", {}"#, &svg[1..])
}

/// An element: tag, classes, children.
pub fn el(tag: &str, class: &str, children: &[String]) -> String {
    format!(
        r#"{{"type": "{tag}", "className": "{class}", "children": [{}]}}"#,
        children.join(",")
    )
}

/// An element holding text.
pub fn txt(tag: &str, class: &str, text: &str) -> String {
    el(
        tag,
        class,
        &[format!(r##"{{"type": "#text", "text": "{text}"}}"##)],
    )
}

/// A one-page invoice: header, addresses, a line-item table with a header
/// and footer, totals and notes.
pub fn invoice() -> String {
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
pub fn report() -> String {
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
pub fn icon_sheet() -> String {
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
/// Radial gradients: Tailwind's `bg-radial` with each kind of shape, size,
/// centre and blending space, and a `style` object with stops past the end.
/// Every stop is opaque: translucent fills composite in linear light here
/// and in sRGB in browsers (docs/PLAN.md §8), which `tsr svg:check` would
/// measure instead of the gradients.
pub const RADIAL_GRADIENTS: &str = r##"{"type": "div", "className": "grid h-full w-full grid-cols-3 gap-4 bg-slate-950 p-6",
  "children": [
    {"type": "div", "className": "flex items-end rounded-xl bg-radial from-sky-400 to-indigo-900 p-3",
     "children": [{"type": "p", "className": "text-xs font-semibold text-white", "children": [{"type": "#text", "text": "bg-radial"}]}]},
    {"type": "div", "className": "flex items-end rounded-xl bg-radial/srgb from-sky-400 to-indigo-900 p-3",
     "children": [{"type": "p", "className": "text-xs font-semibold text-white", "children": [{"type": "#text", "text": "bg-radial/srgb"}]}]},
    {"type": "div", "className": "flex items-end rounded-xl bg-radial-[circle_at_top_left] from-amber-300 via-rose-500 to-violet-900 p-3",
     "children": [{"type": "p", "className": "text-xs font-semibold text-white", "children": [{"type": "#text", "text": "circle at top left"}]}]},
    {"type": "div", "className": "flex items-end rounded-xl bg-radial-[closest-side] from-emerald-200 from-20% to-emerald-800 to-90% p-3",
     "children": [{"type": "p", "className": "text-xs font-semibold text-white", "children": [{"type": "#text", "text": "closest-side, 20% to 90%"}]}]},
    {"type": "div", "className": "flex items-end rounded-xl bg-radial-[ellipse_at_bottom] from-slate-300 to-slate-700 p-3",
     "children": [{"type": "p", "className": "text-xs font-semibold text-white", "children": [{"type": "#text", "text": "ellipse at bottom"}]}]},
    {"type": "div", "className": "flex items-end rounded-xl bg-slate-800 p-3",
     "style": {"backgroundImage": "radial-gradient(circle 40px at right 25% top 30%, #fde047, #f97316 60%, #1e293b 200%)"},
     "children": [{"type": "p", "className": "text-xs font-semibold text-white", "children": [{"type": "#text", "text": "40px circle, stop at 200%"}]}]}]}"##;

/// An article in the semantic tags, with the HTML defaults they take after
/// preflight: `mark`, `address`, `br`, and a check mark the test font lacks,
/// which the bundled Noto symbols draw.
pub const ARTICLE: &str = r##"{"type": "div", "className": "h-full w-full bg-white p-8 text-slate-800",
  "children": [
    {"type": "header", "className": "flex items-baseline justify-between border-b border-slate-200 pb-3", "children": [
      {"type": "h1", "className": "text-2xl font-bold text-slate-900", "children": [{"type": "#text", "text": "Field notes"}]},
      {"type": "nav", "className": "flex gap-4 text-sm text-sky-700", "children": [
        {"type": "a", "href": "#notes", "children": [{"type": "#text", "text": "Notes"}]},
        {"type": "a", "href": "mailto:editor@example.org?subject=Notes", "children": [{"type": "#text", "text": "Write to us"}]},
        {"type": "a", "href": "tel:+1-555-0100", "children": [{"type": "#text", "text": "Call"}]}]}]},
    {"type": "main", "className": "flex gap-6 pt-4", "children": [
      {"type": "article", "id": "notes", "className": "flex-1 space-y-3", "children": [
        {"type": "section", "className": "space-y-2", "children": [
          {"type": "h2", "className": "text-lg font-semibold", "children": [{"type": "#text", "text": "What changed"}]},
          {"type": "p", "className": "text-sm leading-6", "children": [
            {"type": "#text", "text": "Typeset now knows "},
            {"type": "strong", "children": [{"type": "#text", "text": "semantic tags"}]},
            {"type": "#text", "text": ", sets "},
            {"type": "em", "children": [{"type": "#text", "text": "emphasis"}]},
            {"type": "#text", "text": " and "},
            {"type": "mark", "children": [{"type": "#text", "text": "highlights"}]},
            {"type": "#text", "text": ", and keeps "},
            {"type": "u", "children": [{"type": "#text", "text": "underlines"}]},
            {"type": "#text", "text": " apart from "},
            {"type": "s", "children": [{"type": "#text", "text": "struck text"}]},
            {"type": "#text", "text": ". "},
            {"type": "small", "children": [{"type": "#text", "text": "Small print stays small."}]},
            {"type": "br"},
            {"type": "#text", "text": "Run "},
            {"type": "code", "className": "rounded bg-slate-100 px-1", "children": [{"type": "#text", "text": "tsr ci"}]},
            {"type": "#text", "text": " before a commit ✓"}]}]},
        {"type": "blockquote", "className": "border-l-4 border-sky-300 pl-3 text-sm italic text-slate-600", "children": [
          {"type": "p", "children": [{"type": "#text", "text": "Defaults come from the HTML spec, then Tailwind's preflight."}]}]},
        {"type": "pre", "className": "rounded bg-slate-900 p-3 text-xs text-slate-100", "children": [
          {"type": "#text", "text": "<mark>yellow</mark>\n  <address>italic</address>"}]},
        {"type": "hr", "className": "border-slate-200"},
        {"type": "address", "className": "text-sm text-slate-500", "children": [
          {"type": "#text", "text": "Open Tech Foundation"}, {"type": "br"}, {"type": "#text", "text": "editor@example.org"}]}]},
      {"type": "aside", "className": "w-40 space-y-2", "children": [
        {"type": "figure", "className": "rounded-lg border border-slate-200 p-2", "children": [
          {"type": "img", "src": "avatar.png", "className": "h-20 w-full rounded object-cover"},
          {"type": "figcaption", "className": "pt-1 text-xs text-slate-500", "children": [{"type": "#text", "text": "Figure 1: the test picture"}]}]}]}]},
    {"type": "footer", "className": "mt-4 border-t border-slate-200 pt-2 text-xs text-slate-400", "children": [
      {"type": "#text", "text": "Set by Typeset"}]}]}"##;

/// A landscape A3 planning board: four month columns across the long side.
pub fn landscape_board() -> String {
    String::from(
        r##"{"type": "div", "className": "flex h-full w-full flex-col gap-8 bg-slate-100 p-12", "children": [
  {"type": "header", "className": "flex items-baseline justify-between", "children": [
    {"type": "h1", "className": "text-5xl font-bold text-slate-900", "children": [{"type": "#text", "text": "Typeset roadmap"}]},
    {"type": "p", "className": "text-xl text-slate-500", "children": [{"type": "#text", "text": "A3 landscape · 420 × 297 mm"}]}]},
  {"type": "main", "className": "grid flex-1 grid-cols-4 gap-8", "children": [
    {"type": "section", "className": "flex flex-col gap-4 rounded-xl bg-sky-50 p-5", "children": [{"type": "h2", "className": "text-2xl font-bold text-sky-800", "children": [{"type": "#text", "text": "January"}]}, {"type": "div", "className": "rounded-lg border border-sky-200 bg-white p-4", "children": [{"type": "p", "className": "text-lg font-semibold text-slate-800", "children": [{"type": "#text", "text": "Tree crate"}]}, {"type": "p", "className": "pt-1 text-sm text-slate-500", "children": [{"type": "#text", "text": "Owner: Typeset team"}]}]}, {"type": "div", "className": "rounded-lg border border-sky-200 bg-white p-4", "children": [{"type": "p", "className": "text-lg font-semibold text-slate-800", "children": [{"type": "#text", "text": "JSON reader"}]}, {"type": "p", "className": "pt-1 text-sm text-slate-500", "children": [{"type": "#text", "text": "Owner: Typeset team"}]}]}, {"type": "div", "className": "rounded-lg border border-sky-200 bg-white p-4", "children": [{"type": "p", "className": "text-lg font-semibold text-slate-800", "children": [{"type": "#text", "text": "Limits"}]}, {"type": "p", "className": "pt-1 text-sm text-slate-500", "children": [{"type": "#text", "text": "Owner: Typeset team"}]}]}]},
    {"type": "section", "className": "flex flex-col gap-4 rounded-xl bg-emerald-50 p-5", "children": [{"type": "h2", "className": "text-2xl font-bold text-emerald-800", "children": [{"type": "#text", "text": "February"}]}, {"type": "div", "className": "rounded-lg border border-emerald-200 bg-white p-4", "children": [{"type": "p", "className": "text-lg font-semibold text-slate-800", "children": [{"type": "#text", "text": "Tailwind table"}]}, {"type": "p", "className": "pt-1 text-sm text-slate-500", "children": [{"type": "#text", "text": "Owner: Typeset team"}]}]}, {"type": "div", "className": "rounded-lg border border-emerald-200 bg-white p-4", "children": [{"type": "p", "className": "text-lg font-semibold text-slate-800", "children": [{"type": "#text", "text": "Cascade"}]}, {"type": "p", "className": "pt-1 text-sm text-slate-500", "children": [{"type": "#text", "text": "Owner: Typeset team"}]}]}, {"type": "div", "className": "rounded-lg border border-emerald-200 bg-white p-4", "children": [{"type": "p", "className": "text-lg font-semibold text-slate-800", "children": [{"type": "#text", "text": "Theme overrides"}]}, {"type": "p", "className": "pt-1 text-sm text-slate-500", "children": [{"type": "#text", "text": "Owner: Typeset team"}]}]}]},
    {"type": "section", "className": "flex flex-col gap-4 rounded-xl bg-amber-50 p-5", "children": [{"type": "h2", "className": "text-2xl font-bold text-amber-800", "children": [{"type": "#text", "text": "March"}]}, {"type": "div", "className": "rounded-lg border border-amber-200 bg-white p-4", "children": [{"type": "p", "className": "text-lg font-semibold text-slate-800", "children": [{"type": "#text", "text": "Block and inline"}]}, {"type": "p", "className": "pt-1 text-sm text-slate-500", "children": [{"type": "#text", "text": "Owner: Typeset team"}]}]}, {"type": "div", "className": "rounded-lg border border-amber-200 bg-white p-4", "children": [{"type": "p", "className": "text-lg font-semibold text-slate-800", "children": [{"type": "#text", "text": "Flex and grid"}]}, {"type": "p", "className": "pt-1 text-sm text-slate-500", "children": [{"type": "#text", "text": "Owner: Typeset team"}]}]}, {"type": "div", "className": "rounded-lg border border-amber-200 bg-white p-4", "children": [{"type": "p", "className": "text-lg font-semibold text-slate-800", "children": [{"type": "#text", "text": "Tables"}]}, {"type": "p", "className": "pt-1 text-sm text-slate-500", "children": [{"type": "#text", "text": "Owner: Typeset team"}]}]}]},
    {"type": "section", "className": "flex flex-col gap-4 rounded-xl bg-rose-50 p-5", "children": [{"type": "h2", "className": "text-2xl font-bold text-rose-800", "children": [{"type": "#text", "text": "April"}]}, {"type": "div", "className": "rounded-lg border border-rose-200 bg-white p-4", "children": [{"type": "p", "className": "text-lg font-semibold text-slate-800", "children": [{"type": "#text", "text": "Pagination"}]}, {"type": "p", "className": "pt-1 text-sm text-slate-500", "children": [{"type": "#text", "text": "Owner: Typeset team"}]}]}, {"type": "div", "className": "rounded-lg border border-rose-200 bg-white p-4", "children": [{"type": "p", "className": "text-lg font-semibold text-slate-800", "children": [{"type": "#text", "text": "PDF output"}]}, {"type": "p", "className": "pt-1 text-sm text-slate-500", "children": [{"type": "#text", "text": "Owner: Typeset team"}]}]}, {"type": "div", "className": "rounded-lg border border-rose-200 bg-white p-4", "children": [{"type": "p", "className": "text-lg font-semibold text-slate-800", "children": [{"type": "#text", "text": "Links and bookmarks"}]}, {"type": "p", "className": "pt-1 text-sm text-slate-500", "children": [{"type": "#text", "text": "Owner: Typeset team"}]}]}]}]}]}"##,
    )
}

/// Style objects only, over [`Base::Browser`]: headings, lists, a table,
/// links and the inline tags as a browser shows them with no CSS.
pub const BROWSER_DEFAULTS: &str = r##"{"type": "div", "style": {"padding": "0 24px"}, "children": [
  {"type": "h1", "children": [{"type": "#text", "text": "Release notes"}]},
  {"type": "p", "children": [
    {"type": "#text", "text": "Plain HTML looks like this: "},
    {"type": "strong", "children": [{"type": "#text", "text": "strong"}]}, {"type": "#text", "text": ", "},
    {"type": "em", "children": [{"type": "#text", "text": "emphasis"}]}, {"type": "#text", "text": ", "},
    {"type": "small", "children": [{"type": "#text", "text": "small print"}]}, {"type": "#text", "text": ", "},
    {"type": "mark", "children": [{"type": "#text", "text": "marked"}]}, {"type": "#text", "text": ", H"},
    {"type": "sub", "children": [{"type": "#text", "text": "2"}]}, {"type": "#text", "text": "O, x"},
    {"type": "sup", "children": [{"type": "#text", "text": "2"}]}, {"type": "#text", "text": ", and "},
    {"type": "a", "href": "https://opentechf.org/", "children": [{"type": "#text", "text": "a link to follow"}]},
    {"type": "#text", "text": ". It wraps onto a second line at the width of the page."}]},
  {"type": "h2", "children": [{"type": "#text", "text": "Lists"}]},
  {"type": "ul", "children": [
    {"type": "li", "children": [{"type": "#text", "text": "A disc"}]},
    {"type": "li", "children": [{"type": "#text", "text": "Another, with a list inside"},
      {"type": "ul", "children": [
        {"type": "li", "children": [{"type": "#text", "text": "A circle"},
          {"type": "ul", "children": [{"type": "li", "children": [{"type": "#text", "text": "A square"}]}]}]}]}]}]},
  {"type": "ol", "children": [
    {"type": "li", "children": [{"type": "#text", "text": "First"}]},
    {"type": "li", "children": [{"type": "#text", "text": "Second"},
      {"type": "ol", "style": {"listStyleType": "lower-roman"}, "children": [
        {"type": "li", "children": [{"type": "#text", "text": "Roman"}]},
        {"type": "li", "children": [{"type": "#text", "text": "numerals"}]}]}]},
    {"type": "li", "children": [{"type": "#text", "text": "Third"}]}]},
  {"type": "h3", "children": [{"type": "#text", "text": "A table"}]},
  {"type": "table", "style": {"border": "1px solid black"}, "children": [
    {"type": "thead", "children": [{"type": "tr", "children": [
      {"type": "th", "style": {"border": "1px solid gray"}, "children": [{"type": "#text", "text": "Format"}]},
      {"type": "th", "style": {"border": "1px solid gray", "width": 120}, "children": [{"type": "#text", "text": "Pages"}]}]}]},
    {"type": "tbody", "children": [
      {"type": "tr", "children": [
        {"type": "td", "style": {"border": "1px solid gray"}, "children": [{"type": "#text", "text": "PDF"}]},
        {"type": "td", "style": {"border": "1px solid gray"}, "children": [{"type": "#text", "text": "many"}]}]},
      {"type": "tr", "children": [
        {"type": "td", "style": {"border": "1px solid gray"}, "children": [{"type": "#text", "text": "Image"}]},
        {"type": "td", "style": {"border": "1px solid gray"}, "children": [{"type": "#text", "text": "one"}]}]}]}]},
  {"type": "blockquote", "children": [{"type": "#text", "text": "A quotation, set in from both sides."}]},
  {"type": "hr"},
  {"type": "div", "style": {"width": 200, "padding": 10, "borderStyle": "solid", "backgroundColor": "#eef2ff"},
   "children": [{"type": "#text", "text": "200 px of content, 226 px across"}]}]}"##;

/// One card for both colour schemes: `dark:` classes over light ones, also
/// inside `md:` (the page is narrower, so its red never shows) and `print:`.
pub const SCHEME_CARD: &str = r##"{"type": "div",
  "className": "flex h-full w-full items-center justify-center bg-slate-100 p-8 dark:bg-slate-950 md:dark:bg-red-500",
  "children": [{"type": "div",
    "className": "w-full rounded-xl border border-slate-300 bg-white p-6 dark:border-slate-700 dark:bg-slate-900",
    "children": [
      {"type": "h1", "className": "text-2xl font-bold text-slate-900 dark:text-white",
       "children": [{"type": "#text", "text": "Light or dark"}]},
      {"type": "p", "className": "mt-2 text-slate-600 dark:text-slate-300",
       "children": [{"type": "#text", "text": "One template, one option: the colours follow the scheme."}]},
      {"type": "div", "className": "mt-4 flex gap-2", "children": [
        {"type": "span", "className": "rounded-full bg-indigo-600 px-3 py-1 text-sm text-white print:dark:bg-amber-300 dark:text-slate-950",
         "children": [{"type": "#text", "text": "Action"}]},
        {"type": "span", "className": "py-1 text-sm text-slate-500 dark:hidden",
         "children": [{"type": "#text", "text": "Only in light"}]},
        {"type": "span", "className": "hidden py-1 text-sm text-slate-400 dark:block",
         "children": [{"type": "#text", "text": "Only in dark"}]}]}]}]}"##;

/// The base styles and colour scheme a document renders with.
pub type Look = (Base, ColorScheme);

const TAILWIND: Look = (Base::Tailwind, ColorScheme::Light);

/// The golden documents: name, tree, page size, and base styles with the
/// colour scheme.
pub fn cases() -> Vec<(&'static str, String, f32, f32, Look)> {
    vec![
        (
            "social-card",
            SOCIAL_CARD.to_owned(),
            1200.0,
            630.0,
            TAILWIND,
        ),
        ("badge", BADGE.to_owned(), 400.0, 340.0, TAILWIND),
        (
            "certificate",
            CERTIFICATE.to_owned(),
            1056.0,
            816.0,
            TAILWIND,
        ),
        ("invoice", invoice(), 816.0, 1056.0, TAILWIND),
        ("report", report(), 816.0, 1056.0, TAILWIND),
        ("icons", icon_sheet(), 640.0, 476.0, TAILWIND),
        (
            "radial-gradients",
            RADIAL_GRADIENTS.to_owned(),
            640.0,
            360.0,
            TAILWIND,
        ),
        ("article", ARTICLE.to_owned(), 640.0, 520.0, TAILWIND),
        (
            "browser-defaults",
            BROWSER_DEFAULTS.to_owned(),
            560.0,
            960.0,
            (Base::Browser, ColorScheme::Light),
        ),
        (
            "scheme-card-light",
            SCHEME_CARD.to_owned(),
            480.0,
            240.0,
            TAILWIND,
        ),
        (
            "scheme-card-dark",
            SCHEME_CARD.to_owned(),
            480.0,
            240.0,
            (Base::Tailwind, ColorScheme::Dark),
        ),
    ]
}
