//! The cascade: from a tree's classes and `style` objects to each node's
//! computed style.
//!
//! For each node, in this order, later winning:
//! 1. what it inherits from its parent (the root inherits from a page whose
//!    font is the theme's sans font at 16 px with a line height of 1.5, as
//!    Tailwind's preflight sets on `html`),
//! 2. its tag's defaults (Tailwind's preflight on top of the browser's),
//! 3. rules its parent's classes set on it (`space-*`, `divide-*`; on every
//!    child but the last),
//! 4. its own classes, in the order Tailwind's CSS would have them,
//! 5. its `style` object.
//!
//! Then values are resolved: `em`, `%` font sizes, `vw` and `vh` become px,
//! `currentcolor` and `inherit` take their colours, `bolder` and `lighter`
//! their weights.

use std::collections::HashMap;
use std::sync::Arc;

use otf_typeset_tree::{
    Dir, Element, Error, Node, NodePath, Segment, StyleValue, Tag, Text, Tree, Vector,
};

use crate::properties::{self, ComputedStyle, Declaration};
use crate::theme::Theme;
use crate::utilities::{self, Deferred, Effect, GradientKind, Stop, Target, Utility, Variant};
use crate::values::{self, *};

/// What breakpoint variants and `vw`/`vh` are measured against: the page's or
/// image's size, in CSS px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Media {
    /// The width: `md:` applies when it is at least `--breakpoint-md`.
    pub width: f32,
    /// The height.
    pub height: f32,
}

impl Media {
    /// A page or image of this size, in CSS px.
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// The computed styles of a tree's nodes.
///
/// There is one for every node except text, in document order (a node, then
/// its children); text takes its parent's inherited properties.
#[derive(Clone, Debug, PartialEq)]
pub struct Styles {
    styles: Vec<ComputedStyle>,
    langs: Vec<Option<Arc<str>>>,
}

impl Styles {
    /// The `index`-th non-text node's language: its `lang`, or its
    /// nearest ancestor's.
    pub fn lang(&self, index: usize) -> Option<&str> {
        self.langs.get(index).and_then(Option::as_deref)
    }

    /// The `index`-th non-text node's style, in document order.
    pub fn get(&self, index: usize) -> Option<&ComputedStyle> {
        self.styles.get(index)
    }

    /// The number of styles: the tree's non-text nodes.
    pub fn len(&self) -> usize {
        self.styles.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.styles.is_empty()
    }

    /// The styles, in document order.
    pub fn iter(&self) -> impl Iterator<Item = &ComputedStyle> {
        self.styles.iter()
    }
}

/// Computes the style of every node of `tree`.
///
/// ```
/// use otf_typeset_style::{compute, Media, Theme};
/// use otf_typeset_tree::Tree;
///
/// let tree = Tree::from_json(br##"{"type": "p", "className": "text-sm font-bold",
///     "children": [{"type": "#text", "text": "Hi"}]}"##)?;
/// let styles = compute(&tree, &Theme::new(), Media::new(794.0, 1123.0))?;
/// let p = styles.get(0).unwrap();
/// assert_eq!(p.font_size, otf_typeset_style::Length::Px(14.0));
/// # Ok::<(), otf_typeset_tree::Error>(())
/// ```
///
/// # Errors
///
/// `ERR_TYPESET_UNSUPPORTED` for a class, variant or `style` property Typeset
/// does not have, and `ERR_TYPESET_INVALID` for a value it cannot read, each
/// with the node's path.
pub fn compute(tree: &Tree, theme: &Theme, media: Media) -> Result<Styles, Error> {
    run(tree, theme, media, None)
}

/// Every problem [`compute`] would stop at, in the order it meets them:
/// document order, and within an element its SVG attributes, its classes
/// as written, then its `style` properties. [`compute`]'s error, if it has
/// one, is the first. Empty when `compute` succeeds.
///
/// ```
/// use otf_typeset_style::{Media, Theme, check};
/// use otf_typeset_tree::Tree;
///
/// let tree = Tree::from_json(br##"{"type": "div", "className": "float-left p-4 shadow-md",
///     "children": [{"type": "p", "style": {"cursor": "pointer"}}]}"##)?;
/// let problems = check(&tree, &Theme::new(), Media::new(794.0, 1123.0));
/// let subjects: Vec<_> = problems.iter().filter_map(|e| e.subject()).collect();
/// assert_eq!(subjects, ["float-left", "shadow-md", "cursor"]);
/// assert!(problems.iter().all(|e| e.hint().is_some()));
/// # Ok::<(), otf_typeset_tree::Error>(())
/// ```
pub fn check(tree: &Tree, theme: &Theme, media: Media) -> Vec<Error> {
    compute_checked(tree, theme, media).1
}

/// [`check`], with the styles computed without what failed: each class or
/// property at fault left out. `None` when nothing can be computed (the
/// theme's own page style is bad). For checking what comes after styling
/// as well, in one pass.
pub fn compute_checked(tree: &Tree, theme: &Theme, media: Media) -> (Option<Styles>, Vec<Error>) {
    let mut problems = Vec::new();
    // Collecting, the run records each problem and goes on without the
    // class or property at fault; it only stops where nothing can follow.
    match run(tree, theme, media, Some(&mut problems)) {
        Ok(styles) => (Some(styles), problems),
        Err(e) => {
            problems.push(e);
            (None, problems)
        }
    }
}

/// [`compute`], or with `problems` [`check`]: the same steps either way, so
/// the first problem collected is the error `compute` returns.
fn run(
    tree: &Tree,
    theme: &Theme,
    media: Media,
    problems: Option<&mut Vec<Error>>,
) -> Result<Styles, Error> {
    let mut cascade = Cascade {
        theme,
        media,
        classes: HashMap::new(),
        breakpoints: HashMap::new(),
        problems,
    };
    let page = page_style(theme)?;
    let mut styles = Vec::new();
    let mut path = NodePath::new();

    struct Frame<'t> {
        /// The element's resolved style, its children's parent.
        style: ComputedStyle,
        /// Its `dir` directionality is right to left (for `rtl:`).
        rtl: bool,
        /// Its language.
        lang: Option<Arc<str>>,
        /// The rules its classes set on its children.
        child_ops: Vec<Op>,
        children: &'t [Node],
        next: usize,
        /// Index of the last non-text child: it gets no child rules.
        last: Option<usize>,
        /// How many children of each name came before, for paths.
        counts: HashMap<&'static str, usize>,
    }

    let mut langs = Vec::new();
    let root = tree.root();
    path.push(Segment::root(root.name()).with_id(root.id()));
    let (rtl, lang) = dir_and_lang(root, false, None);
    let (style, child_ops) = cascade.node(root, &page, &[], &path, rtl)?;
    let mut stack = Vec::new();
    if let Some(style) = style {
        langs.push(lang.clone());
        if let Node::Element(element) = root {
            stack.push(Frame {
                style: style.clone(),
                rtl,
                lang,
                child_ops,
                children: &element.children,
                next: 0,
                last: last_non_text(&element.children),
                counts: HashMap::new(),
            });
        }
        styles.push(style);
    }
    while let Some(frame) = stack.last_mut() {
        let Some(node) = frame.children.get(frame.next) else {
            stack.pop();
            path.pop();
            continue;
        };
        let index = frame.next;
        frame.next += 1;
        let count = frame.counts.entry(node.name()).or_insert(0);
        *count += 1;
        let segment = Segment::child(node.name(), *count).with_id(node.id());
        let ops: &[Op] = if frame.last == Some(index) {
            &[]
        } else {
            &frame.child_ops
        };
        path.push(segment);
        let (rtl, lang) = dir_and_lang(node, frame.rtl, frame.lang.as_ref());
        let (style, child_ops) = cascade.node(node, &frame.style, ops, &path, rtl)?;
        if style.is_some() {
            langs.push(lang.clone());
        }
        match (style, node) {
            (Some(style), Node::Element(element)) => {
                styles.push(style.clone());
                stack.push(Frame {
                    style,
                    rtl,
                    lang,
                    child_ops,
                    children: &element.children,
                    next: 0,
                    last: last_non_text(&element.children),
                    counts: HashMap::new(),
                });
            }
            (style, _) => {
                styles.extend(style);
                path.pop();
            }
        }
    }
    Ok(Styles { styles, langs })
}

/// A node's `dir` directionality (right to left?) and language, from its
/// own `dir` and `lang` or its parent's.
fn dir_and_lang(
    node: &Node,
    parent_rtl: bool,
    parent_lang: Option<&Arc<str>>,
) -> (bool, Option<Arc<str>>) {
    let Some(props) = node.props() else {
        return (parent_rtl, parent_lang.cloned());
    };
    let rtl = match props.dir {
        None => parent_rtl,
        Some(Dir::Ltr) => false,
        Some(Dir::Rtl) => true,
        Some(Dir::Auto) => first_strong_is_rtl(node).unwrap_or(false),
    };
    let lang = match &props.lang {
        Some(lang) => Some(Arc::from(lang.as_str())),
        None => parent_lang.cloned(),
    };
    (rtl, lang)
}

/// HTML's `dir="auto"`: whether the first strong character (bidi class L,
/// R or AL) in the text inside `node` is right to left, skipping nodes
/// with a `dir` of their own. `None` when there is none.
fn first_strong_is_rtl(node: &Node) -> Option<bool> {
    let mut stack: Vec<&Node> = match node {
        Node::Element(e) => e.children.iter().rev().collect(),
        _ => return None,
    };
    while let Some(n) = stack.pop() {
        match n {
            Node::Text(Text::Literal(text)) => {
                if let Some(rtl) = text.chars().find_map(strong) {
                    return Some(rtl);
                }
            }
            Node::Element(e) if e.props.dir.is_none() => {
                stack.extend(e.children.iter().rev());
            }
            _ => {}
        }
    }
    None
}

/// A character's strong direction: `Some(true)` for bidi classes R and AL,
/// `Some(false)` for L (letters of other scripts), `None` for weak and
/// neutral characters (digits, punctuation, spaces, marks).
fn strong(c: char) -> Option<bool> {
    let rtl = matches!(u32::from(c),
        0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF);
    if rtl {
        // Hebrew and Arabic points and marks are weak (NSM), and Arabic
        // digits are weak (AN).
        let weak = matches!(u32::from(c),
            0x0591..=0x05BD | 0x05BF | 0x05C1..=0x05C2 | 0x05C4..=0x05C5 | 0x05C7
            | 0x0610..=0x061A | 0x064B..=0x065F | 0x0660..=0x0669 | 0x0670
            | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06E7..=0x06E8 | 0x06EA..=0x06ED
            | 0x06F0..=0x06F9);
        return (!weak && !c.is_whitespace()).then_some(true);
    }
    c.is_alphabetic().then_some(false)
}

fn last_non_text(children: &[Node]) -> Option<usize> {
    children
        .iter()
        .rposition(|child| !matches!(child, Node::Text(_)))
}

/// The style the root inherits from: Tailwind's preflight on `html`.
fn page_style(theme: &Theme) -> Result<ComputedStyle, Error> {
    let mut page = ComputedStyle::initial();
    page.line_height = LineHeight::Number(1.5);
    if let Some(family) = theme.get("--default-font-family") {
        page.font_family = values::font_family(family).map_err(|why| {
            Error::invalid(format!("theme variable --default-font-family: {why}"))
        })?;
    }
    Ok(page)
}

/// One step of an element's cascade.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Op {
    /// A utility's effect.
    Effect(Effect),
    /// A declaration from tag defaults or the `style` object.
    Set(Declaration),
}

struct Cascade<'a> {
    theme: &'a Theme,
    media: Media,
    /// Parsed classes, by class.
    classes: HashMap<String, Utility>,
    /// Breakpoint widths, by name.
    breakpoints: HashMap<&'static str, f32>,
    /// Where problems go when checking; `None` stops at the first.
    problems: Option<&'a mut Vec<Error>>,
}

impl Cascade<'_> {
    /// A problem: kept when checking, so the caller goes on without what
    /// failed; returned otherwise.
    fn report(&mut self, error: Error) -> Result<(), Error> {
        match &mut self.problems {
            Some(problems) => {
                problems.push(error);
                Ok(())
            }
            None => Err(error),
        }
    }

    /// A node's style and the rules it sets on its children; text has none.
    fn node(
        &mut self,
        node: &Node,
        parent: &ComputedStyle,
        inherited_ops: &[Op],
        path: &NodePath,
        rtl: bool,
    ) -> Result<(Option<ComputedStyle>, Vec<Op>), Error> {
        let Some(props) = node.props() else {
            return Ok((None, Vec::new()));
        };
        let mut ops: Vec<Op> = tag_defaults(node, parent, self.theme)
            .into_iter()
            .map(Op::Set)
            .collect();
        if let Node::Vector(vector) = node {
            match presentation(vector) {
                Ok(declarations) => ops.extend(declarations.into_iter().map(Op::Set)),
                Err(e) => self.report(e.at(path))?,
            }
        }
        // HTML's `[dir=rtl] { direction: rtl }`, under the author's styles.
        if props.dir.is_some() {
            ops.push(Op::Set(Declaration::Direction(if rtl {
                Direction::Rtl
            } else {
                Direction::Ltr
            })));
        }
        ops.extend(inherited_ops.iter().cloned());
        let (own, child_ops) = self.classes(&props.class_name, rtl, path)?;
        ops.extend(own);
        for (key, value) in &props.style {
            match style_declarations(key, value) {
                Ok(declarations) => ops.extend(declarations.into_iter().map(Op::Set)),
                Err(e) => self.report(e.at(path))?,
            }
        }
        // Logical properties follow the element's own `direction`: from
        // `dir`, a `style` object's `direction`, or its parent.
        let rtl_direction = ops
            .iter()
            .rev()
            .find_map(|op| match op {
                Op::Set(Declaration::Direction(d)) => Some(*d),
                _ => None,
            })
            .unwrap_or(parent.direction)
            == Direction::Rtl;
        let declarations = resolve_ops(&ops, rtl_direction);
        let mut style = ComputedStyle::inherit(parent);
        for declaration in declarations {
            style.apply(inherit_value(declaration, parent));
        }
        finish(&mut style, parent, self.media);
        Ok((Some(style), child_ops))
    }

    /// The ops a `className` gives the element and its children. Classes
    /// are read in the order written, so problems are too; they apply in
    /// Tailwind's order.
    fn classes(
        &mut self,
        class_name: &str,
        rtl: bool,
        path: &NodePath,
    ) -> Result<(Vec<Op>, Vec<Op>), Error> {
        let mut names: Vec<&str> = Vec::new();
        for name in class_name.split_ascii_whitespace() {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let mut parsed = Vec::with_capacity(names.len());
        for name in names {
            if !self.classes.contains_key(name) {
                match utilities::parse(name, self.theme) {
                    Ok(utility) => {
                        self.classes.insert(name.to_owned(), utility);
                    }
                    Err(e) => {
                        self.report(e.at(path))?;
                        continue;
                    }
                }
            }
            parsed.push(name);
        }
        let mut active = Vec::new();
        for name in parsed {
            let Some(variants) = self.classes.get(name).map(|u| u.variants.clone()) else {
                continue;
            };
            let mut applies = true;
            for variant in variants {
                match variant {
                    Variant::Breakpoint(breakpoint) => {
                        match breakpoint_width(&mut self.breakpoints, self.theme, breakpoint) {
                            Ok(width) => applies &= self.media.width >= width,
                            Err(e) => {
                                self.report(e.with_subject(name).at(path))?;
                                applies = false;
                            }
                        }
                    }
                    Variant::Dir(want_rtl) => applies &= want_rtl == rtl,
                    Variant::Print => {}
                }
            }
            if applies {
                active.push(name);
            }
        }
        let mut active: Vec<(&str, &Utility)> = active
            .into_iter()
            .filter_map(|name| self.classes.get(name).map(|u| (name, u)))
            .collect();
        active.sort_by(|a, b| utilities::compare((a.0, &a.1.sort), (b.0, &b.1.sort)));
        let mut own = Vec::new();
        let mut children = Vec::new();
        for (_, utility) in active {
            for (target, effect) in &utility.effects {
                match target {
                    Target::Element => own.push(Op::Effect(effect.clone())),
                    Target::Children => children.push(Op::Effect(effect.clone())),
                }
            }
        }
        Ok((own, children))
    }
}

/// A breakpoint's width in px, from the theme, cached.
pub(crate) fn breakpoint_width(
    cache: &mut HashMap<&'static str, f32>,
    theme: &Theme,
    name: &'static str,
) -> Result<f32, Error> {
    {
        if let Some(&width) = cache.get(name) {
            return Ok(width);
        }
        let var = format!("--breakpoint-{name}");
        let text = theme.get(&var).ok_or_else(|| {
            Error::unsupported(format!("variant \"{name}:\" (the theme has no {var})"))
        })?;
        let width = match values::length(text) {
            Ok(Length::Px(px)) => px,
            _ => {
                return Err(Error::invalid(format!(
                    "theme variable {var}: \"{text}\" is not a length in px or rem"
                )));
            }
        };
        cache.insert(name, width);
        Ok(width)
    }
}

/// A `style` entry's declarations. Numbers are px except for unitless
/// properties, as in React.
fn style_declarations(key: &str, value: &StyleValue) -> Result<Vec<Declaration>, Error> {
    let name = properties::kebab(key);
    let text = match value {
        StyleValue::Number(n) if properties::unitless(&name) => format!("{n}"),
        StyleValue::Number(n) => format!("{n}px"),
        StyleValue::String(s) => s.clone(),
    };
    properties::parse_declaration(&name, &text).map_err(|why| {
        let error = if why.starts_with("property ") {
            Error::unsupported(format!("style property \"{key}\""))
                .with_hint(crate::gaps::property_hint(&name))
        } else if let Some(why) = why.strip_prefix(properties::UNSUPPORTED) {
            Error::unsupported(format!("style property \"{key}\": {why}"))
                .with_hint(crate::gaps::property_hint(&name))
        } else {
            Error::invalid(format!("style property \"{key}\": {why}"))
        };
        error.with_subject(key)
    })
}

/// The element's `--tw-*` values: what Tailwind keeps in custom properties.
#[derive(Clone, Debug)]
struct Vars {
    border_style: BorderStyle,
    leading: Option<LineHeight>,
    /// `--tw-gradient-position`: a linear direction or a radial prelude.
    position: Option<GradientPosition>,
    /// Each stop's colour, and whether it is sRGB-interpolating.
    from: Option<(values::Color, bool)>,
    via: Option<(values::Color, bool)>,
    to: Option<(values::Color, bool)>,
    from_position: Length,
    via_position: Length,
    to_position: Length,
    translate_x: Length,
    translate_y: Length,
    border_spacing_x: Length,
    border_spacing_y: Length,
    scale_x: f32,
    scale_y: f32,
}

impl Default for Vars {
    fn default() -> Self {
        Self {
            border_style: BorderStyle::Solid,
            leading: None,
            position: None,
            from: None,
            via: None,
            to: None,
            from_position: Length::Percent(0.0),
            via_position: Length::Percent(50.0),
            to_position: Length::Percent(100.0),
            translate_x: Length::ZERO,
            translate_y: Length::ZERO,
            border_spacing_x: Length::ZERO,
            border_spacing_y: Length::ZERO,
            scale_x: 1.0,
            scale_y: 1.0,
        }
    }
}

/// Turns ops into declarations in cascade order, resolving declarations that
/// read `--tw-*` values from the element's final values.
pub(crate) fn resolve_ops(ops: &[Op], rtl: bool) -> Vec<Declaration> {
    let mut vars = Vars::default();
    for op in ops {
        let Op::Effect(effect) = op else { continue };
        match effect {
            Effect::BorderStyle(style) => vars.border_style = *style,
            Effect::Leading(leading) => vars.leading = Some(*leading),
            Effect::GradientDirection(direction) => {
                vars.position = Some(GradientPosition::Linear(*direction));
            }
            Effect::RadialPrelude(prelude) => {
                vars.position = Some(GradientPosition::Radial(*prelude));
            }
            Effect::GradientColor(stop, color, srgb) => {
                let slot = match stop {
                    Stop::From => &mut vars.from,
                    Stop::Via => &mut vars.via,
                    Stop::To => &mut vars.to,
                };
                *slot = Some((color.clone(), *srgb));
            }
            Effect::GradientPosition(Stop::From, p) => vars.from_position = *p,
            Effect::GradientPosition(Stop::Via, p) => vars.via_position = *p,
            Effect::GradientPosition(Stop::To, p) => vars.to_position = *p,
            Effect::TranslateX(x) => vars.translate_x = *x,
            Effect::BorderSpacingX(x) => vars.border_spacing_x = *x,
            Effect::BorderSpacingY(y) => vars.border_spacing_y = *y,
            Effect::TranslateY(y) => vars.translate_y = *y,
            Effect::ScaleX(x) => vars.scale_x = *x,
            Effect::ScaleY(y) => vars.scale_y = *y,
            Effect::Set(_) | Effect::Deferred(_) | Effect::Logical(_) => {}
        }
    }
    let mut out = Vec::new();
    for op in ops {
        let (effect, flip) = match op {
            Op::Set(declaration) => {
                out.push(declaration.clone());
                continue;
            }
            Op::Effect(Effect::Logical(inner)) => (&**inner, rtl),
            Op::Effect(effect) => (effect, false),
        };
        let declaration = match effect {
            Effect::Set(declaration) => declaration.clone(),
            Effect::Deferred(deferred) => match deferred {
                Deferred::BorderStyle(side) => utilities::border_style(*side, vars.border_style),
                Deferred::LineHeight(fallback) => {
                    Declaration::LineHeight(vars.leading.unwrap_or(*fallback))
                }
                Deferred::Translate => Declaration::Translate(Translate {
                    x: vars.translate_x,
                    y: vars.translate_y,
                }),
                Deferred::BorderSpacing => Declaration::BorderSpacing(BorderSpacing {
                    x: vars.border_spacing_x,
                    y: vars.border_spacing_y,
                }),
                Deferred::Scale => Declaration::Scale(Scale {
                    x: vars.scale_x,
                    y: vars.scale_y,
                }),
                Deferred::Gradient(kind) => Declaration::BackgroundImage(gradient(&vars, *kind)),
            },
            _ => continue,
        };
        out.push(if flip {
            utilities::mirror(declaration)
        } else {
            declaration
        });
    }
    out
}

/// What `--tw-gradient-position` holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum GradientPosition {
    Linear(GradientDirection),
    Radial(values::RadialPrelude),
}

/// `linear-gradient(var(--tw-gradient-stops))` or `radial-gradient(…)`:
/// with no stop colour set, the variable is missing and the image is
/// `none`, as in a browser; a position of the other kind makes the function
/// invalid, so `none` too.
fn gradient(vars: &Vars, kind: GradientKind) -> BackgroundImage {
    if vars.from.is_none() && vars.via.is_none() && vars.to.is_none() {
        return BackgroundImage::None;
    }
    // An unset stop is Tailwind's `#0000`: sRGB-interpolating.
    let unset = || (values::Color::transparent(), true);
    let from = vars.from.clone().unwrap_or_else(unset);
    let to = vars.to.clone().unwrap_or_else(unset);
    let mut all_srgb = from.1 && to.1;
    let mut stops = vec![GradientStop {
        color: from.0,
        position: Some(vars.from_position),
    }];
    if let Some((via, srgb)) = &vars.via {
        all_srgb &= *srgb;
        stops.push(GradientStop {
            color: via.clone(),
            position: Some(vars.via_position),
        });
    }
    stops.push(GradientStop {
        color: to.0,
        position: Some(vars.to_position),
    });
    match (kind, vars.position) {
        (GradientKind::Linear, Some(GradientPosition::Linear(direction))) => {
            BackgroundImage::Linear(LinearGradient {
                direction,
                interpolation: Interpolation::Oklab,
                stops,
            })
        }
        (GradientKind::Radial, Some(GradientPosition::Radial(p))) => {
            BackgroundImage::Radial(values::RadialGradient {
                shape: p.shape,
                size: p.size,
                center: p.center,
                interpolation: p
                    .interpolation
                    .unwrap_or_else(|| values::default_interpolation(all_srgb)),
                stops,
            })
        }
        _ => BackgroundImage::None,
    }
}

/// `inherit` as a colour value: the parent's value of the same property.
fn inherit_value(declaration: Declaration, parent: &ComputedStyle) -> Declaration {
    let inherits = match &declaration {
        Declaration::Color(c)
        | Declaration::BackgroundColor(c)
        | Declaration::BorderTopColor(c)
        | Declaration::BorderRightColor(c)
        | Declaration::BorderBottomColor(c)
        | Declaration::BorderLeftColor(c)
        | Declaration::TextDecorationColor(c) => *c == values::Color::Inherit,
        _ => false,
    };
    if inherits {
        parent.get(declaration.property())
    } else {
        declaration
    }
}

/// An `svg`'s presentation attributes, as CSS under every class (SVG 2
/// §6.8): `fill`, `stroke`, `stroke-width`, `width` and `height`.
fn presentation(vector: &Vector) -> Result<Vec<Declaration>, Error> {
    use Declaration as D;
    let mut out = Vec::new();
    let paint = |name: &str, text: &str| {
        values::svg_paint(text)
            .map_err(|why| Error::invalid(format!("svg {name} \"{text}\": {why}")))
    };
    if let Some(fill) = &vector.paint.fill {
        out.push(D::Fill(paint("fill", fill)?));
    }
    if let Some(stroke) = &vector.paint.stroke {
        out.push(D::Stroke(paint("stroke", stroke)?));
    }
    if let Some(width) = vector.paint.stroke_width {
        out.push(D::StrokeWidth(Length::Px(width as f32)));
    }
    if let Some(width) = vector.width {
        out.push(D::Width(Size::Length(Length::Px(width as f32))));
    } else if vector.height.is_none() && vector.view_box.is_some() {
        // Only a ratio: `width: auto` fills the line, as for an `svg` in a
        // browser, and the height follows the ratio.
        out.push(D::Width(Size::Length(Length::Percent(100.0))));
    }
    if let Some(height) = vector.height {
        out.push(D::Height(Size::Length(Length::Px(height as f32))));
    }
    Ok(out)
}

/// A tag's default styles: the browser's, then Tailwind's preflight.
fn tag_defaults(node: &Node, parent: &ComputedStyle, theme: &Theme) -> Vec<Declaration> {
    use Declaration as D;
    let element: &Element = match node {
        Node::Element(element) => element,
        // Preflight: `img, svg { display: block; vertical-align: middle }`.
        Node::Image(_) => {
            return vec![
                D::Display(Display::Block),
                D::VerticalAlign(VerticalAlign::Middle),
                D::MaxWidth(Size::Length(Length::Percent(100.0))),
            ];
        }
        Node::Vector(_) => {
            return vec![
                D::Display(Display::Block),
                D::VerticalAlign(VerticalAlign::Middle),
            ];
        }
        Node::Text(_) => return Vec::new(),
    };
    let mono = || {
        theme
            .get("--default-mono-font-family")
            .and_then(|family| values::font_family(family).ok())
            .map(D::FontFamily)
    };
    let display = |d| vec![D::Display(d)];
    let table_part = |d| vec![D::Display(d), D::VerticalAlign(VerticalAlign::Middle)];
    match element.tag {
        // The HTML spec's UA stylesheet (§15.3.3, §15.3.6) makes these
        // blocks; preflight's `* { margin: 0; padding: 0 }` drops the
        // margins it gives `blockquote` and `figure`.
        Tag::Div
        | Tag::P
        | Tag::Ul
        | Tag::Ol
        | Tag::Li
        | Tag::Section
        | Tag::Article
        | Tag::Header
        | Tag::Footer
        | Tag::Nav
        | Tag::Main
        | Tag::Aside
        | Tag::Figure
        | Tag::Figcaption
        | Tag::Blockquote => display(Display::Block),
        // §15.3.3: `address { font-style: italic }`.
        Tag::Address => vec![D::Display(Display::Block), D::FontStyle(FontStyle::Italic)],
        // §15.3.4: `mark { background: yellow; color: black }`.
        Tag::Mark => vec![
            D::BackgroundColor(values::Color::Ink(otf_2d_engine_draw::Ink::Rgb(
                otf_2d_engine_draw::Color::from_rgba_f32(1.0, 1.0, 0.0, 1.0),
            ))),
            D::Color(values::Color::black()),
        ],
        Tag::H1 | Tag::H2 | Tag::H3 | Tag::H4 | Tag::H5 | Tag::H6 => {
            vec![
                D::Display(Display::Block),
                D::BreakAfter(BreakBetween::Avoid),
            ]
        }
        // The browser's `table { border-spacing: 2px }`, then preflight's
        // `table { border-collapse: collapse; border-color: inherit }`.
        Tag::Table => vec![
            D::Display(Display::Table),
            D::BorderSpacing(BorderSpacing {
                x: Length::Px(2.0),
                y: Length::Px(2.0),
            }),
            D::BorderCollapse(BorderCollapse::Collapse),
            D::BorderTopColor(parent.border_top_color.clone()),
            D::BorderRightColor(parent.border_right_color.clone()),
            D::BorderBottomColor(parent.border_bottom_color.clone()),
            D::BorderLeftColor(parent.border_left_color.clone()),
        ],
        // The browser's `thead, tbody, tfoot, tr { vertical-align: middle }`
        // and `td, th { vertical-align: inherit }`.
        Tag::Thead => table_part(Display::TableHeaderGroup),
        Tag::Tbody => table_part(Display::TableRowGroup),
        Tag::Tfoot => table_part(Display::TableFooterGroup),
        Tag::Tr => table_part(Display::TableRow),
        Tag::Td => vec![
            D::Display(Display::TableCell),
            D::VerticalAlign(parent.vertical_align),
        ],
        Tag::Th => vec![
            D::Display(Display::TableCell),
            D::VerticalAlign(parent.vertical_align),
            D::FontWeight(FontWeight::Weight(700)),
            D::TextAlign(TextAlign::Center),
        ],
        Tag::A => vec![D::TextDecorationLine(parent.text_decoration_line)],
        Tag::Strong | Tag::B => vec![D::FontWeight(FontWeight::Bolder)],
        Tag::Em | Tag::I => vec![D::FontStyle(FontStyle::Italic)],
        Tag::U => vec![D::TextDecorationLine(Decoration {
            underline: true,
            line_through: false,
        })],
        Tag::S => vec![D::TextDecorationLine(Decoration {
            underline: false,
            line_through: true,
        })],
        Tag::Small => vec![D::FontSize(Length::Percent(80.0))],
        // Preflight: `sub, sup { font-size: 75%; line-height: 0; position:
        // relative; vertical-align: baseline }`, `sub { bottom: -0.25em }`,
        // `sup { top: -0.5em }`, so they move without growing the line.
        Tag::Sub | Tag::Sup => {
            let mut d = vec![
                D::FontSize(Length::Percent(75.0)),
                D::LineHeight(LineHeight::Number(0.0)),
                D::Position(Position::Relative),
                D::VerticalAlign(VerticalAlign::Baseline),
            ];
            d.push(if element.tag == Tag::Sub {
                D::Bottom(LengthAuto::Length(Length::Em(-0.25)))
            } else {
                D::Top(LengthAuto::Length(Length::Em(-0.5)))
            });
            d
        }
        Tag::Code => mono()
            .into_iter()
            .chain([D::FontSize(Length::Em(1.0))])
            .collect(),
        Tag::Pre => [D::Display(Display::Block), D::WhiteSpace(WhiteSpace::Pre)]
            .into_iter()
            .chain(mono())
            .chain([D::FontSize(Length::Em(1.0))])
            .collect(),
        Tag::Hr => vec![
            D::Display(Display::Block),
            D::Height(Size::Length(Length::ZERO)),
            D::BorderTopWidth(Length::Px(1.0)),
        ],
        // `br` and anything newer: inline.
        _ => Vec::new(),
    }
}

/// Resolves relative values once every declaration has applied.
fn finish(style: &mut ComputedStyle, parent: &ComputedStyle, media: Media) {
    let parent_px = px(parent.font_size, 16.0, media);
    style.font_size = Length::Px(match style.font_size {
        Length::Em(em) => em * parent_px,
        Length::Percent(p) => p / 100.0 * parent_px,
        other => px(other, parent_px, media),
    });
    let font_px = px(style.font_size, 16.0, media);
    style.font_weight = match style.font_weight {
        FontWeight::Bolder => FontWeight::Weight(bolder(weight(parent.font_weight))),
        FontWeight::Lighter => FontWeight::Weight(lighter(weight(parent.font_weight))),
        weight => weight,
    };
    let resolve = |length: Length| -> Length {
        match length {
            Length::Percent(_) => length,
            other => Length::Px(px(other, font_px, media)),
        }
    };
    style.line_height = match style.line_height {
        LineHeight::Length(Length::Percent(p)) => {
            LineHeight::Length(Length::Px(p / 100.0 * font_px))
        }
        LineHeight::Length(length) => LineHeight::Length(resolve(length)),
        other => other,
    };
    for length in [
        &mut style.padding_top,
        &mut style.padding_right,
        &mut style.padding_bottom,
        &mut style.padding_left,
        &mut style.row_gap,
        &mut style.column_gap,
        &mut style.border_top_width,
        &mut style.border_right_width,
        &mut style.border_bottom_width,
        &mut style.border_left_width,
        &mut style.letter_spacing,
    ] {
        *length = resolve(*length);
    }
    if let DecorationThickness::Length(length) = &mut style.text_decoration_thickness {
        *length = resolve(*length);
    }
    // A percentage is of the box's own line height, which layout knows.
    if let VerticalAlign::Length(length) = &mut style.vertical_align {
        *length = resolve(*length);
    }
    for value in [
        &mut style.top,
        &mut style.right,
        &mut style.bottom,
        &mut style.left,
        &mut style.margin_top,
        &mut style.margin_right,
        &mut style.margin_bottom,
        &mut style.margin_left,
    ] {
        if let LengthAuto::Length(length) = value {
            *length = resolve(*length);
        }
    }
    for size in [
        &mut style.width,
        &mut style.height,
        &mut style.min_width,
        &mut style.min_height,
        &mut style.max_width,
        &mut style.max_height,
        &mut style.flex_basis,
    ] {
        if let Size::Length(length) = size {
            *length = resolve(*length);
        }
    }
    for radius in [
        &mut style.border_top_left_radius,
        &mut style.border_top_right_radius,
        &mut style.border_bottom_right_radius,
        &mut style.border_bottom_left_radius,
    ] {
        if let Radius::Length(length) = radius {
            *length = resolve(*length);
        }
    }
    for tracks in [
        &mut style.grid_template_columns,
        &mut style.grid_template_rows,
    ] {
        if let Tracks::List(list) = tracks {
            for track in list {
                for breadth in [&mut track.min, &mut track.max] {
                    if let Breadth::Length(length) = breadth {
                        *length = resolve(*length);
                    }
                }
            }
        }
    }
    style.translate = Translate {
        x: resolve(style.translate.x),
        y: resolve(style.translate.y),
    };
    // Colours: `color` first, as the others' `currentcolor` reads it.
    style.color = match &style.color {
        values::Color::CurrentColor(alpha) => with_alpha(&parent.color, *alpha),
        values::Color::Inherit => parent.color.clone(),
        color => color.clone(),
    };
    let current = style.color.clone();
    let paint = |color: &mut values::Color| {
        if let values::Color::CurrentColor(alpha) = color {
            *color = with_alpha(&current, *alpha);
        }
    };
    for color in [
        &mut style.background_color,
        &mut style.border_top_color,
        &mut style.border_right_color,
        &mut style.border_bottom_color,
        &mut style.border_left_color,
        &mut style.text_decoration_color,
    ] {
        paint(color);
    }
    let stops = match &mut style.background_image {
        BackgroundImage::Linear(g) => Some(&mut g.stops),
        BackgroundImage::Radial(g) => {
            match &mut g.size {
                values::RadialSize::Radius(r) => *r = resolve(*r),
                values::RadialSize::Radii(rx, ry) => {
                    *rx = resolve(*rx);
                    *ry = resolve(*ry);
                }
                values::RadialSize::Extent(_) => {}
            }
            g.center.x.offset = resolve(g.center.x.offset);
            g.center.y.offset = resolve(g.center.y.offset);
            Some(&mut g.stops)
        }
        BackgroundImage::None => None,
    };
    for stop in stops.into_iter().flatten() {
        paint(&mut stop.color);
        if let Some(position) = &mut stop.position {
            *position = resolve(*position);
        }
    }
}

fn with_alpha(color: &values::Color, alpha: f32) -> values::Color {
    color
        .clone()
        .with_alpha(alpha)
        .unwrap_or_else(|_| color.clone())
}

/// A length in px, against a font size and the media.
fn px(length: Length, font_px: f32, media: Media) -> f32 {
    match length {
        Length::Px(px) => px,
        Length::Em(em) => em * font_px,
        Length::Vw(v) => v / 100.0 * media.width,
        Length::Vh(v) => v / 100.0 * media.height,
        // Only font sizes reach here as a percentage; it is the parent's.
        Length::Percent(p) => p / 100.0 * font_px,
    }
}

fn weight(weight: FontWeight) -> u16 {
    match weight {
        FontWeight::Weight(w) => w,
        FontWeight::Bolder | FontWeight::Lighter => 400,
    }
}

/// CSS's relative weights table.
fn bolder(parent: u16) -> u16 {
    match parent {
        0..350 => 400,
        350..550 => 700,
        _ => 900,
    }
}

fn lighter(parent: u16) -> u16 {
    match parent {
        0..550 => 100,
        550..750 => 400,
        _ => 700,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::properties::Property;

    #[test]
    fn relative_weights() {
        assert_eq!((bolder(100), bolder(400), bolder(600)), (400, 700, 900));
        assert_eq!((lighter(400), lighter(700), lighter(900)), (100, 400, 700));
    }

    #[test]
    fn unknown_style_property_is_unsupported() {
        let e = style_declarations("float", &StyleValue::String("left".into())).unwrap_err();
        assert_eq!(e.code(), otf_typeset_tree::ErrorCode::Unsupported);
        let e = style_declarations("width", &StyleValue::String("wide".into())).unwrap_err();
        assert_eq!(e.code(), otf_typeset_tree::ErrorCode::Invalid);
        assert_eq!(
            style_declarations("opacity", &StyleValue::Number(0.5)).unwrap(),
            [Declaration::Opacity(0.5)]
        );
        assert_eq!(
            style_declarations("marginTop", &StyleValue::Number(12.0)).unwrap(),
            [Declaration::MarginTop(LengthAuto::Length(Length::Px(12.0)))]
        );
    }

    #[test]
    fn gradient_needs_a_stop() {
        let mut vars = Vars {
            position: Some(GradientPosition::Linear(GradientDirection::To {
                x: 1,
                y: 0,
            })),
            ..Vars::default()
        };
        assert_eq!(gradient(&vars, GradientKind::Linear), BackgroundImage::None);
        vars.to = Some((values::Color::black(), true));
        // A linear position under a radial function is invalid: none.
        assert_eq!(gradient(&vars, GradientKind::Radial), BackgroundImage::None);
        let BackgroundImage::Linear(g) = gradient(&vars, GradientKind::Linear) else {
            panic!()
        };
        assert_eq!(g.stops.len(), 2);
        assert_eq!(g.stops[0].color, values::Color::transparent());
    }

    #[test]
    fn property_lookup_used_by_inherit() {
        let mut parent = ComputedStyle::initial();
        parent.background_color = values::Color::black();
        let d = inherit_value(
            Declaration::BackgroundColor(values::Color::Inherit),
            &parent,
        );
        assert_eq!(d, Declaration::BackgroundColor(values::Color::black()));
        assert_eq!(Property::BackgroundColor, d.property());
    }
}
