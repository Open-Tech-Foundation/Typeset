//! Pages: what goes around the pieces TreeFrame cuts a tree into. Which side
//! each page is on and the blank ones that need adding, margins, `fixed`
//! boxes on every sheet, page numbers and the page limit.
//!
//! Pages alternate from the first, a right page in a left-to-right document
//! and a left one in a right-to-left one, unless the first box asks for a
//! side (CSS Paged Media 3 §3.3). A break to a side adds a blank page when
//! the next page would be on the other; it holds only the `fixed` boxes.
//!
//! `<PageNumber/>` and `<PageCount/>` are filled in after the pages are
//! known: the tree is laid out again with the numbers until they stop
//! changing (at most three times).

use otf_treeframe_layout::{
    BreakSide, Content, Fonts, Fragment, LayoutOptions, Page, Rect, Sides, fragment, layout,
    layout_fixed,
};
use otf_treeframe_nodes::Error as TreeError;
use otf_treeframe_style::{ComputedStyle, Direction, Styles};

use crate::tree::{PAGE_COUNT, Tree};
use crate::{Error, Limit};

/// The most layouts done to settle page numbers.
const MAX_PASSES: usize = 3;

/// A document laid out and broken into pages.
#[derive(Debug)]
#[non_exhaustive]
pub struct Pages {
    /// The page width, margins included, in CSS px.
    pub width: f32,
    /// The page height, margins included, in CSS px.
    pub height: f32,
    /// The page area each page's content is placed in.
    pub area: Rect,
    /// The styles fragments point into, shared by all pages.
    pub styles: Vec<ComputedStyle>,
    /// Each page's box: its content and the `fixed` boxes.
    pub pages: Vec<Fragment>,
}

/// What page numbers read in one layout.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Numbers {
    /// How many pages there are.
    count: usize,
    /// The page (from 1) each field landed on, by its number in the tree.
    flow: Vec<Option<usize>>,
}

impl Numbers {
    /// The text of the tree's `n`th field: in a `fixed` box that of the page
    /// it is laid out for.
    fn text(&self, name: &str, n: usize, page: Option<usize>) -> String {
        if name == PAGE_COUNT {
            return self.count.to_string();
        }
        let landed = self.flow.get(n).copied().flatten();
        landed.or(page.map(|k| k + 1)).unwrap_or(1).to_string()
    }
}

/// The sheet with `margins` around an area `width` × `height`, from the
/// area's corner.
fn sheet(width: f32, height: f32, m: Sides) -> Result<Rect, Error> {
    if ![m.top, m.right, m.bottom, m.left]
        .iter()
        .all(|v| v.is_finite() && *v >= 0.0)
    {
        return Err(Error::invalid(format!(
            "page margins {} {} {} {}",
            m.top, m.right, m.bottom, m.left
        )));
    }
    let (w, h) = (width + m.horizontal(), height + m.vertical());
    Ok(Rect::new(-m.left, -m.top, w, h))
}

/// Lays `tree` out on one page with these margins, whatever its height; page
/// numbers and the page count both read 1.
pub(crate) fn layout_page(
    tree: &Tree,
    styles: &Styles,
    fonts: &Fonts,
    options: &LayoutOptions<'_>,
    margins: Sides,
) -> Result<Page, Error> {
    let one = Numbers {
        count: 1,
        flow: Vec::new(),
    };
    let text = |name: &str, n: usize, page| Ok(one.text(name, n, page));
    let sheet = sheet(options.width, options.height, margins)?;
    let options = with(options, &text, sheet);
    Ok(layout(tree, styles, fonts, &options)?)
}

fn with<'a>(
    options: &LayoutOptions<'a>,
    text: otf_treeframe_layout::FieldText<'a>,
    sheet: Rect,
) -> LayoutOptions<'a> {
    LayoutOptions::new(options.width, options.height)
        .image_size(options.image_size)
        .cancel(options.cancel.clone())
        .fixed_area(sheet)
        .fields(text)
}

/// Lays `tree` out in the page area of `options` with `margins` around it,
/// and breaks it into pages, at most `max_pages`.
///
/// # Errors
///
/// As [`layout`]; `ERR_TYPESET_LIMIT` (`max_pages`) for a document that
/// breaks into more pages; and margins that are not finite and non-negative.
pub fn layout_pages(
    tree: &Tree,
    styles: &Styles,
    fonts: &Fonts,
    options: &LayoutOptions<'_>,
    margins: Sides,
    max_pages: usize,
) -> Result<Pages, Error> {
    let sheet = sheet(options.width, options.height, margins)?;
    let mut numbers = Numbers {
        count: 1,
        flow: Vec::new(),
    };
    let mut passes = 0;
    loop {
        passes += 1;
        let text = |name: &str, n: usize, page| Ok(numbers.text(name, n, page));
        let page = layout(tree, styles, fonts, &with(options, &text, sheet))?;
        let mut sides = PageSides::new(&page, max_pages);
        let pieces = fragment(&page, options.height, |_, side| {
            options.cancel.check()?;
            sides.next(side)
        })?;
        let (flow, any) = landed(&pieces, &sides.blank);
        let next = Numbers {
            count: sides.blank.len(),
            flow,
        };
        if any && next != numbers && passes < MAX_PASSES {
            numbers = next;
            continue;
        }
        let text = |name: &str, n: usize, page| Ok::<_, TreeError>(next.text(name, n, page));
        let options = with(options, &text, sheet);
        let mut pieces = pieces.into_iter();
        let mut pages = Vec::with_capacity(sides.blank.len());
        for (k, blank) in sides.blank.iter().enumerate() {
            options.cancel.check()?;
            let mut root = if *blank {
                let mut root = page.root.clone();
                root.children.clear();
                root
            } else {
                pieces
                    .next()
                    .ok_or_else(|| Error::invalid("internal: a page with no content"))?
            };
            root.children
                .extend(layout_fixed(tree, styles, fonts, &options, &page, k)?);
            pages.push(root);
        }
        return Ok(Pages {
            width: page.width,
            height: page.height,
            area: page.area,
            styles: page.styles,
            pages,
        });
    }
}

/// Which side each page is on, adding blank ones.
struct PageSides {
    /// The side of the first page.
    first: BreakSide,
    /// Each page so far: whether it is blank.
    blank: Vec<bool>,
    max_pages: usize,
}

impl PageSides {
    /// The first page's side. CSS Paged Media 3 §3.3 "Page Progression"
    /// (https://drafts.csswg.org/css-page-3/#progression, Editor's Draft
    /// of 21 October 2026; the same in the Working Draft of 14 September
    /// 2023): "In documents with a left-to-right page progression the
    /// first page of the document is a right page, and vice versa." The
    /// progression follows the root's inline base direction.
    fn new(page: &Page, max_pages: usize) -> Self {
        let root = page.root.children.iter().find(|c| c.node == Some(0));
        let rtl = root
            .filter(|c| !c.fixed)
            .and_then(|c| page.styles.get(c.style))
            .is_some_and(|s| s.direction == Direction::Rtl);
        Self {
            first: if rtl {
                BreakSide::Left
            } else {
                BreakSide::Right
            },
            blank: Vec::new(),
            max_pages,
        }
    }

    fn push(&mut self, blank: bool) -> Result<(), Error> {
        if self.blank.len() >= self.max_pages {
            return Err(Error::limit_exceeded(Limit::Pages, self.max_pages));
        }
        self.blank.push(blank);
        Ok(())
    }

    /// Adds the next page of content, on `side` if a break asks for one.
    fn next(&mut self, side: Option<BreakSide>) -> Result<(), Error> {
        if let Some(side) = side {
            if self.blank.is_empty() {
                // CSS Paged Media 3 §3.3: "To explicitly force a document to
                // begin printing on a left or right page, authors can
                // specify a break-before value that [...] propagates a page
                // break to the root. The UA must suppress the first (empty)
                // page(s) in this case." So a side asked for before the
                // first box is the first page's, with no blank one before.
                self.first = side;
            } else if (side == self.first) != self.blank.len().is_multiple_of(2) {
                self.push(true)?;
            }
        }
        self.push(false)
    }
}

/// The page (from 1) each field in the flow landed on, and whether the flow
/// holds any.
fn landed(pieces: &[Fragment], blank: &[bool]) -> (Vec<Option<usize>>, bool) {
    let mut flow: Vec<Option<usize>> = Vec::new();
    let mut any = false;
    let content = blank.iter().enumerate().filter(|(_, blank)| !**blank);
    for ((k, _), piece) in content.zip(pieces) {
        let mut stack = vec![piece];
        while let Some(f) = stack.pop() {
            // A repeated header's numbers are those of the original.
            if f.repeated {
                continue;
            }
            if let Content::Text(t) = &f.content {
                for field in &t.fields {
                    let lines = &t.layout.lines;
                    let line = lines
                        .iter()
                        .position(|l| l.range.contains(&field.range.start))
                        .unwrap_or(lines.len().saturating_sub(1));
                    if !t.lines.contains(&line) {
                        continue;
                    }
                    any = true;
                    if flow.len() <= field.number {
                        flow.resize(field.number + 1, None);
                    }
                    if let Some(slot) = flow.get_mut(field.number) {
                        *slot = Some(k + 1);
                    }
                }
            }
            stack.extend(f.children.iter());
        }
    }
    (flow, any)
}
