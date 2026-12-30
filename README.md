<div align="center">

# Typeset

***JSX and CSS to PDF, SVG and images, Tailwind included: pure Rust, built for untrusted input***

[crates.io](https://crates.io/crates/otf-typeset) | [Docs](https://docs.rs/otf-typeset) | [Plan](https://github.com/Open-Tech-Foundation/Typeset/blob/main/docs/PLAN.md)

</div>

<div align="right">

*An [Open Tech Foundation](https://opentechf.org/) project*

</div>

> You describe a page as a tree of HTML tags, styled with CSS properties
> (`style` objects) or Tailwind classes. Typeset lays it out the way a browser
> would, breaks it into pages, and draws it. The tree comes as JSON (what a JSX
> runtime produces) or is built in Rust.

```rust,no_run
use otf_typeset::{ImageOptions, Resources, SvgOptions, Tree, render_image, render_svg};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Your fonts set the text; the bundled Noto Sans only fills gaps.
    let mut resources = Resources::new();
    resources.add_font(std::fs::read("Inter.ttf")?)?;

    let card = Tree::from_json(br##"{"type": "div",
        "style": {"display": "flex", "flexDirection": "column", "justifyContent": "space-between",
                  "boxSizing": "border-box", "height": "100%", "padding": 64, "color": "white",
                  "backgroundImage": "linear-gradient(to bottom right, #4f39f6, #8200db)"},
        "children": [
          {"type": "p", "style": {"margin": 0, "fontSize": 24, "letterSpacing": 1},
           "children": [{"type": "#text", "text": "Open Tech Foundation"}]},
          {"type": "h1", "style": {"margin": 0, "fontSize": 72},
           "children": [{"type": "#text", "text": "Hello, Typeset"}]}]}"##)?;

    // A 1200 × 630 social card, as PNG and as SVG.
    let png = render_image(&card, &resources, &ImageOptions::new((1200.0, 630.0)))?;
    std::fs::write("card.png", png)?;
    let svg = render_svg(&card, &resources, &SvgOptions::new((1200.0, 630.0)))?;
    std::fs::write("card.svg", svg)?;
    Ok(())
}
```

Prefer Tailwind? The same tree takes its classes in `className`, over
Tailwind's own resets:

```rust,ignore
let card = Tree::from_json(br##"{"type": "div",
    "className": "flex h-full flex-col justify-between bg-indigo-600 p-16 text-white",
    "children": [{"type": "h1", "className": "text-7xl font-bold",
                  "children": [{"type": "#text", "text": "Hello, Typeset"}]}]}"##)?;
let options = ImageOptions::new((1200.0, 630.0)).base(Base::Tailwind);
```

`render_pdf` takes the same tree and lays it out on as many pages as it
needs, with headers and footers, page numbers, links and bookmarks. The PDF
is tagged for screen readers, and can be held to PDF/UA-1 and PDF/A.

> [!NOTE]
> **Pre-1.0.** The API can change between minor versions; see the
> [changelog](https://github.com/Open-Tech-Foundation/Typeset/blob/main/CHANGELOG.md).

## Why Typeset

| Need | How Typeset meets it |
| --- | --- |
| 🎨 **Write it like the web** | HTML tags with the defaults browsers give them, and CSS properties in `style` objects; layout matches what Chrome and Firefox draw. |
| 🌬️ **Tailwind, if you want it** | Tailwind 4.3.5 classes, checked class by class against the CSS Tailwind itself generates; a feature you can leave out. |
| 📄 **Real documents, not just cards** | Pagination designed in from the start: lines, table rows and blocks break across pages, with orphans, widows and `break-*`. |
| 🦀 **Pure Rust** | No browser, no Node, no C libraries; fonts, images, drawing and PDF all come from the Open Tech Foundation's own crates. |
| 🔒 **Safe on hostile input** | `unsafe` is forbidden; limits on input size, depth, nodes, pages and pixels; every target is fuzzed, and most of what the fuzzer makes gets as far as rendering; a `CancelToken` stops a render from another thread. |
| 🚫 **Nothing silently dropped** | An unsupported class or feature is an error that names it and the node, e.g. `ERR_TREEFRAME_UNSUPPORTED: class "float-left" at div > p[2]`. |
| 🔁 **Deterministic** | The same input writes the same bytes, in every format. |

## Compared with other libraries

| | **Typeset** | Satori | react-pdf |
| --- | --- | --- | --- |
| **Runs in** | Rust, as a library | [Browser, Node.js and Web Workers](https://github.com/vercel/satori#runtime-support) | [Browser and server](https://react-pdf.org/) |
| **Output** | PDF, SVG, PNG, JPEG, WebP, AVIF | [SVG](https://github.com/vercel/satori#overview) (PNG through Sharp) | [PDF](https://react-pdf.org/) |
| **Styling** | `style` objects and Tailwind classes | [`style` objects](https://github.com/vercel/satori#use-without-jsx) and [`<style>` stylesheets](https://github.com/vercel/satori#stylesheets) | [`StyleSheet` and `style` objects](https://react-pdf.org/styling#stylesheet-api) |
| **Layout** | Block, inline, flex, grid, tables | [Flexbox, grid and block](https://github.com/vercel/satori#css) | [Flexbox](https://react-pdf.org/styling#valid-css-properties) |
| **Tables** | `table`, both border models, `colspan`, `rowspan`, `caption` | [`display: table` throws](https://github.com/vercel/satori#css) | [`display` is `flex` or `none`](https://react-pdf.org/styling#valid-css-properties) |
| **Pages** | Breaks, repeated table heads, page numbers | — | [Automatic page wrapping](https://react-pdf.org/docs/v4/advanced/page-wrapping) |

Each Satori and react-pdf entry links to the part of its own documentation
it comes from; — means that documentation does not cover it.

### Speed

<!-- bench:start (written by `tsr bench`; do not edit) -->
| Template | Library | Median time | Pages | File |
| --- | --- | ---: | ---: | ---: |
| Social card, 1200 × 630 | **Typeset** | 68.2 ms | 1 | 44 kB |
|  | Takumi 2.23.2 | 2.85 ms | 1 | 33 kB |
|  | Satori 0.67.1 + resvg-js 2.6.2 | 19.7 ms | 1 | 36 kB |
| Invoice, 1 page | **Typeset** | 8.65 ms | 1 | 12 kB |
|  | takumi-pdf 0.22.2 | 8.73 ms | 1 | 12 kB |
|  | react-pdf 4.9.2 | 21.7 ms | 1 | 11 kB |
| Statement, 1,200 rows | **Typeset** | 473 ms | 33 | 234 kB |
|  | takumi-pdf 0.22.2 | 419 ms | 33 | 155 kB |
|  | react-pdf 4.9.2 | 4,040 ms | 32 | 145 kB |

Measured 2026-12-23 on Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz, Node v26.15.0.
<!-- bench:end -->

The same template in every library, from its tree to the encoded file, each
in a process of its own, with its default settings and fonts loaded once
beforehand. Typeset is called from Rust and its time includes reading the tree
from JSON; the others are called from Node.
[bench/](https://github.com/Open-Tech-Foundation/Typeset/tree/main/bench) has
the templates and the script; run it yourself with `tsr bench`. Most of the
card's time is PNG compression, in otf-pixels.

## What it does

| Area | |
| --- | --- |
| 📐 **Layout** | Block flow with collapsing margins; inline text with real shaping, bidi and line breaking; flexbox; grid; tables (both border models, `colspan`, `rowspan`, captions); `relative`, `absolute` and `fixed` positioning and `z-index`; left to right and right to left (`dir`, `rtl:`) |
| 📄 **Pages** | A3 to ledger in the CSS page-size keywords, or any size in px, pt, mm or inches, portrait or landscape; breaks between lines (orphans, widows), table rows and blocks; `break-before`, `-after` and `-inside`; `thead` and `tfoot` repeat; `fixed` headers and footers on every sheet; `<PageNumber/>` and `<PageCount/>` |
| 🎨 **Style** | `style` objects of CSS properties over base styles: plain HTML's, list markers included, or Tailwind's preflight |
| 🌬️ **Tailwind** | 4.3.5 utilities with breakpoints, `dark:` (the `color_scheme` option), arbitrary values and theme overrides (`@theme`) |
| 🖌️ **Drawing** | Borders (solid, dashed, dotted, double), rounded corners, box, text and drop shadows, rings, linear, radial and conic gradients (no conic ones in PDF), masks, blend modes, opacity, transforms, text decorations, images with `object-fit`, and inline SVG (every Lucide icon renders) |
| 🔗 **PDF** | Fonts subset-embedded, text searchable and copyable; `https:`, `mailto:` and `tel:` links and `#id` jumps; bookmarks from h1–h6; title, author, subject, keywords and language |
| 🖼️ **SVG and images** | SVG 1.1 with text as outlines, so it needs no font; PNG, JPEG, WebP or AVIF through [otf-pixels](https://crates.io/crates/otf-pixels) |

## Built for

[**ES-Runtime**](https://github.com/Open-Tech-Foundation/ES-Runtime), the Open
Tech Foundation's server JavaScript runtime (planned): a JSX runtime that
builds the tree, and a `runtime:` module with `renderPdf` and `renderImage`
that run off the isolate thread.

## Install

```sh
cargo add otf-typeset
```

Every output is on by default; for a smaller build, use
`default-features = false` and enable only what you need.

| Feature | Adds |
| --- | --- |
| `tailwind` | Tailwind's classes in `className`, and its default theme; without it a `className` is an error |
| `pdf` | `render_pdf`, through [otf-pdf](https://crates.io/crates/otf-pdf) |
| `svg` | `render_svg`, through [otf-2d-engine-svg](https://crates.io/crates/otf-2d-engine-svg) |
| `raster` | `render_image` and images in documents, through [otf-2d-engine-cpu](https://crates.io/crates/otf-2d-engine-cpu) and [otf-pixels](https://crates.io/crates/otf-pixels) |
| `bundled-fonts` | Noto Sans and 235 symbols compiled in (about 0.9 MB), through [otf-fonts-bundled](https://crates.io/crates/otf-fonts-bundled) |

Without any feature, `render_scenes` still gives each page as a 2D-Engine
scene for callers that draw it themselves.

Typeset never reads system fonts. The fonts you add always win: with
`bundled-fonts`, Noto Sans sets text only when you add no font, and draws
the characters your fonts lack, even where a `font-family` names "Noto
Sans". Turn it off at run time with `resources.fonts.set_bundled(false)`.

### Requirements

| | |
| --- | --- |
| **Rust** | 1.98.1 or newer |
| **CPU, x86** | x86-64-v3, which has AVX2: Intel Core from 2013 (Haswell), AMD from 2015 (Excavator, and every Ryzen). Many Pentium, Celeron and Atom chips made since lack it |
| **CPU, ARM** | Any 64-bit ARM |

Older CPUs are not supported, and nothing checks for one. A virtual machine can
hide AVX2 from its guest; giving it the host's CPU type shows it. Build programs
for x86 with `RUSTFLAGS="-C target-cpu=x86-64-v3"`; they stop with an illegal
instruction on an older CPU, so tell their users.

## Crates

| Crate | Role |
| --- | --- |
| [`otf-typeset`](https://crates.io/crates/otf-typeset) | **Start here.** `render_pdf`, `render_image`, `render_svg`, `render_scenes` |
| [`otf-treeframe-*`](https://github.com/Open-Tech-Foundation/TreeFrame) | The tree, styles, layout and painting under it, for a program that needs no pages or PDF |

## Documentation

| Doc | Purpose |
| --- | --- |
| [SUPPORTED.md](https://github.com/Open-Tech-Foundation/Typeset/blob/main/docs/SUPPORTED.md) | Every tag, `style` property, Tailwind class and variant, page size and limit, and what to use instead of what is not supported; generated from the engine. Also as [JSON](https://github.com/Open-Tech-Foundation/Typeset/blob/main/docs/supported.json), with a [JSON Schema](https://github.com/Open-Tech-Foundation/Typeset/blob/main/docs/tree.schema.json) for the input tree |
| [PLAN.md](https://github.com/Open-Tech-Foundation/Typeset/blob/main/docs/PLAN.md) | Decisions, the input model, supported classes, layout and pagination, tasks |
| [CHANGELOG.md](https://github.com/Open-Tech-Foundation/Typeset/blob/main/CHANGELOG.md) | What changed, per release |

## Develop

```sh
tsr ci              # fmt, clippy, tests, docs, README checks
tsr test:css        # the build without Tailwind
tsr deny            # licences, advisories, duplicate crates
tsr reference:tailwind  # every class listed is one the pinned Tailwind has
tsr verapdf         # check PDF/UA and PDF/A output with veraPDF
tsr reference       # regenerate docs/SUPPORTED.md, supported.json, tree.schema.json
tsr svg:check       # SVG output validates and matches the PNG goldens in Chrome
tsr bench           # time Typeset, react-pdf, Satori and Takumi (Node, a quiet machine)
tsr fuzz            # a short run of every fuzz target (nightly + cargo-fuzz)
```

Tasks are defined in `tasks.toml` and run with [tsr](https://tsr.opentechf.org).
Golden images are rewritten with `OTF_BLESS=1 cargo test`; look at every
changed image before committing it.

## License

Apache-2.0 — see [LICENSE](https://github.com/Open-Tech-Foundation/Typeset/blob/main/LICENSE) and [NOTICE](https://github.com/Open-Tech-Foundation/Typeset/blob/main/NOTICE).

The `bundled-fonts` feature (on by default) compiles in Noto Sans and
subsets of Noto Sans Symbols, Symbols 2 and Math, under the
[SIL Open Font License 1.1](https://openfontlicense.org/). A binary built
with it ships those fonts: include the licence text, which
[otf-fonts-bundled](https://crates.io/crates/otf-fonts-bundled) carries in
`fonts/OFL.txt`.
