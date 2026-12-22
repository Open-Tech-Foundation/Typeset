# otf-typeset-style

Typeset styling: base styles, CSS `style` objects and computed styles, with Tailwind v4's classes and theme as an optional layer.

```rust
use otf_typeset_style::{Base, Length, Media, Theme, compute};
use otf_typeset_tree::Tree;

fn main() -> Result<(), otf_typeset_tree::Error> {
    let tree = Tree::from_json(br#"{"type": "h1", "style": {"padding": 32}}"#)?;
    let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(794.0, 1123.0))?;
    let h1 = styles.get(0).unwrap();
    assert_eq!(h1.padding_top, Length::Px(32.0));
    assert_eq!(h1.font_size, Length::Px(32.0)); // 2em, as in a browser
    Ok(())
}
```

`Base::Browser` gives tags the HTML spec's built-in styles; `Base::Tailwind`
adds Tailwind's preflight. The `tailwind` feature (on by default) adds
`className`: Tailwind 4.3.5's classes, checked against a fixture of the CSS
Tailwind generates, and its default theme. Anything unsupported is an error,
never dropped.

Part of [Typeset](https://github.com/Open-Tech-Foundation/Typeset), an [Open Tech Foundation](https://opentechf.org/) project. Licensed under Apache-2.0.
