//! `render_pdf` and paginated `render_scenes` (docs/PLAN.md T5): a 40-page
//! statement as golden images of its pages, its text read back through
//! otf-pdf in order, links, bookmarks, metadata and the page limit.
//! `OTF_BLESS=1 cargo test` writes the goldens anew; look at every changed
//! image before committing it.
// Written with Tailwind classes; `style`-only trees are tested in every build.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod structure;

use std::sync::OnceLock;

use otf_2d_engine_cpu::{CpuRenderer, ImageView, PixelFormat, Pixmap, RenderParams};
use otf_2d_engine_geom::Affine;
use otf_2d_engine_testing::golden::{GoldenCase, GoldenSuite};
use otf_2d_engine_testing::image::Image as Golden;
use otf_pdf::{Document, Object, OpenOptions, TextExtractor};
use otf_typeset::{
    Base, Color, ErrorCode, ImageFormat, ImageOptions, Limit, PageOptions, PdfOptions, Rendered,
    Resources, Sides, Tree, render_image, render_pdf, render_scenes,
};
use otf_typeset::{PageSize, PdfProfile, SvgOptions, Unit, render_svg, validate};
use structure::{marked, outline};

const FONT: &[u8] = include_bytes!("fonts/Cantarell-VF.otf");

fn resources() -> Resources {
    let mut r = Resources::new();
    r.add_font(FONT).unwrap();
    r.fonts.set_generic("sans-serif", &["Cantarell"]);
    r
}

fn open(pdf: Vec<u8>) -> Document {
    Document::open(pdf, OpenOptions::default()).unwrap()
}

fn page_texts(doc: &Document) -> Vec<String> {
    let extractor = TextExtractor::new(doc);
    (0..doc.page_count().unwrap())
        .map(|i| extractor.page_text(i).unwrap())
        .collect()
}

// --- The statement ---------------------------------------------------------

const PAGES: usize = 40;
const MONTHS: [&str; 6] = ["January", "February", "March", "April", "May", "June"];
const ROWS_PER_MONTH: usize = 228;

const WHAT: [&str; 8] = [
    "Card payment, Corner Grocery",
    "Transfer from savings",
    "Transfer to savings",
    "Electricity, City Power",
    "Card payment, Book Shop",
    "Refund, Online Store",
    "Coffee, Harbour Cafe",
    "Interest earned",
];

/// Row `i`'s amount, in cents.
fn amount(i: usize) -> i64 {
    let i = i as i64;
    match i % 8 {
        0 => -(i * 7_919 % 6_000 + 350),
        1 => 30_000,
        2 => -20_000,
        3 => -(i * 3_571 % 4_000 + 1_500),
        4 => -(i * 1_013 % 3_000 + 700),
        5 => i * 2_311 % 2_500 + 500,
        6 => -(i % 5 * 50 + 350),
        _ => i % 40 + 5,
    }
}

const OPENING: i64 = 250_000;

fn text(text: &str) -> String {
    format!(r##"{{"type": "#text", "text": "{text}"}}"##)
}

fn el(tag: &str, class: &str, children: &[String]) -> String {
    format!(
        r#"{{"type": "{tag}", "className": "{class}", "children": [{}]}}"#,
        children.join(",")
    )
}

fn cell(tag: &str, class: &str, content: &str) -> String {
    el(tag, class, &[text(content)])
}

/// Money as `-1,234.56`, from cents.
fn money(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let c = cents.unsigned_abs();
    let units = (c / 100).to_string();
    let mut grouped = String::new();
    for (i, d) in units.chars().enumerate() {
        if i > 0 && (units.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(d);
    }
    format!("{sign}{grouped}.{:02}", c % 100)
}

/// The transaction reference of row `i` (from 0, through all months).
fn reference(i: usize) -> String {
    format!("TX-{:05}", i + 1)
}

fn statement() -> String {
    let header = el(
        "div",
        "fixed inset-x-0 top-0 flex h-14 items-center justify-between border-b border-slate-200 bg-slate-50 px-12 text-[11px] text-slate-600",
        &[
            cell("span", "font-bold text-slate-900", "Open Tech Bank"),
            cell("span", "", "Statement, January to June 2026"),
        ],
    );
    let footer = el(
        "div",
        "fixed inset-x-0 bottom-0 flex h-10 items-center justify-between px-12 text-[10px] text-slate-500",
        &[
            cell("span", "", "Account 0042 7781 0093"),
            el(
                "span",
                "",
                &[
                    text("Page "),
                    r#"{"type": "PageNumber"}"#.to_owned(),
                    text(" of "),
                    r#"{"type": "PageCount"}"#.to_owned(),
                ],
            ),
        ],
    );
    let card = |label: &str, value: &str| {
        el(
            "div",
            "rounded-lg border border-slate-200 p-3",
            &[
                cell(
                    "p",
                    "text-[10px] uppercase tracking-wide text-slate-500",
                    label,
                ),
                cell("p", "text-lg font-semibold text-slate-900", value),
            ],
        )
    };
    let rows = MONTHS.len() * ROWS_PER_MONTH;
    let money_in: i64 = (0..rows).map(amount).filter(|a| *a > 0).sum();
    let money_out: i64 = (0..rows).map(amount).filter(|a| *a < 0).sum();
    let intro = vec![
        cell(
            "h1",
            "text-2xl font-bold text-slate-900",
            "Account statement",
        ),
        format!(
            r##"{{"type": "p", "className": "mt-1 text-[11px] text-slate-600", "children": [{}, {{"type": "a", "href": "https://opentechf.org", "className": "text-indigo-700 underline", "children": [{}]}}, {}, {{"type": "a", "href": "#notes", "className": "text-indigo-700 underline", "children": [{}]}}, {}]}}"##,
            text("Questions? Visit "),
            text("opentechf.org"),
            text(", or read the "),
            text("notes"),
            text(" at the end.")
        ),
        el(
            "div",
            "my-4 grid grid-cols-4 gap-3",
            &[
                card("Opening balance", &money(OPENING)),
                card("Money in", &money(money_in)),
                card("Money out", &money(-money_out)),
                card("Closing balance", &money(OPENING + money_in + money_out)),
            ],
        ),
    ];
    let mut body = intro;
    let mut balance = OPENING;
    let mut i = 0;
    for (m, month) in MONTHS.iter().enumerate() {
        body.push(cell(
            "h2",
            "mt-4 mb-1 text-base font-semibold text-slate-900",
            &format!("{month} 2026"),
        ));
        let th = |label: &str, align: &str| cell("th", &format!("px-2 py-1 {align}"), label);
        let head = el(
            "tr",
            "bg-slate-100 text-slate-700",
            &[
                th("Date", "text-left"),
                th("Reference", "text-left"),
                th("Description", "text-left"),
                th("Amount", "text-right"),
                th("Balance", "text-right"),
            ],
        );
        let mut rows = Vec::new();
        for day in 0..ROWS_PER_MONTH {
            let amount = amount(i);
            balance += amount;
            let td = |c: &str, align: &str| {
                cell(
                    "td",
                    &format!("border-b border-slate-200 px-2 py-1 {align}"),
                    c,
                )
            };
            let shade = if i % 2 == 1 { "bg-slate-50" } else { "" };
            rows.push(el(
                "tr",
                shade,
                &[
                    td(
                        &format!("2026-{:02}-{:02}", m + 1, day / 8 + 1),
                        "text-left",
                    ),
                    td(&reference(i), "text-left"),
                    td(WHAT[i % 8], "text-left"),
                    td(&money(amount), "text-right"),
                    td(&money(balance), "text-right"),
                ],
            ));
            i += 1;
        }
        let foot = format!(
            r#"{{"type": "tr", "children": [{{"type": "td", "colSpan": 5, "className": "px-2 py-1 text-right italic text-slate-500", "children": [{}]}}]}}"#,
            text(&format!("{month} 2026, amounts in USD"))
        );
        body.push(el(
            "table",
            "w-full border-collapse text-[10px]",
            &[
                el("thead", "", &[head]),
                el("tbody", "", &rows),
                el("tfoot", "", &[foot]),
            ],
        ));
    }
    let note = |title: &str, words: &str| {
        el(
            "div",
            "rounded-lg border border-slate-200 p-3",
            &[
                cell("h3", "text-sm font-semibold text-slate-900", title),
                cell("p", "mt-1 text-[11px] text-slate-600", words),
            ],
        )
    };
    body.push(format!(
        r#"{{"type": "h2", "id": "notes", "className": "break-before-page mb-2 text-xl font-bold text-slate-900", "children": [{}]}}"#,
        text("Notes")
    ));
    body.push(el(
        "div",
        "flex flex-col gap-3",
        &[
            note("Fees", "This account has no monthly fee. Card payments abroad cost 1% of the amount, shown on the day they are taken."),
            note("Interest", "Interest is paid on the last day of each month on balances over 1,000.00, at the rate shown in your account terms."),
            note("Disputes", "If a payment is wrong, tell us within 60 days of this statement and we will look into it."),
        ],
    ));
    format!(
        r#"{{"type": "div", "lang": "en-US", "className": "text-slate-800", "children": [{header},{footer},{}]}}"#,
        body.join(",")
    )
}

fn statement_options() -> PdfOptions {
    PdfOptions::letter()
        .base(Base::Tailwind)
        .margins(Sides::new(80.0, 48.0, 64.0, 48.0))
        .title("Account statement")
        .author("Open Tech Bank")
        .subject("Statement, January to June 2026")
        .keywords(["statement", "Open Tech Bank", "2026"])
}

fn statement_pdf() -> &'static [u8] {
    static PDF: OnceLock<Vec<u8>> = OnceLock::new();
    PDF.get_or_init(|| {
        let tree = Tree::from_json(statement().as_bytes()).unwrap();
        render_pdf(&tree, &resources(), &statement_options()).unwrap()
    })
}

/// Renders a page scene at `scale`, on white.
fn raster(page: &Rendered, scale: f32) -> (u32, u32, Vec<u8>) {
    let (w, h) = (
        (page.width * scale).ceil() as u32,
        (page.height * scale).ceil() as u32,
    );
    let fonts: Vec<_> = page.fonts.iter().map(|f| f.font.clone()).collect();
    let views: Vec<ImageView<'_>> = page
        .images
        .iter()
        .map(|i| ImageView::new(&i.pixels, i.width, i.height, PixelFormat::Rgba8Premul))
        .collect();
    let mut pixmap = Pixmap::new(w, h, PixelFormat::Rgba8Premul);
    let mut params = RenderParams::new(w, h);
    params.base_color = Color::WHITE;
    params.transform = Affine::scale(f64::from(scale));
    params.fonts = Some(&fonts);
    params.images = Some(&views);
    CpuRenderer::new()
        .render(&page.scene, &mut pixmap.as_target(), &params)
        .unwrap();
    // Opaque, so premultiplied and straight are the same.
    (w, h, pixmap.data().to_vec())
}

/// The statement's pages as scenes: the same pages the PDF holds.
fn statement_scenes() -> &'static [Rendered] {
    static SCENES: OnceLock<Vec<Rendered>> = OnceLock::new();
    SCENES.get_or_init(|| {
        let tree = Tree::from_json(statement().as_bytes()).unwrap();
        render_scenes(&tree, &resources(), &statement_options().page).unwrap()
    })
}

fn page_golden(i: usize) -> Result<Golden, String> {
    let (w, h, rgba) = raster(&statement_scenes()[i], 1.0);
    Golden::from_rgba8(w, h, rgba).map_err(|e| format!("{e:?}"))
}

/// All pages at a quarter size, eight to a row, on grey.
fn contact_sheet() -> Result<Golden, String> {
    sheet_of(statement_scenes(), 0.25, 8, 6, 0)
}

/// `pages` at `scale`, `cols` to a row with `gap` between, on grey, the
/// first after `skip` empty places.
fn sheet_of(
    pages: &[Rendered],
    scale: f32,
    cols: u32,
    gap: u32,
    skip: u32,
) -> Result<Golden, String> {
    let small: Vec<(u32, u32, Vec<u8>)> = pages.iter().map(|p| raster(p, scale)).collect();
    let (pw, ph) = (small[0].0, small[0].1);
    let rows = (pages.len() as u32 + skip).div_ceil(cols);
    let (w, h) = (cols * (pw + gap) + gap, rows * (ph + gap) + gap);
    let mut out = vec![0u8; (w * h * 4) as usize];
    for px in out.chunks_mut(4) {
        px.copy_from_slice(&[148, 163, 184, 255]);
    }
    for (n, (_, _, rgba)) in small.iter().enumerate() {
        let n = n as u32 + skip;
        let (x0, y0) = (gap + (n % cols) * (pw + gap), gap + (n / cols) * (ph + gap));
        for y in 0..ph {
            let src = (y * pw * 4) as usize..((y + 1) * pw * 4) as usize;
            let at = (((y0 + y) * w + x0) * 4) as usize;
            out[at..at + (pw * 4) as usize].copy_from_slice(&rgba[src]);
        }
    }
    Golden::from_rgba8(w, h, out).map_err(|e| format!("{e:?}"))
}

#[test]
fn statement_goldens() {
    let mut suite = GoldenSuite::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden"));
    suite.failure_dir(concat!(env!("CARGO_TARGET_TMPDIR"), "/golden-failures"));
    fn sheet(_: bool) -> Result<Golden, String> {
        contact_sheet()
    }
    fn first(_: bool) -> Result<Golden, String> {
        page_golden(0)
    }
    fn second(_: bool) -> Result<Golden, String> {
        page_golden(1)
    }
    fn last(_: bool) -> Result<Golden, String> {
        page_golden(PAGES - 1)
    }
    suite.register(GoldenCase::new("statement-pages", sheet));
    suite.register(GoldenCase::new("statement-page-1", first));
    suite.register(GoldenCase::new("statement-page-2", second));
    suite.register(GoldenCase::new("statement-page-40", last));
    suite.run_or_panic();
}

// --- Pages on a side ------------------------------------------------------

/// A booklet whose chapters open on right pages and whose appendix opens on
/// a verso (left) page: blank pages go in where the sides need them.
fn booklet() -> String {
    let para = |n: usize| {
        let words = "Typeset breaks a document into pages the way a print stylesheet \
                     does, and a chapter that opens on a right page leaves the page \
                     before it blank when it would otherwise land on the left.";
        (0..n)
            .map(|_| el("p", "mb-3 text-sm leading-6 text-slate-700", &[text(words)]))
            .collect::<Vec<_>>()
    };
    let chapter = |title: &str, class: &str, style: &str, paras: usize| {
        let mut kids = vec![el(
            "h2",
            "mb-4 text-2xl font-bold text-slate-900",
            &[text(title)],
        )];
        kids.extend(para(paras));
        format!(
            r#"{{"type": "div", "className": "{class}", "style": {{{style}}}, "children": [{}]}}"#,
            kids.join(",")
        )
    };
    let footer = r##"{"type": "div",
        "className": "fixed bottom-0 left-0 flex h-12 w-full items-center justify-center text-xs text-slate-500",
        "children": [{"type": "#text", "text": "Page "}, {"type": "PageNumber"},
                     {"type": "#text", "text": " of "}, {"type": "PageCount"}]}"##;
    let title = el(
        "div",
        "flex h-[420px] flex-col justify-center",
        &[
            el(
                "h1",
                "text-4xl font-bold text-indigo-700",
                &[text("Field notes")],
            ),
            el("p", "mt-2 text-slate-500", &[text("A booklet in spreads")]),
        ],
    );
    let parts = [
        footer.to_owned(),
        title,
        chapter("One: Margins", "break-before-right", "", 2),
        chapter("Two: Measure", "break-before-right", "", 7),
        chapter("Appendix", "", r#""breakBefore": "verso""#, 1),
    ];
    format!(
        r#"{{"type": "div", "lang": "en", "className": "font-sans", "children": [{}]}}"#,
        parts.join(",")
    )
}

fn booklet_options() -> PdfOptions {
    PdfOptions::new((420.0, 595.0))
        .base(Base::Tailwind)
        .margins(Sides::new(48.0, 40.0, 64.0, 40.0))
}

fn booklet_scenes() -> &'static [Rendered] {
    static SCENES: OnceLock<Vec<Rendered>> = OnceLock::new();
    SCENES.get_or_init(|| {
        let tree = Tree::from_json(booklet().as_bytes()).unwrap();
        render_scenes(&tree, &resources(), &booklet_options().page).unwrap()
    })
}

#[test]
fn side_break_goldens() {
    let mut suite = GoldenSuite::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden"));
    suite.failure_dir(concat!(env!("CARGO_TARGET_TMPDIR"), "/golden-failures"));
    // Spreads, two pages to a row; page 1 is a right page, alone.
    fn spreads(_: bool) -> Result<Golden, String> {
        sheet_of(booklet_scenes(), 0.5, 2, 8, 1)
    }
    suite.register(GoldenCase::new("side-breaks", spreads));
    suite.run_or_panic();
}

#[test]
fn chapters_open_on_right_pages() {
    let tree = Tree::from_json(booklet().as_bytes()).unwrap();
    let doc = open(render_pdf(&tree, &resources(), &booklet_options()).unwrap());
    let texts = page_texts(&doc);
    assert_eq!(texts.len(), booklet_scenes().len());
    let n = texts.len();
    let page_of = |needle: &str| texts.iter().position(|t| t.contains(needle)).unwrap() + 1;
    // Right pages are the odd ones; the appendix, verso, is on an even one.
    assert_eq!(page_of("Field notes"), 1);
    assert_eq!(page_of("One: Margins"), 3);
    assert_eq!(page_of("Two: Measure") % 2, 1);
    assert_eq!(page_of("Appendix") % 2, 0);
    // Blank pages hold the footer and nothing else.
    let blank: Vec<usize> = (0..n)
        .filter(|&i| texts[i].trim() == format!("Page {} of {n}", i + 1))
        .map(|i| i + 1)
        .collect();
    assert_eq!(blank.len(), 3, "{texts:#?}");
    assert!(blank.contains(&2) && blank.contains(&(page_of("Appendix") - 1)));
}

#[test]
fn the_statement_is_forty_pages_of_the_scenes() {
    let doc = open(statement_pdf().to_vec());
    assert_eq!(doc.page_count().unwrap(), PAGES);
    assert_eq!(statement_scenes().len(), PAGES);
    let pages = doc.pages().unwrap();
    for page in pages.iter() {
        // Letter, in points.
        let (w, h) = (page.media_box.width(), page.media_box.height());
        assert!(
            (w - 612.0).abs() < 0.01 && (h - 792.0).abs() < 0.01,
            "{w} × {h}"
        );
    }
}

#[test]
fn every_page_reads_back_in_order() {
    let doc = open(statement_pdf().to_vec());
    let texts = page_texts(&doc);
    let mut seen = Vec::new();
    for (k, text) in texts.iter().enumerate() {
        assert!(text.contains("Open Tech Bank"), "page {}: no header", k + 1);
        assert!(
            text.contains(&format!("Page {} of {PAGES}", k + 1)),
            "page {}: no footer in {text:?}",
            k + 1
        );
        let refs: Vec<(usize, usize)> = text
            .match_indices("TX-")
            .map(|(at, _)| (at, text[at + 3..at + 8].parse::<usize>().unwrap()))
            .collect();
        if let Some((first_at, _)) = refs.first() {
            // The table's header row comes first on every page with rows,
            // and its footer after the last.
            let head = text.find("Date Reference Description Amount Balance");
            assert!(
                head.is_some_and(|h| h < *first_at),
                "page {}: no header row before the first row",
                k + 1
            );
            let (last_at, _) = refs[refs.len() - 1];
            let foot = text[last_at..].find("amounts in USD");
            assert!(
                foot.is_some(),
                "page {}: no footer row after the rows",
                k + 1
            );
        }
        seen.extend(refs.into_iter().map(|(_, n)| n));
    }
    // Every row once, in order, across the pages.
    let expected: Vec<usize> = (1..=MONTHS.len() * ROWS_PER_MONTH).collect();
    assert_eq!(seen, expected);
    // The notes start the last page.
    let last = &texts[PAGES - 1];
    assert!(last.trim_start().starts_with("Notes"), "{last:?}");
    assert!(!texts[PAGES - 2].contains("Notes"));
    // The first page opens with the title and summary, in reading order.
    let first = &texts[0];
    let order = [
        "Account statement",
        "Questions? Visit opentechf.org, or read the notes at the end.",
        "OPENING BALANCE",
        "CLOSING BALANCE",
        "January 2026",
    ];
    let at: Vec<usize> = order.iter().map(|s| first.find(s).unwrap()).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{first:?}");
}

#[test]
fn each_header_cell_of_the_statement_is_read_once() {
    let doc = open(statement_pdf().to_vec());
    let read = outline(&doc);
    // One table a month, each with its header and footer once.
    let tables = read.matches("Table(").count();
    assert_eq!(tables, MONTHS.len());
    let head = "THead(TR(TH(Date) TH(Reference) TH(Description) TH(Amount) TH(Balance)))";
    assert_eq!(read.matches(head).count(), tables);
    assert_eq!(read.matches("TH(").count(), tables * 5);
    assert_eq!(read.matches("TFoot(").count(), tables);
    // Drawn on every page a table is on, and content on its first only.
    let drawn: usize = page_texts(&doc)
        .iter()
        .map(|t| t.matches("Reference").count())
        .sum();
    let loose = marked(&doc).loose.matches("Reference").count();
    assert!(loose > 0);
    assert_eq!(drawn, tables + loose);
}

#[test]
fn a_month_heading_never_ends_a_page() {
    let texts = page_texts(&open(statement_pdf().to_vec()));
    for (k, text) in texts.iter().enumerate() {
        for month in MONTHS {
            let heading = format!("\n{month} 2026\n");
            if let Some(at) = text.find(&heading) {
                // Rows of that month follow the heading on the same page.
                assert!(
                    text[at..].contains("TX-"),
                    "page {}: {month}'s heading without its rows",
                    k + 1
                );
            }
        }
    }
}

#[test]
fn metadata_language_and_bookmarks() {
    let doc = open(statement_pdf().to_vec());
    let info = doc.info();
    assert_eq!(info.title.as_deref(), Some("Account statement"));
    assert_eq!(info.author.as_deref(), Some("Open Tech Bank"));
    assert_eq!(
        info.subject.as_deref(),
        Some("Statement, January to June 2026")
    );
    assert_eq!(
        info.keywords.as_deref(),
        Some("statement, Open Tech Bank, 2026")
    );
    assert!(info.producer.unwrap().starts_with("otf-typeset "));
    assert_eq!(doc.lang().as_deref(), Some("en-US"));
    let outline = doc.outlines().unwrap();
    assert_eq!(outline.len(), 1);
    assert_eq!(outline[0].title, "Account statement");
    let months: Vec<&str> = outline[0]
        .children
        .iter()
        .map(|o| o.title.as_str())
        .collect();
    assert_eq!(
        months,
        [
            "January 2026",
            "February 2026",
            "March 2026",
            "April 2026",
            "May 2026",
            "June 2026",
            "Notes"
        ]
    );
    let notes = &outline[0].children[6];
    let fees: Vec<&str> = notes.children.iter().map(|o| o.title.as_str()).collect();
    assert_eq!(fees, ["Fees", "Interest", "Disputes"]);
    // Bookmarks go to the pages their headings are on.
    let pages = doc.pages().unwrap();
    let target = |item: &otf_pdf::OutlineItem| match &item.dest {
        Some(Object::Array(dest)) => match dest.first() {
            Some(Object::Ref(id)) => pages.iter().position(|p| p.id == Some(*id)),
            _ => None,
        },
        _ => None,
    };
    assert_eq!(target(&outline[0]), Some(0));
    assert_eq!(target(notes), Some(PAGES - 1));
}

#[test]
fn unset_metadata_is_left_out_and_mail_and_phone_links_work() {
    let json = r##"{"type": "p", "children": [
        {"type": "a", "href": "mailto:billing@opentechf.org?subject=Invoice%2042",
         "children": [{"type": "#text", "text": "Email us"}]},
        {"type": "#text", "text": " or "},
        {"type": "a", "href": "tel:+1-555-0100",
         "children": [{"type": "#text", "text": "call"}]}]}"##;
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    let doc = open(
        render_pdf(
            &tree,
            &resources(),
            &PdfOptions::new((300.0, 100.0)).base(Base::Tailwind),
        )
        .unwrap(),
    );
    let info = doc.info();
    assert_eq!((info.title, info.author), (None, None));
    assert_eq!((info.subject, info.keywords), (None, None));
    assert_eq!(
        links(&doc, 0),
        [
            Ok("mailto:billing@opentechf.org?subject=Invoice%2042".to_owned()),
            Ok("tel:+1-555-0100".to_owned()),
        ]
    );
}

/// The links on page `page`: their URI or the page index they go to.
fn links(doc: &Document, page: usize) -> Vec<Result<String, usize>> {
    let pages = doc.pages().unwrap();
    let Some(annots) = pages[page].dict.get(b"Annots") else {
        return Vec::new();
    };
    let annots = doc.store().resolve(annots);
    let mut out = Vec::new();
    for annot in annots.as_array().unwrap_or_default() {
        let annot = doc.store().resolve(annot);
        let Some(annot) = annot.as_dict() else {
            continue;
        };
        let action = annot.get(b"A").map(|a| doc.store().resolve(a));
        if let Some(uri) = action
            .as_ref()
            .and_then(Object::as_dict)
            .and_then(|a| a.get(b"URI"))
            .and_then(Object::as_string)
        {
            out.push(Ok(String::from_utf8_lossy(uri).into_owned()));
        }
        if let Some(Object::Array(dest)) = annot.get(b"Dest").map(|d| doc.store().resolve(d))
            && let Some(Object::Ref(id)) = dest.first()
        {
            out.push(Err(pages.iter().position(|p| p.id == Some(*id)).unwrap()));
        }
    }
    out
}

#[test]
fn links_open_urls_and_jump_to_ids() {
    let doc = open(statement_pdf().to_vec());
    let first = links(&doc, 0);
    assert!(
        first.contains(&Ok("https://opentechf.org".to_owned())),
        "{first:?}"
    );
    assert!(first.contains(&Err(PAGES - 1)), "{first:?}");
    assert_eq!(first.len(), 2);
    assert!(links(&doc, 1).is_empty());
}

#[test]
fn the_same_input_writes_the_same_bytes() {
    let tree = Tree::from_json(statement().as_bytes()).unwrap();
    let again = render_pdf(&tree, &resources(), &statement_options()).unwrap();
    assert!(again == statement_pdf(), "the PDF differs between runs");
}

// --- The T4 documents as PDF -------------------------------------------------

mod documents;

#[test]
fn the_invoice_and_report_render_as_pdf() {
    for (name, json, expect) in [
        (
            "invoice",
            documents::invoice(),
            "Typesetting engine licence",
        ),
        ("report", documents::report(), "Sales overview"),
    ] {
        let tree = Tree::from_json(json.as_bytes()).unwrap();
        let r = documents::resources();
        let pdf = render_pdf(&tree, &r, &PdfOptions::letter().base(Base::Tailwind)).unwrap();
        let doc = open(pdf);
        assert_eq!(doc.page_count().unwrap(), 1, "{name}");
        let text = page_texts(&doc).remove(0);
        assert!(text.contains(expect), "{name}: {text:?}");
        // The PDF's page is the page the image golden shows.
        let scenes = render_scenes(
            &tree,
            &r,
            &PageOptions::new((816.0, 1056.0)).base(Base::Tailwind),
        )
        .unwrap();
        assert_eq!(scenes.len(), 1);
        let (_, _, pixels) = raster(&scenes[0], 1.0);
        let options = ImageOptions::new((816.0, 1056.0))
            .base(Base::Tailwind)
            .format(ImageFormat::Rgba)
            .background(Some(Color::WHITE));
        let image = render_image(&tree, &r, &options).unwrap();
        assert!(pixels == image, "{name}: the page differs from the image");
    }
}

/// Writes `pdf` where `scripts/verapdf.sh` checks it: `pass-` files must
/// conform to `flavour`, `fail-` files must not.
fn for_verapdf(flavour: &str, name: &str, pdf: &[u8]) {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("verapdf");
    let dir = dir.join(flavour);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{name}.pdf")), pdf).unwrap();
}

#[test]
fn the_documents_conform_to_pdf_ua_and_pdf_a() {
    let letter = || PdfOptions::letter().base(Base::Tailwind);
    let documents = [
        (
            "invoice",
            documents::invoice(),
            documents::resources(),
            letter().title("Invoice"),
        ),
        (
            "report",
            documents::report(),
            documents::resources(),
            letter().title("Report"),
        ),
        ("statement", statement(), resources(), statement_options()),
    ];
    let failed: Vec<String> = std::thread::scope(|scope| {
        let runs: Vec<_> = documents
            .iter()
            .flat_map(|(name, json, resources, options)| {
                [("ua1", PdfProfile::Ua1), ("2b", PdfProfile::A2b)].map(|(flavour, profile)| {
                    scope.spawn(move || {
                        let tree = Tree::from_json(json.as_bytes()).unwrap();
                        let options = options.clone().profile(profile);
                        let found = validate(&tree, resources, &options);
                        if !found.is_empty() {
                            return Some(format!("{name}: {found:#?}"));
                        }
                        match render_pdf(&tree, resources, &options) {
                            Ok(pdf) => for_verapdf(flavour, &format!("pass-{name}"), &pdf),
                            Err(e) => return Some(format!("{name}: {e}")),
                        }
                        None
                    })
                })
            })
            .collect();
        runs.into_iter().filter_map(|r| r.join().unwrap()).collect()
    });
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn images_go_into_the_pdf() {
    let json = r#"{"type": "div", "className": "p-4", "children": [
        {"type": "img", "src": "avatar.png", "className": "h-16 w-24"}]}"#;
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    let pdf = render_pdf(
        &tree,
        &documents::resources(),
        &PdfOptions::new((200.0, 120.0)).base(Base::Tailwind),
    )
    .unwrap();
    let doc = open(pdf);
    let pages = doc.pages().unwrap();
    let resources = doc
        .store()
        .resolve(pages[0].dict.get(b"Resources").unwrap());
    let xobjects = resources
        .as_dict()
        .and_then(|r| r.get(b"XObject"))
        .map(|x| doc.store().resolve(x))
        .unwrap();
    assert_eq!(xobjects.as_dict().unwrap().len(), 1);
}

#[test]
fn page_limits_and_margins_are_checked() {
    let tree = Tree::from_json(statement().as_bytes()).unwrap();
    let err = render_pdf(&tree, &resources(), &statement_options().max_pages(39)).unwrap_err();
    assert_eq!(err.code(), ErrorCode::Limit);
    assert_eq!(err.limit(), Some(Limit::Pages));
    let err =
        render_scenes(&tree, &resources(), &statement_options().page.max_pages(10)).unwrap_err();
    assert_eq!(err.limit(), Some(Limit::Pages));
    let small = Tree::from_json(br#"{"type": "div"}"#).unwrap();
    let err = render_pdf(
        &small,
        &resources(),
        &PdfOptions::new((100.0, 100.0))
            .base(Base::Tailwind)
            .margins(Sides::all(50.0)),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::Invalid);
    assert!(err.to_string().contains("leave no page area"), "{err}");
}

#[test]
fn a_link_to_an_element_no_page_shows_is_an_error() {
    // The tree checks that the id exists; a hidden element shows nowhere.
    let json = r##"{"type": "div", "children": [
        {"type": "p", "children": [{"type": "a", "href": "#gone",
            "children": [{"type": "#text", "text": "Go"}]}]},
        {"type": "p", "id": "gone", "className": "hidden",
            "children": [{"type": "#text", "text": "Hidden"}]}]}"##;
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    let err = render_pdf(
        &tree,
        &resources(),
        &PdfOptions::new((200.0, 100.0)).base(Base::Tailwind),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::Invalid);
    assert!(err.to_string().contains("#gone"), "{err}");
}

/// CSS Paged Media 3 §7.1's `<page-size>` table, as the spec gives it:
/// width and height, in millimetres or inches.
const SPEC_SIZES: [(PageSize, f64, f64, &str); 10] = [
    (PageSize::A5, 148.0, 210.0, "mm"),
    (PageSize::A4, 210.0, 297.0, "mm"),
    (PageSize::A3, 297.0, 420.0, "mm"),
    (PageSize::B5, 176.0, 250.0, "mm"),
    (PageSize::B4, 250.0, 353.0, "mm"),
    (PageSize::JisB5, 182.0, 257.0, "mm"),
    (PageSize::JisB4, 257.0, 364.0, "mm"),
    (PageSize::Letter, 8.5, 11.0, "in"),
    (PageSize::Legal, 8.5, 14.0, "in"),
    (PageSize::Ledger, 11.0, 17.0, "in"),
];

/// The first page's media box, in points.
fn media_box(options: &PdfOptions) -> (f64, f64) {
    let tree = Tree::from_json(br#"{"type": "div", "className": "h-full bg-sky-100"}"#).unwrap();
    let doc = open(render_pdf(&tree, &resources(), options).unwrap());
    let pages = doc.pages().unwrap();
    let page = pages.iter().next().unwrap();
    (page.media_box.width(), page.media_box.height())
}

fn points(value: f64, unit: &str) -> f64 {
    match unit {
        "mm" => value * 72.0 / 25.4,
        _ => value * 72.0,
    }
}

#[test]
fn every_page_size_keyword_is_its_spec_size_in_points() {
    assert_eq!(PageSize::KEYWORDS.len(), SPEC_SIZES.len());
    for (size, w, h, unit) in SPEC_SIZES {
        assert!(PageSize::KEYWORDS.contains(&size));
        let (want_w, want_h) = (points(w, unit), points(h, unit));
        let (got_w, got_h) = media_box(&PdfOptions::new(size).base(Base::Tailwind));
        assert!(
            (got_w - want_w).abs() < 0.01 && (got_h - want_h).abs() < 0.01,
            "{size:?}: {got_w} × {got_h}, spec {want_w} × {want_h}"
        );
        let (pw, ph) = size.points();
        assert!((f64::from(pw) - want_w).abs() < 0.01 && (f64::from(ph) - want_h).abs() < 0.01);
        // Turned, the sides swap.
        let (lw, lh) = media_box(&PdfOptions::new(size).base(Base::Tailwind).landscape());
        assert!(
            (lw - want_h).abs() < 0.01 && (lh - want_w).abs() < 0.01,
            "{size:?} landscape: {lw} × {lh}"
        );
    }
    assert_eq!(PageSize::JisB5.keyword(), Some("JIS-B5"));
    assert_eq!(PageSize::Ledger.keyword(), Some("ledger"));
}

#[test]
fn a4_and_letter_are_shortcuts_and_custom_sizes_take_any_unit() {
    assert_eq!(
        PdfOptions::a4().base(Base::Tailwind).page.width,
        PdfOptions::new(PageSize::A4)
            .base(Base::Tailwind)
            .page
            .width
    );
    assert_eq!(
        PdfOptions::letter().base(Base::Tailwind).page.height,
        PdfOptions::new(PageSize::Letter)
            .base(Base::Tailwind)
            .page
            .height
    );
    for (size, w, h) in [
        (PageSize::custom(300.0, 200.0, Unit::Pt), 300.0, 200.0),
        (PageSize::custom(4.0, 6.0, Unit::In), 288.0, 432.0),
        (PageSize::custom(100.0, 150.0, Unit::Mm), 283.4646, 425.1969),
        (PageSize::custom(960.0, 540.0, Unit::Px), 720.0, 405.0),
        ((480.0, 640.0).into(), 360.0, 480.0),
    ] {
        let (gw, gh) = media_box(&PdfOptions::new(size).base(Base::Tailwind));
        assert!(
            (gw - w).abs() < 0.01 && (gh - h).abs() < 0.01,
            "{size:?}: {gw} × {gh}"
        );
    }
}

#[test]
fn landscape_and_portrait_are_idempotent_on_every_options_type() {
    let a4 = PageSize::A4.px();
    let wide = (a4.1, a4.0);
    let sides = |p: &PageOptions| (p.width, p.height);
    for page in [
        PageOptions::new(PageSize::A4).base(Base::Tailwind),
        PdfOptions::new(PageSize::A4).base(Base::Tailwind).page,
        ImageOptions::new(PageSize::A4).base(Base::Tailwind).page,
        SvgOptions::new(PageSize::A4).base(Base::Tailwind).page,
    ] {
        assert_eq!(sides(&page), a4);
        assert_eq!(sides(&page.clone().landscape()), wide);
        assert_eq!(sides(&page.clone().landscape().landscape()), wide);
        assert_eq!(sides(&page.clone().portrait()), a4);
        assert_eq!(sides(&page.clone().landscape().portrait().portrait()), a4);
    }
    assert_eq!(
        sides(
            &PdfOptions::new(PageSize::A4)
                .base(Base::Tailwind)
                .landscape()
                .landscape()
                .page
        ),
        wide
    );
    assert_eq!(
        sides(
            &ImageOptions::new(PageSize::A4)
                .base(Base::Tailwind)
                .landscape()
                .landscape()
                .page
        ),
        wide
    );
    assert_eq!(
        sides(
            &SvgOptions::new(PageSize::A4)
                .base(Base::Tailwind)
                .portrait()
                .landscape()
                .page
        ),
        wide
    );
    // A wide custom size is already landscape; a square stays square.
    let card = PageOptions::new((1200.0, 630.0)).base(Base::Tailwind);
    assert_eq!(sides(&card.clone().landscape()), (1200.0, 630.0));
    assert_eq!(sides(&card.portrait()), (630.0, 1200.0));
    assert_eq!(
        sides(
            &PageOptions::new((5.0, 5.0))
                .base(Base::Tailwind)
                .landscape()
        ),
        (5.0, 5.0)
    );
}

#[test]
fn zero_negative_and_non_finite_sizes_are_errors() {
    let tree = Tree::from_json(br#"{"type": "div"}"#).unwrap();
    let r = resources();
    for (w, h) in [
        (0.0, 100.0),
        (100.0, 0.0),
        (-10.0, 100.0),
        (100.0, -1.0),
        (f32::NAN, 100.0),
        (100.0, f32::INFINITY),
        (f32::NEG_INFINITY, 100.0),
    ] {
        for size in [PageSize::from((w, h)), PageSize::custom(w, h, Unit::Mm)] {
            let errors = [
                render_pdf(&tree, &r, &PdfOptions::new(size).base(Base::Tailwind))
                    .map(|_| ())
                    .unwrap_err(),
                render_image(&tree, &r, &ImageOptions::new(size).base(Base::Tailwind))
                    .map(|_| ())
                    .unwrap_err(),
                render_svg(&tree, &r, &SvgOptions::new(size).base(Base::Tailwind))
                    .map(|_| ())
                    .unwrap_err(),
                render_scenes(&tree, &r, &PageOptions::new(size).base(Base::Tailwind))
                    .map(|_| ())
                    .unwrap_err(),
            ];
            for e in errors {
                assert_eq!(e.code(), ErrorCode::Invalid, "{w} × {h}: {e}");
                assert!(e.to_string().contains("page size"), "{e}");
            }
        }
    }
}

/// The `shadow-md` card as PDF: its text still reads back, and its shadow
/// is a soft mask. (Its pixels are the PNG golden `shadow-card`.)
#[test]
fn the_shadow_card_renders_as_pdf() {
    let options = PdfOptions::new((640.0, 388.0)).base(Base::Tailwind);
    let render = |json: &str| {
        let tree = Tree::from_json(json.as_bytes()).unwrap();
        render_pdf(&tree, &resources(), &options).unwrap()
    };
    let pdf = render(documents::SHADOW_CARD);
    // For looking at in a viewer.
    std::fs::write(
        concat!(env!("CARGO_TARGET_TMPDIR"), "/shadow-card.pdf"),
        &pdf,
    )
    .unwrap();
    let doc = open(pdf);
    assert_eq!(doc.page_count().unwrap(), 1);
    assert!(page_texts(&doc)[0].contains("A card with shadow-md"));
    let card = r#"{"type": "div", "className": "p-8", "children": [
        {"type": "div", "className": "h-20 rounded-xl bg-white SHADOW"}]}"#;
    let plain = render(&card.replace("SHADOW", ""));
    let shadow = render(&card.replace("SHADOW", "shadow-md"));
    let ring = render(&card.replace("SHADOW", "ring-2"));
    // Graphics states with a soft mask: one for each blurred shadow drawn.
    let masks = |pdf: Vec<u8>| {
        let doc = open(pdf);
        let store = doc.store();
        let pages = doc.pages().unwrap();
        let resources = store.resolve(pages[0].dict.get(b"Resources").unwrap());
        let Some(states) = resources
            .as_dict()
            .and_then(|r| r.get(b"ExtGState"))
            .map(|s| store.resolve(s))
        else {
            return 0;
        };
        states
            .as_dict()
            .unwrap()
            .iter()
            .filter(|(_, state)| {
                let state = store.resolve(state);
                state
                    .as_dict()
                    .and_then(|s| s.get(b"SMask"))
                    .is_some_and(|mask| store.resolve(mask).as_dict().is_some())
            })
            .count()
    };
    // `shadow-md` is two shadows; a ring is a path, not an image.
    assert_eq!(masks(plain), 0);
    assert_eq!(masks(shadow), 2);
    assert_eq!(masks(ring), 0);
}

/// Blend modes, masks and cast shadows as PDF: the text reads back once,
/// whatever shadows it casts.
#[test]
fn compositing_renders_as_pdf() {
    for (name, json, width, height, look) in documents::cases() {
        if !matches!(name, "blend-modes" | "masks" | "cast-shadows") {
            continue;
        }
        let tree = Tree::from_json(json.as_bytes()).unwrap();
        let options = PdfOptions::new((width, height)).base(look.0);
        let text = page_texts(&open(
            render_pdf(&tree, &documents::resources(), &options).unwrap(),
        ))
        .join(" ");
        let once = match name {
            "blend-modes" => "bg-blend-luminosity",
            "masks" => "mask-clip-padding",
            _ => "Underlined",
        };
        assert_eq!(text.matches(once).count(), 1, "{name}: {text}");
    }
}

/// A shadow over the pixel limit is sampled more coarsely, not
/// refused.
#[test]
fn an_enormous_shadow_still_renders() {
    for shadow in [
        "0 0 400px 50px #000",
        "0 0 1e30px #000",
        "inset 0 0 9000px #000",
    ] {
        let json = format!(
            r##"{{"type": "div", "className": "p-8", "children": [
                {{"type": "div", "className": "h-[6000px]", "style": {{"boxShadow": "{shadow}"}}}}]}}"##
        );
        let tree = Tree::from_json(json.as_bytes()).unwrap();
        let options = PdfOptions::new((7000.0, 7000.0)).base(Base::Tailwind);
        assert!(
            render_pdf(&tree, &resources(), &options).is_ok(),
            "{shadow}"
        );
    }
}

/// A box a page break cuts: its shadow stops at the cut, on both pages.
#[test]
fn a_shadow_is_sliced_at_a_page_break() {
    let json = r##"{"type": "div", "children": [
        {"type": "div", "className": "mx-[20px] mt-[20px] h-[120px]", "style": {"boxShadow": "0 0 0 5px #f00"}}]}"##;
    let options = PageOptions::new((100.0, 100.0))
        .base(Base::Tailwind)
        .margins(Sides::new(10.0, 0.0, 10.0, 0.0));
    let pages = render_scenes(
        &Tree::from_json(json.as_bytes()).unwrap(),
        &resources(),
        &options,
    )
    .unwrap();
    assert_eq!(pages.len(), 2);
    let red = |page: usize, x: usize, y: usize| {
        let (w, _, data) = raster(&pages[page], 1.0);
        let i = (y * w as usize + x) * 4;
        data[i..i + 3] == [255, 0, 0]
    };
    // Page 1: the box from y = 30 to the area's end at 90.
    assert!(red(0, 50, 27) && red(0, 17, 60) && red(0, 17, 88));
    assert!(!red(0, 50, 92) && !red(0, 17, 92));
    // Page 2: from the area's top at 10 to y = 70, the ring under it.
    assert!(red(1, 17, 12) && red(1, 50, 72));
    assert!(!red(1, 50, 8) && !red(1, 17, 8));
}
