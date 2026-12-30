//! The input tree: TreeFrame's, with Typeset's own fields.

use std::ops::Deref;

use otf_treeframe_nodes::{Fields, Limits, Node, Tree as FrameTree};

use crate::Error;

/// The field that reads the number of the page it lands on.
pub const PAGE_NUMBER: &str = "PageNumber";
/// The field that reads the number of pages.
pub const PAGE_COUNT: &str = "PageCount";

/// The nodes only documents have: [`PAGE_NUMBER`] and [`PAGE_COUNT`].
pub fn fields() -> Fields {
    Fields::new([PAGE_NUMBER, PAGE_COUNT])
}

/// A checked tree, which may hold [`fields`].
#[derive(Clone, Debug, PartialEq)]
pub struct Tree(FrameTree);

impl Tree {
    /// Checks a tree built in Rust, under the default [`Limits`].
    pub fn new(root: Node) -> Result<Self, Error> {
        Ok(Self(FrameTree::new(root)?))
    }

    /// Checks a tree built in Rust, under `limits`.
    pub fn with_limits(root: Node, limits: &Limits) -> Result<Self, Error> {
        Ok(Self(FrameTree::with_limits(root, limits)?))
    }

    /// Reads and checks a tree from JSON (UTF-8), under the default
    /// [`Limits`].
    pub fn from_json(input: &[u8]) -> Result<Self, Error> {
        Self::from_json_with_limits(input, &Limits::default())
    }

    /// Reads and checks a tree from JSON (UTF-8), under `limits`.
    pub fn from_json_with_limits(input: &[u8], limits: &Limits) -> Result<Self, Error> {
        Ok(Self(FrameTree::from_json_with(input, limits, &fields())?))
    }

    /// The root node, giving up the tree.
    pub fn into_root(self) -> Node {
        self.0.into_root()
    }
}

impl Deref for Tree {
    type Target = FrameTree;

    fn deref(&self) -> &FrameTree {
        &self.0
    }
}
