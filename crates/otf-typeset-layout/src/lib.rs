//! Typeset layout: from a styled tree to boxes, text and images placed on
//! pages.
//!
//! [`layout`] builds CSS's box tree from an [`otf_typeset_tree::Tree`] and
//! its [`otf_typeset_style::Styles`], then lays it out on one page: block
//! flow with collapsing margins, inline text through Fonts' rich-text
//! layout (inline boxes, inline blocks and images on the line), flexbox,
//! grid, tables, inline SVG, and `relative`, `absolute` and `fixed`
//! positioning, left to right or right to left (`dir`). Every box is
//! `box-sizing: border-box`, as Tailwind's preflight makes it.
//!
//! [`layout_pages`] breaks the same layout into pages: between lines
//! (orphans and widows), blocks, flex column items, grid rows and table
//! rows, with `break-before`, `-after` and `-inside` (and blank pages for
//! breaks to a left or right page), `thead` and `tfoot` repeated, `fixed`
//! boxes on every sheet, and `<PageNumber/>` and `<PageCount/>` filled in.
//!
//! What is not supported is an `ERR_TYPESET_UNSUPPORTED` error, never
//! dropped.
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
mod paginate;
mod table;

use std::collections::HashMap;

use otf_typeset_style::{ComputedStyle, Position, Styles};
use otf_typeset_tree::{Error, ImageSource, NodePath, Tree};

use crate::block::{Ctx, Pending, Sizing, place};
use crate::boxtree::{BoxKind, BoxNode, Builder, InlineItem};
pub use crate::fonts::{Face, Fonts, Stack};
pub use crate::fragment::{
    Content, Fragment, InlineBox, InlinePiece, Page, Placeholder, Rect, Sides, SpanDecoration,
    TableBorder, Text, TextSpan,
};
pub use crate::paginate::{Pages, layout_pages};

/// The intrinsic size of an image, in CSS px (one image pixel each), or an
/// error naming what is wrong with it. It is given the `img` element's index
/// in document order (as [`Content::Image`] names it) and its source.
pub type ImageSizer<'a> = &'a dyn Fn(usize, &ImageSource) -> Result<(f32, f32), Error>;

/// How to lay out a page.
#[non_exhaustive]
pub struct LayoutOptions<'a> {
    /// The page area's width, in CSS px: the page less its margins.
    pub width: f32,
    /// The page area's height, in CSS px.
    pub height: f32,
    /// Gives each image's intrinsic size. The default knows no images: any
    /// `img` is an error.
    pub image_size: ImageSizer<'a>,
    /// Space around the page area, in CSS px: the page is the area and its
    /// margins. The root element is laid out in the area; `fixed` boxes are
    /// placed on the whole page, margins included (docs/PLAN.md D6).
    /// Default none.
    pub margins: Sides,
    /// What page placeholders read.
    pub(crate) numbers: PageNumbers,
}

fn no_images(_: usize, _: &ImageSource) -> Result<(f32, f32), Error> {
    Err(Error::invalid("image: no images were given"))
}

impl<'a> LayoutOptions<'a> {
    /// A page area `width` × `height` CSS px, with no margins.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            image_size: &no_images,
            margins: Sides::default(),
            numbers: PageNumbers::default(),
        }
    }

    /// Sets how images are measured.
    #[must_use]
    pub fn image_size(mut self, image_size: ImageSizer<'a>) -> Self {
        self.image_size = image_size;
        self
    }

    /// Sets the margins around the page area.
    #[must_use]
    pub fn margins(mut self, margins: Sides) -> Self {
        self.margins = margins;
        self
    }
}

/// What `<PageNumber/>` and `<PageCount/>` read in one layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PageNumbers {
    /// The page `fixed` boxes are laid out for, and what any
    /// `<PageNumber/>` not in [`flow`](Self::flow) reads.
    pub page: u32,
    /// The number of pages.
    pub count: u32,
    /// The page each `<PageNumber/>` (in document order) landed on.
    pub flow: Vec<Option<u32>>,
}

impl Default for PageNumbers {
    fn default() -> Self {
        Self {
            page: 1,
            count: 1,
            flow: Vec::new(),
        }
    }
}

impl PageNumbers {
    /// What the `n`th `<PageNumber/>` reads.
    pub(crate) fn number(&self, n: usize) -> u32 {
        self.flow.get(n).copied().flatten().unwrap_or(self.page)
    }
}

/// Lays out `tree`, styled by `styles` (from [`otf_typeset_style::compute`]
/// on the same tree), on one page. Content taller than the page area runs
/// on past its bottom; [`layout_pages`] breaks it into pages instead.
/// `<PageNumber/>` and `<PageCount/>` both read 1.
///
/// # Errors
///
/// `ERR_TYPESET_UNSUPPORTED` for layout Typeset does not do yet,
/// `ERR_TYPESET_INVALID` for a page area that is not finite and positive,
/// margins that are not finite and non-negative, an image the sizer
/// refuses, or text with no fonts; each with the node's path where there
/// is one.
pub fn layout(
    tree: &Tree,
    styles: &Styles,
    fonts: &Fonts,
    options: &LayoutOptions<'_>,
) -> Result<Page, Error> {
    run(tree, styles, fonts, options, false)
}

/// Lays out the tree, or with `fixed_only` just its `fixed` boxes (with no
/// static positions: those come from a full layout).
pub(crate) fn run(
    tree: &Tree,
    styles: &Styles,
    fonts: &Fonts,
    options: &LayoutOptions<'_>,
    fixed_only: bool,
) -> Result<Page, Error> {
    let (width, height) = (options.width, options.height);
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return Err(Error::invalid(format!("page size {width} × {height}")));
    }
    let m = options.margins;
    if ![m.top, m.right, m.bottom, m.left]
        .iter()
        .all(|v| v.is_finite() && *v >= 0.0)
    {
        return Err(Error::invalid(format!(
            "page margins {} {} {} {}",
            m.top, m.right, m.bottom, m.left
        )));
    }
    let area = Rect::new(m.left, m.top, width, height);
    let sheet = Rect::new(0.0, 0.0, width + m.horizontal(), height + m.vertical());
    if !(sheet.width.is_finite() && sheet.height.is_finite()) {
        return Err(Error::invalid("page size with margins is not finite"));
    }
    let mut builder = Builder::new(styles, options.image_size, &options.numbers);
    let root = builder.root(tree)?;
    let anchors = std::mem::take(&mut builder.anchors);
    let langs = builder.langs;
    let mut styles: Vec<ComputedStyle> = builder.styles;
    styles.push(ComputedStyle::initial());
    let page_style = styles.len() - 1;

    let mut page = Fragment::new(page_style, None, sheet);
    {
        let mut ctx = Ctx {
            styles: &styles,
            langs: &langs,
            anchors: &anchors,
            fonts: fonts::FontCache::new(fonts),
            path: NodePath::new(),
            intrinsic: HashMap::new(),
            pending: vec![Vec::new()],
            laid: HashMap::new(),
            next_placeholder: 0,
            decorations: Vec::new(),
        };
        if fixed_only {
            if let Some(root) = &root {
                let mut found = Vec::new();
                fixed_boxes(root, &styles, &mut found);
                ctx.adopt(
                    found
                        .into_iter()
                        // Placeholder 0 is never made: no static position.
                        .map(|node| Pending {
                            node,
                            placeholder: 0,
                        })
                        .collect(),
                );
            }
        } else if let Some(root) = &root {
            if root.out_of_flow {
                let id = ctx.defer(root);
                let mut placeholder =
                    Fragment::new(root.style, None, Rect::new(area.x, area.y, 0.0, 0.0));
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
                    area.x + laid.margin.left,
                    area.y + laid.margin.top,
                    style,
                    width,
                    Some(height),
                );
                page.children.push(laid.frag);
            }
        }
        // What is left: absolute boxes with no positioned ancestor, whose
        // containing block is the page area, and `fixed` boxes, placed on
        // the whole page. Fixed boxes inside those come back for another
        // round.
        let mut list = ctx.pending.pop().unwrap_or_default();
        while !list.is_empty() {
            let (fixed, absolute): (Vec<_>, Vec<_>) = list
                .into_iter()
                .partition(|p| ctx.style(p.node.style).position == Position::Fixed);
            let mut up = ctx.place_absolutes(&mut page, absolute, area)?;
            let first = page.children.len();
            up.extend(ctx.place_absolutes(&mut page, fixed, sheet)?);
            for child in page.children.iter_mut().skip(first) {
                child.fixed = true;
            }
            list = up;
        }
    }
    Ok(Page {
        width: sheet.width,
        height: sheet.height,
        styles,
        area,
        root: page,
    })
}

/// The `fixed` boxes in a box tree, in document order, not looking inside
/// them (those inside come up when they are laid out).
fn fixed_boxes<'b>(root: &'b BoxNode, styles: &[ComputedStyle], out: &mut Vec<&'b BoxNode>) {
    let mut stack = vec![root];
    while let Some(b) = stack.pop() {
        if styles
            .get(b.style)
            .is_some_and(|s| s.position == Position::Fixed)
        {
            out.push(b);
            continue;
        }
        match &b.kind {
            BoxKind::Flow(c)
            | BoxKind::Flex(c)
            | BoxKind::Grid(c)
            | BoxKind::Table(c)
            | BoxKind::TableGroup(c) => stack.extend(c.iter().rev()),
            BoxKind::TableRow(cells) => stack.extend(cells.iter().rev().map(|(b, _)| b)),
            BoxKind::Inline(items) => {
                for item in items.iter().rev() {
                    if let InlineItem::Atomic(b) | InlineItem::OutOfFlow(b) = item {
                        stack.push(b);
                    }
                }
            }
            BoxKind::Image { .. } => {}
        }
    }
}

// The README examples run as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
