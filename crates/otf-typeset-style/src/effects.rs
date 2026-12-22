//! What a declaration does to an element, beyond setting a property: the
//! `--tw-*` values Tailwind's utilities talk through, and the declarations
//! that read them once every class has applied. The cascade applies these
//! in every build; only the `tailwind` feature's class parser makes them.

#![cfg_attr(not(feature = "tailwind"), allow(dead_code))]

use crate::properties::Declaration as D;
use crate::values::{self, *};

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
