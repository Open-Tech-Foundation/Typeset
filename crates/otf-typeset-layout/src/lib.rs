//! Typeset layout: from a styled tree to boxes, text and images placed on a
//! page.
//!
//! [`layout`] builds CSS's box tree from an [`otf_typeset_tree::Tree`] and
//! its [`otf_typeset_style::Styles`], then lays it out on one page: block
//! flow with collapsing margins, inline text through Fonts' rich-text
//! layout (inline boxes, inline blocks and images on the line), flexbox,
//! and `relative`, `absolute` and `fixed` positioning. Every box is
//! `box-sizing: border-box`, as Tailwind's preflight makes it.
//!
//! Grid, tables and inline SVG arrive with docs/PLAN.md T4, pages with T5;
//! until then they are `ERR_TYPESET_UNSUPPORTED` errors, never dropped.
//!
//! Layout recurses once per level of nesting: about 2.5 to 4.5 KB of stack
//! a level in a release build, so the tree's default `max_depth` of 128
//! fits in a 2 MiB thread stack (debug builds need about 4 MiB). With a
//! higher `max_depth`, give layout a bigger stack. Each box is laid
//! out once per distinct set of constraints and the results are reused, so
//! nested flex containers cost polynomial time in their depth.
//!
//! ```no_run
//! use otf_typeset_layout::{Fonts, LayoutOptions, layout};
//! use otf_typeset_style::{Media, Theme, compute};
//! use otf_typeset_tree::Tree;
//!
//! let mut fonts = Fonts::new();
//! fonts.add(std::fs::read("Inter.ttf")?)?;
//! let tree = Tree::from_json(br##"{"type": "p", "className": "p-4 text-xl",
//!     "children": [{"type": "#text", "text": "Hello"}]}"##)?;
//! let styles = compute(&tree, &Theme::new(), Media::new(400.0, 200.0))?;
//! let page = layout(&tree, &styles, &fonts, &LayoutOptions::new(400.0, 200.0))?;
//! assert_eq!(page.root.children.len(), 1);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
#![forbid(unsafe_code)]

mod block;
mod boxtree;
mod flex;
mod fonts;
mod fragment;
mod grid;
mod inline;
mod table;

use std::collections::HashMap;

use otf_typeset_style::{ComputedStyle, Styles};
use otf_typeset_tree::{Error, ImageSource, NodePath, Tree};

use crate::block::{Ctx, Sizing, place};
use crate::boxtree::Builder;
pub use crate::fonts::{Face, Fonts, Stack};
pub use crate::fragment::{
    Content, Fragment, InlineBox, InlinePiece, Page, Rect, Sides, SpanDecoration, TableBorder,
    Text, TextSpan,
};

/// The intrinsic size of an image, in CSS px (one image pixel each), or an
/// error naming what is wrong with it. It is given the `img` element's index
/// in document order (as [`Content::Image`] names it) and its source.
pub type ImageSizer<'a> = &'a dyn Fn(usize, &ImageSource) -> Result<(f32, f32), Error>;

/// How to lay out a page.
#[non_exhaustive]
pub struct LayoutOptions<'a> {
    /// The page width, in CSS px.
    pub width: f32,
    /// The page height, in CSS px.
    pub height: f32,
    /// Gives each image's intrinsic size. The default knows no images: any
    /// `img` is an error.
    pub image_size: ImageSizer<'a>,
}

fn no_images(_: usize, _: &ImageSource) -> Result<(f32, f32), Error> {
    Err(Error::invalid("image: no images were given"))
}

impl<'a> LayoutOptions<'a> {
    /// A page `width` × `height` CSS px.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            image_size: &no_images,
        }
    }

    /// Sets how images are measured.
    #[must_use]
    pub fn image_size(mut self, image_size: ImageSizer<'a>) -> Self {
        self.image_size = image_size;
        self
    }
}

/// Lays out `tree`, styled by `styles` (from [`otf_typeset_style::compute`]
/// on the same tree), on one page.
///
/// # Errors
///
/// `ERR_TYPESET_UNSUPPORTED` for layout Typeset does not do yet (grid,
/// tables, inline SVG), `ERR_TYPESET_INVALID` for a page size that is not
/// finite and positive, an image the sizer refuses, or text with no fonts;
/// each with the node's path where there is one.
pub fn layout(
    tree: &Tree,
    styles: &Styles,
    fonts: &Fonts,
    options: &LayoutOptions<'_>,
) -> Result<Page, Error> {
    let (width, height) = (options.width, options.height);
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return Err(Error::invalid(format!("page size {width} × {height}")));
    }
    let mut builder = Builder::new(styles, options.image_size);
    let root = builder.root(tree)?;
    let langs = builder.langs;
    let mut styles: Vec<ComputedStyle> = builder.styles;
    styles.push(ComputedStyle::initial());
    let page_style = styles.len() - 1;

    let mut page = Fragment::new(page_style, None, Rect::new(0.0, 0.0, width, height));
    {
        let mut ctx = Ctx {
            styles: &styles,
            langs: &langs,
            fonts: fonts::FontCache::new(fonts),
            path: NodePath::new(),
            intrinsic: HashMap::new(),
            pending: vec![Vec::new()],
            laid: HashMap::new(),
            next_placeholder: 0,
            decorations: Vec::new(),
        };
        if let Some(root) = &root {
            if root.out_of_flow {
                let id = ctx.defer(root);
                let mut placeholder = Fragment::new(root.style, None, Rect::default());
                placeholder.content = Content::Placeholder(id);
                page.children.push(placeholder);
            } else {
                let sizing = Sizing {
                    bfc: true,
                    ..Sizing::default()
                };
                let mut laid = ctx.layout(root, width, Some(height), sizing)?;
                ctx.adopt(std::mem::take(&mut laid.pending));
                let style = ctx.style(root.style);
                place(
                    &mut laid.frag,
                    laid.margin.left,
                    laid.margin.top,
                    style,
                    width,
                    Some(height),
                );
                page.children.push(laid.frag);
            }
        }
        // The page is the containing block of what is left: `fixed` boxes,
        // and absolute ones with no positioned ancestor. Fixed boxes inside
        // those come back for another round.
        let mut list = ctx.pending.pop().unwrap_or_default();
        while !list.is_empty() {
            list = ctx.place_absolutes(&mut page, list, Rect::new(0.0, 0.0, width, height))?;
        }
    }
    Ok(Page {
        width,
        height,
        styles,
        root: page,
    })
}

// The README examples run as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
