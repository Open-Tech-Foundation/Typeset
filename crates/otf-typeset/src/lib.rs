//! Lay out a tree of boxes and text, styled with Tailwind classes, into
//! SVG and images: PNG, JPEG, WebP and AVIF. PDF comes next.
//!
//! A [`Tree`] comes from JSON or is built in Rust. [`Resources`] holds what
//! it draws with: fonts, images by key, and the Tailwind theme. Then
//! `render_image` lays the tree out on one page and gives encoded pixels,
//! `render_svg` gives the page as an SVG document, and [`render_scenes`]
//! gives it as a 2D-Engine scene for callers that draw or write it
//! themselves.
//!
//! ```no_run
//! use otf_typeset::{ImageFormat, ImageOptions, Resources, Tree, render_image};
//!
//! let mut resources = Resources::new();
//! resources.add_font(std::fs::read("Inter.ttf")?)?;
//! let tree = Tree::from_json(br##"{"type": "div",
//!     "className": "flex h-full items-center justify-center bg-slate-900",
//!     "children": [{"type": "h1", "className": "text-6xl font-bold text-white",
//!         "children": [{"type": "#text", "text": "Hello"}]}]}"##)?;
//! let png = render_image(&tree, &resources, &ImageOptions::new(1200.0, 630.0))?;
//! std::fs::write("card.png", png)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Text, boxes, flexbox, grid, tables, positioning, images, inline SVG,
//! borders, rounded corners, gradients, opacity and transforms are drawn.
//! PDF arrives with docs/PLAN.md T5. What is not supported is an
//! `ERR_TYPESET_UNSUPPORTED` error, never dropped.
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
//!
//! Without either, a tree lays out and paints into a scene through
//! [`render_scenes`]; an `img` is then an error.
#![forbid(unsafe_code)]

#[cfg(feature = "raster")]
mod images;
mod paint;
#[cfg(feature = "raster")]
mod raster;
#[cfg(feature = "svg")]
mod svg;

use std::collections::HashMap;
use std::sync::Arc;

pub use otf_2d_engine_color::Color;
pub use otf_2d_engine_scene::Scene;
pub use otf_typeset_layout::{Face, Fonts, Page};
pub use otf_typeset_style::Theme;
pub use otf_typeset_tree::{Error, ErrorCode, Limit, Limits, Tree};

pub use crate::paint::Painted;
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
    /// `ERR_TYPESET_INVALID` if it is not a font.
    pub fn add_font(&mut self, data: impl Into<Arc<[u8]>>) -> Result<usize, Error> {
        self.fonts.add(data)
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

/// How to lay out and paint a page.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct PageOptions {
    /// The page width, in CSS px.
    pub width: f32,
    /// The page height, in CSS px.
    pub height: f32,
    /// The most pixels all of a tree's images may decode to. Default
    /// 100 million.
    pub max_image_pixels: u64,
}

impl PageOptions {
    /// A page `width` × `height` CSS px.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            max_image_pixels: 100_000_000,
        }
    }
}

/// Lays `tree` out on one page and paints it: the page as a scene, with the
/// fonts and images its handles name.
///
/// # Errors
///
/// As [`otf_typeset_style::compute`] and [`otf_typeset_layout::layout`]:
/// `ERR_TYPESET_UNSUPPORTED` for classes and layout Typeset does not do,
/// `ERR_TYPESET_INVALID` for bad values, images that do not decode, text
/// with no fonts; `ERR_TYPESET_LIMIT` past [`PageOptions::max_image_pixels`].
pub fn render_scenes(
    tree: &Tree,
    resources: &Resources,
    options: &PageOptions,
) -> Result<Vec<Rendered>, Error> {
    Ok(vec![render_page(tree, resources, options)?])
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
    /// RGBA, 8 bits a channel, alpha premultiplied in linear light: the form
    /// 2D-Engine's `Rgba8Premul` images take.
    pub pixels: Arc<[u8]>,
    /// The file it came from, when that is a PNG or JPEG that displays as
    /// stored (no EXIF turn): vector output can embed it unchanged.
    pub file: Option<Arc<[u8]>>,
}

impl std::fmt::Debug for Painted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Painted")
            .field("fonts", &self.fonts.len())
            .field("images", &self.images)
            .finish_non_exhaustive()
    }
}

fn render_page(
    tree: &Tree,
    resources: &Resources,
    options: &PageOptions,
) -> Result<Rendered, Error> {
    let (width, height) = (options.width, options.height);
    let styles = otf_typeset_style::compute(
        tree,
        &resources.theme,
        otf_typeset_style::Media::new(width, height),
    )?;
    #[cfg(feature = "raster")]
    let decoded = images::decode(tree, resources, options.max_image_pixels)?;
    #[cfg(feature = "raster")]
    let sizer = |node: usize, _: &otf_typeset_tree::ImageSource| -> Result<(f32, f32), Error> {
        decoded
            .get(&node)
            .map(|d| (d.width as f32, d.height as f32))
            .ok_or_else(|| Error::invalid("image: not decoded"))
    };
    #[cfg(not(feature = "raster"))]
    let sizer = |_: usize, _: &otf_typeset_tree::ImageSource| -> Result<(f32, f32), Error> {
        Err(Error::unsupported("images need the `raster` feature"))
    };
    let layout_options = otf_typeset_layout::LayoutOptions::new(width, height).image_size(&sizer);
    let page = otf_typeset_layout::layout(tree, &styles, &resources.fonts, &layout_options)?;
    #[cfg(feature = "raster")]
    let sizes: HashMap<usize, (f32, f32)> = decoded
        .iter()
        .map(|(node, d)| (*node, (d.width as f32, d.height as f32)))
        .collect();
    #[cfg(not(feature = "raster"))]
    let sizes = HashMap::new();
    let painted = paint::paint(&page, &sizes)?;
    #[cfg(feature = "raster")]
    let images = painted
        .images
        .iter()
        .filter_map(|node| decoded.get(node).cloned())
        .collect();
    #[cfg(not(feature = "raster"))]
    let images = Vec::new();
    Ok(Rendered {
        scene: painted.scene,
        width,
        height,
        fonts: painted.fonts,
        images,
    })
}

// The README examples run as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
