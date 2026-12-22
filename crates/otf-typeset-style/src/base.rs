//! The stylesheet under the author's: what each tag looks like before any
//! `style` or class applies. Either the HTML spec's own (its §15.3, which
//! browsers build in), or Tailwind's preflight on top of that.

use otf_typeset_tree::{Element, Node, Tag};

use crate::cascade::Op;
use crate::effects::Effect;
use crate::properties::{ComputedStyle, Declaration as D};
use crate::theme::Theme;
use crate::values::{self, *};

/// The styles tags start from.
///
/// ```
/// use otf_typeset_style::{Base, Length, Media, Theme, compute};
/// use otf_typeset_tree::Tree;
///
/// let tree = Tree::from_json(br#"{"type": "h1"}"#)?;
/// let (theme, page) = (Theme::new(), Media::new(794.0, 1123.0));
/// let h1 = |base| compute(&tree, &theme, base, page).map(|s| s.get(0).unwrap().font_size);
/// assert_eq!(h1(Base::Browser)?, Length::Px(32.0));
/// assert_eq!(h1(Base::Tailwind)?, Length::Px(16.0));
/// # Ok::<(), otf_typeset_tree::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Base {
    /// The HTML spec's built-in stylesheet, as a page with no CSS looks in a
    /// browser: large bold headings, margins around paragraphs and lists,
    /// bullets and numbers, blue underlined links, and `width` and `height`
    /// that leave out padding and borders. The root element stands for the
    /// page's content, so `body`'s 8 px margin is not added.
    #[default]
    Browser,
    /// Tailwind's preflight on top of it, which Tailwind's classes are
    /// written for: no margins, headings the size of text, lists with no
    /// markers, images as blocks, `border-box` sizes, and a line height of
    /// 1.5 in the theme's sans font.
    Tailwind,
}

/// What an element's defaults depend on besides its tag.
pub(crate) struct Context<'a> {
    pub parent: &'a ComputedStyle,
    pub theme: &'a Theme,
    /// How many `ul` and `ol` elements it is inside.
    pub lists: usize,
}

/// `node`'s defaults, in order.
pub(crate) fn defaults(base: Base, node: &Node, cx: &Context<'_>) -> Vec<Op> {
    match base {
        Base::Browser => browser(node, cx),
        Base::Tailwind => {
            // Preflight's `*, ::before, … { box-sizing: border-box; margin: 0;
            // padding: 0; border: 0 solid }`: margins and padding are
            // already 0.
            let mut ops = vec![
                Op::Set(D::BoxSizing(BoxSizing::BorderBox)),
                Op::Set(D::BorderTopWidth(Length::ZERO)),
                Op::Set(D::BorderRightWidth(Length::ZERO)),
                Op::Set(D::BorderBottomWidth(Length::ZERO)),
                Op::Set(D::BorderLeftWidth(Length::ZERO)),
            ];
            ops.extend(border_styles(BorderStyle::Solid).map(Op::Set));
            ops.extend(
                preflight(node, cx.parent, cx.theme)
                    .into_iter()
                    .map(Op::Set),
            );
            ops
        }
    }
}

fn border_styles(style: BorderStyle) -> [D; 4] {
    [
        D::BorderTopStyle(style),
        D::BorderRightStyle(style),
        D::BorderBottomStyle(style),
        D::BorderLeftStyle(style),
    ]
}

/// `margin-block: <em>em`.
fn margin_block(em: f32) -> [D; 2] {
    let margin = LengthAuto::Length(Length::Em(em));
    [D::MarginTop(margin), D::MarginBottom(margin)]
}

fn decoration(underline: bool, line_through: bool) -> D {
    D::TextDecorationLine(Decoration {
        underline,
        line_through,
    })
}

/// An opaque colour from its sRGB bytes.
fn rgb(r: u8, g: u8, b: u8) -> Color {
    let part = |v: u8| f32::from(v) / 255.0;
    Color::Ink(otf_2d_engine_draw::Ink::Rgb(
        otf_2d_engine_draw::Color::from_rgba_f32(part(r), part(g), part(b), 1.0),
    ))
}

/// §15.3.3: `mark { background: yellow; color: black }`.
fn mark() -> [D; 2] {
    [
        D::BackgroundColor(rgb(255, 255, 0)),
        D::Color(Color::black()),
    ]
}

/// `text-align: -internal-center` on `th`: centred, unless something above
/// it sets the alignment.
fn th_align(parent: &ComputedStyle) -> Option<D> {
    (parent.text_align == TextAlign::Start).then_some(D::TextAlign(TextAlign::Center))
}

/// The `display` both stylesheets give a tag; `None` for inline ones.
fn display(tag: Tag) -> Option<Display> {
    Some(match tag {
        Tag::Div
        | Tag::P
        | Tag::Ul
        | Tag::Ol
        | Tag::Section
        | Tag::Article
        | Tag::Header
        | Tag::Footer
        | Tag::Nav
        | Tag::Main
        | Tag::Aside
        | Tag::Figure
        | Tag::Figcaption
        | Tag::Blockquote
        | Tag::Address
        | Tag::H1
        | Tag::H2
        | Tag::H3
        | Tag::H4
        | Tag::H5
        | Tag::H6
        | Tag::Pre
        | Tag::Hr => Display::Block,
        Tag::Li => Display::ListItem,
        Tag::Table => Display::Table,
        Tag::Thead => Display::TableHeaderGroup,
        Tag::Tbody => Display::TableRowGroup,
        Tag::Tfoot => Display::TableFooterGroup,
        Tag::Tr => Display::TableRow,
        Tag::Td | Tag::Th => Display::TableCell,
        _ => return None,
    })
}

/// The browser's `table { border-spacing: 2px }`.
const SPACING: D = D::BorderSpacing(BorderSpacing {
    x: Length::Px(2.0),
    y: Length::Px(2.0),
});

/// The HTML spec's stylesheet (§15.3, "Non-replaced elements"). Images and
/// `svg` have no rule: inline, on the baseline.
fn browser(node: &Node, cx: &Context<'_>) -> Vec<Op> {
    let Node::Element(element) = node else {
        return Vec::new();
    };
    let tag = element.tag;
    let mut d: Vec<D> = display(tag).map(D::Display).into_iter().collect();
    let mut start = None;
    // `font-size: smaller`, as browsers compute it.
    let smaller = D::FontSize(Length::Percent(100.0 / 1.2));
    match tag {
        // §15.3.2.
        Tag::P => d.extend(margin_block(1.0)),
        Tag::Blockquote | Tag::Figure => {
            d.extend(margin_block(1.0));
            let side = LengthAuto::Length(Length::Px(40.0));
            d.extend([D::MarginLeft(side), D::MarginRight(side)]);
        }
        Tag::Address => d.push(D::FontStyle(FontStyle::Italic)),
        Tag::Pre => {
            d.extend(margin_block(1.0));
            d.push(D::FontFamily(vec!["monospace".to_owned()]));
            d.push(D::WhiteSpace(WhiteSpace::Pre));
        }
        // §15.3.3.
        Tag::Strong | Tag::B => d.push(D::FontWeight(FontWeight::Bolder)),
        Tag::Em | Tag::I => d.push(D::FontStyle(FontStyle::Italic)),
        Tag::Code => d.push(D::FontFamily(vec!["monospace".to_owned()])),
        Tag::Small => d.push(smaller),
        Tag::Sub | Tag::Sup => d.extend([
            D::VerticalAlign(if tag == Tag::Sub {
                VerticalAlign::Sub
            } else {
                VerticalAlign::Super
            }),
            D::LineHeight(LineHeight::Normal),
            smaller,
        ]),
        // `:link`: only with an `href`. LinkText is this blue in browsers.
        Tag::A if element.href.is_some() => {
            d.extend([D::Color(rgb(0, 0, 238)), decoration(true, false)]);
        }
        Tag::Mark => d.extend(mark()),
        Tag::U => d.push(decoration(true, false)),
        Tag::S => d.push(decoration(false, true)),
        // §15.3.6.
        Tag::H1 | Tag::H2 | Tag::H3 | Tag::H4 | Tag::H5 | Tag::H6 => {
            let (size, margin) = match tag {
                Tag::H1 => (2.0, 0.67),
                Tag::H2 => (1.5, 0.83),
                Tag::H3 => (1.17, 1.0),
                Tag::H4 => (1.0, 1.33),
                Tag::H5 => (0.83, 1.67),
                _ => (0.67, 2.33),
            };
            d.extend(margin_block(margin));
            d.extend([
                D::FontSize(Length::Em(size)),
                D::FontWeight(FontWeight::Weight(700)),
                // Not in the spec: a heading keeps with what follows it.
                D::BreakAfter(BreakBetween::Avoid),
            ]);
        }
        // §15.3.7.
        Tag::Ul | Tag::Ol => {
            if cx.lists == 0 {
                d.extend(margin_block(1.0));
            }
            d.push(D::ListStyleType(match (tag, cx.lists) {
                (Tag::Ol, _) => ListStyleType::Decimal,
                (_, 0) => ListStyleType::Disc,
                (_, 1) => ListStyleType::Circle,
                _ => ListStyleType::Square,
            }));
            // `padding-inline-start: 40px`.
            start = Some(D::PaddingLeft(Length::Px(40.0)));
        }
        // §15.3.8.
        Tag::Table => d.extend([
            D::BoxSizing(BoxSizing::BorderBox),
            SPACING,
            D::BorderCollapse(BorderCollapse::Separate),
        ]),
        Tag::Thead | Tag::Tbody | Tag::Tfoot | Tag::Tr => {
            d.push(D::VerticalAlign(VerticalAlign::Middle));
        }
        Tag::Td | Tag::Th => {
            let pad = Length::Px(1.0);
            d.extend([
                D::VerticalAlign(cx.parent.vertical_align),
                D::PaddingTop(pad),
                D::PaddingRight(pad),
                D::PaddingBottom(pad),
                D::PaddingLeft(pad),
            ]);
            if tag == Tag::Th {
                d.push(D::FontWeight(FontWeight::Weight(700)));
                d.extend(th_align(cx.parent));
            }
        }
        // §15.3.11: `hr { color: gray; border: 1px inset; margin-block:
        // 0.5em; margin-inline: auto; overflow: hidden }`. `inset` as Chrome
        // draws it for gray: a dark top and left, a light bottom and right.
        Tag::Hr => {
            d.extend(margin_block(0.5));
            d.extend([
                D::MarginLeft(LengthAuto::Auto),
                D::MarginRight(LengthAuto::Auto),
                D::Color(rgb(128, 128, 128)),
                D::Overflow(Overflow::Hidden),
            ]);
            let width = Length::Px(1.0);
            d.extend([
                D::BorderTopWidth(width),
                D::BorderRightWidth(width),
                D::BorderBottomWidth(width),
                D::BorderLeftWidth(width),
            ]);
            d.extend(border_styles(BorderStyle::Solid));
            let (dark, light) = (rgb(154, 154, 154), rgb(238, 238, 238));
            d.extend([
                D::BorderTopColor(dark.clone()),
                D::BorderLeftColor(dark),
                D::BorderBottomColor(light.clone()),
                D::BorderRightColor(light),
            ]);
        }
        _ => {}
    }
    let mut ops: Vec<Op> = d.into_iter().map(Op::Set).collect();
    // Logical: the side follows the element's direction.
    ops.extend(start.map(|d| Op::Effect(Effect::Logical(Box::new(Effect::Set(d))))));
    ops
}

/// Each tag's defaults with Tailwind's preflight over the browser's.
fn preflight(node: &Node, parent: &ComputedStyle, theme: &Theme) -> Vec<D> {
    let element: &Element = match node {
        Node::Element(element) => element,
        // Preflight: `img, svg { display: block; vertical-align: middle }`.
        Node::Image(_) => {
            return vec![
                D::Display(Display::Block),
                D::VerticalAlign(VerticalAlign::Middle),
                D::MaxWidth(Size::Length(Length::Percent(100.0))),
            ];
        }
        Node::Vector(_) => {
            return vec![
                D::Display(Display::Block),
                D::VerticalAlign(VerticalAlign::Middle),
            ];
        }
        Node::Text(_) => return Vec::new(),
    };
    let mono = || {
        theme
            .get("--default-mono-font-family")
            .and_then(|family| values::font_family(family).ok())
            .map(D::FontFamily)
    };
    let mut d: Vec<D> = display(element.tag).map(D::Display).into_iter().collect();
    match element.tag {
        // Preflight: `ol, ul, menu { list-style: none }`.
        Tag::Ul | Tag::Ol => d.push(D::ListStyleType(ListStyleType::None)),
        Tag::Address => d.push(D::FontStyle(FontStyle::Italic)),
        Tag::Mark => d.extend(mark()),
        Tag::H1 | Tag::H2 | Tag::H3 | Tag::H4 | Tag::H5 | Tag::H6 => {
            d.push(D::BreakAfter(BreakBetween::Avoid));
        }
        // Preflight: `table { border-collapse: collapse; border-color:
        // inherit }`.
        Tag::Table => d.extend([
            SPACING,
            D::BorderCollapse(BorderCollapse::Collapse),
            D::BorderTopColor(parent.border_top_color.clone()),
            D::BorderRightColor(parent.border_right_color.clone()),
            D::BorderBottomColor(parent.border_bottom_color.clone()),
            D::BorderLeftColor(parent.border_left_color.clone()),
        ]),
        Tag::Thead | Tag::Tbody | Tag::Tfoot | Tag::Tr => {
            d.push(D::VerticalAlign(VerticalAlign::Middle));
        }
        Tag::Td => d.push(D::VerticalAlign(parent.vertical_align)),
        Tag::Th => {
            d.extend([
                D::VerticalAlign(parent.vertical_align),
                D::FontWeight(FontWeight::Weight(700)),
            ]);
            d.extend(th_align(parent));
        }
        Tag::A => d.push(D::TextDecorationLine(parent.text_decoration_line)),
        Tag::Strong | Tag::B => d.push(D::FontWeight(FontWeight::Bolder)),
        Tag::Em | Tag::I => d.push(D::FontStyle(FontStyle::Italic)),
        Tag::U => d.push(decoration(true, false)),
        Tag::S => d.push(decoration(false, true)),
        Tag::Small => d.push(D::FontSize(Length::Percent(80.0))),
        // Preflight: `sub, sup { font-size: 75%; line-height: 0; position:
        // relative; vertical-align: baseline }`, `sub { bottom: -0.25em }`,
        // `sup { top: -0.5em }`, so they move without growing the line.
        Tag::Sub | Tag::Sup => d.extend([
            D::FontSize(Length::Percent(75.0)),
            D::LineHeight(LineHeight::Number(0.0)),
            D::Position(Position::Relative),
            D::VerticalAlign(VerticalAlign::Baseline),
            if element.tag == Tag::Sub {
                D::Bottom(LengthAuto::Length(Length::Em(-0.25)))
            } else {
                D::Top(LengthAuto::Length(Length::Em(-0.5)))
            },
        ]),
        Tag::Code => {
            d.extend(mono());
            d.push(D::FontSize(Length::Em(1.0)));
        }
        Tag::Pre => {
            d.push(D::WhiteSpace(WhiteSpace::Pre));
            d.extend(mono());
            d.push(D::FontSize(Length::Em(1.0)));
        }
        Tag::Hr => d.extend([
            D::Height(Size::Length(Length::ZERO)),
            D::BorderTopWidth(Length::Px(1.0)),
        ]),
        // Plain blocks, `br` and other inline tags.
        _ => {}
    }
    d
}
