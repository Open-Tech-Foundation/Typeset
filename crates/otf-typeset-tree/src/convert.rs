//! JSON values to nodes.
//!
//! This step checks shape and types: that each node is an object with a known
//! `type`, that every property is one that node takes, and that each value has
//! the right type. Rules about the tree as a whole (limits, ids, links, void
//! tags, ranges) are `validate`'s, which every tree passes through however it
//! was built.

use std::collections::HashMap;

use crate::error::Error;
use crate::json::Value;
use crate::node::{
    Element, Href, Image, ImageSource, LineCap, LineJoin, Node, Paint, Props, Shape, ShapeKind,
    StyleValue, Tag, Text, Vector, ViewBox,
};
use crate::path::{NodePath, Segment};

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// Converts the root value.
///
/// The walk keeps open containers on a heap stack, so call-stack use does not
/// grow with depth: a deep tree costs memory, bounded by the limits, never a
/// stack overflow. Each node is checked before its children, so the first
/// error in document order is the one reported.
pub(crate) fn root(value: Value) -> Result<Node, Error> {
    let mut path = NodePath::new();
    path.push(Segment::root(type_name(&value)).with_id(id_of(&value)));
    let mut stack: Vec<Frame> = Vec::new();
    let mut next = open_node(value).map_err(|e| e.at(&path))?;
    loop {
        match next {
            Opened::Parent(parent, children) => {
                let segments = child_segments(&children);
                stack.push(Frame {
                    parent,
                    children: children.into_iter(),
                    segments: segments.into_iter(),
                });
            }
            Opened::Done(built) => {
                let Some(frame) = stack.last_mut() else {
                    return built.into_node();
                };
                frame.parent.attach(built)?;
                path.pop();
            }
        }
        // Open the next child, closing every container that has none left.
        loop {
            let Some(frame) = stack.last_mut() else {
                return Err(Error::invalid("internal: empty conversion stack"));
            };
            if let (Some(child), Some(segment)) = (frame.children.next(), frame.segments.next()) {
                path.push(segment);
                let opened = if frame.parent.takes_shapes() {
                    open_shape(child)
                } else {
                    open_node(child)
                };
                next = opened.map_err(|e| e.at(&path))?;
                break;
            }
            let built = match stack.pop() {
                Some(frame) => frame.parent.finish(),
                None => return Err(Error::invalid("internal: empty conversion stack")),
            };
            let Some(frame) = stack.last_mut() else {
                return built.into_node();
            };
            frame.parent.attach(built)?;
            path.pop();
        }
    }
}

/// A converted node or shape.
enum Built {
    Node(Node),
    Shape(Shape),
}

impl Built {
    fn into_node(self) -> Result<Node, Error> {
        match self {
            Self::Node(node) => Ok(node),
            Self::Shape(_) => Err(Error::invalid("internal: a shape at the root")),
        }
    }
}

/// A container whose children are still being converted.
enum Parent {
    Element(Element),
    Vector(Vector),
    Group(Paint, Vec<Shape>),
}

impl Parent {
    fn takes_shapes(&self) -> bool {
        !matches!(self, Self::Element(_))
    }

    fn attach(&mut self, built: Built) -> Result<(), Error> {
        match (self, built) {
            (Self::Element(element), Built::Node(node)) => element.children.push(node),
            (Self::Vector(vector), Built::Shape(shape)) => vector.children.push(shape),
            (Self::Group(_, children), Built::Shape(shape)) => children.push(shape),
            _ => return Err(Error::invalid("internal: a child of the wrong kind")),
        }
        Ok(())
    }

    fn finish(self) -> Built {
        match self {
            Self::Element(element) => Built::Node(Node::Element(element)),
            Self::Vector(vector) => Built::Node(Node::Vector(vector)),
            Self::Group(paint, children) => Built::Shape(Shape {
                kind: ShapeKind::Group { children },
                paint,
            }),
        }
    }
}

/// What opening a value gives: a finished leaf, or a container and the
/// children still to convert.
enum Opened {
    Done(Built),
    Parent(Parent, Vec<Value>),
}

struct Frame {
    parent: Parent,
    children: std::vec::IntoIter<Value>,
    segments: std::vec::IntoIter<Segment>,
}

/// The `type` of a node value, for its path segment.
fn type_name(value: &Value) -> &str {
    match field(value, "type") {
        Some(Value::String(name)) => name,
        _ => "node",
    }
}

fn id_of(value: &Value) -> Option<&str> {
    match field(value, "id") {
        Some(Value::String(id)) => Some(id),
        _ => None,
    }
}

fn field<'v>(value: &'v Value, key: &str) -> Option<&'v Value> {
    match value {
        Value::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
        _ => None,
    }
}

/// Path segments for children: each is numbered among same-named siblings.
fn child_segments(children: &[Value]) -> Vec<Segment> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    children
        .iter()
        .map(|child| {
            let name = type_name(child);
            let count = counts.entry(name).or_insert(0);
            *count += 1;
            Segment::child(name, *count).with_id(id_of(child))
        })
        .collect()
}

/// A node's properties, taken one by one; what is left over is unsupported.
struct Fields {
    entries: Vec<Option<(String, Value)>>,
}

impl Fields {
    fn new(value: Value, what: &str) -> Result<Self, Error> {
        match value {
            Value::Object(entries) => Ok(Self {
                entries: entries.into_iter().map(Some).collect(),
            }),
            other => Err(Error::invalid(format!(
                "{what} must be an object, not {}",
                other.kind()
            ))),
        }
    }

    fn take(&mut self, key: &str) -> Option<Value> {
        self.entries
            .iter_mut()
            .find(|entry| entry.as_ref().is_some_and(|(k, _)| k == key))
            .and_then(Option::take)
            .map(|(_, value)| value)
    }

    /// Takes a property that has a JSX spelling and an SVG one
    /// (`strokeWidth`, `stroke-width`); giving both is an error.
    fn take_either(&mut self, jsx: &str, svg: &str) -> Result<Option<Value>, Error> {
        let first = self.take(jsx);
        let second = self.take(svg);
        match (first, second) {
            (Some(_), Some(_)) => Err(Error::invalid(format!(
                "\"{jsx}\" and \"{svg}\" are the same property, given twice"
            ))),
            (Some(value), None) | (None, Some(value)) => Ok(Some(value)),
            (None, None) => Ok(None),
        }
    }

    fn string(&mut self, key: &str) -> Result<Option<String>, Error> {
        self.take(key).map(|value| string(value, key)).transpose()
    }

    fn number(&mut self, key: &str) -> Result<Option<f64>, Error> {
        self.take(key).map(|value| number(value, key)).transpose()
    }

    fn required_number(&mut self, key: &str, element: &str) -> Result<f64, Error> {
        self.number(key)?
            .ok_or_else(|| Error::invalid(format!("<{element}> needs \"{key}\"")))
    }

    /// Fails on the first property nobody took.
    fn finish(self, name: &str) -> Result<(), Error> {
        match self.entries.into_iter().flatten().next() {
            None => Ok(()),
            Some((key, _)) => {
                let hint = match key.as_str() {
                    "class" => " (use \"className\")",
                    "rowSpan" | "rowspan" => " (row spans are not supported yet)",
                    _ => "",
                };
                Err(Error::unsupported(format!(
                    "property \"{key}\" on <{name}>{hint}"
                )))
            }
        }
    }
}

fn string(value: Value, key: &str) -> Result<String, Error> {
    match value {
        Value::String(text) => Ok(text),
        other => Err(Error::invalid(format!(
            "\"{key}\" must be a string, not {}",
            other.kind()
        ))),
    }
}

/// A number given as a JSON number or, as JSX attributes often are, as a
/// string (`width="24"`).
fn number(value: Value, key: &str) -> Result<f64, Error> {
    match value {
        Value::Number(number) => Ok(number),
        Value::String(text) => parse_number(&text)
            .ok_or_else(|| Error::invalid(format!("\"{key}\" must be a number, not \"{text}\""))),
        other => Err(Error::invalid(format!(
            "\"{key}\" must be a number, not {}",
            other.kind()
        ))),
    }
}

/// An SVG number: digits, sign, point and exponent, finite; no units.
fn parse_number(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty()
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'e' | b'E'))
    {
        return None;
    }
    text.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// A list of numbers separated by commas and/or whitespace.
fn parse_numbers(text: &str) -> Option<Vec<f64>> {
    text.split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|part| !part.is_empty())
        .map(parse_number)
        .collect()
}

/// Converts one node value, all but its children.
fn open_node(value: Value) -> Result<Opened, Error> {
    let mut fields = Fields::new(value, "a node")?;
    let name = match fields.take("type") {
        Some(value) => string(value, "type")?,
        None => return Err(Error::invalid("a node needs a \"type\"")),
    };
    let opened = match name.as_str() {
        "#text" => {
            let text = fields
                .string("text")?
                .ok_or_else(|| Error::invalid("a #text node needs \"text\""))?;
            Opened::Done(Built::Node(Node::Text(Text::Literal(text))))
        }
        "PageNumber" => Opened::Done(Built::Node(Node::Text(Text::PageNumber))),
        "PageCount" => Opened::Done(Built::Node(Node::Text(Text::PageCount))),
        "img" => {
            let props = props(&mut fields)?;
            let src = fields
                .string("src")?
                .ok_or_else(|| Error::invalid("<img> needs \"src\""))?;
            Opened::Done(Built::Node(Node::Image(Image {
                props,
                src: ImageSource::Key(src),
            })))
        }
        "svg" => {
            let vector = vector(&mut fields)?;
            Opened::Parent(Parent::Vector(vector), children(&mut fields)?)
        }
        other => match Tag::from_name(other) {
            Some(tag) => {
                let element = element(tag, &mut fields)?;
                Opened::Parent(Parent::Element(element), children(&mut fields)?)
            }
            None if ShapeKind::is_name(other) => {
                return Err(Error::unsupported(format!("<{other}> outside <svg>")));
            }
            None => {
                let hint = match other {
                    "caption" => " (table captions are not supported yet)",
                    "col" | "colgroup" => " (table columns are not supported yet)",
                    _ => "",
                };
                return Err(Error::unsupported(format!("tag \"{other}\"{hint}")));
            }
        },
    };
    fields.finish(&name)?;
    Ok(opened)
}

fn props(fields: &mut Fields) -> Result<Props, Error> {
    let mut props = Props::new();
    if let Some(class_name) = fields.string("className")? {
        props.class_name = class_name;
    }
    props.id = fields.string("id")?;
    if let Some(dir) = fields.string("dir")? {
        props.dir = Some(crate::Dir::parse(&dir)?);
    }
    props.lang = fields.string("lang")?;
    if let Some(style) = fields.take("style") {
        let Value::Object(entries) = style else {
            return Err(Error::invalid(format!(
                "\"style\" must be an object, not {}",
                style.kind()
            )));
        };
        for (key, value) in entries {
            let value = match value {
                Value::Number(number) => StyleValue::Number(number),
                Value::String(text) => StyleValue::String(text),
                other => {
                    return Err(Error::invalid(format!(
                        "style \"{key}\" must be a number or a string, not {}",
                        other.kind()
                    )));
                }
            };
            props.style.push((key, value));
        }
    }
    Ok(props)
}

fn children(fields: &mut Fields) -> Result<Vec<Value>, Error> {
    match fields.take("children") {
        None => Ok(Vec::new()),
        Some(Value::Array(children)) => Ok(children),
        Some(other) => Err(Error::invalid(format!(
            "\"children\" must be an array, not {}",
            other.kind()
        ))),
    }
}

fn element(tag: Tag, fields: &mut Fields) -> Result<Element, Error> {
    let mut element = Element::new(tag);
    element.props = props(fields)?;
    if tag == Tag::A
        && let Some(href) = fields.string("href")?
    {
        element.href = Some(Href::parse(&href)?);
    }
    if tag.has_col_span()
        && let Some(value) = fields.take_either("colSpan", "colspan")?
    {
        let span = number(value, "colSpan")?;
        if span.fract() != 0.0 || !(1.0..=1000.0).contains(&span) {
            return Err(Error::invalid(format!(
                "\"colSpan\" must be a whole number from 1 to 1000, not {span}"
            )));
        }
        element.col_span = Some(span as u32);
    }
    Ok(element)
}

fn paint(fields: &mut Fields) -> Result<Paint, Error> {
    let mut paint = Paint::new();
    paint.fill = fields.string("fill")?;
    paint.stroke = fields.string("stroke")?;
    if let Some(value) = fields.take_either("strokeWidth", "stroke-width")? {
        paint.stroke_width = Some(number(value, "strokeWidth")?);
    }
    if let Some(value) = fields.take_either("strokeLinecap", "stroke-linecap")? {
        let name = string(value, "strokeLinecap")?;
        paint.stroke_linecap = Some(
            LineCap::from_name(&name)
                .ok_or_else(|| Error::unsupported(format!("stroke-linecap \"{name}\"")))?,
        );
    }
    if let Some(value) = fields.take_either("strokeLinejoin", "stroke-linejoin")? {
        let name = string(value, "strokeLinejoin")?;
        paint.stroke_linejoin = Some(
            LineJoin::from_name(&name)
                .ok_or_else(|| Error::unsupported(format!("stroke-linejoin \"{name}\"")))?,
        );
    }
    Ok(paint)
}

fn vector(fields: &mut Fields) -> Result<Vector, Error> {
    let mut vector = Vector::new();
    vector.props = props(fields)?;
    if let Some(text) = fields.string("viewBox")? {
        match parse_numbers(&text).as_deref() {
            Some(&[x, y, width, height]) => {
                vector.view_box = Some(ViewBox::new(x, y, width, height));
            }
            _ => {
                return Err(Error::invalid(format!(
                    "\"viewBox\" must be four numbers, not \"{text}\""
                )));
            }
        }
    }
    vector.width = fields.number("width")?;
    vector.height = fields.number("height")?;
    if let Some(namespace) = fields.string("xmlns")?
        && namespace != SVG_NAMESPACE
    {
        return Err(Error::unsupported(format!("xmlns \"{namespace}\"")));
    }
    vector.paint = paint(fields)?;
    Ok(vector)
}

/// Converts one shape value, all but a group's children.
fn open_shape(value: Value) -> Result<Opened, Error> {
    let mut fields = Fields::new(value, "an SVG element")?;
    let name = match fields.take("type") {
        Some(value) => string(value, "type")?,
        None => return Err(Error::invalid("an SVG element needs a \"type\"")),
    };
    let kind = match name.as_str() {
        "path" => ShapeKind::Path {
            d: fields
                .string("d")?
                .ok_or_else(|| Error::invalid("<path> needs \"d\""))?,
        },
        "rect" => ShapeKind::Rect {
            x: fields.number("x")?.unwrap_or(0.0),
            y: fields.number("y")?.unwrap_or(0.0),
            width: fields.required_number("width", "rect")?,
            height: fields.required_number("height", "rect")?,
            rx: fields.number("rx")?,
            ry: fields.number("ry")?,
        },
        "circle" => ShapeKind::Circle {
            cx: fields.number("cx")?.unwrap_or(0.0),
            cy: fields.number("cy")?.unwrap_or(0.0),
            r: fields.required_number("r", "circle")?,
        },
        "ellipse" => ShapeKind::Ellipse {
            cx: fields.number("cx")?.unwrap_or(0.0),
            cy: fields.number("cy")?.unwrap_or(0.0),
            rx: fields.required_number("rx", "ellipse")?,
            ry: fields.required_number("ry", "ellipse")?,
        },
        "line" => ShapeKind::Line {
            x1: fields.number("x1")?.unwrap_or(0.0),
            y1: fields.number("y1")?.unwrap_or(0.0),
            x2: fields.number("x2")?.unwrap_or(0.0),
            y2: fields.number("y2")?.unwrap_or(0.0),
        },
        "polyline" | "polygon" => {
            let text = fields
                .string("points")?
                .ok_or_else(|| Error::invalid(format!("<{name}> needs \"points\"")))?;
            let points = match parse_numbers(&text) {
                Some(numbers) if numbers.len() % 2 == 0 => numbers.as_chunks::<2>().0.to_vec(),
                _ => {
                    return Err(Error::invalid(format!(
                        "\"points\" must be pairs of numbers, not \"{text}\""
                    )));
                }
            };
            if name == "polyline" {
                ShapeKind::Polyline { points }
            } else {
                ShapeKind::Polygon { points }
            }
        }
        "g" => {
            let paint = paint(&mut fields)?;
            let children = children(&mut fields)?;
            fields.finish(&name)?;
            return Ok(Opened::Parent(Parent::Group(paint, Vec::new()), children));
        }
        other => return Err(Error::unsupported(format!("SVG element \"{other}\""))),
    };
    let paint = paint(&mut fields)?;
    fields.finish(&name)?;
    Ok(Opened::Done(Built::Shape(Shape { kind, paint })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_from_strings() {
        assert_eq!(parse_number(" 24 "), Some(24.0));
        assert_eq!(parse_number("-1.5e1"), Some(-15.0));
        assert_eq!(parse_number(".5"), Some(0.5));
        for bad in ["", "24px", "inf", "NaN", "1e999", "1,5", "e"] {
            assert_eq!(parse_number(bad), None, "{bad}");
        }
        assert_eq!(
            parse_numbers("0 0,24  24"),
            Some(vec![0.0, 0.0, 24.0, 24.0])
        );
        assert_eq!(parse_numbers(""), Some(vec![]));
        assert_eq!(parse_numbers("1 x"), None);
    }
}
