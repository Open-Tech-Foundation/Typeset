//! CSS values: the types computed styles hold, and the parsers for the CSS
//! text that theme variables, arbitrary values (`w-[120px]`) and `style`
//! objects are written in.
//!
//! Parsers return a plain message on failure; callers add which class or
//! property it was.

use otf_2d_engine_draw::{Ink, parse_color};

/// px per CSS unit. `rem` is fixed at 16 px (docs/PLAN.md §4).
const PX_PER_REM: f32 = 16.0;
const PX_PER_IN: f32 = 96.0;

/// A length. Computed styles hold only `Px` and `Percent`; the rest are
/// resolved when styles are computed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    /// CSS px (1/96 in).
    Px(f32),
    /// A multiple of the font size (of the parent, for `font-size`).
    Em(f32),
    /// A percentage of what the property refers to, resolved by layout.
    Percent(f32),
    /// A percentage of the page or image width.
    Vw(f32),
    /// A percentage of the page or image height.
    Vh(f32),
}

impl Length {
    /// Zero px.
    pub const ZERO: Length = Length::Px(0.0);

    #[cfg(feature = "tailwind")]
    fn negate(self) -> Self {
        match self {
            Self::Px(v) => Self::Px(-v),
            Self::Em(v) => Self::Em(-v),
            Self::Percent(v) => Self::Percent(-v),
            Self::Vw(v) => Self::Vw(-v),
            Self::Vh(v) => Self::Vh(-v),
        }
    }

    fn is_negative(self) -> bool {
        match self {
            Self::Px(v) | Self::Em(v) | Self::Percent(v) | Self::Vw(v) | Self::Vh(v) => v < 0.0,
        }
    }
}

/// `width`, `height`, their minimums and maximums, and `flex-basis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    /// `auto`.
    Auto,
    /// `none`, for maximums.
    None,
    /// `min-content`.
    MinContent,
    /// `max-content`.
    MaxContent,
    /// `fit-content`.
    FitContent,
    /// A length.
    Length(Length),
}

/// A length or `auto`: margins and insets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LengthAuto {
    /// `auto`.
    Auto,
    /// A length.
    Length(Length),
}

/// A corner radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Radius {
    /// A length.
    Length(Length),
    /// As round as the box allows (`rounded-full`).
    Full,
}

/// `line-height`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineHeight {
    /// `normal`.
    Normal,
    /// A multiple of the font size; inherited as the number.
    Number(f32),
    /// A length.
    Length(Length),
}

/// A colour.
#[derive(Clone, Debug, PartialEq)]
pub enum Color {
    /// A colour from `otf-2d-engine-draw`'s parser, alpha included.
    Ink(Ink),
    /// `currentcolor`, times an alpha (from `text-current/50`).
    CurrentColor(f32),
    /// `inherit`: the parent's value of the same property.
    Inherit,
}

impl Color {
    /// Fully transparent.
    pub fn transparent() -> Self {
        Self::Ink(Ink::Rgb(otf_2d_engine_draw::Color::from_rgba_f32(
            0.0, 0.0, 0.0, 0.0,
        )))
    }

    /// Opaque black.
    pub fn black() -> Self {
        Self::Ink(Ink::Rgb(otf_2d_engine_draw::Color::from_rgba_f32(
            0.0, 0.0, 0.0, 1.0,
        )))
    }

    /// Whether it paints nothing: an RGB colour with no alpha.
    pub fn is_transparent(&self) -> bool {
        matches!(self, Self::Ink(Ink::Rgb(color)) if color.a <= 0.0)
    }

    /// The colour with its alpha multiplied by `factor` (`0..=1`), as
    /// `color-mix(in oklab, C P%, transparent)` gives.
    pub fn with_alpha(self, factor: f32) -> Result<Self, String> {
        match self {
            Self::Ink(Ink::Rgb(color)) => {
                Ok(Self::Ink(Ink::Rgb(color.with_alpha_multiplied(factor))))
            }
            Self::CurrentColor(alpha) => Ok(Self::CurrentColor(alpha * factor)),
            Self::Ink(_) => Err("an opacity on a print colour".into()),
            Self::Inherit => Err("an opacity on \"inherit\"".into()),
        }
    }
}

/// `display`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Display {
    /// `block`.
    Block,
    /// `inline`.
    Inline,
    /// `inline-block`.
    InlineBlock,
    /// `flex`.
    Flex,
    /// `grid`.
    Grid,
    /// `none`.
    None,
    /// `list-item`, an `li`'s default: a block with a marker
    /// (`list-style-type`) beside it.
    ListItem,
    /// A `table`'s default.
    Table,
    /// A `thead`'s default.
    TableHeaderGroup,
    /// A `tbody`'s default.
    TableRowGroup,
    /// A `tfoot`'s default.
    TableFooterGroup,
    /// A `tr`'s default.
    TableRow,
    /// A `th`'s or `td`'s default.
    TableCell,
}

/// `position`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    /// `static`.
    Static,
    /// `relative`.
    Relative,
    /// `absolute`.
    Absolute,
    /// `fixed`: repeated on every page, placed on the whole sheet (D6).
    Fixed,
}

/// `overflow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overflow {
    /// `visible`.
    Visible,
    /// `hidden`.
    Hidden,
}

/// `border-*-style`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderStyle {
    /// `none`.
    None,
    /// `solid`.
    Solid,
    /// `dashed`.
    Dashed,
    /// `dotted`.
    Dotted,
    /// `double`: two lines, each a third of the width.
    Double,
}

/// `flex-direction`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlexDirection {
    /// `row`.
    Row,
    /// `row-reverse`.
    RowReverse,
    /// `column`.
    Column,
    /// `column-reverse`.
    ColumnReverse,
}

/// `flex-wrap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlexWrap {
    /// `nowrap`.
    Nowrap,
    /// `wrap`.
    Wrap,
    /// `wrap-reverse`.
    WrapReverse,
}

/// `justify-content` and `align-content`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentAlign {
    /// `normal`.
    Normal,
    /// `flex-start`.
    Start,
    /// `flex-end`.
    End,
    /// `center`.
    Center,
    /// `space-between`.
    SpaceBetween,
    /// `space-around`.
    SpaceAround,
    /// `space-evenly`.
    SpaceEvenly,
    /// `stretch`.
    Stretch,
}

/// `align-items`, and `align-self` other than `auto`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemAlign {
    /// `normal`, which behaves as `stretch`.
    Normal,
    /// `flex-start`.
    Start,
    /// `flex-end`.
    End,
    /// `center`.
    Center,
    /// `baseline`.
    Baseline,
    /// `stretch`.
    Stretch,
}

/// `align-self`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfAlign {
    /// `auto`: the parent's `align-items`.
    Auto,
    /// Any other value.
    Item(ItemAlign),
}

/// One edge of a grid track's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Breadth {
    /// A length.
    Length(Length),
    /// A share of the free space (`fr`).
    Fr(f32),
    /// `auto`.
    Auto,
    /// `min-content`.
    MinContent,
    /// `max-content`.
    MaxContent,
}

/// A grid track: its minimum and maximum size. `200px` is both, `1fr` is
/// `auto` to `1fr`, `minmax(0, 1fr)` is `0` to `1fr`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    /// The minimum.
    pub min: Breadth,
    /// The maximum.
    pub max: Breadth,
}

/// `grid-template-columns` and `grid-template-rows`.
#[derive(Clone, Debug, PartialEq)]
pub enum Tracks {
    /// `none`: implicit tracks only.
    None,
    /// Explicit tracks, `repeat()` expanded.
    List(Vec<Track>),
}

/// `grid-column` and `grid-row`, as far as Typeset places items: in order,
/// spanning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridSpan {
    /// `auto`: one track.
    Auto,
    /// `span N / span N`.
    Span(u32),
    /// `1 / -1`: every explicit track.
    Full,
}

/// `font-weight`. Computed styles hold only `Weight`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontWeight {
    /// 1 to 1000.
    Weight(u16),
    /// `bolder` than the parent.
    Bolder,
    /// `lighter` than the parent.
    Lighter,
}

/// `font-style`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontStyle {
    /// `normal`.
    Normal,
    /// `italic`.
    Italic,
}

/// `text-align`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    /// `start`: the paragraph's start edge, left in left-to-right text.
    Start,
    /// `end`: its end edge.
    End,
    /// `left`.
    Left,
    /// `center`.
    Center,
    /// `right`.
    Right,
    /// `justify`.
    Justify,
}

/// CSS `direction`, which HTML's `dir` sets: the base direction of the
/// paragraphs inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// `ltr`.
    Ltr,
    /// `rtl`.
    Rtl,
}

pub(crate) const DIRECTION: &[(&str, Direction)] =
    &[("ltr", Direction::Ltr), ("rtl", Direction::Rtl)];

/// `text-decoration-line`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Decoration {
    /// `underline`.
    pub underline: bool,
    /// `line-through`.
    pub line_through: bool,
}

/// `text-decoration-style`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecorationStyle {
    /// `solid`.
    Solid,
    /// `double`: two lines.
    Double,
    /// `dotted`.
    Dotted,
    /// `dashed`.
    Dashed,
    /// `wavy`.
    Wavy,
}

/// `text-decoration-thickness`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DecorationThickness {
    /// `auto`: the font's.
    Auto,
    /// `from-font`: the font's.
    FromFont,
    /// A length (px once computed) or a percentage of 1em.
    Length(Length),
}

pub(crate) const DECORATION_STYLE: &[(&str, DecorationStyle)] = &[
    ("solid", DecorationStyle::Solid),
    ("double", DecorationStyle::Double),
    ("dotted", DecorationStyle::Dotted),
    ("dashed", DecorationStyle::Dashed),
    ("wavy", DecorationStyle::Wavy),
];

/// `text-decoration-thickness`: `auto`, `from-font` or a length.
pub(crate) fn decoration_thickness(text: &str) -> Result<DecorationThickness, String> {
    match text.trim() {
        "auto" => Ok(DecorationThickness::Auto),
        "from-font" => Ok(DecorationThickness::FromFont),
        other => non_negative(other).map(DecorationThickness::Length),
    }
}

/// `text-transform`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextTransform {
    /// `none`.
    None,
    /// `uppercase`.
    Uppercase,
    /// `lowercase`.
    Lowercase,
    /// `capitalize`.
    Capitalize,
}

/// `vertical-align`: where an inline box sits on its line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VerticalAlign {
    /// `baseline`: its baseline on the parent's.
    Baseline,
    /// `top`: its top on the line box's.
    Top,
    /// `middle`: its middle half the parent's x-height above the parent's
    /// baseline.
    Middle,
    /// `bottom`: its bottom on the line box's.
    Bottom,
    /// `text-top`: its top on the top of the parent's font.
    TextTop,
    /// `text-bottom`: its bottom on the bottom of the parent's font.
    TextBottom,
    /// `sub`: lowered as for a subscript.
    Sub,
    /// `super`: raised as for a superscript.
    Super,
    /// A length (raised by it; px once computed) or a percentage of the
    /// box's own line height.
    Length(Length),
}

/// `text-overflow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextOverflow {
    /// `clip`.
    Clip,
    /// `ellipsis`.
    Ellipsis,
}

/// `white-space`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhiteSpace {
    /// `normal`.
    Normal,
    /// `nowrap`.
    Nowrap,
    /// `pre`.
    Pre,
    /// `pre-line`.
    PreLine,
    /// `pre-wrap`.
    PreWrap,
    /// `break-spaces`.
    BreakSpaces,
}

/// `overflow-wrap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverflowWrap {
    /// `normal`.
    Normal,
    /// `break-word`.
    BreakWord,
}

/// `z-index`: a box's place in its stacking context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZIndex {
    /// `auto`: no stacking context of its own.
    Auto,
    /// A whole number: a stacking context, painted in that order.
    Index(i32),
}

/// `z-index`: `auto` or a whole number.
pub(crate) fn z_index(text: &str) -> Result<ZIndex, String> {
    let text = text.trim();
    if text == "auto" {
        return Ok(ZIndex::Auto);
    }
    text.parse::<i32>()
        .map(ZIndex::Index)
        .map_err(|_| format!("\"{text}\" is not a z-index"))
}

/// `word-break`: where lines may break between letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordBreak {
    /// `normal`: at the usual break opportunities.
    Normal,
    /// `break-all`: between any two letters, as well.
    BreakAll,
    /// `keep-all`: never inside words, even in CJK text.
    KeepAll,
}

/// Line clamping (`line-clamp-*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineClamp {
    /// No clamp.
    None,
    /// At most this many lines, the last ending in an ellipsis.
    Lines(u32),
}

/// Where a linear gradient points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GradientDirection {
    /// An angle in degrees, clockwise from "to top".
    Angle(f32),
    /// `to` a side or corner: `x` is -1 (left), 0 or 1 (right), `y` is -1
    /// (top), 0 or 1 (bottom).
    To {
        /// Horizontal.
        x: i8,
        /// Vertical.
        y: i8,
    },
}

/// The colour space a gradient blends in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interpolation {
    /// sRGB.
    Srgb,
    /// Oklab, as Tailwind asks for.
    Oklab,
}

/// A gradient stop.
#[derive(Clone, Debug, PartialEq)]
pub struct GradientStop {
    /// The colour.
    pub color: Color,
    /// Where it sits along the gradient, if given.
    pub position: Option<Length>,
}

/// A `linear-gradient()`.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    /// Its direction.
    pub direction: GradientDirection,
    /// The space it blends in.
    pub interpolation: Interpolation,
    /// Its stops, at least two.
    pub stops: Vec<GradientStop>,
}

/// A `radial-gradient()`'s ending shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadialShape {
    /// `circle`.
    Circle,
    /// `ellipse`.
    Ellipse,
}

/// How far a radial gradient's ending shape reaches (CSS Images 3 §3.2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadialExtent {
    /// `closest-side`.
    ClosestSide,
    /// `closest-corner`.
    ClosestCorner,
    /// `farthest-side`.
    FarthestSide,
    /// `farthest-corner`, the default.
    FarthestCorner,
}

/// A radial gradient's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RadialSize {
    /// An extent keyword.
    Extent(RadialExtent),
    /// A circle's radius (a length, never a percentage).
    Radius(Length),
    /// An ellipse's horizontal and vertical radii; percentages are of the
    /// gradient box's width and height.
    Radii(Length, Length),
}

/// One axis of a `<position>`: an offset from the start (left or top) or
/// from the end (right or bottom) of the box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PositionAxis {
    /// The offset; a percentage is of the box's size on this axis.
    pub offset: Length,
    /// Whether it is measured from the end.
    pub from_end: bool,
}

impl PositionAxis {
    /// `offset` from the start.
    pub const fn start(offset: Length) -> Self {
        Self {
            offset,
            from_end: false,
        }
    }

    /// The middle: 50% from the start.
    pub const CENTER: Self = Self::start(Length::Percent(50.0));
}

/// A `<position>`, as `at` gives a radial gradient's centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientCenter {
    /// Horizontal.
    pub x: PositionAxis,
    /// Vertical.
    pub y: PositionAxis,
}

impl GradientCenter {
    /// `center`.
    pub const CENTER: Self = Self {
        x: PositionAxis::CENTER,
        y: PositionAxis::CENTER,
    };
}

/// A `radial-gradient()`.
#[derive(Clone, Debug, PartialEq)]
pub struct RadialGradient {
    /// Circle or ellipse.
    pub shape: RadialShape,
    /// How big.
    pub size: RadialSize,
    /// Its centre, in the gradient box.
    pub center: GradientCenter,
    /// The space it blends in.
    pub interpolation: Interpolation,
    /// Its stops, at least two.
    pub stops: Vec<GradientStop>,
}

/// What comes before a `radial-gradient()`'s stops: what Tailwind keeps in
/// `--tw-gradient-position` for `bg-radial`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RadialPrelude {
    pub(crate) shape: RadialShape,
    pub(crate) size: RadialSize,
    pub(crate) center: GradientCenter,
    /// `in <space>`, if written.
    pub(crate) interpolation: Option<Interpolation>,
}

/// `background-image`.
#[derive(Clone, Debug, PartialEq)]
pub enum BackgroundImage {
    /// `none`.
    None,
    /// A linear gradient.
    Linear(LinearGradient),
    /// A radial gradient.
    Radial(RadialGradient),
}

/// `scale`, as factors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    /// Horizontal.
    pub x: f32,
    /// Vertical.
    pub y: f32,
}

/// `box-sizing`: what `width` and `height` (and their minimums and maximums)
/// measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxSizing {
    /// `content-box`: the content alone; padding and borders add to it.
    ContentBox,
    /// `border-box`: the whole box, padding and borders included.
    BorderBox,
}

pub(crate) const BOX_SIZING: &[(&str, BoxSizing)] = &[
    ("content-box", BoxSizing::ContentBox),
    ("border-box", BoxSizing::BorderBox),
];

/// `list-style-type`: the marker beside a `list-item` box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ListStyleType {
    /// `none`: no marker.
    None,
    /// `disc`: a filled circle.
    Disc,
    /// `circle`: a hollow circle.
    Circle,
    /// `square`: a filled square.
    Square,
    /// `decimal`: 1, 2, 3.
    Decimal,
    /// `lower-alpha`: a, b, c, …, z, aa.
    LowerAlpha,
    /// `upper-alpha`: A, B, C.
    UpperAlpha,
    /// `lower-roman`: i, ii, iii.
    LowerRoman,
    /// `upper-roman`: I, II, III.
    UpperRoman,
}

pub(crate) const LIST_STYLE_TYPE: &[(&str, ListStyleType)] = &[
    ("none", ListStyleType::None),
    ("disc", ListStyleType::Disc),
    ("circle", ListStyleType::Circle),
    ("square", ListStyleType::Square),
    ("decimal", ListStyleType::Decimal),
    ("lower-alpha", ListStyleType::LowerAlpha),
    ("lower-latin", ListStyleType::LowerAlpha),
    ("upper-alpha", ListStyleType::UpperAlpha),
    ("upper-latin", ListStyleType::UpperAlpha),
    ("lower-roman", ListStyleType::LowerRoman),
    ("upper-roman", ListStyleType::UpperRoman),
];

impl ListStyleType {
    /// The text of the `n`th item's marker, its suffix included (`"3. "`);
    /// `None` for the drawn ones and `none`. Outside its range a system
    /// falls back to decimal, as CSS Counter Styles 3 has it.
    pub fn text(self, n: u32) -> Option<String> {
        let alpha = |first: u8| {
            let mut digits = Vec::new();
            let mut n = n;
            while n > 0 {
                n -= 1;
                digits.push(char::from(first + (n % 26) as u8));
                n /= 26;
            }
            digits.iter().rev().collect::<String>()
        };
        let roman = || {
            const PARTS: [(u32, &str); 13] = [
                (1000, "m"),
                (900, "cm"),
                (500, "d"),
                (400, "cd"),
                (100, "c"),
                (90, "xc"),
                (50, "l"),
                (40, "xl"),
                (10, "x"),
                (9, "ix"),
                (5, "v"),
                (4, "iv"),
                (1, "i"),
            ];
            let mut left = if n < 4000 { n } else { 0 };
            let mut out = String::new();
            for (value, digits) in PARTS {
                while left >= value {
                    left -= value;
                    out.push_str(digits);
                }
            }
            out
        };
        let number = match self {
            Self::None | Self::Disc | Self::Circle | Self::Square => return None,
            Self::Decimal => String::new(),
            Self::LowerAlpha => alpha(b'a'),
            Self::UpperAlpha => alpha(b'A'),
            Self::LowerRoman => roman(),
            Self::UpperRoman => roman().to_uppercase(),
        };
        Some(if number.is_empty() {
            format!("{n}. ")
        } else {
            format!("{number}. ")
        })
    }
}

/// `list-style-position`: only `outside`, beside the box; `inside` is
/// `ERR_TYPESET_UNSUPPORTED`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ListStylePosition {
    /// `outside`.
    Outside,
}

/// `border-collapse`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderCollapse {
    /// `separate`: each cell has its own borders, `border-spacing` apart.
    Separate,
    /// `collapse`: neighbouring borders merge into one, the widest winning.
    Collapse,
}

/// `table-layout`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableLayout {
    /// `auto`: columns as wide as their content asks.
    Auto,
    /// `fixed`: columns from the first row's widths alone.
    Fixed,
}

/// `border-spacing`: between cells, and between them and the table's
/// edges, in the separate model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderSpacing {
    /// Horizontal.
    pub x: Length,
    /// Vertical.
    pub y: Length,
}

pub(crate) const BORDER_COLLAPSE: &[(&str, BorderCollapse)] = &[
    ("separate", BorderCollapse::Separate),
    ("collapse", BorderCollapse::Collapse),
];
pub(crate) const TABLE_LAYOUT: &[(&str, TableLayout)] =
    &[("auto", TableLayout::Auto), ("fixed", TableLayout::Fixed)];

pub(crate) fn border_spacing(text: &str) -> Result<BorderSpacing, String> {
    let one = |t: &str| non_negative(t);
    match words(text).as_slice() {
        [both] => {
            let v = one(both)?;
            Ok(BorderSpacing { x: v, y: v })
        }
        [x, y] => Ok(BorderSpacing {
            x: one(x)?,
            y: one(y)?,
        }),
        _ => Err(format!("\"{}\" is not a border spacing", text.trim())),
    }
}

/// `translate`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Translate {
    /// Horizontal; a percentage is of the box's own width.
    pub x: Length,
    /// Vertical; a percentage is of the box's own height.
    pub y: Length,
}

/// `mix-blend-mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

/// `object-fit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectFit {
    /// `fill`.
    Fill,
    /// `contain`.
    Contain,
    /// `cover`.
    Cover,
}

/// `break-before` and `break-after`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum BreakBetween {
    Auto,
    Avoid,
    AvoidPage,
    Page,
    Left,
    Right,
    /// The next page is a right page in a left-to-right document, a left
    /// page in a right-to-left one (`style` objects only: Tailwind has no
    /// class for it).
    Recto,
    /// The opposite of [`Recto`](Self::Recto).
    Verso,
    Column,
    All,
}

/// `box-decoration-break`: how a box broken across pages or lines draws its
/// pieces. Only `slice` is supported; `clone` is `ERR_TYPESET_UNSUPPORTED`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxDecorationBreak {
    /// Each piece is a slice of the whole box: no border, padding or
    /// rounded corners where it is cut.
    Slice,
}

/// `break-inside`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum BreakInside {
    Auto,
    Avoid,
    AvoidPage,
    AvoidColumn,
}

// ---- Parsing ----------------------------------------------------------------

/// Splits on whitespace outside parentheses and quotes.
pub(crate) fn words(text: &str) -> Vec<&str> {
    split_top(text, |c| c.is_ascii_whitespace())
}

/// Splits on commas outside parentheses and quotes, trimming each part.
pub(crate) fn commas(text: &str) -> Vec<&str> {
    split_top(text, |c| c == ',')
        .into_iter()
        .map(str::trim)
        .collect()
}

fn split_top(text: &str, at: impl Fn(char) -> bool) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '(' => depth += 1,
            None if c == ')' => depth -= 1,
            None if depth == 0 && at(c) => {
                if let Some(part) = text.get(start..i)
                    && !part.trim().is_empty()
                {
                    parts.push(part);
                }
                start = i + c.len_utf8();
            }
            None => {}
        }
    }
    if let Some(part) = text.get(start..)
        && !part.trim().is_empty()
    {
        parts.push(part);
    }
    parts
}

/// `name(args)` as `(name, args)`, the name lowercased.
pub(crate) fn function(text: &str) -> Option<(String, &str)> {
    let text = text.trim();
    let open = text.find('(')?;
    let name = text.get(..open)?;
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return None;
    }
    let args = text.get(open + 1..)?.strip_suffix(')')?;
    Some((name.to_ascii_lowercase(), args))
}

/// A CSS number: sign, digits, point, exponent; finite.
pub(crate) fn number(text: &str) -> Option<f32> {
    let text = text.trim();
    let valid = !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'e' | b'E'))
        && text.bytes().any(|b| b.is_ascii_digit());
    if !valid {
        return None;
    }
    text.parse::<f32>().ok().filter(|n| n.is_finite())
}

/// Splits `12.5px` into `(12.5, "px")`.
fn dimension(text: &str) -> Option<(f32, &str)> {
    let text = text.trim();
    let split = text
        .char_indices()
        .find(|&(i, c)| {
            c.is_ascii_alphabetic() && !(matches!(c, 'e' | 'E') && exponent_at(text, i)) || c == '%'
        })
        .map_or(text.len(), |(i, _)| i);
    let digits = text.get(..split)?;
    if digits.ends_with(char::is_whitespace) {
        return None;
    }
    let value = number(digits)?;
    Some((value, text.get(split..)?))
}

/// Whether the `e` at `i` is an exponent (`1e3`), not a unit (`1em`).
fn exponent_at(text: &str, i: usize) -> bool {
    let next = text.get(i + 1..).and_then(|rest| rest.chars().next());
    let prev_digit = text
        .get(..i)
        .and_then(|before| before.chars().last())
        .is_some_and(|c| c.is_ascii_digit() || c == '.');
    prev_digit
        && match next {
            Some(c) if c.is_ascii_digit() => true,
            Some('+' | '-') => text
                .get(i + 2..)
                .and_then(|rest| rest.chars().next())
                .is_some_and(|c| c.is_ascii_digit()),
            _ => false,
        }
}

/// A length or percentage. Unitless 0 is 0 px.
pub(crate) fn length(text: &str) -> Result<Length, String> {
    let fail = || format!("\"{}\" is not a length", text.trim());
    let (value, unit) = dimension(text).ok_or_else(fail)?;
    Ok(match unit.to_ascii_lowercase().as_str() {
        "" if value == 0.0 => Length::Px(0.0),
        "px" => Length::Px(value),
        "rem" => Length::Px(value * PX_PER_REM),
        "em" => Length::Em(value),
        "%" => Length::Percent(value),
        "vw" | "dvw" | "svw" | "lvw" => Length::Vw(value),
        "vh" | "dvh" | "svh" | "lvh" => Length::Vh(value),
        "in" => Length::Px(value * PX_PER_IN),
        "cm" => Length::Px(value * PX_PER_IN / 2.54),
        "mm" => Length::Px(value * PX_PER_IN / 25.4),
        "q" => Length::Px(value * PX_PER_IN / 101.6),
        "pt" => Length::Px(value * PX_PER_IN / 72.0),
        "pc" => Length::Px(value * PX_PER_IN / 6.0),
        _ => return Err(fail()),
    })
}

/// A length that must not be negative.
pub(crate) fn non_negative(text: &str) -> Result<Length, String> {
    let value = length(text)?;
    if value.is_negative() {
        return Err(format!("\"{}\" must not be negative", text.trim()));
    }
    Ok(value)
}

#[cfg(feature = "tailwind")]
/// `value`, if it is not negative.
pub(crate) fn non_negative_length(value: Length) -> Result<Length, String> {
    if value.is_negative() {
        return Err("a length must not be negative".into());
    }
    Ok(value)
}

#[cfg(feature = "tailwind")]
/// A length, negated if `negative`.
pub(crate) fn signed(value: Length, negative: bool) -> Length {
    if negative { value.negate() } else { value }
}

/// An angle, in degrees.
pub(crate) fn angle(text: &str) -> Result<f32, String> {
    let fail = || format!("\"{}\" is not an angle", text.trim());
    let (value, unit) = dimension(text).ok_or_else(fail)?;
    Ok(match unit.to_ascii_lowercase().as_str() {
        "deg" => value,
        "" if value == 0.0 => 0.0,
        "turn" => value * 360.0,
        "rad" => value.to_degrees(),
        "grad" => value * 0.9,
        _ => return Err(fail()),
    })
}

/// A number or a percentage, as a fraction (`50%` is 0.5).
pub(crate) fn number_or_percent(text: &str) -> Result<f32, String> {
    let fail = || format!("\"{}\" is not a number or a percentage", text.trim());
    let (value, unit) = dimension(text).ok_or_else(fail)?;
    match unit {
        "" => Ok(value),
        "%" => Ok(value / 100.0),
        _ => Err(fail()),
    }
}

pub(crate) fn size(text: &str) -> Result<Size, String> {
    Ok(match text.trim() {
        "auto" => Size::Auto,
        "none" => Size::None,
        "min-content" => Size::MinContent,
        "max-content" => Size::MaxContent,
        "fit-content" => Size::FitContent,
        other => Size::Length(non_negative(other)?),
    })
}

pub(crate) fn length_auto(text: &str) -> Result<LengthAuto, String> {
    Ok(match text.trim() {
        "auto" => LengthAuto::Auto,
        other => LengthAuto::Length(length(other)?),
    })
}

pub(crate) fn radius(text: &str) -> Result<Radius, String> {
    let text = text.trim();
    if text == "calc(infinity * 1px)" {
        return Ok(Radius::Full);
    }
    Ok(Radius::Length(non_negative(text)?))
}

pub(crate) fn line_height(text: &str) -> Result<LineHeight, String> {
    let text = text.trim();
    if text == "normal" {
        return Ok(LineHeight::Normal);
    }
    if let Some(value) = number(text) {
        if value < 0.0 {
            return Err(format!("\"{text}\" must not be negative"));
        }
        return Ok(LineHeight::Number(value));
    }
    Ok(LineHeight::Length(non_negative(text)?))
}

/// A colour: anything `otf-2d-engine-draw` parses, `currentcolor`,
/// `inherit`, or `color-mix(in oklab, <colour> <percentage>, transparent)`.
/// Reads SVG's `fill` or `stroke`: `none` (as transparent) or a CSS colour,
/// `currentColor` included.
///
/// # Errors
///
/// Why the text is neither.
pub fn svg_paint(text: &str) -> Result<Color, String> {
    if text.trim() == "none" {
        return Ok(Color::transparent());
    }
    color(text)
}

/// `stroke-width`: a length, or a bare number of px (user units).
pub(crate) fn stroke_width(text: &str) -> Result<Length, String> {
    match number(text.trim()) {
        Some(n) if n < 0.0 => Err(format!("\"{text}\" must not be negative")),
        Some(n) => Ok(Length::Px(n)),
        None => non_negative(text),
    }
}

pub(crate) fn color(text: &str) -> Result<Color, String> {
    let text = text.trim();
    match text.to_ascii_lowercase().as_str() {
        "currentcolor" => return Ok(Color::CurrentColor(1.0)),
        "inherit" => return Ok(Color::Inherit),
        _ => {}
    }
    if let Some((name, args)) = function(text)
        && name == "color-mix"
    {
        let parts = commas(args);
        let [space, mixed, other] = parts.as_slice() else {
            return Err(format!("\"{text}\" is not a colour Typeset mixes"));
        };
        if !space.eq_ignore_ascii_case("in oklab") || !other.eq_ignore_ascii_case("transparent") {
            return Err(format!("\"{text}\" is not a colour Typeset mixes"));
        }
        let mixed_words = words(mixed);
        let (base, share) = match mixed_words.split_last() {
            Some((last, rest)) if last.ends_with('%') && !rest.is_empty() => {
                (rest.join(" "), number_or_percent(last)?)
            }
            _ => return Err(format!("\"{text}\" is not a colour Typeset mixes")),
        };
        return color(&base)?.with_alpha(share.clamp(0.0, 1.0));
    }
    parse_color(text)
        .map(Color::Ink)
        .map_err(|e| format!("\"{text}\" is not a colour ({e})"))
}

/// A font family list, names unquoted.
pub(crate) fn font_family(text: &str) -> Result<Vec<String>, String> {
    let mut families = Vec::new();
    for part in commas(text) {
        let name = if let Some(quoted) = part
            .strip_prefix('"')
            .and_then(|p| p.strip_suffix('"'))
            .or_else(|| part.strip_prefix('\'').and_then(|p| p.strip_suffix('\'')))
        {
            quoted.to_owned()
        } else {
            words(part).join(" ")
        };
        if name.is_empty() {
            return Err(format!("\"{text}\" has an empty font family"));
        }
        families.push(name);
    }
    if families.is_empty() {
        return Err("no font family".into());
    }
    Ok(families)
}

pub(crate) fn font_weight(text: &str) -> Result<FontWeight, String> {
    Ok(match text.trim() {
        "normal" => FontWeight::Weight(400),
        "bold" => FontWeight::Weight(700),
        "bolder" => FontWeight::Bolder,
        "lighter" => FontWeight::Lighter,
        other => match number(other) {
            Some(w) if (1.0..=1000.0).contains(&w) && w.fract() == 0.0 => {
                FontWeight::Weight(w as u16)
            }
            _ => return Err(format!("\"{other}\" is not a font weight from 1 to 1000")),
        },
    })
}

fn breadth(text: &str) -> Result<Breadth, String> {
    let text = text.trim();
    Ok(match text {
        "auto" => Breadth::Auto,
        "min-content" => Breadth::MinContent,
        "max-content" => Breadth::MaxContent,
        _ => match dimension(text) {
            Some((value, "fr")) if value >= 0.0 => Breadth::Fr(value),
            _ => Breadth::Length(non_negative(text)?),
        },
    })
}

fn track(text: &str) -> Result<Track, String> {
    if let Some((name, args)) = function(text) {
        if name != "minmax" {
            return Err(format!("\"{text}\" is not a grid track"));
        }
        let [min, max] = commas(args)[..] else {
            return Err(format!("\"{text}\" is not a grid track"));
        };
        return Ok(Track {
            min: breadth(min)?,
            max: breadth(max)?,
        });
    }
    let value = breadth(text)?;
    Ok(match value {
        Breadth::Fr(_) => Track {
            min: Breadth::Auto,
            max: value,
        },
        _ => Track {
            min: value,
            max: value,
        },
    })
}

/// The most tracks a template may expand to.
const MAX_TRACKS: usize = 1000;

pub(crate) fn tracks(text: &str) -> Result<Tracks, String> {
    let text = text.trim();
    if text == "none" {
        return Ok(Tracks::None);
    }
    let mut list = Vec::new();
    for word in words(text) {
        match function(word) {
            Some((name, args)) if name == "repeat" => {
                let parts = commas(args);
                let [count, inner] = parts.as_slice() else {
                    return Err(format!("\"{word}\" is not a repeat()"));
                };
                let count = match number(count) {
                    Some(n) if n >= 1.0 && n.fract() == 0.0 && (n as usize) <= MAX_TRACKS => {
                        n as usize
                    }
                    _ => {
                        return Err(format!(
                            "\"{count}\" is not a repeat count from 1 to {MAX_TRACKS}"
                        ));
                    }
                };
                let inner: Vec<Track> = words(inner)
                    .into_iter()
                    .map(track)
                    .collect::<Result<_, _>>()?;
                for _ in 0..count {
                    list.extend_from_slice(&inner);
                }
            }
            _ => list.push(track(word)?),
        }
        if list.len() > MAX_TRACKS {
            return Err(format!("more than {MAX_TRACKS} grid tracks"));
        }
    }
    if list.is_empty() {
        return Err("no grid tracks".into());
    }
    Ok(Tracks::List(list))
}

pub(crate) fn grid_span(text: &str) -> Result<GridSpan, String> {
    let text = text.trim();
    if text == "auto" {
        return Ok(GridSpan::Auto);
    }
    let parts: Vec<&str> = text.split('/').map(str::trim).collect();
    match parts.as_slice() {
        ["1", "-1"] => Ok(GridSpan::Full),
        [a, b] if a == b => span_of(a).map(GridSpan::Span),
        [a] => span_of(a).map(GridSpan::Span),
        _ => Err(format!(
            "grid-column \"{text}\" (Typeset places items in order: \"span N\" or \"1 / -1\")"
        )),
    }
}

fn span_of(text: &str) -> Result<u32, String> {
    let count = text
        .strip_prefix("span")
        .map(str::trim)
        .and_then(number)
        .filter(|n| *n >= 1.0 && n.fract() == 0.0 && *n <= MAX_TRACKS as f32);
    count
        .map(|n| n as u32)
        .ok_or_else(|| format!("\"{text}\" is not \"span N\" with N from 1 to {MAX_TRACKS}"))
}

fn gradient_direction(text: &str) -> Result<GradientDirection, String> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix("to ") {
        let (mut x, mut y) = (0i8, 0i8);
        for word in words(rest) {
            match word {
                "left" if x == 0 => x = -1,
                "right" if x == 0 => x = 1,
                "top" if y == 0 => y = -1,
                "bottom" if y == 0 => y = 1,
                _ => return Err(format!("\"{text}\" is not a gradient direction")),
            }
        }
        if x == 0 && y == 0 {
            return Err(format!("\"{text}\" is not a gradient direction"));
        }
        return Ok(GradientDirection::To { x, y });
    }
    angle(text).map(GradientDirection::Angle)
}

/// Whether a colour, as written, is one CSS Color 4 §13.3 calls
/// sRGB-interpolating: one whose computed value is `rgb()` in the legacy
/// syntax (hex, named, `rgb()`, `hsl()`, `hwb()`), `transparent` or
/// `currentcolor`. A gradient of only these blends in sRGB by default.
pub(crate) fn srgb_interpolating(text: &str) -> bool {
    let t = text.trim().to_ascii_lowercase();
    t.starts_with('#')
        || ["rgb(", "rgba(", "hsl(", "hsla(", "hwb("]
            .iter()
            .any(|f| t.starts_with(f))
        || (!t.is_empty() && t.bytes().all(|b| b.is_ascii_alphabetic()))
}

/// The space a gradient with no `in` blends in (CSS Images 4 §3.5.2, CSS
/// Color 4 §13.3): Oklab, unless every colour is sRGB-interpolating.
pub(crate) fn default_interpolation(all_srgb: bool) -> Interpolation {
    if all_srgb {
        Interpolation::Srgb
    } else {
        Interpolation::Oklab
    }
}

fn interpolation_space(space: &str) -> Result<Interpolation, String> {
    match space.trim() {
        "oklab" => Ok(Interpolation::Oklab),
        "srgb" => Ok(Interpolation::Srgb),
        other => Err(format!("gradient colour space \"{other}\"")),
    }
}

/// A gradient's colour stops, and whether every colour is
/// sRGB-interpolating.
fn gradient_stops<'a>(
    parts: impl Iterator<Item = &'a str>,
) -> Result<(Vec<GradientStop>, bool), String> {
    let mut stops = Vec::new();
    let mut all_srgb = true;
    for part in parts {
        let mut stop_words = words(part);
        let position = match stop_words.last() {
            Some(last) if stop_words.len() > 1 && length(last).is_ok() => {
                let position = length(last)?;
                stop_words.pop();
                Some(position)
            }
            _ => None,
        };
        let text = stop_words.join(" ");
        all_srgb &= srgb_interpolating(&text);
        stops.push(GradientStop {
            color: color(&text)?,
            position,
        });
    }
    if stops.len() < 2 {
        return Err("a gradient needs two colours or more".into());
    }
    Ok((stops, all_srgb))
}

/// One axis of a position, written as a keyword or a length.
fn axis_value(word: &str, horizontal: bool) -> Option<PositionAxis> {
    let (start, end) = if horizontal {
        ("left", "right")
    } else {
        ("top", "bottom")
    };
    match word {
        w if w == start => Some(PositionAxis::start(Length::Percent(0.0))),
        w if w == end => Some(PositionAxis {
            offset: Length::Percent(0.0),
            from_end: true,
        }),
        "center" => Some(PositionAxis::CENTER),
        w => length(w).ok().map(PositionAxis::start),
    }
}

/// A `<position>` (CSS Values 4 §9.1): one, two or four values.
pub(crate) fn position(text: &str) -> Result<GradientCenter, String> {
    let bad = || format!("\"{}\" is not a position", text.trim());
    let is_y = |w: &str| matches!(w, "top" | "bottom");
    let is_x = |w: &str| matches!(w, "left" | "right");
    match words(text).as_slice() {
        [one] => {
            if is_y(one) {
                Ok(GradientCenter {
                    x: PositionAxis::CENTER,
                    y: axis_value(one, false).ok_or_else(bad)?,
                })
            } else {
                Ok(GradientCenter {
                    x: axis_value(one, true).ok_or_else(bad)?,
                    y: PositionAxis::CENTER,
                })
            }
        }
        [a, b] => {
            // `top left` is `left top`; a length never comes first then.
            let (x, y) = if is_y(a) || is_x(b) { (b, a) } else { (a, b) };
            if is_y(x) || is_x(y) {
                return Err(bad());
            }
            Ok(GradientCenter {
                x: axis_value(x, true).ok_or_else(bad)?,
                y: axis_value(y, false).ok_or_else(bad)?,
            })
        }
        [k1, o1, k2, o2] => {
            let edge = |k: &str, o: &str, horizontal: bool| -> Option<PositionAxis> {
                let base = axis_value(k, horizontal)?;
                if k == "center" {
                    return None;
                }
                let offset = length(o).ok()?;
                Some(PositionAxis {
                    offset,
                    from_end: base.from_end,
                })
            };
            let (x, y) = if is_y(k1) {
                (edge(k2, o2, true), edge(k1, o1, false))
            } else {
                (edge(k1, o1, true), edge(k2, o2, false))
            };
            Ok(GradientCenter {
                x: x.ok_or_else(bad)?,
                y: y.ok_or_else(bad)?,
            })
        }
        _ => Err(bad()),
    }
}

/// What precedes a `radial-gradient()`'s stops (CSS Images 3 §3.2.1, with
/// CSS Images 4's `in <space>`): `[ <shape> || <size> ]? [ at <position> ]?`.
pub(crate) fn radial_prelude(text: &str) -> Result<RadialPrelude, String> {
    let bad = |why: &str| format!("radial gradient \"{}\": {why}", text.trim());
    let mut all = words(text);
    let mut interpolation = None;
    if let Some(i) = all.iter().position(|w| *w == "in") {
        let space = all
            .get(i + 1)
            .ok_or_else(|| bad("no colour space after in"))?;
        interpolation = Some(interpolation_space(space)?);
        all.drain(i..i + 2);
    }
    let (head, center) = match all.iter().position(|w| *w == "at") {
        Some(i) => {
            let rest = all.get(i + 1..).unwrap_or_default().join(" ");
            (all.get(..i).unwrap_or_default().to_vec(), position(&rest)?)
        }
        None => (all.clone(), GradientCenter::CENTER),
    };
    let mut shape = None;
    let mut extent = None;
    let mut lengths = Vec::new();
    for w in head {
        match w {
            "circle" | "ellipse" if shape.is_none() => {
                shape = Some(if w == "circle" {
                    RadialShape::Circle
                } else {
                    RadialShape::Ellipse
                });
            }
            "closest-side" | "closest-corner" | "farthest-side" | "farthest-corner"
                if extent.is_none() && lengths.is_empty() =>
            {
                extent = Some(match w {
                    "closest-side" => RadialExtent::ClosestSide,
                    "closest-corner" => RadialExtent::ClosestCorner,
                    "farthest-side" => RadialExtent::FarthestSide,
                    _ => RadialExtent::FarthestCorner,
                });
            }
            w if extent.is_none() => match non_negative(w) {
                Ok(l) => lengths.push(l),
                Err(_) => return Err(bad(&format!("\"{w}\" is not a shape or size"))),
            },
            w => return Err(bad(&format!("\"{w}\" is not a shape or size"))),
        }
    }
    let size = match (lengths.as_slice(), extent) {
        ([], Some(e)) => RadialSize::Extent(e),
        ([], None) => RadialSize::Extent(RadialExtent::FarthestCorner),
        ([r], None) => {
            if matches!(r, Length::Percent(_)) {
                return Err(bad("a circle's radius cannot be a percentage"));
            }
            RadialSize::Radius(*r)
        }
        ([rx, ry], None) => RadialSize::Radii(*rx, *ry),
        _ => return Err(bad("too many sizes")),
    };
    let shape = match (shape, size) {
        (None, RadialSize::Radius(_)) => RadialShape::Circle,
        (None, _) => RadialShape::Ellipse,
        (Some(RadialShape::Circle), RadialSize::Radii(..)) => {
            return Err(bad("a circle takes one radius"));
        }
        (Some(RadialShape::Ellipse), RadialSize::Radius(_)) => {
            return Err(bad("an ellipse takes two radii"));
        }
        (Some(s), _) => s,
    };
    Ok(RadialPrelude {
        shape,
        size,
        center,
        interpolation,
    })
}

pub(crate) fn background_image(text: &str) -> Result<BackgroundImage, String> {
    let text = text.trim();
    if text == "none" {
        return Ok(BackgroundImage::None);
    }
    let Some((name, args)) = function(text) else {
        return Err(format!("background-image \"{text}\""));
    };
    if name == "radial-gradient" {
        let parts = commas(args);
        // The first part is the prelude unless it is a colour stop.
        let first = parts.first().copied().unwrap_or_default();
        let is_stop = words(first)
            .first()
            .is_some_and(|w| color(w).is_ok() || w.contains('('))
            && !first.trim_start().starts_with("in ");
        let (prelude, rest) = if is_stop {
            (radial_prelude("")?, parts.as_slice())
        } else {
            (radial_prelude(first)?, parts.get(1..).unwrap_or_default())
        };
        let (stops, all_srgb) = gradient_stops(rest.iter().copied())?;
        return Ok(BackgroundImage::Radial(RadialGradient {
            shape: prelude.shape,
            size: prelude.size,
            center: prelude.center,
            interpolation: prelude
                .interpolation
                .unwrap_or_else(|| default_interpolation(all_srgb)),
            stops,
        }));
    }
    if name != "linear-gradient" {
        return Err(format!(
            "background-image \"{name}()\" (Typeset draws linear and radial gradients)"
        ));
    }
    let mut parts = commas(args).into_iter().peekable();
    let mut direction = GradientDirection::To { x: 0, y: 1 };
    let mut interpolation = None;
    if let Some(first) = parts.peek().copied() {
        let (head, space) = match first
            .find(" in ")
            .map(|i| (first.get(..i), first.get(i + 4..)))
        {
            Some((Some(head), Some(space))) => (head, Some(space)),
            _ => match first.strip_prefix("in ") {
                Some(space) => ("", Some(space)),
                None => (first, None),
            },
        };
        let is_direction = head.starts_with("to ") || angle(head).is_ok();
        if is_direction || space.is_some() {
            if !head.trim().is_empty() {
                direction = gradient_direction(head)?;
            }
            if let Some(space) = space {
                interpolation = Some(interpolation_space(space)?);
            }
            parts.next();
        }
    }
    let (stops, all_srgb) = gradient_stops(parts)?;
    Ok(BackgroundImage::Linear(LinearGradient {
        direction,
        interpolation: interpolation.unwrap_or_else(|| default_interpolation(all_srgb)),
        stops,
    }))
}

pub(crate) fn translate(text: &str) -> Result<Translate, String> {
    match words(text).as_slice() {
        [x] => Ok(Translate {
            x: length(x)?,
            y: Length::ZERO,
        }),
        [x, y] => Ok(Translate {
            x: length(x)?,
            y: length(y)?,
        }),
        _ => Err(format!("\"{}\" is not a translation", text.trim())),
    }
}

pub(crate) fn scale(text: &str) -> Result<Scale, String> {
    match words(text).as_slice() {
        [both] => {
            let v = number_or_percent(both)?;
            Ok(Scale { x: v, y: v })
        }
        [x, y] => Ok(Scale {
            x: number_or_percent(x)?,
            y: number_or_percent(y)?,
        }),
        _ => Err(format!("\"{}\" is not a scale", text.trim())),
    }
}

/// Reads a keyword from a table of (CSS name, value).
pub(crate) fn keyword<T: Copy>(text: &str, table: &[(&str, T)], what: &str) -> Result<T, String> {
    let text = text.trim();
    table
        .iter()
        .find(|(name, _)| *name == text)
        .map(|(_, value)| *value)
        .ok_or_else(|| format!("{what} \"{text}\""))
}

pub(crate) const DISPLAY: &[(&str, Display)] = &[
    ("block", Display::Block),
    ("inline", Display::Inline),
    ("inline-block", Display::InlineBlock),
    ("flex", Display::Flex),
    ("grid", Display::Grid),
    ("none", Display::None),
    // What the table tags use, so a `style` object or a class can make the
    // same boxes. `table-caption`, `table-column(-group)` and
    // `inline-table` stay unsupported, as their tags are.
    ("list-item", Display::ListItem),
    ("table", Display::Table),
    ("table-header-group", Display::TableHeaderGroup),
    ("table-row-group", Display::TableRowGroup),
    ("table-footer-group", Display::TableFooterGroup),
    ("table-row", Display::TableRow),
    ("table-cell", Display::TableCell),
];
pub(crate) const POSITION: &[(&str, Position)] = &[
    ("static", Position::Static),
    ("relative", Position::Relative),
    ("absolute", Position::Absolute),
    ("fixed", Position::Fixed),
];
pub(crate) const OVERFLOW: &[(&str, Overflow)] =
    &[("visible", Overflow::Visible), ("hidden", Overflow::Hidden)];
pub(crate) const BORDER_STYLE: &[(&str, BorderStyle)] = &[
    ("none", BorderStyle::None),
    ("solid", BorderStyle::Solid),
    ("dashed", BorderStyle::Dashed),
    ("dotted", BorderStyle::Dotted),
    ("double", BorderStyle::Double),
];
pub(crate) const FLEX_DIRECTION: &[(&str, FlexDirection)] = &[
    ("row", FlexDirection::Row),
    ("row-reverse", FlexDirection::RowReverse),
    ("column", FlexDirection::Column),
    ("column-reverse", FlexDirection::ColumnReverse),
];
pub(crate) const FLEX_WRAP: &[(&str, FlexWrap)] = &[
    ("nowrap", FlexWrap::Nowrap),
    ("wrap", FlexWrap::Wrap),
    ("wrap-reverse", FlexWrap::WrapReverse),
];
pub(crate) const CONTENT_ALIGN: &[(&str, ContentAlign)] = &[
    ("normal", ContentAlign::Normal),
    ("flex-start", ContentAlign::Start),
    ("start", ContentAlign::Start),
    ("flex-end", ContentAlign::End),
    ("end", ContentAlign::End),
    ("center", ContentAlign::Center),
    ("space-between", ContentAlign::SpaceBetween),
    ("space-around", ContentAlign::SpaceAround),
    ("space-evenly", ContentAlign::SpaceEvenly),
    ("stretch", ContentAlign::Stretch),
];
pub(crate) const ITEM_ALIGN: &[(&str, ItemAlign)] = &[
    ("normal", ItemAlign::Normal),
    ("flex-start", ItemAlign::Start),
    ("start", ItemAlign::Start),
    ("flex-end", ItemAlign::End),
    ("end", ItemAlign::End),
    ("center", ItemAlign::Center),
    ("baseline", ItemAlign::Baseline),
    ("stretch", ItemAlign::Stretch),
];
pub(crate) const FONT_STYLE: &[(&str, FontStyle)] =
    &[("normal", FontStyle::Normal), ("italic", FontStyle::Italic)];
pub(crate) const TEXT_ALIGN: &[(&str, TextAlign)] = &[
    ("left", TextAlign::Left),
    ("start", TextAlign::Start),
    ("center", TextAlign::Center),
    ("right", TextAlign::Right),
    ("end", TextAlign::End),
    ("justify", TextAlign::Justify),
];
pub(crate) const VERTICAL_ALIGN: &[(&str, VerticalAlign)] = &[
    ("baseline", VerticalAlign::Baseline),
    ("top", VerticalAlign::Top),
    ("middle", VerticalAlign::Middle),
    ("bottom", VerticalAlign::Bottom),
    ("text-top", VerticalAlign::TextTop),
    ("text-bottom", VerticalAlign::TextBottom),
    ("sub", VerticalAlign::Sub),
    ("super", VerticalAlign::Super),
];

/// `vertical-align`: a keyword, a length or a percentage.
pub(crate) fn vertical_align(text: &str) -> Result<VerticalAlign, String> {
    match keyword(text, VERTICAL_ALIGN, "vertical-align") {
        Ok(keyword) => Ok(keyword),
        Err(_) => length(text)
            .map(VerticalAlign::Length)
            .map_err(|_| format!("\"{}\" is not a vertical-align", text.trim())),
    }
}

pub(crate) const TEXT_TRANSFORM: &[(&str, TextTransform)] = &[
    ("none", TextTransform::None),
    ("uppercase", TextTransform::Uppercase),
    ("lowercase", TextTransform::Lowercase),
    ("capitalize", TextTransform::Capitalize),
];
pub(crate) const TEXT_OVERFLOW: &[(&str, TextOverflow)] = &[
    ("clip", TextOverflow::Clip),
    ("ellipsis", TextOverflow::Ellipsis),
];
pub(crate) const WHITE_SPACE: &[(&str, WhiteSpace)] = &[
    ("normal", WhiteSpace::Normal),
    ("nowrap", WhiteSpace::Nowrap),
    ("pre", WhiteSpace::Pre),
    ("pre-line", WhiteSpace::PreLine),
    ("pre-wrap", WhiteSpace::PreWrap),
    ("break-spaces", WhiteSpace::BreakSpaces),
];
pub(crate) const WORD_BREAK: &[(&str, WordBreak)] = &[
    ("normal", WordBreak::Normal),
    ("break-all", WordBreak::BreakAll),
    ("keep-all", WordBreak::KeepAll),
];

pub(crate) const OVERFLOW_WRAP: &[(&str, OverflowWrap)] = &[
    ("normal", OverflowWrap::Normal),
    ("break-word", OverflowWrap::BreakWord),
    ("anywhere", OverflowWrap::BreakWord),
];
pub(crate) const BLEND_MODE: &[(&str, BlendMode)] = &[
    ("normal", BlendMode::Normal),
    ("multiply", BlendMode::Multiply),
    ("screen", BlendMode::Screen),
    ("overlay", BlendMode::Overlay),
    ("darken", BlendMode::Darken),
    ("lighten", BlendMode::Lighten),
    ("color-dodge", BlendMode::ColorDodge),
    ("color-burn", BlendMode::ColorBurn),
    ("hard-light", BlendMode::HardLight),
    ("soft-light", BlendMode::SoftLight),
    ("difference", BlendMode::Difference),
    ("exclusion", BlendMode::Exclusion),
    ("hue", BlendMode::Hue),
    ("saturation", BlendMode::Saturation),
    ("color", BlendMode::Color),
    ("luminosity", BlendMode::Luminosity),
];
pub(crate) const OBJECT_FIT: &[(&str, ObjectFit)] = &[
    ("fill", ObjectFit::Fill),
    ("contain", ObjectFit::Contain),
    ("cover", ObjectFit::Cover),
];
pub(crate) const BREAK_BETWEEN: &[(&str, BreakBetween)] = &[
    ("auto", BreakBetween::Auto),
    ("avoid", BreakBetween::Avoid),
    ("avoid-page", BreakBetween::AvoidPage),
    ("page", BreakBetween::Page),
    ("left", BreakBetween::Left),
    ("right", BreakBetween::Right),
    ("recto", BreakBetween::Recto),
    ("verso", BreakBetween::Verso),
    ("column", BreakBetween::Column),
    ("all", BreakBetween::All),
];
pub(crate) const BREAK_INSIDE: &[(&str, BreakInside)] = &[
    ("auto", BreakInside::Auto),
    ("avoid", BreakInside::Avoid),
    ("avoid-page", BreakInside::AvoidPage),
    ("avoid-column", BreakInside::AvoidColumn),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_and_units() {
        assert_eq!(length("16px"), Ok(Length::Px(16.0)));
        assert_eq!(length("1.5rem"), Ok(Length::Px(24.0)));
        assert_eq!(length("-2em"), Ok(Length::Em(-2.0)));
        assert_eq!(length("50%"), Ok(Length::Percent(50.0)));
        assert_eq!(length("100dvh"), Ok(Length::Vh(100.0)));
        assert_eq!(length("1in"), Ok(Length::Px(96.0)));
        assert_eq!(length("72pt"), Ok(Length::Px(96.0)));
        assert_eq!(length("0"), Ok(Length::ZERO));
        assert_eq!(length("1e1px"), Ok(Length::Px(10.0)));
        for bad in ["12", "px", "1ch", "1 px", "", "calc(1px)", "nanpx", "infpx"] {
            assert!(length(bad).is_err(), "{bad}");
        }
        assert!(non_negative("-1px").is_err());
    }

    #[test]
    fn splitting() {
        assert_eq!(words(" a  b(c d) 'e f' "), ["a", "b(c d)", "'e f'"]);
        assert_eq!(commas("a, f(b, c) ,d"), ["a", "f(b, c)", "d"]);
        assert_eq!(
            function("Repeat(2, 1fr)"),
            Some(("repeat".into(), "2, 1fr"))
        );
        assert_eq!(function("2px"), None);
    }

    #[test]
    fn colours() {
        assert_eq!(color("currentColor"), Ok(Color::CurrentColor(1.0)));
        assert_eq!(color("inherit"), Ok(Color::Inherit));
        assert_eq!(color("#0000"), Ok(Color::transparent()));
        assert_eq!(color("black"), Ok(Color::black()));
        let red = color("oklch(63.7% 0.237 25.331)").unwrap();
        let mixed = color("color-mix(in oklab, oklch(63.7% 0.237 25.331) 20%, transparent)");
        assert_eq!(mixed, red.with_alpha(0.2));
        assert_eq!(
            color("color-mix(in oklab, currentcolor 50%, transparent)"),
            Ok(Color::CurrentColor(0.5))
        );
        for bad in [
            "nope",
            "",
            "color-mix(in srgb, red 5%, transparent)",
            "color-mix(in oklab, red, blue)",
        ] {
            assert!(color(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn tracks_and_spans() {
        let Tracks::List(list) = tracks("repeat(3, minmax(0, 1fr))").unwrap() else {
            panic!("none")
        };
        assert_eq!(list.len(), 3);
        assert_eq!(
            list[0],
            Track {
                min: Breadth::Length(Length::ZERO),
                max: Breadth::Fr(1.0)
            }
        );
        let Tracks::List(list) = tracks("200px 1fr auto").unwrap() else {
            panic!("none")
        };
        assert_eq!(list[1].min, Breadth::Auto);
        assert_eq!(tracks("none"), Ok(Tracks::None));
        assert!(tracks("repeat(0, 1fr)").is_err());
        assert!(tracks("repeat(2000, 1fr)").is_err());
        assert!(tracks("[a] 1fr").is_err());
        assert_eq!(grid_span("span 2 / span 2"), Ok(GridSpan::Span(2)));
        assert_eq!(grid_span("1 / -1"), Ok(GridSpan::Full));
        assert!(grid_span("2 / 4").is_err());
    }

    #[test]
    fn gradients() {
        let BackgroundImage::Linear(g) =
            background_image("linear-gradient(to right in oklab, #000 0%, #fff 100%)").unwrap()
        else {
            panic!("none")
        };
        assert_eq!(g.direction, GradientDirection::To { x: 1, y: 0 });
        assert_eq!(g.interpolation, Interpolation::Oklab);
        assert_eq!(g.stops.len(), 2);
        assert_eq!(g.stops[1].position, Some(Length::Percent(100.0)));
        let BackgroundImage::Linear(g) =
            background_image("linear-gradient(45deg, red, blue)").unwrap()
        else {
            panic!("none")
        };
        assert_eq!(g.direction, GradientDirection::Angle(45.0));
        assert!(background_image("linear-gradient(red)").is_err());
        assert!(background_image("conic-gradient(red, blue)").is_err());
        assert!(background_image("url(x.png)").is_err());
    }

    #[test]
    fn radial_gradients() {
        let radial = |text: &str| match background_image(text) {
            Ok(BackgroundImage::Radial(g)) => g,
            other => panic!("{text}: {other:?}"),
        };
        // Defaults: an ellipse to the farthest corner, centred.
        let g = radial("radial-gradient(red, blue)");
        assert_eq!(g.shape, RadialShape::Ellipse);
        assert_eq!(g.size, RadialSize::Extent(RadialExtent::FarthestCorner));
        assert_eq!(g.center, GradientCenter::CENTER);
        assert_eq!(g.stops.len(), 2);
        // One length is a circle; two are an ellipse.
        let g = radial("radial-gradient(40px, red, blue)");
        assert_eq!(
            (g.shape, g.size),
            (RadialShape::Circle, RadialSize::Radius(Length::Px(40.0)))
        );
        let g = radial("radial-gradient(60% 20px at left, red, blue)");
        assert_eq!(
            g.size,
            RadialSize::Radii(Length::Percent(60.0), Length::Px(20.0))
        );
        assert_eq!(g.center.x, PositionAxis::start(Length::Percent(0.0)));
        assert_eq!(g.center.y, PositionAxis::CENTER);
        let g = radial("radial-gradient(closest-corner circle at top left, red, blue)");
        assert_eq!(g.shape, RadialShape::Circle);
        assert_eq!(g.size, RadialSize::Extent(RadialExtent::ClosestCorner));
        assert_eq!(g.center.y, PositionAxis::start(Length::Percent(0.0)));
        // Edge offsets: `right 10px bottom 20%`.
        let g = radial("radial-gradient(circle at right 10px bottom 20%, red, blue)");
        assert_eq!(
            g.center,
            GradientCenter {
                x: PositionAxis {
                    offset: Length::Px(10.0),
                    from_end: true
                },
                y: PositionAxis {
                    offset: Length::Percent(20.0),
                    from_end: true
                },
            }
        );
        // `top right` is `right top`.
        let g = radial("radial-gradient(at top right, red, blue)");
        assert!(g.center.x.from_end && !g.center.y.from_end);
        // Blending: `in` wins; else sRGB only when every colour is sRGB-
        // interpolating (CSS Color 4 §13.3), else Oklab.
        assert_eq!(
            radial("radial-gradient(red, #00f)").interpolation,
            Interpolation::Srgb
        );
        assert_eq!(
            radial("radial-gradient(hsl(120 100% 25%), transparent)").interpolation,
            Interpolation::Srgb
        );
        assert_eq!(
            radial("radial-gradient(red, oklch(60% 0.2 250))").interpolation,
            Interpolation::Oklab
        );
        assert_eq!(
            radial("radial-gradient(in oklab, red, blue)").interpolation,
            Interpolation::Oklab
        );
        assert_eq!(
            radial("radial-gradient(circle in srgb at top, oklch(60% 0.2 250), red)").interpolation,
            Interpolation::Srgb
        );
        // The same rule for linear gradients with no `in`.
        let BackgroundImage::Linear(l) =
            background_image("linear-gradient(oklch(60% 0.2 250), red)").unwrap()
        else {
            panic!()
        };
        assert_eq!(l.interpolation, Interpolation::Oklab);
        for bad in [
            "radial-gradient(red)",
            "radial-gradient(circle 10% , red, blue)",
            "radial-gradient(circle 10px 20px, red, blue)",
            "radial-gradient(ellipse 10px, red, blue)",
            "radial-gradient(-5px, red, blue)",
            "radial-gradient(square, red, blue)",
            "radial-gradient(closest-side farthest-side, red, blue)",
            "radial-gradient(at left 10px top, red, blue)",
            "radial-gradient(at top top, red, blue)",
            "radial-gradient(in hsl, red, blue)",
        ] {
            assert!(background_image(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn small_values() {
        assert_eq!(font_weight("650"), Ok(FontWeight::Weight(650)));
        assert!(font_weight("1001").is_err());
        assert_eq!(
            font_family("ui-sans-serif, 'Segoe UI', Noto  Sans").unwrap(),
            ["ui-sans-serif", "Segoe UI", "Noto Sans"]
        );
        assert_eq!(line_height("1.5"), Ok(LineHeight::Number(1.5)));
        assert_eq!(radius("calc(infinity * 1px)"), Ok(Radius::Full));
        assert_eq!(scale("150% 1"), Ok(Scale { x: 1.5, y: 1.0 }));
        assert_eq!(angle("0.5turn"), Ok(180.0));
        assert_eq!(keyword("flex", DISPLAY, "display"), Ok(Display::Flex));
        assert_eq!(
            keyword("table-cell", DISPLAY, "display"),
            Ok(Display::TableCell)
        );
        assert!(keyword("table-caption", DISPLAY, "display").is_err());
        assert!(keyword("inline-table", DISPLAY, "display").is_err());
    }
}
