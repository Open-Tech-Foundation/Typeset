//! The node types: the input contract that ES-Runtime and Rust callers build.
//!
//! There are four kinds of node (docs/PLAN.md D1): containers, text, images
//! and vectors. A container's tag only picks its default styles.

macro_rules! tags {
    ($($variant:ident => $name:literal, $doc:literal;)*) => {
        /// The tag of a container [`Element`]. It only picks default styles.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum Tag {
            $(#[doc = $doc] $variant,)*
        }

        impl Tag {
            /// Every tag, in the order docs/PLAN.md §3 lists them.
            pub const ALL: &[Tag] = &[$(Tag::$variant,)*];

            /// The tag's name, as written in JSX.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }

            /// The tag with this name, if Typeset has it.
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

tags! {
    Div => "div", "`<div>`";
    P => "p", "`<p>`";
    Span => "span", "`<span>`";
    H1 => "h1", "`<h1>`";
    H2 => "h2", "`<h2>`";
    H3 => "h3", "`<h3>`";
    H4 => "h4", "`<h4>`";
    H5 => "h5", "`<h5>`";
    H6 => "h6", "`<h6>`";
    Ul => "ul", "`<ul>`";
    Ol => "ol", "`<ol>`";
    Li => "li", "`<li>`";
    Table => "table", "`<table>`";
    Thead => "thead", "`<thead>`";
    Tbody => "tbody", "`<tbody>`";
    Tfoot => "tfoot", "`<tfoot>`";
    Tr => "tr", "`<tr>`";
    Th => "th", "`<th>`; may have a [`col_span`](Element::col_span).";
    Td => "td", "`<td>`; may have a [`col_span`](Element::col_span).";
    A => "a", "`<a>`; may have an [`href`](Element::href).";
    Strong => "strong", "`<strong>`";
    Em => "em", "`<em>`";
    B => "b", "`<b>`";
    I => "i", "`<i>`";
    U => "u", "`<u>`";
    S => "s", "`<s>`";
    Small => "small", "`<small>`";
    Sub => "sub", "`<sub>`";
    Sup => "sup", "`<sup>`";
    Br => "br", "`<br>`; has no children.";
    Hr => "hr", "`<hr>`; has no children.";
    Code => "code", "`<code>`";
    Pre => "pre", "`<pre>`";
    Section => "section", "`<section>`";
    Article => "article", "`<article>`";
    Header => "header", "`<header>`";
    Footer => "footer", "`<footer>`";
    Nav => "nav", "`<nav>`";
    Main => "main", "`<main>`";
    Aside => "aside", "`<aside>`";
    Figure => "figure", "`<figure>`";
    Figcaption => "figcaption", "`<figcaption>`";
    Blockquote => "blockquote", "`<blockquote>`";
    Address => "address", "`<address>`";
    Mark => "mark", "`<mark>`";
}

impl Tag {
    /// Whether the tag can have no children (`br`, `hr`).
    pub const fn is_void(self) -> bool {
        matches!(self, Self::Br | Self::Hr)
    }

    /// Whether the tag may have a [`col_span`](Element::col_span).
    pub const fn has_col_span(self) -> bool {
        matches!(self, Self::Th | Self::Td)
    }
}

/// A node of the input tree.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    /// A container: any [`Tag`], with children.
    Element(Element),
    /// Text, or a page placeholder filled in after pagination.
    Text(Text),
    /// An `img`.
    Image(Image),
    /// An inline `svg`.
    Vector(Vector),
}

impl Node {
    /// A text node.
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(Text::Literal(text.into()))
    }

    /// A `PageNumber` placeholder.
    pub fn page_number() -> Self {
        Self::Text(Text::PageNumber)
    }

    /// A `PageCount` placeholder.
    pub fn page_count() -> Self {
        Self::Text(Text::PageCount)
    }

    /// The node's name in paths and JSON: its tag, `#text`, `PageNumber`,
    /// `PageCount`, `img` or `svg`.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Element(element) => element.tag.name(),
            Self::Text(text) => text.name(),
            Self::Image(_) => "img",
            Self::Vector(_) => "svg",
        }
    }

    /// The node's `className`, `style` and `id`; text has none.
    pub fn props(&self) -> Option<&Props> {
        match self {
            Self::Element(element) => Some(&element.props),
            Self::Image(image) => Some(&image.props),
            Self::Vector(vector) => Some(&vector.props),
            Self::Text(_) => None,
        }
    }

    /// The node's `id`, if it has one.
    pub fn id(&self) -> Option<&str> {
        self.props().and_then(|props| props.id.as_deref())
    }
}

impl From<Element> for Node {
    fn from(element: Element) -> Self {
        Self::Element(element)
    }
}

impl From<Text> for Node {
    fn from(text: Text) -> Self {
        Self::Text(text)
    }
}

impl From<Image> for Node {
    fn from(image: Image) -> Self {
        Self::Image(image)
    }
}

impl From<Vector> for Node {
    fn from(vector: Vector) -> Self {
        Self::Vector(vector)
    }
}

/// What every non-text node carries: its classes, its one-off styles, its
/// `id`, and its `dir` and `lang`. The tree keeps them as given;
/// `otf-typeset-style` reads them.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Props {
    /// The Tailwind classes, as written (`"flex gap-4 p-6"`).
    pub class_name: String,
    /// The `style` object: CSS properties in camelCase with their values, in
    /// the order given. Keys are unique.
    pub style: Vec<(String, StyleValue)>,
    /// The node's `id`: the target of `#id` links. Unique in the tree,
    /// not empty and without whitespace.
    pub id: Option<String>,
    /// HTML's `dir`: the base direction of the paragraphs inside, which
    /// also decides whether `rtl:` and `ltr:` classes apply. Inherited;
    /// left to right when no node sets it.
    pub dir: Option<Dir>,
    /// HTML's `lang`: a BCP 47 language tag (`en`, `he-IL`, `sr-Latn`),
    /// checked for shape. Inherited. A block passes it to text shaping as
    /// its paragraphs' language; the root's is the document's language
    /// ([`Tree::lang`](crate::Tree::lang)). An inline element whose
    /// language differs from its paragraph's is unsupported until
    /// otf-fonts takes a language per span.
    pub lang: Option<String>,
}

/// HTML's `dir` attribute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// `ltr`: left to right.
    Ltr,
    /// `rtl`: right to left.
    Rtl,
    /// `auto`: from the first strong character of the text inside (bidi
    /// classes L, R and AL), skipping nodes with a `dir` of their own, as
    /// HTML does; left to right when there is none. For text from users,
    /// such as names.
    Auto,
}

impl Dir {
    /// Reads `ltr`, `rtl` or `auto`.
    pub fn parse(text: &str) -> Result<Self, crate::Error> {
        match text {
            "ltr" => Ok(Self::Ltr),
            "rtl" => Ok(Self::Rtl),
            "auto" => Ok(Self::Auto),
            other => Err(crate::Error::invalid(format!(
                "dir \"{}\" (dir is \"ltr\", \"rtl\" or \"auto\")",
                other.escape_debug()
            ))),
        }
    }
}

/// Whether `tag` has the shape of a BCP 47 language tag (RFC 5646):
/// subtags of 1 to 8 ASCII letters and digits joined by `-`, the first 2
/// to 8 letters (or `x` or `i`, for private and grandfathered tags), at
/// most 64 bytes. Whether the language exists is not checked.
pub fn is_language_tag(tag: &str) -> bool {
    if tag.is_empty() || tag.len() > 64 {
        return false;
    }
    let mut subtags = tag.split('-');
    let first = subtags.next().unwrap_or_default();
    let first_ok = matches!(first, "x" | "i" | "X" | "I")
        || ((2..=8).contains(&first.len()) && first.bytes().all(|b| b.is_ascii_alphabetic()));
    first_ok
        && subtags
            .all(|s| (1..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()))
}

impl Props {
    /// No classes, styles or id.
    pub fn new() -> Self {
        Self::default()
    }
}

/// A value in a `style` object.
#[derive(Clone, Debug, PartialEq)]
pub enum StyleValue {
    /// A number, in CSS px where the property takes a length. Finite.
    Number(f64),
    /// Anything else, as written (`"1px solid #ccc"`).
    String(String),
}

impl From<f64> for StyleValue {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<&str> for StyleValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for StyleValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

/// The builder methods every node with [`Props`] has.
macro_rules! props_builders {
    ($type:ty) => {
        impl $type {
            /// Sets the Tailwind classes.
            #[must_use]
            pub fn class_name(mut self, class_name: impl Into<String>) -> Self {
                self.props.class_name = class_name.into();
                self
            }

            /// Sets the `id`.
            #[must_use]
            pub fn id(mut self, id: impl Into<String>) -> Self {
                self.props.id = Some(id.into());
                self
            }

            /// Sets `dir`.
            #[must_use]
            pub fn dir(mut self, dir: Dir) -> Self {
                self.props.dir = Some(dir);
                self
            }

            /// Sets `lang`.
            #[must_use]
            pub fn lang(mut self, lang: impl Into<String>) -> Self {
                self.props.lang = Some(lang.into());
                self
            }

            /// Adds an entry to the `style` object.
            #[must_use]
            pub fn style(mut self, key: impl Into<String>, value: impl Into<StyleValue>) -> Self {
                self.props.style.push((key.into(), value.into()));
                self
            }
        }
    };
}

/// A container: a [`Tag`] with children.
///
/// ```
/// use otf_typeset_tree::{Element, Node, Tag};
///
/// let card = Element::new(Tag::Div)
///     .class_name("flex gap-4 p-6")
///     .style("width", 320.0)
///     .child(Node::text("Total"));
/// assert_eq!(card.children.len(), 1);
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Element {
    /// The tag.
    pub tag: Tag,
    /// Classes, styles and id.
    pub props: Props,
    /// Where an `a` links to. Only `a` may have one.
    pub href: Option<Href>,
    /// How many columns a `th` or `td` spans, 1 to 1000. Only they may have
    /// one.
    pub col_span: Option<u32>,
    /// The children, in order. `br` and `hr` have none.
    pub children: Vec<Node>,
}

impl Element {
    /// An element with no props or children.
    pub fn new(tag: Tag) -> Self {
        Self {
            tag,
            props: Props::new(),
            href: None,
            col_span: None,
            children: Vec::new(),
        }
    }

    /// Appends a child.
    #[must_use]
    pub fn child(mut self, child: impl Into<Node>) -> Self {
        self.children.push(child.into());
        self
    }

    /// Appends children.
    #[must_use]
    pub fn children(mut self, children: impl IntoIterator<Item = Node>) -> Self {
        self.children.extend(children);
        self
    }

    /// Sets where an `a` links to.
    #[must_use]
    pub fn href(mut self, href: Href) -> Self {
        self.href = Some(href);
        self
    }

    /// Sets how many columns a `th` or `td` spans.
    #[must_use]
    pub fn col_span(mut self, col_span: u32) -> Self {
        self.col_span = Some(col_span);
        self
    }
}

props_builders!(Element);

/// Where a link goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Href {
    /// An `https://`, `mailto:` or `tel:` URL, kept whole.
    Url(String),
    /// A jump to the node with this `id` (written `#id`).
    Anchor(String),
}

impl Href {
    /// Reads an `href` as written: `https://…`, `mailto:…`, `tel:…` or
    /// `#id`. A `mailto:` must hold one or more addresses (RFC 6068) and a
    /// `tel:` a phone number (RFC 3966); a malformed one is invalid. Any
    /// other scheme is unsupported.
    pub fn parse(href: &str) -> Result<Self, crate::Error> {
        if let Some(id) = href.strip_prefix('#') {
            if id.is_empty() {
                return Err(crate::Error::invalid("href \"#\" names no id"));
            }
            return Ok(Self::Anchor(id.to_owned()));
        }
        let invalid = |why: &str| crate::Error::invalid(format!("href \"{href}\": {why}"));
        if href.len() > "https://".len() && href.starts_with("https://") {
            return Ok(Self::Url(href.to_owned()));
        }
        // Schemes are case-insensitive (RFC 3986 §3.1).
        let scheme = |name: &str| {
            href.get(..name.len())
                .filter(|s| s.eq_ignore_ascii_case(name))
                .and_then(|_| href.get(name.len()..))
        };
        if let Some(rest) = scheme("mailto:") {
            mailto(rest).map_err(|why| invalid(&why))?;
            return Ok(Self::Url(href.to_owned()));
        }
        if let Some(rest) = scheme("tel:") {
            tel(rest).map_err(|why| invalid(&why))?;
            return Ok(Self::Url(href.to_owned()));
        }
        Err(crate::Error::unsupported(format!(
            "href \"{href}\" (links are https://, mailto: or tel: URLs, or #id)"
        )))
    }
}

/// Checks that `text` has only URL characters (no spaces, controls, quotes
/// or angle brackets; RFC 3986 §2) and well-formed `%XX` escapes.
fn url_chars(text: &str) -> Result<(), String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if b == b'%' {
            let hex = |j: usize| bytes.get(j).is_some_and(u8::is_ascii_hexdigit);
            if !(hex(i + 1) && hex(i + 2)) {
                return Err("a % that is not followed by two hex digits".into());
            }
            i += 3;
            continue;
        }
        if !b.is_ascii() || b.is_ascii_control() || b" \"<>\\^`{|}".contains(&b) {
            return Err(format!(
                "\"{}\" must be percent-encoded",
                char::from(b).escape_default()
            ));
        }
        i += 1;
    }
    Ok(())
}

/// A `mailto:` URL after the scheme (RFC 6068 §2): addresses separated by
/// commas, then optional `?name=value&…` headers.
fn mailto(rest: &str) -> Result<(), String> {
    url_chars(rest)?;
    let (to, headers) = rest.split_once('?').unwrap_or((rest, ""));
    if to.is_empty() {
        return Err("no address".into());
    }
    for address in to.split(',') {
        // `@` may be written `%40`.
        let address = address.replace("%40", "@");
        let (local, domain) = address
            .rsplit_once('@')
            .ok_or_else(|| format!("\"{address}\" is not an address (no @)"))?;
        if local.is_empty() || domain.is_empty() {
            return Err(format!("\"{address}\" is not an address"));
        }
        let label_ok = |l: &str| {
            !l.is_empty()
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '%')
        };
        let literal = domain.starts_with('[') && domain.ends_with(']');
        if !literal && !domain.split('.').all(label_ok) {
            return Err(format!("\"{domain}\" is not a domain"));
        }
    }
    if !headers.is_empty() {
        for header in headers.split('&') {
            let (name, _) = header
                .split_once('=')
                .ok_or_else(|| format!("header \"{header}\" has no ="))?;
            if name.is_empty() {
                return Err(format!("header \"{header}\" has no name"));
            }
        }
    }
    Ok(())
}

/// A `tel:` URL after the scheme (RFC 3966 §3): a global number (`+` and
/// digits) or a local one with a `;phone-context=`, with visual separators
/// (`-`, `.`, `(`, `)`) and `;name=value` parameters.
fn tel(rest: &str) -> Result<(), String> {
    url_chars(rest)?;
    let mut parts = rest.split(';');
    let number = parts.next().unwrap_or_default();
    let (global, digits) = match number.strip_prefix('+') {
        Some(digits) => (true, digits),
        None => (false, number),
    };
    let local_ok = |c: char| c.is_ascii_hexdigit() || "*#-.()".contains(c);
    let ok = if global {
        digits
            .chars()
            .all(|c| c.is_ascii_digit() || "-.()".contains(c))
    } else {
        digits.chars().all(local_ok)
    };
    if !ok || !digits.chars().any(|c| c.is_ascii_digit()) {
        return Err(format!("\"{number}\" is not a phone number"));
    }
    let mut context = false;
    for param in parts {
        let (name, value) = param.split_once('=').unwrap_or((param, ""));
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(format!("parameter \"{param}\" has no name"));
        }
        if name.eq_ignore_ascii_case("phone-context") {
            if value.is_empty() {
                return Err("an empty phone-context".into());
            }
            context = true;
        }
    }
    if !global && !context {
        return Err(format!(
            "\"{number}\" is a local number without a phone-context; write it with + and the \
             country code"
        ));
    }
    Ok(())
}

/// Text content.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Text {
    /// Literal text. It stays text: nothing in it is parsed as markup.
    Literal(String),
    /// The number of the page it lands on, filled in after pagination.
    PageNumber,
    /// The number of pages, filled in after pagination.
    PageCount,
}

impl Text {
    /// The node's name: `#text`, `PageNumber` or `PageCount`.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Literal(_) => "#text",
            Self::PageNumber => "PageNumber",
            Self::PageCount => "PageCount",
        }
    }
}

/// An `img`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Image {
    /// Classes, styles and id.
    pub props: Props,
    /// The image's bytes, or where to find them.
    pub src: ImageSource,
}

impl Image {
    /// An image with this source and no props.
    pub fn new(src: ImageSource) -> Self {
        Self {
            props: Props::new(),
            src,
        }
    }
}

props_builders!(Image);

/// Where an image's bytes come from. Typeset never fetches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageSource {
    /// A key into the render options' images. This is what JSON gives.
    Key(String),
    /// The encoded image itself.
    Bytes(Vec<u8>),
}

/// An inline `svg`: shapes styled by `fill`, `stroke` and `stroke-width`,
/// enough for icon sets such as Lucide.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Vector {
    /// Classes, styles and id.
    pub props: Props,
    /// The `viewBox`.
    pub view_box: Option<ViewBox>,
    /// The `width` attribute, in CSS px.
    pub width: Option<f64>,
    /// The `height` attribute, in CSS px.
    pub height: Option<f64>,
    /// Paint the shapes inherit.
    pub paint: Paint,
    /// The shapes, in painting order.
    pub children: Vec<Shape>,
}

impl Vector {
    /// An empty `svg`.
    pub fn new() -> Self {
        Self {
            props: Props::new(),
            view_box: None,
            width: None,
            height: None,
            paint: Paint::new(),
            children: Vec::new(),
        }
    }

    /// Sets the `viewBox`.
    #[must_use]
    pub fn view_box(mut self, view_box: ViewBox) -> Self {
        self.view_box = Some(view_box);
        self
    }

    /// Sets the `width` and `height` attributes.
    #[must_use]
    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    /// Sets the paint the shapes inherit.
    #[must_use]
    pub fn paint(mut self, paint: Paint) -> Self {
        self.paint = paint;
        self
    }

    /// Appends a shape.
    #[must_use]
    pub fn shape(mut self, shape: Shape) -> Self {
        self.children.push(shape);
        self
    }
}

impl Default for Vector {
    fn default() -> Self {
        Self::new()
    }
}

props_builders!(Vector);

/// An SVG `viewBox`. Width and height are positive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewBox {
    /// The left edge.
    pub x: f64,
    /// The top edge.
    pub y: f64,
    /// The width.
    pub width: f64,
    /// The height.
    pub height: f64,
}

impl ViewBox {
    /// A view box.
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// SVG paint attributes. Unset ones inherit. Colours are kept as written
/// (`"currentColor"`, `"#0f766e"`, `"none"`) and read when painting.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Paint {
    /// `fill`.
    pub fill: Option<String>,
    /// `stroke`.
    pub stroke: Option<String>,
    /// `stroke-width`, at least 0.
    pub stroke_width: Option<f64>,
    /// `stroke-linecap`.
    pub stroke_linecap: Option<LineCap>,
    /// `stroke-linejoin`.
    pub stroke_linejoin: Option<LineJoin>,
}

impl Paint {
    /// Nothing set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `fill`.
    #[must_use]
    pub fn fill(mut self, fill: impl Into<String>) -> Self {
        self.fill = Some(fill.into());
        self
    }

    /// Sets `stroke`.
    #[must_use]
    pub fn stroke(mut self, stroke: impl Into<String>) -> Self {
        self.stroke = Some(stroke.into());
        self
    }

    /// Sets `stroke-width`.
    #[must_use]
    pub fn stroke_width(mut self, width: f64) -> Self {
        self.stroke_width = Some(width);
        self
    }

    /// Sets `stroke-linecap`.
    #[must_use]
    pub fn stroke_linecap(mut self, cap: LineCap) -> Self {
        self.stroke_linecap = Some(cap);
        self
    }

    /// Sets `stroke-linejoin`.
    #[must_use]
    pub fn stroke_linejoin(mut self, join: LineJoin) -> Self {
        self.stroke_linejoin = Some(join);
        self
    }
}

/// `stroke-linecap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineCap {
    /// `butt`.
    Butt,
    /// `round`.
    Round,
    /// `square`.
    Square,
}

impl LineCap {
    /// The value as written.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Butt => "butt",
            Self::Round => "round",
            Self::Square => "square",
        }
    }

    /// The cap written this way.
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Butt, Self::Round, Self::Square]
            .into_iter()
            .find(|cap| cap.name() == name)
    }
}

/// `stroke-linejoin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineJoin {
    /// `miter`.
    Miter,
    /// `round`.
    Round,
    /// `bevel`.
    Bevel,
}

impl LineJoin {
    /// The value as written.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Miter => "miter",
            Self::Round => "round",
            Self::Bevel => "bevel",
        }
    }

    /// The join written this way.
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Miter, Self::Round, Self::Bevel]
            .into_iter()
            .find(|join| join.name() == name)
    }
}

/// A shape inside an `svg`.
///
/// ```
/// use otf_typeset_tree::{Paint, Shape, Vector, ViewBox};
///
/// // Lucide's "minus" icon.
/// let icon = Vector::new()
///     .view_box(ViewBox::new(0.0, 0.0, 24.0, 24.0))
///     .paint(Paint::new().fill("none").stroke("currentColor").stroke_width(2.0))
///     .shape(Shape::path("M5 12h14"));
/// assert_eq!(icon.children.len(), 1);
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Shape {
    /// What it is, with its geometry.
    pub kind: ShapeKind,
    /// Its own paint, over what it inherits.
    pub paint: Paint,
}

impl Shape {
    /// A shape with no paint of its own.
    pub fn new(kind: ShapeKind) -> Self {
        Self {
            kind,
            paint: Paint::new(),
        }
    }

    /// A `path` with this path data, as written.
    pub fn path(d: impl Into<String>) -> Self {
        Self::new(ShapeKind::Path { d: d.into() })
    }

    /// A `rect` with square corners.
    pub fn rect(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self::new(ShapeKind::Rect {
            x,
            y,
            width,
            height,
            rx: None,
            ry: None,
        })
    }

    /// A `circle`.
    pub fn circle(cx: f64, cy: f64, r: f64) -> Self {
        Self::new(ShapeKind::Circle { cx, cy, r })
    }

    /// An `ellipse`.
    pub fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> Self {
        Self::new(ShapeKind::Ellipse { cx, cy, rx, ry })
    }

    /// A `line`.
    pub fn line(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self::new(ShapeKind::Line { x1, y1, x2, y2 })
    }

    /// A `g` of shapes.
    pub fn group(children: Vec<Shape>) -> Self {
        Self::new(ShapeKind::Group { children })
    }

    /// Sets its own paint.
    #[must_use]
    pub fn paint(mut self, paint: Paint) -> Self {
        self.paint = paint;
        self
    }

    /// The SVG element's name: `path`, `rect`, `circle`, `line`, `polyline`,
    /// `polygon` or `g`.
    pub const fn name(&self) -> &'static str {
        self.kind.name()
    }
}

/// The SVG shapes Typeset draws. Sizes and radii are at least 0; every
/// number is finite.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ShapeKind {
    /// `path`; `d` is read when painting.
    Path {
        /// The path data, as written.
        d: String,
    },
    /// `rect`.
    Rect {
        /// `x`.
        x: f64,
        /// `y`.
        y: f64,
        /// `width`.
        width: f64,
        /// `height`.
        height: f64,
        /// `rx`.
        rx: Option<f64>,
        /// `ry`.
        ry: Option<f64>,
    },
    /// `circle`.
    Circle {
        /// `cx`.
        cx: f64,
        /// `cy`.
        cy: f64,
        /// `r`.
        r: f64,
    },
    /// `ellipse`.
    Ellipse {
        /// `cx`.
        cx: f64,
        /// `cy`.
        cy: f64,
        /// `rx`.
        rx: f64,
        /// `ry`.
        ry: f64,
    },
    /// `line`.
    Line {
        /// `x1`.
        x1: f64,
        /// `y1`.
        y1: f64,
        /// `x2`.
        x2: f64,
        /// `y2`.
        y2: f64,
    },
    /// `polyline`.
    Polyline {
        /// The points.
        points: Vec<[f64; 2]>,
    },
    /// `polygon`.
    Polygon {
        /// The points.
        points: Vec<[f64; 2]>,
    },
    /// `g`.
    Group {
        /// The shapes in the group.
        children: Vec<Shape>,
    },
}

impl ShapeKind {
    /// The SVG element's name.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Path { .. } => "path",
            Self::Rect { .. } => "rect",
            Self::Circle { .. } => "circle",
            Self::Ellipse { .. } => "ellipse",
            Self::Line { .. } => "line",
            Self::Polyline { .. } => "polyline",
            Self::Polygon { .. } => "polygon",
            Self::Group { .. } => "g",
        }
    }

    /// Whether `name` is one of these shapes.
    pub(crate) fn is_name(name: &str) -> bool {
        matches!(
            name,
            "path" | "rect" | "circle" | "ellipse" | "line" | "polyline" | "polygon" | "g"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_names_round_trip() {
        assert_eq!(Tag::ALL.len(), 45);
        for &tag in Tag::ALL {
            assert_eq!(Tag::from_name(tag.name()), Some(tag));
        }
        assert_eq!(Tag::from_name("section"), Some(Tag::Section));
        assert_eq!(Tag::from_name("form"), None);
        assert_eq!(Tag::from_name("DIV"), None);
        assert_eq!(Tag::from_name("img"), None);
        assert!(Tag::Br.is_void() && Tag::Hr.is_void() && !Tag::Div.is_void());
        assert!(Tag::Td.has_col_span() && Tag::Th.has_col_span() && !Tag::Tr.has_col_span());
    }

    #[test]
    fn node_names_props_and_ids() {
        let element: Node = Element::new(Tag::Div).id("a").into();
        assert_eq!(element.name(), "div");
        assert_eq!(element.id(), Some("a"));
        assert_eq!(Node::text("x").name(), "#text");
        assert!(Node::text("x").props().is_none());
        assert_eq!(Node::page_number().name(), "PageNumber");
        assert_eq!(Node::page_count().name(), "PageCount");
        let image: Node = Image::new(ImageSource::Key("logo".into()))
            .class_name("h-8")
            .into();
        assert_eq!(image.name(), "img");
        assert_eq!(image.props().map(|p| p.class_name.as_str()), Some("h-8"));
        let vector: Node = Vector::new().style("width", 24.0).into();
        assert_eq!(vector.name(), "svg");
        assert_eq!(
            vector.props().map(|p| p.style.clone()),
            Some(vec![("width".into(), StyleValue::Number(24.0))])
        );
        assert_eq!(Node::from(Text::PageCount), Node::page_count());
    }

    #[test]
    fn element_builders() {
        let cell = Element::new(Tag::Td)
            .col_span(2)
            .children([Node::text("a"), Node::text("b")])
            .child(Element::new(Tag::Br));
        assert_eq!(cell.col_span, Some(2));
        assert_eq!(cell.children.len(), 3);
        let link = Element::new(Tag::A).href(Href::Anchor("top".into()));
        assert_eq!(link.href, Some(Href::Anchor("top".into())));
    }

    #[test]
    fn href_parse() {
        assert_eq!(
            Href::parse("https://opentechf.org"),
            Ok(Href::Url("https://opentechf.org".into()))
        );
        assert_eq!(Href::parse("#totals"), Ok(Href::Anchor("totals".into())));
        assert_eq!(
            Href::parse("mailto:a@b"),
            Ok(Href::Url("mailto:a@b".into()))
        );
        for bad in ["http://x.org", "javascript:alert(1)", "sms:1", "x", ""] {
            let error = Href::parse(bad).unwrap_err();
            assert_eq!(error.code(), crate::ErrorCode::Unsupported, "{bad}");
        }
        assert_eq!(
            Href::parse("https://").unwrap_err().code(),
            crate::ErrorCode::Unsupported
        );
        assert_eq!(
            Href::parse("#").unwrap_err().code(),
            crate::ErrorCode::Invalid
        );
    }

    #[test]
    fn line_caps_and_joins() {
        for cap in [LineCap::Butt, LineCap::Round, LineCap::Square] {
            assert_eq!(LineCap::from_name(cap.name()), Some(cap));
        }
        for join in [LineJoin::Miter, LineJoin::Round, LineJoin::Bevel] {
            assert_eq!(LineJoin::from_name(join.name()), Some(join));
        }
        assert_eq!(LineCap::from_name("Round"), None);
        assert_eq!(LineJoin::from_name("arcs"), None);
    }

    #[test]
    fn shapes() {
        let group = Shape::group(vec![
            Shape::rect(0.0, 0.0, 1.0, 1.0),
            Shape::circle(1.0, 1.0, 1.0),
            Shape::line(0.0, 0.0, 1.0, 1.0),
            Shape::path("M0 0").paint(Paint::new().stroke_linecap(LineCap::Round)),
        ]);
        assert_eq!(group.name(), "g");
        let ShapeKind::Group { children } = &group.kind else {
            panic!("not a group");
        };
        let names: Vec<_> = children.iter().map(Shape::name).collect();
        assert_eq!(names, ["rect", "circle", "line", "path"]);
        for name in [
            "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "g",
        ] {
            assert!(ShapeKind::is_name(name));
        }
        assert!(!ShapeKind::is_name("text"));
        assert_eq!(Shape::ellipse(1.0, 2.0, 3.0, 4.0).kind.name(), "ellipse");
        let poly = ShapeKind::Polygon { points: vec![] };
        assert_eq!(poly.name(), "polygon");
        assert_eq!(ShapeKind::Polyline { points: vec![] }.name(), "polyline");
    }

    #[test]
    fn vector_builders() {
        let v = Vector::default()
            .size(24.0, 24.0)
            .view_box(ViewBox::new(0.0, 0.0, 24.0, 24.0))
            .paint(
                Paint::new()
                    .fill("none")
                    .stroke("red")
                    .stroke_linejoin(LineJoin::Bevel),
            )
            .id("icon");
        assert_eq!((v.width, v.height), (Some(24.0), Some(24.0)));
        assert_eq!(v.paint.fill.as_deref(), Some("none"));
        assert_eq!(v.props.id.as_deref(), Some("icon"));
    }
}
