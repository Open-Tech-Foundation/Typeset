//! Errors: TreeFrame's, passed on as they are, and Typeset's own page limit.

use std::fmt;

use otf_treeframe_nodes::{Error as TreeError, ErrorCode, Limit as TreeLimit, NodePath};

/// Which limit an [`ErrorCode::Limit`] error hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Limit {
    /// One of TreeFrame's.
    Tree(TreeLimit),
    /// The options' `max_pages`: pages a document breaks into.
    Pages,
}

#[allow(non_upper_case_globals)]
impl Limit {
    /// `Limits::max_input_bytes`.
    pub const InputBytes: Self = Self::Tree(TreeLimit::InputBytes);
    /// `Limits::max_json_values`.
    pub const JsonValues: Self = Self::Tree(TreeLimit::JsonValues);
    /// `Limits::max_depth`.
    pub const Depth: Self = Self::Tree(TreeLimit::Depth);
    /// `Limits::max_nodes`.
    pub const Nodes: Self = Self::Tree(TreeLimit::Nodes);
    /// `Limits::max_text_bytes`.
    pub const TextBytes: Self = Self::Tree(TreeLimit::TextBytes);
    /// The options' `max_image_pixels`.
    pub const ImagePixels: Self = Self::Tree(TreeLimit::ImagePixels);
    /// The options' `max_output_pixels`.
    pub const OutputPixels: Self = Self::Tree(TreeLimit::OutputPixels);

    /// The limit's name, as the option that sets it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Tree(limit) => limit.name(),
            Self::Pages => "max_pages",
        }
    }
}

/// What went wrong. TreeFrame's errors keep their `ERR_TREEFRAME_*` code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// TreeFrame's error, or one made as it makes them.
    inner: TreeError,
    /// It is the page limit's.
    pages: bool,
}

impl From<TreeError> for Error {
    fn from(inner: TreeError) -> Self {
        Self {
            inner,
            pages: false,
        }
    }
}

impl Error {
    /// An error with this code and message and no path.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        TreeError::new(code, message).into()
    }

    /// An [`ErrorCode::Unsupported`] error.
    pub fn unsupported(message: impl Into<String>) -> Self {
        TreeError::unsupported(message).into()
    }

    /// An [`ErrorCode::Invalid`] error.
    pub fn invalid(message: impl Into<String>) -> Self {
        TreeError::invalid(message).into()
    }

    /// An [`ErrorCode::Limit`] error for `limit`, whose value was `max`.
    pub fn limit_exceeded(limit: Limit, max: usize) -> Self {
        match limit {
            Limit::Tree(limit) => TreeError::limit_exceeded(limit, max).into(),
            Limit::Pages => Self {
                inner: TreeError::new(
                    ErrorCode::Limit,
                    format!("the document breaks into more than {max} pages (limit max_pages)"),
                ),
                pages: true,
            },
        }
    }

    fn map(self, f: impl FnOnce(TreeError) -> TreeError) -> Self {
        Self {
            inner: f(self.inner),
            pages: self.pages,
        }
    }

    /// The same error, at the node `path`.
    #[must_use]
    pub fn at(self, path: &NodePath) -> Self {
        self.map(|e| e.at(path))
    }

    /// The same error, naming what was at fault, as written.
    #[must_use]
    pub fn with_subject(self, subject: impl Into<String>) -> Self {
        self.map(|e| e.with_subject(subject))
    }

    /// The same error, with a hint; `None` leaves any hint it had.
    #[must_use]
    pub fn with_hint(self, hint: Option<impl Into<String>>) -> Self {
        self.map(|e| e.with_hint(hint))
    }

    /// What was at fault, as written.
    pub fn subject(&self) -> Option<&str> {
        self.inner.subject()
    }

    /// What to write instead, or that nothing takes its place yet.
    pub fn hint(&self) -> Option<&str> {
        self.inner.hint()
    }

    /// What kind of failure this is.
    pub fn code(&self) -> ErrorCode {
        self.inner.code()
    }

    /// The code, as written: `ERR_TREEFRAME_*`, or `ERR_TYPESET_LIMIT`.
    pub fn code_name(&self) -> &'static str {
        if self.pages {
            "ERR_TYPESET_LIMIT"
        } else {
            self.inner.code().as_str()
        }
    }

    /// The message, without the code or the path.
    pub fn message(&self) -> &str {
        self.inner.message()
    }

    /// The path of the node at fault, if the error belongs to one.
    pub fn path(&self) -> Option<&NodePath> {
        self.inner.path()
    }

    /// The limit that was exceeded, for an [`ErrorCode::Limit`] error.
    pub fn limit(&self) -> Option<Limit> {
        if self.pages {
            Some(Limit::Pages)
        } else {
            self.inner.limit().map(Limit::Tree)
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.pages {
            return write!(f, "{}: {}", self.code_name(), self.message());
        }
        self.inner.fmt(f)
    }
}

impl std::error::Error for Error {}
