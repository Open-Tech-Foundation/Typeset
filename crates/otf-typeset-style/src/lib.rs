//! Typeset styling: base styles, CSS `style` objects and computed styles,
//! with Tailwind v4's classes and theme as an optional layer.
//!
//! [`compute`] gives each node of an [`otf_typeset_tree::Tree`] its
//! [`ComputedStyle`]: its tag's defaults in the [`Base`] stylesheet, then
//! its Tailwind classes, then its `style` object, against a [`Theme`] and
//! the page size ([`Media`]).
//!
//! ```
//! use otf_typeset_style::{Base, Length, Media, Theme, compute};
//! use otf_typeset_tree::Tree;
//!
//! fn main() -> Result<(), otf_typeset_tree::Error> {
//!     let tree = Tree::from_json(br#"{"type": "h1", "style": {"padding": 32}}"#)?;
//!     let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(794.0, 1123.0))?;
//!     let h1 = styles.get(0).unwrap();
//!     assert_eq!(h1.padding_top, Length::Px(32.0));
//!     assert_eq!(h1.font_size, Length::Px(32.0)); // 2em, as in a browser
//!     Ok(())
//! }
//! ```
//!
//! The `tailwind` feature (on by default) adds `className`: Tailwind
//! 4.3.5's classes, checked against a fixture of the CSS Tailwind generates,
//! and its default theme. Without it a `className` is an error. Anything
//! unsupported is an error, never dropped (docs/PLAN.md D4).
#![forbid(unsafe_code)]

mod base;
mod cascade;
mod effects;
#[cfg(test)]
#[cfg(feature = "tailwind")]
mod fixture;
pub mod gaps;
pub mod reference;
#[cfg(feature = "tailwind")]
#[rustfmt::skip]
mod generated;
mod properties;
mod theme;
#[cfg(feature = "tailwind")]
mod utilities;
mod values;

pub use base::Base;
pub use cascade::{ColorScheme, Media, Styles, check, compute, compute_checked};
pub use properties::{ComputedStyle, Declaration, Property};
pub use theme::Theme;
pub use values::*;

#[cfg(feature = "tailwind")]
/// The Tailwind release Typeset's class table follows.
pub const TAILWIND_VERSION: &str = generated::TAILWIND_VERSION;

// The README examples run as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
