//! `render_image`: a page drawn by 2D-Engine's CPU renderer and encoded by
//! Pixels.

use otf_2d_engine_cpu::{CpuRenderer, ImageView, PixelFormat, Pixmap, RenderParams};
use otf_2d_engine_geom::Affine;
use otf_pixels::{ChannelOrder, EncodeOptions, Format, Image};
use otf_typeset_tree::{Error, Tree};

use crate::{Color, PageOptions, Resources, render_page};

/// An image file format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImageFormat {
    /// PNG, lossless.
    Png,
    /// JPEG at a quality from 1 to 100. It has no alpha: give a background.
    Jpeg {
        /// 1 to 100.
        quality: u8,
    },
    /// WebP at a quality from 1 to 100.
    WebP {
        /// 1 to 100.
        quality: u8,
    },
    /// AVIF at a quality from 1 to 100.
    Avif {
        /// 1 to 100.
        quality: u8,
    },
    /// No file: the pixels, RGBA 8 bits a channel in sRGB with straight
    /// alpha, row after row with no gaps.
    Rgba,
}

/// How to render a page as an image.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ImageOptions {
    /// The page: its size in CSS px, and its limits.
    pub page: PageOptions,
    /// The file format. Default PNG.
    pub format: ImageFormat,
    /// Device pixels per CSS px. Default 1; 2 renders a 1200 × 630 card as
    /// 2400 × 1260 pixels.
    pub scale: f32,
    /// What the page is drawn on; `None` leaves it transparent. Default
    /// white.
    pub background: Option<Color>,
    /// The most pixels the output may have. Default 64 million.
    pub max_output_pixels: u64,
}

impl ImageOptions {
    /// A PNG of a page of `size` (a [`PageSize`](crate::PageSize), or a
    /// `(width, height)` pair in CSS px), at scale 1, on white.
    pub fn new(size: impl Into<crate::PageSize>) -> Self {
        Self {
            page: PageOptions::new(size),
            format: ImageFormat::Png,
            scale: 1.0,
            background: Some(Color::WHITE),
            max_output_pixels: crate::DEFAULT_MAX_OUTPUT_PIXELS,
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

    /// Sets the format.
    #[must_use]
    pub fn format(mut self, format: ImageFormat) -> Self {
        self.format = format;
        self
    }

    /// Sets the device-pixel ratio.
    #[must_use]
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// Sets the background; `None` is transparent.
    #[must_use]
    pub fn background(mut self, background: Option<Color>) -> Self {
        self.background = background;
        self
    }
}

/// Renders `tree` as one page and encodes it.
///
/// # Errors
///
/// As [`render_scenes`](crate::render_scenes), and `ERR_TYPESET_INVALID` for
/// a scale that is not finite and positive or a quality outside 1 to 100;
/// `ERR_TYPESET_LIMIT` past [`ImageOptions::max_output_pixels`].
pub fn render_image(
    tree: &Tree,
    resources: &Resources,
    options: &ImageOptions,
) -> Result<Vec<u8>, Error> {
    let (pixmap, width, height) = render_pixels(tree, resources, options)?;
    let image = Image::from_linear_premultiplied(
        width,
        height,
        width as usize * 4,
        ChannelOrder::Rgba,
        pixmap.data(),
    )
    .map_err(|e| Error::invalid(format!("encoding: {e}")))?;
    let quality =
        |q: u8| EncodeOptions::with_quality(q).map_err(|e| Error::invalid(format!("quality: {e}")));
    let (format, encode) = match options.format {
        ImageFormat::Png => (Format::Png, EncodeOptions::default()),
        ImageFormat::Jpeg { quality: q } => (Format::Jpeg, quality(q)?),
        ImageFormat::WebP { quality: q } => (Format::WebP, quality(q)?),
        ImageFormat::Avif { quality: q } => (Format::Avif, quality(q)?),
        ImageFormat::Rgba => (Format::Raw, EncodeOptions::default()),
    };
    image
        .output(format, encode)
        .bytes()
        .map_err(|e| Error::invalid(format!("encoding: {e}")))
}

/// Renders `tree` to pixels: RGBA, alpha premultiplied in linear light.
pub(crate) fn render_pixels(
    tree: &Tree,
    resources: &Resources,
    options: &ImageOptions,
) -> Result<(Pixmap, u32, u32), Error> {
    let scale = options.scale;
    let page = &options.page;
    // Scale, page size and output pixels are checked with the rest, in
    // `validate::before_layout`.
    let rendered = render_page(
        tree,
        resources,
        page,
        Some((scale, options.max_output_pixels)),
    )?;
    let width = (f64::from(page.width) * f64::from(scale)).ceil() as u32;
    let height = (f64::from(page.height) * f64::from(scale)).ceil() as u32;

    // The renderer reads the same `Font`s the shaper did: no second parse.
    let fonts: Vec<_> = rendered
        .fonts
        .iter()
        .map(|face| face.font.clone())
        .collect();
    let views: Vec<ImageView<'_>> = rendered
        .images
        .iter()
        .map(|i| ImageView::new(&i.pixels, i.width, i.height, PixelFormat::Rgba8Premul))
        .collect();

    let mut pixmap = Pixmap::new(width, height, PixelFormat::Rgba8Premul);
    let mut params: RenderParams<'_> = RenderParams::new(width, height);
    params.base_color = options.background.unwrap_or(Color::TRANSPARENT);
    params.transform = Affine::scale(f64::from(scale));
    params.fonts = Some(&fonts);
    params.images = Some(&views);
    CpuRenderer::new()
        .render(&rendered.scene, &mut pixmap.as_target(), &params)
        .map_err(|e| Error::invalid(format!("rendering: {e}")))?;
    Ok((pixmap, width, height))
}
