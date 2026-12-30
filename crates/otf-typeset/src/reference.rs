//! What Typeset supports, as data: the nodes and tags of the input tree,
//! the `style` properties, the page sizes, the Tailwind classes and variants,
//! the limits, and the gaps with their hints.
//!
//! It is built from the tables the engine runs on (the class list by asking
//! the class parser itself), so it cannot claim what Typeset does not do.
//! [`Supported::to_markdown`] writes `docs/SUPPORTED.md`, the reference for
//! people and AI agents writing templates; [`Supported::to_json`] writes
//! `docs/supported.json`, for tools that check templates at build time; and
//! [`otf_treeframe_nodes::json_schema`] gives `docs/tree.schema.json`. A test
//! keeps the committed files current.
//!
//! ```
//! # #[cfg(feature = "tailwind")] {
//! let supported = otf_typeset::reference::supported();
//! assert!(supported.variants.contains(&"md"));
//! assert!(supported.class_is_supported("p-4"));
//! assert!(!supported.class_is_supported("float-left"));
//! let hint = supported.class_hint("float-left").unwrap_or_default();
//! assert!(hint.contains("flex"));
//! # }
//! ```

use std::fmt::Write as _;

use otf_treeframe_nodes::gaps::{Gap, GapKind};
use otf_treeframe_nodes::{Limits, Tag};
#[cfg(feature = "tailwind")]
use otf_treeframe_style::Theme;
use otf_treeframe_style::reference as style;
use otf_treeframe_style::reference::{Group, StyleProperty};

use crate::Limit;

use crate::validate::json_string;
use crate::{PageSize, Unit};

/// A limit and its default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LimitInfo {
    /// The option's name, as errors give it: `max_depth`.
    pub name: &'static str,
    /// Its default.
    pub default: u64,
    /// Where it is set: `Limits`, `PageOptions` or `ImageOptions`.
    pub set_on: &'static str,
    /// What it bounds.
    pub what: &'static str,
}

/// Everything Typeset supports, and what it refuses with hints.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Supported {
    /// The Tailwind release classes are checked against; `None`, with no
    /// classes or variants, in a build without the `tailwind` feature.
    pub tailwind: Option<&'static str>,
    /// The container tags.
    pub tags: Vec<&'static str>,
    /// The variants (`md`, `print`, `rtl`), as written before the `:`.
    pub variants: &'static [&'static str],
    /// The classes, by group, as the default theme resolves them.
    pub groups: Vec<Group>,
    /// The `style` properties.
    pub properties: Vec<StyleProperty>,
    /// The page size keywords.
    pub page_sizes: Vec<PageSize>,
    /// The limits and their defaults.
    pub limits: Vec<LimitInfo>,
    /// The gaps: tags, attributes, classes, variants and properties
    /// Typeset refuses, and what is refused at layout, each with a hint.
    pub gaps: Vec<Gap>,
    #[cfg(feature = "tailwind")]
    theme: Theme,
}

/// The reference for the default theme.
pub fn supported() -> Supported {
    #[cfg(feature = "tailwind")]
    let theme = Theme::new();
    let defaults = Limits::new();
    let limits = vec![
        LimitInfo {
            name: Limit::InputBytes.name(),
            default: defaults.max_input_bytes as u64,
            set_on: "Limits",
            what: "bytes of JSON input",
        },
        LimitInfo {
            name: Limit::JsonValues.name(),
            default: defaults.max_json_values as u64,
            set_on: "Limits",
            what: "JSON values (objects, arrays, strings, numbers…)",
        },
        LimitInfo {
            name: Limit::Depth.name(),
            default: defaults.max_depth as u64,
            set_on: "Limits",
            what: "levels of nesting; at most 1024 take effect",
        },
        LimitInfo {
            name: Limit::Nodes.name(),
            default: defaults.max_nodes as u64,
            set_on: "Limits",
            what: "nodes in the tree",
        },
        LimitInfo {
            name: Limit::TextBytes.name(),
            default: defaults.max_text_bytes as u64,
            set_on: "Limits",
            what: "bytes of text in all text nodes",
        },
        LimitInfo {
            name: Limit::ImagePixels.name(),
            default: crate::DEFAULT_MAX_IMAGE_PIXELS,
            set_on: "PageOptions",
            what: "pixels of all images, decoded (each key counts once)",
        },
        LimitInfo {
            name: Limit::Pages.name(),
            default: crate::DEFAULT_MAX_PAGES as u64,
            set_on: "PageOptions",
            what: "pages a document breaks into",
        },
        LimitInfo {
            name: Limit::OutputPixels.name(),
            default: crate::DEFAULT_MAX_OUTPUT_PIXELS,
            set_on: "ImageOptions",
            what: "pixels of a rendered image, after scaling",
        },
    ];
    let mut gaps: Vec<Gap> = otf_treeframe_nodes::gaps::GAPS.to_vec();
    gaps.extend_from_slice(style::gaps());
    // Without classes, their gaps say nothing.
    if cfg!(not(feature = "tailwind")) {
        gaps.retain(|g| !matches!(g.kind, GapKind::Class | GapKind::Variant));
    }
    Supported {
        #[cfg(feature = "tailwind")]
        tailwind: Some(style::TAILWIND_VERSION),
        #[cfg(not(feature = "tailwind"))]
        tailwind: None,
        tags: Tag::ALL.iter().map(|t| t.name()).collect(),
        #[cfg(feature = "tailwind")]
        variants: style::variants(),
        #[cfg(not(feature = "tailwind"))]
        variants: &[],
        #[cfg(feature = "tailwind")]
        groups: style::groups(&theme),
        #[cfg(not(feature = "tailwind"))]
        groups: Vec::new(),
        properties: style::style_properties(),
        page_sizes: PageSize::KEYWORDS.to_vec(),
        limits,
        gaps,
        #[cfg(feature = "tailwind")]
        theme,
    }
}

const GAP_KINDS: [(GapKind, &str); 6] = [
    (GapKind::Tag, "Tags"),
    (GapKind::Attribute, "Attributes"),
    (GapKind::Class, "Classes"),
    (GapKind::Variant, "Variants"),
    (GapKind::Property, "`style` properties"),
    (GapKind::Layout, "Refused at layout"),
];

const KIND_WORDS: &[(&str, &str)] = &[
    (
        "spacing",
        "spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px)",
    ),
    ("integer", "whole numbers"),
    ("fraction", "fractions (`1/2`, `2/3`)"),
    (
        "color",
        "theme colours (`red-500`, `white`, `transparent`, `current`)",
    ),
    ("opacity", "with `/opacity` (`/50`, `/[0.35]`)"),
    ("arbitrary", "arbitrary values (`[…]`)"),
];

fn unit_name(unit: Unit) -> &'static str {
    match unit {
        Unit::Px => "px",
        Unit::Pt => "pt",
        Unit::Mm => "mm",
        Unit::In => "in",
    }
}

fn number(n: f64) -> String {
    let rounded = (n * 100.0).round() / 100.0;
    let text = format!("{rounded}");
    text
}

fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// How tags become a PDF's structure, and the profiles.
const PDF: &str = "
## PDF output

Conic gradients (`conic-gradient()`, `bg-conic`) are drawn in images and SVG, but PDF has none: for a \
PDF, `validate` and `render_pdf` give `ERR_TREEFRAME_UNSUPPORTED` at each node with one. Use a \
linear or radial gradient, or an image of it.

## Accessible and archival PDF

Every PDF is tagged, so screen readers read it in the order of the tree. The tags decide:

| Tree | In the PDF |
|---|---|
| `h1`–`h6` | Headings (and bookmarks) |
| `p`, `pre`, and text in any other box | Paragraphs |
| `ul`, `ol`, `li` | Lists, with their markers as labels |
| `table` and its parts | Tables; a `th` heads its column in a `thead` or in a row of only `th`, else its row, unless `scope` says |
| `img` with `alt`, `svg` with `alt` | Figures with that text |
| `img` or `svg` with `alt: \"\"`, `svg` without `alt` | Decoration |
| `img` without `alt` | A figure nothing describes |
| `a` with `href` | Links |
| `lang` | The language of the text inside |
| Backgrounds, borders, shadows, repeated `thead`, `tfoot` and `fixed` boxes | Decoration |

`PdfOptions::profile` holds the document to PDF/UA-1 (accessible) and to one of PDF/A-1a, 1b, \
2a, 2b, 2u, 3a, 3b, 3u (archival). What breaks a rule is an `ERR_TREEFRAME_INVALID` error at the \
node. PDF/UA-1 needs a title, `lang` on the root, an `alt` on every `img` and `svg`, headings \
that start at `h1` and skip no level, `th` cells in every table, and rows of equal length. \
PDF/A-1 needs a page without transparency.

Under PDF/UA-1, an `img` or `svg` without `alt` is an error, not decoration: \
`ERR_TREEFRAME_INVALID: not PDF/UA-1: has no alternate text (7.3) at div > svg[1]`. `validate` \
reports each one, naming its node. Set `alt` to what it shows, or to `\"\"` if it is decoration. \
Without that profile neither is an error.
";

impl Supported {
    #[cfg(feature = "tailwind")]
    /// Whether `class` (variants included) is one Typeset applies.
    pub fn class_is_supported(&self, class: &str) -> bool {
        otf_treeframe_style::reference::check_class(class, &self.theme).is_ok()
    }

    #[cfg(feature = "tailwind")]
    /// The hint for a refused class, if a gap covers it.
    pub fn class_hint(&self, class: &str) -> Option<String> {
        otf_treeframe_style::reference::check_class(class, &self.theme)
            .err()
            .and_then(|e| e.hint().map(str::to_owned))
    }

    /// The reference as Markdown: `docs/SUPPORTED.md`.
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        let o = &mut out;
        let _ = writeln!(
            o,
            "# What Typeset supports\n\n\
             <!-- Generated from the engine's own tables by `tsr reference`. Do not edit: \
             a test fails when this file is out of date. -->\n\n\
             The reference for writing Typeset templates, by hand or as an AI agent. \
             Anything not listed here is refused with `ERR_TREEFRAME_UNSUPPORTED`, never \
             dropped, and the error names the node and, where there is one, a supported \
             alternative. `validate` (Rust) lists every problem in a tree at once, as \
             JSON-ready diagnostics.\n\n\
             The same data is in [`supported.json`](supported.json), and the input tree's \
             shape in [`tree.schema.json`](tree.schema.json) (JSON Schema 2020-12).\n\n\
             The tree and its `style` objects are a complete styling system: tags start \
             from the base styles, and `style` sets CSS properties over them. Tailwind's \
             classes are an add-on.\n"
        );
        let _ = writeln!(o, "## Contents\n");
        let tailwind = ["Tailwind classes", "Variants", "Classes"];
        for heading in [
            "Nodes",
            "Container tags",
            "Base styles",
            "Colour scheme",
            "Style properties",
            "Page sizes",
            "Limits",
            "Checked only when rendering",
        ]
        .into_iter()
        .chain(tailwind.into_iter().filter(|_| self.tailwind.is_some()))
        .chain(["Not supported, and what to do instead"])
        {
            let anchor: String = heading
                .to_lowercase()
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
                .map(|c| if c == ' ' { '-' } else { c })
                .collect();
            let _ = writeln!(o, "- [{heading}](#{anchor})");
        }
        let _ = writeln!(
            o,
            "\n## Nodes\n\n\
             Every node is an object with a `type`. Containers, `img` and `svg` take \
             `style` (camelCase CSS properties; bare numbers are px), `className` \
             (Tailwind classes), `id`, `dir` (`ltr`, `rtl`, `auto`) and `lang` (a BCP 47 tag); containers and `svg` \
             take `children`. Any other property is an error.\n\n\
             | `type` | What | Its own properties |\n|---|---|---|\n\
             | `#text` | Text | `text` (required) |\n\
             | `PageNumber` | The page it lands on, filled in after pagination | none |\n\
             | `PageCount` | The number of pages | none |\n\
             | `img` | An image, by the key its bytes were registered under | `src` (required), `alt` (what it shows; `\"\"` for decoration) |\n\
             | `svg` | Inline SVG | `viewBox`, `width`, `height`, `xmlns`, `alt`, paint |\n\
             | `a` | A link | `href`: `https://…`, `mailto:…`, `tel:…` or `#id` |\n\
             | `td`, `th` | A table cell | `colSpan` (1–1000), `rowSpan` (0–65534; 0 is to the end of the row group); `th` also `scope` (`row`, `col`, `rowgroup`, `colgroup`) |\n\
             | any other container tag | A box | none |\n\n\
             SVG children: {}, and `g` (a group). Paint: `fill`, `stroke`, `strokeWidth`, \
             `strokeLinecap`, `strokeLinejoin` (SVG's `stroke-width` spellings too).\n",
            otf_treeframe_nodes::SHAPE_NAMES
                .iter()
                .filter(|s| **s != "g")
                .map(|s| format!("`{s}`"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let _ = writeln!(
            o,
            "## Container tags\n\n\
             A tag picks its default styles only, from the [base styles](#base-styles).\n\n{}\n",
            self.tags
                .iter()
                .map(|t| format!("`{t}`"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let _ = writeln!(
            o,
            "## Base styles\n\n\
             The `base` option picks the stylesheet under the tree's own styles.\n\n\
             | `Base` | What tags look like |\n|---|---|\n\
             | `Browser` (default) | Plain HTML, by the HTML spec's built-in stylesheet: \
             headings large and bold, margins around paragraphs, lists and quotations, \
             discs and numbers in lists, links blue and underlined, `th` bold and centred, \
             `code` and `pre` at 13 px, `box-sizing: content-box` |\n\
             | `Tailwind` | Tailwind's preflight over that: no margins, headings the size of \
             text (still bold here), no list markers, links in the text's colour, \
             `box-sizing: border-box` |\n\n\
             In both, `strong` and `b` are bold, `em`, `i` and `address` italic, `pre` and \
             `code` monospace, and a page never breaks right after a heading.\n\n\
             ## Colour scheme\n\n\
             The `color_scheme` option is `Light` (default) or `Dark`, as CSS's \
             `prefers-color-scheme`. It decides whether `dark:` classes apply, and nothing \
             else: set the page's own colours in both.\n"
        );
        let _ = writeln!(
            o,
            "## Style properties\n\n\
             `style` objects take these, camelCase (`paddingLeft: 16`). Bare numbers are \
             px where CSS takes a length. Inherited properties pass to children.\n\n\
             | Property | `style` key | Inherited |\n|---|---|---|"
        );
        for p in &self.properties {
            let _ = writeln!(
                o,
                "| `{}` | `{}` | {} |",
                p.css,
                style::camel_case(p.css),
                if p.shorthand {
                    "shorthand"
                } else if p.inherited {
                    "yes"
                } else {
                    "no"
                }
            );
        }
        let _ = writeln!(
            o,
            "\n## Page sizes\n\n\
             The CSS Paged Media 3 keywords, upright; `.landscape()` turns them. \
             `PageSize::custom(width, height, unit)` takes any size in px, pt, mm or in, \
             and a `(width, height)` pair is CSS px.\n\n\
             | `PageSize` | CSS keyword | Size | CSS px |\n|---|---|---|---|"
        );
        for size in &self.page_sizes {
            let (w, h, unit) = size.dimensions();
            let (pw, ph) = size.px();
            let _ = writeln!(
                o,
                "| `{size:?}` | `{}` | {} × {} {} | {} × {} |",
                size.keyword().unwrap_or(""),
                number(f64::from(w)),
                number(f64::from(h)),
                unit_name(unit),
                number(f64::from(pw)),
                number(f64::from(ph)),
            );
        }
        let _ = writeln!(
            o,
            "\n## Limits\n\n\
             Going over one is `ERR_TREEFRAME_LIMIT`, or `ERR_TYPESET_LIMIT` for `max_pages`, naming it. Each can be set.\n\n\
             | Limit | Default | Set on | Bounds |\n|---|---|---|---|"
        );
        for l in &self.limits {
            let _ = writeln!(
                o,
                "| `{}` | {} | `{}` | {} |",
                l.name,
                thousands(l.default),
                l.set_on,
                l.what
            );
        }
        let _ = writeln!(
            o,
            "\n## Checked only when rendering\n\n\
             `validate` reports every other problem. These need the layout itself:\n\n\
             - more pages than `max_pages` (`ERR_TYPESET_LIMIT`);\n\
             - an `#id` link whose target lands on no page, such as a `hidden` element \
             (`ERR_TREEFRAME_INVALID`);\n\
             - with a PDF/A profile, what is drawn: transparency under PDF/A-1, and a \
             character no font has (`ERR_TREEFRAME_INVALID`)."
        );
        o.push_str(PDF);
        if let Some(tailwind) = self.tailwind {
            let _ = writeln!(
                o,
                "\n## Tailwind classes\n\n\
                 An add-on over the tree and `style`: every class is shorthand for the CSS \
                 properties above, and `style` wins over it. `className` takes Tailwind CSS \
                 {tailwind}'s classes with its default theme, giving the CSS Tailwind would, \
                 in Tailwind's order. Render with `Base::Tailwind`, which adds the resets \
                 the classes are written for. The classes come with the `tailwind` feature, \
                 on by default; without it a `className` is an error.\n"
            );
            let _ = writeln!(
                o,
                "## Variants\n\n{}\n\n\
                 Breakpoints (`sm:` to `2xl:`) compare with the page area's width; `print:` \
                 always applies; `dark:` applies when the \
             `color_scheme` option is `Dark`; `rtl:` and `ltr:` follow `dir`. Variants combine \
                 (`md:rtl:pl-4`). Interaction states and pseudo-elements are refused: \
                 see the variants under [Not supported](#not-supported-and-what-to-do-instead).\n",
                self.variants
                    .iter()
                    .map(|v| format!("`{v}:`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let _ = writeln!(
                o,
                "## Classes\n\n\
                 `root-*` families take the values listed. A leading `-` negates where \
                 marked (`-mt-2`). Variants work on \
                 every class. `!important` is refused.\n"
            );
            for group in &self.groups {
                let _ = writeln!(o, "### {}\n", group.name);
                if !group.utilities.is_empty() {
                    let _ = writeln!(o, "| Class | Values |\n|---|---|");
                    for u in &group.utilities {
                        let mut parts: Vec<String> = Vec::new();
                        if u.bare {
                            parts.push(format!("`{}` alone", u.root));
                        }
                        for kind in &u.kinds {
                            if let Some((_, words)) = KIND_WORDS.iter().find(|(k, _)| k == kind) {
                                parts.push((*words).to_owned());
                            }
                        }
                        if !u.keywords.is_empty() {
                            parts.push(
                                u.keywords
                                    .iter()
                                    .map(|k| format!("`{k}`"))
                                    .collect::<Vec<_>>()
                                    .join(", "),
                            );
                        }
                        if u.negative {
                            parts.push("negative".to_owned());
                        }
                        let _ = writeln!(o, "| `{}-*` | {} |", u.root, parts.join("; "));
                    }
                    o.push('\n');
                }
                if !group.classes.is_empty() {
                    let _ = writeln!(
                        o,
                        "{}{}\n",
                        if group.utilities.is_empty() {
                            ""
                        } else {
                            "Also: "
                        },
                        group
                            .classes
                            .iter()
                            .map(|c| format!("`{c}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
            }
        }
        let _ = writeln!(
            o,
            "\n## Not supported, and what to do instead\n\n\
             Each refusal carries the hint below. `*` stands for any text."
        );
        for (kind, heading) in GAP_KINDS {
            if !self.gaps.iter().any(|g| g.kind == kind) {
                continue;
            }
            let _ = writeln!(o, "\n### {heading}\n\n| Refused | Instead |\n|---|---|");
            for gap in self.gaps.iter().filter(|g| g.kind == kind) {
                let names = gap
                    .patterns
                    .iter()
                    .map(|p| {
                        if kind == GapKind::Variant && *p != "*" {
                            format!("`{p}:`")
                        } else if *p == "*" {
                            "any other".to_owned()
                        } else {
                            format!("`{p}`")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = writeln!(o, "| {names} | {} |", gap.hint.replace('|', "\\|"));
            }
        }
        out
    }

    /// The reference as JSON: `docs/supported.json`.
    pub fn to_json(&self) -> String {
        let mut o = String::from("{\n");
        let list = |o: &mut String, items: &mut dyn Iterator<Item = String>| {
            o.push('[');
            for (i, item) in items.enumerate() {
                if i > 0 {
                    o.push_str(", ");
                }
                o.push_str(&item);
            }
            o.push(']');
        };
        let q = |s: &str| {
            let mut out = String::new();
            json_string(&mut out, s);
            out
        };
        o.push_str("  \"tags\": ");
        list(&mut o, &mut self.tags.iter().map(|t| q(t)));
        o.push_str(",\n  \"bases\": [\"browser\", \"tailwind\"],\n  \"colorSchemes\": [\"light\", \"dark\"],\n");
        o.push_str("  \"properties\": [\n");
        for (i, p) in self.properties.iter().enumerate() {
            let _ = write!(
                o,
                "    {{\"css\": {}, \"key\": {}, \"inherited\": {}, \"shorthand\": {}}}",
                q(p.css),
                q(&style::camel_case(p.css)),
                p.inherited,
                p.shorthand
            );
            o.push_str(if i + 1 < self.properties.len() {
                ",\n"
            } else {
                "\n"
            });
        }
        o.push_str("  ],\n  \"pageSizes\": [\n");
        for (i, size) in self.page_sizes.iter().enumerate() {
            let (w, h, unit) = size.dimensions();
            let (pw, ph) = size.px();
            let _ = write!(
                o,
                "    {{\"name\": {}, \"keyword\": {}, \"width\": {}, \"height\": {}, \"unit\": {}, \"widthPx\": {}, \"heightPx\": {}}}",
                q(&format!("{size:?}")),
                q(size.keyword().unwrap_or("")),
                number(f64::from(w)),
                number(f64::from(h)),
                q(unit_name(unit)),
                number(f64::from(pw)),
                number(f64::from(ph)),
            );
            o.push_str(if i + 1 < self.page_sizes.len() {
                ",\n"
            } else {
                "\n"
            });
        }
        o.push_str("  ],\n  \"limits\": [\n");
        for (i, l) in self.limits.iter().enumerate() {
            let _ = write!(
                o,
                "    {{\"name\": {}, \"default\": {}, \"setOn\": {}, \"what\": {}}}",
                q(l.name),
                l.default,
                q(l.set_on),
                q(l.what)
            );
            o.push_str(if i + 1 < self.limits.len() {
                ",\n"
            } else {
                "\n"
            });
        }
        let tailwind = self.tailwind.map_or("null".to_owned(), q);
        let _ = write!(o, "  ],\n  \"tailwind\": {tailwind}");
        o.push_str(",\n  \"variants\": ");
        list(&mut o, &mut self.variants.iter().map(|v| q(v)));
        o.push_str(",\n  \"classes\": [\n");
        for (gi, group) in self.groups.iter().enumerate() {
            let _ = writeln!(o, "    {{\"group\": {}, \"utilities\": [", q(group.name));
            for (ui, u) in group.utilities.iter().enumerate() {
                let _ = write!(
                    o,
                    "      {{\"root\": {}, \"bare\": {}, \"negative\": {}, \"kinds\": ",
                    q(u.root),
                    u.bare,
                    u.negative
                );
                list(&mut o, &mut u.kinds.iter().map(|k| q(k)));
                o.push_str(", \"keywords\": ");
                list(&mut o, &mut u.keywords.iter().map(|k| q(k)));
                o.push('}');
                if ui + 1 < group.utilities.len() {
                    o.push(',');
                }
                o.push('\n');
            }
            o.push_str("    ], \"classes\": ");
            list(&mut o, &mut group.classes.iter().map(|c| q(c)));
            o.push('}');
            if gi + 1 < self.groups.len() {
                o.push(',');
            }
            o.push('\n');
        }
        o.push_str("  ],\n  \"gaps\": [\n");
        for (i, g) in self.gaps.iter().enumerate() {
            let _ = write!(o, "    {{\"kind\": {}, \"patterns\": ", q(g.kind.as_str()));
            list(&mut o, &mut g.patterns.iter().map(|p| q(p)));
            let _ = write!(o, ", \"hint\": {}}}", q(g.hint));
            o.push_str(if i + 1 < self.gaps.len() { ",\n" } else { "\n" });
        }
        o.push_str("  ]\n}\n");
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_and_numbers() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(128), "128");
        assert_eq!(thousands(1_000), "1,000");
        assert_eq!(thousands(16_777_216), "16,777,216");
        assert_eq!(number(793.700_8), "793.7");
        assert_eq!(number(1123.0), "1123");
    }

    #[test]
    fn the_depth_ceiling_is_the_one_described() {
        assert_eq!(otf_treeframe_nodes::MAX_DEPTH_CEILING, 1024);
        let s = supported();
        let depth = s.limits.iter().find(|l| l.name == "max_depth");
        assert!(depth.is_some_and(|l| l.what.contains("1024")));
    }

    #[test]
    #[cfg(feature = "tailwind")]
    fn every_gap_kind_has_a_heading_and_gaps() {
        let s = supported();
        for (kind, _) in GAP_KINDS {
            assert!(s.gaps.iter().any(|g| g.kind == kind), "{kind:?}");
        }
    }
}
