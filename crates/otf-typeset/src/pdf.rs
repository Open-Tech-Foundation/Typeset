//! `render_pdf` (docs/PLAN.md T5): the pages as a PDF through otf-pdf's
//! writer, with links, `#id` jumps, bookmarks from `h1`–`h6`, the title,
//! author, subject and keywords, and the root's `lang` as the document
//! language.

use std::collections::HashMap;

use otf_2d_engine_draw::Ink;
use otf_pdf::write::geom::{Point, Rect as PdfRect, Size};
use otf_pdf::write::scene::{FontRef, ImageRef, Scene, SceneBuilder, SceneUnit};
use otf_pdf::write::{
    Bookmark, Error as WriteError, PdfA, PdfWriter, TableScope, TagAttributes, Target, UaProfile,
    ViewerPreferences, Violation,
};
use otf_pdf::{Info, SaveOptions};
use otf_treeframe_layout::{Content, Fragment};
use otf_treeframe_nodes::{HeaderScope, Href, Node, Tag, Text};
use otf_treeframe_paint::{AccessTree, Registry, Tagger, Tags, paint_tagged};
use otf_treeframe_style::{
    BlendMode as CssBlend, Color, ComputedStyle, Display, Isolation, LayerImage, Length,
};

use crate::structure::{self, Attributes, Structure};
use crate::{Error, Tree};

use crate::validate::Output;
use crate::{PageOptions, Resources, Sides, lay_out};

/// A standard a PDF can be written to, for [`PdfOptions::profile`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PdfProfile {
    /// PDF/UA-1 (ISO 14289-1): accessible to assistive technology.
    Ua1,
    /// PDF/A-1a (ISO 19005-1): archiving without transparency, tagged.
    A1a,
    /// PDF/A-1b: archiving without transparency.
    A1b,
    /// PDF/A-2a (ISO 19005-2): archiving, tagged.
    A2a,
    /// PDF/A-2b: archiving.
    A2b,
    /// PDF/A-2u: archiving, with the text of every glyph.
    A2u,
    /// PDF/A-3a (ISO 19005-3): as 2a, which may also carry attachments.
    A3a,
    /// PDF/A-3b: as 2b, which may also carry attachments.
    A3b,
    /// PDF/A-3u: as 2u, which may also carry attachments.
    A3u,
}

impl PdfProfile {
    /// Every profile.
    pub const ALL: [Self; 9] = [
        Self::Ua1,
        Self::A1a,
        Self::A1b,
        Self::A2a,
        Self::A2b,
        Self::A2u,
        Self::A3a,
        Self::A3b,
        Self::A3u,
    ];

    /// The profile's name, such as `PDF/A-2b`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ua1 => "PDF/UA-1",
            Self::A1a => "PDF/A-1a",
            Self::A1b => "PDF/A-1b",
            Self::A2a => "PDF/A-2a",
            Self::A2b => "PDF/A-2b",
            Self::A2u => "PDF/A-2u",
            Self::A3a => "PDF/A-3a",
            Self::A3b => "PDF/A-3b",
            Self::A3u => "PDF/A-3u",
        }
    }

    const fn archival(self) -> Option<PdfA> {
        Some(match self {
            Self::Ua1 => return None,
            Self::A1a => PdfA::A1a,
            Self::A1b => PdfA::A1b,
            Self::A2a => PdfA::A2a,
            Self::A2b => PdfA::A2b,
            Self::A2u => PdfA::A2u,
            Self::A3a => PdfA::A3a,
            Self::A3b => PdfA::A3b,
            Self::A3u => PdfA::A3u,
        })
    }
}

impl std::fmt::Display for PdfProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// What writing a PDF asks of a document before layout.
#[derive(Clone, Debug)]
pub(crate) struct Needs {
    /// The profiles, if there are any.
    profiles: Option<Profiles>,
}

impl Needs {
    /// What the writer would refuse that the tree and its styles decide.
    pub(crate) fn check(&self, tree: &Tree, styles: &[ComputedStyle]) -> Vec<Error> {
        let mut out = match &self.profiles {
            Some(profiles) => profiles.check(tree, styles),
            None => Vec::new(),
        };
        out.extend(conics(tree, styles));
        out
    }
}

/// An error for each element with a conic gradient, as a background or a
/// mask: PDF has no shading for them. What is not displayed is not drawn, so
/// that is no error.
fn conics(tree: &Tree, styles: &[ComputedStyle]) -> Vec<Error> {
    let conic = |s: &ComputedStyle| {
        let mut layers = s.background_image.iter().chain(&s.mask_image);
        layers.any(|image| matches!(image, LayerImage::Conic(_)))
    };
    if !styles.iter().any(conic) {
        return Vec::new();
    }
    let paths = otf_treeframe_layout::node_paths(tree);
    let mut out = Vec::new();
    // Elements are numbered in document order, those not displayed too.
    let mut stack = vec![(tree.root(), true)];
    let mut index = 0;
    while let Some((node, shown)) = stack.pop() {
        if matches!(node, Node::Text(_)) {
            continue;
        }
        let style = styles.get(index);
        let shown = shown && style.is_none_or(|s| s.display != Display::None);
        if shown && style.is_some_and(conic) {
            let e = Error::unsupported("PDF output: conic gradients")
                .with_subject("conic-gradient")
                .with_hint(Some(CONIC_HINT));
            out.push(place(e, Some(index), &paths));
        }
        index += 1;
        if let Node::Element(e) = node {
            stack.extend(e.children.iter().rev().map(|c| (c, shown)));
        }
    }
    out
}

const CONIC_HINT: &str = "Use a linear or radial gradient, or an image of it.";

/// The profiles of a document, and what they ask of its options.
#[derive(Clone, Debug)]
pub(crate) struct Profiles {
    ua: bool,
    archival: Vec<PdfProfile>,
    title: Option<String>,
}

impl Profiles {
    /// The one PDF/A profile.
    fn pdfa(&self) -> Option<PdfA> {
        self.archival.first().and_then(|p| p.archival())
    }

    /// Whether row groups are elements: PDF/A-1 has no such types.
    fn row_groups(&self) -> bool {
        self.pdfa().is_none_or(|p| p.part() > 1)
    }

    /// What breaks a profile that the tree and its styles decide.
    pub(crate) fn check(&self, tree: &Tree, styles: &[ComputedStyle]) -> Vec<Error> {
        let mut out = Vec::new();
        if let [first, second, ..] = self.archival.as_slice() {
            out.push(Error::invalid(format!(
                "a PDF has one PDF/A profile, not both {first} and {second}"
            )));
        }
        if !self.ua {
            return out;
        }
        let access = AccessTree::new(tree, styles);
        let structure = Structure::new(&access, self.row_groups());
        let paths = otf_treeframe_layout::node_paths(tree);
        let mut found = match self.audit(tree, &structure) {
            Ok(()) => Vec::new(),
            Err(WriteError::NotAccessible(_, violations)) => violations
                .iter()
                // The outline alone has no content.
                .filter(|v| v.problem != "has no tagged content")
                .map(|v| violation(PdfProfile::Ua1, v, &structure))
                .collect(),
            Err(e) => vec![(None, write_error(e))],
        };
        found.extend(access.undescribed().iter().map(|node| {
            let message = "not PDF/UA-1: has no alternate text (7.3)";
            let error = Error::invalid(message).with_hint(Some(ALT_HINT));
            (Some(*node), error)
        }));
        found.sort_by_key(|(node, _)| *node);
        out.extend(found.into_iter().map(|(node, e)| place(e, node, &paths)));
        out
    }

    /// Has the writer check the structure, on a page with nothing drawn.
    fn audit(&self, tree: &Tree, structure: &Structure) -> Result<(), WriteError> {
        let mut scene = Scene::with_unit(SceneUnit::Pixel);
        let mut sb = SceneBuilder::new(&mut scene);
        // What the scene cannot hold, painting reports.
        if structure.outline(&mut sb).is_err() || sb.finish().is_err() {
            return Ok(());
        }
        let mut writer = PdfWriter::new();
        self.set(&mut writer)?;
        let info = Info {
            title: self.title.clone(),
            ..Info::default()
        };
        describe(&mut writer, info, tree, structure)?;
        writer.add_scene(&scene, Size::new(96.0, 96.0))?;
        writer.finish().map(|_| ())
    }

    fn set(&self, writer: &mut PdfWriter) -> Result<(), WriteError> {
        if self.ua {
            writer.set_ua_profile(UaProfile::Ua1)?;
            let mut shown = ViewerPreferences::default();
            shown.display_doc_title = true;
            writer.set_viewer_preferences(shown)?;
        }
        if let Some(profile) = self.pdfa() {
            writer.set_pdfa_profile(profile)?;
        }
        Ok(())
    }
}

/// The metadata, the language and what the structure says of cells.
fn describe(
    writer: &mut PdfWriter,
    info: Info,
    tree: &Tree,
    structure: &Structure,
) -> Result<(), WriteError> {
    writer.set_info(info);
    if let Some(lang) = tree.lang() {
        writer.set_lang(lang)?;
    }
    for (id, attributes) in structure.attributes() {
        let attributes = tag_attributes(attributes);
        if attributes != TagAttributes::default() {
            writer.set_tag_attributes(id, attributes);
        }
    }
    Ok(())
}

/// The most rows or columns the writer lets a cell span.
const MAX_SPAN: u32 = 1000;

/// A cell's attributes as the writer takes them. `alt` and `lang` are in the
/// scene's own tags.
fn tag_attributes(of: &Attributes) -> TagAttributes {
    let mut out = TagAttributes::new();
    out.scope = of.scope.map(|scope| match scope {
        HeaderScope::Row | HeaderScope::RowGroup => TableScope::Row,
        HeaderScope::Col | HeaderScope::ColGroup => TableScope::Column,
    });
    out.row_span = of.row_span.map(|n| n.min(MAX_SPAN));
    out.col_span = of.col_span.map(|n| n.min(MAX_SPAN));
    out
}

const ALT_HINT: &str = "Set `alt` to what it shows, or to \"\" if it is decoration.";

/// What the writer found against `profile`, as an error, and the node it is
/// about if it names one.
fn violation(profile: PdfProfile, v: &Violation, structure: &Structure) -> (Option<usize>, Error) {
    // Elements are named as `Figure "e4" on page 2`.
    let node = v
        .element
        .split('"')
        .nth(1)
        .and_then(|id| structure.node_of(id));
    // Its advice is for callers of the writer.
    let problem = v.problem.split(" (PdfWriter").next().unwrap_or_default();
    let problem = problem
        .split(" (ViewerPreferences")
        .next()
        .unwrap_or_default();
    let problem = problem.split("; tag a").next().unwrap_or_default();
    let what = match node {
        Some(_) => String::new(),
        None => format!("{} ", v.element),
    };
    let hint = match problem {
        "has no title" => Some("Set `PdfOptions::title`."),
        "has no language" => Some("Set `lang` on the root element, such as \"en\"."),
        "has no alternate text" => Some(ALT_HINT),
        "has no header cell (TH)" => Some("Use `th` for the cells that head rows or columns."),
        p if p.starts_with("draws .notdef") => Some("Add a font that has the character."),
        p if p.starts_with("uses transparency") => Some("PDF/A-2 and PDF/A-3 allow transparency."),
        p if p.contains("heading, which must be an H1") => Some("Start with an `h1`."),
        p if p.contains("skipping a level") => Some("Go one heading level deeper at a time."),
        _ => None,
    };
    let message = format!("not {profile}: {what}{problem} ({})", v.clause);
    (node, Error::invalid(message).with_hint(hint))
}

fn place(e: Error, node: Option<usize>, paths: &[otf_treeframe_nodes::NodePath]) -> Error {
    match node.and_then(|n| paths.get(n)) {
        Some(path) => e.at(path),
        None => e,
    }
}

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
    /// The standards the document must meet.
    pub profiles: Vec<PdfProfile>,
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
            profiles: Vec::new(),
        }
    }

    /// Writes the document to a standard, and has it say so. Call it twice
    /// for PDF/UA-1 with one of the PDF/A profiles.
    ///
    /// What breaks a rule of the standard is an error naming the node, such
    /// as an `img` without `alt` under PDF/UA-1; nothing is changed to make
    /// it pass. [`validate`](crate::validate) finds what the tree and its
    /// styles decide.
    ///
    /// ```
    /// use otf_typeset::{PdfOptions, PdfProfile};
    ///
    /// let options = PdfOptions::a4()
    ///     .title("Invoice 1042")
    ///     .profile(PdfProfile::Ua1)
    ///     .profile(PdfProfile::A2a);
    /// ```
    #[must_use]
    pub fn profile(mut self, profile: PdfProfile) -> Self {
        if !self.profiles.contains(&profile) {
            self.profiles.push(profile);
        }
        self
    }

    pub(crate) fn needs(&self) -> Needs {
        Needs {
            profiles: self.profiles(),
        }
    }

    fn profiles(&self) -> Option<Profiles> {
        (!self.profiles.is_empty()).then(|| Profiles {
            ua: self.profiles.contains(&PdfProfile::Ua1),
            archival: self
                .profiles
                .iter()
                .copied()
                .filter(|p| p.archival().is_some())
                .collect(),
            title: self.title.clone(),
        })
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

    /// Lets `cancel` stop the render from another thread: it checks between
    /// nodes and pages, and returns `ERR_TREEFRAME_CANCELLED`.
    #[must_use]
    pub fn cancel(mut self, cancel: crate::CancelToken) -> Self {
        self.page.cancel = Some(cancel);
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
/// The PDF is tagged: headings, paragraphs, lists, tables with their header
/// cells, images with their `alt` and links are elements of its structure,
/// in the order of the tree. Backgrounds, borders, images with `alt=""` and
/// what repeats on later pages are marked as decoration.
/// [`PdfOptions::profile`] holds it to PDF/UA or PDF/A.
///
/// The output is the same bytes for the same input.
///
/// # Errors
///
/// As [`render_scenes`](crate::render_scenes); `ERR_TREEFRAME_INVALID` for a
/// `#id` link to an `id` no page shows, a font or image the writer cannot
/// embed; `ERR_TREEFRAME_UNSUPPORTED` for what a PDF cannot have, such as a
/// conic gradient.
pub fn render_pdf(
    tree: &Tree,
    resources: &Resources,
    options: &PdfOptions,
) -> Result<Vec<u8>, Error> {
    let laid = lay_out(
        tree,
        resources,
        &options.page,
        true,
        &Output {
            pdf: Some(options.needs()),
            ..Output::default()
        },
    )?;
    let profiles = options.profiles();
    let groups = profiles.as_ref().is_none_or(Profiles::row_groups);
    let access = AccessTree::new(tree, &laid.styles);
    let structure = Structure::new(&access, groups);
    let mut reg = Registry::new();
    let cancel = options.page.token();
    let mut scenes = Vec::with_capacity(laid.pages.len());
    for (page, root) in laid.pages.iter().enumerate() {
        scenes.push(paint_tagged(
            &laid.styles,
            root,
            &laid.sizes,
            &mut reg,
            &cancel,
            Tags::new(&access, &structure, page == 0),
        )?);
    }

    let mut writer = PdfWriter::new();
    if let Some(profiles) = &profiles {
        profiles.set(&mut writer).map_err(write_error)?;
    }
    writer.set_max_mask_pixels(MAX_SHADOW_PIXELS);
    for (i, face) in reg.fonts().iter().enumerate() {
        writer.add_font(FontRef::new(handle(i)?), face.font.clone());
    }
    #[cfg(feature = "raster")]
    for (i, node) in reg.images().iter().enumerate() {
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
        options.page.go_on()?;
        add_scene(&mut writer, scene, extent)?;
    }

    let elements = elements(tree);
    let mut marks = Marks::default();
    for (page, root) in laid.pages.iter().enumerate() {
        marks.visit(page, root, 0.0, 0.0, &elements);
    }
    for (page, area, href, node) in &marks.links {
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
        match structure.link(*node) {
            Some(e) => writer.add_tagged_link(*page, *area, target, structure::id(e)),
            None => writer.add_link(*page, *area, target),
        }
        .map_err(write_error)?;
    }
    writer.set_bookmarks(bookmarks(&marks.headings, &elements));

    let info = Info {
        title: options.title.clone(),
        author: options.author.clone(),
        subject: options.subject.clone(),
        keywords: (!options.keywords.is_empty()).then(|| options.keywords.join(", ")),
        producer: Some(format!("otf-typeset {}", env!("CARGO_PKG_VERSION"))),
        ..Info::default()
    };
    describe(&mut writer, info, tree, &structure).map_err(write_error)?;
    options.page.go_on()?;
    let doc = writer
        .finish()
        .map_err(|e| refused(e, tree, &structure, &laid))?;
    options.page.go_on()?;
    let save = match profiles.as_ref().and_then(Profiles::pdfa) {
        Some(profile) => SaveOptions::for_pdfa(profile),
        None => SaveOptions::default(),
    };
    doc.save(&save).map_err(pdf_error)
}

/// What the writer refused to finish, as an error at the node it is about.
fn refused(e: WriteError, tree: &Tree, structure: &Structure, laid: &crate::Laid) -> Error {
    let (profile, violations) = match &e {
        WriteError::NotAccessible(_, v) => (PdfProfile::Ua1, v),
        WriteError::NotArchival(profile, v) => {
            let own = PdfProfile::ALL
                .into_iter()
                .find(|p| p.archival() == Some(*profile));
            (own.unwrap_or(PdfProfile::A2b), v)
        }
        _ => return write_error(e),
    };
    let paths = otf_treeframe_layout::node_paths(tree);
    let mut found: Vec<(Option<usize>, Error)> = violations
        .iter()
        .map(|v| {
            let (node, e) = violation(profile, v, structure);
            (node.or_else(|| transparent(v, laid, paths.len())), e)
        })
        .collect();
    // The first in the document, rather than by rule.
    found.sort_by_key(|(node, _)| node.unwrap_or(usize::MAX));
    match found.into_iter().next() {
        Some((node, e)) => place(e, node, &paths),
        None => write_error(e),
    }
}

/// The node that brings the transparency `v` is about. The writer names an
/// element only for text and figures: boxes are decoration to it.
fn transparent(v: &Violation, laid: &crate::Laid, nodes: usize) -> Option<usize> {
    let feature = v.problem.strip_prefix("uses transparency: ")?;
    let page: usize = v.element.rsplit("on page ").next()?.parse().ok()?;
    let mut stack = vec![(laid.pages.get(page.checked_sub(1)?)?, 0)];
    let mut found: Option<usize> = None;
    while let Some((f, around)) = stack.pop() {
        let node = f.node.unwrap_or(around);
        let mut seen = |style: usize, node: usize| {
            if laid.styles.get(style).is_some_and(|s| uses(s, feature)) {
                found = Some(found.map_or(node, |n| n.min(node)));
            }
        };
        seen(f.style, node);
        match &f.content {
            Content::Text(t) => {
                for b in &t.boxes {
                    seen(b.style, b.node.unwrap_or(node));
                }
                // The styles after the nodes' are of boxes layout made.
                for s in &t.spans {
                    seen(s.style, if s.style < nodes { s.style } else { node });
                }
            }
            Content::Image { node, .. } if feature == "an image with alpha" => {
                found = Some(found.map_or(*node, |n| n.min(*node)));
            }
            _ => {}
        }
        stack.extend(f.children.iter().map(|c| (c, node)));
        stack.extend(f.marker.iter().map(|m| (&**m, node)));
    }
    found
}

/// Whether a style has what the PDF writer calls `feature`, one of the ways
/// a page can be transparent.
fn uses(style: &ComputedStyle, feature: &str) -> bool {
    let shows = |c: &Color| alpha(c, &style.color).is_some_and(|a| a > 0.0);
    let partly = |c: &Color| alpha(c, &style.color).is_some_and(|a| a > 0.0 && a < 1.0);
    let blends = style.mix_blend_mode != CssBlend::Normal;
    match feature {
        "an opacity below 1" => {
            style.opacity < 1.0
                || [
                    (&style.border_top_color, &style.border_top_width),
                    (&style.border_right_color, &style.border_right_width),
                    (&style.border_bottom_color, &style.border_bottom_width),
                    (&style.border_left_color, &style.border_left_width),
                ]
                .iter()
                .any(|(c, w)| matches!(w, Length::Px(w) if *w > 0.0) && partly(c))
                || partly(&style.color)
                || partly(&style.background_color)
                || partly(&style.text_decoration_color)
                || style.box_shadow.iter().any(|s| partly(&s.color))
        }
        "a gradient with varying opacity" => style.background_image.iter().any(|image| {
            let stops = match image {
                LayerImage::Linear(g) => &g.stops,
                LayerImage::Radial(g) => &g.stops,
                LayerImage::Conic(g) => &g.stops,
                _ => return false,
            };
            stops
                .iter()
                .any(|s| alpha(&s.color, &style.color).is_some_and(|a| a < 1.0))
        }),
        "a box shadow" => style.box_shadow.iter().any(|s| shows(&s.color)),
        "a drop shadow" => {
            style.filter.iter().any(|s| shows(&s.color))
                || style.text_shadow.iter().any(|s| shows(&s.color))
        }
        "a blend mode" => blends || style.background_blend_mode != CssBlend::Normal,
        "a soft mask" => {
            !style.mask_image.is_empty()
                || style
                    .background_clip
                    .contains(&otf_treeframe_style::LayerBox::Text)
        }
        "an isolated or knockout group" => {
            style.isolation != Isolation::Auto
                || blends
                || style.background_blend_mode != CssBlend::Normal
                || style.opacity < 1.0
                || !style.filter.is_empty()
        }
        _ => false,
    }
}

/// A colour's opacity; `currentcolor` is `current`'s, times its own. `None`
/// for a colour that is not drawn.
fn alpha(color: &Color, current: &Color) -> Option<f32> {
    match color {
        Color::Ink(Ink::Rgb(c)) => Some(c.a),
        Color::CurrentColor(own) => match current {
            Color::Ink(Ink::Rgb(c)) => Some(c.with_alpha_multiplied(*own).a),
            _ => None,
        },
        _ => None,
    }
}

/// Pixels per inch blurred shadows are sampled at, the writer's default.
const SHADOW_DPI: f64 = 150.0;

/// The most samples one shadow takes: about a whole A3 page at
/// [`SHADOW_DPI`]. The writer's own limit is four times this, and slow.
const MAX_SHADOW_PIXELS: u64 = 1 << 22;

/// Adds a page. A shadow too large to sample at the writer's resolution is
/// sampled more coarsely: only blurred ones are sampled, and the larger one
/// is, the smoother.
fn add_scene(
    writer: &mut PdfWriter,
    scene: &otf_2d_engine_scene::Scene,
    extent: Size,
) -> Result<(), Error> {
    let mut dpi = SHADOW_DPI;
    loop {
        match writer.add_scene(scene, extent) {
            Err(WriteError::ShadowTooLarge { pixels, limit }) if dpi > 1e-6 => {
                dpi *= (limit as f64 / pixels as f64).sqrt() * 0.98;
                writer.set_shadow_resolution(dpi).map_err(write_error)?;
            }
            result => {
                writer
                    .set_shadow_resolution(SHADOW_DPI)
                    .map_err(write_error)?;
                return result.map(|_| ()).map_err(write_error);
            }
        }
    }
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
    /// Each link area: its page, its rectangle, where it goes and
    /// its element.
    links: Vec<(usize, PdfRect, &'t Href, usize)>,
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
            self.links.push((page, area, href, node));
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
