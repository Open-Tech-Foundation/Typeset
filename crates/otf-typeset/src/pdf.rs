//! `render_pdf` (docs/PLAN.md T5): the pages as a PDF through otf-pdf's
//! writer, with links, `#id` jumps, bookmarks from `h1`–`h6`, the title,
//! author, subject and keywords, and the root's `lang` as the document
//! language.

use std::collections::HashMap;

use otf_pdf::write::geom::{Point, Rect as PdfRect, Size};
use otf_pdf::write::scene::{FontRef, ImageRef};
use otf_pdf::write::{Bookmark, PdfWriter, Target};
use otf_pdf::{Info, SaveOptions};
use otf_typeset_layout::{Content, Fragment};
use otf_typeset_tree::{Error, Href, Node, Tag, Text, Tree};

use crate::{PageOptions, Resources, Sides, lay_out, paint};

/// How to lay out and write a PDF.
///
/// ```
/// use otf_typeset::{PdfOptions, Sides};
///
/// let options = PdfOptions::a4()
///     .margins(Sides::all(48.0))
///     .title("Statement")
///     .author("Open Tech Foundation")
///     .subject("Account statement for March 2026")
///     .keywords(["statement", "2026"]);
/// assert_eq!(options.page.margins.top, 48.0);
/// assert_eq!(options.keywords, ["statement", "2026"]);
/// ```
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct PdfOptions {
    /// The page size, margins and limits, in CSS px (1/96 inch).
    pub page: PageOptions,
    /// The document's title (`/Title`).
    pub title: Option<String>,
    /// The document's author (`/Author`).
    pub author: Option<String>,
    /// What the document is about (`/Subject`).
    pub subject: Option<String>,
    /// Keywords, written to `/Keywords` joined by `", "`.
    pub keywords: Vec<String>,
}

impl PdfOptions {
    /// Pages of `size` (a [`PageSize`](crate::PageSize), or a
    /// `(width, height)` pair in CSS px), with no margins.
    pub fn new(size: impl Into<crate::PageSize>) -> Self {
        Self {
            page: PageOptions::new(size),
            title: None,
            author: None,
            subject: None,
            keywords: Vec::new(),
        }
    }

    /// Sets the stylesheet under the tree's own styles: [`Base::Browser`](crate::Base::Browser)
    /// (the default), or [`Base::Tailwind`](crate::Base::Tailwind) for templates written with
    /// Tailwind's classes.
    #[must_use]
    pub fn base(mut self, base: crate::Base) -> Self {
        self.page.base = base;
        self
    }

    /// Sets the colour scheme the tree is rendered for: in
    /// [`ColorScheme::Dark`](crate::ColorScheme::Dark), `dark:` classes apply.
    #[must_use]
    pub fn color_scheme(mut self, color_scheme: crate::ColorScheme) -> Self {
        self.page.color_scheme = color_scheme;
        self
    }

    /// Turns the page so its longer side is horizontal, as CSS's
    /// `landscape`. Already landscape, it stays as it is.
    #[must_use]
    pub fn landscape(mut self) -> Self {
        self.page = self.page.landscape();
        self
    }

    /// Turns the page so its longer side is vertical, as CSS's `portrait`.
    /// Already portrait, it stays as it is.
    #[must_use]
    pub fn portrait(mut self) -> Self {
        self.page = self.page.portrait();
        self
    }

    /// A4 pages, 210 × 297 mm: `PdfOptions::new(PageSize::A4)`.
    pub fn a4() -> Self {
        Self::new(crate::PageSize::A4)
    }

    /// US Letter pages, 8.5 × 11 inches: `PdfOptions::new(PageSize::Letter)`.
    pub fn letter() -> Self {
        Self::new(crate::PageSize::Letter)
    }

    /// Sets the margins around the page area.
    #[must_use]
    pub fn margins(mut self, margins: Sides) -> Self {
        self.page.margins = margins;
        self
    }

    /// Sets the most pages the document may break into.
    #[must_use]
    pub fn max_pages(mut self, max_pages: usize) -> Self {
        self.page.max_pages = max_pages;
        self
    }

    /// Sets the title.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the author.
    #[must_use]
    pub fn author(mut self, author: impl Into<String>) -> Self {
        self.author = Some(author.into());
        self
    }

    /// Sets the subject.
    #[must_use]
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// Sets the keywords, replacing any set before.
    #[must_use]
    pub fn keywords<I, S>(mut self, keywords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.keywords = keywords.into_iter().map(Into::into).collect();
        self
    }
}

/// Lays `tree` out, breaks it into pages and writes them as a PDF.
///
/// Text is real text: fonts are subset and embedded, and it extracts and
/// searches. JPEG and PNG images go in as their files, without decoding
/// and re-encoding where the writer allows it. An `a` with an `https://`,
/// `mailto:` or `tel:` `href` becomes a link over its boxes; one with `#id`
/// jumps to the element with that `id`. Each `h1`–`h6` becomes a bookmark,
/// nested by level. The title, author, subject and keywords go in the
/// document information, and the root's `lang` is its language.
///
/// The output is the same bytes for the same input.
///
/// # Errors
///
/// As [`render_scenes`](crate::render_scenes); `ERR_TYPESET_INVALID` for a
/// `#id` link to an `id` no page shows, a font or image the writer cannot
/// embed; `ERR_TYPESET_UNSUPPORTED` for what the writer cannot write yet.
pub fn render_pdf(
    tree: &Tree,
    resources: &Resources,
    options: &PdfOptions,
) -> Result<Vec<u8>, Error> {
    let laid = lay_out(tree, resources, &options.page, true, None)?;
    let mut reg = paint::Registry::default();
    let mut scenes = Vec::with_capacity(laid.pages.len());
    for root in &laid.pages {
        scenes.push(paint::paint_root(
            &laid.styles,
            root,
            &laid.sizes,
            &mut reg,
        )?);
    }

    let mut writer = PdfWriter::new();
    for (i, face) in reg.fonts.iter().enumerate() {
        writer.add_font(FontRef::new(handle(i)?), face.font.clone());
    }
    #[cfg(feature = "raster")]
    for (i, node) in reg.images.iter().enumerate() {
        let Some(image) = laid.decoded.get(node) else {
            return Err(Error::invalid("image: not decoded"));
        };
        let handle = ImageRef::new(handle(i)?);
        match &image.file {
            Some(file) => writer.add_encoded_image(handle, file.to_vec()),
            None => {
                let decoded =
                    otf_pixels::Image::from_stream(std::io::Cursor::new(image.source.to_vec()))
                        .map_err(|e| Error::invalid(format!("image: {e}")))?;
                writer.add_image(handle, decoded)
            }
        }
        .map_err(write_error)?;
    }
    #[cfg(not(feature = "raster"))]
    let _ = ImageRef::new(0);
    let extent = Size::new(f64::from(laid.width), f64::from(laid.height));
    for scene in &scenes {
        writer.add_scene(scene, extent).map_err(write_error)?;
    }

    let elements = elements(tree);
    let mut marks = Marks::default();
    for (page, root) in laid.pages.iter().enumerate() {
        marks.visit(page, root, 0.0, 0.0, &elements);
    }
    for (page, area, href) in &marks.links {
        let target = match href {
            Href::Url(url) => Target::uri(url.clone()),
            Href::Anchor(id) => {
                let Some((to, x, y)) = marks.ids.get(id.as_str()) else {
                    return Err(Error::invalid(format!(
                        "href \"#{id}\": no element on any page has this id"
                    )));
                };
                Target::page_at(*to, Point::new(f64::from(*x), f64::from(*y)))
            }
        };
        writer.add_link(*page, *area, target).map_err(write_error)?;
    }
    writer.set_bookmarks(bookmarks(&marks.headings, &elements));

    let mut doc = writer.finish().map_err(write_error)?;
    let info = Info {
        title: options.title.clone(),
        author: options.author.clone(),
        subject: options.subject.clone(),
        keywords: (!options.keywords.is_empty()).then(|| options.keywords.join(", ")),
        producer: Some(format!("otf-typeset {}", env!("CARGO_PKG_VERSION"))),
        ..Info::default()
    };
    doc.set_info(&info).map_err(pdf_error)?;
    if let Some(lang) = tree.lang() {
        doc.set_lang(Some(lang)).map_err(pdf_error)?;
    }
    doc.save(&SaveOptions::default()).map_err(pdf_error)
}

fn handle(i: usize) -> Result<u32, Error> {
    u32::try_from(i).map_err(|_| Error::invalid("too many fonts or images"))
}

fn write_error(e: otf_pdf::write::Error) -> Error {
    match e {
        otf_pdf::write::Error::Unsupported(what) => {
            Error::unsupported(format!("PDF output: {what}"))
        }
        e => Error::invalid(format!("PDF output: {e}")),
    }
}

fn pdf_error(e: otf_pdf::Error) -> Error {
    Error::invalid(format!("PDF output: {e}"))
}

/// What output needs of an element.
struct Element<'t> {
    node: &'t Node,
    tag: Option<Tag>,
    href: Option<&'t Href>,
    id: Option<&'t str>,
}

/// The tree's non-text nodes in document order, as fragments number them.
fn elements(tree: &Tree) -> Vec<Element<'_>> {
    let mut out = Vec::new();
    let mut stack: Vec<&Node> = vec![tree.root()];
    while let Some(node) = stack.pop() {
        match node {
            Node::Text(_) => continue,
            Node::Element(e) => {
                stack.extend(e.children.iter().rev());
                out.push(Element {
                    node,
                    tag: Some(e.tag),
                    href: e.href.as_ref(),
                    id: node.id(),
                });
            }
            _ => out.push(Element {
                node,
                tag: None,
                href: None,
                id: node.id(),
            }),
        }
    }
    out
}

fn level(tag: Option<Tag>) -> Option<u8> {
    Some(match tag? {
        Tag::H1 => 1,
        Tag::H2 => 2,
        Tag::H3 => 3,
        Tag::H4 => 4,
        Tag::H5 => 5,
        Tag::H6 => 6,
        _ => return None,
    })
}

/// Links, `id`s and headings found on the pages.
#[derive(Default)]
struct Marks<'t> {
    /// Each link area: its page, its rectangle and where it goes.
    links: Vec<(usize, PdfRect, &'t Href)>,
    /// Where each `id` first shows: page and point.
    ids: HashMap<&'t str, (usize, f32, f32)>,
    /// Where each heading first shows, by element.
    headings: HashMap<usize, (usize, f32, f32)>,
}

impl<'t> Marks<'t> {
    /// Notes element `node`'s area (`x`, `y`, `w`, `h`) on `page`.
    #[allow(clippy::too_many_arguments)]
    fn mark(
        &mut self,
        page: usize,
        node: usize,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        elements: &[Element<'t>],
    ) {
        let Some(e) = elements.get(node) else { return };
        if let Some(href) = e.href
            && w > 0.0
            && h > 0.0
        {
            let area = PdfRect::new(
                f64::from(x),
                f64::from(y),
                f64::from(x + w),
                f64::from(y + h),
            );
            self.links.push((page, area, href));
        }
        if let Some(id) = e.id {
            self.ids.entry(id).or_insert((page, x, y));
        }
        if level(e.tag).is_some() {
            self.headings.entry(node).or_insert((page, x, y));
        }
    }

    /// Looks through `f`, whose parent's border box is at (`px`, `py`).
    fn visit(&mut self, page: usize, f: &Fragment, px: f32, py: f32, elements: &[Element<'t>]) {
        let (x, y) = (px + f.rect.x, py + f.rect.y);
        if let Some(node) = f.node {
            self.mark(page, node, x, y, f.rect.width, f.rect.height, elements);
        }
        if let Content::Text(t) = &f.content {
            let (ox, oy) = (x + t.x, y + t.y);
            for b in &t.boxes {
                let Some(node) = b.node else { continue };
                for piece in b.pieces.iter().filter(|p| t.lines.contains(&p.line)) {
                    let Some(line) = t.layout.lines.get(piece.line) else {
                        continue;
                    };
                    self.mark(
                        page,
                        node,
                        ox + b.offset.0 + piece.x,
                        oy + b.offset.1 + line.top,
                        piece.width,
                        line.height,
                        elements,
                    );
                }
            }
        }
        for c in &f.children {
            self.visit(page, c, x, y, elements);
        }
    }
}

/// An element's text, its white space collapsed.
fn text_of(node: &Node) -> String {
    let mut out = String::new();
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        match n {
            Node::Text(Text::Literal(s)) => {
                out.push_str(s);
                out.push(' ');
            }
            Node::Element(e) => stack.extend(e.children.iter().rev()),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The headings as bookmarks, in document order, each under the nearest
/// heading of a higher level before it.
fn bookmarks(
    headings: &HashMap<usize, (usize, f32, f32)>,
    elements: &[Element<'_>],
) -> Vec<Bookmark> {
    let mut order: Vec<_> = headings.iter().collect();
    order.sort_by_key(|(node, _)| **node);
    let mut top: Vec<Bookmark> = Vec::new();
    let mut open: Vec<(u8, Bookmark)> = Vec::new();
    let close = |open: &mut Vec<(u8, Bookmark)>, top: &mut Vec<Bookmark>| {
        if let Some((_, done)) = open.pop() {
            match open.last_mut() {
                Some((_, parent)) => {
                    parent.open = true;
                    parent.children.push(done);
                }
                None => top.push(done),
            }
        }
    };
    for (node, (page, x, y)) in order {
        let Some(e) = elements.get(*node) else {
            continue;
        };
        let Some(lvl) = level(e.tag) else { continue };
        let title = text_of(e.node);
        if title.is_empty() {
            continue;
        }
        while open.last().is_some_and(|(l, _)| *l >= lvl) {
            close(&mut open, &mut top);
        }
        let target = Target::page_at(*page, Point::new(f64::from(*x), f64::from(*y)));
        open.push((lvl, Bookmark::new(title, target)));
    }
    while !open.is_empty() {
        close(&mut open, &mut top);
    }
    top
}
