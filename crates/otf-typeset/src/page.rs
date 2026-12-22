//! Page sizes: the CSS Paged Media 3 keywords, and sizes in any unit.

/// A unit a [`PageSize`] can be given in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    /// CSS px, 1/96 inch: Typeset's own unit.
    Px,
    /// Points, 1/72 inch: PDF's unit.
    Pt,
    /// Millimetres.
    Mm,
    /// Inches.
    In,
}

impl Unit {
    /// How many CSS px one of this unit is.
    pub fn px(self) -> f64 {
        match self {
            Unit::Px => 1.0,
            Unit::Pt => 96.0 / 72.0,
            Unit::Mm => 96.0 / 25.4,
            Unit::In => 96.0,
        }
    }
}

/// A page size: one of the `<page-size>` keywords of CSS Paged Media 3
/// §7.1, upright as the spec gives them, or any width and height.
///
/// [`PageOptions::landscape`](crate::PageOptions::landscape) and
/// [`portrait`](crate::PageOptions::portrait) turn a page either way, as
/// CSS's `size: A4 landscape` does. A `(width, height)` pair is a size in
/// CSS px.
///
/// ```
/// use otf_typeset::{PageSize, Unit};
///
/// assert_eq!(PageSize::A4.points(), (595.2756, 841.8898));
/// assert_eq!(PageSize::custom(4.0, 6.0, Unit::In).px(), (384.0, 576.0));
/// assert_eq!(PageSize::from((1200.0, 630.0)).px(), (1200.0, 630.0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PageSize {
    /// ISO A5: 148 × 210 mm.
    A5,
    /// ISO A4: 210 × 297 mm.
    A4,
    /// ISO A3: 297 × 420 mm.
    A3,
    /// ISO B5: 176 × 250 mm.
    B5,
    /// ISO B4: 250 × 353 mm.
    B4,
    /// JIS B5: 182 × 257 mm.
    JisB5,
    /// JIS B4: 257 × 364 mm.
    JisB4,
    /// North American letter: 8.5 × 11 inches.
    Letter,
    /// North American legal: 8.5 × 14 inches.
    Legal,
    /// North American ledger: 11 × 17 inches.
    Ledger,
    /// `width` × `height` in `unit`. Rendering refuses a side that is zero,
    /// negative or not finite.
    Custom {
        /// The width.
        width: f32,
        /// The height.
        height: f32,
        /// What both are measured in.
        unit: Unit,
    },
}

impl PageSize {
    /// Every keyword size, in the order CSS Paged Media 3 lists them.
    pub const KEYWORDS: [PageSize; 10] = [
        PageSize::A5,
        PageSize::A4,
        PageSize::A3,
        PageSize::B5,
        PageSize::B4,
        PageSize::JisB5,
        PageSize::JisB4,
        PageSize::Letter,
        PageSize::Legal,
        PageSize::Ledger,
    ];

    /// `width` × `height` in `unit`.
    pub const fn custom(width: f32, height: f32, unit: Unit) -> Self {
        PageSize::Custom {
            width,
            height,
            unit,
        }
    }

    /// The CSS keyword, such as `"A4"`, `"JIS-B5"` or `"letter"`; `None` for
    /// a custom size.
    pub fn keyword(self) -> Option<&'static str> {
        Some(match self {
            PageSize::A5 => "A5",
            PageSize::A4 => "A4",
            PageSize::A3 => "A3",
            PageSize::B5 => "B5",
            PageSize::B4 => "B4",
            PageSize::JisB5 => "JIS-B5",
            PageSize::JisB4 => "JIS-B4",
            PageSize::Letter => "letter",
            PageSize::Legal => "legal",
            PageSize::Ledger => "ledger",
            PageSize::Custom { .. } => return None,
        })
    }

    /// The width, height and unit the size is defined in.
    pub fn dimensions(self) -> (f32, f32, Unit) {
        match self {
            PageSize::A5 => (148.0, 210.0, Unit::Mm),
            PageSize::A4 => (210.0, 297.0, Unit::Mm),
            PageSize::A3 => (297.0, 420.0, Unit::Mm),
            PageSize::B5 => (176.0, 250.0, Unit::Mm),
            PageSize::B4 => (250.0, 353.0, Unit::Mm),
            PageSize::JisB5 => (182.0, 257.0, Unit::Mm),
            PageSize::JisB4 => (257.0, 364.0, Unit::Mm),
            PageSize::Letter => (8.5, 11.0, Unit::In),
            PageSize::Legal => (8.5, 14.0, Unit::In),
            PageSize::Ledger => (11.0, 17.0, Unit::In),
            PageSize::Custom {
                width,
                height,
                unit,
            } => (width, height, unit),
        }
    }

    /// The width and height in `unit`.
    pub fn to(self, unit: Unit) -> (f32, f32) {
        let (w, h, from) = self.dimensions();
        let k = from.px() / unit.px();
        ((f64::from(w) * k) as f32, (f64::from(h) * k) as f32)
    }

    /// The width and height in CSS px.
    pub fn px(self) -> (f32, f32) {
        self.to(Unit::Px)
    }

    /// The width and height in PDF points.
    pub fn points(self) -> (f32, f32) {
        self.to(Unit::Pt)
    }
}

impl From<(f32, f32)> for PageSize {
    /// A width and height in CSS px.
    fn from((width, height): (f32, f32)) -> Self {
        PageSize::custom(width, height, Unit::Px)
    }
}

/// `(width, height)` turned so its longer side is horizontal (`wide`) or
/// vertical: a no-op when it already is, so turning twice is turning once.
pub(crate) fn turned(width: f32, height: f32, wide: bool) -> (f32, f32) {
    if (wide && height > width) || (!wide && width > height) {
        (height, width)
    } else {
        (width, height)
    }
}

/// `ERR_TYPESET_INVALID` unless both sides are finite and positive.
pub(crate) fn check(width: f32, height: f32) -> Result<(), otf_typeset_tree::Error> {
    if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
        Ok(())
    } else {
        Err(otf_typeset_tree::Error::invalid(format!(
            "page size {width} × {height} (each side must be finite and above zero)"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_convert_through_px() {
        assert_eq!(PageSize::custom(72.0, 144.0, Unit::Pt).px(), (96.0, 192.0));
        assert_eq!(
            PageSize::custom(25.4, 50.8, Unit::Mm).to(Unit::In),
            (1.0, 2.0)
        );
        assert_eq!(PageSize::Letter.points(), (612.0, 792.0));
        assert_eq!(PageSize::A4.keyword(), Some("A4"));
        assert_eq!(PageSize::from((3.0, 4.0)).keyword(), None);
    }

    #[test]
    fn turning_is_idempotent() {
        assert_eq!(turned(3.0, 4.0, true), (4.0, 3.0));
        assert_eq!(turned(4.0, 3.0, true), (4.0, 3.0));
        assert_eq!(turned(4.0, 3.0, false), (3.0, 4.0));
        assert_eq!(turned(5.0, 5.0, true), (5.0, 5.0));
    }

    #[test]
    fn only_finite_positive_sizes_pass() {
        assert!(check(1.0, 1.0).is_ok());
        for (w, h) in [
            (0.0, 1.0),
            (1.0, -1.0),
            (f32::NAN, 1.0),
            (1.0, f32::INFINITY),
        ] {
            assert!(check(w, h).is_err(), "{w} × {h}");
        }
    }
}
