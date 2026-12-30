//! TreeFrame's accessibility tree as PDF's structure: the standard types of
//! PDF 1.7, which element each piece of content belongs to, and what cells
//! and figures say.

use std::collections::HashMap;

use otf_treeframe_nodes::{HeaderScope, Role, RowGroup};
use otf_treeframe_paint::{
    AccessId, AccessNode, AccessTree, ContentTag, EncodeError, SceneBuilder, Tagger,
};

/// How deep elements nest at most: otf-pdf takes 200, its root included.
/// Deeper ones are left out, and what they hold is their parent's.
const MAX_DEPTH: usize = 190;

/// What an element says of itself beyond its type.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Attributes {
    /// The words for a figure: an image's or drawing's `alt`.
    pub alt: Option<String>,
    /// Its language, where it differs from that of the element it is in.
    pub lang: Option<String>,
    /// Which cells a header cell heads.
    pub scope: Option<HeaderScope>,
    /// How many rows a cell spans, if more than one.
    pub row_span: Option<u32>,
    /// How many columns a cell spans, if more than one.
    pub col_span: Option<u32>,
}

/// An element of the structure.
#[derive(Debug)]
struct Element {
    /// A standard structure type of PDF 1.7.
    role: &'static str,
    /// Its ID in the scene and the file.
    id: String,
    /// The element it is in; `None` for the document.
    parent: Option<usize>,
    depth: usize,
    /// The tree's node it is for, by its index in document order.
    node: usize,
    /// The language in effect inside it.
    inherited: Option<String>,
    attributes: Attributes,
}

/// The structure of a document.
#[derive(Debug, Default)]
pub(crate) struct Structure {
    elements: Vec<Element>,
    /// The element the content of each text, marker and image belongs to.
    content: HashMap<AccessId, usize>,
    /// The `Link` of each `a`, by node.
    links: HashMap<usize, usize>,
}

/// The ID of an element, by its number, such as [`Structure::link`] gives.
pub(crate) fn id(element: usize) -> String {
    format!("e{element}")
}

impl Tagger for Structure {
    fn tag(&self, id: AccessId) -> Option<ContentTag<'_>> {
        let e = self.elements.get(*self.content.get(&id)?)?;
        Some(ContentTag {
            role: Some(e.role),
            id: Some(&e.id),
            ..ContentTag::default()
        })
    }

    /// Opens and closes every element, empty, in document order. Painting
    /// does so on the first page.
    ///
    /// # Errors
    ///
    /// What `sb` cannot hold.
    fn outline(&self, sb: &mut SceneBuilder<'_>) -> Result<(), EncodeError> {
        let mut open: Vec<usize> = Vec::new();
        for (index, e) in self.elements.iter().enumerate() {
            while open.last().copied() != e.parent {
                if open.pop().is_none() {
                    break;
                }
                sb.pop_tag()?;
            }
            sb.push_tag(&ContentTag {
                role: Some(e.role),
                id: Some(&e.id),
                alt: e.attributes.alt.as_deref(),
                lang: e.attributes.lang.as_deref(),
            })?;
            open.push(index);
        }
        for _ in open {
            sb.pop_tag()?;
        }
        Ok(())
    }
}

impl Structure {
    /// The structure of what `access` says. With `groups` false, row groups
    /// (`thead`, `tbody`, `tfoot`) get no element and their rows are the
    /// table's: PDF/A-1 has none.
    pub(crate) fn new(access: &AccessTree, groups: bool) -> Self {
        let mut out = Self::default();
        let lang = access.get(access.root()).and_then(|n| n.lang.clone());
        let mut walk = Walk {
            access,
            groups,
            document: lang.clone(),
            lang,
            out: &mut out,
        };
        walk.children(access.root(), None);
        out
    }

    /// The number of the link element of an `a`, by its node's index in
    /// document order.
    pub(crate) fn link(&self, node: usize) -> Option<usize> {
        self.links.get(&node).copied()
    }

    /// The node of the element with this [`id`], by its index in document
    /// order.
    pub(crate) fn node_of(&self, id: &str) -> Option<usize> {
        let index: usize = id.strip_prefix('e')?.parse().ok()?;
        self.elements.get(index).map(|e| e.node)
    }

    /// Each element's [`id`] and attributes, in document order. The outline
    /// carries `alt` and `lang`; the rest is for the writer to be told.
    pub(crate) fn attributes(&self) -> impl Iterator<Item = (String, &Attributes)> {
        self.elements.iter().map(|e| (e.id.clone(), &e.attributes))
    }
}

struct Walk<'a> {
    access: &'a AccessTree,
    groups: bool,
    /// The document's language.
    document: Option<String>,
    /// The language in effect.
    lang: Option<String>,
    out: &'a mut Structure,
}

/// Whether an element of this type holds text itself, as a paragraph does,
/// so that what is inside is part of it and no paragraph of its own.
fn is_paragraph(role: &str) -> bool {
    matches!(
        role,
        "P" | "H1" | "H2" | "H3" | "H4" | "H5" | "H6" | "Caption" | "Code" | "Link" | "Span"
    )
}

impl<'a> Walk<'a> {
    fn role_of(&self, element: Option<usize>) -> Option<&'static str> {
        Some(self.out.elements.get(element?)?.role)
    }

    /// The type a node has in PDF, if it has one: a part of a list or table
    /// only in one.
    fn role(&self, node: &AccessNode, parent: Option<usize>) -> Option<&'static str> {
        let around = self.role_of(parent);
        let role = match node.role {
            Role::Heading(1) => "H1",
            Role::Heading(2) => "H2",
            Role::Heading(3) => "H3",
            Role::Heading(4) => "H4",
            Role::Heading(5) => "H5",
            Role::Heading(_) => "H6",
            Role::Paragraph => "P",
            Role::List => "L",
            Role::ListItem if around == Some("L") => "LI",
            Role::Table => "Table",
            Role::RowGroup(group) if self.groups && around == Some("Table") => match group {
                RowGroup::Head => "THead",
                RowGroup::Body => "TBody",
                RowGroup::Foot => "TFoot",
            },
            Role::Row if matches!(around, Some("Table" | "THead" | "TBody" | "TFoot")) => "TR",
            Role::ColumnHeader | Role::RowHeader if around == Some("TR") => "TH",
            Role::Cell if around == Some("TR") => "TD",
            Role::Caption => "Caption",
            Role::Region | Role::Navigation | Role::Complementary => "Sect",
            Role::Article => "Art",
            Role::Blockquote => "BlockQuote",
            Role::Code => "Code",
            Role::Link if node.href.is_some() => "Link",
            Role::Image => "Figure",
            Role::Run if self.role_of(parent).is_some_and(is_paragraph) => "Span",
            Role::Run => "P",
            _ => return None,
        };
        // In a line, only what holds text; and text in another language
        // needs an element to say so.
        (!node.inline || is_paragraph(role)).then_some(role)
    }

    /// The type of a node in a line of text.
    fn inline_role(&self, node: &AccessNode) -> Option<&'static str> {
        self.role(node, None).or(node.lang.as_ref().map(|_| "Span"))
    }

    /// Adds an element, or gives `parent` if it would be too deep.
    fn add(&mut self, role: &'static str, parent: Option<usize>, node: usize) -> Option<usize> {
        let (depth, inherited) = match parent.and_then(|p| self.out.elements.get(p)) {
            Some(p) => (p.depth + 1, p.inherited.clone()),
            None => (1, self.document.clone()),
        };
        if depth > MAX_DEPTH {
            return parent;
        }
        let lang = self.lang.clone().filter(|_| self.lang != inherited);
        let index = self.out.elements.len();
        self.out.elements.push(Element {
            role,
            id: id(index),
            parent,
            depth,
            node,
            inherited: self.lang.clone(),
            attributes: Attributes {
                lang,
                ..Attributes::default()
            },
        });
        Some(index)
    }

    /// Puts a node's language in effect; gives the one before.
    fn enter(&mut self, node: &AccessNode) -> Option<String> {
        let outer = self.lang.clone();
        if node.lang.is_some() {
            self.lang.clone_from(&node.lang);
        }
        outer
    }

    /// What is in a node, as `parent`'s.
    fn children(&mut self, id: AccessId, parent: Option<usize>) {
        let access = self.access;
        for &child in access.get(id).map_or(&[][..], |n| &n.children) {
            self.node(child, parent);
        }
    }

    /// Whether the node holds a line of text itself.
    fn is_line(&self, node: &AccessNode) -> bool {
        node.children.iter().any(|c| {
            self.access
                .get(*c)
                .is_some_and(|n| n.inline && n.role != Role::Marker)
        })
    }

    /// A box: its element, if it has a type, and what is in it.
    fn node(&mut self, id: AccessId, parent: Option<usize>) {
        let access = self.access;
        let Some(node) = access.get(id) else { return };
        let outer = self.enter(node);
        let role = self.role(node, parent);
        let own = match role {
            Some(role) => self.add(role, parent, node.node),
            // Text needs an element, whatever box it is in.
            None if self.is_line(node) => {
                let inside = self.role_of(parent).is_some_and(is_paragraph);
                self.add(if inside { "Span" } else { "P" }, parent, node.node)
            }
            None => parent,
        };
        let mut holder = own;
        let element = own.and_then(|own| self.out.elements.get_mut(own));
        match role {
            Some("Figure") => {
                if let Some(e) = element.filter(|e| e.role == "Figure") {
                    let label = node.aria.label.clone().filter(|l| !l.trim().is_empty());
                    e.attributes.alt = label.or(node.alt.clone());
                }
                if let Some(own) = own {
                    self.out.content.insert(id, own);
                }
            }
            Some("Link") => {
                if let Some(own) = own {
                    self.out.links.insert(node.node, own);
                }
            }
            Some("TH" | "TD") => {
                if let Some(e) = element {
                    e.attributes.scope = node.scope;
                    e.attributes.row_span = node.row_span;
                    e.attributes.col_span = node.col_span;
                }
            }
            Some("LI") => {
                if let Some(marker) = access.marker(node.node)
                    && let Some(label) = self.add("Lbl", own, node.node)
                {
                    self.out.content.insert(marker, label);
                }
                holder = self.add("LBody", own, node.node);
            }
            _ => {}
        }
        match holder {
            Some(holder) => {
                let split = node.children.iter().any(|c| self.has_element(*c));
                self.line(&node.children, holder, split, &mut None);
            }
            None => self.children(id, None),
        }
        self.lang = outer;
    }

    /// Whether a node of a line, or one inside it, is an element of its own.
    fn has_element(&self, id: AccessId) -> bool {
        let mut stack = vec![id];
        while let Some(node) = stack.pop().and_then(|id| self.access.get(id)) {
            match node.role {
                Role::Text | Role::Marker => continue,
                _ if !node.inline || self.inline_role(node).is_some() => return true,
                _ => stack.extend(&node.children),
            }
        }
        false
    }

    /// What is in `holder`: boxes, or the nodes of a line, whose text belongs to `holder`: straight to it,
    /// or with `split`, where other elements stand between, to a `Span` for
    /// each stretch, `leaf` the one going on.
    fn line(&mut self, nodes: &[AccessId], holder: usize, split: bool, leaf: &mut Option<usize>) {
        let access = self.access;
        for &id in nodes {
            let Some(node) = access.get(id) else { continue };
            if node.apart {
                *leaf = None;
            }
            if node.role == Role::Text {
                let element = if split {
                    if leaf.is_none() {
                        let node = self.out.elements.get(holder).map_or(0, |e| e.node);
                        *leaf = self.add("Span", Some(holder), node);
                    }
                    leaf.unwrap_or(holder)
                } else {
                    holder
                };
                self.out.content.insert(id, element);
                continue;
            }
            if node.role == Role::Marker {
                continue;
            }
            if !node.inline {
                *leaf = None;
                self.node(id, Some(holder));
                continue;
            }
            let outer = self.enter(node);
            match self.inline_role(node) {
                Some(role) => {
                    *leaf = None;
                    if let Some(own) = self.add(role, Some(holder), node.node) {
                        if role == "Link" {
                            self.out.links.insert(node.node, own);
                        }
                        let split = node.children.iter().any(|c| self.has_element(*c));
                        self.line(&node.children, own, split, &mut None);
                    }
                }
                None => self.line(&node.children, holder, split, leaf),
            }
            self.lang = outer;
        }
    }
}
