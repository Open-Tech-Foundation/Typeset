# What Typeset supports

<!-- Generated from the engine's own tables by `tsr reference`. Do not edit: a test fails when this file is out of date. -->

The reference for writing Typeset templates, by hand or as an AI agent. Anything not listed here is refused with `ERR_TYPESET_UNSUPPORTED`, never dropped, and the error names the node and, where there is one, a supported alternative. `validate` (Rust) lists every problem in a tree at once, as JSON-ready diagnostics.

The same data is in [`supported.json`](supported.json), and the input tree's shape in [`tree.schema.json`](tree.schema.json) (JSON Schema 2020-12).

The tree and its `style` objects are a complete styling system: tags start from the base styles, and `style` sets CSS properties over them. Tailwind's classes are an add-on.

## Contents

- [Nodes](#nodes)
- [Container tags](#container-tags)
- [Base styles](#base-styles)
- [Colour scheme](#colour-scheme)
- [Style properties](#style-properties)
- [Page sizes](#page-sizes)
- [Limits](#limits)
- [Checked only when rendering](#checked-only-when-rendering)
- [Tailwind classes](#tailwind-classes)
- [Variants](#variants)
- [Classes](#classes)
- [Not supported, and what to do instead](#not-supported-and-what-to-do-instead)

## Nodes

Every node is an object with a `type`. Containers, `img` and `svg` take `style` (camelCase CSS properties; bare numbers are px), `className` (Tailwind classes), `id`, `dir` (`ltr`, `rtl`, `auto`) and `lang` (a BCP 47 tag); containers and `svg` take `children`. Any other property is an error.

| `type` | What | Its own properties |
|---|---|---|
| `#text` | Text | `text` (required) |
| `PageNumber` | The page it lands on, filled in after pagination | none |
| `PageCount` | The number of pages | none |
| `img` | An image, by the key its bytes were registered under | `src` (required) |
| `svg` | Inline SVG | `viewBox`, `width`, `height`, `xmlns`, paint |
| `a` | A link | `href`: `https://…`, `mailto:…`, `tel:…` or `#id` |
| `td`, `th` | A table cell | `colSpan` (1–1000) |
| any other container tag | A box | none |

SVG children: `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, and `g` (a group). Paint: `fill`, `stroke`, `strokeWidth`, `strokeLinecap`, `strokeLinejoin` (SVG's `stroke-width` spellings too).

## Container tags

A tag picks its default styles only, from the [base styles](#base-styles).

`div`, `p`, `span`, `h1`, `h2`, `h3`, `h4`, `h5`, `h6`, `ul`, `ol`, `li`, `table`, `thead`, `tbody`, `tfoot`, `tr`, `th`, `td`, `a`, `strong`, `em`, `b`, `i`, `u`, `s`, `small`, `sub`, `sup`, `br`, `hr`, `code`, `pre`, `section`, `article`, `header`, `footer`, `nav`, `main`, `aside`, `figure`, `figcaption`, `blockquote`, `address`, `mark`

## Base styles

The `base` option picks the stylesheet under the tree's own styles.

| `Base` | What tags look like |
|---|---|
| `Browser` (default) | Plain HTML, by the HTML spec's built-in stylesheet: headings large and bold, margins around paragraphs, lists and quotations, discs and numbers in lists, links blue and underlined, `th` bold and centred, `code` and `pre` at 13 px, `box-sizing: content-box` |
| `Tailwind` | Tailwind's preflight over that: no margins, headings the size of text (still bold here), no list markers, links in the text's colour, `box-sizing: border-box` |

In both, `strong` and `b` are bold, `em`, `i` and `address` italic, `pre` and `code` monospace, and a page never breaks right after a heading.

## Colour scheme

The `color_scheme` option is `Light` (default) or `Dark`, as CSS's `prefers-color-scheme`. It decides whether `dark:` classes apply, and nothing else: set the page's own colours in both.

## Style properties

`style` objects take these, camelCase (`paddingLeft: 16`). Bare numbers are px where CSS takes a length. Inherited properties pass to children.

| Property | `style` key | Inherited |
|---|---|---|
| `align-content` | `alignContent` | no |
| `align-items` | `alignItems` | no |
| `align-self` | `alignSelf` | no |
| `background-color` | `backgroundColor` | no |
| `background-image` | `backgroundImage` | no |
| `border-bottom-color` | `borderBottomColor` | no |
| `border-bottom-left-radius` | `borderBottomLeftRadius` | no |
| `border-bottom-right-radius` | `borderBottomRightRadius` | no |
| `border-bottom-style` | `borderBottomStyle` | no |
| `border-bottom-width` | `borderBottomWidth` | no |
| `border-collapse` | `borderCollapse` | yes |
| `border-left-color` | `borderLeftColor` | no |
| `border-left-style` | `borderLeftStyle` | no |
| `border-left-width` | `borderLeftWidth` | no |
| `border-right-color` | `borderRightColor` | no |
| `border-right-style` | `borderRightStyle` | no |
| `border-right-width` | `borderRightWidth` | no |
| `border-spacing` | `borderSpacing` | yes |
| `border-top-color` | `borderTopColor` | no |
| `border-top-left-radius` | `borderTopLeftRadius` | no |
| `border-top-right-radius` | `borderTopRightRadius` | no |
| `border-top-style` | `borderTopStyle` | no |
| `border-top-width` | `borderTopWidth` | no |
| `bottom` | `bottom` | no |
| `box-decoration-break` | `boxDecorationBreak` | no |
| `box-sizing` | `boxSizing` | no |
| `break-after` | `breakAfter` | no |
| `break-before` | `breakBefore` | no |
| `break-inside` | `breakInside` | no |
| `color` | `color` | yes |
| `column-gap` | `columnGap` | no |
| `direction` | `direction` | yes |
| `display` | `display` | no |
| `fill` | `fill` | yes |
| `flex-basis` | `flexBasis` | no |
| `flex-direction` | `flexDirection` | no |
| `flex-grow` | `flexGrow` | no |
| `flex-shrink` | `flexShrink` | no |
| `flex-wrap` | `flexWrap` | no |
| `font-family` | `fontFamily` | yes |
| `font-size` | `fontSize` | yes |
| `font-style` | `fontStyle` | yes |
| `font-weight` | `fontWeight` | yes |
| `grid-column` | `gridColumn` | no |
| `grid-row` | `gridRow` | no |
| `grid-template-columns` | `gridTemplateColumns` | no |
| `grid-template-rows` | `gridTemplateRows` | no |
| `height` | `height` | no |
| `justify-content` | `justifyContent` | no |
| `left` | `left` | no |
| `letter-spacing` | `letterSpacing` | yes |
| `line-clamp` | `lineClamp` | no |
| `line-height` | `lineHeight` | yes |
| `list-style-position` | `listStylePosition` | yes |
| `list-style-type` | `listStyleType` | yes |
| `margin-bottom` | `marginBottom` | no |
| `margin-left` | `marginLeft` | no |
| `margin-right` | `marginRight` | no |
| `margin-top` | `marginTop` | no |
| `max-height` | `maxHeight` | no |
| `max-width` | `maxWidth` | no |
| `min-height` | `minHeight` | no |
| `min-width` | `minWidth` | no |
| `mix-blend-mode` | `mixBlendMode` | no |
| `object-fit` | `objectFit` | no |
| `opacity` | `opacity` | no |
| `orphans` | `orphans` | yes |
| `overflow` | `overflow` | no |
| `overflow-wrap` | `overflowWrap` | yes |
| `padding-bottom` | `paddingBottom` | no |
| `padding-left` | `paddingLeft` | no |
| `padding-right` | `paddingRight` | no |
| `padding-top` | `paddingTop` | no |
| `position` | `position` | no |
| `right` | `right` | no |
| `rotate` | `rotate` | no |
| `row-gap` | `rowGap` | no |
| `scale` | `scale` | no |
| `stroke` | `stroke` | yes |
| `stroke-width` | `strokeWidth` | yes |
| `table-layout` | `tableLayout` | no |
| `text-align` | `textAlign` | yes |
| `text-decoration-color` | `textDecorationColor` | no |
| `text-decoration-line` | `textDecorationLine` | no |
| `text-decoration-style` | `textDecorationStyle` | no |
| `text-decoration-thickness` | `textDecorationThickness` | no |
| `text-overflow` | `textOverflow` | no |
| `text-transform` | `textTransform` | yes |
| `top` | `top` | no |
| `translate` | `translate` | no |
| `vertical-align` | `verticalAlign` | no |
| `white-space` | `whiteSpace` | yes |
| `widows` | `widows` | yes |
| `width` | `width` | no |
| `word-break` | `wordBreak` | yes |
| `z-index` | `zIndex` | no |
| `padding` | `padding` | shorthand |
| `margin` | `margin` | shorthand |
| `inset` | `inset` | shorthand |
| `gap` | `gap` | shorthand |
| `border` | `border` | shorthand |
| `border-top` | `borderTop` | shorthand |
| `border-right` | `borderRight` | shorthand |
| `border-bottom` | `borderBottom` | shorthand |
| `border-left` | `borderLeft` | shorthand |
| `border-width` | `borderWidth` | shorthand |
| `border-style` | `borderStyle` | shorthand |
| `border-color` | `borderColor` | shorthand |
| `border-radius` | `borderRadius` | shorthand |
| `flex` | `flex` | shorthand |
| `list-style` | `listStyle` | shorthand |
| `text-decoration` | `textDecoration` | shorthand |
| `background` | `background` | shorthand |

## Page sizes

The CSS Paged Media 3 keywords, upright; `.landscape()` turns them. `PageSize::custom(width, height, unit)` takes any size in px, pt, mm or in, and a `(width, height)` pair is CSS px.

| `PageSize` | CSS keyword | Size | CSS px |
|---|---|---|---|
| `A5` | `A5` | 148 × 210 mm | 559.37 × 793.7 |
| `A4` | `A4` | 210 × 297 mm | 793.7 × 1122.52 |
| `A3` | `A3` | 297 × 420 mm | 1122.52 × 1587.4 |
| `B5` | `B5` | 176 × 250 mm | 665.2 × 944.88 |
| `B4` | `B4` | 250 × 353 mm | 944.88 × 1334.17 |
| `JisB5` | `JIS-B5` | 182 × 257 mm | 687.87 × 971.34 |
| `JisB4` | `JIS-B4` | 257 × 364 mm | 971.34 × 1375.75 |
| `Letter` | `letter` | 8.5 × 11 in | 816 × 1056 |
| `Legal` | `legal` | 8.5 × 14 in | 816 × 1344 |
| `Ledger` | `ledger` | 11 × 17 in | 1056 × 1632 |

## Limits

Going over one is `ERR_TYPESET_LIMIT`, naming it. Each can be set.

| Limit | Default | Set on | Bounds |
|---|---|---|---|
| `max_input_bytes` | 16,777,216 | `Limits` | bytes of JSON input |
| `max_json_values` | 2,000,000 | `Limits` | JSON values (objects, arrays, strings, numbers…) |
| `max_depth` | 128 | `Limits` | levels of nesting; at most 1024 take effect |
| `max_nodes` | 200,000 | `Limits` | nodes in the tree |
| `max_text_bytes` | 16,777,216 | `Limits` | bytes of text in all text nodes |
| `max_image_pixels` | 100,000,000 | `PageOptions` | pixels of all images, decoded (each key counts once) |
| `max_pages` | 1,000 | `PageOptions` | pages a document breaks into |
| `max_output_pixels` | 64,000,000 | `ImageOptions` | pixels of a rendered image, after scaling |

## Checked only when rendering

`validate` reports every other problem. These two need the layout itself:

- more pages than `max_pages` (`ERR_TYPESET_LIMIT`);
- an `#id` link whose target lands on no page, such as a `hidden` element (`ERR_TYPESET_INVALID`).

## Tailwind classes

An add-on over the tree and `style`: every class is shorthand for the CSS properties above, and `style` wins over it. `className` takes Tailwind CSS 4.3.5's classes with its default theme, giving the CSS Tailwind would, in Tailwind's order. Render with `Base::Tailwind`, which adds the resets the classes are written for. The classes come with the `tailwind` feature, on by default; without it a `className` is an error.

## Variants

`sm:`, `md:`, `lg:`, `xl:`, `2xl:`, `print:`, `dark:`, `rtl:`, `ltr:`

Breakpoints (`sm:` to `2xl:`) compare with the page area's width; `print:` always applies; `dark:` applies when the `color_scheme` option is `Dark`; `rtl:` and `ltr:` follow `dir`. Variants combine (`md:rtl:pl-4`). Interaction states and pseudo-elements are refused: see the variants under [Not supported](#not-supported-and-what-to-do-instead).

## Classes

`root-*` families take the values listed. A leading `-` negates where marked (`-mt-2`). Variants work on every class. `!important` is refused.

### Layout

| Class | Values |
|---|---|
| `bottom-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `full`; negative |
| `box-decoration-*` | `slice` |
| `break-after-*` | `all`, `auto`, `avoid`, `avoid-page`, `column`, `left`, `page`, `right` |
| `break-before-*` | `all`, `auto`, `avoid`, `avoid-page`, `column`, `left`, `page`, `right` |
| `break-inside-*` | `auto`, `avoid`, `avoid-column`, `avoid-page` |
| `inset-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `full`; negative |
| `inset-x-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `full`; negative |
| `inset-y-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `full`; negative |
| `left-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `full`; negative |
| `object-*` | `contain`, `cover` |
| `overflow-*` | `hidden`, `visible` |
| `right-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `full`; negative |
| `top-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `full`; negative |
| `z-*` | whole numbers; arbitrary values (`[…]`); `auto`; negative |

Also: `absolute`, `block`, `box-border`, `box-content`, `fixed`, `hidden`, `inline`, `inline-block`, `list-item`, `relative`, `static`

### Sizing

| Class | Values |
|---|---|
| `h-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `fit`, `full`, `max`, `min`, `screen` |
| `max-h-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `fit`, `full`, `max`, `min`, `none`, `screen` |
| `max-w-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `fit`, `full`, `lg`, `max`, `md`, `min`, `none`, `screen`, `sm`, `xl`, `xs`, `2xl`, `2xs`, `3xl`, `3xs`, `4xl`, `5xl`, `6xl`, `7xl` |
| `min-h-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `fit`, `full`, `max`, `min`, `screen` |
| `min-w-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `fit`, `full`, `lg`, `max`, `md`, `min`, `screen`, `sm`, `xl`, `xs`, `2xl`, `2xs`, `3xl`, `3xs`, `4xl`, `5xl`, `6xl`, `7xl` |
| `size-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `fit`, `full`, `max`, `min` |
| `w-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `fit`, `full`, `lg`, `max`, `md`, `min`, `screen`, `sm`, `xl`, `xs`, `2xl`, `2xs`, `3xl`, `3xs`, `4xl`, `5xl`, `6xl`, `7xl` |

### Spacing

| Class | Values |
|---|---|
| `gap-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `gap-x-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `gap-y-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `m-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`); `auto`; negative |
| `mb-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`); `auto`; negative |
| `me-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`); `auto`; negative |
| `ml-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`); `auto`; negative |
| `mr-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`); `auto`; negative |
| `ms-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`); `auto`; negative |
| `mt-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`); `auto`; negative |
| `mx-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`); `auto`; negative |
| `my-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`); `auto`; negative |
| `p-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `pb-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `pe-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `pl-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `pr-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `ps-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `pt-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `px-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `py-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `space-x-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`); negative |
| `space-y-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`); negative |

### Flexbox and grid

| Class | Values |
|---|---|
| `basis-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `auto`, `full`, `lg`, `md`, `sm`, `xl`, `xs`, `2xl`, `2xs`, `3xl`, `3xs`, `4xl`, `5xl`, `6xl`, `7xl` |
| `col-span-*` | whole numbers; arbitrary values (`[…]`); `full` |
| `content-*` | `around`, `between`, `center`, `end`, `evenly`, `normal`, `start`, `stretch` |
| `flex-*` | `flex` alone; whole numbers; arbitrary values (`[…]`); `auto`, `col`, `col-reverse`, `initial`, `none`, `nowrap`, `row`, `row-reverse`, `wrap`, `wrap-reverse` |
| `grid-cols-*` | whole numbers; arbitrary values (`[…]`); `none` |
| `grid-rows-*` | whole numbers; arbitrary values (`[…]`); `none` |
| `grow-*` | `grow` alone; whole numbers; arbitrary values (`[…]`) |
| `items-*` | `baseline`, `center`, `end`, `start`, `stretch` |
| `justify-*` | `around`, `between`, `center`, `end`, `evenly`, `normal`, `start`, `stretch` |
| `row-span-*` | whole numbers; arbitrary values (`[…]`); `full` |
| `self-*` | `auto`, `baseline`, `center`, `end`, `start`, `stretch` |
| `shrink-*` | `shrink` alone; whole numbers; arbitrary values (`[…]`) |

Also: `grid`

### Typography

| Class | Values |
|---|---|
| `align-*` | arbitrary values (`[…]`); `baseline`, `bottom`, `middle`, `sub`, `super`, `text-bottom`, `text-top`, `top` |
| `decoration-*` | whole numbers; theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `auto`, `dashed`, `dotted`, `double`, `from-font`, `inherit`, `solid`, `wavy` |
| `font-*` | arbitrary values (`[…]`); `mono`, `normal`, `sans`, `serif` |
| `leading-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`); `loose`, `none`, `normal`, `relaxed`, `snug`, `tight` |
| `line-clamp-*` | whole numbers; arbitrary values (`[…]`); `none` |
| `text-*` | theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `base`, `center`, `end`, `inherit`, `left`, `lg`, `right`, `sm`, `start`, `xl`, `xs`, `2xl`, `3xl`, `4xl`, `5xl`, `6xl`, `7xl`, `8xl`, `9xl` |
| `tracking-*` | arbitrary values (`[…]`); `normal`, `tight`, `tighter`, `wide`, `wider`, `widest` |
| `whitespace-*` | `break-spaces`, `normal`, `nowrap`, `pre`, `pre-line`, `pre-wrap` |

Also: `break-all`, `break-keep`, `break-normal`, `break-words`, `capitalize`, `italic`, `line-through`, `list-decimal`, `list-disc`, `list-none`, `list-outside`, `lowercase`, `no-underline`, `normal-case`, `not-italic`, `text-justify`, `truncate`, `underline`, `uppercase`

### Backgrounds and gradients

| Class | Values |
|---|---|
| `bg-*` | theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit` |
| `bg-radial-*` | `bg-radial` alone; arbitrary values (`[…]`) |
| `from-*` | theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit` |
| `to-*` | theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit` |
| `via-*` | theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit` |

### Borders

| Class | Values |
|---|---|
| `border-*` | `border` alone; whole numbers; theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `dashed`, `dotted`, `double`, `inherit`, `none`, `solid`, `x`, `y` |
| `border-b-*` | `border-b` alone; whole numbers; theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit` |
| `border-e-*` | `border-e` alone; whole numbers; theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit` |
| `border-l-*` | `border-l` alone; whole numbers; theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit` |
| `border-r-*` | `border-r` alone; whole numbers; theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit` |
| `border-s-*` | `border-s` alone; whole numbers; theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit` |
| `border-t-*` | `border-t` alone; whole numbers; theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit` |
| `border-x-*` | `border-x` alone; whole numbers; theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit` |
| `border-y-*` | `border-y` alone; whole numbers; theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit` |
| `divide-*` | theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `dashed`, `dotted`, `double`, `inherit`, `none`, `solid`, `x`, `y` |
| `divide-x-*` | `divide-x` alone; whole numbers; arbitrary values (`[…]`) |
| `divide-y-*` | `divide-y` alone; whole numbers; arbitrary values (`[…]`) |
| `rounded-*` | `rounded` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-b-*` | `rounded-b` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-bl-*` | `rounded-bl` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-br-*` | `rounded-br` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-e-*` | `rounded-e` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-ee-*` | `rounded-ee` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-es-*` | `rounded-es` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-l-*` | `rounded-l` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-r-*` | `rounded-r` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-s-*` | `rounded-s` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-se-*` | `rounded-se` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-ss-*` | `rounded-ss` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-t-*` | `rounded-t` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-tl-*` | `rounded-tl` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |
| `rounded-tr-*` | `rounded-tr` alone; arbitrary values (`[…]`); `full`, `lg`, `md`, `none`, `sm`, `xl`, `xs`, `2xl`, `3xl`, `4xl` |

### Effects

| Class | Values |
|---|---|
| `mix-blend-*` | `normal`, `screen` |
| `opacity-*` | whole numbers; arbitrary values (`[…]`) |

### Transforms

| Class | Values |
|---|---|
| `rotate-*` | whole numbers; arbitrary values (`[…]`); negative |
| `scale-*` | whole numbers; arbitrary values (`[…]`); negative |
| `scale-x-*` | whole numbers; arbitrary values (`[…]`); negative |
| `scale-y-*` | whole numbers; arbitrary values (`[…]`); negative |
| `translate-x-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `full`; negative |
| `translate-y-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); fractions (`1/2`, `2/3`); arbitrary values (`[…]`); `full`; negative |

### SVG

| Class | Values |
|---|---|
| `fill-*` | theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit`, `none` |
| `stroke-*` | whole numbers; theme colours (`red-500`, `white`, `transparent`, `current`); with `/opacity` (`/50`, `/[0.35]`); arbitrary values (`[…]`); `inherit`, `none` |

### Tables

| Class | Values |
|---|---|
| `border-spacing-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `border-spacing-x-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |
| `border-spacing-y-*` | spacing scale (`4` = 1rem, any multiple of 0.25; `px` = 1px); arbitrary values (`[…]`) |

Also: `border-collapse`, `border-separate`, `table`, `table-auto`, `table-cell`, `table-fixed`, `table-footer-group`, `table-header-group`, `table-row`, `table-row-group`


## Not supported, and what to do instead

Each refusal carries the hint below. `*` stands for any text.

### Tags

| Refused | Instead |
|---|---|
| `form`, `input`, `button`, `label`, `select`, `option`, `textarea`, `fieldset`, `legend`, `output`, `progress`, `meter`, `datalist` | Pages are not interactive: draw a field as a `div` with a border (`rounded border px-3 py-2`) and its label as text. |
| `caption` | Table captions are not supported yet: put the caption in a block above the table. |
| `col`, `colgroup` | Table columns are not supported yet: size the cells of the first row (`w-*`), with `table-fixed` to keep those widths. |
| `dl`, `dt`, `dd` | Use `div`s: a `grid grid-cols-[auto_1fr] gap-x-4` holds terms and descriptions. |
| `abbr`, `cite`, `q`, `kbd`, `samp`, `var`, `dfn`, `time`, `data`, `bdi`, `bdo`, `wbr`, `ins`, `del`, `label` | Use `span` with classes: `font-mono` for code-like text, `italic`, `underline`, `line-through`. |
| `canvas`, `video`, `audio`, `iframe`, `object`, `embed`, `picture`, `source` | Use `img` with the picture's bytes or key: pages hold still images only. |
| `details`, `summary`, `dialog`, `menu`, `template`, `slot`, `script`, `style`, `link`, `meta`, `head`, `body`, `html` | Send only the content to draw: a tree of `div`, `p`, `span` and the other supported tags. Styles go in `className` or `style`. |

### Attributes

| Refused | Instead |
|---|---|
| `class` | Use `className`. |
| `rowSpan`, `rowspan` | Row spans are not supported yet: split the cell, or use a grid. |
| `onClick`, `on*`, `tabIndex`, `tabindex`, `role`, `aria-*`, `data-*`, `key`, `ref`, `title`, `alt`, `target`, `rel` | Remove it: pages are not interactive, and only `className`, `style`, `id`, `dir`, `lang`, `children` and the element's own attributes (`href`, `src`, `colSpan`) are read. |

### Classes

| Refused | Instead |
|---|---|
| `float-*`, `clear-*` | Floats are not supported: lay things side by side with `flex` (`flex justify-between`, or `ml-auto` on the item to push it right). |
| `shadow`, `shadow-*`, `inset-shadow-*`, `drop-shadow`, `drop-shadow-*`, `text-shadow-*` | Shadows are not supported yet (2D-Engine has no blur): use a border, such as `border border-slate-200`. |
| `blur`, `blur-*`, `backdrop-*`, `filter`, `filter-*`, `brightness-*`, `contrast-*`, `grayscale`, `grayscale-*`, `hue-rotate-*`, `-hue-rotate-*`, `invert`, `invert-*`, `saturate-*`, `sepia`, `sepia-*` | Filters are not supported: use the colour you want directly. |
| `inline-flex`, `inline-grid` | Use `flex` or `grid` on a block, or wrap the content in an `inline-block`. |
| `inline-table`, `table-caption`, `table-column`, `table-column-group` | Use `table` (or the `table` tag) with rows of cells; put a caption in a block above the table. |
| `sticky` | Pages do not scroll: use `relative`, or `fixed` to repeat a box on every page. |
| `overflow-auto`, `overflow-scroll`, `overflow-clip`, `overflow-x-*`, `overflow-y-*`, `overscroll-*` | Nothing scrolls on a page: use `overflow-hidden` to clip, or `overflow-visible`. |
| `animate-*`, `transition`, `transition-*`, `duration-*`, `ease-*`, `delay-*` | Pages are static: remove it. |
| `cursor-*`, `select-*`, `pointer-events-*`, `touch-*`, `scroll-*`, `snap-*`, `resize`, `resize-*`, `appearance-*`, `caret-*`, `accent-*`, `will-change-*`, `field-sizing-*`, `scheme-*`, `forced-color-adjust-*` | It has no effect on a page: remove it. |
| `grid-flow-*`, `col-start-*`, `col-end-*`, `row-start-*`, `row-end-*`, `col-auto`, `row-auto`, `col-[*`, `row-[*`, `auto-cols-*`, `auto-rows-*`, `justify-items-*`, `justify-self-*`, `place-*` | Grid items fill the cells in source order: put the children in the order they should appear, with `col-span-*` and `row-span-*` to span. |
| `order-*`, `-order-*` | Put the children in the order they should appear. |
| `aspect-*` | Give the box both a width and a height (`w-*` and `h-*`). |
| `ring`, `ring-*`, `inset-ring`, `inset-ring-*`, `outline`, `outline-*` | Use a border: `border-2 border-sky-500`, or `outline`-like with a wrapping `div` and padding. |
| `bg-conic`, `bg-conic-*`, `-bg-conic-*` | Use `bg-radial` or `bg-linear-to-*`. |
| `bg-linear-0*`, `bg-linear-1*`, `bg-linear-2*`, `bg-linear-3*`, `bg-linear-4*`, `bg-linear-5*`, `bg-linear-6*`, `bg-linear-7*`, `bg-linear-8*`, `bg-linear-9*`, `bg-linear-[*`, `-bg-linear-*` | Use `bg-linear-to-*` with a side or corner, such as `bg-linear-to-br`. |
| `bg-[url(*`, `bg-[image:*`, `bg-cover`, `bg-contain`, `bg-auto`, `bg-center`, `bg-top*`, `bg-bottom*`, `bg-left*`, `bg-right*`, `bg-repeat*`, `bg-no-repeat`, `bg-fixed`, `bg-local`, `bg-scroll`, `bg-origin-*`, `bg-clip-*`, `bg-size-*`, `bg-position-*` | Background images are not supported: put an `img` behind the content (`absolute inset-0 h-full w-full object-cover`). |
| `container` | Use `mx-auto max-w-*`, such as `mx-auto max-w-3xl`. |
| `columns-*` | Use `grid grid-cols-*`. |
| `underline-offset-*`, `-underline-offset-*` | Not supported yet: the underline sits where the font puts it. |
| `indent-*`, `-indent-*` | Indent with padding (`pl-*`) on the paragraph instead. |
| `list-inside`, `list-image-*`, `list-[*` | Markers hang outside the item: use `list-disc`, `list-decimal` or `list-none` with `pl-*` on the list, or the `listStyleType` style property for letters and roman numerals. |
| `skew-*`, `-skew-*`, `rotate-x-*`, `rotate-y-*`, `rotate-z-*`, `-rotate-x-*`, `-rotate-y-*`, `-rotate-z-*`, `perspective-*`, `transform-3d`, `transform-flat`, `backface-*`, `translate-z-*`, `-translate-z-*`, `scale-z-*`, `scale-3d`, `translate-3d` | Transforms are 2D: `rotate-*`, `scale-*` and `translate-*`. |
| `origin-*` | Not supported yet: transforms turn and scale about the box's centre. |
| `transform`, `transform-none`, `transform-gpu`, `transform-cpu` | Not needed: `rotate-*`, `scale-*` and `translate-*` apply on their own. Remove it. |
| `bg-blend-*` | Only normal blending, until 2D-Engine has blend modes. |
| `*-dvh`, `*-svh`, `*-lvh`, `*-dvw`, `*-svw`, `*-lvw` | Use `h-screen` or `w-screen` (the page's height or width), or `h-full`. |
| `*-lh` | Use a length, such as `h-6`. |
| `font-stretch-*` | Not supported: add a condensed or expanded font and name it with `font-[…]`. |
| `text-wrap`, `text-nowrap`, `text-balance`, `text-pretty` | Text wraps by default; `whitespace-nowrap` keeps it on one line. |
| `wrap-break-word`, `wrap-anywhere`, `wrap-normal` | Use `break-words`. |
| `*-safe` | Use the plain value, such as `justify-center`. |
| `*[*ch]`, `*[*ex]`, `*[*cqw]`, `*[*cqh]`, `*[*cap]`, `*[*ic]`, `*[*lh]` | Use px, rem, em, % or the theme's scale. |
| `*[calc(*`, `*[min(*`, `*[max(*`, `*[clamp(*`, `*[var(*` | Use a fixed value, or let `flex` or `grid` size it. |
| `box-decoration-clone` | Not supported: `box-decoration-slice` is the default and the only mode. |
| `object-fill`, `object-none`, `object-scale-down`, `object-top*`, `object-bottom*`, `object-left*`, `object-right*`, `object-center` | Use `object-contain` or `object-cover`; images are centred. |
| `sr-only`, `not-sr-only` | Text is drawn or it is not: leave it out of the tree, or use `hidden`. |
| `content-none`, `content-[*` | Pseudo-elements are not drawn: add a real element to the tree. |
| `isolate`, `isolation-auto` | Not needed: positioned boxes with `z-*` already make their own stacking context. |
| `tabular-nums`, `proportional-nums`, `lining-nums`, `oldstyle-nums`, `slashed-zero`, `ordinal`, `diagonal-fractions`, `stacked-fractions`, `normal-nums` | Not supported yet: numbers use the font's default figures. |
| `space-x-reverse`, `space-y-reverse`, `divide-x-reverse`, `divide-y-reverse` | Not supported: put the children in reverse order instead. |
| `hyphens-*` | Not supported yet: lines break between words, or anywhere with `break-words`. |
| `truncate-*` | Use `truncate` or `line-clamp-*`. |

### Variants

| Refused | Instead |
|---|---|
| `hover:`, `focus:`, `focus-*:`, `active:`, `visited:`, `target:`, `disabled:`, `enabled:`, `checked:`, `indeterminate:`, `default:`, `required:`, `optional:`, `valid:`, `invalid:`, `user-*:`, `in-range:`, `out-of-range:`, `placeholder-shown:`, `autofill:`, `read-only:`, `open:`, `inert:`, `group-*:`, `peer-*:`, `has-*:`, `in-*:`, `not-*:`, `aria-*:`, `data-*:`, `motion-*:`, `pointer-*:`, `any-pointer-*:`, `forced-colors:`, `inverted-colors:`, `contrast-*:`, `noscript:`, `details-content:` | Pages are not interactive: drop the variant, or keep the plain class if it should always apply. |
| `before:`, `after:`, `placeholder:`, `marker:`, `selection:`, `first-line:`, `first-letter:`, `file:`, `backdrop:` | Pseudo-elements are not drawn: add a real element to the tree. |
| `first:`, `last:`, `only:`, `odd:`, `even:`, `first-of-type:`, `last-of-type:`, `only-of-type:`, `empty:`, `nth-*:`, `nth-last-*:`, `nth-of-type-*:`, `nth-last-of-type-*:` | Not supported yet: put the class on the specific children. |
| `min-*:`, `max-*:`, `@*:`, `supports-*:`, `not-supports-*:`, `landscape:`, `portrait:`, `starting:` | Use `sm:` to `2xl:` (minimum widths, compared with the page's width), `print:`, `rtl:` or `ltr:`. |
| `[*:`, any other | Arbitrary and child variants are not supported: put the classes on the elements themselves. |

### `style` properties

| Refused | Instead |
|---|---|
| `float`, `clear` | Floats are not supported: lay things side by side with `flex` (`flex justify-between`, or `ml-auto` on the item to push it right). |
| `box-shadow`, `text-shadow` | Shadows are not supported yet (2D-Engine has no blur): use a border, such as `border border-slate-200`. |
| `filter`, `backdrop-filter`, `-webkit-backdrop-filter` | Filters are not supported: use the colour you want directly. |
| `transition*`, `animation*` | Pages are static: remove it. |
| `cursor`, `user-select`, `pointer-events`, `touch-action`, `resize`, `scroll-*`, `appearance`, `caret-color`, `accent-color`, `will-change` | It has no effect on a page: remove it. |
| `grid-column-start`, `grid-column-end`, `grid-row-start`, `grid-row-end`, `grid-area`, `grid-auto-flow`, `grid-template-areas`, `justify-items`, `justify-self`, `place-*` | Grid items fill the cells in source order: put the children in the order they should appear, with `col-span-*` and `row-span-*` to span. |
| `order` | Put the children in the order they should appear. |
| `aspect-ratio` | Give the box both a width and a height. |
| `outline*` | Use a border: `border-2 border-sky-500`, or `outline`-like with a wrapping `div` and padding. |
| `columns`, `column-*` | Use `display: grid` with `gridTemplateColumns`. |
| `list-style-position`, `list-style-image` | Markers hang outside the item (`outside`, with `paddingLeft` on the list for room) and are text or drawn shapes: use `listStyleType`. |
| `text-indent` | Indent with `paddingLeft` on the paragraph instead. |
| `text-underline-offset` | Not supported yet: the underline sits where the font puts it. |
| `background-blend-mode` | Only normal blending, until 2D-Engine has blend modes. |
| `perspective*`, `transform-style`, `backface-visibility` | Transforms are 2D: `rotate-*`, `scale-*` and `translate-*`. |
| `transform-origin` | Not supported yet: transforms turn and scale about the box's centre. |
| `box-decoration-break` | Not supported: `slice` is the default and the only mode. |
| `isolation` | Not needed: positioned boxes with `zIndex` already make their own stacking context. |
| `font-variant-numeric`, `font-feature-settings` | Not supported yet: numbers use the font's default figures. |
| `background-size`, `background-position*`, `background-repeat`, `background-attachment`, `background-origin`, `background-clip` | Background images are not supported: put an `img` behind the content (`absolute inset-0 h-full w-full object-cover`). |
| `content` | Pseudo-elements are not drawn: add a real element to the tree. |
| `hyphens` | Not supported yet: lines break between words, or anywhere with `overflowWrap: "anywhere"`. |

### Refused at layout

| Refused | Instead |
|---|---|
| `mix-blend-*`, `mix-blend-mode` | Only normal blending, until 2D-Engine has blend modes. |
| `align-top`, `align-bottom` | Not supported yet on inline boxes: use `align-middle`, or `flex items-start` / `items-end` on the parent. |
| `align-text-top`, `align-text-bottom` | On text, use `align-super`, `align-sub` or a length such as `align-[4px]`; on images and inline blocks they work. |
| `nested align-middle` | Put `align-middle` on the outermost inline box only. |
| `lang on an inline element` | Set `lang` on a block: a paragraph has one language until otf-fonts takes one per span. |
| `dir on an inline element` | Set `dir` on a block: bidi isolation inside a paragraph is not supported. |
| `misplaced table content` | Put cells in rows (`tr`/`table-row`) and rows in the table or a row group: Typeset makes no anonymous table boxes, except a `tbody` for rows directly in a `table`. |
| `dashed or dotted collapsed borders` | Use `border-separate`, or solid or double borders, in a collapsing table. |
