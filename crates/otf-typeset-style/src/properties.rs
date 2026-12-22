//! The CSS properties Typeset computes: their types, initial values,
//! inheritance and parsers, and the shorthands that expand to them.
//!
//! Initial values are CSS's. A border starts `medium none`: `medium` (3 px)
//! shows once it has a style, and a computed width is 0 while it has none.
//! What Tailwind's preflight sets on every element is in `base.rs`.

use crate::values::{self, *};

macro_rules! properties {
    ($(
        $variant:ident {
            field: $field:ident,
            ty: $ty:ty,
            css: $css:literal,
            initial: $initial:expr,
            inherited: $inherited:literal,
            parse: $parse:expr $(,)?
        }
    ),* $(,)?) => {
        /// A CSS longhand property Typeset computes.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[non_exhaustive]
        pub enum Property {
            $(#[doc = concat!("`", $css, "`.")] $variant,)*
        }

        impl Property {
            /// Every property.
            pub const ALL: &[Property] = &[$(Property::$variant,)*];

            /// The CSS name.
            pub const fn css_name(self) -> &'static str {
                match self {
                    $(Self::$variant => $css,)*
                }
            }

            /// The property with this CSS name.
            pub fn from_css_name(name: &str) -> Option<Self> {
                match name {
                    $($css => Some(Self::$variant),)*
                    _ => None,
                }
            }

            /// Whether children inherit it.
            pub const fn inherited(self) -> bool {
                match self {
                    $(Self::$variant => $inherited,)*
                }
            }
        }

        /// A property with its value.
        #[derive(Clone, Debug, PartialEq)]
        #[non_exhaustive]
        pub enum Declaration {
            $(#[doc = concat!("`", $css, "`.")] $variant($ty),)*
        }

        impl Declaration {
            /// The property it sets.
            pub const fn property(&self) -> Property {
                match self {
                    $(Self::$variant(_) => Property::$variant,)*
                }
            }
        }

        /// A node's computed style.
        ///
        /// Lengths are in px or percentages: `em`, `rem`, `vw` and `vh` are
        /// resolved, as are `inherit`, `currentcolor`, `bolder` and
        /// `lighter`. Percentages are left to layout.
        #[derive(Clone, Debug, PartialEq)]
        #[non_exhaustive]
        pub struct ComputedStyle {
            $(#[doc = concat!("`", $css, "`.")] pub $field: $ty,)*
        }

        impl ComputedStyle {
            /// Every property at its initial value.
            pub fn initial() -> Self {
                Self { $($field: $initial,)* }
            }

            /// Sets one property.
            pub fn apply(&mut self, declaration: Declaration) {
                match declaration {
                    $(Declaration::$variant(value) => self.$field = value,)*
                }
            }

            /// One property's value.
            pub fn get(&self, property: Property) -> Declaration {
                match property {
                    $(Property::$variant => Declaration::$variant(self.$field.clone()),)*
                }
            }

            /// A child's starting style: inherited properties from `parent`,
            /// the rest initial.
            pub fn inherit(parent: &Self) -> Self {
                let mut style = Self::initial();
                $(if $inherited { style.$field = parent.$field.clone(); })*
                style
            }
        }

        /// Parses one longhand's value.
        pub(crate) fn parse_longhand(property: Property, text: &str) -> Result<Declaration, String> {
            match property {
                $(Property::$variant => ($parse)(text).map(Declaration::$variant),)*
            }
        }
    };
}

fn keyword_of<T: Copy + 'static>(
    table: &'static [(&'static str, T)],
    what: &'static str,
) -> impl Fn(&str) -> Result<T, String> {
    move |text| values::keyword(text, table, what)
}

/// What `clone` would ask for, and why Typeset does not have it.
pub(crate) const DECORATION_CLONE: &str = "box-decoration-break: clone, which repeats the \
     border, padding and rounded corners on each piece of a box broken across pages or lines \
     (Typeset slices them; lines would need otf-fonts to space every line end)";

/// Errors starting with this are unsupported values, not invalid ones.
pub(crate) const UNSUPPORTED: &str = "unsupported: ";

fn box_decoration_break(text: &str) -> Result<BoxDecorationBreak, String> {
    match text.trim() {
        "slice" => Ok(BoxDecorationBreak::Slice),
        "clone" => Err(format!("{UNSUPPORTED}{DECORATION_CLONE}")),
        other => Err(format!("\"{other}\" is not slice or clone")),
    }
}

fn list_style_position(text: &str) -> Result<ListStylePosition, String> {
    match text.trim() {
        "outside" => Ok(ListStylePosition::Outside),
        "inside" => Err(format!(
            "{UNSUPPORTED}list-style-position: inside (markers hang outside the item)"
        )),
        other => Err(format!("\"{other}\" is not outside or inside")),
    }
}

/// `list-style: <type> || <position>`; `none` is a type.
fn list_style(text: &str) -> Result<Vec<Declaration>, String> {
    let (mut kind, mut position) = (None, None);
    for word in values::words(text) {
        if matches!(word, "outside" | "inside") && position.is_none() {
            position = Some(list_style_position(word)?);
        } else if kind.is_none() {
            kind = Some(values::keyword(word, LIST_STYLE_TYPE, "list-style-type")?);
        } else {
            return Err(format!("list-style \"{}\"", text.trim()));
        }
    }
    if kind.is_none() && position.is_none() {
        return Err("list-style is empty".to_owned());
    }
    Ok(vec![
        Declaration::ListStyleType(kind.unwrap_or(ListStyleType::Disc)),
        Declaration::ListStylePosition(position.unwrap_or(ListStylePosition::Outside)),
    ])
}

fn non_negative_number(text: &str) -> Result<f32, String> {
    match values::number(text) {
        Some(n) if n >= 0.0 => Ok(n),
        _ => Err(format!("\"{}\" is not a number of 0 or more", text.trim())),
    }
}

fn opacity(text: &str) -> Result<f32, String> {
    Ok(values::number_or_percent(text)?.clamp(0.0, 1.0))
}

fn rotate(text: &str) -> Result<f32, String> {
    if text.trim() == "none" {
        return Ok(0.0);
    }
    values::angle(text)
}

fn scale(text: &str) -> Result<Scale, String> {
    if text.trim() == "none" {
        return Ok(Scale { x: 1.0, y: 1.0 });
    }
    values::scale(text)
}

fn translate(text: &str) -> Result<Translate, String> {
    if text.trim() == "none" {
        return Ok(Translate {
            x: Length::ZERO,
            y: Length::ZERO,
        });
    }
    values::translate(text)
}

fn line_clamp(text: &str) -> Result<LineClamp, String> {
    match text.trim() {
        "none" | "unset" => Ok(LineClamp::None),
        other => match values::number(other) {
            Some(n) if n >= 1.0 && n.fract() == 0.0 && n <= 10_000.0 => {
                Ok(LineClamp::Lines(n as u32))
            }
            _ => Err(format!("\"{other}\" is not a line count")),
        },
    }
}

/// `orphans` and `widows`: a positive whole number of lines.
fn line_count(name: &'static str) -> impl Fn(&str) -> Result<u32, String> {
    move |text| match values::number(text.trim()) {
        Some(n) if n >= 1.0 && n.fract() == 0.0 && n <= 10_000.0 => Ok(n as u32),
        _ => Err(format!(
            "\"{}\" is not a line count for {name}",
            text.trim()
        )),
    }
}

fn decoration(text: &str) -> Result<Decoration, String> {
    let mut decoration = Decoration::default();
    for word in values::words(text) {
        match word {
            "none" => {}
            "underline" => decoration.underline = true,
            "line-through" => decoration.line_through = true,
            other => return Err(format!("text-decoration-line \"{other}\"")),
        }
    }
    Ok(decoration)
}

fn letter_spacing(text: &str) -> Result<Length, String> {
    if text.trim() == "normal" {
        return Ok(Length::ZERO);
    }
    values::length(text)
}

fn self_align(text: &str) -> Result<SelfAlign, String> {
    if text.trim() == "auto" {
        return Ok(SelfAlign::Auto);
    }
    values::keyword(text, ITEM_ALIGN, "align-self").map(SelfAlign::Item)
}

fn font_size(text: &str) -> Result<Length, String> {
    values::non_negative(text)
}

fn border_width(text: &str) -> Result<Length, String> {
    match text.trim() {
        "thin" => Ok(Length::Px(1.0)),
        "medium" => Ok(Length::Px(3.0)),
        "thick" => Ok(Length::Px(5.0)),
        other => values::non_negative(other),
    }
}

fn display(text: &str) -> Result<Display, String> {
    values::keyword(text, DISPLAY, "display")
}

properties! {
    Display { field: display, ty: Display, css: "display", initial: Display::Inline, inherited: false, parse: display },
    BoxSizing { field: box_sizing, ty: BoxSizing, css: "box-sizing", initial: BoxSizing::ContentBox, inherited: false, parse: keyword_of(BOX_SIZING, "box-sizing") },
    ListStyleType { field: list_style_type, ty: ListStyleType, css: "list-style-type", initial: ListStyleType::Disc, inherited: true, parse: keyword_of(LIST_STYLE_TYPE, "list-style-type") },
    ListStylePosition { field: list_style_position, ty: ListStylePosition, css: "list-style-position", initial: ListStylePosition::Outside, inherited: true, parse: list_style_position },
    Position { field: position, ty: Position, css: "position", initial: Position::Static, inherited: false, parse: keyword_of(POSITION, "position") },
    Top { field: top, ty: LengthAuto, css: "top", initial: LengthAuto::Auto, inherited: false, parse: values::length_auto },
    Right { field: right, ty: LengthAuto, css: "right", initial: LengthAuto::Auto, inherited: false, parse: values::length_auto },
    Bottom { field: bottom, ty: LengthAuto, css: "bottom", initial: LengthAuto::Auto, inherited: false, parse: values::length_auto },
    Left { field: left, ty: LengthAuto, css: "left", initial: LengthAuto::Auto, inherited: false, parse: values::length_auto },
    Overflow { field: overflow, ty: Overflow, css: "overflow", initial: Overflow::Visible, inherited: false, parse: keyword_of(OVERFLOW, "overflow") },
    Width { field: width, ty: Size, css: "width", initial: Size::Auto, inherited: false, parse: values::size },
    Height { field: height, ty: Size, css: "height", initial: Size::Auto, inherited: false, parse: values::size },
    MinWidth { field: min_width, ty: Size, css: "min-width", initial: Size::Auto, inherited: false, parse: values::size },
    MinHeight { field: min_height, ty: Size, css: "min-height", initial: Size::Auto, inherited: false, parse: values::size },
    MaxWidth { field: max_width, ty: Size, css: "max-width", initial: Size::None, inherited: false, parse: values::size },
    MaxHeight { field: max_height, ty: Size, css: "max-height", initial: Size::None, inherited: false, parse: values::size },
    PaddingTop { field: padding_top, ty: Length, css: "padding-top", initial: Length::ZERO, inherited: false, parse: values::non_negative },
    PaddingRight { field: padding_right, ty: Length, css: "padding-right", initial: Length::ZERO, inherited: false, parse: values::non_negative },
    PaddingBottom { field: padding_bottom, ty: Length, css: "padding-bottom", initial: Length::ZERO, inherited: false, parse: values::non_negative },
    PaddingLeft { field: padding_left, ty: Length, css: "padding-left", initial: Length::ZERO, inherited: false, parse: values::non_negative },
    MarginTop { field: margin_top, ty: LengthAuto, css: "margin-top", initial: LengthAuto::Length(Length::ZERO), inherited: false, parse: values::length_auto },
    MarginRight { field: margin_right, ty: LengthAuto, css: "margin-right", initial: LengthAuto::Length(Length::ZERO), inherited: false, parse: values::length_auto },
    MarginBottom { field: margin_bottom, ty: LengthAuto, css: "margin-bottom", initial: LengthAuto::Length(Length::ZERO), inherited: false, parse: values::length_auto },
    MarginLeft { field: margin_left, ty: LengthAuto, css: "margin-left", initial: LengthAuto::Length(Length::ZERO), inherited: false, parse: values::length_auto },
    RowGap { field: row_gap, ty: Length, css: "row-gap", initial: Length::ZERO, inherited: false, parse: values::non_negative },
    ColumnGap { field: column_gap, ty: Length, css: "column-gap", initial: Length::ZERO, inherited: false, parse: values::non_negative },
    BorderTopWidth { field: border_top_width, ty: Length, css: "border-top-width", initial: Length::Px(3.0), inherited: false, parse: border_width },
    BorderRightWidth { field: border_right_width, ty: Length, css: "border-right-width", initial: Length::Px(3.0), inherited: false, parse: border_width },
    BorderBottomWidth { field: border_bottom_width, ty: Length, css: "border-bottom-width", initial: Length::Px(3.0), inherited: false, parse: border_width },
    BorderLeftWidth { field: border_left_width, ty: Length, css: "border-left-width", initial: Length::Px(3.0), inherited: false, parse: border_width },
    BorderTopStyle { field: border_top_style, ty: BorderStyle, css: "border-top-style", initial: BorderStyle::None, inherited: false, parse: keyword_of(BORDER_STYLE, "border style") },
    BorderRightStyle { field: border_right_style, ty: BorderStyle, css: "border-right-style", initial: BorderStyle::None, inherited: false, parse: keyword_of(BORDER_STYLE, "border style") },
    BorderBottomStyle { field: border_bottom_style, ty: BorderStyle, css: "border-bottom-style", initial: BorderStyle::None, inherited: false, parse: keyword_of(BORDER_STYLE, "border style") },
    BorderLeftStyle { field: border_left_style, ty: BorderStyle, css: "border-left-style", initial: BorderStyle::None, inherited: false, parse: keyword_of(BORDER_STYLE, "border style") },
    BorderTopColor { field: border_top_color, ty: Color, css: "border-top-color", initial: Color::CurrentColor(1.0), inherited: false, parse: values::color },
    BorderRightColor { field: border_right_color, ty: Color, css: "border-right-color", initial: Color::CurrentColor(1.0), inherited: false, parse: values::color },
    BorderBottomColor { field: border_bottom_color, ty: Color, css: "border-bottom-color", initial: Color::CurrentColor(1.0), inherited: false, parse: values::color },
    BorderLeftColor { field: border_left_color, ty: Color, css: "border-left-color", initial: Color::CurrentColor(1.0), inherited: false, parse: values::color },
    BorderTopLeftRadius { field: border_top_left_radius, ty: Radius, css: "border-top-left-radius", initial: Radius::Length(Length::ZERO), inherited: false, parse: values::radius },
    BorderTopRightRadius { field: border_top_right_radius, ty: Radius, css: "border-top-right-radius", initial: Radius::Length(Length::ZERO), inherited: false, parse: values::radius },
    BorderBottomRightRadius { field: border_bottom_right_radius, ty: Radius, css: "border-bottom-right-radius", initial: Radius::Length(Length::ZERO), inherited: false, parse: values::radius },
    BorderBottomLeftRadius { field: border_bottom_left_radius, ty: Radius, css: "border-bottom-left-radius", initial: Radius::Length(Length::ZERO), inherited: false, parse: values::radius },
    FlexDirection { field: flex_direction, ty: FlexDirection, css: "flex-direction", initial: FlexDirection::Row, inherited: false, parse: keyword_of(FLEX_DIRECTION, "flex-direction") },
    FlexWrap { field: flex_wrap, ty: FlexWrap, css: "flex-wrap", initial: FlexWrap::Nowrap, inherited: false, parse: keyword_of(FLEX_WRAP, "flex-wrap") },
    FlexGrow { field: flex_grow, ty: f32, css: "flex-grow", initial: 0.0, inherited: false, parse: non_negative_number },
    FlexShrink { field: flex_shrink, ty: f32, css: "flex-shrink", initial: 1.0, inherited: false, parse: non_negative_number },
    FlexBasis { field: flex_basis, ty: Size, css: "flex-basis", initial: Size::Auto, inherited: false, parse: values::size },
    JustifyContent { field: justify_content, ty: ContentAlign, css: "justify-content", initial: ContentAlign::Normal, inherited: false, parse: keyword_of(CONTENT_ALIGN, "justify-content") },
    AlignItems { field: align_items, ty: ItemAlign, css: "align-items", initial: ItemAlign::Normal, inherited: false, parse: keyword_of(ITEM_ALIGN, "align-items") },
    AlignSelf { field: align_self, ty: SelfAlign, css: "align-self", initial: SelfAlign::Auto, inherited: false, parse: self_align },
    AlignContent { field: align_content, ty: ContentAlign, css: "align-content", initial: ContentAlign::Normal, inherited: false, parse: keyword_of(CONTENT_ALIGN, "align-content") },
    GridTemplateColumns { field: grid_template_columns, ty: Tracks, css: "grid-template-columns", initial: Tracks::None, inherited: false, parse: values::tracks },
    GridTemplateRows { field: grid_template_rows, ty: Tracks, css: "grid-template-rows", initial: Tracks::None, inherited: false, parse: values::tracks },
    GridColumn { field: grid_column, ty: GridSpan, css: "grid-column", initial: GridSpan::Auto, inherited: false, parse: values::grid_span },
    GridRow { field: grid_row, ty: GridSpan, css: "grid-row", initial: GridSpan::Auto, inherited: false, parse: values::grid_span },
    FontFamily { field: font_family, ty: Vec<String>, css: "font-family", initial: Vec::new(), inherited: true, parse: values::font_family },
    FontWeight { field: font_weight, ty: FontWeight, css: "font-weight", initial: FontWeight::Weight(400), inherited: true, parse: values::font_weight },
    FontStyle { field: font_style, ty: FontStyle, css: "font-style", initial: FontStyle::Normal, inherited: true, parse: keyword_of(FONT_STYLE, "font-style") },
    FontSize { field: font_size, ty: Length, css: "font-size", initial: Length::Px(16.0), inherited: true, parse: font_size },
    LineHeight { field: line_height, ty: LineHeight, css: "line-height", initial: LineHeight::Normal, inherited: true, parse: values::line_height },
    LetterSpacing { field: letter_spacing, ty: Length, css: "letter-spacing", initial: Length::ZERO, inherited: true, parse: letter_spacing },
    Direction { field: direction, ty: Direction, css: "direction", initial: Direction::Ltr, inherited: true, parse: keyword_of(DIRECTION, "direction") },
    TextAlign { field: text_align, ty: TextAlign, css: "text-align", initial: TextAlign::Start, inherited: true, parse: keyword_of(TEXT_ALIGN, "text-align") },
    Color { field: color, ty: Color, css: "color", initial: Color::black(), inherited: true, parse: values::color },
    TextDecorationLine { field: text_decoration_line, ty: Decoration, css: "text-decoration-line", initial: Decoration::default(), inherited: false, parse: decoration },
    Fill { field: fill, ty: Color, css: "fill", initial: Color::black(), inherited: true, parse: values::svg_paint },
    Stroke { field: stroke, ty: Color, css: "stroke", initial: Color::transparent(), inherited: true, parse: values::svg_paint },
    StrokeWidth { field: stroke_width, ty: Length, css: "stroke-width", initial: Length::Px(1.0), inherited: true, parse: values::stroke_width },
    TextDecorationColor { field: text_decoration_color, ty: Color, css: "text-decoration-color", initial: Color::CurrentColor(1.0), inherited: false, parse: values::color },
    TextDecorationStyle { field: text_decoration_style, ty: DecorationStyle, css: "text-decoration-style", initial: DecorationStyle::Solid, inherited: false, parse: keyword_of(DECORATION_STYLE, "text-decoration-style") },
    TextDecorationThickness { field: text_decoration_thickness, ty: DecorationThickness, css: "text-decoration-thickness", initial: DecorationThickness::Auto, inherited: false, parse: values::decoration_thickness },
    TextTransform { field: text_transform, ty: TextTransform, css: "text-transform", initial: TextTransform::None, inherited: true, parse: keyword_of(TEXT_TRANSFORM, "text-transform") },
    VerticalAlign { field: vertical_align, ty: VerticalAlign, css: "vertical-align", initial: VerticalAlign::Baseline, inherited: false, parse: values::vertical_align },
    TextOverflow { field: text_overflow, ty: TextOverflow, css: "text-overflow", initial: TextOverflow::Clip, inherited: false, parse: keyword_of(TEXT_OVERFLOW, "text-overflow") },
    WhiteSpace { field: white_space, ty: WhiteSpace, css: "white-space", initial: WhiteSpace::Normal, inherited: true, parse: keyword_of(WHITE_SPACE, "white-space") },
    WordBreak { field: word_break, ty: WordBreak, css: "word-break", initial: WordBreak::Normal, inherited: true, parse: keyword_of(WORD_BREAK, "word-break") },
    OverflowWrap { field: overflow_wrap, ty: OverflowWrap, css: "overflow-wrap", initial: OverflowWrap::Normal, inherited: true, parse: keyword_of(OVERFLOW_WRAP, "overflow-wrap") },
    LineClamp { field: line_clamp, ty: LineClamp, css: "line-clamp", initial: LineClamp::None, inherited: false, parse: line_clamp },
    BackgroundColor { field: background_color, ty: Color, css: "background-color", initial: Color::transparent(), inherited: false, parse: values::color },
    BackgroundImage { field: background_image, ty: BackgroundImage, css: "background-image", initial: BackgroundImage::None, inherited: false, parse: values::background_image },
    ZIndex { field: z_index, ty: ZIndex, css: "z-index", initial: ZIndex::Auto, inherited: false, parse: values::z_index },
    Opacity { field: opacity, ty: f32, css: "opacity", initial: 1.0, inherited: false, parse: opacity },
    Rotate { field: rotate, ty: f32, css: "rotate", initial: 0.0, inherited: false, parse: rotate },
    Scale { field: scale, ty: Scale, css: "scale", initial: Scale { x: 1.0, y: 1.0 }, inherited: false, parse: scale },
    BorderCollapse { field: border_collapse, ty: BorderCollapse, css: "border-collapse", initial: BorderCollapse::Separate, inherited: true, parse: keyword_of(BORDER_COLLAPSE, "border-collapse") },
    TableLayout { field: table_layout, ty: TableLayout, css: "table-layout", initial: TableLayout::Auto, inherited: false, parse: keyword_of(TABLE_LAYOUT, "table-layout") },
    BorderSpacing { field: border_spacing, ty: BorderSpacing, css: "border-spacing", initial: BorderSpacing { x: Length::ZERO, y: Length::ZERO }, inherited: true, parse: values::border_spacing },
    Translate { field: translate, ty: Translate, css: "translate", initial: Translate { x: Length::ZERO, y: Length::ZERO }, inherited: false, parse: translate },
    MixBlendMode { field: mix_blend_mode, ty: BlendMode, css: "mix-blend-mode", initial: BlendMode::Normal, inherited: false, parse: keyword_of(BLEND_MODE, "mix-blend-mode") },
    ObjectFit { field: object_fit, ty: ObjectFit, css: "object-fit", initial: ObjectFit::Fill, inherited: false, parse: keyword_of(OBJECT_FIT, "object-fit") },
    BreakBefore { field: break_before, ty: BreakBetween, css: "break-before", initial: BreakBetween::Auto, inherited: false, parse: keyword_of(BREAK_BETWEEN, "break-before") },
    BreakAfter { field: break_after, ty: BreakBetween, css: "break-after", initial: BreakBetween::Auto, inherited: false, parse: keyword_of(BREAK_BETWEEN, "break-after") },
    BreakInside { field: break_inside, ty: BreakInside, css: "break-inside", initial: BreakInside::Auto, inherited: false, parse: keyword_of(BREAK_INSIDE, "break-inside") },
    BoxDecorationBreak { field: box_decoration_break, ty: BoxDecorationBreak, css: "box-decoration-break", initial: BoxDecorationBreak::Slice, inherited: false, parse: box_decoration_break },
    Orphans { field: orphans, ty: u32, css: "orphans", initial: 2, inherited: true, parse: line_count("orphans") },
    Widows { field: widows, ty: u32, css: "widows", initial: 2, inherited: true, parse: line_count("widows") },
}

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];
const CORNERS: [&str; 4] = ["top-left", "top-right", "bottom-right", "bottom-left"];

/// CSS's one-to-four value expansion: top, right, bottom, left.
fn four(text: &str) -> Result<[&str; 4], String> {
    match values::words(text).as_slice() {
        [a] => Ok([a, a, a, a]),
        [a, b] => Ok([a, b, a, b]),
        [a, b, c] => Ok([a, b, c, b]),
        [a, b, c, d] => Ok([a, b, c, d]),
        _ => Err(format!("\"{}\" is not one to four values", text.trim())),
    }
}

fn longhands(
    names: impl IntoIterator<Item = String>,
    values: [&str; 4],
) -> Result<Vec<Declaration>, String> {
    names
        .into_iter()
        .zip(values)
        .map(|(name, value)| parse_named(&name, value))
        .collect()
}

fn parse_named(name: &str, text: &str) -> Result<Declaration, String> {
    let property = Property::from_css_name(name).ok_or_else(|| format!("property \"{name}\""))?;
    parse_longhand(property, text)
}

/// Parses a declaration as CSS writes it: a longhand, or one of the
/// shorthands Typeset expands (`padding`, `margin`, `inset`, `gap`,
/// `border`, `border-top` and the other sides, `border-width`, `border-style`, `border-color`,
/// `border-radius`, `flex`, `list-style`, `text-decoration`, `background`). An unknown
/// property is an `Err` starting with `property`.
pub(crate) fn parse_declaration(name: &str, text: &str) -> Result<Vec<Declaration>, String> {
    let sided = |pattern: &str| -> Result<Vec<Declaration>, String> {
        longhands(SIDES.map(|side| pattern.replace('%', side)), four(text)?)
    };
    match name {
        "padding" => sided("padding-%"),
        "margin" => sided("margin-%"),
        "inset" => sided("%"),
        "border-width" => sided("border-%-width"),
        "border-style" => sided("border-%-style"),
        "border-color" => sided("border-%-color"),
        "border-radius" => longhands(CORNERS.map(|c| format!("border-{c}-radius")), four(text)?),
        "gap" => match values::words(text).as_slice() {
            [both] => Ok(vec![
                parse_named("row-gap", both)?,
                parse_named("column-gap", both)?,
            ]),
            [row, column] => Ok(vec![
                parse_named("row-gap", row)?,
                parse_named("column-gap", column)?,
            ]),
            _ => Err(format!("gap \"{}\"", text.trim())),
        },
        "border" => border(text),
        "border-top" | "border-right" | "border-bottom" | "border-left" => Ok(border(text)?
            .into_iter()
            .filter(|d| d.property().css_name().starts_with(name))
            .collect()),
        "flex" => flex(text),
        "list-style" => list_style(text),
        "text-decoration" => Ok(vec![parse_named("text-decoration-line", text)?]),
        "background" => match values::color(text) {
            Ok(color) => Ok(vec![Declaration::BackgroundColor(color)]),
            Err(_) => Ok(vec![parse_named("background-image", text)?]),
        },
        _ => parse_named(name, text).map(|declaration| vec![declaration]),
    }
}

/// `border: <width> <style> <color>`, any order, each optional.
fn border(text: &str) -> Result<Vec<Declaration>, String> {
    let (mut width, mut style, mut color) = ("0", "none", "currentcolor");
    let (mut seen_width, mut seen_style, mut seen_color) = (false, false, false);
    for word in values::words(text) {
        if !seen_style && values::keyword(word, BORDER_STYLE, "").is_ok() {
            style = word;
            seen_style = true;
        } else if !seen_width && border_width(word).is_ok() {
            width = word;
            seen_width = true;
        } else if !seen_color && values::color(word).is_ok() {
            color = word;
            seen_color = true;
        } else {
            return Err(format!("border \"{}\"", text.trim()));
        }
    }
    if !seen_width && seen_style {
        width = "medium";
    }
    let mut out = Vec::new();
    for side in SIDES {
        out.push(parse_named(&format!("border-{side}-width"), width)?);
        out.push(parse_named(&format!("border-{side}-style"), style)?);
        out.push(parse_named(&format!("border-{side}-color"), color)?);
    }
    Ok(out)
}

/// CSS's `flex` shorthand.
fn flex(text: &str) -> Result<Vec<Declaration>, String> {
    let words = values::words(text);
    let is_number = |w: &str| values::number(w).is_some();
    let (grow, shrink, basis) = match words.as_slice() {
        ["auto"] => ("1", "1", "auto"),
        ["none"] => ("0", "0", "auto"),
        ["initial"] => ("0", "1", "auto"),
        [g] if is_number(g) => (*g, "1", "0%"),
        [b] => ("1", "1", *b),
        [g, s] if is_number(s) => (*g, *s, "0%"),
        [g, b] => (*g, "1", *b),
        [g, s, b] => (*g, *s, *b),
        _ => return Err(format!("flex \"{}\"", text.trim())),
    };
    Ok(vec![
        parse_named("flex-grow", grow)?,
        parse_named("flex-shrink", shrink)?,
        parse_named("flex-basis", basis)?,
    ])
}

/// Properties whose bare numbers stay numbers in a `style` object; any other
/// number is px, as in React.
pub(crate) fn unitless(name: &str) -> bool {
    matches!(
        name,
        "line-height"
            | "opacity"
            | "flex-grow"
            | "flex-shrink"
            | "flex"
            | "font-weight"
            | "line-clamp"
            | "orphans"
            | "widows"
            | "scale"
    )
}

/// `backgroundColor` as `background-color`.
pub(crate) fn kebab(camel: &str) -> String {
    let mut out = String::with_capacity(camel.len() + 4);
    for c in camel.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for &property in Property::ALL {
            assert_eq!(Property::from_css_name(property.css_name()), Some(property));
        }
        assert_eq!(Property::from_css_name("float"), None);
        assert!(Property::Color.inherited() && !Property::Width.inherited());
    }

    #[test]
    fn initial_get_and_apply() {
        let mut style = ComputedStyle::initial();
        assert_eq!(
            style.get(Property::Display),
            Declaration::Display(Display::Inline)
        );
        style.apply(Declaration::Width(Size::Length(Length::Px(10.0))));
        assert_eq!(style.width, Size::Length(Length::Px(10.0)));
        let mut parent = ComputedStyle::initial();
        parent.font_weight = FontWeight::Weight(700);
        parent.width = Size::Auto;
        let child = ComputedStyle::inherit(&parent);
        assert_eq!(child.font_weight, FontWeight::Weight(700));
    }

    #[test]
    fn shorthands() {
        let padding = parse_declaration("padding", "1px 2px").unwrap();
        assert_eq!(
            padding,
            [
                Declaration::PaddingTop(Length::Px(1.0)),
                Declaration::PaddingRight(Length::Px(2.0)),
                Declaration::PaddingBottom(Length::Px(1.0)),
                Declaration::PaddingLeft(Length::Px(2.0)),
            ]
        );
        assert_eq!(
            parse_declaration("margin", "1px 2px 3px").unwrap()[3],
            Declaration::MarginLeft(LengthAuto::Length(Length::Px(2.0)))
        );
        assert_eq!(
            parse_declaration("gap", "4px 8px").unwrap()[1],
            Declaration::ColumnGap(Length::Px(8.0))
        );
        assert_eq!(
            parse_declaration("flex", "1").unwrap()[2],
            Declaration::FlexBasis(Size::Length(Length::Percent(0.0)))
        );
        assert_eq!(
            parse_declaration("flex", "2 30px").unwrap()[2],
            Declaration::FlexBasis(Size::Length(Length::Px(30.0)))
        );
        let border = parse_declaration("border", "1px dashed red").unwrap();
        assert_eq!(border.len(), 12);
        assert_eq!(border[1], Declaration::BorderTopStyle(BorderStyle::Dashed));
        assert_eq!(
            parse_declaration("border", "solid").unwrap()[0],
            Declaration::BorderTopWidth(Length::Px(3.0))
        );
        assert!(parse_declaration("border", "1px 2px").is_err());
        let left = parse_declaration("border-left", "2px dotted").unwrap();
        assert_eq!(left.len(), 3);
        assert_eq!(left[0], Declaration::BorderLeftWidth(Length::Px(2.0)));
        assert_eq!(parse_declaration("background", "red").unwrap().len(), 1);
        assert!(parse_declaration("padding", "1px 2px 3px 4px 5px").is_err());
        assert!(
            parse_declaration("float", "left")
                .unwrap_err()
                .starts_with("property")
        );
    }

    #[test]
    fn kebab_and_unitless() {
        assert_eq!(kebab("backgroundColor"), "background-color");
        assert_eq!(kebab("width"), "width");
        assert!(unitless("line-height") && !unitless("width"));
    }
}
