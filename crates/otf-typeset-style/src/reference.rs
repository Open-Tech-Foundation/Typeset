//! What the style crate supports, as data: the classes by group, the
//! variants, the `style` properties and the gaps. Built by asking the class
//! parser itself, so it says what Typeset does, not what a list claims.
//! `otf-typeset` turns it into `docs/SUPPORTED.md` and `docs/supported.json`.

use otf_typeset_tree::gaps::Gap;

use crate::properties::Property;
#[cfg(feature = "tailwind")]
use crate::{Theme, utilities};

#[cfg(feature = "tailwind")]
/// The Tailwind release classes are checked against.
pub const TAILWIND_VERSION: &str = crate::generated::TAILWIND_VERSION;

#[cfg(feature = "tailwind")]
/// The variants Typeset has, as written before the `:`.
pub fn variants() -> &'static [&'static str] {
    &utilities::VARIANTS
}

#[cfg(feature = "tailwind")]
/// Checks one class, variants included, as an element's `className`
/// would: `Ok` if Typeset applies it, else the error rendering gives, with
/// its hint.
///
/// ```
/// use otf_typeset_style::{Theme, reference::check_class};
///
/// assert!(check_class("md:p-4", &Theme::new()).is_ok());
/// let e = check_class("shadow-md", &Theme::new()).unwrap_err();
/// assert!(e.hint().is_some_and(|h| h.contains("border")));
/// ```
pub fn check_class(class: &str, theme: &Theme) -> Result<(), otf_typeset_tree::Error> {
    let utility = utilities::parse(class, theme)?;
    for variant in &utility.variants {
        if let utilities::Variant::Breakpoint(b) = variant {
            crate::cascade::breakpoint_width(&mut Default::default(), theme, b)
                .map_err(|e| e.with_subject(class))?;
        }
    }
    Ok(())
}

/// The classes, variants and properties Typeset refuses, with hints.
pub fn gaps() -> &'static [Gap] {
    crate::gaps::GAPS
}

/// A family of classes sharing a root, such as `p-*`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Utility {
    /// The root: `p` for `p-4`, `bg` for `bg-red-500`.
    pub root: &'static str,
    /// Whether the root alone is a class (`rounded`, `border`).
    pub bare: bool,
    /// Whether a `-` in front negates it (`-mt-2`).
    pub negative: bool,
    /// The kinds of value it takes, in a fixed order: `spacing` (which
    /// includes the whole numbers), `integer` (whole numbers from 1),
    /// `fraction`, `color`, `opacity` (a colour's `/50`), `arbitrary`
    /// (`[…]`).
    pub kinds: Vec<&'static str>,
    /// The named values it takes, beyond those kinds: `full`, `screen`,
    /// `lg`, `bold`.
    pub keywords: Vec<String>,
}

/// A group of classes, as the reference lists them.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Group {
    /// Its heading, such as "Spacing".
    pub name: &'static str,
    /// The families with a root.
    pub utilities: Vec<Utility>,
    /// The classes that stand alone (`flex`, `italic`, `truncate`).
    pub classes: Vec<&'static str>,
}

#[cfg(feature = "tailwind")]
/// The kinds of value, each with sample values that must all parse.
const KINDS: &[(&str, &[&str])] = &[
    ("spacing", &["0", "0.5", "4", "13", "96", "px"]),
    ("integer", &["1", "7", "12", "13", "50"]),
    ("fraction", &["1/2", "2/3", "11/12"]),
    (
        "color",
        &[
            "red-500",
            "slate-950",
            "white",
            "black",
            "transparent",
            "current",
        ],
    ),
    ("opacity", &["red-500/50", "black/[0.35]"]),
    ("arbitrary", &["[12px]"]),
];

#[cfg(feature = "tailwind")]
/// The other values a root may take, tried one by one. Theme keys are
/// added from the theme.
const KEYWORDS: &[&str] = &[
    "auto",
    "full",
    "screen",
    "min",
    "max",
    "fit",
    "none",
    "px",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "8",
    "normal",
    "start",
    "end",
    "center",
    "between",
    "around",
    "evenly",
    "stretch",
    "baseline",
    "left",
    "right",
    "top",
    "bottom",
    "middle",
    "sub",
    "super",
    "text-top",
    "text-bottom",
    "hidden",
    "visible",
    "row",
    "col",
    "row-reverse",
    "col-reverse",
    "wrap",
    "nowrap",
    "wrap-reverse",
    "initial",
    "avoid",
    "page",
    "column",
    "avoid-page",
    "avoid-column",
    "left",
    "right",
    "recto",
    "verso",
    "all",
    "slice",
    "clone",
    "pre",
    "pre-line",
    "pre-wrap",
    "break-spaces",
    "contain",
    "cover",
    "solid",
    "dashed",
    "dotted",
    "double",
    "wavy",
    "from-font",
    "inherit",
    "current",
    "transparent",
    "x",
    "y",
    "span-full",
    "subgrid",
    "to-t",
    "to-tr",
    "to-r",
    "to-br",
    "to-b",
    "to-bl",
    "to-l",
    "to-tl",
    "first",
    "last",
    "dvh",
    "lh",
    "prose",
    "xs",
    "sm",
    "md",
    "lg",
    "xl",
    "2xl",
    "3xl",
    "4xl",
    "5xl",
    "6xl",
    "7xl",
    "8xl",
    "9xl",
    "3xs",
    "2xs",
    "[45deg]",
    "[2]",
    "[#0f766e]",
    "[50%]",
    "[1.5]",
    "[Inter]",
    "[auto_1fr]",
    "[repeat(3,minmax(0,1fr))]",
];

#[cfg(feature = "tailwind")]
/// Groups, by the roots they hold; the first match wins.
const GROUPS: &[(&str, &[&str])] = &[
    (
        "Layout",
        &[
            "block",
            "inline",
            "inline-block",
            "hidden",
            "list-item",
            "static",
            "relative",
            "absolute",
            "fixed",
            "inset",
            "top",
            "right",
            "bottom",
            "left",
            "z",
            "box",
            "overflow",
            "object",
            "box-decoration",
            "break-before",
            "break-after",
            "break-inside",
        ],
    ),
    (
        "Sizing",
        &["w", "h", "min-w", "min-h", "max-w", "max-h", "size"],
    ),
    (
        "Spacing",
        &[
            "p", "px", "py", "pt", "pr", "pb", "pl", "ps", "pe", "m", "mx", "my", "mt", "mr", "mb",
            "ml", "ms", "me", "gap", "space",
        ],
    ),
    (
        "Flexbox and grid",
        &[
            "flex", "grow", "shrink", "basis", "grid", "col", "row", "justify", "items", "self",
            "content",
        ],
    ),
    (
        "Typography",
        &[
            "italic",
            "not-italic",
            "underline",
            "overline",
            "line-through",
            "no-underline",
            "uppercase",
            "lowercase",
            "capitalize",
            "normal-case",
            "truncate",
            "break",
            "font",
            "text",
            "leading",
            "tracking",
            "line-clamp",
            "align",
            "whitespace",
            "decoration",
            "list",
        ],
    ),
    ("Backgrounds and gradients", &["bg", "from", "via", "to"]),
    ("Borders", &["border", "rounded", "divide"]),
    ("Effects", &["opacity", "mix-blend"]),
    ("Transforms", &["rotate", "scale", "translate"]),
    ("SVG", &["fill", "stroke"]),
    (
        "Tables",
        &[
            "table",
            "border-spacing",
            "border-collapse",
            "border-separate",
            "caption",
        ],
    ),
];

#[cfg(feature = "tailwind")]
/// The group a root or class falls in, by its leading words.
fn group_of(name: &str) -> &'static str {
    let name = name.trim_start_matches('-');
    let mut best: Option<(&'static str, usize)> = None;
    for (group, prefixes) in GROUPS {
        for prefix in *prefixes {
            let fits = name == *prefix
                || name
                    .strip_prefix(prefix)
                    .is_some_and(|rest| rest.starts_with('-') || prefix.ends_with('-'));
            if fits && best.is_none_or(|(_, len)| prefix.len() > len) {
                best = Some((group, prefix.len()));
            }
        }
    }
    best.map_or("Other", |(group, _)| group)
}

#[cfg(feature = "tailwind")]
fn parses(class: &str, theme: &Theme) -> bool {
    utilities::parse(class, theme).is_ok()
}

#[cfg(feature = "tailwind")]
/// The classes Typeset supports, by group, as `theme` resolves them.
pub fn groups(theme: &Theme) -> Vec<Group> {
    let mut groups: Vec<Group> = GROUPS
        .iter()
        .map(|(name, _)| Group {
            name,
            utilities: Vec::new(),
            classes: Vec::new(),
        })
        .chain(std::iter::once(Group {
            name: "Other",
            utilities: Vec::new(),
            classes: Vec::new(),
        }))
        .collect();
    let mut keys: Vec<String> = theme
        .iter()
        .filter_map(|(name, _)| {
            let rest = name.strip_prefix("--")?;
            let (namespace, key) = rest.split_once('-')?;
            (namespace != "tw" && namespace != "color" && !key.contains("--"))
                .then(|| key.to_owned())
        })
        .collect();
    keys.sort();
    keys.dedup();
    for root in utilities::ROOTS {
        let mut kinds = Vec::new();
        for (kind, samples) in KINDS {
            if samples
                .iter()
                .all(|v| parses(&format!("{root}-{v}"), theme))
            {
                kinds.push(*kind);
            }
        }
        let covered = |v: &str| {
            kinds.iter().any(|k| {
                KINDS
                    .iter()
                    .find(|(name, _)| name == k)
                    .is_some_and(|(_, samples)| samples.contains(&v))
            }) || (kinds.contains(&"spacing") && v.parse::<f32>().is_ok())
                || (kinds.contains(&"integer") && v.parse::<u32>().is_ok())
                || (kinds.contains(&"arbitrary") && v.starts_with('['))
        };
        let mut keywords: Vec<String> = KEYWORDS
            .iter()
            .map(|k| (*k).to_owned())
            .chain(keys.iter().cloned())
            .filter(|v| !covered(v) && parses(&format!("{root}-{v}"), theme))
            .collect();
        // Arbitrary values the generic sample missed, as one entry.
        let arbitrary: Vec<String> = keywords
            .iter()
            .filter(|k| k.starts_with('['))
            .cloned()
            .collect();
        keywords.retain(|k| !k.starts_with('['));
        if !arbitrary.is_empty() && !kinds.contains(&"arbitrary") {
            kinds.push("arbitrary");
        }
        keywords.sort_by(|a, b| natural(a, b));
        keywords.dedup();
        // The spacing scale includes the whole numbers.
        if kinds.contains(&"spacing") {
            kinds.retain(|k| *k != "integer");
        }
        let utility = Utility {
            root,
            bare: parses(root, theme),
            negative: parses(&format!("-{root}-1"), theme) || parses(&format!("-{root}-45"), theme),
            kinds,
            keywords,
        };
        if utility.bare || !utility.kinds.is_empty() || !utility.keywords.is_empty() {
            let group = group_of(root);
            if let Some(g) = groups.iter_mut().find(|g| g.name == group) {
                g.utilities.push(utility);
            }
        }
    }
    for class in utilities::STATIC_CLASSES {
        // A static class some root already covers is listed there.
        if groups
            .iter()
            .flat_map(|g| &g.utilities)
            .any(|u| covered_by(u, class))
        {
            continue;
        }
        let group = group_of(class);
        if let Some(g) = groups.iter_mut().find(|g| g.name == group) {
            g.classes.push(class);
        }
    }
    for g in &mut groups {
        g.utilities.sort_by_key(|u| u.root);
        g.classes.sort_unstable();
    }
    groups.retain(|g| !g.utilities.is_empty() || !g.classes.is_empty());
    groups
}

#[cfg(feature = "tailwind")]
fn covered_by(utility: &Utility, class: &str) -> bool {
    if class == utility.root {
        return utility.bare;
    }
    class
        .strip_prefix(utility.root)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|value| utility.keywords.iter().any(|k| k == value))
}

#[cfg(feature = "tailwind")]
/// Digits compare as numbers: `2xl` after `xl`, `10` after `9`.
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| {
        let digits: String = s.chars().take_while(char::is_ascii_digit).collect();
        (
            !digits.is_empty(),
            digits.parse::<u32>().unwrap_or(0),
            s.to_owned(),
        )
    };
    key(a).cmp(&key(b))
}

/// A `style` property Typeset reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct StyleProperty {
    /// Its CSS name, `padding-left`; `style` objects write it camelCase,
    /// `paddingLeft`.
    pub css: &'static str,
    /// Whether children inherit it.
    pub inherited: bool,
    /// Whether it is a shorthand Typeset expands into longhands.
    pub shorthand: bool,
}

/// The shorthands `style` objects may use, expanded as CSS does.
pub const SHORTHANDS: &[&str] = &[
    "padding",
    "margin",
    "inset",
    "gap",
    "border",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "border-width",
    "border-style",
    "border-color",
    "border-radius",
    "flex",
    "list-style",
    "text-decoration",
    "background",
];

/// Every `style` property Typeset reads: the longhands, then the
/// shorthands, each sorted.
pub fn style_properties() -> Vec<StyleProperty> {
    let mut longhands: Vec<StyleProperty> = Property::ALL
        .iter()
        .map(|p| StyleProperty {
            css: p.css_name(),
            inherited: p.inherited(),
            shorthand: false,
        })
        .collect();
    longhands.sort_by_key(|p| p.css);
    longhands.extend(SHORTHANDS.iter().map(|css| StyleProperty {
        css,
        inherited: false,
        shorthand: true,
    }));
    longhands
}

/// `padding-left` as a `style` object writes it: `paddingLeft`.
pub fn camel_case(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut upper = false;
    for c in css.chars() {
        if c == '-' {
            upper = true;
        } else if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "tailwind")]
    #[test]
    fn every_root_and_class_has_a_group() {
        let theme = Theme::new();
        let groups = groups(&theme);
        let other = groups.iter().find(|g| g.name == "Other");
        assert!(other.is_none(), "{other:#?}");
        let roots: usize = groups.iter().map(|g| g.utilities.len()).sum();
        assert!(roots > 90, "{roots}");
    }

    #[cfg(feature = "tailwind")]
    #[test]
    fn probes_find_what_the_parser_takes() {
        let groups = groups(&Theme::new());
        let find = |root: &str| {
            groups
                .iter()
                .flat_map(|g| &g.utilities)
                .find(|u| u.root == root)
                .unwrap_or_else(|| panic!("{root}"))
                .clone()
        };
        let p = find("p");
        assert!(
            p.kinds.contains(&"spacing") && p.kinds.contains(&"arbitrary"),
            "{p:?}"
        );
        assert!(!p.negative && !p.kinds.contains(&"color"));
        let m = find("m");
        assert!(
            m.negative && m.keywords.contains(&"auto".to_owned()),
            "{m:?}"
        );
        let bg = find("bg");
        assert!(
            bg.kinds.contains(&"color") && bg.kinds.contains(&"opacity"),
            "{bg:?}"
        );
        let rounded = find("rounded");
        assert!(
            rounded.bare && rounded.keywords.contains(&"lg".to_owned()),
            "{rounded:?}"
        );
        let text = find("text");
        for k in ["xs", "9xl", "center", "left"] {
            assert!(text.keywords.contains(&k.to_owned()), "{k}: {text:?}");
        }
        let w = find("w");
        assert!(w.kinds.contains(&"fraction") && w.keywords.contains(&"screen".to_owned()));
    }

    #[cfg(feature = "tailwind")]
    #[test]
    fn static_classes_are_the_parsers() {
        let theme = Theme::new();
        for class in utilities::STATIC_CLASSES {
            assert!(parses(class, &theme), "{class}");
        }
        // The list matches the `statics` table arm for arm.
        let source = include_str!("utilities.rs");
        let table = &source[source.find("fn statics(").unwrap_or(0)..];
        let table = &table[..table.find("\n}\n").unwrap_or(table.len())];
        // An arm's patterns run from a line starting with `"` to its `=>`,
        // over several lines when rustfmt breaks them.
        let mut arms: Vec<String> = Vec::new();
        let mut head: Option<String> = None;
        for raw in table.lines() {
            // Patterns sit at the arm's indentation; bodies are deeper.
            let at_arm = raw.starts_with("        ") && !raw.starts_with("         ");
            let line = raw.trim();
            if head.is_none() && !(at_arm && line.starts_with('"')) {
                continue;
            }
            let h = head.get_or_insert_with(String::new);
            h.push(' ');
            h.push_str(line);
            if let Some(end) = h.find("=>") {
                arms.extend(
                    h[..end]
                        .split('|')
                        .map(|s| s.trim().trim_matches('"').to_owned())
                        .filter(|s| !s.is_empty()),
                );
                head = None;
            }
        }
        arms.sort_unstable();
        let mut list: Vec<String> = utilities::STATIC_CLASSES
            .iter()
            .map(|c| (*c).to_owned())
            .collect();
        list.sort_unstable();
        assert_eq!(list, arms);
    }

    #[test]
    fn shorthands_are_read() {
        for name in SHORTHANDS {
            let sample = match *name {
                "flex" => "1",
                "list-style" => "square outside",
                "text-decoration" => "underline",
                "background" => "red",
                "border" | "border-top" | "border-right" | "border-bottom" | "border-left" => {
                    "1px solid red"
                }
                "border-style" => "solid",
                "border-color" => "red",
                _ => "4px",
            };
            assert!(
                crate::properties::parse_declaration(name, sample).is_ok(),
                "{name}"
            );
        }
        assert!(crate::properties::parse_declaration("frobnicate", "1").is_err());
    }

    #[test]
    fn camel_case_matches_style_keys() {
        assert_eq!(camel_case("padding-left"), "paddingLeft");
        assert_eq!(camel_case("z-index"), "zIndex");
        assert_eq!(
            crate::properties::kebab("borderTopLeftRadius"),
            "border-top-left-radius"
        );
    }
}
