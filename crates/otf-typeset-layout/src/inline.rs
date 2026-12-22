//! Inline layout: one paragraph of text, inline boxes and atomic inlines,
//! set by Fonts' rich-text layout.

use std::rc::Rc;

use otf_fonts::{
    Align, Atom, BaselineShift, Direction, EdgeSide, InlineEdge, LayoutOptions,
    LineHeight as FontLineHeight, Span, SpanStyle, WordBreak as FontWordBreak, layout_spans,
};
use otf_typeset_style::{
    ComputedStyle, Direction as CssDirection, Length, LineClamp, LineHeight, Overflow,
    OverflowWrap, TextAlign, TextOverflow, TextTransform, VerticalAlign, WhiteSpace, WordBreak,
};
use otf_typeset_tree::Error;

use crate::block::{Ctx, Sizing, border, len, padding};
use crate::boxtree::{BoxKind, InlineItem, Slot};
use crate::fonts::Stack;
use crate::fragment::{
    Content, Fragment, InlineBox, InlinePiece, Placeholder, Rect, SpanDecoration, Text, TextSpan,
};

const OBJECT: char = '\u{FFFC}';

/// A laid-out paragraph.
pub(crate) struct Para {
    pub height: f32,
    pub width: f32,
    pub text: Option<Box<Text>>,
    pub children: Vec<Fragment>,
    pub first_baseline: Option<f32>,
    pub last_baseline: Option<f32>,
}

#[derive(Clone, Copy, PartialEq)]
enum SpanKind {
    Text,
    /// A zero-width object standing for an inline box with no content, so
    /// its edges have a span to sit on.
    Empty,
    /// An atomic inline: index into the paragraph's laid-out atoms.
    Atomic(usize),
    /// Where an absolutely positioned box sits among the text.
    Static(usize),
}

/// How far a span's baseline sits above the line's (CSS `vertical-align`,
/// added up through the inline boxes around it).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shift {
    Px(f32),
    /// `middle`, in an otherwise unshifted box.
    Middle,
}

impl Shift {
    const NONE: Self = Self::Px(0.0);

    fn raised(self, by: f32) -> Result<Self, Error> {
        match self {
            Self::Px(px) => Ok(Self::Px(px + by)),
            Self::Middle => Err(Error::unsupported(
                "vertical-align inside an align-middle inline box",
            )
            .with_hint(otf_typeset_style::gaps::layout_hint("nested align-middle"))),
        }
    }

    fn to_fonts(self) -> BaselineShift {
        match self {
            Self::Px(0.0) => BaselineShift::Baseline,
            Self::Px(px) => BaselineShift::Length(px),
            Self::Middle => BaselineShift::Middle,
        }
    }
}

struct SpanSpec {
    range: std::ops::Range<usize>,
    style: usize,
    kind: SpanKind,
    width: f32,
    ascent: f32,
    descent: f32,
    shift: Shift,
    /// The relative offset of the inline boxes around it, for painting.
    offset: (f32, f32),
    decorations: Vec<SpanDecoration>,
    /// Inline boxes (indices into the paragraph's `elems`) whose start
    /// edge sits before this span, outermost first.
    start: Vec<usize>,
    /// Inline boxes whose end edge sits after it, innermost first.
    end: Vec<usize>,
}

/// An inline box (a non-atomic inline element) in the paragraph.
struct Elem {
    style: usize,
    node: usize,
    start: InlineEdge,
    end: InlineEdge,
    shift: Shift,
    offset: (f32, f32),
    spans: std::ops::Range<usize>,
}

/// The innermost open inline box's context.
#[derive(Clone, Copy)]
struct Scope {
    style: usize,
    shift: Shift,
    offset: (f32, f32),
}

/// An atomic inline, laid out.
struct AtomBox<'b> {
    frag: Option<Fragment>,
    margin_left: f32,
    margin_top: f32,
    offset: (f32, f32),
    pending: Vec<crate::block::Pending<'b>>,
}

impl<'a, 'b> Ctx<'a, 'b> {
    /// Lays out inline content `width` wide (`None`: never wrap). With
    /// `measure`, atomic inlines take their intrinsic widths and nothing is
    /// kept but the size.
    pub(crate) fn paragraph(
        &mut self,
        container: usize,
        items: &'b [InlineItem],
        width: Option<f32>,
        measure: bool,
    ) -> Result<Para, Error> {
        let cstyle = self.style(container);
        let mut text = String::new();
        let mut placeholders: Vec<Placeholder> = Vec::new();
        let mut specs: Vec<SpanSpec> = Vec::new();
        let mut elems: Vec<Elem> = Vec::new();
        // Open inline boxes, as indices into `elems`.
        let mut open: Vec<usize> = Vec::new();
        // Boxes opened whose start edge has no span yet.
        let mut pending_start: Vec<usize> = Vec::new();
        let mut atoms: Vec<AtomBox> = Vec::new();
        let mut last_space = true;
        let mut prev_char: Option<char> = None;
        let base_decorations = self.decorations.clone();
        let root = Scope {
            style: container,
            shift: Shift::NONE,
            offset: (0.0, 0.0),
        };
        let scope_of = |open: &[usize], elems: &[Elem]| -> Scope {
            open.last()
                .and_then(|&i| elems.get(i))
                .map_or(root, |e| Scope {
                    style: e.style,
                    shift: e.shift,
                    offset: e.offset,
                })
        };
        let decorations_now = |open: &[usize], elems: &[Elem], styles: &[ComputedStyle]| {
            let mut d = base_decorations.clone();
            for e in open.iter().filter_map(|&i| elems.get(i)) {
                if let Some(s) = styles.get(e.style) {
                    if s.text_decoration_line.underline {
                        d.push(SpanDecoration {
                            underline: true,
                            style: e.style,
                        });
                    }
                    if s.text_decoration_line.line_through {
                        d.push(SpanDecoration {
                            underline: false,
                            style: e.style,
                        });
                    }
                }
            }
            d
        };
        let avail = width.unwrap_or(0.0);
        // Turkish and Azerbaijani case `i` and `ı` apart (CSS Text 3 §2.1:
        // case mapping follows the content language).
        let turkic = self.lang(container).is_some_and(|lang| {
            let primary = lang.split('-').next().unwrap_or_default();
            primary.eq_ignore_ascii_case("tr") || primary.eq_ignore_ascii_case("az")
        });
        for item in items {
            match item {
                InlineItem::Text {
                    text: raw,
                    style,
                    slot,
                } => {
                    let s = self.style(*style);
                    let piece = collapse(
                        raw,
                        (s.white_space, s.text_transform, turkic),
                        &mut last_space,
                        &mut prev_char,
                    );
                    if piece.is_empty() {
                        continue;
                    }
                    let start = text.len();
                    text.push_str(&piece);
                    if let Some(slot) = slot {
                        placeholders.push(Placeholder {
                            number: match slot {
                                Slot::Number(n) => Some(*n),
                                Slot::Count => None,
                            },
                            range: start..text.len(),
                        });
                    }
                    let decorations = decorations_now(&open, &elems, self.styles);
                    let scope = scope_of(&open, &elems);
                    match specs.last_mut() {
                        Some(last)
                            if last.kind == SpanKind::Text
                                && last.style == *style
                                && last.range.end == start
                                && last.decorations == decorations
                                && last.end.is_empty()
                                && pending_start.is_empty() =>
                        {
                            last.range.end = text.len();
                        }
                        _ => specs.push(SpanSpec {
                            range: start..text.len(),
                            style: *style,
                            kind: SpanKind::Text,
                            width: 0.0,
                            ascent: 0.0,
                            descent: 0.0,
                            shift: scope.shift,
                            offset: scope.offset,
                            decorations,
                            start: std::mem::take(&mut pending_start),
                            end: Vec::new(),
                        }),
                    }
                }
                InlineItem::Break { style } => {
                    let start = text.len();
                    text.push('\n');
                    last_space = true;
                    prev_char = Some('\n');
                    let scope = scope_of(&open, &elems);
                    specs.push(SpanSpec {
                        range: start..text.len(),
                        style: *style,
                        kind: SpanKind::Text,
                        width: 0.0,
                        ascent: 0.0,
                        descent: 0.0,
                        shift: scope.shift,
                        offset: scope.offset,
                        decorations: Vec::new(),
                        start: std::mem::take(&mut pending_start),
                        end: Vec::new(),
                    });
                }
                InlineItem::Open { style, node } => {
                    let parent = scope_of(&open, &elems);
                    let s = self.style(*style);
                    let edge = |margin, border: f32, padding: f32| {
                        InlineEdge::new(len(margin_px(margin), avail), border, padding)
                    };
                    let (bord, pad) = (border(s), padding(s, avail));
                    let start = edge(s.margin_left, bord.left, pad.left);
                    let end = edge(s.margin_right, bord.right, pad.right);
                    let shift = self.shift(parent, *style, None)?;
                    let (dx, dy) = crate::block::relative_offset(s, avail, None);
                    elems.push(Elem {
                        style: *style,
                        node: *node,
                        start,
                        end,
                        shift,
                        offset: (parent.offset.0 + dx, parent.offset.1 + dy),
                        spans: specs.len()..specs.len(),
                    });
                    open.push(elems.len() - 1);
                    pending_start.push(elems.len() - 1);
                }
                InlineItem::Close => {
                    let Some(i) = open.pop() else { continue };
                    let Some(first) = elems.get(i).map(|e| e.spans.start) else {
                        continue;
                    };
                    if specs.len() == first {
                        // No content: a zero-width object carries the edges.
                        let (style, shift, offset) = elems
                            .get(i)
                            .map_or((container, Shift::NONE, (0.0, 0.0)), |e| {
                                (e.style, e.shift, e.offset)
                            });
                        let start = text.len();
                        text.push(OBJECT);
                        specs.push(SpanSpec {
                            range: start..text.len(),
                            style,
                            kind: SpanKind::Empty,
                            width: 0.0,
                            ascent: 0.0,
                            descent: 0.0,
                            shift,
                            offset,
                            decorations: Vec::new(),
                            start: std::mem::take(&mut pending_start),
                            end: Vec::new(),
                        });
                    }
                    if let Some(last) = specs.last_mut() {
                        last.end.push(i);
                    }
                    if let Some(e) = elems.get_mut(i) {
                        e.spans.end = specs.len();
                    }
                }
                InlineItem::Atomic(b) => {
                    last_space = false;
                    prev_char = Some(OBJECT);
                    let scope = scope_of(&open, &elems);
                    let (w, ascent, descent, shift, atom) = if measure {
                        let (min, max) = self.intrinsic(b)?;
                        let s = self.style(b.style);
                        let m = len(margin_px(s.margin_left), 0.0)
                            + len(margin_px(s.margin_right), 0.0);
                        let w = if width == Some(0.0) { min } else { max };
                        (
                            w + m,
                            0.0,
                            0.0,
                            Shift::NONE,
                            AtomBox {
                                frag: None,
                                margin_left: 0.0,
                                margin_top: 0.0,
                                offset: (0.0, 0.0),
                                pending: Vec::new(),
                            },
                        )
                    } else {
                        let sizing = Sizing {
                            shrink: true,
                            bfc: true,
                            ..Sizing::default()
                        };
                        let mut laid = self.layout(b, avail, None, sizing)?;
                        let pending = std::mem::take(&mut laid.pending);
                        let h = laid.frag.rect.height;
                        let s = self.style(b.style);
                        let baseline = match (&b.kind, s.overflow) {
                            (BoxKind::Image { .. }, _) | (_, Overflow::Hidden) => None,
                            _ => laid.last_baseline,
                        };
                        let above = laid.margin.top + baseline.unwrap_or(h + laid.margin.bottom);
                        let total = laid.margin.top + h + laid.margin.bottom;
                        let w = laid.margin.left + laid.frag.rect.width + laid.margin.right;
                        let shift = self.shift(scope, b.style, Some((above, total)))?;
                        (
                            w,
                            above,
                            (total - above).max(0.0),
                            shift,
                            AtomBox {
                                margin_left: laid.margin.left,
                                margin_top: laid.margin.top,
                                offset: scope.offset,
                                frag: Some(laid.frag),
                                pending,
                            },
                        )
                    };
                    atoms.push(atom);
                    let start = text.len();
                    text.push(OBJECT);
                    specs.push(SpanSpec {
                        range: start..text.len(),
                        style: b.style,
                        kind: SpanKind::Atomic(atoms.len() - 1),
                        width: w,
                        ascent,
                        descent,
                        shift,
                        offset: scope.offset,
                        decorations: Vec::new(),
                        start: std::mem::take(&mut pending_start),
                        end: Vec::new(),
                    });
                }
                InlineItem::OutOfFlow(b) => {
                    if measure {
                        continue;
                    }
                    let id = self.defer(b);
                    let scope = scope_of(&open, &elems);
                    let start = text.len();
                    text.push(OBJECT);
                    specs.push(SpanSpec {
                        range: start..text.len(),
                        style: b.style,
                        kind: SpanKind::Static(id),
                        width: 0.0,
                        ascent: 0.0,
                        descent: 0.0,
                        shift: Shift::NONE,
                        offset: scope.offset,
                        decorations: Vec::new(),
                        start: std::mem::take(&mut pending_start),
                        end: Vec::new(),
                    });
                }
            }
        }

        let has_content = !atoms.is_empty()
            || specs.iter().any(|s| matches!(s.kind, SpanKind::Static(_)))
            || text.chars().any(|c| !matches!(c, ' ' | OBJECT));
        let any_painted = elems.iter().any(|e| self.painted(e.style));
        if !has_content && !any_painted {
            return Ok(Para {
                height: 0.0,
                width: 0.0,
                text: None,
                children: Vec::new(),
                first_baseline: None,
                last_baseline: None,
            });
        }

        // Fonts: one stack per span style, the paragraph's for the base.
        let mut stacks: Vec<Option<Rc<Stack>>> = Vec::with_capacity(specs.len());
        for spec in &specs {
            stacks.push(match spec.kind {
                SpanKind::Text => Some(
                    self.fonts
                        .stack(self.style(spec.style), &text)
                        .map_err(|e| self.err(e))?,
                ),
                _ => None,
            });
        }
        let base_stack = self.fonts.stack(cstyle, &text).map_err(|e| self.err(e))?;
        let base_size = font_px(cstyle);
        let base = SpanStyle::new(&base_stack.shapers, base_size)
            .line_height(line_height(cstyle.line_height))
            .letter_spacing(len(cstyle.letter_spacing, base_size));
        let sum = |list: &[usize], start: bool| -> InlineEdge {
            let mut total = InlineEdge::default();
            for e in list.iter().filter_map(|&i| elems.get(i)) {
                let edge = if start { e.start } else { e.end };
                total.margin += edge.margin;
                total.border += edge.border;
                total.padding += edge.padding;
            }
            total
        };
        let mut spans = Vec::with_capacity(specs.len());
        for (i, (spec, stack)) in specs.iter().zip(&stacks).enumerate() {
            let tag = u32::try_from(i).unwrap_or(u32::MAX);
            let mut span = match stack {
                Some(stack) => {
                    let s = self.style(spec.style);
                    let size = font_px(s);
                    Span::text(
                        spec.range.clone(),
                        SpanStyle::new(&stack.shapers, size)
                            .line_height(line_height(s.line_height))
                            .letter_spacing(len(s.letter_spacing, size))
                            .baseline_shift(spec.shift.to_fonts()),
                    )
                }
                None => Span::atom(
                    spec.range.clone(),
                    Atom::new(spec.width.max(0.0), spec.ascent, spec.descent)
                        .baseline_shift(spec.shift.to_fonts()),
                ),
            }
            .tag(tag);
            span.start = sum(&spec.start, true);
            span.end = sum(&spec.end, false);
            spans.push(span);
        }
        let options = options(cstyle, self.lang(container), width, base_size);
        let mut layout = layout_spans(&text, &base, &spans, &options)
            .map_err(|e| self.err(Error::invalid(format!("text layout: {e}"))))?;
        drop(spans);
        self.round_normal_lines(&mut layout, &specs, &stacks, cstyle, &base_stack);

        let height = layout.height;
        let block_width = layout.width;
        let first_baseline = layout.lines.first().map(|l| l.baseline);
        let last_baseline = layout.lines.last().map(|l| l.baseline);
        let mut children = Vec::new();
        if !measure {
            // Place atomic inlines and find absolute boxes' static positions.
            let mut atoms: Vec<Option<AtomBox>> = atoms.into_iter().map(Some).collect();
            for line in &layout.lines {
                for placed in &line.atoms {
                    let Some(spec) = specs.get(placed.span) else {
                        continue;
                    };
                    match spec.kind {
                        SpanKind::Atomic(i) => {
                            if let Some(Some(atom)) = atoms.get_mut(i).map(Option::take)
                                && let Some(mut frag) = atom.frag
                            {
                                self.adopt(atom.pending);
                                let x = placed.x + atom.margin_left;
                                let y = placed.baseline - placed.ascent + atom.margin_top;
                                let (dx, dy) = crate::block::relative_offset(
                                    self.style(spec.style),
                                    avail,
                                    None,
                                );
                                frag.rect.x = x + dx + atom.offset.0;
                                frag.rect.y = y + dy + atom.offset.1;
                                children.push(frag);
                            }
                        }
                        SpanKind::Static(id) => {
                            let mut placeholder = Fragment::new(
                                spec.style,
                                None,
                                Rect::new(placed.x, line.top, 0.0, 0.0),
                            );
                            placeholder.content = Content::Placeholder(id);
                            children.push(placeholder);
                        }
                        _ => {}
                    }
                }
            }
        }
        let text = if measure {
            None
        } else {
            let mut boxes = Vec::new();
            for (i, e) in elems.iter().enumerate() {
                if !self.painted(e.style) && !self.anchors.contains(&e.node) {
                    continue;
                }
                let s = self.style(e.style);
                let stack = self.fonts.stack(s, "").map_err(|e| self.err(e))?;
                let (ascent, descent) = if s.line_height == LineHeight::Normal {
                    let m = normal_metrics(&stack, 0, font_px(s));
                    (m.ascent, m.descent)
                } else {
                    content_area(&stack, font_px(s))
                };
                boxes.push(InlineBox {
                    style: e.style,
                    node: Some(e.node),
                    spans: e.spans.clone(),
                    ascent,
                    descent,
                    padding: padding(s, avail),
                    border: border(s),
                    offset: e.offset,
                    pieces: pieces(i, e, &specs, &elems, &layout),
                });
            }
            let span_info = specs
                .iter()
                .zip(stacks)
                .map(|(spec, stack)| TextSpan {
                    style: spec.style,
                    size: font_px(self.style(spec.style)),
                    stack,
                    decorations: spec.decorations.clone(),
                    offset: spec.offset,
                })
                .collect();
            let layout_lines = layout.lines.len();
            Some(Box::new(Text {
                x: 0.0,
                y: 0.0,
                layout,
                text,
                base: TextSpan {
                    style: container,
                    stack: Some(base_stack),
                    size: base_size,
                    decorations: Vec::new(),
                    offset: (0.0, 0.0),
                },
                spans: span_info,
                boxes,
                lines: 0..layout_lines,
                placeholders,
            }))
        };
        Ok(Para {
            height,
            width: block_width,
            text,
            children,
            first_baseline,
            last_baseline,
        })
    }

    /// Sets the lines holding `line-height: normal` text again, with each
    /// font's metrics in whole pixels ([`normal_metrics`]); Fonts keeps the
    /// fractions. Lines with a set line height only move with those above.
    ///
    /// The line box is CSS 2 §10.8.1's, as Fonts builds it: the strut, then
    /// each run's box and each atom's, at the shift Fonts gave it. Under
    /// `normal`, a fallback font brings a box of its own (Chromium's
    /// `InlineBoxState::AccumulateUsedFonts`).
    fn round_normal_lines(
        &self,
        layout: &mut otf_fonts::Layout,
        specs: &[SpanSpec],
        stacks: &[Option<Rc<Stack>>],
        base: &ComputedStyle,
        base_stack: &Stack,
    ) {
        let style_of = |span: Option<usize>| {
            span.and_then(|i| Some((self.style(specs.get(i)?.style), stacks.get(i)?.as_deref()?)))
                .unwrap_or((base, base_stack))
        };
        let mut moved = 0.0f32;
        for line in &mut layout.lines {
            let mut texts = vec![(base, base_stack, 0, 0.0)];
            for run in &line.runs {
                let (style, stack) = style_of(run.span);
                let raise = line.baseline - run.baseline;
                texts.push((style, stack, 0, raise));
                if run.font != 0 {
                    texts.push((style, stack, run.font, raise));
                }
            }
            if line.runs.is_empty() && line.atoms.is_empty() {
                // An empty line takes the style of the span it is in.
                let at = line.range.start;
                let span = specs
                    .iter()
                    .position(|s| s.range.contains(&at))
                    .or_else(|| specs.len().checked_sub(1));
                let (style, stack) = style_of(span);
                texts.push((style, stack, 0, 0.0));
            }
            let is_normal = |s: &ComputedStyle| s.line_height == LineHeight::Normal;
            let (by, height) = if texts.iter().any(|(s, ..)| is_normal(s)) {
                let (mut above, mut below) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
                for (style, stack, font, raise) in texts {
                    let size = font_px(style);
                    let (up, down) = if is_normal(style) {
                        normal_metrics(stack, font, size).line_box()
                    } else {
                        // Fallback fonts do not change a set line height.
                        let (a, d) = content_area(stack, size);
                        let height = normal_or(style, a + d);
                        let up = (height - (a + d)) / 2.0 + a;
                        (up, height - up)
                    };
                    above = above.max(up + raise);
                    below = below.max(down - raise);
                }
                for atom in &line.atoms {
                    let raise = line.baseline - atom.baseline;
                    above = above.max(atom.ascent + raise);
                    below = below.max(atom.descent - raise);
                }
                (line.top + moved + above - line.baseline, above + below)
            } else {
                (moved, line.height)
            };
            if by != 0.0 {
                line.baseline += by;
                for run in &mut line.runs {
                    run.baseline += by;
                    for glyph in &mut run.glyphs {
                        glyph.y += by;
                    }
                }
                for atom in &mut line.atoms {
                    atom.baseline += by;
                }
            }
            line.top += moved;
            moved += height - line.height;
            line.height = height;
        }
        layout.height += moved;
    }

    /// Whether an inline box draws anything of its own.
    fn painted(&self, style: usize) -> bool {
        let s = self.style(style);
        let bord = border(s);
        !s.background_color.is_transparent()
            || !matches!(s.background_image, otf_typeset_style::BackgroundImage::None)
            || bord.horizontal() + bord.vertical() > 0.0
    }

    /// The baseline shift of element `own` inside `parent` (CSS 2
    /// §10.8.1): `sub` and `super` by Chromium's offsets from the parent's
    /// font size, lengths, and percentages of the element's own line
    /// height, all from the parent's baseline; `middle` for Fonts to
    /// place. An atomic inline passes its height above its baseline and
    /// its margin box's height, for `text-top` and `text-bottom`. `top`
    /// and `bottom` are refused when the box tree is built.
    fn shift(
        &mut self,
        parent: Scope,
        own: usize,
        atom: Option<(f32, f32)>,
    ) -> Result<Shift, Error> {
        let align = self.style(own).vertical_align;
        let parent_style = self.style(parent.style);
        let parent_size = font_px(parent_style);
        let by = match align {
            VerticalAlign::Baseline | VerticalAlign::Top | VerticalAlign::Bottom => {
                return Ok(parent.shift);
            }
            VerticalAlign::Middle => {
                return match parent.shift {
                    Shift::Px(0.0) => Ok(Shift::Middle),
                    _ => Err(
                        Error::unsupported("align-middle inside a shifted inline box")
                            .with_hint(otf_typeset_style::gaps::layout_hint("nested align-middle")),
                    ),
                };
            }
            VerticalAlign::Sub => -(parent_size / 5.0 + 1.0),
            VerticalAlign::Super => parent_size / 3.0 + 1.0,
            VerticalAlign::Length(Length::Percent(p)) => {
                let s = self.style(own);
                let size = font_px(s);
                let line_height = match s.line_height {
                    LineHeight::Number(n) => n * size,
                    LineHeight::Length(l) => len(l, 0.0),
                    LineHeight::Normal => {
                        let stack = self.fonts.stack(s, "").map_err(|e| self.err(e))?;
                        normal_metrics(&stack, 0, size).line_spacing()
                    }
                };
                p / 100.0 * line_height
            }
            VerticalAlign::Length(l) => len(l, 0.0),
            VerticalAlign::TextTop | VerticalAlign::TextBottom => {
                let Some((above, total)) = atom else {
                    return Err(Error::unsupported(
                        "align-text-top and align-text-bottom on inline text \
                         (images and inline blocks can take them)",
                    )
                    .with_hint(otf_typeset_style::gaps::layout_hint("align-text-top")));
                };
                let stack = self
                    .fonts
                    .stack(parent_style, "")
                    .map_err(|e| self.err(e))?;
                let (a, d) = content_area(&stack, parent_size);
                if align == VerticalAlign::TextTop {
                    a - above
                } else {
                    (total - above) - d
                }
            }
        };
        parent.shift.raised(by)
    }
}

/// An inline box's piece on each line it touches: from its start edge (or
/// its first content on the line) to its end edge (or its last content),
/// with which of its edges the line holds.
fn pieces(
    index: usize,
    elem: &Elem,
    specs: &[SpanSpec],
    elems: &[Elem],
    layout: &otf_fonts::Layout,
) -> Vec<InlinePiece> {
    let inside = |span: usize| elem.spans.contains(&span);
    let mut out = Vec::new();
    for (li, line) in layout.lines.iter().enumerate() {
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut left, mut right) = (false, false);
        let mut baseline = None;
        for run in &line.runs {
            let Some(span) = run.span.filter(|s| inside(*s)) else {
                continue;
            };
            for g in &run.glyphs {
                lo = lo.min(g.x);
                hi = hi.max(g.x + g.advance);
            }
            if specs.get(span).is_some_and(|s| s.style == elem.style) || baseline.is_none() {
                baseline = Some(run.baseline);
            }
        }
        for atom in line.atoms.iter().filter(|a| inside(a.span)) {
            lo = lo.min(atom.x);
            hi = hi.max(atom.x + atom.width);
        }
        for edge in line.edges.iter().filter(|e| inside(e.span)) {
            let Some(spec) = specs.get(edge.span) else {
                continue;
            };
            // The boxes sharing this edge, outermost first.
            let order: Vec<usize> = match edge.side {
                EdgeSide::Start => spec.start.clone(),
                EdgeSide::End => spec.end.iter().rev().copied().collect(),
            };
            let extent = edge.extent();
            let Some(k) = order.iter().position(|&i| i == index) else {
                // A box inside this one: its edge is this box's content.
                lo = lo.min(extent.start);
                hi = hi.max(extent.end);
                continue;
            };
            let own = |i: usize| {
                elems
                    .get(i)
                    .map_or(InlineEdge::default(), |e| match edge.side {
                        EdgeSide::Start => e.start,
                        EdgeSide::End => e.end,
                    })
            };
            let outside: f32 = order.iter().take(k).map(|&i| own(i).width()).sum();
            let margin = own(index).margin;
            if edge.left {
                lo = lo.min(extent.start + outside + margin);
                hi = hi.max(extent.end);
                left = true;
            } else {
                hi = hi.max(extent.end - outside - margin);
                lo = lo.min(extent.start);
                right = true;
            }
        }
        if lo > hi {
            continue;
        }
        // A box with no edge widths has no reported edges: it starts on
        // the line holding its first span and ends on its last's.
        let first = specs.get(elem.spans.start).map(|s| s.range.start);
        let last = elem
            .spans
            .end
            .checked_sub(1)
            .and_then(|i| specs.get(i))
            .map(|s| s.range.end.saturating_sub(1));
        left |= first.is_some_and(|b| line.range.contains(&b));
        right |= last.is_some_and(|b| line.range.contains(&b));
        let baseline = baseline.unwrap_or(match elem.shift {
            Shift::Px(px) => line.baseline - px,
            Shift::Middle => line.baseline,
        });
        out.push(InlinePiece {
            line: li,
            x: lo,
            width: hi - lo,
            baseline,
            left,
            right,
        });
    }
    out
}

/// A margin as a length; `auto` is 0 on inline boxes.
fn margin_px(margin: otf_typeset_style::LengthAuto) -> otf_typeset_style::Length {
    match margin {
        otf_typeset_style::LengthAuto::Length(l) => l,
        otf_typeset_style::LengthAuto::Auto => otf_typeset_style::Length::ZERO,
    }
}

pub(crate) fn font_px(style: &ComputedStyle) -> f32 {
    match style.font_size {
        otf_typeset_style::Length::Px(px) if px > 0.0 && px.is_finite() => px,
        _ => 16.0,
    }
}

fn line_height(value: LineHeight) -> FontLineHeight {
    match value {
        LineHeight::Normal => FontLineHeight::Normal,
        LineHeight::Number(n) => FontLineHeight::Relative(n.max(0.0)),
        LineHeight::Length(l) => FontLineHeight::Fixed(len(l, 0.0).max(0.0)),
    }
}

/// A style's line height in px, `normal` being `normal` px.
pub(crate) fn normal_or(style: &ComputedStyle, normal: f32) -> f32 {
    match style.line_height {
        LineHeight::Normal => normal,
        LineHeight::Number(n) => n.max(0.0) * font_px(style),
        LineHeight::Length(l) => len(l, 0.0).max(0.0),
    }
}

/// The advance of a space in a stack's first font at `size`.
pub(crate) fn space(stack: &Stack, size: f32) -> f32 {
    stack
        .faces
        .first()
        .and_then(|f| {
            let font = f.font.instance(size, &f.variations).ok()?;
            font.advance(f.font.glyph_id(' ')?)
        })
        .unwrap_or(0.25 * size)
}

/// A font's vertical metrics in whole CSS px, for `line-height: normal`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NormalMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
}

impl NormalMetrics {
    /// The metrics rounded each on its own, as Chromium does:
    /// `FontMetrics::AscentDescentWithHacks` rounds the ascent and descent
    /// (blink/renderer/platform/fonts/font_metrics.cc), and
    /// `SimpleFontData::PlatformInit` sets the line spacing to
    /// `lroundf(ascent) + lroundf(descent) + lroundf(line_gap)`
    /// (simple_font_data.cc); read at commit 18c9d6d8 of 2026-12-22.
    ///
    /// Left out: on Linux and Android, with subpixel positioning, Chromium
    /// moves 1 px from the ascent to a descent that was rounded down. The
    /// line stays as tall, and other platforms do not do it.
    pub fn new(ascent: f32, descent: f32, line_gap: f32) -> Self {
        Self {
            ascent: ascent.round(),
            descent: descent.round(),
            line_gap: line_gap.round(),
        }
    }

    /// The height of a line of this font alone.
    pub fn line_spacing(self) -> f32 {
        self.ascent + self.descent + self.line_gap
    }

    /// How far its line box reaches above and below the baseline: the line
    /// gap goes half above, in whole pixels, and the rest below
    /// (Chromium's `CalculateLeadingSpace`,
    /// blink/renderer/core/layout/inline/line_utils.cc).
    pub fn line_box(self) -> (f32, f32) {
        let above = self.ascent + (self.line_gap / 2.0).floor();
        (above, self.line_spacing() - above)
    }
}

/// The [`NormalMetrics`] of a stack's `font`-th font at `size`.
pub(crate) fn normal_metrics(stack: &Stack, font: usize, size: f32) -> NormalMetrics {
    stack
        .faces
        .get(font)
        .and_then(|f| f.font.metrics(size).ok())
        .map_or_else(
            || NormalMetrics::new(0.8 * size, 0.2 * size, 0.0),
            |m| NormalMetrics::new(m.ascent, -m.descent, m.line_gap),
        )
}

/// The ascent and descent of a stack's first font at `size`: an inline box's
/// content area.
pub(crate) fn content_area(stack: &Stack, size: f32) -> (f32, f32) {
    stack
        .faces
        .first()
        .and_then(|f| f.font.metrics(size).ok())
        .map_or((0.8 * size, 0.2 * size), |m| (m.ascent, -m.descent))
}

/// The paragraph's layout options from its block's style.
fn options(
    style: &ComputedStyle,
    lang: Option<&str>,
    width: Option<f32>,
    size: f32,
) -> LayoutOptions {
    let mut options = LayoutOptions::new(size);
    // The block's CSS `direction`, which `dir` sets (`dir="auto"` is
    // resolved by then). Never first-strong detection: a paragraph that
    // starts in Hebrew under `dir="ltr"` is still left to right, as in
    // browsers.
    options.shape.direction = Some(match style.direction {
        CssDirection::Ltr => Direction::LeftToRight,
        CssDirection::Rtl => Direction::RightToLeft,
    });
    options.shape.language = lang.map(str::to_owned);
    options.width = width;
    options.align = match style.text_align {
        TextAlign::Start => Align::Start,
        TextAlign::End => Align::End,
        TextAlign::Left => Align::Left,
        TextAlign::Center => Align::Center,
        TextAlign::Right => Align::Right,
        TextAlign::Justify => Align::Justify,
    };
    options.line_height = line_height(style.line_height);
    options.wrap = !matches!(style.white_space, WhiteSpace::Nowrap | WhiteSpace::Pre);
    options.overflow_wrap = style.overflow_wrap == OverflowWrap::BreakWord;
    // `word-break` is the paragraph's: layout_spans takes one per layout.
    options.word_break = match style.word_break {
        WordBreak::Normal => FontWordBreak::Normal,
        WordBreak::BreakAll => FontWordBreak::BreakAll,
        WordBreak::KeepAll => FontWordBreak::KeepAll,
    };
    options.ellipsis = None;
    if let LineClamp::Lines(n) = style.line_clamp {
        options.max_lines = Some(n as usize);
        options.ellipsis = Some("…".to_owned());
    }
    if !options.wrap
        && style.text_overflow == TextOverflow::Ellipsis
        && style.overflow != Overflow::Visible
    {
        options.ellipsis = Some("…".to_owned());
    }
    options
}

/// White-space processing (CSS Text 3 §4) and `text-transform`, for one
/// piece of text; `last_space` carries across pieces.
fn collapse(
    raw: &str,
    (white_space, transform, turkic): (WhiteSpace, TextTransform, bool),
    last_space: &mut bool,
    prev: &mut Option<char>,
) -> String {
    let mut out = String::with_capacity(raw.len());
    let keep_spaces = matches!(
        white_space,
        WhiteSpace::Pre | WhiteSpace::PreWrap | WhiteSpace::BreakSpaces
    );
    let keep_newlines = keep_spaces || white_space == WhiteSpace::PreLine;
    for c in raw.chars() {
        let c = if c == '\r' { '\n' } else { c };
        let ch = if keep_spaces {
            Some(c)
        } else if c == '\n' && keep_newlines {
            // Spaces before a kept newline go.
            while out.ends_with(' ') {
                out.pop();
            }
            *last_space = true;
            out.push('\n');
            *prev = Some('\n');
            continue;
        } else if matches!(c, ' ' | '\t' | '\n') {
            if *last_space {
                None
            } else {
                *last_space = true;
                Some(' ')
            }
        } else {
            *last_space = false;
            Some(c)
        };
        let Some(ch) = ch else { continue };
        let upper = |out: &mut String| match ch {
            'i' if turkic => out.push('İ'),
            _ => out.extend(ch.to_uppercase()),
        };
        match transform {
            TextTransform::Uppercase => upper(&mut out),
            TextTransform::Lowercase => match ch {
                'I' if turkic => out.push('ı'),
                'İ' if turkic => out.push('i'),
                _ => out.extend(ch.to_lowercase()),
            },
            TextTransform::Capitalize
                if ch.is_alphabetic() && !prev.is_some_and(char::is_alphanumeric) =>
            {
                upper(&mut out);
            }
            _ => out.push(ch),
        }
        *prev = Some(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(pieces: &[(&str, WhiteSpace, TextTransform)]) -> String {
        let (mut last, mut prev) = (true, None);
        pieces
            .iter()
            .map(|(t, w, x)| collapse(t, (*w, *x, false), &mut last, &mut prev))
            .collect()
    }

    #[test]
    fn white_space_collapses_across_pieces() {
        let n = (WhiteSpace::Normal, TextTransform::None);
        assert_eq!(
            run(&[("  a \n\t b ", n.0, n.1), ("  c", n.0, n.1)]),
            "a b c"
        );
        assert_eq!(
            run(&[("a  \n b", WhiteSpace::PreLine, TextTransform::None)]),
            "a\nb"
        );
        assert_eq!(
            run(&[(" a  b ", WhiteSpace::Pre, TextTransform::None)]),
            " a  b "
        );
    }

    #[test]
    fn transforms() {
        assert_eq!(
            run(&[("hello wörld", WhiteSpace::Normal, TextTransform::Uppercase)]),
            "HELLO WÖRLD"
        );
        assert_eq!(
            run(&[(
                "hello big-world",
                WhiteSpace::Normal,
                TextTransform::Capitalize
            )]),
            "Hello Big-World"
        );
        assert_eq!(
            run(&[("ABC", WhiteSpace::Normal, TextTransform::Lowercase)]),
            "abc"
        );
    }
}
