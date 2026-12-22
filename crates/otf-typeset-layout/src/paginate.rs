//! Pagination (docs/PLAN.md §5): one layout, cut into pages.
//!
//! The root element is laid out once in the page area, however far down it
//! runs, and the pages are slices of that layout. A slice ends at a break
//! opportunity (CSS Fragmentation 3 §4): between two lines of a paragraph,
//! or between in-flow siblings (blocks, flex column items, grid rows and
//! table rows). Each opportunity is allowed, avoided (`break-*-avoid`,
//! `break-inside-avoid` around it, a heading's `break-after: avoid`,
//! orphans and widows) or forced (`break-before-page`, `break-after-page`).
//! A forced break to a side (`left`, `right`, `recto`, `verso`) adds a
//! blank page when the next page would be on the other side; pages
//! alternate from the first, a right page in a left-to-right document and
//! a left one in a right-to-left one, unless the first box asks for a side
//! (CSS Paged Media 3 §3.3). A blank page holds only the `fixed` boxes.
//! A page ends at the first forced break that fits, or else at the last
//! allowed one, or else at the last avoided one; a box that cannot break
//! and is taller than a page is broken inside as a last resort, and with
//! nothing at all it is cut at the page's end.
//!
//! Some boxes never break inside unless they are taller than a page: a flex
//! row, a table row, `thead` and `tfoot`, images and transformed boxes.
//! Inline blocks and positioned boxes go with the line or position they
//! have. A box cut by a break loses its borders, padding and corners at the
//! cut (`box-decoration-break: slice`); a box going on to the next page
//! reaches the page area's end, as Chrome draws it, but a table ends after
//! its last row on the page, and its `tfoot`, repeated. Its `thead` repeats
//! at the top of each page it goes on to.
//!
//! `fixed` boxes repeat on every page, placed on the whole sheet (D6).
//! `<PageNumber/>` and `<PageCount/>` are filled in after the pages are
//! known (D7): the tree is laid out again with the numbers until they stop
//! changing (at most three times), and `fixed` boxes holding them are laid
//! out once per page.

use std::collections::HashMap;

use otf_typeset_style::{
    BreakBetween, BreakInside, ComputedStyle, Direction, Display, FlexDirection, LengthAuto,
    Overflow, Position, Styles,
};
use otf_typeset_tree::{Error, Limit, Tree};

use crate::fragment::{Content, Fragment, Rect, TableBorder};
use crate::{Fonts, LayoutOptions, PageNumbers, run};

/// Distances closer than this are the same.
const EPS: f32 = 0.01;

/// The most layouts done to settle page placeholders.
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
    /// Each page's box, as [`Page::root`](crate::Page::root): its content
    /// cut from the layout, and the `fixed` boxes.
    pub pages: Vec<Fragment>,
}

/// Lays `tree` out in the page area of `options` and breaks it into pages,
/// at most `max_pages`. See the module docs for how.
///
/// # Errors
///
/// As [`layout`](crate::layout), and `ERR_TYPESET_LIMIT` (`max_pages`) for
/// a document that breaks into more than `max_pages` pages.
pub fn layout_pages(
    tree: &Tree,
    styles: &Styles,
    fonts: &Fonts,
    options: &LayoutOptions<'_>,
    max_pages: usize,
) -> Result<Pages, Error> {
    let mut numbers = PageNumbers::default();
    let mut passes = 0;
    loop {
        passes += 1;
        let page = run(tree, styles, fonts, &with(options, numbers.clone()), false)?;
        let plan = Plan::new(&page.root, &page.styles, page.area, max_pages)?;
        let (flow, in_flow) = plan.numbers(&page.root);
        let next = PageNumbers {
            page: 1,
            count: u32::try_from(plan.ranges.len()).unwrap_or(u32::MAX),
            flow,
        };
        if !in_flow || next == numbers || passes >= MAX_PASSES {
            return plan.build(&page, tree, styles, fonts, options, &next);
        }
        numbers = next;
    }
}

/// `options` with these page numbers.
fn with<'a>(options: &LayoutOptions<'a>, numbers: PageNumbers) -> LayoutOptions<'a> {
    LayoutOptions {
        width: options.width,
        height: options.height,
        image_size: options.image_size,
        margins: options.margins,
        numbers,
    }
}

/// How hard a break is to take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    /// Nothing asks to avoid it.
    Allowed,
    /// Something asks to avoid it.
    Avoided,
    /// Inside a box that does not break, taller than a page.
    LastResort,
}

/// A break opportunity.
#[derive(Clone, Debug)]
struct Candidate {
    /// The bottom of the content before it.
    end: f32,
    /// The top of the content after it: the next page starts here.
    start: f32,
    class: Class,
    forced: bool,
    /// The side of the page a forced break goes on to, if it asks for one.
    side: Option<PageSide>,
    /// The tables (by element) whose body it cuts, outermost first: their
    /// `thead` and `tfoot` repeat around it.
    open: Vec<usize>,
}

/// What a break before or after a box asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Edge {
    Auto,
    Avoid,
    Forced,
}

/// A page's side in a spread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PageSide {
    Left,
    Right,
}

impl PageSide {
    fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// The side a break asks for, with recto and verso in a document of this
/// direction.
fn side_of(value: BreakBetween, rtl: bool) -> Option<PageSide> {
    let recto = if rtl { PageSide::Left } else { PageSide::Right };
    match value {
        BreakBetween::Left => Some(PageSide::Left),
        BreakBetween::Right => Some(PageSide::Right),
        BreakBetween::Recto => Some(recto),
        BreakBetween::Verso => Some(recto.other()),
        _ => None,
    }
}

fn edge_of(value: BreakBetween) -> Edge {
    match value {
        BreakBetween::Page
        | BreakBetween::Left
        | BreakBetween::Right
        | BreakBetween::Recto
        | BreakBetween::Verso
        | BreakBetween::All => Edge::Forced,
        BreakBetween::Avoid | BreakBetween::AvoidPage => Edge::Avoid,
        // `column` breaks only columns, and pages have none.
        _ => Edge::Auto,
    }
}

/// A `thead` or `tfoot` that repeats.
#[derive(Clone, Debug)]
struct Repeat {
    /// The row group, as laid out.
    frag: Fragment,
    /// Its collapsed borders, relative to its top.
    borders: Vec<TableBorder>,
}

/// A table that may break, by element.
#[derive(Clone, Debug, Default)]
struct Table {
    head: Option<Repeat>,
    foot: Option<Repeat>,
}

impl Table {
    fn head_height(&self) -> f32 {
        self.head.as_ref().map_or(0.0, |r| r.frag.rect.height)
    }

    fn foot_height(&self) -> f32 {
        self.foot.as_ref().map_or(0.0, |r| r.frag.rect.height)
    }
}

/// One page's slice of the layout.
#[derive(Clone, Debug)]
struct Range {
    /// Where it starts, in the layout.
    a: f32,
    /// Where its content ends; infinite on the last page.
    b: f32,
    /// Tables going on from the page before, outermost first.
    start_open: Vec<usize>,
    /// Tables going on to the next page, outermost first.
    end_open: Vec<usize>,
    /// A page added so the next one is on the side a break asks for: it
    /// holds no content.
    blank: bool,
}

/// Where the pages break.
struct Plan<'p> {
    styles: &'p [ComputedStyle],
    area: Rect,
    ranges: Vec<Range>,
    tables: HashMap<usize, Table>,
}

/// Is `style` out of flow?
fn out_of_flow(style: &ComputedStyle) -> bool {
    matches!(style.position, Position::Absolute | Position::Fixed)
}

fn transformed(style: &ComputedStyle) -> bool {
    let moved = |l: otf_typeset_style::Length| {
        !matches!(l, otf_typeset_style::Length::Px(v) if v == 0.0)
            && !matches!(l, otf_typeset_style::Length::Percent(v) if v == 0.0)
    };
    moved(style.translate.x)
        || moved(style.translate.y)
        || style.rotate != 0.0
        || style.scale.x != 1.0
        || style.scale.y != 1.0
}

/// A box that does not break inside unless it is taller than a page.
fn monolithic(f: &Fragment, style: &ComputedStyle) -> bool {
    matches!(
        style.display,
        Display::TableRow
            | Display::TableHeaderGroup
            | Display::TableFooterGroup
            | Display::InlineBlock
    ) || (style.display == Display::Flex
        && matches!(
            style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        ))
        || matches!(f.content, Content::Image { .. } | Content::Vector { .. })
        || transformed(style)
}

/// Collects break opportunities.
struct Walk<'p> {
    styles: &'p [ComputedStyle],
    /// Whether the document runs right to left (recto is a left page).
    rtl: bool,
    area_h: f32,
    found: Vec<Candidate>,
    tables: HashMap<usize, Table>,
}

impl<'p> Walk<'p> {
    fn style(&self, i: usize) -> &'p ComputedStyle {
        self.styles
            .get(i)
            .unwrap_or_else(|| crate::block::initial_style())
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        end: f32,
        start: f32,
        class: Class,
        forced: bool,
        side: Option<PageSide>,
        open: &[usize],
    ) {
        if end.is_finite() && start.is_finite() {
            self.found.push(Candidate {
                end,
                start,
                class,
                forced,
                side,
                open: open.to_vec(),
            });
        }
    }

    /// What a break before (`first`) or after `f` asks for, with what its
    /// first or last in-flow descendants ask for at the same edge, and the
    /// page side it asks for. Of several sides the latest in the flow wins:
    /// the innermost before a box, the outermost after it.
    fn edge(&self, f: &Fragment, first: bool) -> (Edge, Option<PageSide>) {
        let mut out = Edge::Auto;
        let mut side = None;
        let mut cur = f;
        loop {
            let s = self.style(cur.style);
            let value = if first { s.break_before } else { s.break_after };
            out = out.max(edge_of(value));
            if let Some(this) = side_of(value, self.rtl)
                && (first || side.is_none())
            {
                side = Some(this);
            }
            if monolithic(cur, s) || matches!(cur.content, Content::Text(_)) {
                return (out, side);
            }
            let mut kids = cur
                .children
                .iter()
                .filter(|c| !out_of_flow(self.style(c.style)));
            let next = if first { kids.next() } else { kids.next_back() };
            match next {
                Some(next) => cur = next,
                None => return (out, side),
            }
        }
    }

    /// Opportunities inside `f`, whose top is at `y`.
    fn walk(&mut self, f: &Fragment, y: f32, avoid: bool, resort: bool, open: &[usize]) {
        let style = self.style(f.style);
        let avoid = avoid
            || matches!(
                style.break_inside,
                BreakInside::Avoid | BreakInside::AvoidPage
            );
        let class = |avoided: bool| {
            if resort {
                Class::LastResort
            } else if avoided {
                Class::Avoided
            } else {
                Class::Allowed
            }
        };
        if let Content::Text(t) = &f.content {
            let lines = &t.layout.lines;
            let n = lines.len();
            let (orphans, widows) = (style.orphans as usize, style.widows as usize);
            for i in 1..n {
                let (Some(prev), Some(next)) = (lines.get(i - 1), lines.get(i)) else {
                    continue;
                };
                let end = y + t.y + prev.top + prev.height;
                let start = y + t.y + next.top;
                let avoided = avoid || i < orphans || n - i < widows;
                self.push(end, start, class(avoided), false, None, open);
            }
            // Atoms on the lines go with their lines.
            return;
        }
        let mono = monolithic(f, style);
        if mono && f.rect.height <= self.area_h + 0.5 {
            return;
        }
        let resort = resort || mono;
        let mut inner = open.to_vec();
        let table = match f.node {
            Some(node) if style.display == Display::Table => {
                self.table(f, node);
                inner.push(node);
                true
            }
            _ => false,
        };
        let mut kids: Vec<&Fragment> = f
            .children
            .iter()
            .filter(|c| !out_of_flow(self.style(c.style)))
            .collect();
        for c in &kids {
            self.walk(c, y + c.rect.y, avoid, resort, &inner);
        }
        kids.sort_by(|p, q| p.rect.y.total_cmp(&q.rect.y));
        let mut low = f32::NEG_INFINITY;
        let mut prev: Option<&Fragment> = None;
        for c in kids {
            let top = y + c.rect.y;
            if let Some(p) = prev
                && top >= low - EPS
            {
                let ((after, after_side), (before, before_side)) =
                    (self.edge(p, false), self.edge(c, true));
                let forced = !resort && (after == Edge::Forced || before == Edge::Forced);
                // The box after the break is later in the flow.
                let side = before_side.or(after_side).filter(|_| forced);
                let group = |f: &Fragment, d: Display| self.style(f.style).display == d;
                let avoided = avoid
                    || after == Edge::Avoid
                    || before == Edge::Avoid
                    || (table
                        && (group(p, Display::TableHeaderGroup)
                            || group(c, Display::TableFooterGroup)));
                self.push(low, top, class(avoided), forced, side, &inner);
            }
            low = low.max(top + c.rect.height);
            prev = Some(c);
        }
    }

    /// Notes a table's repeating `thead` and `tfoot`.
    fn table(&mut self, f: &Fragment, node: usize) {
        let borders: &[TableBorder] = match &f.content {
            Content::TableBorders(list) => list,
            _ => &[],
        };
        let display = |c: &Fragment| self.style(c.style).display;
        let repeat = |c: &Fragment| Repeat {
            frag: c.clone(),
            borders: band(borders, c.rect.y, c.rect.y + c.rect.height),
        };
        let head = f
            .children
            .first()
            .filter(|c| display(c) == Display::TableHeaderGroup);
        let foot = f
            .children
            .last()
            .filter(|c| f.children.len() > 1 && display(c) == Display::TableFooterGroup);
        let table = Table {
            head: head.map(repeat),
            foot: foot.map(repeat),
        };
        self.tables.insert(node, table);
    }
}

/// The collapsed borders in the band `y0..y1` of a table, relative to `y0`:
/// vertical lines cut to it, horizontal lines centred in it.
fn band(borders: &[TableBorder], y0: f32, y1: f32) -> Vec<TableBorder> {
    borders
        .iter()
        .filter_map(|b| {
            let (top, bottom) = (b.rect.y, b.rect.y + b.rect.height);
            let mut out = b.clone();
            if b.vertical {
                let (t, e) = (top.max(y0), bottom.min(y1));
                if e - t <= EPS {
                    return None;
                }
                out.rect.y = t - y0;
                out.rect.height = e - t;
            } else {
                let centre = (top + bottom) / 2.0;
                if centre < y0 - EPS || centre > y1 + EPS {
                    return None;
                }
                out.rect.y = top - y0;
            }
            Some(out)
        })
        .collect()
}

/// How far down the flow reaches: the lowest bottom of a box or one inside
/// it, but not inside a box that clips.
fn extent(f: &Fragment, y: f32, styles: &[ComputedStyle]) -> f32 {
    let mut low = y + f.rect.height;
    let clips = styles
        .get(f.style)
        .is_some_and(|s| s.overflow != Overflow::Visible);
    if !clips {
        for c in &f.children {
            low = low.max(extent(c, y + c.rect.y, styles));
        }
    }
    low
}

impl<'p> Plan<'p> {
    /// Chooses the breaks of `root`'s flow (its children but the `fixed`
    /// ones) in pages of `area`.
    fn new(
        root: &Fragment,
        styles: &'p [ComputedStyle],
        area: Rect,
        max_pages: usize,
    ) -> Result<Self, Error> {
        let flow: Vec<&Fragment> = root.children.iter().filter(|c| !c.fixed).collect();
        // The root element's direction sets which side recto is.
        let rtl = flow
            .iter()
            .find(|c| c.node == Some(0))
            .and_then(|c| styles.get(c.style))
            .is_some_and(|s| s.direction == Direction::Rtl);
        let mut walk = Walk {
            styles,
            rtl,
            area_h: area.height,
            found: Vec::new(),
            tables: HashMap::new(),
        };
        let mut bottom = area.y;
        for c in &flow {
            if !out_of_flow(walk.style(c.style)) {
                walk.walk(c, c.rect.y, false, false, &[]);
            }
            bottom = bottom.max(extent(c, c.rect.y, styles));
        }
        // The first page's side. CSS Paged Media 3 §3.3 "Page Progression"
        // (https://drafts.csswg.org/css-page-3/#progression, Editor's Draft
        // of 21 October 2026; the same in the Working Draft of 14 September
        // 2023): "In documents with a left-to-right page progression the
        // first page of the document is a right page, and vice versa." The
        // progression follows the root's inline base direction. And: "To
        // explicitly force a document to begin printing on a left or right
        // page, authors can specify a break-before value that [...]
        // propagates a page break to the root. The UA must suppress the
        // first (empty) page(s) in this case." So a side asked for before
        // the first box (propagated from its first descendants, as `edge`
        // does; CSS Fragmentation 3 §3.1.1) makes the first page that side,
        // with no blank page before it.
        let first_side = flow
            .iter()
            .find(|c| !out_of_flow(walk.style(c.style)))
            .and_then(|c| walk.edge(c, true).1)
            .unwrap_or(if rtl { PageSide::Left } else { PageSide::Right });
        let side_of_page = |k: usize| {
            if k.is_multiple_of(2) {
                first_side
            } else {
                first_side.other()
            }
        };
        let Walk {
            mut found, tables, ..
        } = walk;
        found.sort_by(|p, q| p.end.total_cmp(&q.end));
        let foot = |c: &Candidate| -> f32 {
            c.open
                .iter()
                .filter_map(|n| tables.get(n))
                .map(Table::foot_height)
                .sum()
        };
        if max_pages == 0 {
            return Err(Error::limit_exceeded(Limit::Pages, max_pages));
        }
        let mut ranges = Vec::new();
        let mut a = area.y;
        let mut start_open: Vec<usize> = Vec::new();
        let mut first = 0;
        loop {
            let head: f32 = start_open
                .iter()
                .filter_map(|n| tables.get(n))
                .map(Table::head_height)
                .sum();
            let mut cap = area.height - head;
            if cap < 1.0 {
                // Headers that leave no room do not repeat.
                cap = area.height;
                start_open.clear();
            }
            while found.get(first).is_some_and(|c| c.end <= a + EPS) {
                first += 1;
            }
            let mut best: Option<&Candidate> = None;
            for c in found.iter().skip(first) {
                if c.end - a > cap + EPS {
                    break;
                }
                if c.start <= a + EPS || c.end - a + foot(c) > cap + EPS {
                    continue;
                }
                if c.forced {
                    best = Some(c);
                    break;
                }
                let better = best
                    .is_none_or(|b| c.class < b.class || (c.class == b.class && c.end >= b.end));
                if better {
                    best = Some(c);
                }
            }
            let forced = best.is_some_and(|c| c.forced);
            if !forced && bottom <= a + cap + EPS {
                // The rest fits, and nothing forces a break before.
                ranges.push(Range {
                    a,
                    b: f32::INFINITY,
                    start_open,
                    end_open: Vec::new(),
                    blank: false,
                });
                break;
            }
            let (b, next, end_open, side) = match best {
                Some(c) => (c.end, c.start, c.open.clone(), c.side),
                // Nothing fits: cut at the page's end.
                None => (a + cap, a + cap, Vec::new(), None),
            };
            ranges.push(Range {
                a,
                b,
                start_open,
                end_open: end_open.clone(),
                blank: false,
            });
            if ranges.len() >= max_pages {
                return Err(Error::limit_exceeded(Limit::Pages, max_pages));
            }
            // Pages are counted from 0 here: the next is `ranges.len()`.
            if side.is_some_and(|s| s != side_of_page(ranges.len())) {
                ranges.push(Range {
                    a: next,
                    b: next,
                    start_open: Vec::new(),
                    end_open: Vec::new(),
                    blank: true,
                });
                if ranges.len() >= max_pages {
                    return Err(Error::limit_exceeded(Limit::Pages, max_pages));
                }
            }
            a = next;
            start_open = end_open;
        }
        Ok(Self {
            styles,
            area,
            ranges,
            tables,
        })
    }

    /// The page a point of the layout falls on.
    fn page_of(&self, y: f32) -> usize {
        self.ranges
            .partition_point(|r| r.a <= y + EPS)
            .saturating_sub(1)
    }

    /// The page each `<PageNumber/>` in the flow landed on, and whether the
    /// flow holds any placeholder at all.
    fn numbers(&self, root: &Fragment) -> (Vec<Option<u32>>, bool) {
        let mut flow: Vec<Option<u32>> = Vec::new();
        let mut any = false;
        let mut stack: Vec<(&Fragment, f32)> = root
            .children
            .iter()
            .filter(|c| !c.fixed)
            .map(|c| (c, c.rect.y))
            .collect();
        while let Some((f, y)) = stack.pop() {
            if let Content::Text(t) = &f.content {
                for p in &t.placeholders {
                    any = true;
                    let Some(n) = p.number else { continue };
                    let line = t
                        .layout
                        .lines
                        .iter()
                        .find(|l| l.range.contains(&p.range.start))
                        .or(t.layout.lines.last());
                    let at = y + t.y + line.map_or(0.0, |l| l.top + l.height / 2.0);
                    let page = u32::try_from(self.page_of(at) + 1).unwrap_or(u32::MAX);
                    if flow.len() <= n {
                        flow.resize(n + 1, None);
                    }
                    if let Some(slot) = flow.get_mut(n) {
                        *slot = Some(page);
                    }
                }
            }
            stack.extend(f.children.iter().map(|c| (c, y + c.rect.y)));
        }
        (flow, any)
    }

    /// Cuts the pages out of `page`, adding the `fixed` boxes to each.
    fn build(
        &self,
        page: &crate::Page,
        tree: &Tree,
        styles: &Styles,
        fonts: &Fonts,
        options: &LayoutOptions<'_>,
        numbers: &PageNumbers,
    ) -> Result<Pages, Error> {
        let fixed: Vec<&Fragment> = page.root.children.iter().filter(|c| c.fixed).collect();
        let per_page = fixed.iter().any(|f| has_placeholders(f));
        let count = self.ranges.len();
        let mut pages = Vec::with_capacity(count);
        for (k, range) in self.ranges.iter().enumerate() {
            let slice = Slice::new(self, range, k == 0, k + 1 == count);
            let mut root = Fragment::new(page.root.style, None, page.root.rect);
            let flow = page
                .root
                .children
                .iter()
                .filter(|c| !c.fixed && !range.blank);
            for c in flow {
                if let Some((mut f, top)) = slice.slice(c, c.rect.y, 0.0, false) {
                    f.rect.y = top;
                    root.children.push(f);
                }
            }
            if per_page {
                let numbers = PageNumbers {
                    page: u32::try_from(k + 1).unwrap_or(u32::MAX),
                    count: numbers.count,
                    flow: numbers.flow.clone(),
                };
                let laid = run(tree, styles, fonts, &with(options, numbers), true)?;
                for mut f in laid.root.children {
                    // Static positions come from the full layout.
                    if let Some(orig) = fixed.iter().find(|o| o.node.is_some() && o.node == f.node)
                    {
                        let s = self.style(f.style);
                        if matches!((s.left, s.right), (LengthAuto::Auto, LengthAuto::Auto)) {
                            f.rect.x = orig.rect.x;
                        }
                        if matches!((s.top, s.bottom), (LengthAuto::Auto, LengthAuto::Auto)) {
                            f.rect.y = orig.rect.y;
                        }
                    }
                    root.children.push(f);
                }
            } else {
                root.children.extend(fixed.iter().map(|f| (*f).clone()));
            }
            pages.push(root);
        }
        Ok(Pages {
            width: page.width,
            height: page.height,
            area: page.area,
            styles: page.styles.clone(),
            pages,
        })
    }

    fn style(&self, i: usize) -> &'p ComputedStyle {
        self.styles
            .get(i)
            .unwrap_or_else(|| crate::block::initial_style())
    }
}

/// Whether `f` or a box inside holds a page placeholder.
fn has_placeholders(f: &Fragment) -> bool {
    let mut stack = vec![f];
    while let Some(f) = stack.pop() {
        if matches!(&f.content, Content::Text(t) if !t.placeholders.is_empty()) {
            return true;
        }
        stack.extend(f.children.iter());
    }
    false
}

/// Cuts one page's slice.
struct Slice<'s, 'p> {
    plan: &'s Plan<'p>,
    range: &'s Range,
    /// The layout from here up belongs to this page.
    lo: f32,
    /// The layout from here down belongs to later pages.
    hi: f32,
    first: bool,
    last: bool,
    /// The repeated `thead`s' height at the top.
    head: f32,
}

impl<'s, 'p> Slice<'s, 'p> {
    fn new(plan: &'s Plan<'p>, range: &'s Range, first: bool, last: bool) -> Self {
        let head = range
            .start_open
            .iter()
            .filter_map(|n| plan.tables.get(n))
            .map(Table::head_height)
            .sum();
        Self {
            plan,
            range,
            lo: if first { f32::NEG_INFINITY } else { range.a },
            hi: if last { f32::INFINITY } else { range.b },
            first,
            last,
            head,
        }
    }

    /// A point of the layout on this page.
    fn map(&self, y: f32) -> f32 {
        y - self.range.a + self.plan.area.y + self.head
    }

    /// Where the content before the break ends on the page.
    fn end(&self) -> f32 {
        self.map(self.range.b)
    }

    /// Where table `node`'s repeated `tfoot` goes: after the last row, below
    /// the `tfoot`s of the tables inside it.
    fn foot_y(&self, node: usize) -> f32 {
        let inner: f32 = self
            .range
            .end_open
            .iter()
            .skip_while(|n| **n != node)
            .skip(1)
            .filter_map(|n| self.plan.tables.get(n))
            .map(Table::foot_height)
            .sum();
        self.end() + inner
    }

    /// `f`, whose top is at `y` in the layout, as it shows on this page, and
    /// its top on the page; `None` if it is not on it. `head_above` is the
    /// height of the repeated `thead`s of the tables around it; `in_open` is
    /// whether it is inside a table going on to the next page.
    fn slice(
        &self,
        f: &Fragment,
        y: f32,
        head_above: f32,
        in_open: bool,
    ) -> Option<(Fragment, f32)> {
        let bottom = y + f.rect.height;
        let visible = if f.rect.height <= EPS {
            y >= self.lo - EPS && y < self.hi - EPS
        } else {
            y < self.hi - EPS && bottom > self.lo + EPS
        };
        if !visible {
            return None;
        }
        let style = self.plan.style(f.style);
        let cut_before = !self.first && y < self.lo - EPS;
        let cut_after = !self.last && bottom > self.hi + EPS;
        let table = f.node.filter(|_| style.display == Display::Table);
        let table_info = table.and_then(|n| self.plan.tables.get(&n));
        let starts_open = table.is_some_and(|n| self.range.start_open.contains(&n));
        let ends_open = table.is_some_and(|n| self.range.end_open.contains(&n));
        let top = if cut_before {
            self.plan.area.y + head_above
        } else {
            self.map(y)
        };
        let bottom = if !cut_after {
            self.map(bottom)
        } else if let (true, Some(n), Some(t)) = (ends_open, table, table_info) {
            self.foot_y(n) + t.foot_height()
        } else if in_open {
            self.end()
        } else {
            self.plan.area.y + self.plan.area.height
        };
        // Content placed relative to the box moves by this.
        let delta = self.map(y) - top;
        let mut out = Fragment::new(f.style, f.node, f.rect);
        out.rect.height = (bottom - top).max(0.0);
        out.border = f.border;
        out.padding = f.padding;
        out.positioned = f.positioned;
        out.fixed = f.fixed;
        // The marker is on the item's first line, so on its first page.
        if !cut_before {
            out.marker.clone_from(&f.marker);
        }
        out.cut_before = cut_before || f.cut_before;
        out.cut_after = cut_after || f.cut_after;
        // Where the repeated `thead` and `tfoot` go, relative to the table.
        let head_at = (starts_open && table_info.is_some_and(|t| t.head.is_some()))
            .then_some(self.plan.area.y + head_above - top);
        let foot_at = match (ends_open, table) {
            (true, Some(n)) if table_info.is_some_and(|t| t.foot.is_some()) => {
                Some(self.foot_y(n) - top)
            }
            _ => None,
        };
        out.content = self.content(
            f,
            y,
            top,
            delta,
            out.rect.height,
            head_at,
            foot_at,
            table_info,
        );
        let child_head = head_above
            + if starts_open {
                table_info.map_or(0.0, Table::head_height)
            } else {
                0.0
            };
        let child_open = in_open || ends_open;
        if let (Some(at), Some(head)) = (head_at, table_info.and_then(|t| t.head.as_ref())) {
            let mut copy = head.frag.clone();
            copy.rect.y = at;
            out.children.push(copy);
        }
        for c in &f.children {
            if let Some((mut cf, ctop)) = self.slice(c, y + c.rect.y, child_head, child_open) {
                cf.rect.y = ctop - top;
                out.children.push(cf);
            }
        }
        if let (Some(at), Some(foot)) = (foot_at, table_info.and_then(|t| t.foot.as_ref())) {
            let mut copy = foot.frag.clone();
            copy.rect.y = at;
            out.children.push(copy);
        }
        Some((out, top))
    }

    /// `f`'s content on this page.
    #[allow(clippy::too_many_arguments)]
    fn content(
        &self,
        f: &Fragment,
        y: f32,
        top: f32,
        delta: f32,
        height: f32,
        head_at: Option<f32>,
        foot_at: Option<f32>,
        info: Option<&Table>,
    ) -> Content {
        let clamp = |clip: Rect, height: f32| {
            let t = (clip.y + delta).max(0.0);
            let b = (clip.y + delta + clip.height).min(height);
            Rect::new(clip.x, t, clip.width, (b - t).max(0.0))
        };
        match &f.content {
            Content::Text(t) => {
                let mut t = t.clone();
                let lines = &t.layout.lines;
                let on = |i: &usize| {
                    lines.get(*i).is_some_and(|l| {
                        let centre = y + t.y + l.top + l.height / 2.0;
                        centre >= self.lo && centre < self.hi
                    })
                };
                let first = (0..lines.len()).find(|i| on(i));
                let last = (0..lines.len()).rev().find(|i| on(i));
                t.lines = match (first, last) {
                    (Some(a), Some(b)) => a..b + 1,
                    _ => 0..0,
                };
                t.y += delta;
                Content::Text(t)
            }
            Content::TableBorders(list) => {
                let mut out: Vec<TableBorder> = list
                    .iter()
                    .filter_map(|b| {
                        let (t, e) = (y + b.rect.y, y + b.rect.y + b.rect.height);
                        let mut b = b.clone();
                        if b.vertical {
                            let (t, e) = (t.max(self.lo), e.min(self.hi));
                            if e - t <= EPS {
                                return None;
                            }
                            b.rect.y = self.map(t) - top;
                            b.rect.height = e - t;
                        } else {
                            if e < self.lo - EPS || t > self.hi + EPS {
                                return None;
                            }
                            b.rect.y = self.map(t) - top;
                        }
                        Some(b)
                    })
                    .collect();
                if let Some(t) = info {
                    for (repeat, at) in [(&t.head, head_at), (&t.foot, foot_at)] {
                        if let (Some(r), Some(at)) = (repeat, at) {
                            out.extend(r.borders.iter().cloned().map(|mut b| {
                                b.rect.y += at;
                                b
                            }));
                        }
                    }
                }
                Content::TableBorders(out)
            }
            Content::Image { node, dest, clip } => Content::Image {
                node: *node,
                dest: Rect::new(dest.x, dest.y + delta, dest.width, dest.height),
                clip: clamp(*clip, height),
            },
            Content::Vector { vector, clip } => Content::Vector {
                vector: vector.clone(),
                clip: clamp(*clip, height),
            },
            other => other.clone(),
        }
    }
}
