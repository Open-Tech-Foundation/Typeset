//! Flex layout (CSS Flexbox 1 §9): base sizes, lines, flexible lengths,
//! stretching, and alignment on both axes.

use otf_typeset_style::{
    ComputedStyle, ContentAlign, Direction, FlexDirection, FlexWrap, ItemAlign, LengthAuto,
    Overflow, SelfAlign, Size,
};
use otf_typeset_tree::Error;

use crate::block::{Ctx, Sizing, definite_box, len, place};
use crate::boxtree::BoxNode;
use crate::fragment::{Content, Fragment, Rect};

pub(crate) struct FlexOut {
    pub children: Vec<Fragment>,
    /// The content box height.
    pub height: f32,
    pub baseline: Option<f32>,
}

struct Item<'b> {
    node: &'b BoxNode,
    /// Margins: main start, main end, cross start, cross end; `None` is auto.
    margins: [Option<f32>; 4],
    base: f32,
    hypothetical: f32,
    min: f32,
    max: f32,
    grow: f32,
    shrink: f32,
    /// The resolved main size.
    main: f32,
    frozen: bool,
    /// Laid out at its main size.
    frag: Option<Fragment>,
    /// Positioned boxes inside it, waiting for a containing block above.
    pending: Vec<crate::block::Pending<'b>>,
    cross: f32,
    baseline: Option<f32>,
}

impl Item<'_> {
    fn main_margins(&self) -> f32 {
        self.margins[0].unwrap_or(0.0) + self.margins[1].unwrap_or(0.0)
    }

    fn cross_margins(&self) -> f32 {
        self.margins[2].unwrap_or(0.0) + self.margins[3].unwrap_or(0.0)
    }
}

pub(crate) fn margin(value: LengthAuto, base: f32) -> Option<f32> {
    match value {
        LengthAuto::Auto => None,
        LengthAuto::Length(l) => Some(len(l, base)),
    }
}

pub(crate) fn align_self(item: &ComputedStyle, container: &ComputedStyle) -> ItemAlign {
    let align = match item.align_self {
        SelfAlign::Auto => container.align_items,
        SelfAlign::Item(a) => a,
    };
    if align == ItemAlign::Normal {
        ItemAlign::Stretch
    } else {
        align
    }
}

impl<'a, 'b> Ctx<'a, 'b> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn flex(
        &mut self,
        b: &'b BoxNode,
        nodes: &'b [BoxNode],
        width: f32,
        height: Option<f32>,
        min_h: Option<f32>,
        max_h: Option<f32>,
        floor_h: f32,
    ) -> Result<FlexOut, Error> {
        let style = self.style(b.style);
        let Axes {
            row,
            main_flip: reverse,
            cross_flip: wrap_reverse,
        } = Axes::of(style);
        let wrap = style.flex_wrap != FlexWrap::Nowrap;
        let main_avail = if row { Some(width) } else { height };
        let cross_avail = if row { height } else { Some(width) };
        let main_gap = len(
            if row { style.column_gap } else { style.row_gap },
            main_avail.unwrap_or(0.0),
        );
        let cross_gap = len(
            if row { style.row_gap } else { style.column_gap },
            cross_avail.unwrap_or(0.0),
        );

        let mut children = Vec::new();
        let mut items: Vec<Item<'b>> = Vec::new();
        for node in nodes {
            if node.out_of_flow {
                let id = self.defer(node);
                let mut placeholder = Fragment::new(node.style, None, Rect::default());
                placeholder.content = Content::Placeholder(id);
                children.push(placeholder);
                continue;
            }
            items.push(self.flex_item(node, style, row, width, height, main_avail)?);
        }

        // Lines.
        let mut lines: Vec<std::ops::Range<usize>> = Vec::new();
        let mut start = 0;
        let mut used = 0.0f32;
        for (i, item) in items.iter().enumerate() {
            let outer = item.hypothetical + item.main_margins();
            let next = if i == start {
                outer
            } else {
                used + main_gap + outer
            };
            if wrap && i > start && main_avail.is_some_and(|avail| next > avail + 0.01) {
                lines.push(start..i);
                start = i;
                used = outer;
            } else {
                used = next;
            }
        }
        if start < items.len() || items.is_empty() {
            lines.push(start..items.len());
        }

        // Flexible lengths, then each item laid out at its main size.
        for line in &lines {
            let slice = items.get_mut(line.clone()).unwrap_or_default();
            resolve_flexible(slice, main_avail, main_gap);
        }
        for item in &mut items {
            self.flex_layout_item(item, style, row, width, height, None)?;
        }

        // Cross sizes of lines.
        let single = !wrap;
        let mut line_cross: Vec<f32> = lines
            .iter()
            .map(|line| {
                let items = items.get(line.clone()).unwrap_or_default();
                let max_baseline = items
                    .iter()
                    .filter(|i| {
                        align_self(self.style(i.node.style), style) == ItemAlign::Baseline && row
                    })
                    .filter_map(|i| i.baseline.map(|b| b + i.margins[2].unwrap_or(0.0)))
                    .fold(None::<f32>, |m, b| Some(m.map_or(b, |m| m.max(b))));
                items
                    .iter()
                    .map(|i| {
                        let outer = i.cross + i.cross_margins();
                        match (max_baseline, i.baseline) {
                            (Some(mb), Some(b))
                                if align_self(self.style(i.node.style), style)
                                    == ItemAlign::Baseline =>
                            {
                                outer + mb - (b + i.margins[2].unwrap_or(0.0))
                            }
                            _ => outer,
                        }
                    })
                    .fold(0.0, f32::max)
            })
            .collect();
        let container_cross = |line_cross: &[f32]| -> f32 {
            line_cross.iter().sum::<f32>() + cross_gap * line_cross.len().saturating_sub(1) as f32
        };
        // The container's cross size when it is not given: its lines, then
        // its min and max.
        let cross_size = match cross_avail {
            Some(c) => c,
            None => {
                let content = container_cross(&line_cross);
                if row {
                    let min = min_h.map(|m| (m - floor_h).max(0.0));
                    let max = max_h.map(|m| (m - floor_h).max(0.0));
                    let mut c = content;
                    if let Some(max) = max {
                        c = c.min(max);
                    }
                    if let Some(min) = min {
                        c = c.max(min);
                    }
                    c
                } else {
                    content
                }
            }
        };
        if single && let Some(only) = line_cross.first_mut() {
            *only = cross_size;
        }
        // align-content: share the free cross space among lines.
        let mut line_offsets = vec![0.0f32; lines.len()];
        if !single {
            let free = cross_size - container_cross(&line_cross);
            let n = lines.len() as f32;
            let (mut lead, mut between) = (0.0, 0.0);
            match style.align_content {
                ContentAlign::End => lead = free,
                ContentAlign::Center => lead = free / 2.0,
                ContentAlign::SpaceBetween if n > 1.0 => between = free.max(0.0) / (n - 1.0),
                ContentAlign::SpaceAround => {
                    between = free.max(0.0) / n;
                    lead = between / 2.0;
                }
                ContentAlign::SpaceEvenly => {
                    between = free.max(0.0) / (n + 1.0);
                    lead = between;
                }
                ContentAlign::Normal | ContentAlign::Stretch if free > 0.0 => {
                    for c in &mut line_cross {
                        *c += free / n;
                    }
                }
                _ => {}
            }
            let mut y = lead;
            for (offset, c) in line_offsets.iter_mut().zip(&line_cross) {
                *offset = y;
                y += c + cross_gap + between;
            }
        }

        // Stretch, then place.
        let mut baseline = None;
        for (li, line) in lines.iter().enumerate() {
            let lc = line_cross.get(li).copied().unwrap_or(0.0);
            let lo = line_offsets.get(li).copied().unwrap_or(0.0);
            for item in items.get_mut(line.clone()).unwrap_or_default() {
                let item_style = self.style(item.node.style);
                let auto_cross = item.margins[2].is_none() || item.margins[3].is_none();
                let cross_auto = if row {
                    item_style.height == Size::Auto
                } else {
                    item_style.width == Size::Auto
                };
                if align_self(item_style, style) == ItemAlign::Stretch && cross_auto && !auto_cross
                {
                    let target = (lc - item.cross_margins()).max(0.0);
                    if (target - item.cross).abs() > 0.01 {
                        self.flex_layout_item(item, style, row, width, height, Some(target))?;
                    }
                }
            }
            let slice = items.get(line.clone()).unwrap_or_default();
            let max_baseline = slice
                .iter()
                .filter(|i| {
                    align_self(self.style(i.node.style), style) == ItemAlign::Baseline && row
                })
                .filter_map(|i| i.baseline.map(|b| b + i.margins[2].unwrap_or(0.0)))
                .fold(None::<f32>, |m, b| Some(m.map_or(b, |m| m.max(b))));

            // Main axis.
            let main_size = main_avail.unwrap_or_else(|| {
                slice.iter().map(|i| i.main + i.main_margins()).sum::<f32>()
                    + main_gap * slice.len().saturating_sub(1) as f32
            });
            let used: f32 = slice.iter().map(|i| i.main + i.main_margins()).sum::<f32>()
                + main_gap * slice.len().saturating_sub(1) as f32;
            let free = main_size - used;
            let autos = slice
                .iter()
                .map(|i| usize::from(i.margins[0].is_none()) + usize::from(i.margins[1].is_none()))
                .sum::<usize>();
            let n = slice.len() as f32;
            let (mut lead, mut between) = (0.0f32, 0.0f32);
            let per_auto = if autos > 0 && free > 0.0 {
                free / autos as f32
            } else {
                0.0
            };
            if autos == 0 {
                match style.justify_content {
                    ContentAlign::End => lead = free,
                    ContentAlign::Center => lead = free / 2.0,
                    ContentAlign::SpaceBetween if n > 1.0 => between = free.max(0.0) / (n - 1.0),
                    ContentAlign::SpaceAround => {
                        between = free.max(0.0) / n;
                        lead = between / 2.0;
                    }
                    ContentAlign::SpaceEvenly => {
                        between = free.max(0.0) / (n + 1.0);
                        lead = between;
                    }
                    _ => {}
                }
            }
            let mut pos = lead;
            let count = slice.len();
            for (k, item) in items
                .get_mut(line.clone())
                .unwrap_or_default()
                .iter_mut()
                .enumerate()
            {
                let m0 = item.margins[0].unwrap_or(per_auto);
                let m1 = item.margins[1].unwrap_or(per_auto);
                let main_pos = pos + m0;
                pos = main_pos
                    + item.main
                    + m1
                    + if k + 1 < count {
                        main_gap + between
                    } else {
                        0.0
                    };
                let main_pos = if reverse {
                    main_size - main_pos - item.main
                } else {
                    main_pos
                };

                // Cross axis.
                let item_style = self.style(item.node.style);
                let outer = item.cross + item.cross_margins();
                let c0 = item.margins[2];
                let c1 = item.margins[3];
                let cross_pos = match (c0, c1) {
                    (None, None) => (lc - item.cross) / 2.0,
                    (None, Some(m)) => lc - item.cross - m,
                    (Some(m), None) => m,
                    (Some(m), Some(_)) => {
                        m + match align_self(item_style, style) {
                            ItemAlign::End => lc - outer,
                            ItemAlign::Center => (lc - outer) / 2.0,
                            ItemAlign::Baseline => match (max_baseline, item.baseline) {
                                (Some(mb), Some(bl)) => mb - (bl + m),
                                _ => 0.0,
                            },
                            _ => 0.0,
                        }
                    }
                };
                let cross_pos = lo + cross_pos;
                let total_cross = cross_size;
                let cross_pos = if wrap_reverse {
                    total_cross - cross_pos - item.cross
                } else {
                    cross_pos
                };
                let (x, y) = if row {
                    (main_pos, cross_pos)
                } else {
                    (cross_pos, main_pos)
                };
                if let Some(mut frag) = item.frag.take() {
                    self.adopt(std::mem::take(&mut item.pending));
                    place(&mut frag, x, y, item_style, width, height);
                    if baseline.is_none() {
                        baseline = item.baseline.map(|b| b + y);
                    }
                    children.push(frag);
                }
            }
        }
        let content_height = if row {
            cross_size
        } else {
            match height {
                Some(h) => h,
                None => lines
                    .iter()
                    .map(|line| {
                        let slice = items.get(line.clone()).unwrap_or_default();
                        slice.iter().map(|i| i.main + i.main_margins()).sum::<f32>()
                            + main_gap * slice.len().saturating_sub(1) as f32
                    })
                    .fold(0.0, f32::max),
            }
        };
        Ok(FlexOut {
            children,
            height: content_height,
            baseline,
        })
    }

    /// An item's base and hypothetical main sizes, and its limits.
    fn flex_item(
        &mut self,
        node: &'b BoxNode,
        container: &ComputedStyle,
        row: bool,
        width: f32,
        height: Option<f32>,
        main_avail: Option<f32>,
    ) -> Result<Item<'b>, Error> {
        let axes = Axes::of(container);
        let style = self.style(node.style);
        let (left, right) = (
            margin(style.margin_left, width),
            margin(style.margin_right, width),
        );
        let (top, bottom) = (
            margin(style.margin_top, width),
            margin(style.margin_bottom, width),
        );
        // Main start, main end, cross start, cross end: the physical sides
        // the axes start from.
        let (inline, block) = if (axes.row && axes.main_flip) || (!axes.row && axes.cross_flip) {
            ([right, left], [top, bottom])
        } else {
            ([left, right], [top, bottom])
        };
        let block = if (!axes.row && axes.main_flip) || (axes.row && axes.cross_flip) {
            [block[1], block[0]]
        } else {
            block
        };
        let margins = if axes.row {
            [inline[0], inline[1], block[0], block[1]]
        } else {
            [block[0], block[1], inline[0], inline[1]]
        };
        let (main_size, min_size, max_size) = if row {
            (style.width, style.min_width, style.max_width)
        } else {
            (style.height, style.min_height, style.max_height)
        };
        let floor = {
            let (pad, bord) = self.frame(node, width);
            if row {
                pad.horizontal() + bord.horizontal()
            } else {
                pad.vertical() + bord.vertical()
            }
        };
        let size = |s: Size| definite_box(style, s, main_avail, floor);
        let basis = match style.flex_basis {
            Size::Auto => main_size,
            other => other,
        };
        let content = |ctx: &mut Self| -> Result<f32, Error> {
            if row {
                Ok(ctx.intrinsic(node)?.1)
            } else {
                let cross = ctx.column_cross(node, style, container, width);
                let laid = ctx.layout(node, width, height, cross)?;
                Ok(laid.frag.rect.height)
            }
        };
        let base = match size(basis) {
            Some(b) => b,
            None => content(self)?,
        };
        let min = match size(min_size) {
            Some(m) => m,
            None if style.overflow == Overflow::Visible && min_size == Size::Auto => {
                // The automatic minimum size: the content's minimum, no
                // larger than a definite size.
                // (CSS Flexbox §4.5: the content size suggestion, capped by
                // the specified size and the maximum.)
                let content_min = if row {
                    let (min, _) = self.content_sizes(node)?;
                    size(style.max_width).map_or(min, |m| min.min(m))
                } else {
                    content(self)?
                };
                match size(main_size) {
                    Some(s) => content_min.min(s),
                    None => content_min,
                }
            }
            None => 0.0,
        };
        let max = size(max_size).unwrap_or(f32::INFINITY);
        let hypothetical = base.min(max).max(min);
        Ok(Item {
            node,
            margins,
            base,
            hypothetical,
            min,
            max,
            grow: style.flex_grow,
            shrink: style.flex_shrink,
            main: hypothetical,
            frozen: false,
            frag: None,
            pending: Vec::new(),
            cross: 0.0,
            baseline: None,
        })
    }

    /// How a column item is sized across: stretched to the container, or
    /// fitted to its content.
    fn column_cross(
        &self,
        node: &BoxNode,
        style: &ComputedStyle,
        container: &ComputedStyle,
        width: f32,
    ) -> Sizing {
        let stretch = align_self(style, container) == ItemAlign::Stretch
            && style.width == Size::Auto
            && !matches!(style.margin_left, LengthAuto::Auto)
            && !matches!(style.margin_right, LengthAuto::Auto);
        let _ = node;
        if stretch {
            let m = margin(style.margin_left, width).unwrap_or(0.0)
                + margin(style.margin_right, width).unwrap_or(0.0);
            Sizing {
                width: Some((width - m).max(0.0)),
                bfc: true,
                ..Sizing::default()
            }
        } else {
            Sizing {
                shrink: true,
                bfc: true,
                ..Sizing::default()
            }
        }
    }

    /// Lays an item out at its main size, and across at `cross` if given.
    fn flex_layout_item(
        &mut self,
        item: &mut Item<'b>,
        container: &ComputedStyle,
        row: bool,
        width: f32,
        height: Option<f32>,
        cross: Option<f32>,
    ) -> Result<(), Error> {
        let style = self.style(item.node.style);
        let sizing = if row {
            Sizing {
                width: Some(item.main),
                height: cross,
                bfc: true,
                ..Sizing::default()
            }
        } else {
            let mut s = self.column_cross(item.node, style, container, width);
            if let Some(c) = cross {
                s.width = Some(c);
                s.shrink = false;
            }
            s.height = Some(item.main);
            s
        };
        let mut laid = self.layout(item.node, width, if row { cross } else { height }, sizing)?;
        item.pending = std::mem::take(&mut laid.pending);
        item.cross = if row {
            laid.frag.rect.height
        } else {
            laid.frag.rect.width
        };
        item.baseline = laid.first_baseline;
        item.frag = Some(laid.frag);
        Ok(())
    }

    /// Min- and max-content widths of a flex container's content.
    pub(crate) fn flex_intrinsic(
        &mut self,
        b: &'b BoxNode,
        nodes: &'b [BoxNode],
    ) -> Result<(f32, f32), Error> {
        let style = self.style(b.style);
        let row = matches!(
            style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        );
        let wrap = style.flex_wrap != FlexWrap::Nowrap;
        let gap = len(style.column_gap, 0.0);
        let (mut min, mut max) = (0.0f32, 0.0f32);
        let mut count = 0;
        for node in nodes.iter().filter(|n| !n.out_of_flow) {
            let (cmin, cmax) = self.intrinsic(node)?;
            let s = self.style(node.style);
            let m = margin(s.margin_left, 0.0).unwrap_or(0.0)
                + margin(s.margin_right, 0.0).unwrap_or(0.0);
            if row {
                max += cmax + m;
                if wrap {
                    min = min.max(cmin + m);
                } else {
                    min += cmin + m;
                }
            } else {
                min = min.max(cmin + m);
                max = max.max(cmax + m);
            }
            count += 1;
        }
        if row && count > 1 {
            let gaps = gap * (count - 1) as f32;
            max += gaps;
            if !wrap {
                min += gaps;
            }
        }
        Ok((min, max))
    }
}

/// CSS Flexbox §9.7: grow or shrink a line's items into its free space.
fn resolve_flexible(items: &mut [Item<'_>], avail: Option<f32>, gap: f32) {
    let Some(avail) = avail else {
        for item in items.iter_mut() {
            item.main = item.hypothetical;
        }
        return;
    };
    let gaps = gap * items.len().saturating_sub(1) as f32;
    let sum: f32 = items
        .iter()
        .map(|i| i.hypothetical + i.main_margins())
        .sum::<f32>()
        + gaps;
    let growing = sum < avail;
    for item in items.iter_mut() {
        item.main = item.hypothetical;
        let factor = if growing { item.grow } else { item.shrink };
        item.frozen = factor == 0.0
            || (growing && item.base > item.hypothetical)
            || (!growing && item.base < item.hypothetical);
    }
    let initial_free = avail
        - items
            .iter()
            .map(|i| i.main_margins() + if i.frozen { i.main } else { i.base })
            .sum::<f32>()
        - gaps;
    for _ in 0..=items.len() {
        if items.iter().all(|i| i.frozen) {
            break;
        }
        let mut free = avail
            - items
                .iter()
                .map(|i| i.main_margins() + if i.frozen { i.main } else { i.base })
                .sum::<f32>()
            - gaps;
        let factors: f32 = items
            .iter()
            .filter(|i| !i.frozen)
            .map(|i| if growing { i.grow } else { i.shrink })
            .sum();
        if factors < 1.0 {
            let scaled = initial_free * factors;
            if scaled.abs() < free.abs() {
                free = scaled;
            }
        }
        let scaled_shrink: f32 = items
            .iter()
            .filter(|i| !i.frozen)
            .map(|i| i.shrink * i.base)
            .sum();
        let mut violation = 0.0f32;
        for item in items.iter_mut().filter(|i| !i.frozen) {
            let target = if growing {
                if factors > 0.0 {
                    item.base + free * item.grow / factors
                } else {
                    item.base
                }
            } else if scaled_shrink > 0.0 {
                item.base + free * (item.shrink * item.base) / scaled_shrink
            } else {
                item.base
            };
            let clamped = target.min(item.max).max(item.min).max(0.0);
            violation += clamped - target;
            item.main = clamped;
        }
        for item in items.iter_mut().filter(|i| !i.frozen) {
            let target_clamped_min =
                item.main >= item.min && item.main > item.base && violation < 0.0;
            let freeze = if violation == 0.0 {
                true
            } else if violation > 0.0 {
                item.main <= item.min + 0.001
            } else {
                item.main >= item.max - 0.001 || target_clamped_min && item.main >= item.max
            };
            if freeze {
                item.frozen = true;
            }
        }
    }
}

/// A flex container's axes (CSS Flexbox §2): whether the main axis is
/// horizontal, and whether each axis runs against the physical direction
/// (right to left, or bottom to top).
#[derive(Clone, Copy)]
struct Axes {
    row: bool,
    main_flip: bool,
    cross_flip: bool,
}

impl Axes {
    fn of(style: &ComputedStyle) -> Self {
        let row = matches!(
            style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        );
        let reverse = matches!(
            style.flex_direction,
            FlexDirection::RowReverse | FlexDirection::ColumnReverse
        );
        let wrap_reverse = style.flex_wrap == FlexWrap::WrapReverse;
        // The inline axis runs right to left in `rtl`.
        let rtl = style.direction == Direction::Rtl;
        Self {
            row,
            main_flip: reverse ^ (row && rtl),
            cross_flip: wrap_reverse ^ (!row && rtl),
        }
    }
}
