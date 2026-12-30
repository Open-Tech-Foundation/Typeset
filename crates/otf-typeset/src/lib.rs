//! Lay out a tree of HTML-like tags, styled with CSS properties or Tailwind
//! classes, into PDF, SVG and images: PNG, JPEG, WebP and AVIF.
//!
//! A [`Tree`] comes from JSON or is built in Rust. [`Resources`] holds what
//! it draws with: fonts, images by key, and the theme. Then
//! `render_pdf` lays the tree out on as many pages as it needs and writes a
//! PDF, `render_image` lays it out on one page and gives encoded pixels,
//! `render_svg` gives that page as an SVG document, and [`render_scenes`]
//! gives the pages as 2D-Engine scenes for callers that draw or write them
//! themselves.
//!
//! ```no_run
//! use otf_typeset::{ImageFormat, ImageOptions, Resources, Tree, render_image};
//!
//! let mut resources = Resources::new();
//! resources.add_font(std::fs::read("Inter.ttf")?)?;
//! let tree = Tree::from_json(br##"{"type": "div",
//!     "style": {"display": "flex", "height": "100%", "alignItems": "center",
//!               "justifyContent": "center", "backgroundColor": "#0f172b"},
//!     "children": [{"type": "h1", "style": {"fontSize": 60, "color": "white"},
//!         "children": [{"type": "#text", "text": "Hello"}]}]}"##)?;
//! let png = render_image(&tree, &resources, &ImageOptions::new((1200.0, 630.0)))?;
//! std::fs::write("card.png", png)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Text, boxes, flexbox, grid, tables, positioning, images, inline SVG,
//! borders, rounded corners, shadows, gradients, opacity and transforms are drawn;
//! documents break into pages between lines, blocks and table rows, with
//! repeating `fixed` boxes and table headers and page numbers. What is not
//! supported is an `ERR_TREEFRAME_UNSUPPORTED` error, never dropped.
//!
//! # Styling
//!
//! Tags start from the base styles the options pick: [`Base::Browser`] (the
//! default) is plain HTML, [`Base::Tailwind`] adds Tailwind's preflight.
//! `style` objects set CSS properties over them. With the `tailwind`
//! feature, `className` takes Tailwind's classes, which are written for
//! [`Base::Tailwind`]:
//!
//! ```
//! # #[cfg(all(feature = "tailwind", feature = "raster"))] {
//! use otf_typeset::{Base, ImageOptions, Resources, Tree, render_image};
//!
//! let tree = Tree::from_json(br##"{"type": "div",
//!     "className": "h-full bg-indigo-600 p-16"}"##)?;
//! let options = ImageOptions::new((120.0, 63.0)).base(Base::Tailwind);
//! let png = render_image(&tree, &Resources::new(), &options)?;
//! # }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Features
//!
#![cfg_attr(
    feature = "raster",
    doc = "- `raster` (default): decoding `img` sources, and [`render_image`]."
)]
#![cfg_attr(
    not(feature = "raster"),
    doc = "- `raster` (default): decoding `img` sources, and `render_image`."
)]
#![cfg_attr(feature = "svg", doc = "- `svg` (default): [`render_svg`].")]
#![cfg_attr(not(feature = "svg"), doc = "- `svg` (default): `render_svg`.")]
#![cfg_attr(feature = "pdf", doc = "- `pdf` (default): [`render_pdf`].")]
#![cfg_attr(not(feature = "pdf"), doc = "- `pdf` (default): `render_pdf`.")]
//! - `bundled-fonts` (default): Noto Sans and 235 symbols compiled in
//!   (about 0.9 MB, SIL Open Font License 1.1), after the fonts you add:
//!   they set text when you add none and draw characters yours lack, and
//!   never win over yours. [`Fonts::set_bundled`] turns them off.
//! - `tailwind` (default): Tailwind's classes in `className`, and its
//!   default theme. Without it a `className` is an error.
//!
//! Without them, a tree lays out and paints into scenes through
//! [`render_scenes`]; an `img` is an error without `raster`.
//!
//! # Processors
//!
//! x86-64-v3, which includes AVX2 (Intel Core from 2013, AMD from 2015), or any
//! 64-bit ARM. Older ones are not supported, and nothing checks for one. Build
//! programs for x86-64 with `-C target-cpu=x86-64-v3`.
#![forbid(unsafe_code)]

mod error;
#[cfg(feature = "raster")]
mod images;
mod page;
mod pages;
#[cfg(feature = "pdf")]
mod pdf;
#[cfg(feature = "raster")]
mod raster;
pub mod reference;
#[cfg(feature = "pdf")]
mod structure;
#[cfg(feature = "svg")]
mod svg;
mod tree;
mod validate;

use std::collections::HashMap;
use std::sync::Arc;

use otf_treeframe_paint::{ImageSizes, Registry, paint};

use crate::validate::Output;

pub use otf_2d_engine_color::Color;
pub use otf_2d_engine_scene::Scene;
pub use otf_treeframe_layout::{Face, Fonts, Page, Sides};
pub use otf_treeframe_nodes::{CancelToken, ErrorCode, Limits};
pub use otf_treeframe_style::{Base, ColorScheme, Theme};

pub use crate::error::{Error, Limit};
pub use crate::page::{PageSize, Unit};
pub use crate::pages::{Pages, layout_pages};
pub use crate::tree::{PAGE_COUNT, PAGE_NUMBER, Tree, fields};

/// [`PageOptions::max_image_pixels`]'s default: pixels of all images,
/// decoded.
pub(crate) const DEFAULT_MAX_IMAGE_PIXELS: u64 = 100_000_000;
/// [`PageOptions::max_pages`]'s default.
pub(crate) const DEFAULT_MAX_PAGES: usize = 1_000;
/// `ImageOptions::max_output_pixels`'s default: pixels of a rendered image.
pub(crate) const DEFAULT_MAX_OUTPUT_PIXELS: u64 = 64_000_000;
pub use crate::validate::{Diagnostic, ValidateOptions, validate, validate_json};

#[cfg(feature = "pdf")]
pub use crate::pdf::{PdfOptions, PdfProfile, render_pdf};
#[cfg(feature = "raster")]
pub use crate::raster::{ImageFormat, ImageOptions, render_image};
#[cfg(feature = "svg")]
pub use crate::svg::{SvgOptions, render_svg};

/// What a tree draws with: fonts, images by key, and the Tailwind theme.
///
/// Build one and reuse it: fonts are parsed once, when added.
#[derive(Debug, Default)]
pub struct Resources {
    /// The fonts text is set in.
    pub fonts: Fonts,
    /// The theme classes resolve against; Tailwind's default.
    pub theme: Theme,
    images: HashMap<String, Arc<[u8]>>,
}

impl Resources {
    /// No fonts, no images, Tailwind's default theme.
    pub fn new() -> Self {
        Self {
            fonts: Fonts::new(),
            theme: Theme::new(),
            images: HashMap::new(),
        }
    }

    /// Adds a font file (TrueType, OpenType or a collection; WOFF and WOFF2
    /// too), giving the number of faces in it.
    ///
    /// # Errors
    ///
    /// `ERR_TREEFRAME_INVALID` if it is not a font.
    pub fn add_font(&mut self, data: impl Into<Arc<[u8]>>) -> Result<usize, Error> {
        Ok(self.fonts.add(data)?)
    }

    /// Adds an encoded image (PNG, JPEG, WebP or AVIF) for `img` elements
    /// whose `src` is `key`. It is decoded when a tree uses it.
    pub fn add_image(&mut self, key: impl Into<String>, data: impl Into<Arc<[u8]>>) {
        self.images.insert(key.into(), data.into());
    }

    #[cfg(feature = "raster")]
    pub(crate) fn image(&self, key: &str) -> Option<&Arc<[u8]>> {
        self.images.get(key)
    }
}

/// How to lay out and paint pages.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct PageOptions {
    /// The page width, in CSS px, margins included.
    pub width: f32,
    /// The page height, in CSS px, margins included.
    pub height: f32,
    /// Space around the page area, in CSS px. The root element is laid out
    /// in the area; `fixed` boxes are placed on the whole page, so headers
    /// and footers can sit in the margins (docs/PLAN.md D6). Default none.
    pub margins: Sides,
    /// The most pixels all of a tree's images may decode to. Default
    /// 100 million.
    pub max_image_pixels: u64,
    /// The most pages a document may break into. Default 1,000.
    pub max_pages: usize,
    /// The styles tags start from. Default [`Base::Browser`].
    pub base: Base,
    /// The colour scheme, CSS's `prefers-color-scheme`: whether `dark:`
    /// classes apply. Nothing else changes, the page's background included.
    /// Default [`ColorScheme::Light`].
    pub color_scheme: ColorScheme,
    /// Stops the render between nodes and pages. Default none.
    pub cancel: Option<CancelToken>,
}

impl PageOptions {
    /// An error once the render was cancelled.
    pub(crate) fn go_on(&self) -> Result<(), Error> {
        Ok(self.cancel.as_ref().map_or(Ok(()), CancelToken::check)?)
    }

    /// What stops the render: a token nobody has, if none was given.
    pub(crate) fn token(&self) -> CancelToken {
        self.cancel.clone().unwrap_or_default()
    }

    /// A page of `size`, with no margins: a [`PageSize`], or a
    /// `(width, height)` pair in CSS px.
    pub fn new(size: impl Into<PageSize>) -> Self {
        let (width, height) = size.into().px();
        Self {
            width,
            height,
            margins: Sides::default(),
            max_image_pixels: DEFAULT_MAX_IMAGE_PIXELS,
            max_pages: DEFAULT_MAX_PAGES,
            base: Base::default(),
            color_scheme: ColorScheme::default(),
            cancel: None,
        }
    }

    /// Sets the margins around the page area.
    #[must_use]
    pub fn margins(mut self, margins: Sides) -> Self {
        self.margins = margins;
        self
    }

    /// Sets the most pages a document may break into.
    #[must_use]
    pub fn max_pages(mut self, max_pages: usize) -> Self {
        self.max_pages = max_pages;
        self
    }

    /// Sets the stylesheet under the tree's own styles: [`Base::Browser`]
    /// (the default), or [`Base::Tailwind`] for templates written with
    /// Tailwind's classes.
    #[must_use]
    pub fn base(mut self, base: Base) -> Self {
        self.base = base;
        self
    }

    /// Sets the colour scheme the tree is rendered for: in
    /// [`ColorScheme::Dark`], `dark:` classes apply.
    #[must_use]
    pub fn color_scheme(mut self, color_scheme: ColorScheme) -> Self {
        self.color_scheme = color_scheme;
        self
    }

    /// Lets `cancel` stop the render from another thread: it checks between
    /// nodes and pages, and returns `ERR_TREEFRAME_CANCELLED`.
    #[must_use]
    pub fn cancel(mut self, cancel: CancelToken) -> Self {
        self.cancel = Some(cancel);
        self
    }

    /// Turns the page so its longer side is horizontal, as CSS's
    /// `landscape`. Already landscape, it stays as it is.
    #[must_use]
    pub fn landscape(mut self) -> Self {
        (self.width, self.height) = page::turned(self.width, self.height, true);
        self
    }

    /// Turns the page so its longer side is vertical, as CSS's `portrait`.
    /// Already portrait, it stays as it is.
    #[must_use]
    pub fn portrait(mut self) -> Self {
        (self.width, self.height) = page::turned(self.width, self.height, false);
        self
    }
}

/// Lays `tree` out and breaks it into pages (docs/PLAN.md §5), painting
/// each: the pages as scenes, with the fonts and images their handles name.
/// Handles are shared: a face or image has the same handle on every page.
///
/// # Errors
///
/// As [`otf_treeframe_style::compute`] and [`otf_treeframe_layout::layout`]:
/// `ERR_TREEFRAME_UNSUPPORTED` for classes and layout Typeset does not do,
/// `ERR_TREEFRAME_INVALID` for bad values, margins that leave no page area,
/// images that do not decode, text with no fonts; `ERR_TREEFRAME_LIMIT` past
/// [`PageOptions::max_image_pixels`] or [`PageOptions::max_pages`].
pub fn render_scenes(
    tree: &Tree,
    resources: &Resources,
    options: &PageOptions,
) -> Result<Vec<Rendered>, Error> {
    let laid = lay_out(tree, resources, options, true, &Output::default())?;
    let mut reg = Registry::new();
    let cancel = options.token();
    let mut scenes = Vec::with_capacity(laid.pages.len());
    for root in &laid.pages {
        scenes.push(paint(&laid.styles, root, &laid.sizes, &mut reg, &cancel)?);
    }
    let images = laid.images(reg.images());
    Ok(scenes
        .into_iter()
        .map(|scene| Rendered {
            scene,
            width: laid.width,
            height: laid.height,
            fonts: reg.fonts().to_vec(),
            images: images.clone(),
        })
        .collect())
}

/// A painted page.
#[derive(Debug)]
#[non_exhaustive]
pub struct Rendered {
    /// The scene, in CSS px, `width` × `height`.
    pub scene: Scene,
    /// The page's size, in CSS px.
    pub width: f32,
    /// See [`width`](Self::width).
    pub height: f32,
    /// The faces glyph runs use: `FontRef::new(i)` is `fonts[i]`.
    pub fonts: Vec<Face>,
    /// The images drawn: `ImageRef::new(i)` is `images[i]`.
    pub images: Vec<DecodedImage>,
}

/// An image, decoded.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct DecodedImage {
    /// Its width, in pixels.
    pub width: u32,
    /// Its height, in pixels.
    pub height: u32,
    /// RGBA, 8 bits a channel, each encoded sRGB value multiplied by alpha:
    /// the form 2D-Engine's `Rgba8Premul` images take in an sRGB scene, as
    /// Typeset's are.
    pub pixels: Arc<[u8]>,
    /// The file it came from, when that is a PNG or JPEG that displays as
    /// stored (no EXIF turn): vector output can embed it unchanged.
    pub file: Option<Arc<[u8]>>,
    /// The encoded file, for writers that decode it themselves (PDF).
    #[cfg_attr(not(all(feature = "pdf", feature = "raster")), allow(dead_code))]
    pub(crate) source: Arc<[u8]>,
}

/// A tree laid out: its pages, and its images.
pub(crate) struct Laid {
    /// The page size, margins included.
    pub width: f32,
    pub height: f32,
    pub styles: Vec<otf_treeframe_style::ComputedStyle>,
    /// The page boxes.
    pub pages: Vec<otf_treeframe_layout::Fragment>,
    /// Each image's pixel size.
    pub sizes: ImageSizes,
    #[cfg(feature = "raster")]
    pub decoded: HashMap<usize, DecodedImage>,
}

impl Laid {
    /// The decoded images `nodes` name, in order.
    pub(crate) fn images(&self, nodes: &[usize]) -> Vec<DecodedImage> {
        #[cfg(feature = "raster")]
        return nodes
            .iter()
            .filter_map(|node| self.decoded.get(node).cloned())
            .collect();
        #[cfg(not(feature = "raster"))]
        {
            let _ = nodes;
            Vec::new()
        }
    }
}

/// Without `raster`, images cannot be read.
#[cfg(not(feature = "raster"))]
pub(crate) fn no_raster_sizer(
    _: usize,
    _: &otf_treeframe_nodes::ImageSource,
) -> Result<(f32, f32), otf_treeframe_nodes::Error> {
    Err(otf_treeframe_nodes::Error::unsupported(
        "images need the `raster` feature",
    ))
}

/// Styles and lays `tree` out: on one page, or broken into pages.
/// `raster` is the scale and pixel limit of image output, checked first.
pub(crate) fn lay_out(
    tree: &Tree,
    resources: &Resources,
    options: &PageOptions,
    paginate: bool,
    output: &Output,
) -> Result<Laid, Error> {
    let m = options.margins;
    let ready = validate::before_layout(tree, resources, options, output, None)?
        .ok_or_else(|| Error::invalid("page: nothing to lay out"))?;
    let (width, height) = ready.area;
    let styles = ready.styles;
    #[cfg(feature = "raster")]
    let decoded = ready.decoded;
    #[cfg(feature = "raster")]
    let sizer = |node: usize,
                 source: &otf_treeframe_nodes::ImageSource|
     -> Result<(f32, f32), otf_treeframe_nodes::Error> {
        decoded
            .size(node, source)
            .ok_or_else(|| otf_treeframe_nodes::Error::invalid("image: not decoded"))
    };
    #[cfg(not(feature = "raster"))]
    let sizer = no_raster_sizer;
    let layout_options = otf_treeframe_layout::LayoutOptions::new(width, height)
        .image_size(&sizer)
        .cancel(options.token());
    let (page_w, page_h, styles, pages) = if paginate {
        let pages = pages::layout_pages(
            tree,
            &styles,
            &resources.fonts,
            &layout_options,
            m,
            options.max_pages,
        )?;
        (pages.width, pages.height, pages.styles, pages.pages)
    } else {
        let page = pages::layout_page(tree, &styles, &resources.fonts, &layout_options, m)?;
        (page.width, page.height, page.styles, vec![page.root])
    };
    #[cfg(feature = "raster")]
    let sizes = ImageSizes {
        sizes: decoded
            .images
            .iter()
            .map(|(node, d)| (*node, (d.width as f32, d.height as f32)))
            .collect(),
        named: decoded.named,
    };
    #[cfg(feature = "raster")]
    let decoded = decoded.images;
    #[cfg(not(feature = "raster"))]
    let sizes = ImageSizes::default();
    Ok(Laid {
        width: page_w,
        height: page_h,
        styles,
        pages,
        sizes,
        #[cfg(feature = "raster")]
        decoded,
    })
}

/// Lays `tree` out on one page and paints it.
#[cfg(any(feature = "raster", feature = "svg"))]
fn render_page(
    tree: &Tree,
    resources: &Resources,
    options: &PageOptions,
    raster: Option<(f32, u64)>,
) -> Result<Rendered, Error> {
    let laid = lay_out(
        tree,
        resources,
        options,
        false,
        &Output {
            raster,
            ..Output::default()
        },
    )?;
    let mut reg = Registry::new();
    let root = laid
        .pages
        .first()
        .ok_or_else(|| Error::invalid("no page"))?;
    let cancel = options.token();
    let scene = paint(&laid.styles, root, &laid.sizes, &mut reg, &cancel)?;
    Ok(Rendered {
        scene,
        width: laid.width,
        height: laid.height,
        fonts: reg.fonts().to_vec(),
        images: laid.images(reg.images()),
    })
}

// The README examples run as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
