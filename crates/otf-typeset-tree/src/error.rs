//! The one error type every Typeset crate returns.

use std::fmt;

use crate::limits::Limit;
use crate::path::NodePath;

/// What kind of failure an [`Error`] is. Its [`as_str`](Self::as_str) form
/// starts every error message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorCode {
    /// Well-formed input asking for something Typeset does not do: an unknown
    /// tag, property or class, or a link scheme other than `https://`.
    /// Nothing unsupported is ever dropped silently.
    Unsupported,
    /// Malformed input: JSON syntax, a value of the wrong type, a missing
    /// property, a duplicate `id`, a link to an `id` that does not exist.
    Invalid,
    /// Input over one of the [`Limits`](crate::Limits). [`Error::limit`] says
    /// which.
    Limit,
}

impl ErrorCode {
    /// The code as it appears in messages, such as `ERR_TYPESET_UNSUPPORTED`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unsupported => "ERR_TYPESET_UNSUPPORTED",
            Self::Invalid => "ERR_TYPESET_INVALID",
            Self::Limit => "ERR_TYPESET_LIMIT",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why a tree could not be read, styled, laid out or rendered.
///
/// It displays as the code, the message, where there is one the path of the
/// node at fault, and where there is one a hint: a supported alternative.
///
/// ```text
/// ERR_TYPESET_UNSUPPORTED: tag "form" at div > form[1]
/// ERR_TYPESET_UNSUPPORTED: class "float-left" at div > p[2]. Hint: lay it out with `flex` …
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    code: ErrorCode,
    message: String,
    path: Option<NodePath>,
    limit: Option<Limit>,
    subject: Option<String>,
    hint: Option<String>,
}

impl Error {
    /// An error with this code and message and no path.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            path: None,
            limit: None,
            subject: None,
            hint: None,
        }
    }

    /// An [`ErrorCode::Unsupported`] error.
    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Unsupported, message)
    }

    /// An [`ErrorCode::Invalid`] error.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Invalid, message)
    }

    /// An [`ErrorCode::Limit`] error for `limit`, whose value was `max`. The
    /// message names the limit.
    pub fn limit_exceeded(limit: Limit, max: usize) -> Self {
        let mut error = Self::new(
            ErrorCode::Limit,
            format!("{} (limit {})", limit.describe(max), limit.name()),
        );
        error.limit = Some(limit);
        error
    }

    /// The same error, at the node `path`.
    #[must_use]
    pub fn at(mut self, path: &NodePath) -> Self {
        self.path = Some(path.clone());
        self
    }

    /// The same error, naming what was at fault: a class, a `style`
    /// property, a tag or an attribute, as written.
    #[must_use]
    pub fn with_subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// The same error, with a hint: what to write instead, or that nothing
    /// takes its place yet. `None` leaves any hint it had.
    #[must_use]
    pub fn with_hint(mut self, hint: Option<impl Into<String>>) -> Self {
        if let Some(hint) = hint {
            self.hint = Some(hint.into());
        }
        self
    }

    /// What was at fault, as written: a class, a `style` property, a tag or
    /// an attribute.
    pub fn subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }

    /// What to write instead, or that nothing takes its place yet.
    pub fn hint(&self) -> Option<&str> {
        self.hint.as_deref()
    }

    /// What kind of failure this is.
    pub fn code(&self) -> ErrorCode {
        self.code
    }

    /// The message, without the code or the path.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The path of the node at fault, if the error belongs to one.
    pub fn path(&self) -> Option<&NodePath> {
        self.path.as_ref()
    }

    /// The limit that was exceeded, for an [`ErrorCode::Limit`] error.
    pub fn limit(&self) -> Option<Limit> {
        self.limit
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)?;
        if let Some(path) = &self.path
            && !path.is_empty()
        {
            write!(f, " at {path}")?;
        }
        if let Some(hint) = &self.hint {
            write!(f, ". Hint: {hint}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::Segment;

    #[test]
    fn displays_code_message_and_path() {
        let mut path = NodePath::new();
        path.push(Segment::root("div"));
        path.push(Segment::child("form", 1));
        let error = Error::unsupported("tag \"form\"").at(&path);
        assert_eq!(
            error.to_string(),
            "ERR_TYPESET_UNSUPPORTED: tag \"form\" at div > form[1]"
        );
        assert_eq!(error.code(), ErrorCode::Unsupported);
        assert_eq!(error.message(), "tag \"form\"");
        assert_eq!(error.path(), Some(&path));
        assert_eq!(error.limit(), None);
    }

    #[test]
    fn carries_a_subject_and_a_hint() {
        let mut path = NodePath::new();
        path.push(Segment::root("div"));
        let error = Error::unsupported("class \"float-left\"")
            .at(&path)
            .with_subject("float-left")
            .with_hint(Some("use `flex`"));
        assert_eq!(error.subject(), Some("float-left"));
        assert_eq!(error.hint(), Some("use `flex`"));
        assert_eq!(
            error.to_string(),
            "ERR_TYPESET_UNSUPPORTED: class \"float-left\" at div. Hint: use `flex`"
        );
        // No hint keeps the one there was.
        assert_eq!(error.with_hint(None::<String>).hint(), Some("use `flex`"));
        assert_eq!(Error::invalid("x").hint(), None);
    }

    #[test]
    fn omits_a_missing_or_empty_path() {
        let error = Error::invalid("bad");
        assert_eq!(error.to_string(), "ERR_TYPESET_INVALID: bad");
        let error = error.at(&NodePath::new());
        assert_eq!(error.to_string(), "ERR_TYPESET_INVALID: bad");
    }

    #[test]
    fn limit_errors_name_the_limit() {
        let error = Error::limit_exceeded(Limit::Nodes, 10);
        assert_eq!(error.code(), ErrorCode::Limit);
        assert_eq!(error.limit(), Some(Limit::Nodes));
        assert_eq!(
            error.to_string(),
            "ERR_TYPESET_LIMIT: more than 10 nodes (limit max_nodes)"
        );
    }
}
