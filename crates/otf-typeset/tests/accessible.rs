//! Tagged PDF: a document's structure read back from its PDF, and what the
//! profiles (PDF/UA-1, PDF/A) refuse.
#![cfg(all(feature = "pdf", feature = "raster"))]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod structure;

use otf_pdf::{Document, OpenOptions, TableScope};
use otf_typeset::{ErrorCode, PdfOptions, PdfProfile, Resources, Tree, render_pdf, validate};
use structure::{marked, outline};

/// A red 4 × 4 PNG without alpha.
fn dot() -> Vec<u8> {
    use otf_pixels::{EncodeOptions, Format, Image, ImageDescriptor, PixelFormat};
    let descriptor = ImageDescriptor::new(4, 4, PixelFormat::Rgb8).unwrap();
    Image::from_raw(descriptor, [255, 0, 0].repeat(16))
        .unwrap()
        .output(Format::Png, EncodeOptions::default())
        .bytes()
        .unwrap()
}

fn resources() -> Resources {
    let mut r = Resources::new();
    r.add_font(&include_bytes!("fonts/Cantarell-VF.otf")[..])
        .unwrap();
    r.fonts.set_generic("sans-serif", &["Cantarell"]);
    r.add_image("dot", dot());
    r
}

fn options() -> PdfOptions {
    PdfOptions::new((400.0, 400.0)).title("Test")
}

fn tree(json: &str) -> Tree {
    Tree::from_json(json.as_bytes()).unwrap()
}

fn open(tree: &Tree, options: &PdfOptions) -> Document {
    let pdf = render_pdf(tree, &resources(), options).unwrap();
    Document::open(pdf, OpenOptions::default()).unwrap()
}

fn structure_of(json: &str) -> String {
    outline(&open(&tree(json), &options()))
}

#[test]
fn headings_paragraphs_and_sections() {
    assert_eq!(
        structure_of(
            r##"{"type": "main", "children": [
                {"type": "h1", "children": [{"type": "#text", "text": "Title"}]},
                {"type": "section", "children": [
                    {"type": "h2", "children": [{"type": "#text", "text": "Part"}]},
                    {"type": "p", "children": [{"type": "#text", "text": "One "},
                        {"type": "strong", "children": [{"type": "#text", "text": "two"}]}]},
                    {"type": "div", "children": [{"type": "#text", "text": "Bare"}]}]},
                {"type": "blockquote", "children": [{"type": "#text", "text": "Quote"}]},
                {"type": "pre", "children": [
                    {"type": "code", "children": [{"type": "#text", "text": "x = 1"}]}]}]}"##
        ),
        "H1(Title) Sect(H2(Part) P(One two) P(Bare)) BlockQuote(P(Quote)) P(Code(x = 1))"
    );
}

#[test]
fn text_around_links_and_languages_stays_in_order() {
    assert_eq!(
        structure_of(
            r##"{"type": "p", "lang": "en", "children": [
                {"type": "#text", "text": "See "},
                {"type": "a", "href": "https://example.org/", "children": [
                    {"type": "#text", "text": "this"}]},
                {"type": "#text", "text": " and "},
                {"type": "em", "lang": "fr", "children": [{"type": "#text", "text": "cela"}]},
                {"type": "#text", "text": "."}]}"##
        ),
        "P(Span(See ) Link(this@) Span( and ) Span:fr(cela) Span(.))"
    );
}

#[test]
fn lists_have_labels_and_bodies() {
    assert_eq!(
        structure_of(
            r##"{"type": "ol", "children": [
                {"type": "li", "children": [{"type": "#text", "text": "First"}]},
                {"type": "li", "children": [{"type": "#text", "text": "Second"},
                    {"type": "ul", "children": [
                        {"type": "li", "style": {"listStyleType": "none"}, "children": [
                            {"type": "#text", "text": "Inner"}]}]}]}]}"##
        ),
        "L(LI(Lbl(1.) LBody(First)) \
         LI(Lbl(2.) LBody(P(Second) L(LI(LBody(Inner))))))"
    );
}

#[test]
fn tables_have_groups_headers_and_spans() {
    let json = r##"{"type": "table", "children": [
        {"type": "caption", "children": [{"type": "#text", "text": "Sales"}]},
        {"type": "thead", "children": [{"type": "tr", "children": [
            {"type": "th", "colSpan": 2, "children": [{"type": "#text", "text": "Item"}]},
            {"type": "th", "children": [{"type": "#text", "text": "Total"}]}]}]},
        {"type": "tbody", "children": [
            {"type": "tr", "children": [
                {"type": "th", "rowSpan": 9, "children": [{"type": "#text", "text": "Tea"}]},
                {"type": "td", "children": [{"type": "#text", "text": "Green"}]},
                {"type": "td", "children": [{"type": "#text", "text": "3"}]}]},
            {"type": "tr", "children": [
                {"type": "th", "scope": "col", "children": [{"type": "#text", "text": "Black"}]},
                {"type": "td", "children": []}]}]}]}"##;
    let doc = open(&tree(json), &options());
    assert_eq!(
        outline(&doc),
        "Table(Caption(Sales) \
         THead(TR(TH(Item) TH(Total))) \
         TBody(TR(TH(Tea) TD(Green) TD(3)) TR(TH(Black) TD())))"
    );
    let mut cells = Vec::new();
    let mut stack = doc.structure().unwrap();
    while let Some(e) = stack.pop() {
        if e.role == "TH" {
            cells.push((e.scope, e.col_span, e.row_span));
        }
        stack.extend(e.elements().cloned());
    }
    cells.reverse();
    let (col, row) = (Some(TableScope::Column), Some(TableScope::Row));
    // The span of nine rows ends with its group.
    assert_eq!(
        cells,
        [
            (col, Some(2), None),
            (col, None, None),
            (row, None, Some(2)),
            (col, None, None),
        ]
    );
}

#[test]
fn images_are_figures_unless_decoration() {
    let json = r##"{"type": "p", "children": [
        {"type": "img", "src": "dot", "alt": "A dot"},
        {"type": "img", "src": "dot", "alt": ""},
        {"type": "svg", "width": 8, "height": 8, "alt": "A square", "children": [
            {"type": "rect", "width": 8, "height": 8}]},
        {"type": "svg", "width": 8, "height": 8, "children": [
            {"type": "rect", "width": 8, "height": 8}]},
        {"type": "#text", "text": "Text"}]}"##;
    let doc = open(&tree(json), &options());
    assert_eq!(
        outline(&doc),
        "P(Figure[A dot](*) Figure[A square]() Span(Text))"
    );
    assert_eq!(marked(&doc).loose, "*", "the decoration is an artifact");
}

#[test]
fn reading_order_is_the_trees_whatever_is_painted_first() {
    // The first is painted last, and the third is out of the flow.
    assert_eq!(
        structure_of(
            r##"{"type": "div", "style": {"position": "relative"}, "children": [
                {"type": "p", "style": {"position": "relative", "zIndex": 5},
                 "children": [{"type": "#text", "text": "one"}]},
                {"type": "p", "children": [{"type": "#text", "text": "two"}]},
                {"type": "p", "style": {"position": "absolute", "zIndex": -1},
                 "children": [{"type": "#text", "text": "three"}]},
                {"type": "p", "style": {"opacity": 0.5},
                 "children": [{"type": "#text", "text": "four"}]}]}"##
        ),
        "P(one) P(two) P(three) P(four)"
    );
}

#[test]
fn right_to_left_text_is_read_as_written() {
    let mut r = resources();
    let hebrew = include_bytes!("fonts/NotoSansHebrew-Regular.ttf");
    r.add_font(&hebrew[..]).unwrap();
    let t = tree(
        r##"{"type": "p", "dir": "rtl", "children": [
            {"type": "#text", "text": "שלום "},
            {"type": "a", "href": "https://example.org/", "children": [
                {"type": "#text", "text": "abc"}]},
            {"type": "#text", "text": " עולם"}]}"##,
    );
    let pdf = render_pdf(&t, &r, &options()).unwrap();
    let doc = Document::open(pdf, OpenOptions::default()).unwrap();
    // Glyphs run left to right; the elements and the runs are in order.
    let mirrored = |s: &str| s.chars().rev().collect::<String>();
    assert_eq!(
        outline(&doc),
        format!(
            "P(Span({}) Link(abc@) Span({}))",
            mirrored("שלום "),
            mirrored(" עולם")
        )
    );
}

/// A table over several pages under a `fixed` line.
fn long() -> String {
    let rows: Vec<String> = (0..40)
        .map(|i| {
            format!(
                r##"{{"type": "tr", "children": [{{"type": "td", "children": [
                    {{"type": "#text", "text": "r{i}"}}]}}]}}"##
            )
        })
        .collect();
    format!(
        r##"{{"type": "div", "lang": "en", "children": [
            {{"type": "h1", "children": [{{"type": "#text", "text": "Rows"}}]}},
            {{"type": "p", "style": {{"position": "fixed", "bottom": 0}}, "children": [
                {{"type": "#text", "text": "Page "}}, {{"type": "PageNumber"}}]}},
            {{"type": "table", "children": [
                {{"type": "thead", "children": [{{"type": "tr", "children": [
                    {{"type": "th", "children": [{{"type": "#text", "text": "Head"}}]}}]}}]}},
                {{"type": "tbody", "children": [{}]}},
                {{"type": "tfoot", "children": [{{"type": "tr", "children": [
                    {{"type": "td", "children": [{{"type": "#text", "text": "Foot"}}]}}]}}]}}]}}]}}"##,
        rows.join(",")
    )
}

#[test]
fn what_repeats_is_read_once() {
    let doc = open(&tree(&long()), &options());
    let pages = doc.page_count().unwrap();
    assert!(pages > 2);
    let rows: Vec<String> = (0..40).map(|i| format!("TR(TD(r{i}))")).collect();
    assert_eq!(
        outline(&doc),
        format!(
            "H1(Rows) P(Page 1) Table(THead(TR(TH(Head))) TBody({}) TFoot(TR(TD(Foot))))",
            rows.join(" ")
        )
    );
    let loose = marked(&doc).loose;
    let count = |what: &str| loose.matches(what).count() as u32;
    assert_eq!(count("Head"), pages as u32 - 1);
    assert_eq!(count("Foot"), pages as u32 - 1);
    assert_eq!(count("Page"), pages as u32 - 1);
}

/// A table over several pages whose header cells hold `heads`: what is
/// painted out of the header's turn, or as a group.
fn headed(heads: &[&str]) -> String {
    let cells: Vec<String> = heads
        .iter()
        .map(|h| format!(r##"{{"type": "th", "children": [{h}]}}"##))
        .collect();
    let rows: Vec<String> = (0..40)
        .map(|i| {
            format!(
                r##"{{"type": "tr", "children": [{{"type": "td", "colSpan": {},
                    "children": [{{"type": "#text", "text": "r{i}"}}]}}]}}"##,
                heads.len()
            )
        })
        .collect();
    format!(
        r##"{{"type": "table", "lang": "en", "children": [
            {{"type": "thead", "children": [{{"type": "tr", "children": [{}]}}]}},
            {{"type": "tbody", "children": [{}]}}]}}"##,
        cells.join(","),
        rows.join(",")
    )
}

#[test]
fn a_repeated_header_is_read_once_however_it_is_painted() {
    let text = |t: &str| format!(r##"{{"type": "#text", "text": "{t}"}}"##);
    let boxed = |tag: &str, style: &str, inner: &str| {
        format!(r##"{{"type": "{tag}", "style": {{{style}}}, "children": [{inner}]}}"##)
    };
    let heads = [
        text("Qa"),
        boxed("div", r##""position": "relative""##, &text("Qb")),
        boxed("div", r##""opacity": 0.5"##, &text("Qc")),
        boxed("span", r##""opacity": 0.5"##, &text("Qd")),
        boxed(
            "div",
            r##""position": "relative", "zIndex": -1"##,
            &text("Qe"),
        ),
        boxed("div", r##""rotate": "5deg""##, &text("Qf")),
        // One out of turn inside another, under a clip.
        boxed(
            "div",
            r##""overflow": "hidden""##,
            &boxed(
                "div",
                r##""position": "relative""##,
                &boxed("div", r##""opacity": 0.5"##, &text("Qg")),
            ),
        ),
        boxed(
            "div",
            r##""position": "relative""##,
            r##"{"type": "img", "src": "dot", "alt": "Qh"}"##,
        ),
    ];
    let heads: Vec<&str> = heads.iter().map(String::as_str).collect();
    let json = headed(&heads);
    let options = options().profile(PdfProfile::Ua1);
    let pdf = render_pdf(&tree(&json), &resources(), &options).unwrap();
    for_verapdf("ua1", "pass-repeated-header", &pdf);
    let doc = Document::open(pdf, OpenOptions::default()).unwrap();
    let pages = doc.page_count().unwrap();
    assert!(pages > 2);
    let read = outline(&doc);
    let drawn = marked(&doc);
    for name in ["Qa", "Qb", "Qc", "Qd", "Qe", "Qf", "Qg"] {
        assert_eq!(read.matches(name).count(), 1, "{name} in {read}");
        // On the pages after, it is drawn but no content.
        assert_eq!(drawn.loose.matches(name).count(), pages - 1, "{name}");
    }
    assert_eq!(read.matches("Figure[Qh](*)").count(), 1, "{read}");
    assert_eq!(drawn.loose.matches('*').count(), pages - 1);
}

#[test]
fn a_paragraph_over_two_pages_is_one_element() {
    let words: Vec<String> = (0..400).map(|i| format!("w{i}")).collect();
    let text = words.join(" ");
    let doc = open(
        &tree(&format!(
            r##"{{"type": "p", "children": [{{"type": "#text", "text": "{text}"}}]}}"##
        )),
        &options(),
    );
    assert!(doc.page_count().unwrap() > 1);
    let got = outline(&doc).replace([' ', '(', ')'], "");
    assert_eq!(got, format!("P{}", text.replace(' ', "")));
}

#[test]
fn deep_nesting_still_has_a_structure() {
    let mut json = r##"{"type": "#text", "text": "deep"}"##.to_owned();
    for _ in 0..60 {
        json =
            format!(r##"{{"type": "ul", "children": [{{"type": "li", "children": [{json}]}}]}}"##);
    }
    let json = format!(r##"{{"type": "div", "children": [{json}]}}"##);
    let text = structure_of(&json);
    assert!(text.contains("deep"), "{text}");
}

// --- Profiles ----------------------------------------------------------------

const FINE: &str = r##"{"type": "div", "lang": "en", "children": [
    {"type": "h1", "children": [{"type": "#text", "text": "Title"}]},
    {"type": "p", "children": [{"type": "#text", "text": "See "},
        {"type": "a", "href": "https://example.org/", "children": [
            {"type": "#text", "text": "this"}]}]},
    {"type": "ul", "children": [
        {"type": "li", "children": [{"type": "#text", "text": "Item"}]}]},
    {"type": "img", "src": "dot", "alt": "A dot"},
    {"type": "table", "children": [
        {"type": "caption", "children": [{"type": "#text", "text": "Sales"}]},
        {"type": "thead", "children": [{"type": "tr", "children": [
            {"type": "th", "children": [{"type": "#text", "text": "Tea"}]}]}]},
        {"type": "tbody", "children": [{"type": "tr", "children": [
            {"type": "td", "children": [{"type": "#text", "text": "3"}]}]}]}]}]}"##;

/// Writes `pdf` where `scripts/verapdf.sh` checks it: `pass-` files must
/// conform to `flavour`, `fail-` files must not.
fn for_verapdf(flavour: &str, name: &str, pdf: &[u8]) {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("verapdf");
    let dir = dir.join(flavour);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{name}.pdf")), pdf).unwrap();
}

/// The profile's name on veraPDF's command line.
fn flavour(profile: PdfProfile) -> String {
    match profile {
        PdfProfile::Ua1 => "ua1".to_owned(),
        p => p.name().replace("PDF/A-", ""),
    }
}

/// The errors `json` gives: what `validate` finds and what a render stops
/// at, which must be its first.
#[track_caller]
fn refused(json: &str, options: &PdfOptions) -> Vec<String> {
    let t = tree(json);
    let found = validate(&t, &resources(), options);
    let e = render_pdf(&t, &resources(), options).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
    assert_eq!(found[0].to_string(), e.to_string());
    found
        .iter()
        .map(|d| format!("{} @ {}", d.message, d.path.as_deref().unwrap_or("-")))
        .collect()
}

#[test]
fn every_profile_takes_a_sound_document_and_says_so() {
    for profile in PdfProfile::ALL {
        let options = options().profile(profile);
        assert!(validate(&tree(FINE), &resources(), &options).is_empty());
        let pdf = render_pdf(&tree(FINE), &resources(), &options).unwrap();
        for_verapdf(&flavour(profile), "pass-small", &pdf);
        let plain = render_pdf(&tree(FINE), &resources(), &self::options()).unwrap();
        for_verapdf(&flavour(profile), "fail-no-profile", &plain);
        let doc = Document::open(pdf, OpenOptions::default()).unwrap();
        let xmp = String::from_utf8_lossy(&doc.xmp_metadata().unwrap().unwrap()).into_owned();
        let claim = match profile {
            PdfProfile::Ua1 => "pdfuaid",
            _ => "pdfaid",
        };
        assert!(xmp.contains(claim), "{profile}: {xmp}");
        // PDF/A-1 has no row groups to be elements.
        let groups = !profile.name().starts_with("PDF/A-1");
        assert_eq!(outline(&doc).contains("THead"), groups, "{profile}");
    }
    // Both kinds at once.
    let both = options().profile(PdfProfile::Ua1).profile(PdfProfile::A2a);
    let pdf = render_pdf(&tree(FINE), &resources(), &both).unwrap();
    for_verapdf("ua1", "pass-both", &pdf);
    for_verapdf("2a", "pass-both", &pdf);
    let doc = Document::open(pdf, OpenOptions::default()).unwrap();
    let xmp = String::from_utf8_lossy(&doc.xmp_metadata().unwrap().unwrap()).into_owned();
    assert!(xmp.contains("pdfuaid") && xmp.contains("pdfaid"));
}

#[test]
fn pdf_ua_violations_name_their_nodes() {
    let ua = options().profile(PdfProfile::Ua1);
    assert_eq!(
        refused(
            r##"{"type": "div", "lang": "en", "children": [
                {"type": "h2", "id": "top", "children": [{"type": "#text", "text": "Part"}]},
                {"type": "img", "src": "dot"},
                {"type": "svg", "children": [{"type": "rect", "width": 8, "height": 8}]},
                {"type": "table", "children": [{"type": "tr", "children": [
                    {"type": "td", "children": [{"type": "#text", "text": "3"}]}]}]},
                {"type": "ul", "children": [
                    {"type": "p", "children": [{"type": "#text", "text": "loose"}]}]}]}"##,
            &ua
        ),
        [
            "not PDF/UA-1: is the first heading, which must be an H1 (7.4) @ div > h2#top",
            "not PDF/UA-1: has no alternate text (7.3) @ div > img[1]",
            "not PDF/UA-1: has no alternate text (7.3) @ div > svg[1]",
            "not PDF/UA-1: has no header cell (TH) (7.5) @ div > table[1]",
            "not PDF/UA-1: is in a L, which holds only L, LI, Caption (7.2) @ div > ul[1] > p[1]",
        ]
    );
    let bare = PdfOptions::new((400.0, 400.0)).profile(PdfProfile::Ua1);
    let found = refused(
        r##"{"type": "p", "children": [{"type": "#text", "text": "Text"}]}"##,
        &bare,
    );
    assert_eq!(
        found,
        [
            "not PDF/UA-1: the document has no title (7.1) @ -",
            "not PDF/UA-1: the document has no language (7.2) @ -",
        ]
    );
}

#[test]
fn transparency_under_pdf_a_1_names_its_node() {
    let a1 = options().profile(PdfProfile::A1b);
    for (style, what) in [
        (r#""opacity": 0.5"#, "an opacity below 1"),
        (
            r#""backgroundColor": "rgb(255 0 0 / 0.5)""#,
            "an opacity below 1",
        ),
        (r#""color": "rgb(255 0 0 / 0.5)""#, "an opacity below 1"),
        (r#""boxShadow": "0 1px 4px black""#, "a box shadow"),
        (r#""textShadow": "0 1px 4px black""#, "a drop shadow"),
        (r#""mixBlendMode": "multiply""#, "a blend mode"),
        (
            r#""backgroundImage": "linear-gradient(red, transparent)""#,
            "a gradient with varying opacity",
        ),
        (
            r#""maskImage": "linear-gradient(black, transparent)""#,
            "a soft mask",
        ),
    ] {
        let t = tree(&format!(
            r##"{{"type": "div", "children": [
                {{"type": "p", "children": [{{"type": "#text", "text": "Plain"}}]}},
                {{"type": "p", "id": "x", "style": {{{style}}},
                  "children": [{{"type": "#text", "text": "Text"}}]}}]}}"##
        ));
        let e = render_pdf(&t, &resources(), &a1).unwrap_err();
        assert_eq!(e.code(), ErrorCode::Invalid);
        assert_eq!(e.path().unwrap().to_string(), "div > p#x", "{style}: {e}");
        assert!(e.message().contains(what), "{style}: {e}");
        assert!(e.hint().unwrap().contains("PDF/A-2"), "{e}");
        render_pdf(&t, &resources(), &options().profile(PdfProfile::A2b)).unwrap();
    }
}

#[test]
fn a_missing_character_is_refused_where_it_matters() {
    let mut r = resources();
    r.fonts.set_bundled(false);
    let t = tree(
        r##"{"type": "div", "lang": "en", "children": [
            {"type": "p", "children": [{"type": "#text", "text": "ok"}]},
            {"type": "p", "children": [{"type": "#text", "text": "漢"}]}]}"##,
    );
    render_pdf(&t, &r, &options()).unwrap();
    let e = render_pdf(&t, &r, &options().profile(PdfProfile::A2b)).unwrap_err();
    assert_eq!(e.path().unwrap().to_string(), "div > p[2]");
    assert!(e.message().contains(".notdef"), "{e}");
}

#[test]
fn a_document_has_one_pdf_a_profile() {
    let two = options()
        .profile(PdfProfile::A2b)
        .profile(PdfProfile::A2b)
        .profile(PdfProfile::A3b);
    assert_eq!(
        refused(FINE, &two),
        ["a PDF has one PDF/A profile, not both PDF/A-2b and PDF/A-3b @ -"]
    );
}

/// As docs/SUPPORTED.md says: without a profile, an `img` nothing describes is
/// a figure and an `svg` decoration.
#[test]
fn images_without_alt_need_it_only_under_pdf_ua() {
    let json = r##"{"type": "div", "lang": "en", "children": [
        {"type": "p", "children": [{"type": "#text", "text": "Text"}]},
        {"type": "img", "src": "dot"},
        {"type": "svg", "children": [{"type": "rect", "width": 8, "height": 8}]}]}"##;
    let ua = options().profile(PdfProfile::Ua1);
    let found = validate(&tree(json), &resources(), &ua);
    let paths: Vec<_> = found.iter().filter_map(|d| d.path.as_deref()).collect();
    assert_eq!(paths, ["div > img[1]", "div > svg[1]"]);
    assert!(found.iter().all(|d| d.code == "ERR_TREEFRAME_INVALID"));
    assert!(validate(&tree(json), &resources(), options()).is_empty());
    assert_eq!(structure_of(json).matches("Figure").count(), 1);
    // Said to be decoration, both pass.
    let json = json
        .replace(r#""src": "dot""#, r#""src": "dot", "alt": """#)
        .replace(r#""type": "svg""#, r#""type": "svg", "alt": """#);
    let made = render_pdf(&tree(&json), &resources(), &ua);
    assert!(made.is_ok(), "{:?}", made.err());
}
