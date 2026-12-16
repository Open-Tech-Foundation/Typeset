//! Tailwind classes: parsing a class, and the table of utilities it can name.
//!
//! A utility gives [`Effect`]s, not only declarations, because Tailwind's
//! utilities talk to each other through `--tw-*` custom properties:
//! `translate-x-2` and `translate-y-3` together make one `translate`,
//! `leading-6` wins over the line height `text-sm` brings. Effects set those
//! values on the element, and declarations that read them are resolved once
//! every class has applied, as a browser resolves `var()`.

use std::cmp::Ordering;

use otf_typeset_tree::Error;

use crate::generated::{PROPERTY_ORDER, VARIANT_ORDER};
use crate::properties::Declaration as D;
use crate::theme::Theme;
use crate::values::{self, *};

/// A variant Typeset supports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Variant {
    /// `sm:` to `2xl:`, by the breakpoint's name.
    Breakpoint(&'static str),
    /// `print:`, which always applies.
    Print,
    /// `rtl:` (true) and `ltr:` (false): the element's `dir` directionality.
    Dir(bool),
}

impl Variant {
    fn bit(self) -> u64 {
        let name = match self {
            Self::Breakpoint(name) => name,
            Self::Print => "print",
            Self::Dir(true) => "rtl",
            Self::Dir(false) => "ltr",
        };
        VARIANT_ORDER
            .iter()
            .find(|(n, _)| *n == name)
            .map_or(0, |(_, bit)| 1u64 << bit)
    }
}

/// Which element a declaration lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// The element with the class.
    Element,
    /// Its children except the last (`space-*`, `divide-*`).
    Children,
}

/// A side of the box, for border styles that read `--tw-border-style`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

/// A declaration whose value depends on the element's `--tw-*` values.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Deferred {
    /// `border-*-style: var(--tw-border-style)`.
    BorderStyle(Side),
    /// `line-height: var(--tw-leading, <fallback>)`.
    LineHeight(LineHeight),
    /// `background-image: linear-gradient(var(--tw-gradient-stops))`, or
    /// `radial-gradient(…)`.
    Gradient(GradientKind),
    /// `translate: var(--tw-translate-x) var(--tw-translate-y)`.
    Translate,
    /// `border-spacing: var(--tw-border-spacing-x) var(--tw-border-spacing-y)`.
    BorderSpacing,
    /// `scale: var(--tw-scale-x) var(--tw-scale-y)`.
    Scale,
}

/// What a utility does to an element.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Effect {
    /// Sets a property.
    Set(D),
    /// Sets a property from the element's `--tw-*` values, at the end.
    Deferred(Deferred),
    /// A logical property (`padding-inline-start`, `border-start-end-radius`)
    /// as its left-to-right physical one: left and right swap when the
    /// element's `direction` is `rtl`. Wraps a `Set` or `Deferred`.
    Logical(Box<Effect>),
    /// `--tw-border-style`.
    BorderStyle(BorderStyle),
    /// `--tw-leading`.
    Leading(LineHeight),
    /// `--tw-gradient-position`, for a linear gradient.
    GradientDirection(GradientDirection),
    /// `--tw-gradient-position`, for a radial gradient.
    RadialPrelude(values::RadialPrelude),
    /// `--tw-gradient-from`, `-via`, `-to`, and whether the colour is
    /// sRGB-interpolating (it decides the default blending space).
    GradientColor(Stop, Color, bool),
    /// `--tw-gradient-from-position` and the like.
    GradientPosition(Stop, Length),
    /// `--tw-border-spacing-x`.
    BorderSpacingX(Length),
    /// `--tw-border-spacing-y`.
    BorderSpacingY(Length),
    /// `--tw-translate-x`.
    TranslateX(Length),
    /// `--tw-translate-y`.
    TranslateY(Length),
    /// `--tw-scale-x`.
    ScaleX(f32),
    /// `--tw-scale-y`.
    ScaleY(f32),
}

/// Which gradient function `background-image` calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GradientKind {
    Linear,
    Radial,
}

/// A gradient stop Tailwind names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    From,
    Via,
    To,
}

/// Where a class sorts, as Tailwind sorts it: by variants, then by the
/// positions of its properties in Tailwind's property order, then by how many
/// declarations it has (more first), then by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SortKey {
    pub(crate) variants: u64,
    pub(crate) order: Vec<u16>,
    pub(crate) count: u8,
}

impl SortKey {
    /// The property names, for the fixture check.
    #[cfg(test)]
    pub(crate) fn names(&self) -> Vec<&'static str> {
        self.order
            .iter()
            .filter_map(|&i| PROPERTY_ORDER.get(usize::from(i)).copied())
            .collect()
    }
}

/// A parsed class.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Utility {
    pub(crate) variants: Vec<Variant>,
    pub(crate) effects: Vec<(Target, Effect)>,
    pub(crate) sort: SortKey,
}

/// Orders two classes as Tailwind's output would.
pub(crate) fn compare(a: (&str, &SortKey), b: (&str, &SortKey)) -> Ordering {
    let (an, ak) = a;
    let (bn, bk) = b;
    ak.variants
        .cmp(&bk.variants)
        .then_with(|| {
            let shared = ak.order.iter().zip(&bk.order).find(|(x, y)| x != y);
            match shared {
                Some((x, y)) => x.cmp(y),
                // One is a prefix of the other: a missing position is last.
                None => ak.order.len().cmp(&bk.order.len()).reverse(),
            }
        })
        .then_with(|| bk.count.cmp(&ak.count))
        .then_with(|| natural(an, bn))
}

/// Tailwind's name comparison: runs of digits compare as numbers.
fn natural(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);
    while let (Some(&x), Some(&y)) = (a.get(i), b.get(j)) {
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let ie = i + a
                .get(i..)
                .map_or(0, |s| s.iter().take_while(|c| c.is_ascii_digit()).count());
            let je = j + b
                .get(j..)
                .map_or(0, |s| s.iter().take_while(|c| c.is_ascii_digit()).count());
            let (xs, ys) = (
                a.get(i..ie).unwrap_or_default(),
                b.get(j..je).unwrap_or_default(),
            );
            let xn: f64 = std::str::from_utf8(xs)
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0);
            let yn: f64 = std::str::from_utf8(ys)
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0);
            match xn
                .partial_cmp(&yn)
                .unwrap_or(Ordering::Equal)
                .then_with(|| xs.cmp(ys))
            {
                Ordering::Equal => {}
                other => return other,
            }
            i = ie;
            j = je;
            continue;
        }
        if x != y {
            return x.cmp(&y);
        }
        i += 1;
        j += 1;
    }
    a.len().cmp(&b.len())
}

fn sort(props: &[&str], count: u8) -> SortKey {
    let mut order: Vec<u16> = props
        .iter()
        .filter_map(|p| PROPERTY_ORDER.iter().position(|q| q == p))
        .filter_map(|i| u16::try_from(i).ok())
        .collect();
    order.sort_unstable();
    order.dedup();
    SortKey {
        variants: 0,
        order,
        count,
    }
}

/// A value after the root: named (`4`, `red-500`, `1/2` split later) or
/// arbitrary (`[120px]`, underscores read as spaces).
#[derive(Clone, Debug, PartialEq)]
enum Value {
    None,
    Named(String),
    Arbitrary(String),
}

impl Value {
    fn named(&self) -> Option<&str> {
        match self {
            Self::Named(name) => Some(name),
            _ => None,
        }
    }
}

/// The parts of a class without its variants.
struct Parts<'a> {
    negative: bool,
    root: &'a str,
    value: Value,
    modifier: Option<Value>,
}

/// Splits at `sep` outside brackets.
fn split_outside_brackets(text: &str, sep: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth -= 1,
            c if c == sep && depth == 0 => {
                parts.push(text.get(start..i).unwrap_or_default());
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(text.get(start..).unwrap_or_default());
    parts
}

/// An arbitrary value's text: `_` is a space, `\_` an underscore.
fn arbitrary(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'_') => {
                out.push('_');
                chars.next();
            }
            '_' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn value_of(text: &str) -> Option<Value> {
    if text.is_empty() {
        return None;
    }
    if let Some(inner) = text.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        if inner.is_empty() {
            return None;
        }
        return Some(Value::Arbitrary(arbitrary(inner)));
    }
    if text.contains(['[', ']']) {
        return None;
    }
    Some(Value::Named(text.to_owned()))
}

/// Every root a functional utility has, longest match first by construction.
pub(crate) const ROOTS: &[&str] = &[
    "inset-x",
    "inset-y",
    "inset",
    "top",
    "right",
    "bottom",
    "left",
    "min-w",
    "min-h",
    "max-w",
    "max-h",
    "size",
    "w",
    "h",
    "px",
    "py",
    "pt",
    "pr",
    "pb",
    "pl",
    "ps",
    "pe",
    "p",
    "mx",
    "my",
    "mt",
    "mr",
    "mb",
    "ml",
    "ms",
    "me",
    "m",
    "gap-x",
    "gap-y",
    "gap",
    "space-x",
    "space-y",
    "border-x",
    "border-y",
    "border-t",
    "border-r",
    "border-b",
    "border-l",
    "border-s",
    "border-e",
    "border",
    "rounded-tl",
    "rounded-tr",
    "rounded-br",
    "rounded-bl",
    "rounded-ss",
    "rounded-se",
    "rounded-es",
    "rounded-ee",
    "rounded-t",
    "rounded-r",
    "rounded-b",
    "rounded-l",
    "rounded-s",
    "rounded-e",
    "rounded",
    "divide-x",
    "divide-y",
    "divide",
    "flex",
    "grow",
    "shrink",
    "basis",
    "grid-cols",
    "grid-rows",
    "col-span",
    "row-span",
    "font",
    "text",
    "leading",
    "tracking",
    "line-clamp",
    "align",
    "bg-linear-to",
    "bg-radial",
    "bg",
    "from",
    "via",
    "to",
    "opacity",
    "z",
    "decoration",
    "fill",
    "stroke",
    "rotate",
    "scale-x",
    "scale-y",
    "scale",
    "translate-x",
    "border-spacing",
    "border-spacing-x",
    "border-spacing-y",
    "translate-y",
    "mix-blend",
    "object",
    "break-before",
    "break-after",
    "break-inside",
    "box-decoration",
    "whitespace",
    "justify",
    "items",
    "self",
    "content",
    "overflow",
];

/// The classes that stand alone, as `statics` matches them; a test keeps
/// the two in step.
pub(crate) const STATIC_CLASSES: &[&str] = &[
    "block",
    "flex",
    "grid",
    "inline",
    "inline-block",
    "hidden",
    "table",
    "table-header-group",
    "table-row-group",
    "table-footer-group",
    "table-row",
    "table-cell",
    "static",
    "relative",
    "absolute",
    "fixed",
    "overflow-hidden",
    "overflow-visible",
    "flex-row",
    "flex-row-reverse",
    "flex-col",
    "flex-col-reverse",
    "flex-wrap",
    "flex-wrap-reverse",
    "flex-nowrap",
    "italic",
    "border-collapse",
    "border-separate",
    "table-auto",
    "table-fixed",
    "not-italic",
    "text-left",
    "text-start",
    "text-end",
    "text-center",
    "text-right",
    "text-justify",
    "underline",
    "line-through",
    "no-underline",
    "uppercase",
    "lowercase",
    "capitalize",
    "normal-case",
    "align-baseline",
    "align-top",
    "align-middle",
    "align-bottom",
    "align-text-top",
    "align-text-bottom",
    "align-sub",
    "align-super",
    "break-words",
    "break-all",
    "break-keep",
    "break-normal",
    "truncate",
    "grow",
    "shrink",
];

/// Splits `-mt-2/50` into its parts, or `None` if no root matches.
fn parts(utility: &str) -> Option<Parts<'_>> {
    let (negative, rest) = match utility.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, utility),
    };
    let slashes = split_outside_brackets(rest, '/');
    let (base, modifier) = match slashes.as_slice() {
        [base] => (*base, None),
        [base, modifier] => (*base, Some(value_of(modifier)?)),
        _ => return None,
    };
    if ROOTS.contains(&base) {
        return Some(Parts {
            negative,
            root: base,
            value: Value::None,
            modifier,
        });
    }
    // The longest root that is a prefix followed by `-`.
    for (i, _) in base
        .match_indices('-')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let root = base.get(..i)?;
        if ROOTS.contains(&root) {
            let value = value_of(base.get(i + 1..)?)?;
            return Some(Parts {
                negative,
                root,
                value,
                modifier,
            });
        }
    }
    None
}

/// Context for one class's errors.
struct Class<'a> {
    raw: &'a str,
    theme: &'a Theme,
}

impl Class<'_> {
    fn unsupported(&self) -> Error {
        Error::unsupported(format!("class \"{}\"", self.raw))
    }

    /// A value Typeset cannot read. Classes are unsupported rather than
    /// invalid: `w-[40ch]` is good CSS that Typeset does not have.
    fn invalid(&self, why: String) -> Error {
        Error::unsupported(format!("class \"{}\": {why}", self.raw))
    }

    /// Reads a theme value, or says the theme has none.
    fn theme_value(&self, name: &str) -> Result<&str, Error> {
        self.theme.get(name).ok_or_else(|| {
            Error::unsupported(format!("class \"{}\" (the theme has no {name})", self.raw))
        })
    }

    fn parse<T>(&self, result: Result<T, String>) -> Result<T, Error> {
        result.map_err(|why| self.invalid(why))
    }

    /// `--spacing` times `n` (a multiple of 0.25), or `px`.
    fn spacing(&self, name: &str) -> Result<Option<Length>, Error> {
        if name == "px" {
            return Ok(Some(Length::Px(1.0)));
        }
        let Some(n) = values::number(name) else {
            return Ok(None);
        };
        if n < 0.0
            || (n * 4.0).fract() != 0.0
            || name.starts_with(['+', '-'])
            || name.contains(['e', 'E'])
        {
            return Ok(None);
        }
        let step = self.parse(values::length(self.theme_value("--spacing")?))?;
        Ok(Some(match step {
            Length::Px(px) => Length::Px(px * n),
            Length::Em(em) => Length::Em(em * n),
            Length::Percent(p) => Length::Percent(p * n),
            Length::Vw(v) => Length::Vw(v * n),
            Length::Vh(v) => Length::Vh(v * n),
        }))
    }

    /// A colour from a named value or an arbitrary one, with an opacity
    /// modifier applied.
    fn color(&self, value: &Value, modifier: Option<&Value>) -> Result<Option<Color>, Error> {
        let color = match value {
            Value::Named(name) => match name.as_str() {
                "current" => Color::CurrentColor(1.0),
                "inherit" => Color::Inherit,
                "transparent" => Color::transparent(),
                name => match self.theme.lookup("color", name) {
                    Some(text) => self.parse(values::color(text))?,
                    None => return Ok(None),
                },
            },
            Value::Arbitrary(text) => match values::color(text) {
                Ok(color) => color,
                Err(_) => return Ok(None),
            },
            Value::None => return Ok(None),
        };
        let Some(modifier) = modifier else {
            return Ok(Some(color));
        };
        let alpha = match modifier {
            Value::Named(n) => match values::number(n) {
                Some(n) if n >= 0.0 && !n.is_nan() => n / 100.0,
                _ => return Err(self.unsupported()),
            },
            Value::Arbitrary(text) => self.parse(values::number_or_percent(text))?,
            Value::None => return Err(self.unsupported()),
        };
        Ok(Some(self.parse(color.with_alpha(alpha.clamp(0.0, 1.0)))?))
    }
}

/// `1/2` as 50%, when the class's value and modifier are whole numbers.
fn fraction(value: &Value, modifier: Option<&Value>) -> Option<Length> {
    let (Value::Named(n), Some(Value::Named(d))) = (value, modifier) else {
        return None;
    };
    let is_int = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !is_int(n) || !is_int(d) {
        return None;
    }
    let (n, d) = (values::number(n)?, values::number(d)?);
    if d == 0.0 {
        return None;
    }
    Some(Length::Percent(n / d * 100.0))
}

fn whole(name: &str) -> Option<u32> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    name.parse().ok()
}

fn set(d: D) -> (Target, Effect) {
    (Target::Element, Effect::Set(d))
}

fn child(d: D) -> (Target, Effect) {
    (Target::Children, Effect::Set(d))
}

/// The variants Typeset has.
pub(crate) const VARIANTS: [&str; 8] = ["sm", "md", "lg", "xl", "2xl", "print", "rtl", "ltr"];

/// Parses one class. An error names the class and, where the gap table has
/// one, carries a hint.
pub(crate) fn parse(raw: &str, theme: &Theme) -> Result<Utility, Error> {
    parse_class(raw, theme).map_err(|e| {
        let segments = split_outside_brackets(raw, ':');
        let (utility, variants) = segments
            .split_last()
            .map_or((raw, &[][..]), |(u, v)| (*u, v));
        let utility = utility.trim_start_matches('!').trim_end_matches('!');
        e.with_subject(raw)
            .with_hint(crate::gaps::class_hint(raw, variants, utility))
    })
}

fn parse_class(raw: &str, theme: &Theme) -> Result<Utility, Error> {
    let class = Class { raw, theme };
    if raw.starts_with('!') || raw.ends_with('!') {
        return Err(Error::unsupported(format!(
            "class \"{raw}\" (important classes are not supported)"
        )));
    }
    let segments = split_outside_brackets(raw, ':');
    let Some((utility, variant_names)) = segments.split_last() else {
        return Err(class.unsupported());
    };
    let mut variants = Vec::new();
    let mut bits = 0;
    for name in variant_names {
        let variant = match *name {
            "sm" => Variant::Breakpoint("sm"),
            "md" => Variant::Breakpoint("md"),
            "lg" => Variant::Breakpoint("lg"),
            "xl" => Variant::Breakpoint("xl"),
            "2xl" => Variant::Breakpoint("2xl"),
            "print" => Variant::Print,
            "rtl" => Variant::Dir(true),
            "ltr" => Variant::Dir(false),
            other => {
                return Err(Error::unsupported(format!(
                    "variant \"{other}:\" in class \"{raw}\" (Typeset has sm: to 2xl:, print:, rtl: and ltr:)"
                )));
            }
        };
        bits |= variant.bit();
        variants.push(variant);
    }
    let (mut effects, mut sort) = utility_effects(utility, &class)?;
    if is_logical(utility) {
        for (_, effect) in &mut effects {
            if matches!(effect, Effect::Set(_) | Effect::Deferred(_)) {
                let inner = std::mem::replace(effect, Effect::Deferred(Deferred::Scale));
                *effect = Effect::Logical(Box::new(inner));
            }
        }
    }
    sort.variants = bits;
    Ok(Utility {
        variants,
        effects,
        sort,
    })
}

type Effects = (Vec<(Target, Effect)>, SortKey);

/// Whether a utility (without variants) sets inline-start or -end
/// properties, which follow the element's direction.
fn is_logical(utility: &str) -> bool {
    let name = utility.strip_prefix('-').unwrap_or(utility);
    let exact_or_dash = |root: &str| {
        name == root
            || name
                .strip_prefix(root)
                .is_some_and(|rest| rest.starts_with('-'))
    };
    [
        "ps", "pe", "ms", "me", "space-x", "divide-x", "border-s", "border-e",
    ]
    .into_iter()
    .chain([
        "rounded-s",
        "rounded-e",
        "rounded-ss",
        "rounded-se",
        "rounded-es",
        "rounded-ee",
    ])
    .any(exact_or_dash)
}

/// A physical declaration with left and right swapped: a logical property's
/// value for right-to-left elements.
pub(crate) fn mirror(declaration: D) -> D {
    use D::*;
    match declaration {
        PaddingLeft(v) => PaddingRight(v),
        PaddingRight(v) => PaddingLeft(v),
        MarginLeft(v) => MarginRight(v),
        MarginRight(v) => MarginLeft(v),
        BorderLeftWidth(v) => BorderRightWidth(v),
        BorderRightWidth(v) => BorderLeftWidth(v),
        BorderLeftStyle(v) => BorderRightStyle(v),
        BorderRightStyle(v) => BorderLeftStyle(v),
        BorderLeftColor(v) => BorderRightColor(v),
        BorderRightColor(v) => BorderLeftColor(v),
        BorderTopLeftRadius(v) => BorderTopRightRadius(v),
        BorderTopRightRadius(v) => BorderTopLeftRadius(v),
        BorderBottomLeftRadius(v) => BorderBottomRightRadius(v),
        BorderBottomRightRadius(v) => BorderBottomLeftRadius(v),
        other => other,
    }
}

fn one(d: D, props: &[&str], count: u8) -> Result<Effects, Error> {
    Ok((vec![set(d)], sort(props, count)))
}

fn statics(utility: &str) -> Option<Effects> {
    use D::*;
    let s = |d: D, p: &str| Some((vec![set(d)], sort(&[p], 1)));
    match utility {
        "block" => s(Display(values::Display::Block), "display"),
        "flex" => s(Display(values::Display::Flex), "display"),
        "grid" => s(Display(values::Display::Grid), "display"),
        "inline" => s(Display(values::Display::Inline), "display"),
        "inline-block" => s(Display(values::Display::InlineBlock), "display"),
        "hidden" => s(Display(values::Display::None), "display"),
        "table" => s(Display(values::Display::Table), "display"),
        "table-header-group" => s(Display(values::Display::TableHeaderGroup), "display"),
        "table-row-group" => s(Display(values::Display::TableRowGroup), "display"),
        "table-footer-group" => s(Display(values::Display::TableFooterGroup), "display"),
        "table-row" => s(Display(values::Display::TableRow), "display"),
        "table-cell" => s(Display(values::Display::TableCell), "display"),
        "static" => s(Position(values::Position::Static), "position"),
        "relative" => s(Position(values::Position::Relative), "position"),
        "absolute" => s(Position(values::Position::Absolute), "position"),
        "fixed" => s(Position(values::Position::Fixed), "position"),
        "overflow-hidden" => s(Overflow(values::Overflow::Hidden), "overflow"),
        "overflow-visible" => s(Overflow(values::Overflow::Visible), "overflow"),
        "flex-row" => s(FlexDirection(values::FlexDirection::Row), "flex-direction"),
        "flex-row-reverse" => s(
            FlexDirection(values::FlexDirection::RowReverse),
            "flex-direction",
        ),
        "flex-col" => s(
            FlexDirection(values::FlexDirection::Column),
            "flex-direction",
        ),
        "flex-col-reverse" => s(
            FlexDirection(values::FlexDirection::ColumnReverse),
            "flex-direction",
        ),
        "flex-wrap" => s(FlexWrap(values::FlexWrap::Wrap), "flex-wrap"),
        "flex-wrap-reverse" => s(FlexWrap(values::FlexWrap::WrapReverse), "flex-wrap"),
        "flex-nowrap" => s(FlexWrap(values::FlexWrap::Nowrap), "flex-wrap"),
        "italic" => s(FontStyle(values::FontStyle::Italic), "font-style"),
        "border-collapse" => s(
            BorderCollapse(values::BorderCollapse::Collapse),
            "border-collapse",
        ),
        "border-separate" => s(
            BorderCollapse(values::BorderCollapse::Separate),
            "border-collapse",
        ),
        "table-auto" => s(TableLayout(values::TableLayout::Auto), "table-layout"),
        "table-fixed" => s(TableLayout(values::TableLayout::Fixed), "table-layout"),
        "not-italic" => s(FontStyle(values::FontStyle::Normal), "font-style"),
        "text-left" => s(TextAlign(values::TextAlign::Left), "text-align"),
        "text-start" => s(TextAlign(values::TextAlign::Start), "text-align"),
        "text-end" => s(TextAlign(values::TextAlign::End), "text-align"),
        "text-center" => s(TextAlign(values::TextAlign::Center), "text-align"),
        "text-right" => s(TextAlign(values::TextAlign::Right), "text-align"),
        "text-justify" => s(TextAlign(values::TextAlign::Justify), "text-align"),
        "underline" => s(
            TextDecorationLine(Decoration {
                underline: true,
                line_through: false,
            }),
            "text-decoration-line",
        ),
        "line-through" => s(
            TextDecorationLine(Decoration {
                underline: false,
                line_through: true,
            }),
            "text-decoration-line",
        ),
        "no-underline" => s(
            TextDecorationLine(Decoration::default()),
            "text-decoration-line",
        ),
        "uppercase" => s(
            TextTransform(values::TextTransform::Uppercase),
            "text-transform",
        ),
        "lowercase" => s(
            TextTransform(values::TextTransform::Lowercase),
            "text-transform",
        ),
        "capitalize" => s(
            TextTransform(values::TextTransform::Capitalize),
            "text-transform",
        ),
        "normal-case" => s(TextTransform(values::TextTransform::None), "text-transform"),
        "align-baseline" | "align-top" | "align-middle" | "align-bottom" | "align-text-top"
        | "align-text-bottom" | "align-sub" | "align-super" => {
            let keyword = utility.strip_prefix("align-").unwrap_or(utility);
            let value = values::keyword(keyword, values::VERTICAL_ALIGN, "vertical-align").ok()?;
            s(VerticalAlign(value), "vertical-align")
        }
        "break-words" => s(
            OverflowWrap(values::OverflowWrap::BreakWord),
            "overflow-wrap",
        ),
        "break-all" => s(WordBreak(values::WordBreak::BreakAll), "word-break"),
        "break-keep" => s(WordBreak(values::WordBreak::KeepAll), "word-break"),
        "break-normal" => Some((
            vec![
                set(OverflowWrap(values::OverflowWrap::Normal)),
                set(WordBreak(values::WordBreak::Normal)),
            ],
            sort(&["overflow-wrap", "word-break"], 2),
        )),
        "truncate" => Some((
            vec![
                set(Overflow(values::Overflow::Hidden)),
                set(TextOverflow(values::TextOverflow::Ellipsis)),
                set(WhiteSpace(values::WhiteSpace::Nowrap)),
            ],
            sort(&["overflow", "text-overflow", "white-space"], 3),
        )),
        "grow" => s(FlexGrow(1.0), "flex-grow"),
        "shrink" => s(FlexShrink(1.0), "flex-shrink"),
        _ => None,
    }
}

/// Keyword utilities: `<root>-<name>` setting one property from a table.
fn keyword_effects(root: &str, name: &str) -> Option<Effects> {
    use D::*;
    fn find(table: &'static [(&'static str, &'static str)], name: &str) -> Option<&'static str> {
        table.iter().find(|(n, _)| *n == name).map(|(_, css)| *css)
    }
    let pick = |table: &'static [(&'static str, &'static str)]| find(table, name);
    const CONTENT: &[(&str, &str)] = &[
        ("start", "flex-start"),
        ("end", "flex-end"),
        ("center", "center"),
        ("between", "space-between"),
        ("around", "space-around"),
        ("evenly", "space-evenly"),
        ("stretch", "stretch"),
        ("normal", "normal"),
    ];
    const ITEMS: &[(&str, &str)] = &[
        ("start", "flex-start"),
        ("end", "flex-end"),
        ("center", "center"),
        ("baseline", "baseline"),
        ("stretch", "stretch"),
    ];
    let (declaration, prop) = match root {
        "justify" => (
            JustifyContent(values::keyword(pick(CONTENT)?, CONTENT_ALIGN, "").ok()?),
            "justify-content",
        ),
        "content" => (
            AlignContent(values::keyword(pick(CONTENT)?, CONTENT_ALIGN, "").ok()?),
            "align-content",
        ),
        "items" => (
            AlignItems(values::keyword(pick(ITEMS)?, ITEM_ALIGN, "").ok()?),
            "align-items",
        ),
        "self" => (
            AlignSelf(if name == "auto" {
                SelfAlign::Auto
            } else {
                SelfAlign::Item(values::keyword(pick(ITEMS)?, ITEM_ALIGN, "").ok()?)
            }),
            "align-self",
        ),
        "whitespace" => (
            WhiteSpace(values::keyword(name, WHITE_SPACE, "").ok()?),
            "white-space",
        ),
        "mix-blend" => (
            MixBlendMode(values::keyword(name, BLEND_MODE, "").ok()?),
            "mix-blend-mode",
        ),
        "object" => match name {
            "contain" | "cover" => (
                ObjectFit(values::keyword(name, OBJECT_FIT, "").ok()?),
                "object-fit",
            ),
            _ => return None,
        },
        // Tailwind has no `recto` or `verso` class; `style` objects do.
        "break-before" if !matches!(name, "recto" | "verso") => (
            BreakBefore(values::keyword(name, BREAK_BETWEEN, "").ok()?),
            "break-before",
        ),
        // Tailwind has no `recto` or `verso` class; `style` objects do.
        "break-after" if !matches!(name, "recto" | "verso") => (
            BreakAfter(values::keyword(name, BREAK_BETWEEN, "").ok()?),
            "break-after",
        ),
        "break-inside" => (
            BreakInside(values::keyword(name, BREAK_INSIDE, "").ok()?),
            "break-inside",
        ),
        "box-decoration" if name == "slice" => (
            BoxDecorationBreak(values::BoxDecorationBreak::Slice),
            "box-decoration-break",
        ),
        "overflow" => return None,
        _ => return None,
    };
    // Tailwind writes box-decoration-break twice, once prefixed, and sorts
    // by the count.
    let count = if prop == "box-decoration-break" { 2 } else { 1 };
    Some((vec![set(declaration)], sort(&[prop], count)))
}

fn utility_effects(utility: &str, class: &Class<'_>) -> Result<Effects, Error> {
    if let Some(effects) = statics(utility) {
        return Ok(effects);
    }
    if utility == "box-decoration-clone" {
        return Err(class.invalid(crate::properties::DECORATION_CLONE.to_owned()));
    }
    let parts = parts(utility).ok_or_else(|| class.unsupported())?;
    if let (Value::Named(name), None, false) = (&parts.value, &parts.modifier, parts.negative)
        && let Some(effects) = keyword_effects(parts.root, name)
    {
        return Ok(effects);
    }
    functional(&parts, class)?.ok_or_else(|| class.unsupported())
}

/// The sides a side suffix names.
fn sides(suffix: &str) -> &'static [Side] {
    match suffix {
        "x" | "inline" => &[Side::Right, Side::Left],
        "y" => &[Side::Top, Side::Bottom],
        "t" => &[Side::Top],
        "r" | "e" => &[Side::Right],
        "b" => &[Side::Bottom],
        "l" | "s" => &[Side::Left],
        _ => &[Side::Top, Side::Right, Side::Bottom, Side::Left],
    }
}

fn padding(side: Side, value: Length) -> D {
    match side {
        Side::Top => D::PaddingTop(value),
        Side::Right => D::PaddingRight(value),
        Side::Bottom => D::PaddingBottom(value),
        Side::Left => D::PaddingLeft(value),
    }
}

fn margin(side: Side, value: LengthAuto) -> D {
    match side {
        Side::Top => D::MarginTop(value),
        Side::Right => D::MarginRight(value),
        Side::Bottom => D::MarginBottom(value),
        Side::Left => D::MarginLeft(value),
    }
}

fn inset(side: Side, value: LengthAuto) -> D {
    match side {
        Side::Top => D::Top(value),
        Side::Right => D::Right(value),
        Side::Bottom => D::Bottom(value),
        Side::Left => D::Left(value),
    }
}

pub(crate) fn border_width(side: Side, value: Length) -> D {
    match side {
        Side::Top => D::BorderTopWidth(value),
        Side::Right => D::BorderRightWidth(value),
        Side::Bottom => D::BorderBottomWidth(value),
        Side::Left => D::BorderLeftWidth(value),
    }
}

pub(crate) fn border_style(side: Side, value: BorderStyle) -> D {
    match side {
        Side::Top => D::BorderTopStyle(value),
        Side::Right => D::BorderRightStyle(value),
        Side::Bottom => D::BorderBottomStyle(value),
        Side::Left => D::BorderLeftStyle(value),
    }
}

fn border_color(side: Side, value: Color) -> D {
    match side {
        Side::Top => D::BorderTopColor(value),
        Side::Right => D::BorderRightColor(value),
        Side::Bottom => D::BorderBottomColor(value),
        Side::Left => D::BorderLeftColor(value),
    }
}

/// A corner's declaration and the property Tailwind sorts it by.
type Corner = (fn(Radius) -> D, &'static str);

const ALL_SIDES: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

/// A length from spacing, a fraction, `full` or an arbitrary value.
fn spacing_like(
    class: &Class<'_>,
    parts: &Parts<'_>,
    fractions: bool,
) -> Result<Option<Length>, Error> {
    let value = match &parts.value {
        Value::Named(name) => {
            if fractions && let Some(f) = fraction(&parts.value, parts.modifier.as_ref()) {
                f
            } else if parts.modifier.is_some() {
                return Ok(None);
            } else if fractions && name == "full" {
                Length::Percent(100.0)
            } else {
                match class.spacing(name)? {
                    Some(length) => length,
                    None => return Ok(None),
                }
            }
        }
        Value::Arbitrary(text) => {
            if parts.modifier.is_some() {
                return Ok(None);
            }
            class.parse(values::length(text))?
        }
        Value::None => return Ok(None),
    };
    Ok(Some(values::signed(value, parts.negative)))
}

/// `w-*`, `h-*` and their relatives.
/// A size: keywords, the container scale where `containers` (Tailwind's
/// widths: `w`, `min-w`, `max-w`, `basis`), arbitrary values and spacing.
fn size_value(
    class: &Class<'_>,
    parts: &Parts<'_>,
    axis_vw: bool,
    allow_none: bool,
    containers: bool,
) -> Result<Option<Size>, Error> {
    if parts.negative {
        return Ok(None);
    }
    if let Value::Named(name) = &parts.value
        && parts.modifier.is_none()
    {
        let keyword = match name.as_str() {
            "auto" if !allow_none => Some(Size::Auto),
            "none" if allow_none => Some(Size::None),
            "min" => Some(Size::MinContent),
            "max" => Some(Size::MaxContent),
            "fit" => Some(Size::FitContent),
            "screen" => Some(Size::Length(if axis_vw {
                Length::Vw(100.0)
            } else {
                Length::Vh(100.0)
            })),
            _ => None,
        };
        if keyword.is_some() {
            return Ok(keyword);
        }
        if containers && let Some(container) = class.theme.lookup("container", name) {
            return Ok(Some(Size::Length(
                class.parse(values::non_negative(container))?,
            )));
        }
    }
    if let Value::Arbitrary(text) = &parts.value
        && parts.modifier.is_none()
    {
        return class.parse(values::size(text)).map(Some);
    }
    Ok(spacing_like(class, parts, true)?.map(Size::Length))
}

fn functional(parts: &Parts<'_>, class: &Class<'_>) -> Result<Option<Effects>, Error> {
    use D::*;
    let root = parts.root;
    let value = &parts.value;
    let modifier = parts.modifier.as_ref();
    let neg = parts.negative;
    let props_1 = |p: &str| sort(&[p], 1);
    Ok(Some(match root {
        // ---- Padding, margin, gap, space ----
        "p" | "px" | "py" | "pt" | "pr" | "pb" | "pl" | "ps" | "pe" => {
            if neg {
                return Ok(None);
            }
            let Some(length) = spacing_like(class, parts, false)? else {
                return Ok(None);
            };
            let length = class.parse(values::non_negative_length(length))?;
            let prop = match root {
                "p" => "padding",
                "px" => "padding-inline",
                "py" => "padding-block",
                "pt" => "padding-top",
                "pr" => "padding-right",
                "pb" => "padding-bottom",
                "pl" => "padding-left",
                "ps" => "padding-inline-start",
                _ => "padding-inline-end",
            };
            let effects = sides(root.get(1..).unwrap_or(""))
                .iter()
                .map(|&side| set(padding(side, length)))
                .collect();
            (effects, props_1(prop))
        }
        "m" | "mx" | "my" | "mt" | "mr" | "mb" | "ml" | "ms" | "me" => {
            let value = match value {
                Value::Named(n) if n == "auto" && !neg && modifier.is_none() => LengthAuto::Auto,
                _ => match spacing_like(class, parts, false)? {
                    Some(length) => LengthAuto::Length(length),
                    None => return Ok(None),
                },
            };
            let prop = match root {
                "m" => "margin",
                "mx" => "margin-inline",
                "my" => "margin-block",
                "mt" => "margin-top",
                "mr" => "margin-right",
                "mb" => "margin-bottom",
                "ml" => "margin-left",
                "ms" => "margin-inline-start",
                _ => "margin-inline-end",
            };
            let effects = sides(root.get(1..).unwrap_or(""))
                .iter()
                .map(|&side| set(margin(side, value)))
                .collect();
            (effects, props_1(prop))
        }
        "gap" | "gap-x" | "gap-y" => {
            if neg {
                return Ok(None);
            }
            let Some(length) = spacing_like(class, parts, false)? else {
                return Ok(None);
            };
            let length = class.parse(values::non_negative_length(length))?;
            match root {
                "gap" => (
                    vec![set(RowGap(length)), set(ColumnGap(length))],
                    props_1("gap"),
                ),
                "gap-x" => (vec![set(ColumnGap(length))], props_1("column-gap")),
                _ => (vec![set(RowGap(length))], props_1("row-gap")),
            }
        }
        "space-x" | "space-y" => {
            let Some(length) = spacing_like(class, parts, false)? else {
                return Ok(None);
            };
            let zero = LengthAuto::Length(Length::ZERO);
            let length = LengthAuto::Length(length);
            if root == "space-x" {
                (
                    vec![child(MarginLeft(zero)), child(MarginRight(length))],
                    sort(&["row-gap"], 4),
                )
            } else {
                (
                    vec![child(MarginTop(zero)), child(MarginBottom(length))],
                    sort(&["column-gap"], 4),
                )
            }
        }
        // ---- Insets and sizes ----
        "inset" | "inset-x" | "inset-y" | "top" | "right" | "bottom" | "left" => {
            let value = match value {
                Value::Named(n) if n == "auto" && !neg && modifier.is_none() => LengthAuto::Auto,
                _ => match spacing_like(class, parts, true)? {
                    Some(length) => LengthAuto::Length(length),
                    None => return Ok(None),
                },
            };
            let (targets, prop): (&[Side], &str) = match root {
                "inset" => (&ALL_SIDES, "inset"),
                "inset-x" => (&[Side::Left, Side::Right], "inset-inline"),
                "inset-y" => (&[Side::Top, Side::Bottom], "inset-block"),
                "top" => (&[Side::Top], "top"),
                "right" => (&[Side::Right], "right"),
                "bottom" => (&[Side::Bottom], "bottom"),
                _ => (&[Side::Left], "left"),
            };
            (
                targets.iter().map(|&s| set(inset(s, value))).collect(),
                props_1(prop),
            )
        }
        "w" | "min-w" | "max-w" | "h" | "min-h" | "max-h" | "size" | "basis" => {
            let horizontal = matches!(root, "w" | "min-w" | "max-w" | "size" | "basis");
            let containers = matches!(root, "w" | "min-w" | "max-w" | "basis");
            // Tailwind gives `basis` no content keywords and `screen`, and
            // `size` no `screen`.
            if let Value::Named(n) = value
                && ((root == "basis" && matches!(n.as_str(), "min" | "max" | "fit" | "screen"))
                    || (root == "size" && n == "screen"))
            {
                return Ok(None);
            }
            let Some(size) = size_value(
                class,
                parts,
                horizontal,
                root.starts_with("max-"),
                containers,
            )?
            else {
                return Ok(None);
            };
            match root {
                "w" => (vec![set(Width(size))], props_1("width")),
                "min-w" => (vec![set(MinWidth(size))], props_1("min-width")),
                "max-w" => (vec![set(MaxWidth(size))], props_1("max-width")),
                "h" => (vec![set(Height(size))], props_1("height")),
                "min-h" => (vec![set(MinHeight(size))], props_1("min-height")),
                "max-h" => (vec![set(MaxHeight(size))], props_1("max-height")),
                "basis" => (vec![set(FlexBasis(size))], props_1("flex-basis")),
                _ => {
                    let height = match (value, size) {
                        (Value::Named(n), Size::Length(Length::Vw(v))) if n == "screen" => {
                            Size::Length(Length::Vh(v))
                        }
                        _ => size,
                    };
                    (
                        vec![set(Width(size)), set(Height(height))],
                        sort(&["width", "height"], 3),
                    )
                }
            }
        }
        // ---- Borders ----
        "border" | "border-x" | "border-y" | "border-t" | "border-r" | "border-b" | "border-l"
        | "border-s" | "border-e" => {
            if neg {
                return Ok(None);
            }
            let suffix = root.strip_prefix("border-").unwrap_or("");
            let targets = sides(suffix);
            let logical = match suffix {
                "" => "border",
                "x" => "border-inline",
                "y" => "border-block",
                "t" => "border-top",
                "r" => "border-right",
                "b" => "border-bottom",
                "l" => "border-left",
                "s" => "border-inline-start",
                _ => "border-inline-end",
            };
            if suffix.is_empty()
                && let Value::Named(name) = value
                && modifier.is_none()
                && let Ok(style) = values::keyword(name, BORDER_STYLE, "")
            {
                let mut effects = vec![(Target::Element, Effect::BorderStyle(style))];
                effects.extend(ALL_SIDES.iter().map(|&s| set(border_style(s, style))));
                return Ok(Some((effects, sort(&["border-style"], 2))));
            }
            let width = match value {
                Value::None if modifier.is_none() => Some(Length::Px(1.0)),
                Value::Named(n) if modifier.is_none() => whole(n).map(|n| Length::Px(n as f32)),
                Value::Arbitrary(text) if modifier.is_none() && values::color(text).is_err() => {
                    Some(class.parse(values::non_negative(text))?)
                }
                _ => None,
            };
            if let Some(width) = width {
                let mut effects: Vec<_> = targets
                    .iter()
                    .map(|&s| set(border_width(s, width)))
                    .collect();
                effects.extend(
                    targets
                        .iter()
                        .map(|&s| (Target::Element, Effect::Deferred(Deferred::BorderStyle(s)))),
                );
                let w = format!("{logical}-width");
                let st = format!("{logical}-style");
                return Ok(Some((effects, sort(&[&w, &st], 2))));
            }
            let Some(color) = class.color(value, modifier)? else {
                return Ok(None);
            };
            let effects = targets
                .iter()
                .map(|&s| set(border_color(s, color.clone())))
                .collect();
            (effects, props_1(&format!("{logical}-color")))
        }
        "divide-x" | "divide-y" => {
            if neg {
                return Ok(None);
            }
            let width = match value {
                Value::None if modifier.is_none() => Length::Px(1.0),
                Value::Named(n) if modifier.is_none() => match whole(n) {
                    Some(n) => Length::Px(n as f32),
                    None => return Ok(None),
                },
                Value::Arbitrary(text) if modifier.is_none() => {
                    class.parse(values::non_negative(text))?
                }
                _ => return Ok(None),
            };
            let (start, end, prop, count) = if root == "divide-x" {
                (Side::Left, Side::Right, "divide-x-width", 5)
            } else {
                (Side::Top, Side::Bottom, "divide-y-width", 6)
            };
            (
                vec![
                    child(border_width(start, Length::ZERO)),
                    child(border_width(end, width)),
                    (
                        Target::Children,
                        Effect::Deferred(Deferred::BorderStyle(start)),
                    ),
                    (
                        Target::Children,
                        Effect::Deferred(Deferred::BorderStyle(end)),
                    ),
                ],
                sort(&[prop], count),
            )
        }
        "divide" => {
            if neg {
                return Ok(None);
            }
            if let Value::Named(name) = value
                && modifier.is_none()
                && let Ok(style) = values::keyword(name, BORDER_STYLE, "")
            {
                let mut effects = vec![(Target::Children, Effect::BorderStyle(style))];
                effects.extend(ALL_SIDES.iter().map(|&s| child(border_style(s, style))));
                return Ok(Some((effects, sort(&["divide-style"], 3))));
            }
            let Some(color) = class.color(value, modifier)? else {
                return Ok(None);
            };
            (
                ALL_SIDES
                    .iter()
                    .map(|&s| child(border_color(s, color.clone())))
                    .collect(),
                sort(&["divide-color"], 2),
            )
        }
        "rounded" | "rounded-t" | "rounded-r" | "rounded-b" | "rounded-l" | "rounded-s"
        | "rounded-e" | "rounded-tl" | "rounded-tr" | "rounded-br" | "rounded-bl"
        | "rounded-ss" | "rounded-se" | "rounded-es" | "rounded-ee" => {
            if neg || modifier.is_some() {
                return Ok(None);
            }
            let radius = match value {
                // Tailwind's bare `rounded` is 0.25rem unless the theme sets `--radius`.
                Value::None => match class.theme.get("--radius") {
                    Some(text) => class.parse(values::radius(text))?,
                    None => Radius::Length(Length::Px(4.0)),
                },
                Value::Named(n) if n == "none" => Radius::Length(Length::ZERO),
                Value::Named(n) if n == "full" => Radius::Full,
                Value::Named(n) => match class.theme.lookup("radius", n) {
                    Some(text) => class.parse(values::radius(text))?,
                    None => return Ok(None),
                },
                Value::Arbitrary(text) => class.parse(values::radius(text))?,
            };
            let corners: &[Corner] = match root {
                "rounded" => &[
                    (BorderTopLeftRadius, "border-radius"),
                    (BorderTopRightRadius, "border-radius"),
                    (BorderBottomRightRadius, "border-radius"),
                    (BorderBottomLeftRadius, "border-radius"),
                ],
                "rounded-t" => &[
                    (BorderTopLeftRadius, "border-top-left-radius"),
                    (BorderTopRightRadius, "border-top-right-radius"),
                ],
                "rounded-r" => &[
                    (BorderTopRightRadius, "border-top-right-radius"),
                    (BorderBottomRightRadius, "border-bottom-right-radius"),
                ],
                "rounded-b" => &[
                    (BorderBottomRightRadius, "border-bottom-right-radius"),
                    (BorderBottomLeftRadius, "border-bottom-left-radius"),
                ],
                "rounded-l" => &[
                    (BorderTopLeftRadius, "border-top-left-radius"),
                    (BorderBottomLeftRadius, "border-bottom-left-radius"),
                ],
                "rounded-s" => &[
                    (BorderTopLeftRadius, "border-start-start-radius"),
                    (BorderBottomLeftRadius, "border-end-start-radius"),
                ],
                "rounded-e" => &[
                    (BorderTopRightRadius, "border-start-end-radius"),
                    (BorderBottomRightRadius, "border-end-end-radius"),
                ],
                "rounded-tl" => &[(BorderTopLeftRadius, "border-top-left-radius")],
                "rounded-tr" => &[(BorderTopRightRadius, "border-top-right-radius")],
                "rounded-br" => &[(BorderBottomRightRadius, "border-bottom-right-radius")],
                "rounded-bl" => &[(BorderBottomLeftRadius, "border-bottom-left-radius")],
                "rounded-ss" => &[(BorderTopLeftRadius, "border-start-start-radius")],
                "rounded-se" => &[(BorderTopRightRadius, "border-start-end-radius")],
                "rounded-es" => &[(BorderBottomLeftRadius, "border-end-start-radius")],
                _ => &[(BorderBottomRightRadius, "border-end-end-radius")],
            };
            let props: Vec<&str> = corners.iter().map(|(_, p)| *p).collect();
            let count = u8::try_from(
                props
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    .max(1),
            )
            .unwrap_or(1);
            let count = if root == "rounded" { 1 } else { count };
            (
                corners.iter().map(|(f, _)| set(f(radius))).collect(),
                sort(&props, count),
            )
        }
        // ---- Flex and grid ----
        "flex" => {
            if neg || modifier.is_some() {
                return Ok(None);
            }
            let text = match value {
                Value::Named(n) if matches!(n.as_str(), "auto" | "none" | "initial") => n.clone(),
                Value::Named(n) if whole(n).is_some() => n.clone(),
                Value::Arbitrary(text) => text.clone(),
                _ => return Ok(None),
            };
            let declarations = class.parse(crate::properties::parse_declaration("flex", &text))?;
            (declarations.into_iter().map(set).collect(), props_1("flex"))
        }
        "grow" | "shrink" => {
            if neg || modifier.is_some() {
                return Ok(None);
            }
            let n = match value {
                Value::Named(n) => match whole(n) {
                    Some(n) => n as f32,
                    None => return Ok(None),
                },
                Value::Arbitrary(text) => match values::number(text) {
                    Some(n) if n >= 0.0 => n,
                    _ => {
                        return Err(
                            class.invalid(format!("\"{text}\" is not a number of 0 or more"))
                        );
                    }
                },
                Value::None => return Ok(None),
            };
            if root == "grow" {
                one(FlexGrow(n), &["flex-grow"], 1)?
            } else {
                one(FlexShrink(n), &["flex-shrink"], 1)?
            }
        }
        "grid-cols" | "grid-rows" => {
            if neg || modifier.is_some() {
                return Ok(None);
            }
            let tracks = match value {
                Value::Named(n) if n == "none" => Tracks::None,
                Value::Named(n) => match whole(n) {
                    Some(count) if count >= 1 => {
                        class.parse(values::tracks(&format!("repeat({count}, minmax(0, 1fr))")))?
                    }
                    _ => return Ok(None),
                },
                Value::Arbitrary(text) => class.parse(values::tracks(text))?,
                Value::None => return Ok(None),
            };
            if root == "grid-cols" {
                one(GridTemplateColumns(tracks), &["grid-template-columns"], 1)?
            } else {
                one(GridTemplateRows(tracks), &["grid-template-rows"], 1)?
            }
        }
        "col-span" | "row-span" => {
            if neg || modifier.is_some() {
                return Ok(None);
            }
            let span = match value {
                Value::Named(n) if n == "full" => GridSpan::Full,
                Value::Named(n) => match whole(n) {
                    Some(count) if count >= 1 => {
                        class.parse(values::grid_span(&format!("span {count} / span {count}")))?
                    }
                    _ => return Ok(None),
                },
                Value::Arbitrary(text) => {
                    class.parse(values::grid_span(&format!("span {text} / span {text}")))?
                }
                Value::None => return Ok(None),
            };
            if root == "col-span" {
                one(GridColumn(span), &["grid-column"], 1)?
            } else {
                one(GridRow(span), &["grid-row"], 1)?
            }
        }
        // ---- Text ----
        "font" => {
            if neg || modifier.is_some() {
                return Ok(None);
            }
            match value {
                Value::Named(n) => {
                    // `--font-weight-*` and `--font-*--…` are other
                    // namespaces, as in Tailwind: `font-weight-bold` is no
                    // family.
                    let family = (!n.starts_with("weight-") && !n.contains("--"))
                        .then(|| class.theme.lookup("font", n))
                        .flatten();
                    if let Some(family) = family {
                        one(
                            FontFamily(class.parse(values::font_family(family))?),
                            &["font-family"],
                            1,
                        )?
                    } else if let Some(weight) = class.theme.lookup("font-weight", n) {
                        one(
                            FontWeight(class.parse(values::font_weight(weight))?),
                            &["font-weight"],
                            2,
                        )?
                    } else {
                        return Ok(None);
                    }
                }
                Value::Arbitrary(text) => {
                    if values::number(text).is_some() {
                        one(
                            FontWeight(class.parse(values::font_weight(text))?),
                            &["font-weight"],
                            2,
                        )?
                    } else {
                        one(
                            FontFamily(class.parse(values::font_family(text))?),
                            &["font-family"],
                            1,
                        )?
                    }
                }
                Value::None => return Ok(None),
            }
        }
        "text" => {
            if neg {
                return Ok(None);
            }
            if let Value::Named(n) = value
                && let Some(size) = class.theme.lookup("text", n)
            {
                let size = class.parse(values::non_negative(size))?;
                let effect = match modifier {
                    Some(m) => set(LineHeight(line_height_modifier(class, m)?)),
                    None => {
                        let fallback = match class.theme.get(&format!("--text-{n}--line-height")) {
                            Some(text) => class.parse(values::line_height(text))?,
                            None => self::LineHeight::Normal,
                        };
                        (
                            Target::Element,
                            Effect::Deferred(Deferred::LineHeight(fallback)),
                        )
                    }
                };
                return Ok(Some((
                    vec![set(FontSize(size)), effect],
                    sort(&["font-size", "line-height"], 2),
                )));
            }
            if let Value::Arbitrary(text) = value
                && values::color(text).is_err()
            {
                let size = class.parse(values::non_negative(text))?;
                return Ok(Some(match modifier {
                    Some(m) => (
                        vec![
                            set(FontSize(size)),
                            set(LineHeight(line_height_modifier(class, m)?)),
                        ],
                        sort(&["font-size", "line-height"], 2),
                    ),
                    None => (vec![set(FontSize(size))], props_1("font-size")),
                }));
            }
            let Some(color) = class.color(value, modifier)? else {
                return Ok(None);
            };
            one(Color(color), &["color"], 1)?
        }
        "leading" => {
            if neg || modifier.is_some() {
                return Ok(None);
            }
            let line_height = match value {
                Value::Named(n) if n == "none" => self::LineHeight::Number(1.0),
                Value::Named(n) => match class.theme.lookup("leading", n) {
                    Some(text) => class.parse(values::line_height(text))?,
                    None => match class.spacing(n)? {
                        Some(length) => self::LineHeight::Length(length),
                        None => return Ok(None),
                    },
                },
                Value::Arbitrary(text) => class.parse(values::line_height(text))?,
                Value::None => return Ok(None),
            };
            (
                vec![
                    (Target::Element, Effect::Leading(line_height)),
                    set(LineHeight(line_height)),
                ],
                sort(&["line-height"], 2),
            )
        }
        "tracking" => {
            if modifier.is_some() {
                return Ok(None);
            }
            let spacing = match value {
                Value::Named(n) => match class.theme.lookup("tracking", n) {
                    Some(text) => class.parse(values::length(text))?,
                    None => return Ok(None),
                },
                Value::Arbitrary(text) => class.parse(values::length(text))?,
                Value::None => return Ok(None),
            };
            one(
                LetterSpacing(values::signed(spacing, neg)),
                &["letter-spacing"],
                2,
            )?
        }
        "align" => {
            // Keywords are static classes; this is `align-[…]`.
            let Value::Arbitrary(text) = value else {
                return Ok(None);
            };
            if neg || modifier.is_some() {
                return Ok(None);
            }
            one(
                VerticalAlign(class.parse(values::vertical_align(text))?),
                &["vertical-align"],
                1,
            )?
        }
        "line-clamp" => {
            if neg || modifier.is_some() {
                return Ok(None);
            }
            let lines = match value {
                Value::Named(n) if n == "none" => {
                    return Ok(Some((
                        vec![
                            set(Overflow(values::Overflow::Visible)),
                            set(Display(values::Display::Block)),
                            set(LineClamp(values::LineClamp::None)),
                        ],
                        sort(&["display", "overflow"], 4),
                    )));
                }
                Value::Named(n) => whole(n),
                Value::Arbitrary(text) => values::number(text)
                    .filter(|n| n.fract() == 0.0 && *n >= 1.0)
                    .map(|n| n as u32),
                Value::None => None,
            };
            let Some(lines) = lines.filter(|n| *n >= 1) else {
                return Ok(None);
            };
            (
                vec![
                    set(Overflow(values::Overflow::Hidden)),
                    set(LineClamp(values::LineClamp::Lines(lines))),
                ],
                sort(&["display", "overflow"], 4),
            )
        }
        // ---- Paint ----
        "bg" => {
            if neg {
                return Ok(None);
            }
            let Some(color) = class.color(value, modifier)? else {
                return Ok(None);
            };
            one(BackgroundColor(color), &["background-color"], 1)?
        }
        "bg-linear-to" => {
            if neg || modifier.is_some() {
                return Ok(None);
            }
            let (x, y) = match value.named() {
                Some("t") => (0, -1),
                Some("tr") => (1, -1),
                Some("r") => (1, 0),
                Some("br") => (1, 1),
                Some("b") => (0, 1),
                Some("bl") => (-1, 1),
                Some("l") => (-1, 0),
                Some("tl") => (-1, -1),
                _ => return Ok(None),
            };
            (
                vec![
                    (
                        Target::Element,
                        Effect::GradientDirection(GradientDirection::To { x, y }),
                    ),
                    (
                        Target::Element,
                        Effect::Deferred(Deferred::Gradient(GradientKind::Linear)),
                    ),
                ],
                sort(&["background-image", "--tw-gradient-position"], 3),
            )
        }
        // `bg-radial` is `radial-gradient(in oklab, …)`; `/srgb` or `/oklab`
        // picks the space; `bg-radial-[…]` holds the shape, size and centre.
        "bg-radial" => {
            if neg {
                return Ok(None);
            }
            let mut prelude = match value {
                Value::None => values::RadialPrelude {
                    shape: values::RadialShape::Ellipse,
                    size: values::RadialSize::Extent(values::RadialExtent::FarthestCorner),
                    center: values::GradientCenter::CENTER,
                    interpolation: Some(values::Interpolation::Oklab),
                },
                Value::Arbitrary(text) => class.parse(values::radial_prelude(text))?,
                Value::Named(_) => return Ok(None),
            };
            match (modifier, value) {
                (None, _) => {}
                (Some(Value::Named(m)), Value::None) if m == "srgb" || m == "oklab" => {
                    prelude.interpolation = Some(if m == "srgb" {
                        values::Interpolation::Srgb
                    } else {
                        values::Interpolation::Oklab
                    });
                }
                _ => return Ok(None),
            }
            (
                vec![
                    (Target::Element, Effect::RadialPrelude(prelude)),
                    (
                        Target::Element,
                        Effect::Deferred(Deferred::Gradient(GradientKind::Radial)),
                    ),
                ],
                sort(&["background-image", "--tw-gradient-position"], 2),
            )
        }
        "from" | "via" | "to" => {
            if neg {
                return Ok(None);
            }
            let stop = match root {
                "from" => Stop::From,
                "via" => Stop::Via,
                _ => Stop::To,
            };
            let name = format!("--tw-gradient-{root}");
            if let Value::Named(n) = value
                && modifier.is_none()
                && let Some(percent) = n.strip_suffix('%')
            {
                let Some(p) = values::number(percent).filter(|p| *p >= 0.0) else {
                    return Ok(None);
                };
                let prop = format!("{name}-position");
                return Ok(Some((
                    vec![(
                        Target::Element,
                        Effect::GradientPosition(stop, Length::Percent(p)),
                    )],
                    sort(&[&prop], 1),
                )));
            }
            let Some(color) = class.color(value, modifier)? else {
                return Ok(None);
            };
            // An opacity modifier makes a `color-mix()`, never sRGB-
            // interpolating.
            let srgb = modifier.is_none()
                && match value {
                    Value::Named(n) => match n.as_str() {
                        "current" | "inherit" | "transparent" => true,
                        n => class
                            .theme
                            .lookup("color", n)
                            .is_some_and(values::srgb_interpolating),
                    },
                    Value::Arbitrary(text) => values::srgb_interpolating(text),
                    Value::None => false,
                };
            let count = if stop == Stop::Via { 4 } else { 3 };
            (
                vec![(Target::Element, Effect::GradientColor(stop, color, srgb))],
                sort(&[&name], count),
            )
        }
        "fill" => {
            if neg {
                return Ok(None);
            }
            if matches!(value, Value::Named(n) if n == "none") && modifier.is_none() {
                return Ok(Some(one(Fill(values::Color::transparent()), &["fill"], 1)?));
            }
            let Some(color) = class.color(value, modifier)? else {
                return Ok(None);
            };
            one(Fill(color), &["fill"], 1)?
        }
        "stroke" => {
            if neg {
                return Ok(None);
            }
            if modifier.is_none() {
                let width = match value {
                    Value::Named(n) if n == "none" => {
                        return Ok(Some(one(
                            Stroke(values::Color::transparent()),
                            &["stroke"],
                            1,
                        )?));
                    }
                    Value::Named(n) => whole(n).map(|n| Length::Px(n as f32)),
                    Value::Arbitrary(text) if values::color(text).is_err() => {
                        Some(class.parse(values::stroke_width(text))?)
                    }
                    _ => None,
                };
                if let Some(width) = width {
                    return Ok(Some(one(StrokeWidth(width), &["stroke-width"], 1)?));
                }
            }
            let Some(color) = class.color(value, modifier)? else {
                return Ok(None);
            };
            one(Stroke(color), &["stroke"], 1)?
        }
        "decoration" => {
            if neg {
                return Ok(None);
            }
            if modifier.is_none() {
                let thickness = match value {
                    Value::Named(n) if n == "auto" => Some(values::DecorationThickness::Auto),
                    Value::Named(n) if n == "from-font" => {
                        Some(values::DecorationThickness::FromFont)
                    }
                    Value::Named(n) => whole(n)
                        .map(|px| values::DecorationThickness::Length(Length::Px(px as f32))),
                    Value::Arbitrary(text) => values::decoration_thickness(text).ok(),
                    Value::None => return Ok(None),
                };
                if let Some(thickness) = thickness {
                    return Ok(Some(one(
                        TextDecorationThickness(thickness),
                        &["text-decoration-thickness"],
                        1,
                    )?));
                }
                if let Value::Named(n) = value
                    && let Ok(style) = values::keyword(n, values::DECORATION_STYLE, "")
                {
                    return Ok(Some(one(
                        TextDecorationStyle(style),
                        &["text-decoration-style"],
                        1,
                    )?));
                }
            }
            let Some(color) = class.color(value, modifier)? else {
                return Ok(None);
            };
            one(TextDecorationColor(color), &["text-decoration-color"], 1)?
        }
        "z" => {
            if modifier.is_some() {
                return Ok(None);
            }
            let z = match value {
                Value::Named(n) if n == "auto" && !neg => values::ZIndex::Auto,
                Value::Named(n) => match whole(n).and_then(|n| i32::try_from(n).ok()) {
                    Some(n) => values::ZIndex::Index(if neg { -n } else { n }),
                    None => return Ok(None),
                },
                Value::Arbitrary(text) => match class.parse(values::z_index(text))? {
                    values::ZIndex::Index(n) if neg => values::ZIndex::Index(-n),
                    z => z,
                },
                Value::None => return Ok(None),
            };
            one(ZIndex(z), &["z-index"], 1)?
        }
        "opacity" => {
            if neg || modifier.is_some() {
                return Ok(None);
            }
            let opacity = match value {
                Value::Named(n) => match values::number(n) {
                    Some(n) if n >= 0.0 && (n * 4.0).fract() == 0.0 => (n / 100.0).clamp(0.0, 1.0),
                    _ => return Ok(None),
                },
                Value::Arbitrary(text) => class
                    .parse(values::number_or_percent(text))?
                    .clamp(0.0, 1.0),
                Value::None => return Ok(None),
            };
            one(Opacity(opacity), &["opacity"], 1)?
        }
        "rotate" => {
            if modifier.is_some() {
                return Ok(None);
            }
            let degrees = match value {
                Value::Named(n) => match whole(n) {
                    Some(n) => n as f32,
                    None => return Ok(None),
                },
                Value::Arbitrary(text) => class.parse(values::angle(text))?,
                Value::None => return Ok(None),
            };
            one(Rotate(if neg { -degrees } else { degrees }), &["rotate"], 1)?
        }
        "scale" | "scale-x" | "scale-y" => {
            if modifier.is_some() {
                return Ok(None);
            }
            let factor = match value {
                Value::Named(n) => match whole(n) {
                    Some(n) => n as f32 / 100.0,
                    None => return Ok(None),
                },
                Value::Arbitrary(text) if root == "scale" => {
                    let scale = class.parse(values::scale(text))?;
                    let scale = if neg {
                        values::Scale {
                            x: -scale.x,
                            y: -scale.y,
                        }
                    } else {
                        scale
                    };
                    return Ok(Some((vec![set(Scale(scale))], props_1("scale"))));
                }
                Value::Arbitrary(text) => class.parse(values::number_or_percent(text))?,
                Value::None => return Ok(None),
            };
            let factor = if neg { -factor } else { factor };
            let deferred = (Target::Element, Effect::Deferred(Deferred::Scale));
            match root {
                "scale" => (
                    vec![
                        (Target::Element, Effect::ScaleX(factor)),
                        (Target::Element, Effect::ScaleY(factor)),
                        deferred,
                    ],
                    sort(
                        &["scale", "--tw-scale-x", "--tw-scale-y", "--tw-scale-z"],
                        4,
                    ),
                ),
                "scale-x" => (
                    vec![(Target::Element, Effect::ScaleX(factor)), deferred],
                    sort(&["scale", "--tw-scale-x"], 2),
                ),
                _ => (
                    vec![(Target::Element, Effect::ScaleY(factor)), deferred],
                    sort(&["scale", "--tw-scale-y"], 2),
                ),
            }
        }
        "border-spacing" | "border-spacing-x" | "border-spacing-y" => {
            if neg || modifier.is_some() {
                return Ok(None);
            }
            let Some(length) = spacing_like(class, parts, false)? else {
                return Ok(None);
            };
            let length = class.parse(values::non_negative_length(length))?;
            let deferred = (Target::Element, Effect::Deferred(Deferred::BorderSpacing));
            let x = (Target::Element, Effect::BorderSpacingX(length));
            let y = (Target::Element, Effect::BorderSpacingY(length));
            match root {
                "border-spacing" => (
                    vec![x, y, deferred],
                    sort(
                        &[
                            "border-spacing",
                            "--tw-border-spacing-x",
                            "--tw-border-spacing-y",
                        ],
                        3,
                    ),
                ),
                "border-spacing-x" => (
                    vec![x, deferred],
                    sort(&["border-spacing", "--tw-border-spacing-x"], 2),
                ),
                _ => (
                    vec![y, deferred],
                    sort(&["border-spacing", "--tw-border-spacing-y"], 2),
                ),
            }
        }
        "translate-x" | "translate-y" => {
            let Some(length) = spacing_like(class, parts, true)? else {
                return Ok(None);
            };
            let deferred = (Target::Element, Effect::Deferred(Deferred::Translate));
            if root == "translate-x" {
                (
                    vec![(Target::Element, Effect::TranslateX(length)), deferred],
                    sort(&["translate", "--tw-translate-x"], 2),
                )
            } else {
                (
                    vec![(Target::Element, Effect::TranslateY(length)), deferred],
                    sort(&["translate", "--tw-translate-y"], 2),
                )
            }
        }
        _ => return Ok(None),
    }))
}

/// The line height a `/` modifier on a font size gives: a spacing multiple,
/// a `--leading-*` name, or an arbitrary value.
fn line_height_modifier(class: &Class<'_>, modifier: &Value) -> Result<LineHeight, Error> {
    match modifier {
        Value::Named(n) => {
            if let Some(text) = class.theme.lookup("leading", n) {
                return class.parse(values::line_height(text));
            }
            match class.spacing(n)? {
                Some(length) => Ok(LineHeight::Length(length)),
                None => Err(class.unsupported()),
            }
        }
        Value::Arbitrary(text) => class.parse(values::line_height(text)),
        Value::None => Err(class.unsupported()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effects(class: &str) -> Vec<(Target, Effect)> {
        parse(class, &Theme::new()).unwrap().effects
    }

    #[test]
    fn parts_split_root_value_and_modifier() {
        let p = parts("-mt-2").unwrap();
        assert!(p.negative);
        assert_eq!((p.root, p.value), ("mt", Value::Named("2".into())));
        let p = parts("w-1/2").unwrap();
        assert_eq!(p.modifier, Some(Value::Named("2".into())));
        let p = parts("grid-cols-[200px_1fr]").unwrap();
        assert_eq!(p.value, Value::Arbitrary("200px 1fr".into()));
        let p = parts("border").unwrap();
        assert_eq!(p.value, Value::None);
        assert!(parts("nope-4").is_none());
        assert!(parts("w-[]").is_none());
        assert!(parts("a/b/c").is_none());
        assert_eq!(arbitrary(r"a_b\_c"), "a b_c");
    }

    #[test]
    fn spacing_is_any_multiple_of_a_quarter() {
        assert_eq!(effects("p-13")[0], set(D::PaddingTop(Length::Px(52.0))));
        assert_eq!(effects("p-2.75")[0], set(D::PaddingTop(Length::Px(11.0))));
        assert!(parse("p-2.3", &Theme::new()).is_err());
        assert!(parse("p-1e1", &Theme::new()).is_err());
        assert!(parse("-p-4", &Theme::new()).is_err());
    }

    /// Classes Tailwind 4.3.5 does not generate, though their parts look
    /// like ones it does: the container scale is for widths only, `basis`
    /// takes no content keywords, and `--font-weight-*` is not a family.
    #[test]
    fn near_misses_tailwind_does_not_generate_are_refused() {
        let theme = Theme::new();
        for class in [
            "h-md",
            "min-h-md",
            "max-h-xl",
            "size-md",
            "h-3xs",
            "basis-fit",
            "basis-min",
            "basis-max",
            "basis-screen",
            "size-screen",
            "font-weight-bold",
            "inset-md",
        ] {
            assert!(parse(class, &theme).is_err(), "{class}");
        }
        for class in [
            "w-md",
            "min-w-3xs",
            "max-w-7xl",
            "basis-md",
            "h-screen",
            "w-screen",
            "size-full",
            "h-fit",
            "font-bold",
            "font-sans",
        ] {
            assert!(parse(class, &theme).is_ok(), "{class}");
        }
    }

    #[test]
    fn errors_name_the_class() {
        let theme = Theme::new();
        let e = parse("float-left", &theme).unwrap_err();
        assert_eq!(e.message(), "class \"float-left\"");
        assert_eq!(e.subject(), Some("float-left"));
        assert!(e.hint().is_some_and(|h| h.contains("`flex`")), "{e}");
        assert!(
            e.to_string()
                .starts_with("ERR_TYPESET_UNSUPPORTED: class \"float-left\". Hint: ")
        );
        let e = parse("hover:p-2", &theme).unwrap_err();
        assert!(e.message().starts_with("variant \"hover:\""), "{e}");
        assert!(
            e.hint().is_some_and(|h| h.contains("not interactive")),
            "{e}"
        );
        // A variant's hint wins over the utility's.
        let e = parse("dark:shadow-md", &theme).unwrap_err();
        assert!(e.hint().is_some_and(|h| h.contains("colour scheme")), "{e}");
        let e = parse("md:shadow-md", &theme).unwrap_err();
        assert!(e.hint().is_some_and(|h| h.contains("Shadows")), "{e}");
        let e = parse("p-4!", &theme).unwrap_err();
        assert!(e.message().contains("important"), "{e}");
        assert!(e.hint().is_some_and(|h| h.contains("`!`")), "{e}");
        // A class no gap covers has no hint.
        assert_eq!(parse("bg-brand", &theme).unwrap_err().hint(), None);
        let e = parse("w-[foo]", &theme).unwrap_err();
        assert_eq!(e.code(), otf_typeset_tree::ErrorCode::Unsupported);
        assert!(e.message().starts_with("class \"w-[foo]\": "), "{e}");
        let e = parse("bg-brand", &theme).unwrap_err();
        assert_eq!(e.code(), otf_typeset_tree::ErrorCode::Unsupported);
    }

    #[test]
    fn theme_overrides_apply() {
        let mut theme = Theme::new();
        theme.set("--color-brand", "#0f766e").unwrap();
        theme.set("--spacing", "5px").unwrap();
        assert!(parse("bg-brand", &theme).is_ok());
        assert_eq!(
            parse("p-2", &theme).unwrap().effects[0],
            set(D::PaddingTop(Length::Px(10.0)))
        );
        theme.remove("--spacing");
        let e = parse("p-2", &theme).unwrap_err();
        assert!(e.message().contains("--spacing"), "{e}");
    }

    #[test]
    fn natural_order() {
        assert_eq!(natural("p-2", "p-10"), Ordering::Less);
        assert_eq!(natural("p-10", "p-2"), Ordering::Greater);
        assert_eq!(natural("a", "ab"), Ordering::Less);
        assert_eq!(natural("p-02", "p-2"), Ordering::Less);
        assert_eq!(natural("x", "x"), Ordering::Equal);
    }
}
