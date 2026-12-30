//! `render_svg`: a page written as an SVG 1.1 document by 2D-Engine's SVG
//! writer.

use std::borrow::Cow;

use crate::{Error, Tree};
use otf_2d_engine_geom::Size;
use otf_2d_engine_svg::{EncodedImage, SvgError, render_svg as write_svg};

use crate::{DecodedImage, PageOptions, Resources, render_page};

/// How to render a page as SVG.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct SvgOptions {
    /// The page: its size in CSS px (the SVG's own unit), and its limits.
    pub page: PageOptions,
    /// Put before every ID the SVG makes up (for gradients and clips), so
    /// several SVGs can share one HTML page. Empty, or an XML name.
    pub id_prefix: String,
}

impl SvgOptions {
    /// An SVG of a page of `size` (a [`PageSize`](crate::PageSize), or a
    /// `(width, height)` pair in CSS px), with no ID prefix.
    pub fn new(size: impl Into<crate::PageSize>) -> Self {
        Self {
            page: PageOptions::new(size),
            id_prefix: String::new(),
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

    /// Sets the ID prefix.
    #[must_use]
    pub fn id_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.id_prefix = prefix.into();
        self
    }
}

/// Renders `tree` as one page and writes it as an SVG 1.1 document.
///
/// Text is written as glyph outlines, so the SVG needs no font. Images are
/// `data:` URIs: a PNG or JPEG source as it came, others as PNG. The page
/// has no background; what the tree paints is all there is. The same tree,
/// resources and options always give the same bytes.
///
/// # Errors
///
/// As [`render_scenes`](crate::render_scenes); `ERR_TREEFRAME_INVALID` for an
/// ID prefix that is not an XML name; `ERR_TREEFRAME_UNSUPPORTED` for what
/// SVG 1.1 cannot express (a colour glyph).
pub fn render_svg(
    tree: &Tree,
    resources: &Resources,
    options: &SvgOptions,
) -> Result<String, Error> {
    let page = &options.page;
    let rendered = render_page(tree, resources, page, None)?;
    let fonts: Vec<_> = rendered
        .fonts
        .iter()
        .map(|face| face.font.clone())
        .collect();
    let files = rendered
        .images
        .iter()
        .map(file)
        .collect::<Result<Vec<_>, Error>>()?;
    let images: Vec<EncodedImage<'_>> = files
        .iter()
        .zip(&rendered.images)
        .map(|(bytes, image)| EncodedImage::new(bytes, image.width, image.height))
        .collect();
    let svg = otf_2d_engine_svg::SvgOptions::new()
        .with_fonts(&fonts)
        .with_images(&images)
        .with_id_prefix(&options.id_prefix);
    let extent = Size::new(f64::from(page.width), f64::from(page.height));
    page.go_on()?;
    write_svg(&rendered.scene, extent, &svg).map_err(error)
}

/// An image as a file the SVG can embed: its source when that displays as
/// stored, else its pixels as PNG.
fn file(image: &DecodedImage) -> Result<Cow<'_, [u8]>, Error> {
    if let Some(file) = &image.file {
        return Ok(Cow::Borrowed(file));
    }
    png(image).map(Cow::Owned)
}

#[cfg(feature = "raster")]
fn png(image: &DecodedImage) -> Result<Vec<u8>, Error> {
    use otf_pixels::{EncodeOptions, Format};
    crate::images::from_premultiplied(image.width, image.height, &image.pixels)
        .and_then(|i| i.output(Format::Png, EncodeOptions::default()).bytes())
        .map_err(|e| Error::invalid(format!("encoding an image for SVG: {e}")))
}

/// Without `raster` no image is decoded, so none reaches here.
#[cfg(not(feature = "raster"))]
fn png(_: &DecodedImage) -> Result<Vec<u8>, Error> {
    Err(Error::unsupported("images (the `raster` feature)"))
}

fn error(e: SvgError) -> Error {
    match e {
        SvgError::Unsupported { feature, .. } => {
            Error::unsupported(format!("{feature} in SVG output"))
        }
        SvgError::InvalidIdPrefix => Error::invalid("the SVG ID prefix is not an XML name"),
        other => Error::invalid(format!("writing SVG: {other}")),
    }
}
