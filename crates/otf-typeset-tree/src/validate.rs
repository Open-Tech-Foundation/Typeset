//! The rules every tree must meet, however it was built.
//!
//! The walk uses an explicit stack, not recursion, so a deep tree built in
//! Rust is refused at the depth limit instead of overflowing the stack.

use std::collections::{HashMap, HashSet};

use crate::error::Error;
use crate::limits::{Limit, Limits};
use crate::node::{Element, Href, ImageSource, Node, Paint, Props, Shape, ShapeKind, Text, Vector};
use crate::path::{NodePath, Segment};

enum Item<'a> {
    Node(&'a Node),
    Shape(&'a Shape),
}

struct Frame<'a> {
    item: Item<'a>,
    depth: usize,
    segment: Segment,
}

/// What the walk has seen so far.
struct State<'a> {
    text_bytes: usize,
    ids: HashSet<&'a str>,
    anchors: Vec<(&'a str, NodePath)>,
}

/// Checks the tree under `root` against the rules and `limits`. The first
/// problem in document order is the error.
pub(crate) fn validate(root: &Node, limits: &Limits) -> Result<(), Error> {
    let max_depth = limits.effective_depth();
    let mut stack = vec![Frame {
        item: Item::Node(root),
        depth: 1,
        segment: Segment::root(root.name()).with_id(root.id()),
    }];
    let mut path = NodePath::new();
    let mut nodes = 0usize;
    let mut state = State {
        text_bytes: 0,
        ids: HashSet::new(),
        anchors: Vec::new(),
    };
    while let Some(frame) = stack.pop() {
        path.truncate(frame.depth.saturating_sub(1));
        path.push(frame.segment);
        nodes += 1;
        if nodes > limits.max_nodes {
            return Err(Error::limit_exceeded(Limit::Nodes, limits.max_nodes).at(&path));
        }
        if frame.depth > max_depth {
            return Err(Error::limit_exceeded(Limit::Depth, limits.max_depth).at(&path));
        }
        let depth = frame.depth + 1;
        match frame.item {
            Item::Node(node) => {
                check_node(node, &mut state, limits, &path).map_err(|e| e.at(&path))?;
                match node {
                    Node::Element(element) => push_children(
                        &mut stack,
                        element
                            .children
                            .iter()
                            .map(|child| (Item::Node(child), child.name(), child.id())),
                        depth,
                    ),
                    Node::Vector(vector) => push_shapes(&mut stack, &vector.children, depth),
                    Node::Text(_) | Node::Image(_) => {}
                }
            }
            Item::Shape(shape) => {
                check_shape(shape).map_err(|e| e.at(&path))?;
                if let ShapeKind::Group { children } = &shape.kind {
                    push_shapes(&mut stack, children, depth);
                }
            }
        }
    }
    for (id, path) in state.anchors {
        if !state.ids.contains(id) {
            return Err(Error::invalid(format!("link to \"#{id}\" matches no id")).at(&path));
        }
    }
    Ok(())
}

fn push_shapes<'a>(stack: &mut Vec<Frame<'a>>, shapes: &'a [Shape], depth: usize) {
    push_children(
        stack,
        shapes
            .iter()
            .map(|shape| (Item::Shape(shape), shape.name(), None)),
        depth,
    );
}

/// Pushes children so the first is popped first, each numbered among its
/// same-named siblings.
fn push_children<'a>(
    stack: &mut Vec<Frame<'a>>,
    children: impl Iterator<Item = (Item<'a>, &'static str, Option<&'a str>)>,
    depth: usize,
) {
    let start = stack.len();
    let mut counts: HashMap<&'static str, usize> = HashMap::new();
    for (item, name, id) in children {
        let count = counts.entry(name).or_insert(0);
        *count += 1;
        stack.push(Frame {
            item,
            depth,
            segment: Segment::child(name, *count).with_id(id),
        });
    }
    if let Some(pushed) = stack.get_mut(start..) {
        pushed.reverse();
    }
}

fn check_node<'a>(
    node: &'a Node,
    state: &mut State<'a>,
    limits: &Limits,
    path: &NodePath,
) -> Result<(), Error> {
    if let Some(props) = node.props() {
        check_props(props, state)?;
    }
    match node {
        Node::Element(element) => check_element(element, state, path),
        Node::Text(Text::Literal(text)) => {
            state.text_bytes = state.text_bytes.saturating_add(text.len());
            if state.text_bytes > limits.max_text_bytes {
                return Err(Error::limit_exceeded(
                    Limit::TextBytes,
                    limits.max_text_bytes,
                ));
            }
            Ok(())
        }
        Node::Text(Text::PageNumber | Text::PageCount) => Ok(()),
        Node::Image(image) => match &image.src {
            ImageSource::Key(key) if key.is_empty() => {
                Err(Error::invalid("<img> \"src\" is empty"))
            }
            ImageSource::Bytes(bytes) if bytes.is_empty() => {
                Err(Error::invalid("<img> has no image bytes"))
            }
            ImageSource::Key(_) | ImageSource::Bytes(_) => Ok(()),
        },
        Node::Vector(vector) => check_vector(vector),
    }
}

fn check_props<'a>(props: &'a Props, state: &mut State<'a>) -> Result<(), Error> {
    if let Some(id) = &props.id {
        if id.is_empty() {
            return Err(Error::invalid("\"id\" is empty"));
        }
        if id.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(Error::invalid(format!(
                "id \"{}\" has whitespace or control characters",
                id.escape_debug()
            )));
        }
        if !state.ids.insert(id) {
            return Err(Error::invalid(format!("id \"{id}\" is used twice")));
        }
    }
    if let Some(lang) = &props.lang
        && !crate::node::is_language_tag(lang)
    {
        return Err(Error::invalid(format!(
            "lang \"{}\" is not a BCP 47 language tag",
            lang.escape_debug()
        )));
    }
    let mut keys = HashSet::new();
    for (key, value) in &props.style {
        if key.is_empty() {
            return Err(Error::invalid("a style key is empty"));
        }
        if !keys.insert(key.as_str()) {
            return Err(Error::invalid(format!("style \"{key}\" is given twice")));
        }
        if let crate::StyleValue::Number(number) = value
            && !number.is_finite()
        {
            return Err(Error::invalid(format!(
                "style \"{key}\" is not a finite number"
            )));
        }
    }
    Ok(())
}

fn check_element<'a>(
    element: &'a Element,
    state: &mut State<'a>,
    path: &NodePath,
) -> Result<(), Error> {
    let name = element.tag.name();
    if element.tag.is_void() && !element.children.is_empty() {
        return Err(Error::invalid(format!("<{name}> cannot have children")));
    }
    if let Some(href) = &element.href {
        if element.tag != crate::Tag::A {
            return Err(Error::invalid(format!(
                "<{name}> cannot have an href; only <a> can"
            )));
        }
        match href {
            Href::Url(url) => {
                Href::parse(url)?;
            }
            Href::Anchor(id) if id.is_empty() => {
                return Err(Error::invalid("href \"#\" names no id"));
            }
            Href::Anchor(id) => state.anchors.push((id, path.clone())),
        }
    }
    if let Some(span) = element.col_span {
        if !element.tag.has_col_span() {
            return Err(Error::invalid(format!(
                "<{name}> cannot have a colSpan; only <th> and <td> can"
            )));
        }
        if !(1..=1000).contains(&span) {
            return Err(Error::invalid(format!(
                "\"colSpan\" must be a whole number from 1 to 1000, not {span}"
            )));
        }
    }
    Ok(())
}

fn finite(name: &str, value: f64) -> Result<(), Error> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(Error::invalid(format!("\"{name}\" is not a finite number")))
    }
}

fn non_negative(name: &str, value: f64) -> Result<(), Error> {
    finite(name, value)?;
    if value < 0.0 {
        return Err(Error::invalid(format!(
            "\"{name}\" must not be negative, not {value}"
        )));
    }
    Ok(())
}

fn check_paint(paint: &Paint) -> Result<(), Error> {
    if let Some(width) = paint.stroke_width {
        non_negative("strokeWidth", width)?;
    }
    for (name, colour) in [("fill", &paint.fill), ("stroke", &paint.stroke)] {
        if colour.as_ref().is_some_and(|c| c.trim().is_empty()) {
            return Err(Error::invalid(format!("\"{name}\" is empty")));
        }
    }
    Ok(())
}

fn check_vector(vector: &Vector) -> Result<(), Error> {
    if let Some(view_box) = vector.view_box {
        finite("viewBox", view_box.x)?;
        finite("viewBox", view_box.y)?;
        finite("viewBox", view_box.width)?;
        finite("viewBox", view_box.height)?;
        if view_box.width <= 0.0 || view_box.height <= 0.0 {
            return Err(Error::invalid(
                "\"viewBox\" width and height must be positive",
            ));
        }
    }
    if let Some(width) = vector.width {
        non_negative("width", width)?;
    }
    if let Some(height) = vector.height {
        non_negative("height", height)?;
    }
    check_paint(&vector.paint)
}

fn check_shape(shape: &Shape) -> Result<(), Error> {
    match &shape.kind {
        ShapeKind::Path { .. } | ShapeKind::Group { .. } => {}
        ShapeKind::Rect {
            x,
            y,
            width,
            height,
            rx,
            ry,
        } => {
            finite("x", *x)?;
            finite("y", *y)?;
            non_negative("width", *width)?;
            non_negative("height", *height)?;
            if let Some(rx) = rx {
                non_negative("rx", *rx)?;
            }
            if let Some(ry) = ry {
                non_negative("ry", *ry)?;
            }
        }
        ShapeKind::Circle { cx, cy, r } => {
            finite("cx", *cx)?;
            finite("cy", *cy)?;
            non_negative("r", *r)?;
        }
        ShapeKind::Ellipse { cx, cy, rx, ry } => {
            finite("cx", *cx)?;
            finite("cy", *cy)?;
            non_negative("rx", *rx)?;
            non_negative("ry", *ry)?;
        }
        ShapeKind::Line { x1, y1, x2, y2 } => {
            for (name, value) in [("x1", x1), ("y1", y1), ("x2", x2), ("y2", y2)] {
                finite(name, *value)?;
            }
        }
        ShapeKind::Polyline { points } | ShapeKind::Polygon { points } => {
            for &[x, y] in points {
                finite("points", x)?;
                finite("points", y)?;
            }
        }
    }
    check_paint(&shape.paint)
}
