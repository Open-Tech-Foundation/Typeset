//! Node paths: where in the tree an error is.

use std::fmt;

/// One step of a [`NodePath`]: a node's name, its position among the siblings
/// that share that name, and its `id` if it has one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Segment {
    name: String,
    index: usize,
    id: Option<String>,
}

impl Segment {
    /// The root node, shown by its name alone.
    pub fn root(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            index: 0,
            id: None,
        }
    }

    /// A child: the `index`-th (from 1) of its parent's children named `name`.
    pub fn child(name: impl Into<String>, index: usize) -> Self {
        Self {
            name: name.into(),
            index,
            id: None,
        }
    }

    /// The same segment for a node with this `id`, which then names it.
    #[must_use]
    pub fn with_id(mut self, id: Option<impl Into<String>>) -> Self {
        self.id = id.map(Into::into);
        self
    }

    /// The node's name: its tag, `#text`, `PageNumber`, or an SVG element.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The position among same-named siblings, from 1; 0 for the root.
    pub fn index(&self) -> usize {
        self.index
    }

    /// The node's `id`, if it has one.
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }
}

impl fmt::Display for Segment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)?;
        match &self.id {
            Some(id) => write!(f, "#{id}"),
            None if self.index > 0 => write!(f, "[{}]", self.index),
            None => Ok(()),
        }
    }
}

/// The path from the root to a node, shown as `div > table[1] > tr[3] > td[2]`.
///
/// A node with an `id` is shown by it, as `div#totals`, since ids are unique.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct NodePath {
    segments: Vec<Segment>,
}

impl NodePath {
    /// An empty path.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a step.
    pub fn push(&mut self, segment: Segment) {
        self.segments.push(segment);
    }

    /// Removes the last step.
    pub fn pop(&mut self) -> Option<Segment> {
        self.segments.pop()
    }

    /// Keeps the first `len` steps.
    pub fn truncate(&mut self, len: usize) {
        self.segments.truncate(len);
    }

    /// The steps, root first.
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// The number of steps.
    pub fn len(&self) -> usize {
        self.segments.len()
    }

    /// Whether the path has no steps.
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }
}

impl fmt::Display for NodePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, segment) in self.segments.iter().enumerate() {
            if i > 0 {
                f.write_str(" > ")?;
            }
            write!(f, "{segment}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displays_root_indexes_and_ids() {
        let mut path = NodePath::new();
        assert!(path.is_empty());
        assert_eq!(path.to_string(), "");
        path.push(Segment::root("div"));
        path.push(Segment::child("table", 1).with_id(Some("items")));
        path.push(Segment::child("tr", 3));
        path.push(Segment::child("#text", 2).with_id(None::<String>));
        assert_eq!(path.to_string(), "div > table#items > tr[3] > #text[2]");
        assert_eq!(path.len(), 4);
        assert_eq!(path.segments()[1].id(), Some("items"));
        assert_eq!(path.segments()[2].index(), 3);
        assert_eq!(path.segments()[0].name(), "div");
    }

    #[test]
    fn pop_and_truncate() {
        let mut path = NodePath::new();
        path.push(Segment::root("div"));
        path.push(Segment::child("p", 1));
        path.push(Segment::child("span", 2));
        assert_eq!(path.pop().map(|s| s.to_string()), Some("span[2]".into()));
        path.truncate(1);
        assert_eq!(path.to_string(), "div");
    }
}
