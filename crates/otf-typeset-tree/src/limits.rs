//! Limits on the input, each with a default and an error that names it.

/// Which limit an [`ErrorCode::Limit`](crate::ErrorCode::Limit) error hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Limit {
    /// [`Limits::max_input_bytes`].
    InputBytes,
    /// [`Limits::max_json_values`].
    JsonValues,
    /// [`Limits::max_depth`].
    Depth,
    /// [`Limits::max_nodes`].
    Nodes,
    /// [`Limits::max_text_bytes`].
    TextBytes,
    /// The render options' `max_image_pixels`: pixels of all images,
    /// decoded.
    ImagePixels,
    /// The render options' `max_output_pixels`: pixels of a rendered image.
    OutputPixels,
    /// The render options' `max_pages`: pages a document breaks into.
    Pages,
}

impl Limit {
    /// The limit's name, as the field of [`Limits`] that sets it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::InputBytes => "max_input_bytes",
            Self::JsonValues => "max_json_values",
            Self::Depth => "max_depth",
            Self::Nodes => "max_nodes",
            Self::TextBytes => "max_text_bytes",
            Self::ImagePixels => "max_image_pixels",
            Self::OutputPixels => "max_output_pixels",
            Self::Pages => "max_pages",
        }
    }

    /// What going over the limit means, for the error message.
    pub(crate) fn describe(self, max: usize) -> String {
        match self {
            Self::InputBytes => format!("input is over {max} bytes"),
            Self::JsonValues => format!("more than {max} JSON values"),
            Self::Depth => format!("nested deeper than {max} levels"),
            Self::Nodes => format!("more than {max} nodes"),
            Self::TextBytes => format!("more than {max} bytes of text"),
            Self::ImagePixels => format!("images decode to more than {max} pixels"),
            Self::OutputPixels => format!("the output is over {max} pixels"),
            Self::Pages => format!("the document breaks into more than {max} pages"),
        }
    }
}

/// The highest [`Limits::max_depth`] takes effect: deeper settings are
/// treated as this. The JSON reader recurses, and this bounds its stack use
/// to well under the smallest thread stack a caller is likely to run it on.
pub const MAX_DEPTH_CEILING: usize = 1024;

/// Limits on a tree and on the JSON it is read from.
///
/// Every limit has a default suited to the documents Typeset is for, and
/// going over one is an [`ErrorCode::Limit`](crate::ErrorCode::Limit) error
/// naming it. Later stages (pages, image sizes, decoded pixels) carry their own
/// limits in their own options.
///
/// ```
/// use otf_typeset_tree::Limits;
///
/// let limits = Limits::new().max_nodes(5_000).max_depth(64);
/// assert_eq!(limits.max_nodes, 5_000);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Limits {
    /// The most bytes of JSON [`Tree::from_json`](crate::Tree::from_json)
    /// reads. Default 16 MiB.
    pub max_input_bytes: usize,
    /// The most JSON values (objects, arrays, strings, numbers, booleans,
    /// nulls) in the input. It bounds the memory the reader uses whatever the
    /// input looks like. Default 2,000,000.
    pub max_json_values: usize,
    /// The deepest a node may be; the root is at depth 1, and SVG shapes count.
    /// Settings above [`MAX_DEPTH_CEILING`] are treated as the ceiling.
    /// Default 128.
    pub max_depth: usize,
    /// The most nodes in the tree, counting text, placeholders and SVG
    /// shapes. Default 200,000.
    pub max_nodes: usize,
    /// The most bytes of text across all `#text` nodes. Default 16 MiB.
    pub max_text_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_bytes: 16 << 20,
            max_json_values: 2_000_000,
            max_depth: 128,
            max_nodes: 200_000,
            max_text_bytes: 16 << 20,
        }
    }
}

impl Limits {
    /// The defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets [`Limits::max_input_bytes`].
    #[must_use]
    pub fn max_input_bytes(mut self, max: usize) -> Self {
        self.max_input_bytes = max;
        self
    }

    /// Sets [`Limits::max_json_values`].
    #[must_use]
    pub fn max_json_values(mut self, max: usize) -> Self {
        self.max_json_values = max;
        self
    }

    /// Sets [`Limits::max_depth`].
    #[must_use]
    pub fn max_depth(mut self, max: usize) -> Self {
        self.max_depth = max;
        self
    }

    /// Sets [`Limits::max_nodes`].
    #[must_use]
    pub fn max_nodes(mut self, max: usize) -> Self {
        self.max_nodes = max;
        self
    }

    /// Sets [`Limits::max_text_bytes`].
    #[must_use]
    pub fn max_text_bytes(mut self, max: usize) -> Self {
        self.max_text_bytes = max;
        self
    }

    /// The depth limit in effect: `max_depth`, at most [`MAX_DEPTH_CEILING`].
    pub fn effective_depth(&self) -> usize {
        self.max_depth.min(MAX_DEPTH_CEILING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_setters() {
        let limits = Limits::new();
        assert_eq!(limits, Limits::default());
        assert_eq!(limits.max_depth, 128);
        let limits = limits
            .max_input_bytes(1)
            .max_json_values(2)
            .max_depth(3)
            .max_nodes(4)
            .max_text_bytes(5);
        assert_eq!(
            (
                limits.max_input_bytes,
                limits.max_json_values,
                limits.max_depth,
                limits.max_nodes,
                limits.max_text_bytes
            ),
            (1, 2, 3, 4, 5)
        );
    }

    #[test]
    fn depth_is_capped_at_the_ceiling() {
        assert_eq!(Limits::new().max_depth(10).effective_depth(), 10);
        let deep = Limits::new().max_depth(usize::MAX);
        assert_eq!(deep.effective_depth(), MAX_DEPTH_CEILING);
    }

    #[test]
    fn names_match_fields() {
        for (limit, name) in [
            (Limit::InputBytes, "max_input_bytes"),
            (Limit::JsonValues, "max_json_values"),
            (Limit::Depth, "max_depth"),
            (Limit::Nodes, "max_nodes"),
            (Limit::TextBytes, "max_text_bytes"),
        ] {
            assert_eq!(limit.name(), name);
        }
    }
}
