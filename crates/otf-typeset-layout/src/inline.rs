//! Inline layout: one paragraph of text, inline boxes and atomic inlines,
//! set by Fonts' rich-text layout.

use std::rc::Rc;

use otf_fonts::{
    Align, Atom, Direction, LayoutOptions, LineHeight as FontLineHeight, Span, SpanStyle,
    layout_spans,
};
use otf_typeset_style::{
    ComputedStyle, Length, LineClamp, LineHeight, Overflow, OverflowWrap, TextAlign, TextOverflow,
    TextTransform, VerticalAlign, WhiteSpace,
};
use otf_typeset_tree::Error;

use crate::block::{Ctx, Sizing, border, len, padding};
use crate::boxtree::{BoxKind, InlineItem};
use crate::fonts::Stack;
use crate::fragment::{Content, Fragment, InlineBox, Rect, SpanDecoration, Text, TextSpan};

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

enum SpanKind {
    Text,
    /// An inline box's start or end: padding, border and margin.
    Edge,
    /// An atomic inline: index into the paragraph's laid-out atoms.
    Atomic(usize),
    /// Where an absolutely positioned box sits among the text.
    Static(usize),
}

struct SpanSpec {
    range: std::ops::Range<usize>,
    style: usize,
    kind: SpanKind,
    width: f32,
    ascent: f32,
    descent: f32,
    decorations: Vec<SpanDecoration>,
}

struct Open {
    style: usize,
    node: usize,
    first_span: usize,
}

/// An atomic inline, laid out.
struct AtomBox<'b> {
    frag: Option<Fragment>,
    margin_left: f32,
    margin_top: f32,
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
        let mut specs: Vec<SpanSpec> = Vec::new();
        let mut open: Vec<Open> = Vec::new();
        let mut boxes: Vec<InlineBox> = Vec::new();
        let mut atoms: Vec<AtomBox> = Vec::new();
        let mut last_space = true;
        let mut prev_char: Option<char> = None;
        let base_decorations = self.decorations.clone();
        let decorations_now = |open: &[Open], styles: &[ComputedStyle]| -> Vec<SpanDecoration> {
            let mut d = base_decorations.clone();
            for o in open {
                if let Some(s) = styles.get(o.style) {
                    if s.text_decoration_line.underline {
                        d.push(SpanDecoration {
                            underline: true,
                            style: o.style,
                        });
                    }
                    if s.text_decoration_line.line_through {
                        d.push(SpanDecoration {
                            underline: false,
                            style: o.style,
                        });
                    }
                }
            }
            d
        };
        let avail = width.unwrap_or(0.0);
        for item in items {
            match item {
                InlineItem::Text { text: raw, style } => {
                    let s = self.style(*style);
                    let piece = collapse(
                        raw,
                        s.white_space,
                        s.text_transform,
                        &mut last_space,
                        &mut prev_char,
                    );
                    if piece.is_empty() {
                        continue;
                    }
                    let start = text.len();
                    text.push_str(&piece);
                    let decorations = decorations_now(&open, self.styles);
                    match specs.last_mut() {
                        Some(last)
                            if matches!(last.kind, SpanKind::Text)
                                && last.style == *style
                                && last.range.end == start
                                && last.decorations == decorations =>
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
                            decorations,
                        }),
                    }
                }
                InlineItem::Break { style } => {
                    let start = text.len();
                    text.push('\n');
                    last_space = true;
                    prev_char = Some('\n');
                    specs.push(SpanSpec {
                        range: start..text.len(),
                        style: *style,
                        kind: SpanKind::Text,
                        width: 0.0,
                        ascent: 0.0,
                        descent: 0.0,
                        decorations: Vec::new(),
                    });
                }
                InlineItem::Open { style, node } => {
                    let s = self.style(*style);
                    let edge = len(margin_px(s.margin_left), avail)
                        + border(s).left
                        + padding(s, avail).left;
                    let first_span = specs.len();
                    if edge != 0.0 {
                        push_atom(
                            &mut text,
                            &mut specs,
                            *style,
                            SpanKind::Edge,
                            edge,
                            0.0,
                            0.0,
                        );
                    }
                    open.push(Open {
                        style: *style,
                        node: *node,
                        first_span,
                    });
                }
                InlineItem::Close => {
                    let Some(o) = open.pop() else { continue };
                    let s = self.style(o.style);
                    let edge = len(margin_px(s.margin_right), avail)
                        + border(s).right
                        + padding(s, avail).right;
                    if edge != 0.0 {
                        push_atom(
                            &mut text,
                            &mut specs,
                            o.style,
                            SpanKind::Edge,
                            edge,
                            0.0,
                            0.0,
                        );
                    }
                    let pad = padding(s, avail);
                    let bord = border(s);
                    let painted = !s.background_color.is_transparent()
                        || !matches!(s.background_image, otf_typeset_style::BackgroundImage::None)
                        || bord.horizontal() + bord.vertical() > 0.0;
                    if painted && !measure {
                        let stack = self.fonts.stack(s, "").map_err(|e| self.err(e))?;
                        let size = font_px(s);
                        let (ascent, descent) = content_area(&stack, size);
                        boxes.push(InlineBox {
                            style: o.style,
                            node: Some(o.node),
                            spans: o.first_span..specs.len(),
                            ascent,
                            descent,
                            padding: pad,
                            border: bord,
                        });
                    }
                }
                InlineItem::Atomic(b) => {
                    last_space = false;
                    prev_char = Some(OBJECT);
                    let (w, ascent, descent, atom) = if measure {
                        let (min, max) = self.intrinsic(b)?;
                        let s = self.style(b.style);
                        let m = len(margin_px(s.margin_left), 0.0)
                            + len(margin_px(s.margin_right), 0.0);
                        let w = if width == Some(0.0) { min } else { max };
                        (
                            w + m,
                            0.0,
                            0.0,
                            AtomBox {
                                frag: None,
                                margin_left: 0.0,
                                margin_top: 0.0,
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
                        let parent = open.last().map_or(container, |o| o.style);
                        let above = self.aligned(parent, b.style, above, total)?;
                        let w = laid.margin.left + laid.frag.rect.width + laid.margin.right;
                        (
                            w,
                            above,
                            (total - above).max(0.0),
                            AtomBox {
                                margin_left: laid.margin.left,
                                margin_top: laid.margin.top,
                                frag: Some(laid.frag),
                                pending,
                            },
                        )
                    };
                    atoms.push(atom);
                    push_atom(
                        &mut text,
                        &mut specs,
                        b.style,
                        SpanKind::Atomic(atoms.len() - 1),
                        w,
                        ascent,
                        descent,
                    );
                }
                InlineItem::OutOfFlow(b) => {
                    if measure {
                        continue;
                    }
                    let id = self.defer(b);
                    push_atom(
                        &mut text,
                        &mut specs,
                        b.style,
                        SpanKind::Static(id),
                        0.0,
                        0.0,
                        0.0,
                    );
                }
            }
        }

        let has_content = !atoms.is_empty()
            || specs.iter().any(|s| matches!(s.kind, SpanKind::Static(_)))
            || text.chars().any(|c| !matches!(c, ' ' | OBJECT));
        let edges_only = specs
            .iter()
            .all(|s| matches!(s.kind, SpanKind::Edge | SpanKind::Text));
        if !has_content && (edges_only || specs.is_empty()) && boxes.is_empty() {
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
        let mut spans = Vec::with_capacity(specs.len());
        for (i, (spec, stack)) in specs.iter().zip(&stacks).enumerate() {
            let tag = u32::try_from(i).unwrap_or(u32::MAX);
            spans.push(match (stack, &spec.kind) {
                (Some(stack), _) => {
                    let s = self.style(spec.style);
                    let size = font_px(s);
                    Span::text(
                        spec.range.clone(),
                        SpanStyle::new(&stack.shapers, size)
                            .line_height(line_height(s.line_height))
                            .letter_spacing(len(s.letter_spacing, size)),
                    )
                    .tag(tag)
                }
                (None, _) => Span::atom(
                    spec.range.clone(),
                    Atom::new(spec.width.max(0.0), spec.ascent, spec.descent),
                )
                .tag(tag),
            });
        }
        let options = options(cstyle, width, base_size);
        let layout = layout_spans(&text, &base, &spans, &options)
            .map_err(|e| self.err(Error::invalid(format!("text layout: {e}"))))?;
        drop(spans);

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
                                frag.rect.x = x + dx;
                                frag.rect.y = y + dy;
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
            let span_info = specs
                .iter()
                .zip(stacks)
                .map(|(spec, stack)| TextSpan {
                    style: spec.style,
                    size: font_px(self.style(spec.style)),
                    stack,
                    decorations: spec.decorations.clone(),
                })
                .collect();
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
                },
                spans: span_info,
                boxes,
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
}

impl Ctx<'_, '_> {
    /// An atomic inline's height above its parent's baseline under its
    /// `vertical-align` (CSS 2 §10.8.1), from its height above its own
    /// baseline and its margin box's height. `top` and `bottom` are refused
    /// when the box tree is built.
    fn aligned(&mut self, parent: usize, own: usize, above: f32, total: f32) -> Result<f32, Error> {
        let align = self.style(own).vertical_align;
        if align == VerticalAlign::Baseline {
            return Ok(above);
        }
        let pstyle = self.style(parent);
        let size = font_px(pstyle);
        let stack = self.fonts.stack(pstyle, "").map_err(|e| self.err(e))?;
        let metrics = stack.faces.first().and_then(|f| f.font.metrics(size).ok());
        let (ascent, descent) = content_area(&stack, size);
        Ok(match align {
            // The box's middle half an x-height above the baseline; 0.5em
            // when the font has no x-height, as CSS allows.
            VerticalAlign::Middle => {
                let x_height = metrics
                    .and_then(|m| m.x_height)
                    .filter(|x| *x > 0.0)
                    .unwrap_or(size / 2.0);
                total / 2.0 + x_height / 2.0
            }
            VerticalAlign::TextTop => ascent,
            VerticalAlign::TextBottom => total - descent,
            // Chromium's shifts: a fifth of the parent's font size, plus 1,
            // down; a third, plus 1, up.
            VerticalAlign::Sub => above - (size / 5.0 + 1.0),
            VerticalAlign::Super => above + size / 3.0 + 1.0,
            VerticalAlign::Length(Length::Percent(p)) => {
                let own = self.style(own);
                let own_size = font_px(own);
                let line_height = match own.line_height {
                    LineHeight::Number(n) => n * own_size,
                    LineHeight::Length(l) => len(l, 0.0),
                    LineHeight::Normal => {
                        let own_stack = self.fonts.stack(own, "").map_err(|e| self.err(e))?;
                        let (a, d) = content_area(&own_stack, own_size);
                        a + d
                    }
                };
                above + p / 100.0 * line_height
            }
            VerticalAlign::Length(l) => above + len(l, 0.0),
            VerticalAlign::Baseline | VerticalAlign::Top | VerticalAlign::Bottom => above,
        })
    }
}

fn push_atom(
    text: &mut String,
    specs: &mut Vec<SpanSpec>,
    style: usize,
    kind: SpanKind,
    width: f32,
    ascent: f32,
    descent: f32,
) {
    let start = text.len();
    text.push(OBJECT);
    specs.push(SpanSpec {
        range: start..text.len(),
        style,
        kind,
        width,
        ascent,
        descent,
        decorations: Vec::new(),
    });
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

/// The ascent and descent of a stack's first font at `size`: an inline box's
/// content area.
fn content_area(stack: &Stack, size: f32) -> (f32, f32) {
    stack
        .faces
        .first()
        .and_then(|f| f.font.metrics(size).ok())
        .map_or((0.8 * size, 0.2 * size), |m| (m.ascent, -m.descent))
}

/// The paragraph's layout options from its block's style.
fn options(style: &ComputedStyle, width: Option<f32>, size: f32) -> LayoutOptions {
    let mut options = LayoutOptions::new(size);
    // CSS's `direction` is `ltr` unless set (Typeset has no `dir` yet), so
    // a paragraph that starts in Hebrew is still left to right; first-strong
    // detection is for plain text, not CSS.
    options.shape.direction = Some(Direction::LeftToRight);
    options.width = width;
    options.align = match style.text_align {
        TextAlign::Center => Align::Center,
        TextAlign::Right => Align::Right,
        TextAlign::Justify => Align::Justify,
        _ => Align::Left,
    };
    options.line_height = line_height(style.line_height);
    options.wrap = !matches!(style.white_space, WhiteSpace::Nowrap | WhiteSpace::Pre);
    options.break_words = style.overflow_wrap == OverflowWrap::BreakWord;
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
    white_space: WhiteSpace,
    transform: TextTransform,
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
        match transform {
            TextTransform::Uppercase => out.extend(ch.to_uppercase()),
            TextTransform::Lowercase => out.extend(ch.to_lowercase()),
            TextTransform::Capitalize
                if ch.is_alphabetic() && !prev.is_some_and(char::is_alphanumeric) =>
            {
                out.extend(ch.to_uppercase());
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
            .map(|(t, w, x)| collapse(t, *w, *x, &mut last, &mut prev))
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
