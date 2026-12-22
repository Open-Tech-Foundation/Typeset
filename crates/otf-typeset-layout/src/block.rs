//! Block layout: sizes, margins (collapsing as CSS collapses them), block
//! children, and absolutely and relatively positioned boxes.
//!
//! Sizes are of the border box throughout: `box-sizing: content-box` sizes
//! have padding and borders added when read ([`definite_box`]).

use std::collections::HashMap;
use std::sync::Arc;

use otf_typeset_style::{
    BoxSizing, ComputedStyle, Direction, Length, LengthAuto, LineHeight, ObjectFit, Overflow,
    Position, Size,
};
use otf_typeset_tree::{Error, NodePath};

use crate::boxtree::{BoxKind, BoxNode, Marker};
use crate::fonts::FontCache;
use crate::fragment::{Content, Fragment, Rect, Sides};
use crate::inline::NormalMetrics;

/// Collapsible margins: the largest positive and the most negative.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Margin {
    pos: f32,
    neg: f32,
}

impl Margin {
    pub(crate) fn of(value: f32) -> Self {
        Self {
            pos: value.max(0.0),
            neg: value.min(0.0),
        }
    }

    pub(crate) fn join(self, other: Self) -> Self {
        Self {
            pos: self.pos.max(other.pos),
            neg: self.neg.min(other.neg),
        }
    }

    pub(crate) fn value(self) -> f32 {
        self.pos + self.neg
    }
}

/// How a parent sizes a child.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sizing {
    /// The border-box width, imposed (flex items).
    pub width: Option<f32>,
    /// The border-box height, imposed (stretched or flexed items).
    pub height: Option<f32>,
    /// With an `auto` width, fit the content rather than fill the line.
    pub shrink: bool,
    /// The box starts a block formatting context: its margins do not
    /// collapse with its children's.
    pub bfc: bool,
    /// Its containing block is right to left: an over-constrained width
    /// takes the slack from the left margin (CSS 2 §10.3.3). Fixed for a
    /// box, so not part of the layout cache's key.
    pub rtl_parent: bool,
}

/// A laid-out box, before its parent places it.
#[derive(Clone)]
pub(crate) struct Laid<'b> {
    /// At (0, 0); the parent moves it.
    pub frag: Fragment,
    /// The used margins.
    pub margin: Sides,
    /// The top margin, joined with any child margin that collapses through
    /// the top edge.
    pub top: Margin,
    /// The bottom margin, likewise.
    pub bottom: Margin,
    /// An empty box whose top and bottom margins collapse together.
    pub through: bool,
    /// The first and last line's baselines from the border box's top.
    pub first_baseline: Option<f32>,
    pub last_baseline: Option<f32>,
    /// Positioned boxes inside it whose containing block is further up. A
    /// parent that keeps the fragment adopts them
    /// ([`Ctx::adopt`]); one that throws it away drops them with it.
    pub pending: Vec<Pending<'b>>,
}

/// What a layout depends on besides the box: its inputs, as bits.
type LayoutKey = (
    usize,
    u32,
    Option<u32>,
    Option<u32>,
    Option<u32>,
    bool,
    bool,
);

/// An absolutely positioned box waiting for its containing block.
#[derive(Clone)]
pub(crate) struct Pending<'b> {
    pub node: &'b BoxNode,
    pub placeholder: usize,
}

pub(crate) struct Ctx<'a, 'b> {
    pub styles: &'a [ComputedStyle],
    /// Each style's language (`lang`), by the same index.
    pub langs: &'a [Option<String>],
    /// Elements that are links or have an `id` (their inline boxes are
    /// kept).
    pub anchors: &'a std::collections::HashSet<usize>,
    pub fonts: FontCache<'a>,
    pub path: NodePath,
    /// Min- and max-content widths by box id.
    pub intrinsic: HashMap<usize, (f32, f32)>,
    /// Positioned boxes found while laying out, one list per box being laid
    /// out, innermost last.
    pub pending: Vec<Vec<Pending<'b>>>,
    /// Layouts done, by box and inputs. A flex container lays an item out
    /// more than once (to measure it, then at its final size); without this
    /// nested containers would cost time exponential in their depth.
    pub laid: HashMap<LayoutKey, Laid<'b>>,
    pub next_placeholder: usize,
    /// Text decorations of the block boxes being laid out, which their
    /// inline content draws (CSS Text Decoration 3 §2).
    pub decorations: Vec<crate::fragment::SpanDecoration>,
}

pub(crate) fn initial_style() -> &'static ComputedStyle {
    static INITIAL: std::sync::OnceLock<ComputedStyle> = std::sync::OnceLock::new();
    INITIAL.get_or_init(ComputedStyle::initial)
}

/// A length against a base for percentages.
pub(crate) fn len(length: Length, base: f32) -> f32 {
    match length {
        Length::Percent(p) => p / 100.0 * base,
        Length::Px(px) => px,
        // `em`, `vw` and `vh` are px after styling; anything left is 0.
        _ => 0.0,
    }
}

fn len_auto(value: LengthAuto, base: f32) -> Option<f32> {
    match value {
        LengthAuto::Auto => None,
        LengthAuto::Length(l) => Some(len(l, base)),
    }
}

/// A size, if definite: px, or a percentage of a known base.
pub(crate) fn definite(size: Size, base: Option<f32>) -> Option<f32> {
    match size {
        Size::Length(Length::Percent(p)) => base.map(|b| p / 100.0 * b),
        Size::Length(l) => Some(len(l, 0.0)),
        _ => None,
    }
}

/// A `width` or `height` (or a minimum or maximum) of a box, if definite, as
/// a border-box size: `floor` is its padding and borders on that axis, which
/// `box-sizing: content-box` leaves out.
pub(crate) fn definite_box(
    style: &ComputedStyle,
    size: Size,
    base: Option<f32>,
    floor: f32,
) -> Option<f32> {
    definite(size, base).map(|v| match style.box_sizing {
        BoxSizing::ContentBox => v + floor,
        BoxSizing::BorderBox => v,
    })
}

pub(crate) fn padding(style: &ComputedStyle, base: f32) -> Sides {
    Sides {
        top: len(style.padding_top, base).max(0.0),
        right: len(style.padding_right, base).max(0.0),
        bottom: len(style.padding_bottom, base).max(0.0),
        left: len(style.padding_left, base).max(0.0),
    }
}

pub(crate) fn border(style: &ComputedStyle) -> Sides {
    use otf_typeset_style::BorderStyle;
    let width = |w: Length, s: BorderStyle| {
        if s == BorderStyle::None {
            0.0
        } else {
            len(w, 0.0).max(0.0)
        }
    };
    Sides {
        top: width(style.border_top_width, style.border_top_style),
        right: width(style.border_right_width, style.border_right_style),
        bottom: width(style.border_bottom_width, style.border_bottom_style),
        left: width(style.border_left_width, style.border_left_style),
    }
}

/// Clamps a border-box size between a min and a max, never below the
/// padding and border.
fn clamp(value: f32, min: Option<f32>, max: Option<f32>, floor: f32) -> f32 {
    let mut v = value;
    if let Some(max) = max {
        v = v.min(max);
    }
    if let Some(min) = min {
        v = v.max(min);
    }
    v.max(floor)
}

impl<'a, 'b> Ctx<'a, 'b> {
    /// A context with nothing laid out yet.
    pub(crate) fn new(
        styles: &'a [ComputedStyle],
        langs: &'a [Option<String>],
        anchors: &'a std::collections::HashSet<usize>,
        fonts: &'a crate::Fonts,
    ) -> Self {
        Self {
            styles,
            langs,
            anchors,
            fonts: FontCache::new(fonts),
            path: NodePath::new(),
            intrinsic: HashMap::new(),
            pending: vec![Vec::new()],
            laid: HashMap::new(),
            next_placeholder: 0,
            decorations: Vec::new(),
        }
    }

    pub(crate) fn style(&self, index: usize) -> &'a ComputedStyle {
        self.styles.get(index).unwrap_or_else(|| initial_style())
    }

    pub(crate) fn lang(&self, index: usize) -> Option<&'a str> {
        self.langs.get(index).and_then(Option::as_deref)
    }

    pub(crate) fn err(&self, e: Error) -> Error {
        if e.path().is_some() {
            e
        } else {
            e.at(&self.path)
        }
    }

    /// Lays out a block-level box in a containing block `avail` wide.
    pub(crate) fn layout(
        &mut self,
        b: &'b BoxNode,
        avail: f32,
        cb_height: Option<f32>,
        sizing: Sizing,
    ) -> Result<Laid<'b>, Error> {
        // The containing block's height reaches a box only through its own
        // percentages; below it, children resolve against the box itself.
        // Dropping it otherwise lets a flex item's passes share layouts.
        let cb_height = if uses_cb_height(self.style(b.style)) {
            cb_height
        } else {
            None
        };
        let key = (
            b.id,
            avail.to_bits(),
            cb_height.map(f32::to_bits),
            sizing.width.map(f32::to_bits),
            sizing.height.map(f32::to_bits),
            sizing.shrink,
            sizing.bfc,
        );
        if let Some(laid) = self.laid.get(&key) {
            return Ok(laid.clone());
        }
        if let Some(segment) = &b.segment {
            self.path.push(segment.clone());
        }
        let decorations = self.decorations.len();
        let style = self.style(b.style);
        for (on, underline) in [
            (style.text_decoration_line.underline, true),
            (style.text_decoration_line.line_through, false),
        ] {
            if on {
                self.decorations.push(crate::fragment::SpanDecoration {
                    underline,
                    style: b.style,
                });
            }
        }
        self.pending.push(Vec::new());
        let result = self.layout_inner(b, avail, cb_height, sizing);
        let found = self.pending.pop().unwrap_or_default();
        let result = result.and_then(|laid| self.resolve(laid, found));
        self.decorations.truncate(decorations);
        let result = result.map_err(|e| self.err(e));
        if b.segment.is_some() {
            self.path.pop();
        }
        let laid = result?;
        self.laid.insert(key, laid.clone());
        Ok(laid)
    }

    /// Places the absolute boxes a positioned box contains; the rest go up.
    fn resolve(&mut self, mut laid: Laid<'b>, found: Vec<Pending<'b>>) -> Result<Laid<'b>, Error> {
        if !laid.frag.positioned {
            laid.pending = found;
            return Ok(laid);
        }
        let (fixed, absolute): (Vec<_>, Vec<_>) = found
            .into_iter()
            .partition(|p| self.style(p.node.style).position == Position::Fixed);
        let b = laid.frag.border;
        let cb = Rect::new(
            b.left,
            b.top,
            (laid.frag.rect.width - b.horizontal()).max(0.0),
            (laid.frag.rect.height - b.vertical()).max(0.0),
        );
        let mut up = fixed;
        up.extend(self.place_absolutes(&mut laid.frag, absolute, cb)?);
        laid.pending = up;
        Ok(laid)
    }

    /// Keeps a laid-out child: its waiting positioned boxes become the
    /// current box's.
    pub(crate) fn adopt(&mut self, pending: Vec<Pending<'b>>) {
        if let Some(list) = self.pending.last_mut() {
            list.extend(pending);
        }
    }

    fn layout_inner(
        &mut self,
        b: &'b BoxNode,
        avail: f32,
        cb_height: Option<f32>,
        sizing: Sizing,
    ) -> Result<Laid<'b>, Error> {
        let style = self.style(b.style);
        let is_table = matches!(b.kind, BoxKind::Table(_));
        let (pad, bord) = self.frame(b, avail);
        let floor_w = pad.horizontal() + bord.horizontal();
        let floor_h = pad.vertical() + bord.vertical();
        let mut margin_l = len_auto(style.margin_left, avail);
        let mut margin_r = len_auto(style.margin_right, avail);
        let margin_t = len_auto(style.margin_top, avail).unwrap_or(0.0);
        let margin_b = len_auto(style.margin_bottom, avail).unwrap_or(0.0);
        let bfc = sizing.bfc
            || b.out_of_flow
            || style.overflow != Overflow::Visible
            || matches!(
                b.kind,
                BoxKind::Flex(_) | BoxKind::Grid(_) | BoxKind::Image { .. }
            );
        let positioned = style.position != Position::Static;

        // Width.
        let min_w = definite_box(style, style.min_width, Some(avail), floor_w);
        let max_w = definite_box(style, style.max_width, Some(avail), floor_w);
        let specified_w = self.size_keyword(b, style.width, avail, floor_w)?;
        let image = match &b.kind {
            BoxKind::Image {
                node,
                width,
                height,
                ..
            } => Some((*node, *width, *height)),
            _ => None,
        };
        let (width, image_height) = if let Some(w) = sizing.width {
            // An image given its width (a flex item) takes the height its
            // ratio gives, unless it has one of its own.
            let h = image.and_then(|(_, iw, ih)| {
                if definite(style.height, cb_height).is_some() || iw <= 0.0 {
                    return None;
                }
                let h = (w - floor_w).max(0.0) * ih / iw + floor_h;
                let min = definite_box(style, style.min_height, cb_height, floor_h);
                let max = definite_box(style, style.max_height, cb_height, floor_h);
                Some(clamp(h, min, max, floor_h))
            });
            (w, h)
        } else if let Some((_, iw, ih)) = image {
            let (w, h) = self.image_size(style, avail, cb_height, iw, ih, floor_w, floor_h);
            (w, Some(h))
        } else if let Some(w) = specified_w {
            // A table is never narrower than its columns' min-content.
            let w = if is_table {
                w.max(self.content_sizes(b)?.0)
            } else {
                w
            };
            (clamp(w, min_w, max_w, floor_w), None)
        } else if sizing.shrink || is_table {
            let (min, max) = self.intrinsic(b)?;
            let fill = avail - margin_l.unwrap_or(0.0) - margin_r.unwrap_or(0.0);
            (clamp(min.max(fill).min(max), min_w, max_w, floor_w), None)
        } else {
            let fill = avail - margin_l.unwrap_or(0.0) - margin_r.unwrap_or(0.0);
            (clamp(fill, min_w, max_w, floor_w), None)
        };
        // Auto margins share what is left (block-level boxes in flow).
        if sizing.width.is_none() && !sizing.shrink {
            let free = avail - width - margin_l.unwrap_or(0.0) - margin_r.unwrap_or(0.0);
            match (margin_l, margin_r) {
                (None, None) => {
                    margin_l = Some((free / 2.0).max(0.0));
                    margin_r = Some((free / 2.0).max(0.0));
                }
                (None, Some(_)) => margin_l = Some(free.max(0.0)),
                (Some(_), None) => margin_r = Some(free),
                // Over-constrained: the end margin gives way.
                (Some(l), Some(_)) if sizing.rtl_parent => margin_l = Some(l + free),
                (Some(_), Some(_)) => {}
            }
        }
        let margin = Sides {
            top: margin_t,
            right: margin_r.unwrap_or(0.0),
            bottom: margin_b,
            left: margin_l.unwrap_or(0.0),
        };
        let content_w = (width - floor_w).max(0.0);

        // Height, when known before the content.
        let min_h = definite_box(style, style.min_height, cb_height, floor_h);
        let max_h = definite_box(style, style.max_height, cb_height, floor_h);
        let known_h = sizing.height.or(image_height).or_else(|| {
            definite_box(style, style.height, cb_height, floor_h)
                .map(|h| clamp(h, min_h, max_h, floor_h))
        });
        let content_h_known = known_h.map(|h| (h - floor_h).max(0.0));

        let mut frag = Fragment::new(b.style, b.node, Rect::new(0.0, 0.0, width, 0.0));
        frag.padding = pad;
        frag.border = bord;
        frag.positioned = positioned;
        let origin = (bord.left + pad.left, bord.top + pad.top);
        let top_open = !bfc && pad.top == 0.0 && bord.top == 0.0;
        let bottom_open = !bfc && pad.bottom == 0.0 && bord.bottom == 0.0 && known_h.is_none();

        let mut top = Margin::of(margin_t);
        let mut bottom = Margin::of(margin_b);
        let mut through = false;
        let (mut first_baseline, mut last_baseline) = (None, None);
        let content_h = match &b.kind {
            BoxKind::Image {
                node,
                width: iw,
                height: ih,
                vector,
            } => {
                let h = known_h.unwrap_or(floor_h) - floor_h;
                let clip = Rect::new(origin.0, origin.1, content_w, h.max(0.0));
                frag.content = match vector {
                    Some(vector) => Content::Vector {
                        vector: Arc::clone(vector),
                        clip,
                    },
                    None => Content::Image {
                        node: *node,
                        dest: fit(style.object_fit, clip, *iw, *ih),
                        clip,
                    },
                };
                h
            }
            BoxKind::Flow(children) => {
                let flow = self.flow(
                    children,
                    content_w,
                    content_h_known,
                    (top_open, bottom_open),
                    style.direction == Direction::Rtl,
                )?;
                for mut child in flow.children {
                    child.shift(origin.0, origin.1);
                    frag.children.push(child);
                }
                if top_open {
                    top = top.join(flow.top);
                }
                if bottom_open {
                    bottom = bottom.join(flow.bottom);
                }
                through = flow.through && top_open && bottom_open && min_h.unwrap_or(0.0) <= 0.0;
                if through {
                    top = top.join(bottom);
                    bottom = top;
                }
                first_baseline = flow.first_baseline.map(|y| y + origin.1);
                last_baseline = flow.last_baseline.map(|y| y + origin.1);
                flow.height
            }
            BoxKind::Inline(items) => {
                let para = self.paragraph(b.style, items, Some(content_w), false)?;
                let h = para.height;
                first_baseline = para.first_baseline.map(|y| y + origin.1);
                last_baseline = para.last_baseline.map(|y| y + origin.1);
                if let Some(mut text) = para.text {
                    text.x += origin.0;
                    text.y += origin.1;
                    frag.content = Content::Text(text);
                }
                for mut child in para.children {
                    child.shift(origin.0, origin.1);
                    frag.children.push(child);
                }
                through = h == 0.0 && top_open && bottom_open && min_h.unwrap_or(0.0) <= 0.0;
                if through {
                    top = top.join(bottom);
                    bottom = top;
                }
                h
            }
            BoxKind::Table(parts) => {
                let table = self.table(b, parts, content_w, content_h_known)?;
                first_baseline = table.baseline.map(|y| y + origin.1);
                last_baseline = first_baseline;
                for mut child in table.children {
                    child.shift(origin.0, origin.1);
                    frag.children.push(child);
                }
                if !table.borders.is_empty() {
                    let mut borders = table.borders;
                    for border in &mut borders {
                        border.rect.x += origin.0;
                        border.rect.y += origin.1;
                    }
                    frag.content = Content::TableBorders(borders);
                }
                table.height
            }
            // Parts are laid out by their table.
            BoxKind::TableGroup(_) | BoxKind::TableRow(_) => 0.0,
            BoxKind::Grid(items) => {
                let grid = self.grid(b, items, content_w, content_h_known)?;
                first_baseline = grid.baseline.map(|y| y + origin.1);
                last_baseline = first_baseline;
                for mut child in grid.children {
                    child.shift(origin.0, origin.1);
                    frag.children.push(child);
                }
                grid.height
            }
            BoxKind::Flex(items) => {
                let flex =
                    self.flex(b, items, content_w, content_h_known, min_h, max_h, floor_h)?;
                first_baseline = flex.baseline.map(|y| y + origin.1);
                last_baseline = first_baseline;
                for mut child in flex.children {
                    child.shift(origin.0, origin.1);
                    frag.children.push(child);
                }
                flex.height
            }
        };
        let mut content_h = content_h;
        if let Some(marker) = &b.marker {
            let baseline = first_baseline.map(|y| y - origin.1);
            let (mark, line) = self.marker(marker, b.style, width, origin, baseline)?;
            frag.marker = Some(Box::new(mark));
            // An empty item is still as tall as its marker's line.
            if let Some((height, baseline)) = line
                && content_h == 0.0
            {
                content_h = height;
                through = false;
                (top, bottom) = (Margin::of(margin_t), Margin::of(margin_b));
                first_baseline = Some(baseline + origin.1);
                last_baseline = first_baseline;
            }
        }
        let height = known_h.unwrap_or_else(|| clamp(content_h + floor_h, min_h, max_h, floor_h));
        frag.rect.height = height;
        Ok(Laid {
            frag,
            margin,
            top,
            bottom,
            through,
            first_baseline,
            last_baseline,
            pending: Vec::new(),
        })
    }

    /// A list item's marker, beside its border box `width` wide, on the
    /// baseline of its first line (`baseline`, from its content's top). With
    /// no line, gives the height and baseline of the line the marker makes.
    #[allow(clippy::type_complexity)]
    fn marker(
        &mut self,
        marker: &'b Marker,
        item: usize,
        width: f32,
        origin: (f32, f32),
        baseline: Option<f32>,
    ) -> Result<(Fragment, Option<(f32, f32)>), Error> {
        let style = self.style(item);
        let rtl = style.direction == Direction::Rtl;
        match marker {
            Marker::Text(b) => {
                let sizing = Sizing {
                    shrink: true,
                    bfc: true,
                    ..Sizing::default()
                };
                // As wide as it needs: it never wraps.
                let laid = self.layout(b, f32::MAX.sqrt(), None, sizing)?;
                let own = laid.first_baseline.unwrap_or(0.0);
                let mut frag = laid.frag;
                // Its suffix's space is the gap to the item. It hangs at the
                // line's end, so the box does not count it.
                let size = crate::inline::font_px(self.style(b.style));
                let gap = crate::inline::space(self.fonts.stack(style, "")?.as_ref(), size);
                frag.rect.x = if rtl {
                    width + gap
                } else {
                    -frag.rect.width - gap
                };
                frag.rect.y = origin.1 + baseline.unwrap_or(own) - own;
                let line = baseline.is_none().then_some((frag.rect.height, own));
                Ok((frag, line))
            }
            Marker::Symbol {
                style: mark,
                hollow,
            } => {
                let size = crate::inline::font_px(style);
                // With no font at all, the metrics of a common one.
                let metrics = if self.fonts.is_empty() {
                    NormalMetrics::new(size * 0.9, size * 0.25, 0.0)
                } else {
                    let stack = self.fonts.stack(style, "")?;
                    crate::inline::normal_metrics(&stack, 0, size)
                };
                let NormalMetrics {
                    ascent, descent, ..
                } = metrics;
                let line = crate::inline::normal_or(style, metrics.line_spacing());
                let own = if style.line_height == LineHeight::Normal {
                    metrics.line_box().0
                } else {
                    (line - ascent - descent) / 2.0 + ascent
                };
                let y = origin.1 + baseline.unwrap_or(own);
                // Chrome's sizes, which are whole pixels from the font's
                // rounded ascent (its `ListMarker` code).
                let offset = (ascent * 2.0 / 3.0).floor();
                let side = ((offset + 1.0) / 2.0).floor();
                let top = (3.0 * (ascent - offset) / 2.0).floor();
                // A circle's line is centred on the disc's edge.
                let grow = if *hollow { 0.5 } else { 0.0 };
                let gap = offset + 7.0 - side;
                let x = if rtl { width + gap } else { -gap - side };
                let mut frag = Fragment::new(
                    *mark,
                    None,
                    Rect::new(
                        x - grow,
                        y - ascent + top - grow,
                        side + 2.0 * grow,
                        side + 2.0 * grow,
                    ),
                );
                if *hollow {
                    frag.border = Sides::all(1.0);
                }
                Ok((frag, baseline.is_none().then_some((line, own))))
            }
        }
    }

    /// `w-min`, `w-max`, `w-fit` and lengths, as a border-box width.
    fn size_keyword(
        &mut self,
        b: &'b BoxNode,
        size: Size,
        avail: f32,
        floor: f32,
    ) -> Result<Option<f32>, Error> {
        Ok(match size {
            Size::MinContent => Some(self.intrinsic(b)?.0),
            Size::MaxContent => Some(self.intrinsic(b)?.1),
            Size::FitContent => {
                let (min, max) = self.intrinsic(b)?;
                Some(min.max(avail).min(max))
            }
            other => definite_box(self.style(b.style), other, Some(avail), floor),
        })
    }

    /// An image's border-box size from its intrinsic size, keeping its
    /// aspect ratio as CSS 2 §10.4 does.
    #[allow(clippy::too_many_arguments)]
    fn image_size(
        &self,
        style: &ComputedStyle,
        avail: f32,
        cb_height: Option<f32>,
        iw: f32,
        ih: f32,
        floor_w: f32,
        floor_h: f32,
    ) -> (f32, f32) {
        let ratio = if ih > 0.0 { iw / ih } else { 1.0 };
        let w_spec =
            definite_box(style, style.width, Some(avail), floor_w).map(|w| (w - floor_w).max(0.0));
        let h_spec =
            definite_box(style, style.height, cb_height, floor_h).map(|h| (h - floor_h).max(0.0));
        let (mut w, mut h) = match (w_spec, h_spec) {
            (Some(w), Some(h)) => (w, h),
            (Some(w), None) => (w, if ratio > 0.0 { w / ratio } else { 0.0 }),
            (None, Some(h)) => (h * ratio, h),
            (None, None) => (iw, ih),
        };
        let max_w = definite_box(style, style.max_width, Some(avail), floor_w)
            .map(|m| (m - floor_w).max(0.0));
        let max_h = definite_box(style, style.max_height, cb_height, floor_h)
            .map(|m| (m - floor_h).max(0.0));
        let min_w = definite_box(style, style.min_width, Some(avail), floor_w)
            .map(|m| (m - floor_w).max(0.0));
        let min_h = definite_box(style, style.min_height, cb_height, floor_h)
            .map(|m| (m - floor_h).max(0.0));
        if let Some(max) = max_w
            && w > max
        {
            w = max;
            if h_spec.is_none() && ratio > 0.0 {
                h = w / ratio;
            }
        }
        if let Some(max) = max_h
            && h > max
        {
            h = max;
            if w_spec.is_none() {
                w = h * ratio;
            }
        }
        if let Some(min) = min_w {
            w = w.max(min);
        }
        if let Some(min) = min_h {
            h = h.max(min);
        }
        (w + floor_w, h + floor_h)
    }

    /// Lays out block-level children from the top of a content box.
    fn flow(
        &mut self,
        children: &'b [BoxNode],
        width: f32,
        height: Option<f32>,
        (top_open, bottom_open): (bool, bool),
        rtl: bool,
    ) -> Result<Flow, Error> {
        let mut out = Flow::default();
        let mut cursor = 0.0f32;
        let mut pending = Margin::default();
        // Margins before any content still collapse with the parent's top.
        let mut at_top = top_open;
        let mut through = true;
        for child in children {
            if child.out_of_flow {
                let id = self.defer(child);
                let mut placeholder = Fragment::new(
                    child.style,
                    None,
                    Rect::new(0.0, cursor + pending.value(), 0.0, 0.0),
                );
                placeholder.content = Content::Placeholder(id);
                out.children.push(placeholder);
                continue;
            }
            let sizing = Sizing {
                rtl_parent: rtl,
                ..Sizing::default()
            };
            let mut laid = self.layout(child, width, height, sizing)?;
            self.adopt(std::mem::take(&mut laid.pending));
            let child_style = self.style(child.style);
            if laid.through {
                pending = pending.join(laid.top);
                if at_top {
                    out.top = out.top.join(laid.top);
                }
                place(
                    &mut laid.frag,
                    laid.margin.left,
                    cursor,
                    child_style,
                    width,
                    height,
                );
                out.children.push(laid.frag);
                continue;
            }
            through = false;
            let y = if at_top {
                out.top = out.top.join(pending).join(laid.top);
                cursor
            } else {
                cursor + pending.join(laid.top).value()
            };
            at_top = false;
            if out.first_baseline.is_none() {
                out.first_baseline = laid.first_baseline.map(|b| b + y);
            }
            if let Some(b) = laid.last_baseline {
                out.last_baseline = Some(b + y);
            }
            cursor = y + laid.frag.rect.height;
            pending = laid.bottom;
            place(
                &mut laid.frag,
                laid.margin.left,
                y,
                child_style,
                width,
                height,
            );
            out.children.push(laid.frag);
        }
        out.through = through;
        if bottom_open && !through {
            out.bottom = pending;
            out.height = cursor;
        } else if through {
            out.height = 0.0;
            out.bottom = pending;
        } else {
            out.height = cursor + pending.value().max(0.0);
        }
        Ok(out)
    }

    /// Queues an absolutely positioned box for its containing block.
    pub(crate) fn defer(&mut self, b: &'b BoxNode) -> usize {
        self.next_placeholder += 1;
        let id = self.next_placeholder;
        if let Some(list) = self.pending.last_mut() {
            list.push(Pending {
                node: b,
                placeholder: id,
            });
        }
        id
    }

    /// Lays out the absolutely positioned boxes whose containing block is
    /// `frag`'s padding box `cb`, and adds them to it. Gives back the `fixed`
    /// boxes found inside them, which belong to the page.
    pub(crate) fn place_absolutes(
        &mut self,
        frag: &mut Fragment,
        list: Vec<Pending<'b>>,
        cb: Rect,
    ) -> Result<Vec<Pending<'b>>, Error> {
        let mut up = Vec::new();
        for pending in list {
            let static_pos =
                take_placeholder(frag, pending.placeholder, 0.0, 0.0).unwrap_or((cb.x, cb.y));
            let b = pending.node;
            let style = self.style(b.style);
            let left = len_auto(style.left, cb.width);
            let right = len_auto(style.right, cb.width);
            let top = len_auto(style.top, cb.height);
            let bottom = len_auto(style.bottom, cb.height);
            let ml = len_auto(style.margin_left, cb.width).unwrap_or(0.0);
            let mr = len_auto(style.margin_right, cb.width).unwrap_or(0.0);
            let mt = len_auto(style.margin_top, cb.width).unwrap_or(0.0);
            let mb = len_auto(style.margin_bottom, cb.width).unwrap_or(0.0);
            let stretch_w = match (left, right, style.width) {
                (Some(l), Some(r), Size::Auto) => Some((cb.width - l - r - ml - mr).max(0.0)),
                _ => None,
            };
            let stretch_h = match (top, bottom, style.height) {
                (Some(t), Some(bm), Size::Auto) => Some((cb.height - t - bm - mt - mb).max(0.0)),
                _ => None,
            };
            let avail = match (left, right) {
                (Some(l), Some(r)) => cb.width - l - r,
                (Some(l), None) => cb.width - l,
                (None, Some(r)) => cb.width - r,
                (None, None) => cb.width - (static_pos.0 - cb.x),
            };
            let sizing = Sizing {
                width: stretch_w,
                height: stretch_h,
                shrink: true,
                bfc: true,
                rtl_parent: false,
            };
            let mut laid = self.layout(b, avail.max(0.0), Some(cb.height), sizing)?;
            up.append(&mut laid.pending);
            let w = laid.frag.rect.width;
            let h = laid.frag.rect.height;
            let x = match (left, right) {
                (Some(l), _) => cb.x + l + ml,
                (None, Some(r)) => cb.x + cb.width - r - mr - w,
                (None, None) => static_pos.0 + ml,
            };
            let y = match (top, bottom) {
                (Some(t), _) => cb.y + t + mt,
                (None, Some(bm)) => cb.y + cb.height - bm - mb - h,
                (None, None) => static_pos.1 + mt,
            };
            laid.frag.rect.x = x;
            laid.frag.rect.y = y;
            laid.frag.positioned = true;
            frag.children.push(laid.frag);
        }
        Ok(up)
    }

    /// Min- and max-content border-box widths: a definite `width`, or the
    /// content's, within `min-width` and `max-width`.
    /// A box's padding and border. A collapsing table has neither: its
    /// outer lines lie wholly inside its box, as Chrome and Firefox draw
    /// them (CSS 2 §17.6.2 puts half outside). Its cells keep their padding
    /// but have no border, their lines standing between them.
    pub(crate) fn frame(&self, b: &BoxNode, base: f32) -> (Sides, Sides) {
        let style = self.style(b.style);
        if !self.collapsed(b) {
            return (padding(style, base), border(style));
        }
        if matches!(b.kind, BoxKind::Table(_)) {
            (Sides::default(), Sides::default())
        } else {
            (padding(style, base), Sides::default())
        }
    }

    pub(crate) fn intrinsic(&mut self, b: &'b BoxNode) -> Result<(f32, f32), Error> {
        let style = self.style(b.style);
        let (pad, bord) = self.frame(b, 0.0);
        let floor = pad.horizontal() + bord.horizontal();
        let min_w = definite_box(style, style.min_width, None, floor);
        let max_w = definite_box(style, style.max_width, None, floor);
        if let Some(w) = definite_box(style, style.width, None, floor) {
            let w = clamp(w, min_w, max_w, floor);
            return Ok((w, w));
        }
        let (min, max) = self.content_sizes(b)?;
        Ok((clamp(min, min_w, max_w, 0.0), clamp(max, min_w, max_w, 0.0)))
    }

    /// Min- and max-content border-box widths of the content alone: what
    /// the box's own `width` would be if it were `auto`.
    pub(crate) fn content_sizes(&mut self, b: &'b BoxNode) -> Result<(f32, f32), Error> {
        if let Some(&sizes) = self.intrinsic.get(&b.id) {
            return Ok(sizes);
        }
        let style = self.style(b.style);
        let (pad, bord) = self.frame(b, 0.0);
        let extra = pad.horizontal() + bord.horizontal();
        let (min, max) = match &b.kind {
            BoxKind::Image { width, height, .. } => {
                let ratio = if *height > 0.0 { width / height } else { 1.0 };
                let floor_h = pad.vertical() + bord.vertical();
                let w = definite_box(style, style.height, None, floor_h)
                    .map_or(*width, |h| (h - floor_h).max(0.0) * ratio);
                (w, w)
            }
            BoxKind::Flow(children) => {
                let (mut min, mut max) = (0.0f32, 0.0f32);
                for child in children.iter().filter(|c| !c.out_of_flow) {
                    let (cmin, cmax) = self.intrinsic(child)?;
                    let cs = self.style(child.style);
                    let m = len_auto(cs.margin_left, 0.0).unwrap_or(0.0)
                        + len_auto(cs.margin_right, 0.0).unwrap_or(0.0);
                    min = min.max(cmin + m);
                    max = max.max(cmax + m);
                }
                (min, max)
            }
            BoxKind::Inline(items) => {
                let min = self.paragraph(b.style, items, Some(0.0), true)?.width;
                let max = self.paragraph(b.style, items, None, true)?.width;
                (min, max.max(min))
            }
            BoxKind::Flex(items) => self.flex_intrinsic(b, items)?,
            BoxKind::Grid(items) => self.grid_intrinsic(b, items)?,
            BoxKind::Table(parts) => self.table_intrinsic(b, parts)?,
            BoxKind::TableGroup(_) | BoxKind::TableRow(_) => (0.0, 0.0),
        };
        let sizes = (min + extra, max + extra);
        self.intrinsic.insert(b.id, sizes);
        Ok(sizes)
    }
}

/// Whether a box's layout reads its containing block's height: through a
/// percentage height, min or max height, or relative offset.
fn uses_cb_height(style: &ComputedStyle) -> bool {
    let size = |s: Size| matches!(s, Size::Length(Length::Percent(_)));
    let offset = |o: LengthAuto| matches!(o, LengthAuto::Length(Length::Percent(_)));
    size(style.height)
        || size(style.min_height)
        || size(style.max_height)
        || (style.position == Position::Relative && (offset(style.top) || offset(style.bottom)))
}

/// Block children, laid out.
#[derive(Default)]
struct Flow {
    children: Vec<Fragment>,
    height: f32,
    top: Margin,
    bottom: Margin,
    through: bool,
    first_baseline: Option<f32>,
    last_baseline: Option<f32>,
}

/// Puts a child at its place in its parent's content box, then shifts it
/// by its relative offset.
pub(crate) fn place(
    frag: &mut Fragment,
    x: f32,
    y: f32,
    style: &ComputedStyle,
    cb_w: f32,
    cb_h: Option<f32>,
) {
    frag.rect.x = x;
    frag.rect.y = y;
    let (dx, dy) = relative_offset(style, cb_w, cb_h);
    frag.shift(dx, dy);
}

/// A `relative` box's offset.
pub(crate) fn relative_offset(style: &ComputedStyle, cb_w: f32, cb_h: Option<f32>) -> (f32, f32) {
    if style.position != Position::Relative {
        return (0.0, 0.0);
    }
    let h = cb_h.unwrap_or(0.0);
    let dx = match (len_auto(style.left, cb_w), len_auto(style.right, cb_w)) {
        (Some(l), _) => l,
        (None, Some(r)) => -r,
        _ => 0.0,
    };
    let dy = match (len_auto(style.top, h), len_auto(style.bottom, h)) {
        (Some(t), _) => t,
        (None, Some(b)) => -b,
        _ => 0.0,
    };
    (dx, dy)
}

/// Finds and removes a placeholder, giving its position relative to `frag`.
fn take_placeholder(frag: &mut Fragment, id: usize, dx: f32, dy: f32) -> Option<(f32, f32)> {
    let index = frag
        .children
        .iter()
        .position(|c| matches!(c.content, Content::Placeholder(p) if p == id));
    if let Some(i) = index {
        let child = frag.children.remove(i);
        return Some((dx + child.rect.x, dy + child.rect.y));
    }
    for child in &mut frag.children {
        let (x, y) = (child.rect.x, child.rect.y);
        if let Some(found) = take_placeholder(child, id, dx + x, dy + y) {
            return Some(found);
        }
    }
    None
}

/// Where an image's pixels go in its content box, by `object-fit`.
fn fit(fit: ObjectFit, clip: Rect, iw: f32, ih: f32) -> Rect {
    if iw <= 0.0 || ih <= 0.0 || clip.width <= 0.0 || clip.height <= 0.0 {
        return clip;
    }
    let scale = match fit {
        ObjectFit::Contain => (clip.width / iw).min(clip.height / ih),
        ObjectFit::Cover => (clip.width / iw).max(clip.height / ih),
        _ => return clip,
    };
    let (w, h) = (iw * scale, ih * scale);
    Rect::new(
        clip.x + (clip.width - w) / 2.0,
        clip.y + (clip.height - h) / 2.0,
        w,
        h,
    )
}
