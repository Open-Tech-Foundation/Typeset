//! Typeset styling: the Tailwind v4 class parser and table, the theme, and
//! computed styles.
//!
//! [`compute`] gives each node of an [`otf_typeset_tree::Tree`] its
//! [`ComputedStyle`], from its Tailwind classes and `style` object, against a
//! [`Theme`] and the page size ([`Media`]).
//!
//! ```
//! use otf_typeset_style::{compute, Media, Theme};
//! use otf_typeset_tree::Tree;
//!
//! fn main() -> Result<(), otf_typeset_tree::Error> {
//!     let tree = Tree::from_json(br#"{"type": "div", "className": "p-4 md:p-8 text-sm"}"#)?;
//!     // An A4 page is 794 px wide, so `md:` (768 px) applies.
//!     let styles = compute(&tree, &Theme::new(), Media::new(794.0, 1123.0))?;
//!     assert_eq!(styles.get(0).unwrap().padding_top, otf_typeset_style::Length::Px(32.0));
//!     Ok(())
//! }
//! ```
//!
//! Classes follow Tailwind [`TAILWIND_VERSION`], checked against a fixture
//! of the CSS Tailwind generates. Anything unsupported is an error, never
//! dropped (docs/PLAN.md D4).
#![forbid(unsafe_code)]

mod cascade;
#[cfg(test)]
mod fixture;
pub mod gaps;
pub mod reference;
#[rustfmt::skip]
mod generated;
mod properties;
mod theme;
mod utilities;
mod values;

pub use cascade::{Media, Styles, check, compute, compute_checked};
pub use properties::{ComputedStyle, Declaration, Property};
pub use theme::Theme;
pub use values::*;

/// The Tailwind release Typeset's class table follows.
pub const TAILWIND_VERSION: &str = generated::TAILWIND_VERSION;

// The README examples run as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
