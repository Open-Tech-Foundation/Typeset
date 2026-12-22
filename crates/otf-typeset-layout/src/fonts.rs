//! Fonts: the caller's faces, matched the way CSS matches `font-family`,
//! `font-weight` and `font-style`.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use otf_fonts::{
    Collection, FaceId, Family, Font, Generic, Query, Shaper, Style as FontStyle, Variations,
};
use otf_typeset_style::{ComputedStyle, FontWeight};
use otf_typeset_tree::Error;

/// The fonts text is set in: font files the caller adds, matched as CSS
/// matches `font-family`, `font-weight` and `font-style`, with fallback to
/// any added face that covers a character none of the listed families do.
///
/// Typeset never reads fonts from the system: every face comes from
/// [`Fonts::add`], or, with the `bundled-fonts` feature, from the fonts
/// compiled in: Noto Sans and its symbol subsets (SIL Open Font License
/// 1.1). Those are fallbacks only, after every added font, so an added
/// font always wins: they set text when no font was added, and characters
/// no added font covers. A `font-family` that names "Noto Sans" does not
/// pick them over an added font. [`Fonts::set_bundled`] turns them off.
///
/// ```no_run
/// use otf_typeset_layout::Fonts;
///
/// let mut fonts = Fonts::new();
/// fonts.add(std::fs::read("Inter.ttf")?)?;
/// fonts.set_generic("sans-serif", &["Inter"]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct Fonts {
    /// The caller's fonts, in the order added.
    collection: Collection,
    /// Whether the bundled fonts follow them.
    bundled: bool,
    /// The caller's fonts and then the bundled ones, built when first asked
    /// for after a change.
    #[cfg_attr(not(feature = "bundled-fonts"), allow(dead_code))]
    with_bundled: OnceLock<Collection>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            collection: Collection::new(),
            bundled: cfg!(feature = "bundled-fonts"),
            with_bundled: OnceLock::new(),
        }
    }
}

impl Fonts {
    /// No fonts added. With the `bundled-fonts` feature, the bundled fonts
    /// are on.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the bundled fonts follow the added ones. Without the
    /// `bundled-fonts` feature there are none, and this does nothing.
    pub fn set_bundled(&mut self, on: bool) {
        self.bundled = on && cfg!(feature = "bundled-fonts");
    }

    /// Whether the bundled fonts are in use.
    pub fn bundled(&self) -> bool {
        self.bundled
    }

    /// Every face text can be set in: the added ones first.
    pub(crate) fn collection(&self) -> &Collection {
        #[cfg(feature = "bundled-fonts")]
        if self.bundled {
            return self.with_bundled.get_or_init(|| {
                let mut all = self.collection.clone();
                add_bundled(&mut all);
                all
            });
        }
        &self.collection
    }

    /// Adds every face of a font file (TrueType, OpenType or a collection),
    /// giving how many faces it held.
    ///
    /// # Errors
    ///
    /// `ERR_TYPESET_INVALID` if the bytes are not a font.
    pub fn add(&mut self, data: impl Into<Arc<[u8]>>) -> Result<usize, Error> {
        let faces = self
            .collection
            .add_data(data.into())
            .map(|faces| faces.len())
            .map_err(|e| Error::invalid(format!("font: {e}")))?;
        self.with_bundled = OnceLock::new();
        Ok(faces)
    }

    /// Says which families a generic family means: `"sans-serif"`, `"serif"`,
    /// `"monospace"`, `"cursive"`, `"fantasy"`, `"system-ui"`, `"emoji"` or
    /// `"math"`. Unknown names are ignored.
    pub fn set_generic(&mut self, generic: &str, families: &[&str]) {
        if let Some(generic) = generic_of(generic) {
            self.collection.set_generic(generic, families);
            self.with_bundled = OnceLock::new();
        }
    }

    /// The number of faces added (the bundled ones are not counted).
    pub fn len(&self) -> usize {
        self.collection.len()
    }

    /// Whether no face was added.
    pub fn is_empty(&self) -> bool {
        self.collection.is_empty()
    }

    /// The face behind a [`Face`], for painting.
    pub fn font(&self, face: FaceId) -> Option<Font> {
        self.collection().font(face)
    }
}

/// Adds the bundled fonts after everything `collection` holds, each under a
/// family name no stylesheet can write, so they are matched only as
/// fallbacks.
#[cfg(feature = "bundled-fonts")]
fn add_bundled(collection: &mut Collection) {
    for bundled in otf_fonts_bundled::FONTS {
        // The fonts are fixed and tested to load; one that did not would
        // only be a fallback the less.
        let Ok(font) = Font::from_bytes(Arc::from(bundled.data), 0) else {
            continue;
        };
        let info = font.info();
        let descriptors = otf_fonts::Descriptors::new(info.weight, info.stretch, info.style);
        collection.add_as(
            font,
            &format!("\u{0}bundled {}", bundled.family),
            descriptors,
        );
    }
}

fn generic_of(name: &str) -> Option<Generic> {
    Some(match name.to_ascii_lowercase().as_str() {
        "serif" | "ui-serif" => Generic::Serif,
        "sans-serif" | "ui-sans-serif" => Generic::SansSerif,
        "monospace" | "ui-monospace" => Generic::Monospace,
        "cursive" => Generic::Cursive,
        "fantasy" => Generic::Fantasy,
        "system-ui" => Generic::SystemUi,
        "emoji" => Generic::Emoji,
        "math" => Generic::Math,
        _ => return None,
    })
}

/// One face of a [`Stack`], as matched.
#[derive(Clone, Debug)]
pub struct Face {
    /// The face in the caller's [`Fonts`].
    pub id: FaceId,
    /// The font.
    pub font: Font,
    /// The variation settings that give the weight and style asked for.
    pub variations: Variations,
    /// The weight asked for is bold but the face is not: draw it emboldened,
    /// as browsers do.
    pub synthetic_bold: bool,
    /// Italic was asked for but the face is upright: draw it slanted.
    pub synthetic_italic: bool,
}

/// The fonts of one style, best first: the families it names, then
/// fallbacks for characters they do not cover.
#[derive(Debug)]
pub struct Stack {
    /// The faces, in order.
    pub faces: Vec<Face>,
    /// A shaper for each face, for layout.
    pub(crate) shapers: Vec<Shaper>,
}

/// What a style asks of its fonts.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct StyleKey {
    families: Vec<String>,
    weight: u16,
    italic: bool,
}

/// A face and its variation settings, as bits.
type FaceKey = (FaceId, Vec<(u32, u32)>);

/// A face as a stack holds it: with its variations and whether it is drawn
/// emboldened and slanted.
type StackKey = Vec<(FaceKey, bool, bool)>;

/// Shapers and stacks built during one layout. Stacks are shared: one per
/// distinct set of faces drawn the same way, so equal styles shape together
/// (Fonts D36).
pub(crate) struct FontCache<'f> {
    fonts: &'f Fonts,
    shapers: HashMap<(FaceId, Vec<(u32, u32)>), Shaper>,
    stacks: HashMap<StackKey, Rc<Stack>>,
}

fn variation_key(variations: &Variations) -> Vec<(u32, u32)> {
    variations
        .settings()
        .iter()
        .map(|(tag, value)| (u32::from_be_bytes(tag.to_bytes()), value.to_bits()))
        .collect()
}

impl<'f> FontCache<'f> {
    pub(crate) fn new(fonts: &'f Fonts) -> Self {
        Self {
            fonts,
            shapers: HashMap::new(),
            stacks: HashMap::new(),
        }
    }

    /// Whether there is no face at all to set text in.
    pub(crate) fn is_empty(&self) -> bool {
        self.fonts.collection().faces().next().is_none()
    }

    /// The stack for `style`'s fonts, covering `text` where any face can.
    pub(crate) fn stack(&mut self, style: &ComputedStyle, text: &str) -> Result<Rc<Stack>, Error> {
        let key = style_key(style);
        let mut query = Query::default();
        // A NUL starts only the bundled fonts' private names: a stylesheet
        // cannot pick them.
        for family in key.families.iter().filter(|f| !f.contains('\0')) {
            query.families.push(match generic_of(family) {
                Some(generic) => Family::Generic(generic),
                None => Family::Named(family.clone()),
            });
        }
        query = query.weight(f32::from(key.weight));
        if key.italic {
            query = query.style(FontStyle::Italic);
        }
        let fonts = self.fonts.collection();
        let mut matches = fonts.stack(&query, text);
        if matches.is_empty() {
            // Nothing named and nothing needed for the text (it may be empty
            // or only spaces): any face will do, as a browser's default.
            if let Some(m) = fonts.match_font(&Query::default().weight(query.weight)) {
                matches.push(m);
            } else if let Some((id, _)) = fonts.faces().next()
                && let Some(font) = fonts.font(id)
            {
                matches.push(otf_fonts::Match {
                    face: id,
                    font,
                    variations: Variations::new(),
                });
            }
        }
        if matches.is_empty() {
            return Err(Error::invalid(
                "no fonts: text needs at least one font in the render options (or the \
                 bundled-fonts feature)",
            ));
        }
        // Synthesis depends on the style as well as the face: an upright
        // face is slanted for `italic` and not otherwise.
        let synthesis: Vec<(bool, bool)> = matches
            .iter()
            .map(|m| {
                let info = m.font.info();
                let has_axis = |tag: &[u8; 4]| info.axes.iter().any(|a| a.tag.to_bytes() == *tag);
                (
                    key.weight >= 600 && info.weight <= 500.0 && !has_axis(b"wght"),
                    key.italic
                        && matches!(info.style, FontStyle::Normal)
                        && !has_axis(b"slnt")
                        && !has_axis(b"ital"),
                )
            })
            .collect();
        let ids: Vec<FaceKey> = matches
            .iter()
            .map(|m| (m.face, variation_key(&m.variations)))
            .collect();
        let stack_key: StackKey = ids
            .iter()
            .zip(&synthesis)
            .map(|(id, (bold, italic))| (id.clone(), *bold, *italic))
            .collect();
        if let Some(stack) = self.stacks.get(&stack_key) {
            return Ok(stack.clone());
        }
        let mut faces = Vec::with_capacity(matches.len());
        let mut shapers = Vec::with_capacity(matches.len());
        for ((m, id), (synthetic_bold, synthetic_italic)) in
            matches.into_iter().zip(&ids).zip(synthesis)
        {
            let shaper = match self.shapers.get(id) {
                Some(shaper) => shaper.clone(),
                None => {
                    let shaper = Shaper::new(&m.font, &m.variations)
                        .map_err(|e| Error::invalid(format!("font: {e}")))?;
                    self.shapers.insert(id.clone(), shaper.clone());
                    shaper
                }
            };
            faces.push(Face {
                id: m.face,
                synthetic_bold,
                synthetic_italic,
                font: m.font,
                variations: m.variations,
            });
            shapers.push(shaper);
        }
        let stack = Rc::new(Stack { faces, shapers });
        self.stacks.insert(stack_key, stack.clone());
        Ok(stack)
    }
}

fn style_key(style: &ComputedStyle) -> StyleKey {
    StyleKey {
        families: style.font_family.clone(),
        weight: match style.font_weight {
            FontWeight::Weight(w) => w,
            _ => 400,
        },
        italic: !matches!(style.font_style, otf_typeset_style::FontStyle::Normal),
    }
}
