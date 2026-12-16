//! End-to-end: JSON and Rust-built trees through `Tree`, every rule and every
//! limit, and the paths errors carry.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_typeset_tree::{
    Dir, Element, ErrorCode, Href, Image, ImageSource, Limit, Limits, LineCap, LineJoin,
    MAX_DEPTH_CEILING, Node, Paint, Shape, ShapeKind, StyleValue, Tag, Text, Tree, Vector, ViewBox,
    is_language_tag,
};

fn read(json: &str) -> Result<Tree, otf_typeset_tree::Error> {
    Tree::from_json(json.as_bytes())
}

/// The error message for `json`, which must fail.
fn error(json: &str) -> String {
    read(json).unwrap_err().to_string()
}

#[test]
fn plan_example_reads_into_the_same_tree_as_the_builders() {
    let json = r##"{ "type": "div", "className": "flex gap-4 p-6", "style": { "width": 320, "border": "1px solid #ccc" },
      "id": "totals", "children": [
        { "type": "#text", "text": "Total" },
        { "type": "img", "src": "logo", "className": "h-8" },
        { "type": "PageNumber" },
        { "type": "PageCount" } ] }"##;
    let tree = read(json).unwrap();
    let expected = Element::new(Tag::Div)
        .class_name("flex gap-4 p-6")
        .style("width", 320.0)
        .style("border", "1px solid #ccc")
        .id("totals")
        .child(Node::text("Total"))
        .child(Image::new(ImageSource::Key("logo".into())).class_name("h-8"))
        .child(Node::page_number())
        .child(Node::page_count());
    assert_eq!(tree.root(), &Node::Element(expected.clone()));
    assert_eq!(Tree::new(expected.into()).unwrap(), tree);
}

#[test]
fn every_tag_reads() {
    for &tag in Tag::ALL {
        let json = format!(r##"{{ "type": "{}" }}"##, tag.name());
        let tree = read(&json).unwrap();
        assert_eq!(tree.root(), &Node::Element(Element::new(tag)));
    }
}

#[test]
fn links_and_table_cells() {
    let tree = read(
        r##"{ "type": "div", "children": [
            { "type": "h1", "id": "top" },
            { "type": "a", "href": "https://opentechf.org/" },
            { "type": "a", "href": "#top" },
            { "type": "table", "children": [{ "type": "tr", "children": [
                { "type": "td", "colSpan": 2 },
                { "type": "th", "colspan": "3" } ] }] } ] }"##,
    )
    .unwrap();
    let Node::Element(root) = tree.root() else {
        panic!("not an element")
    };
    let hrefs: Vec<_> = root
        .children
        .iter()
        .filter_map(|child| match child {
            Node::Element(element) => element.href.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(
        hrefs,
        [
            Href::Url("https://opentechf.org/".into()),
            Href::Anchor("top".into())
        ]
    );
    let Node::Element(table) = &root.children[3] else {
        panic!("not an element")
    };
    let Node::Element(row) = &table.children[0] else {
        panic!("not an element")
    };
    let spans: Vec<_> = row
        .children
        .iter()
        .map(|cell| match cell {
            Node::Element(cell) => cell.col_span,
            _ => None,
        })
        .collect();
    assert_eq!(spans, [Some(2), Some(3)]);
}

#[test]
fn lucide_icons_read_in_jsx_and_svg_spellings() {
    // Lucide's "circle-check", as its JSX components write it (camelCase
    // props, numeric strings) ...
    let jsx = r##"{ "type": "svg", "xmlns": "http://www.w3.org/2000/svg", "width": "24", "height": "24",
        "viewBox": "0 0 24 24", "fill": "none", "stroke": "currentColor", "strokeWidth": 2,
        "strokeLinecap": "round", "strokeLinejoin": "round", "className": "size-4 text-green-600",
        "children": [
          { "type": "circle", "cx": "12", "cy": "12", "r": "10" },
          { "type": "path", "d": "m9 12 2 2 4-4" } ] }"##;
    // ... and as its SVG files do.
    let svg = r##"{ "type": "svg", "width": 24, "height": 24, "viewBox": "0,0,24,24", "fill": "none",
        "stroke": "currentColor", "stroke-width": "2", "stroke-linecap": "round",
        "stroke-linejoin": "round", "className": "size-4 text-green-600",
        "children": [
          { "type": "circle", "cx": 12, "cy": 12, "r": 10 },
          { "type": "path", "d": "m9 12 2 2 4-4" } ] }"##;
    let expected = Vector::new()
        .size(24.0, 24.0)
        .view_box(ViewBox::new(0.0, 0.0, 24.0, 24.0))
        .paint(
            Paint::new()
                .fill("none")
                .stroke("currentColor")
                .stroke_width(2.0)
                .stroke_linecap(LineCap::Round)
                .stroke_linejoin(LineJoin::Round),
        )
        .class_name("size-4 text-green-600")
        .shape(Shape::circle(12.0, 12.0, 10.0))
        .shape(Shape::path("m9 12 2 2 4-4"));
    assert_eq!(read(jsx).unwrap().root(), &Node::Vector(expected.clone()));
    assert_eq!(read(svg).unwrap().root(), &Node::Vector(expected));
}

#[test]
fn every_shape_reads() {
    let tree = read(
        r##"{ "type": "svg", "viewBox": "0 0 10 10", "children": [
            { "type": "rect", "width": 4, "height": "5", "rx": 1, "fill": "red" },
            { "type": "line", "x1": 1, "y2": 9, "stroke": "blue", "strokeLinecap": "square" },
            { "type": "polyline", "points": "0,0 5,5 10,0" },
            { "type": "g", "stroke-linejoin": "bevel", "children": [
                { "type": "polygon", "points": "0 0 1 1 2 0" } ] } ] }"##,
    )
    .unwrap();
    let Node::Vector(vector) = tree.root() else {
        panic!("not a vector")
    };
    let kinds: Vec<_> = vector
        .children
        .iter()
        .map(|shape| shape.kind.clone())
        .collect();
    assert_eq!(
        kinds,
        [
            ShapeKind::Rect {
                x: 0.0,
                y: 0.0,
                width: 4.0,
                height: 5.0,
                rx: Some(1.0),
                ry: None
            },
            ShapeKind::Line {
                x1: 1.0,
                y1: 0.0,
                x2: 0.0,
                y2: 9.0
            },
            ShapeKind::Polyline {
                points: vec![[0.0, 0.0], [5.0, 5.0], [10.0, 0.0]]
            },
            ShapeKind::Group {
                children: vec![Shape::new(ShapeKind::Polygon {
                    points: vec![[0.0, 0.0], [1.0, 1.0], [2.0, 0.0]]
                })]
            },
        ]
    );
    assert_eq!(vector.children[0].paint.fill.as_deref(), Some("red"));
    assert_eq!(
        vector.children[1].paint.stroke_linecap,
        Some(LineCap::Square)
    );
    assert_eq!(
        vector.children[3].paint.stroke_linejoin,
        Some(LineJoin::Bevel)
    );
}

#[test]
fn text_stays_text() {
    let tree = read(
        r##"{ "type": "p", "children": [{ "type": "#text", "text": "<b>not bold</b> &amp;" }] }"##,
    )
    .unwrap();
    let Node::Element(p) = tree.root() else {
        panic!("not an element")
    };
    assert_eq!(
        p.children,
        [Node::Text(Text::Literal("<b>not bold</b> &amp;".into()))]
    );
}

#[test]
fn errors_name_the_node_by_path() {
    // Same-named siblings are numbered; other names do not count.
    assert_eq!(
        error(
            r##"{ "type": "div", "children": [
                { "type": "p" }, { "type": "span" },
                { "type": "p", "children": [{ "type": "#text", "text": "a" }, { "type": "float" }] } ] }"##
        ),
        r##"ERR_TYPESET_UNSUPPORTED: tag "float" at div > p[2] > float[1]"##
    );
    // A node with an id is named by it.
    assert_eq!(
        error(
            r##"{ "type": "div", "id": "invoice", "children": [{ "type": "p", "class": "x" }] }"##
        ),
        r##"ERR_TYPESET_UNSUPPORTED: property "class" on <p> at div#invoice > p[1]. Hint: Use `className`."##
    );
    // Shapes have paths too.
    assert_eq!(
        error(
            r##"{ "type": "svg", "children": [{ "type": "g", "children": [{ "type": "text" }] }] }"##
        ),
        r##"ERR_TYPESET_UNSUPPORTED: SVG element "text" at svg > g[1] > text[1]"##
    );
    assert_eq!(
        error(
            r##"{ "type": "svg", "children": [{ "type": "g", "children": [{ "type": "ellipse" }] }] }"##
        ),
        r##"ERR_TYPESET_INVALID: <ellipse> needs "rx" at svg > g[1] > ellipse[1]"##
    );
}

#[test]
fn the_first_error_in_document_order_wins() {
    assert_eq!(
        error(r##"{ "type": "div", "children": [{ "type": "dialog" }, { "type": "menu" }] }"##),
        r##"ERR_TYPESET_UNSUPPORTED: tag "dialog" at div > dialog[1]. Hint: Send only the content to draw: a tree of `div`, `p`, `span` and the other supported tags. Styles go in `className` or `style`."##
    );
}

#[test]
fn unsupported_input_is_refused_never_dropped() {
    for (json, message) in [
        (r##"{ "type": "form" }"##, r##"tag "form""##),
        (r##"{ "type": "Div" }"##, r##"tag "Div""##),
        (
            r##"{ "type": "path", "d": "M0 0" }"##,
            "<path> outside <svg>",
        ),
        (
            r##"{ "type": "div", "onClick": "x" }"##,
            r##"property "onClick" on <div>"##,
        ),
        (
            r##"{ "type": "div", "key": "1" }"##,
            r##"property "key" on <div>"##,
        ),
        (
            r##"{ "type": "div", "href": "#x" }"##,
            r##"property "href" on <div>"##,
        ),
        (
            r##"{ "type": "td", "rowSpan": 2 }"##,
            r##"property "rowSpan" on <td>"##,
        ),
        (
            r##"{ "type": "img", "src": "a", "children": [] }"##,
            r##"property "children" on <img>"##,
        ),
        (
            r##"{ "type": "#text", "text": "a", "className": "x" }"##,
            r##"property "className" on <#text>"##,
        ),
        (
            r##"{ "type": "PageNumber", "format": "roman" }"##,
            r##"property "format" on <PageNumber>"##,
        ),
        (
            r##"{ "type": "a", "href": "http://x.org" }"##,
            r##"href "http://x.org""##,
        ),
        (
            r##"{ "type": "a", "href": "javascript:alert(1)" }"##,
            "href \"javascript:",
        ),
        (
            r##"{ "type": "svg", "xmlns": "http://example.org" }"##,
            r##"xmlns "http://example.org""##,
        ),
        (
            r##"{ "type": "svg", "strokeLinecap": "butts" }"##,
            r##"stroke-linecap "butts""##,
        ),
        (
            r##"{ "type": "svg", "strokeLinejoin": "arcs" }"##,
            r##"stroke-linejoin "arcs""##,
        ),
        (
            r##"{ "type": "svg", "transform": "rotate(4)" }"##,
            r##"property "transform" on <svg>"##,
        ),
        (
            r##"{ "type": "svg", "children": [{ "type": "path", "d": "M0 0", "transform": "x" }] }"##,
            r##"property "transform" on <path>"##,
        ),
    ] {
        let error = read(json).unwrap_err();
        assert_eq!(error.code(), ErrorCode::Unsupported, "{json}: {error}");
        assert!(error.message().contains(message), "{json}: {error}");
    }
}

#[test]
fn invalid_input_is_refused() {
    for (json, message) in [
        ("[]", "a node must be an object, not an array"),
        (r##"{ "className": "x" }"##, r##"a node needs a "type""##),
        (
            r##"{ "type": 1 }"##,
            r##""type" must be a string, not a number"##,
        ),
        (
            r##"{ "type": "div", "children": [1] }"##,
            "a node must be an object, not a number",
        ),
        (
            r##"{ "type": "div", "children": {} }"##,
            r##""children" must be an array, not an object"##,
        ),
        (
            r##"{ "type": "div", "className": ["a"] }"##,
            r##""className" must be a string, not an array"##,
        ),
        (
            r##"{ "type": "div", "id": 7 }"##,
            r##""id" must be a string, not a number"##,
        ),
        (r##"{ "type": "div", "id": "" }"##, r##""id" is empty"##),
        (
            r##"{ "type": "div", "id": "a b" }"##,
            r##"id "a b" has whitespace"##,
        ),
        (
            r##"{ "type": "div", "style": "color: red" }"##,
            r##""style" must be an object, not a string"##,
        ),
        (
            r##"{ "type": "div", "style": { "width": null } }"##,
            r##"style "width" must be a number or a string, not null"##,
        ),
        (r##"{ "type": "#text" }"##, r##"a #text node needs "text""##),
        (r##"{ "type": "img" }"##, r##"<img> needs "src""##),
        (
            r##"{ "type": "img", "src": "" }"##,
            r##"<img> "src" is empty"##,
        ),
        (
            r##"{ "type": "br", "children": [{ "type": "#text", "text": "x" }] }"##,
            "<br> cannot have children",
        ),
        (
            r##"{ "type": "hr", "children": [{ "type": "hr" }] }"##,
            "<hr> cannot have children",
        ),
        (
            r##"{ "type": "a", "href": "#" }"##,
            "href \"#\" names no id",
        ),
        (
            r##"{ "type": "td", "colSpan": 0 }"##,
            "from 1 to 1000, not 0",
        ),
        (
            r##"{ "type": "td", "colSpan": 1.5 }"##,
            "from 1 to 1000, not 1.5",
        ),
        (
            r##"{ "type": "td", "colSpan": 1001 }"##,
            "from 1 to 1000, not 1001",
        ),
        (
            r##"{ "type": "td", "colSpan": "two" }"##,
            r##""colSpan" must be a number, not "two""##,
        ),
        (
            r##"{ "type": "td", "colSpan": 2, "colspan": 2 }"##,
            "given twice",
        ),
        (
            r##"{ "type": "svg", "strokeWidth": 1, "stroke-width": 1 }"##,
            "given twice",
        ),
        (
            r##"{ "type": "svg", "strokeWidth": -1 }"##,
            r##""strokeWidth" must not be negative"##,
        ),
        (
            r##"{ "type": "svg", "width": "24px" }"##,
            r##""width" must be a number, not "24px""##,
        ),
        (
            r##"{ "type": "svg", "width": true }"##,
            r##""width" must be a number, not a boolean"##,
        ),
        (
            r##"{ "type": "svg", "viewBox": "0 0 24" }"##,
            r##""viewBox" must be four numbers"##,
        ),
        (
            r##"{ "type": "svg", "viewBox": "0 0 0 24" }"##,
            "must be positive",
        ),
        (
            r##"{ "type": "svg", "fill": " " }"##,
            r##""fill" is empty"##,
        ),
        (
            r##"{ "type": "svg", "children": [{ "type": "circle" }] }"##,
            r##"<circle> needs "r""##,
        ),
        (
            r##"{ "type": "svg", "children": [{ "type": "circle", "r": -2 }] }"##,
            r##""r" must not be negative"##,
        ),
        (
            r##"{ "type": "svg", "children": [{ "type": "rect", "width": 1 }] }"##,
            r##"<rect> needs "height""##,
        ),
        (
            r##"{ "type": "svg", "children": [{ "type": "path" }] }"##,
            r##"<path> needs "d""##,
        ),
        (
            r##"{ "type": "svg", "children": [{ "type": "polygon", "points": "1 2 3" }] }"##,
            "pairs of numbers",
        ),
        (
            r##"{ "type": "svg", "children": [{ "type": "polyline" }] }"##,
            r##"<polyline> needs "points""##,
        ),
        (
            r##"{ "type": "svg", "children": ["path"] }"##,
            "an SVG element must be an object, not a string",
        ),
        (
            r##"{ "type": "svg", "children": [{ "d": "M0 0" }] }"##,
            r##"an SVG element needs a "type""##,
        ),
    ] {
        let error = read(json).unwrap_err();
        assert_eq!(error.code(), ErrorCode::Invalid, "{json}: {error}");
        assert!(error.message().contains(message), "{json}: {error}");
    }
}

#[test]
fn ids_are_unique_and_links_land() {
    assert_eq!(
        error(
            r##"{ "type": "div", "children": [{ "type": "p", "id": "a" }, { "type": "span", "id": "a" }] }"##
        ),
        r##"ERR_TYPESET_INVALID: id "a" is used twice at div > span#a"##
    );
    assert_eq!(
        error(r##"{ "type": "div", "children": [{ "type": "a", "href": "#nowhere" }] }"##),
        r##"ERR_TYPESET_INVALID: link to "#nowhere" matches no id at div > a[1]"##
    );
    // A link may come before its target.
    assert!(read(r##"{ "type": "div", "children": [{ "type": "a", "href": "#end" }, { "type": "p", "id": "end" }] }"##).is_ok());
}

#[test]
fn rust_built_trees_meet_the_same_rules() {
    let cases: Vec<(Node, &str)> = vec![
        (
            Element::new(Tag::Div).href(Href::Anchor("x".into())).into(),
            "<div> cannot have an href",
        ),
        (
            Element::new(Tag::A)
                .href(Href::Url("http://x.org".into()))
                .into(),
            "href \"http://x.org\"",
        ),
        (
            Element::new(Tag::A)
                .href(Href::Anchor(String::new()))
                .into(),
            "names no id",
        ),
        (
            Element::new(Tag::Div).col_span(2).into(),
            "<div> cannot have a colSpan",
        ),
        (Element::new(Tag::Td).col_span(0).into(), "not 0"),
        (
            Element::new(Tag::Div).style("width", f64::NAN).into(),
            "style \"width\" is not a finite number",
        ),
        (
            Element::new(Tag::Div)
                .style("width", 1.0)
                .style("width", 2.0)
                .into(),
            "style \"width\" is given twice",
        ),
        (
            Element::new(Tag::Div).style("", 1.0).into(),
            "a style key is empty",
        ),
        (
            Image::new(ImageSource::Bytes(Vec::new())).into(),
            "<img> has no image bytes",
        ),
        (
            Vector::new()
                .view_box(ViewBox::new(f64::INFINITY, 0.0, 1.0, 1.0))
                .into(),
            "\"viewBox\" is not a finite number",
        ),
        (
            Vector::new().size(-1.0, 1.0).into(),
            "\"width\" must not be negative",
        ),
        (
            Vector::new().size(1.0, f64::NAN).into(),
            "\"height\" is not a finite number",
        ),
        (
            Vector::new().shape(Shape::rect(0.0, 0.0, -1.0, 1.0)).into(),
            "\"width\" must not be negative",
        ),
        (
            Vector::new()
                .shape(Shape::new(ShapeKind::Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                    rx: Some(-1.0),
                    ry: None,
                }))
                .into(),
            "\"rx\" must not be negative",
        ),
        (
            Vector::new()
                .shape(Shape::new(ShapeKind::Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                    rx: None,
                    ry: Some(-1.0),
                }))
                .into(),
            "\"ry\" must not be negative",
        ),
        (
            Vector::new()
                .shape(Shape::line(0.0, f64::NAN, 0.0, 0.0))
                .into(),
            "\"y1\" is not a finite number",
        ),
        (
            Vector::new()
                .shape(Shape::circle(f64::NAN, 0.0, 1.0))
                .into(),
            "\"cx\" is not a finite number",
        ),
        (
            Vector::new()
                .shape(Shape::new(ShapeKind::Polygon {
                    points: vec![[0.0, f64::NAN]],
                }))
                .into(),
            "\"points\" is not a finite number",
        ),
        (
            Vector::new()
                .shape(Shape::path("M0 0").paint(Paint::new().stroke_width(f64::NAN)))
                .into(),
            "\"strokeWidth\" is not a finite number",
        ),
    ];
    for (node, message) in cases {
        let error = Tree::new(node).unwrap_err();
        assert_ne!(error.code(), ErrorCode::Limit, "{error}");
        assert!(error.message().contains(message), "{message}: {error}");
        assert!(error.path().is_some(), "{error}");
    }
}

#[test]
fn style_values_keep_their_types() {
    let tree = read(r##"{ "type": "div", "style": { "width": 320, "color": "red" } }"##).unwrap();
    assert_eq!(
        tree.root().props().unwrap().style,
        [
            ("width".to_owned(), StyleValue::Number(320.0)),
            ("color".to_owned(), StyleValue::String("red".into()))
        ]
    );
}

#[test]
fn json_syntax_errors_carry_no_node_path() {
    let error = read("{ \"type\": \"div\", }").unwrap_err();
    assert_eq!(error.code(), ErrorCode::Invalid);
    assert!(error.path().is_none());
    assert!(error.message().starts_with("JSON: expected a string key"));
}

// ---- Limits: every one, through JSON and through the Rust API. ----

/// `n` empty `p` children under a `div`.
fn wide(n: usize) -> String {
    let children = vec![r##"{"type":"p"}"##; n].join(",");
    format!(r##"{{"type":"div","children":[{children}]}}"##)
}

/// A chain of `depth` nested `div`s.
fn deep_json(depth: usize) -> String {
    let mut json = String::from(r##"{"type":"div"}"##);
    for _ in 1..depth {
        json = format!(r##"{{"type":"div","children":[{json}]}}"##);
    }
    json
}

fn deep_node(depth: usize) -> Node {
    let mut node = Element::new(Tag::Div);
    for _ in 1..depth {
        node = Element::new(Tag::Div).child(node);
    }
    node.into()
}

#[test]
fn limit_input_bytes() {
    let json = wide(3);
    let fits = Limits::new().max_input_bytes(json.len());
    assert!(Tree::from_json_with_limits(json.as_bytes(), &fits).is_ok());
    let over = Limits::new().max_input_bytes(json.len() - 1);
    let error = Tree::from_json_with_limits(json.as_bytes(), &over).unwrap_err();
    assert_eq!(error.limit(), Some(Limit::InputBytes));
    assert_eq!(
        error.to_string(),
        format!(
            "ERR_TYPESET_LIMIT: input is over {} bytes (limit max_input_bytes)",
            json.len() - 1
        )
    );
}

#[test]
fn limit_json_values() {
    // The div, its "type" and "children" values, and per child an object and
    // its "type": 3 + 2n.
    let json = wide(4);
    let fits = Limits::new().max_json_values(11);
    assert!(Tree::from_json_with_limits(json.as_bytes(), &fits).is_ok());
    let error = Tree::from_json_with_limits(json.as_bytes(), &Limits::new().max_json_values(10))
        .unwrap_err();
    assert_eq!(error.limit(), Some(Limit::JsonValues));
}

#[test]
fn limit_nodes() {
    let json = wide(9);
    let fits = Limits::new().max_nodes(10);
    assert!(Tree::from_json_with_limits(json.as_bytes(), &fits).is_ok());
    let error =
        Tree::from_json_with_limits(json.as_bytes(), &Limits::new().max_nodes(9)).unwrap_err();
    assert_eq!(
        error.to_string(),
        "ERR_TYPESET_LIMIT: more than 9 nodes (limit max_nodes) at div > p[9]"
    );
    // Shapes and text count.
    let icon = Vector::new()
        .shape(Shape::group(vec![Shape::path("M0 0")]))
        .into();
    let error = Tree::with_limits(icon, &Limits::new().max_nodes(2)).unwrap_err();
    assert_eq!(error.limit(), Some(Limit::Nodes));
    assert_eq!(error.path().unwrap().to_string(), "svg > g[1] > path[1]");
}

#[test]
fn limit_depth() {
    let limits = Limits::new().max_depth(5);
    assert!(Tree::from_json_with_limits(deep_json(5).as_bytes(), &limits).is_ok());
    // One level too deep: the tree is read, then refused with a path.
    let error = Tree::from_json_with_limits(deep_json(6).as_bytes(), &limits).unwrap_err();
    assert_eq!(error.limit(), Some(Limit::Depth));
    assert_eq!(
        error.to_string(),
        "ERR_TYPESET_LIMIT: nested deeper than 5 levels (limit max_depth) at div > div[1] > div[1] > div[1] > div[1] > div[1]"
    );
    // Far too deep: refused while reading, before any node exists.
    let error = Tree::from_json_with_limits(deep_json(50).as_bytes(), &limits).unwrap_err();
    assert_eq!(error.limit(), Some(Limit::Depth));
    assert!(error.path().is_none());
    // Rust-built trees, checked without recursion.
    assert!(Tree::with_limits(deep_node(5), &limits).is_ok());
    let error = Tree::with_limits(deep_node(6), &limits).unwrap_err();
    assert_eq!(error.limit(), Some(Limit::Depth));
    // Shapes count.
    let icon = Vector::new()
        .shape(Shape::group(vec![Shape::group(vec![])]))
        .into();
    let error = Tree::with_limits(icon, &Limits::new().max_depth(2)).unwrap_err();
    assert_eq!(error.limit(), Some(Limit::Depth));
}

#[test]
fn the_deepest_tree_the_ceiling_allows_reads_on_a_test_thread() {
    // Test threads have 2 MiB stacks; the deepest allowed tree must read and
    // check on one, in a debug build.
    let limits = Limits::new().max_depth(usize::MAX);
    let tree = Tree::from_json_with_limits(deep_json(MAX_DEPTH_CEILING).as_bytes(), &limits);
    assert!(tree.is_ok());
    let error = Tree::from_json_with_limits(deep_json(MAX_DEPTH_CEILING + 1).as_bytes(), &limits)
        .unwrap_err();
    assert_eq!(error.limit(), Some(Limit::Depth));
    // A Rust-built tree far past the ceiling is refused, not recursed into.
    let error = Tree::with_limits(deep_node(MAX_DEPTH_CEILING * 3), &limits).unwrap_err();
    assert_eq!(error.limit(), Some(Limit::Depth));
}

#[test]
fn limit_text_bytes() {
    let json = r##"{ "type": "p", "children": [
        { "type": "#text", "text": "abc" }, { "type": "#text", "text": "dé" } ] }"##;
    let fits = Limits::new().max_text_bytes(6);
    assert!(Tree::from_json_with_limits(json.as_bytes(), &fits).is_ok());
    let error =
        Tree::from_json_with_limits(json.as_bytes(), &Limits::new().max_text_bytes(5)).unwrap_err();
    assert_eq!(
        error.to_string(),
        "ERR_TYPESET_LIMIT: more than 5 bytes of text (limit max_text_bytes) at p > #text[2]"
    );
}

#[test]
fn default_limits_take_a_large_document() {
    // 20,000 rows of three cells: a long statement, well inside the defaults.
    let row = r##"{"type":"tr","children":[{"type":"td","children":[{"type":"#text","text":"2026-12-15"}]},{"type":"td","children":[{"type":"#text","text":"Coffee"}]},{"type":"td","className":"text-right","children":[{"type":"#text","text":"4.50"}]}]}"##;
    let rows = vec![row; 20_000].join(",");
    let json =
        format!(r##"{{"type":"table","children":[{{"type":"tbody","children":[{rows}]}}]}}"##);
    let tree = read(&json).unwrap();
    let Node::Element(table) = tree.root() else {
        panic!("not an element")
    };
    let Node::Element(body) = &table.children[0] else {
        panic!("not an element")
    };
    assert_eq!(body.children.len(), 20_000);
}

// ---- dir and lang ----------------------------------------------------------

#[test]
fn dir_and_lang_read_from_json_and_match_the_builders() {
    let tree = read(
        r#"{"type": "div", "dir": "rtl", "lang": "he-IL", "children": [
            {"type": "p", "dir": "auto", "lang": "en"},
            {"type": "img", "src": "logo", "dir": "ltr"}]}"#,
    )
    .unwrap();
    let expected = Element::new(Tag::Div)
        .dir(Dir::Rtl)
        .lang("he-IL")
        .child(Element::new(Tag::P).dir(Dir::Auto).lang("en"))
        .child(Image::new(ImageSource::Key("logo".into())).dir(Dir::Ltr));
    assert_eq!(tree.root(), &Node::Element(expected));
    // The root's lang is the document's.
    assert_eq!(tree.lang(), Some("he-IL"));
    assert_eq!(read(r#"{"type": "div"}"#).unwrap().lang(), None);
}

#[test]
fn bad_dir_and_lang_are_invalid() {
    let e = error(r#"{"type": "div", "dir": "RTL"}"#);
    assert!(e.starts_with("ERR_TYPESET_INVALID"), "{e}");
    assert!(e.contains(r#"dir "RTL""#), "{e}");
    let e = error(r#"{"type": "div", "dir": 1}"#);
    assert!(e.starts_with("ERR_TYPESET_INVALID"), "{e}");
    for lang in [
        "",
        "e",
        "english language",
        "en_US",
        "123",
        "en--US",
        "en-",
        "-en",
        "en-abcdefghi",
    ] {
        let e = error(&format!(
            r#"{{"type": "div", "children": [{{"type": "p", "lang": "{lang}"}}]}}"#
        ));
        assert!(e.starts_with("ERR_TYPESET_INVALID"), "{lang:?}: {e}");
        assert!(e.contains("BCP 47"), "{e}");
        assert!(e.ends_with("at div > p[1]"), "{e}");
    }
    // Built in Rust, too.
    let e = Tree::new(Element::new(Tag::Div).lang("en US").into()).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
}

#[test]
fn lang_takes_the_shape_of_bcp_47() {
    for ok in [
        "en",
        "he-IL",
        "sr-Latn",
        "zh-Hant-TW",
        "de-CH-1996",
        "x-klingon",
        "i-navajo",
        "EN-us",
        "es-419",
    ] {
        assert!(is_language_tag(ok), "{ok}");
        read(&format!(r#"{{"type": "div", "lang": "{ok}"}}"#)).unwrap();
    }
    assert!(!is_language_tag(&"a".repeat(65)));
}

#[test]
fn table_parts_not_yet_supported_are_errors() {
    for (json, message) in [
        (
            r#"{"type": "table", "children": [{"type": "caption"}]}"#,
            "ERR_TYPESET_UNSUPPORTED: tag \"caption\" at table > caption[1]",
        ),
        (
            r#"{"type": "table", "children": [{"type": "colgroup", "children": [{"type": "col"}]}]}"#,
            "ERR_TYPESET_UNSUPPORTED: tag \"colgroup\" at table > colgroup[1]",
        ),
        (
            r#"{"type": "table", "children": [{"type": "col"}]}"#,
            "ERR_TYPESET_UNSUPPORTED: tag \"col\" at table > col[1]",
        ),
        (
            r#"{"type": "tr", "children": [{"type": "td", "rowSpan": 2}]}"#,
            "ERR_TYPESET_UNSUPPORTED: property \"rowSpan\" on <td> at tr > td[1]",
        ),
        (
            r#"{"type": "th", "rowspan": 2}"#,
            "ERR_TYPESET_UNSUPPORTED: property \"rowspan\" on <th> at th",
        ),
    ] {
        let e = Tree::from_json(json.as_bytes()).unwrap_err();
        let hint = e.hint().unwrap_or_else(|| panic!("no hint: {e}"));
        assert!(hint.contains("not supported yet"), "{hint}");
        assert_eq!(e.to_string(), format!("{message}. Hint: {hint}"));
        assert!(
            e.subject()
                .is_some_and(|s| message.contains(&format!("\"{s}\""))),
            "{e}"
        );
    }
}

#[test]
fn mailto_and_tel_links_are_checked() {
    let link = |href: &str| Href::parse(href);
    for good in [
        "mailto:billing@opentechf.org",
        "mailto:a@x.org,b@y.example?subject=Invoice%2042&body=Hi",
        "MAILTO:a%40x.org",
        "mailto:user@[192.0.2.1]",
        "tel:+1-555-0100",
        "tel:+44(20)7946.0958",
        "tel:+1-555-0100;ext=42",
        "tel:7946-0958;phone-context=+44-20",
        "TEL:+4930123456",
    ] {
        assert_eq!(link(good), Ok(Href::Url(good.into())), "{good}");
    }
    for (bad, why) in [
        ("mailto:", "no address"),
        ("mailto:?subject=x", "no address"),
        ("mailto:billing", "no @"),
        ("mailto:@x.org", "is not an address"),
        ("mailto:a@", "is not an address"),
        ("mailto:a@-x.org", "is not a domain"),
        ("mailto:a@x..org", "is not a domain"),
        ("mailto:a b@x.org", "must be percent-encoded"),
        ("mailto:a@x.org?subject", "has no ="),
        ("mailto:a@x.org?=x", "has no name"),
        ("mailto:a@x.org%2", "two hex digits"),
        ("tel:", "is not a phone number"),
        ("tel:+", "is not a phone number"),
        ("tel:+1 555 0100", "must be percent-encoded"),
        ("tel:+1-555-CALL", "is not a phone number"),
        ("tel:555-0100", "without a phone-context"),
        ("tel:555;phone-context=", "an empty phone-context"),
        ("tel:+1555;=x", "has no name"),
    ] {
        let e = link(bad).unwrap_err();
        assert_eq!(e.code(), ErrorCode::Invalid, "{bad}: {e}");
        let text = e.to_string();
        assert!(
            text.contains(&format!("href \"{bad}\"")) && text.contains(why),
            "{bad}: {text}"
        );
    }
    // Other schemes stay unsupported.
    for other in ["sms:+15550100", "ftp://x.org", "http://x.org", "data:,x"] {
        assert_eq!(
            link(other).unwrap_err().code(),
            ErrorCode::Unsupported,
            "{other}"
        );
    }
    // Through JSON, with the node's path.
    let tree = Tree::from_json(
        br##"{ "type": "p", "children": [{ "type": "a", "href": "mailto:a@x.org" }] }"##,
    );
    assert!(tree.is_ok());
    let e =
        Tree::from_json(br##"{ "type": "p", "children": [{ "type": "a", "href": "tel:12" }] }"##)
            .unwrap_err();
    assert!(e.to_string().ends_with("at p > a[1]"), "{e}");
}
