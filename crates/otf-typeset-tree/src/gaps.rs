//! Known gaps: what Typeset refuses, and what to write instead.
//!
//! Each crate keeps the gaps its own errors come from: this one the tags and
//! attributes of the input tree, `otf-typeset-style` the classes, variants
//! and `style` properties. Errors carry the matching hint, and
//! `docs/SUPPORTED.md` lists every gap.

/// What a [`Gap`] is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum GapKind {
    /// A tag of the input tree.
    Tag,
    /// An attribute of an element in the input tree.
    Attribute,
    /// A Tailwind class (without variants).
    Class,
    /// A Tailwind variant, such as `hover:`.
    Variant,
    /// A `style` property, by its CSS name (`box-shadow`, not `boxShadow`).
    Property,
    /// Something styles accept but layout or drawing refuses, so only
    /// rendering finds it: `align-top` on an inline box, say.
    Layout,
}

impl GapKind {
    /// The kind as a word, for documents and JSON.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tag => "tag",
            Self::Attribute => "attribute",
            Self::Class => "class",
            Self::Variant => "variant",
            Self::Property => "property",
            Self::Layout => "layout",
        }
    }
}

/// Something Typeset does not do, and a hint: a supported alternative where
/// there is one, or that there is none yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap {
    /// What it is about.
    pub kind: GapKind,
    /// The names it covers, as patterns where `*` stands for any text:
    /// `float-*` covers `float-left` and `float-right`.
    pub patterns: &'static [&'static str],
    /// What to do instead.
    pub hint: &'static str,
}

impl Gap {
    /// Whether `name` is one of this gap's.
    pub fn covers(&self, name: &str) -> bool {
        self.patterns.iter().any(|p| glob(p, name))
    }
}

/// The hint of the first gap of `kind` in `gaps` that covers `name`.
pub fn hint(gaps: &[Gap], kind: GapKind, name: &str) -> Option<&'static str> {
    gaps.iter()
        .find(|g| g.kind == kind && g.covers(name))
        .map(|g| g.hint)
}

/// Whether `text` matches `pattern`, where `*` matches any run of
/// characters (none included) and everything else matches itself.
pub fn glob(pattern: &str, text: &str) -> bool {
    let (p, t) = (pattern.as_bytes(), text.as_bytes());
    // Classic two-pointer match with one backtrack point.
    let (mut i, mut j) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while j < t.len() {
        match p.get(i) {
            Some(b'*') => {
                star = Some((i, j));
                i += 1;
            }
            Some(&c) if t.get(j) == Some(&c) => {
                i += 1;
                j += 1;
            }
            _ => match star {
                Some((si, sj)) => {
                    i = si + 1;
                    j = sj + 1;
                    star = Some((si, sj + 1));
                }
                None => return false,
            },
        }
    }
    p.get(i..)
        .is_some_and(|rest| rest.iter().all(|&c| c == b'*'))
}

/// The tags and attributes the input tree refuses.
pub const GAPS: &[Gap] = &[
    Gap {
        kind: GapKind::Tag,
        patterns: &[
            "form", "input", "button", "label", "select", "option", "textarea", "fieldset",
            "legend", "output", "progress", "meter", "datalist",
        ],
        hint: "Pages are not interactive: draw a field as a `div` with a border (`rounded border \
               px-3 py-2`) and its label as text.",
    },
    Gap {
        kind: GapKind::Tag,
        patterns: &["caption"],
        hint: "Table captions are not supported yet: put the caption in a block above the table.",
    },
    Gap {
        kind: GapKind::Tag,
        patterns: &["col", "colgroup"],
        hint: "Table columns are not supported yet: size the cells of the first row (`w-*`), \
               with `table-fixed` to keep those widths.",
    },
    Gap {
        kind: GapKind::Tag,
        patterns: &["dl", "dt", "dd"],
        hint: "Use `div`s: a `grid grid-cols-[auto_1fr] gap-x-4` holds terms and descriptions.",
    },
    Gap {
        kind: GapKind::Tag,
        patterns: &[
            "abbr", "cite", "q", "kbd", "samp", "var", "dfn", "time", "data", "bdi", "bdo", "wbr",
            "ins", "del", "label",
        ],
        hint: "Use `span` with classes: `font-mono` for code-like text, `italic`, `underline`, \
               `line-through`.",
    },
    Gap {
        kind: GapKind::Tag,
        patterns: &[
            "canvas", "video", "audio", "iframe", "object", "embed", "picture", "source",
        ],
        hint: "Use `img` with the picture's bytes or key: pages hold still images only.",
    },
    Gap {
        kind: GapKind::Tag,
        patterns: &[
            "details", "summary", "dialog", "menu", "template", "slot", "script", "style", "link",
            "meta", "head", "body", "html",
        ],
        hint: "Send only the content to draw: a tree of `div`, `p`, `span` and the other \
               supported tags. Styles go in `className` or `style`.",
    },
    Gap {
        kind: GapKind::Attribute,
        patterns: &["class"],
        hint: "Use `className`.",
    },
    Gap {
        kind: GapKind::Attribute,
        patterns: &["rowSpan", "rowspan"],
        hint: "Row spans are not supported yet: split the cell, or use a grid.",
    },
    Gap {
        kind: GapKind::Attribute,
        patterns: &[
            "onClick", "on*", "tabIndex", "tabindex", "role", "aria-*", "data-*", "key", "ref",
            "title", "alt", "target", "rel",
        ],
        hint: "Remove it: pages are not interactive, and only `className`, `style`, `id`, \
               `dir`, `lang`, `children` and the element's own attributes (`href`, `src`, \
               `colSpan`) are read.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs_match_any_run() {
        assert!(glob("float-*", "float-left"));
        assert!(glob("float-*", "float-"));
        assert!(!glob("float-*", "float"));
        assert!(glob("*-dvh", "min-h-dvh"));
        assert!(glob("bg-[url(*", "bg-[url(x.png)]"));
        assert!(glob("*[*ch]", "max-w-[40ch]"));
        assert!(!glob("*[*ch]", "max-w-[40px]"));
        assert!(glob("a*b*c", "aXXbYYc"));
        assert!(!glob("a*b*c", "aXXbYY"));
        assert!(glob("*", ""));
        assert!(glob("form", "form") && !glob("form", "forms"));
    }

    #[test]
    fn tags_and_attributes_have_hints() {
        assert!(hint(GAPS, GapKind::Tag, "form").is_some());
        assert!(hint(GAPS, GapKind::Tag, "caption").is_some());
        assert_eq!(hint(GAPS, GapKind::Tag, "div"), None);
        assert_eq!(
            hint(GAPS, GapKind::Attribute, "class"),
            Some("Use `className`.")
        );
        assert!(hint(GAPS, GapKind::Attribute, "onClick").is_some());
        assert_eq!(hint(GAPS, GapKind::Class, "form"), None);
    }
}
