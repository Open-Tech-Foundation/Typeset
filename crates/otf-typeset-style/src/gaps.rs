//! The classes, variants and `style` properties Typeset refuses, each with
//! a hint. Class and property errors carry the hint of the first gap that
//! covers them; `docs/SUPPORTED.md` lists them all.

use otf_typeset_tree::gaps::{Gap, GapKind};

const fn class(patterns: &'static [&'static str], hint: &'static str) -> Gap {
    Gap {
        kind: GapKind::Class,
        patterns,
        hint,
    }
}

const fn variant(patterns: &'static [&'static str], hint: &'static str) -> Gap {
    Gap {
        kind: GapKind::Variant,
        patterns,
        hint,
    }
}

const fn layout(patterns: &'static [&'static str], hint: &'static str) -> Gap {
    Gap {
        kind: GapKind::Layout,
        patterns,
        hint,
    }
}

const fn property(patterns: &'static [&'static str], hint: &'static str) -> Gap {
    Gap {
        kind: GapKind::Property,
        patterns,
        hint,
    }
}

const FLOATS: &str = "Floats are not supported: lay things side by side with `flex` \
                      (`flex justify-between`, or `ml-auto` on the item to push it right).";
const SHADOWS: &str = "Shadows are not supported yet (2D-Engine has no blur): use a border, \
                       such as `border border-slate-200`.";
const FILTERS: &str = "Filters are not supported: use the colour you want directly.";
const STATIC: &str = "Pages are static: remove it.";
const NO_EFFECT: &str = "It has no effect on a page: remove it.";
const PLACEMENT: &str = "Grid items fill the cells in source order: put the children in the order \
                         they should appear, with `col-span-*` and `row-span-*` to span.";
const RINGS: &str = "Use a border: `border-2 border-sky-500`, or `outline`-like with a wrapping \
                     `div` and padding.";
const LISTS: &str = "Markers hang outside the item: use `list-disc`, `list-decimal` or `list-none` \
                     with `pl-*` on the list, or the `listStyleType` style property for letters \
                     and roman numerals.";
const LIST_STYLES: &str = "Markers hang outside the item (`outside`, with `paddingLeft` on the list \
                           for room) and are text or drawn shapes: use `listStyleType`.";
const TRANSFORMS_3D: &str = "Transforms are 2D: `rotate-*`, `scale-*` and `translate-*`.";
const BLENDING: &str = "Only normal blending, until 2D-Engine has blend modes.";
const BACKGROUND_IMAGES: &str = "Background images are not supported: put an `img` behind the \
                                 content (`absolute inset-0 h-full w-full object-cover`).";

/// The classes, variants and `style` properties Typeset refuses.
pub const GAPS: &[Gap] = &[
    // Classes.
    class(&["float-*", "clear-*"], FLOATS),
    class(
        &[
            "shadow",
            "shadow-*",
            "inset-shadow-*",
            "drop-shadow",
            "drop-shadow-*",
            "text-shadow-*",
        ],
        SHADOWS,
    ),
    class(
        &[
            "blur",
            "blur-*",
            "backdrop-*",
            "filter",
            "filter-*",
            "brightness-*",
            "contrast-*",
            "grayscale",
            "grayscale-*",
            "hue-rotate-*",
            "-hue-rotate-*",
            "invert",
            "invert-*",
            "saturate-*",
            "sepia",
            "sepia-*",
        ],
        FILTERS,
    ),
    class(
        &["inline-flex", "inline-grid"],
        "Use `flex` or `grid` on a block, or wrap the content in an `inline-block`.",
    ),
    class(
        &[
            "inline-table",
            "table-caption",
            "table-column",
            "table-column-group",
        ],
        "Use `table` (or the `table` tag) with rows of cells; put a caption in a block above \
         the table.",
    ),
    class(
        &["sticky"],
        "Pages do not scroll: use `relative`, or `fixed` to repeat a box on every page.",
    ),
    class(
        &[
            "overflow-auto",
            "overflow-scroll",
            "overflow-clip",
            "overflow-x-*",
            "overflow-y-*",
            "overscroll-*",
        ],
        "Nothing scrolls on a page: use `overflow-hidden` to clip, or `overflow-visible`.",
    ),
    class(
        &[
            "animate-*",
            "transition",
            "transition-*",
            "duration-*",
            "ease-*",
            "delay-*",
        ],
        STATIC,
    ),
    class(
        &[
            "cursor-*",
            "select-*",
            "pointer-events-*",
            "touch-*",
            "scroll-*",
            "snap-*",
            "resize",
            "resize-*",
            "appearance-*",
            "caret-*",
            "accent-*",
            "will-change-*",
            "field-sizing-*",
            "scheme-*",
            "forced-color-adjust-*",
        ],
        NO_EFFECT,
    ),
    class(
        &[
            "grid-flow-*",
            "col-start-*",
            "col-end-*",
            "row-start-*",
            "row-end-*",
            "col-auto",
            "row-auto",
            "col-[*",
            "row-[*",
            "auto-cols-*",
            "auto-rows-*",
            "justify-items-*",
            "justify-self-*",
            "place-*",
        ],
        PLACEMENT,
    ),
    class(
        &["order-*", "-order-*"],
        "Put the children in the order they should appear.",
    ),
    class(
        &["aspect-*"],
        "Give the box both a width and a height (`w-*` and `h-*`).",
    ),
    class(
        &[
            "ring",
            "ring-*",
            "inset-ring",
            "inset-ring-*",
            "outline",
            "outline-*",
        ],
        RINGS,
    ),
    class(
        &["bg-conic", "bg-conic-*", "-bg-conic-*"],
        "Use `bg-radial` or `bg-linear-to-*`.",
    ),
    class(
        &[
            "bg-linear-0*",
            "bg-linear-1*",
            "bg-linear-2*",
            "bg-linear-3*",
            "bg-linear-4*",
            "bg-linear-5*",
            "bg-linear-6*",
            "bg-linear-7*",
            "bg-linear-8*",
            "bg-linear-9*",
            "bg-linear-[*",
            "-bg-linear-*",
        ],
        "Use `bg-linear-to-*` with a side or corner, such as `bg-linear-to-br`.",
    ),
    class(
        &[
            "bg-[url(*",
            "bg-[image:*",
            "bg-cover",
            "bg-contain",
            "bg-auto",
            "bg-center",
            "bg-top*",
            "bg-bottom*",
            "bg-left*",
            "bg-right*",
            "bg-repeat*",
            "bg-no-repeat",
            "bg-fixed",
            "bg-local",
            "bg-scroll",
            "bg-origin-*",
            "bg-clip-*",
            "bg-size-*",
            "bg-position-*",
        ],
        BACKGROUND_IMAGES,
    ),
    class(
        &["container"],
        "Use `mx-auto max-w-*`, such as `mx-auto max-w-3xl`.",
    ),
    class(&["columns-*"], "Use `grid grid-cols-*`."),
    class(
        &["underline-offset-*", "-underline-offset-*"],
        "Not supported yet: the underline sits where the font puts it.",
    ),
    class(
        &["indent-*", "-indent-*"],
        "Indent with padding (`pl-*`) on the paragraph instead.",
    ),
    class(&["list-inside", "list-image-*", "list-[*"], LISTS),
    class(
        &[
            "skew-*",
            "-skew-*",
            "rotate-x-*",
            "rotate-y-*",
            "rotate-z-*",
            "-rotate-x-*",
            "-rotate-y-*",
            "-rotate-z-*",
            "perspective-*",
            "transform-3d",
            "transform-flat",
            "backface-*",
            "translate-z-*",
            "-translate-z-*",
            "scale-z-*",
            "scale-3d",
            "translate-3d",
        ],
        TRANSFORMS_3D,
    ),
    class(
        &["origin-*"],
        "Not supported yet: transforms turn and scale about the box's centre.",
    ),
    class(
        &[
            "transform",
            "transform-none",
            "transform-gpu",
            "transform-cpu",
        ],
        "Not needed: `rotate-*`, `scale-*` and `translate-*` apply on their own. Remove it.",
    ),
    class(&["bg-blend-*"], BLENDING),
    class(
        &["*-dvh", "*-svh", "*-lvh", "*-dvw", "*-svw", "*-lvw"],
        "Use `h-screen` or `w-screen` (the page's height or width), or `h-full`.",
    ),
    class(&["*-lh"], "Use a length, such as `h-6`."),
    class(
        &["font-stretch-*"],
        "Not supported: add a condensed or expanded font and name it with `font-[…]`.",
    ),
    class(
        &["text-wrap", "text-nowrap", "text-balance", "text-pretty"],
        "Text wraps by default; `whitespace-nowrap` keeps it on one line.",
    ),
    class(
        &["wrap-break-word", "wrap-anywhere", "wrap-normal"],
        "Use `break-words`.",
    ),
    class(
        &["*-safe"],
        "Use the plain value, such as `justify-center`.",
    ),
    class(
        &[
            "*[*ch]", "*[*ex]", "*[*cqw]", "*[*cqh]", "*[*cap]", "*[*ic]", "*[*lh]",
        ],
        "Use px, rem, em, % or the theme's scale.",
    ),
    class(
        &["*[calc(*", "*[min(*", "*[max(*", "*[clamp(*", "*[var(*"],
        "Use a fixed value, or let `flex` or `grid` size it.",
    ),
    class(
        &["box-decoration-clone"],
        "Not supported: `box-decoration-slice` is the default and the only mode.",
    ),
    class(
        &[
            "object-fill",
            "object-none",
            "object-scale-down",
            "object-top*",
            "object-bottom*",
            "object-left*",
            "object-right*",
            "object-center",
        ],
        "Use `object-contain` or `object-cover`; images are centred.",
    ),
    class(
        &["sr-only", "not-sr-only"],
        "Text is drawn or it is not: leave it out of the tree, or use `hidden`.",
    ),
    class(
        &["content-none", "content-[*"],
        "Pseudo-elements are not drawn: add a real element to the tree.",
    ),
    class(
        &["isolate", "isolation-auto"],
        "Not needed: positioned boxes with `z-*` already make their own stacking context.",
    ),
    class(
        &[
            "tabular-nums",
            "proportional-nums",
            "lining-nums",
            "oldstyle-nums",
            "slashed-zero",
            "ordinal",
            "diagonal-fractions",
            "stacked-fractions",
            "normal-nums",
        ],
        "Not supported yet: numbers use the font's default figures.",
    ),
    class(
        &[
            "space-x-reverse",
            "space-y-reverse",
            "divide-x-reverse",
            "divide-y-reverse",
        ],
        "Not supported: put the children in reverse order instead.",
    ),
    class(
        &["hyphens-*"],
        "Not supported yet: lines break between words, or anywhere with `break-words`.",
    ),
    class(&["truncate-*"], "Use `truncate` or `line-clamp-*`."),
    // Variants.
    variant(
        &[
            "hover",
            "focus",
            "focus-*",
            "active",
            "visited",
            "target",
            "disabled",
            "enabled",
            "checked",
            "indeterminate",
            "default",
            "required",
            "optional",
            "valid",
            "invalid",
            "user-*",
            "in-range",
            "out-of-range",
            "placeholder-shown",
            "autofill",
            "read-only",
            "open",
            "inert",
            "group-*",
            "peer-*",
            "has-*",
            "in-*",
            "not-*",
            "aria-*",
            "data-*",
            "motion-*",
            "pointer-*",
            "any-pointer-*",
            "forced-colors",
            "inverted-colors",
            "contrast-*",
            "noscript",
            "details-content",
        ],
        "Pages are not interactive: drop the variant, or keep the plain class if it should \
         always apply.",
    ),
    variant(
        &["dark"],
        "Pages render one colour scheme: use the light classes, or choose classes per scheme \
         before rendering.",
    ),
    variant(
        &[
            "before",
            "after",
            "placeholder",
            "marker",
            "selection",
            "first-line",
            "first-letter",
            "file",
            "backdrop",
        ],
        "Pseudo-elements are not drawn: add a real element to the tree.",
    ),
    variant(
        &[
            "first",
            "last",
            "only",
            "odd",
            "even",
            "first-of-type",
            "last-of-type",
            "only-of-type",
            "empty",
            "nth-*",
            "nth-last-*",
            "nth-of-type-*",
            "nth-last-of-type-*",
        ],
        "Not supported yet: put the class on the specific children.",
    ),
    variant(
        &[
            "min-*",
            "max-*",
            "@*",
            "supports-*",
            "not-supports-*",
            "landscape",
            "portrait",
            "starting",
        ],
        "Use `sm:` to `2xl:` (minimum widths, compared with the page's width), `print:`, `rtl:` \
         or `ltr:`.",
    ),
    variant(
        &["[*", "*"],
        "Arbitrary and child variants are not supported: put the classes on the elements \
         themselves.",
    ),
    // `style` properties, by CSS name.
    property(&["float", "clear"], FLOATS),
    property(&["box-shadow", "text-shadow"], SHADOWS),
    property(
        &["filter", "backdrop-filter", "-webkit-backdrop-filter"],
        FILTERS,
    ),
    property(&["transition*", "animation*"], STATIC),
    property(
        &[
            "cursor",
            "user-select",
            "pointer-events",
            "touch-action",
            "resize",
            "scroll-*",
            "appearance",
            "caret-color",
            "accent-color",
            "will-change",
        ],
        NO_EFFECT,
    ),
    property(
        &[
            "grid-column-start",
            "grid-column-end",
            "grid-row-start",
            "grid-row-end",
            "grid-area",
            "grid-auto-flow",
            "grid-template-areas",
            "justify-items",
            "justify-self",
            "place-*",
        ],
        PLACEMENT,
    ),
    property(
        &["order"],
        "Put the children in the order they should appear.",
    ),
    property(&["aspect-ratio"], "Give the box both a width and a height."),
    property(&["outline*"], RINGS),
    property(
        &["columns", "column-*"],
        "Use `display: grid` with `gridTemplateColumns`.",
    ),
    property(&["list-style-position", "list-style-image"], LIST_STYLES),
    property(
        &["text-indent"],
        "Indent with `paddingLeft` on the paragraph instead.",
    ),
    property(
        &["text-underline-offset"],
        "Not supported yet: the underline sits where the font puts it.",
    ),
    property(&["background-blend-mode"], BLENDING),
    property(
        &["perspective*", "transform-style", "backface-visibility"],
        TRANSFORMS_3D,
    ),
    property(
        &["transform-origin"],
        "Not supported yet: transforms turn and scale about the box's centre.",
    ),
    property(
        &["box-decoration-break"],
        "Not supported: `slice` is the default and the only mode.",
    ),
    property(
        &["isolation"],
        "Not needed: positioned boxes with `zIndex` already make their own stacking context.",
    ),
    property(
        &["font-variant-numeric", "font-feature-settings"],
        "Not supported yet: numbers use the font's default figures.",
    ),
    property(
        &[
            "background-size",
            "background-position*",
            "background-repeat",
            "background-attachment",
            "background-origin",
            "background-clip",
        ],
        BACKGROUND_IMAGES,
    ),
    property(
        &["content"],
        "Pseudo-elements are not drawn: add a real element to the tree.",
    ),
    // Found only when rendering.
    layout(&["mix-blend-*", "mix-blend-mode"], BLENDING),
    layout(
        &["align-top", "align-bottom"],
        "Not supported yet on inline boxes: use `align-middle`, or `flex items-start` / \
         `items-end` on the parent.",
    ),
    layout(
        &["align-text-top", "align-text-bottom"],
        "On text, use `align-super`, `align-sub` or a length such as `align-[4px]`; on images \
         and inline blocks they work.",
    ),
    layout(
        &["nested align-middle"],
        "Put `align-middle` on the outermost inline box only.",
    ),
    layout(
        &["lang on an inline element"],
        "Set `lang` on a block: a paragraph has one language until otf-fonts takes one per span.",
    ),
    layout(
        &["dir on an inline element"],
        "Set `dir` on a block: bidi isolation inside a paragraph is not supported.",
    ),
    layout(
        &["misplaced table content"],
        "Put cells in rows (`tr`/`table-row`) and rows in the table or a row group: Typeset \
         makes no anonymous table boxes, except a `tbody` for rows directly in a `table`.",
    ),
    layout(
        &["dashed or dotted collapsed borders"],
        "Use `border-separate`, or solid or double borders, in a collapsing table.",
    ),
    property(
        &["hyphens"],
        "Not supported yet: lines break between words, or anywhere with `overflowWrap: \"anywhere\"`.",
    ),
];

/// The hint for a refused class, as written: its first unsupported
/// variant's, or its utility's.
#[cfg(feature = "tailwind")]
pub(crate) fn class_hint(raw: &str, variants: &[&str], utility: &str) -> Option<&'static str> {
    use otf_typeset_tree::gaps::hint;
    if raw.starts_with('!') || raw.ends_with('!') {
        return Some(IMPORTANT);
    }
    for v in variants {
        if !crate::utilities::VARIANTS.contains(v) {
            return hint(GAPS, GapKind::Variant, v);
        }
    }
    hint(GAPS, GapKind::Class, utility)
}

/// The hint for a class in a build without the `tailwind` feature.
#[cfg(not(feature = "tailwind"))]
pub(crate) const NO_TAILWIND: &str = "Use the `style` object, or build with the `tailwind` \
                                      feature for Tailwind's classes.";

/// The hint for an `!important` class.
#[cfg(feature = "tailwind")]
pub(crate) const IMPORTANT: &str =
    "Remove the `!`: Typeset applies classes in Tailwind's order, with nothing to override.";

/// The hint for something layout or drawing refuses, by its gap name.
pub fn layout_hint(name: &str) -> Option<&'static str> {
    otf_typeset_tree::gaps::hint(GAPS, GapKind::Layout, name)
}

/// The hint for a refused `style` property, by its CSS name.
pub(crate) fn property_hint(name: &str) -> Option<&'static str> {
    otf_typeset_tree::gaps::hint(GAPS, GapKind::Property, name)
}
