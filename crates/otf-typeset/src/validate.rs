//! Checking a tree before rendering it: [`validate`] and [`Diagnostic`].
//!
//! Rendering and [`validate`] run the same checks, in the same order
//! ([`before_layout`]): rendering stops at the first problem, [`validate`]
//! collects them all. So the first diagnostic is the error a render would
//! return before layout, and an empty list means every check before layout
//! passes.

use std::fmt::Write as _;

use crate::{Error, Limit, Tree};
use otf_treeframe_style::{Media, Styles};

use crate::{PageOptions, Resources, page};

/// What [`validate`] checks a tree for: the page it will be laid out on,
/// and for image output the scale and pixel limit. Every options type
/// converts into it.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ValidateOptions {
    /// The page.
    pub page: PageOptions,
    /// For image output: the scale, and the most pixels the image may have.
    pub raster: Option<(f32, u64)>,
    /// For image output: what is wrong with the quality or level.
    #[cfg(feature = "raster")]
    pub(crate) encoding: Option<Error>,
    /// For PDF: what it cannot have, and what its profiles ask.
    #[cfg(feature = "pdf")]
    pub(crate) pdf: Option<crate::pdf::Needs>,
}

/// What the kind of output adds to the checks.
#[derive(Default)]
pub(crate) struct Output {
    /// For an image: its scale, and the most pixels it may have.
    pub raster: Option<(f32, u64)>,
    /// For PDF: what it cannot have, and what its profiles ask.
    #[cfg(feature = "pdf")]
    pub pdf: Option<crate::pdf::Needs>,
}

impl ValidateOptions {
    /// Checks for laying out on `page`.
    pub fn new(page: PageOptions) -> Self {
        Self {
            page,
            raster: None,
            #[cfg(feature = "raster")]
            encoding: None,
            #[cfg(feature = "pdf")]
            pdf: None,
        }
    }
}

impl From<PageOptions> for ValidateOptions {
    fn from(page: PageOptions) -> Self {
        Self::new(page)
    }
}

impl From<&PageOptions> for ValidateOptions {
    fn from(page: &PageOptions) -> Self {
        Self::new(page.clone())
    }
}

#[cfg(feature = "raster")]
impl From<&crate::ImageOptions> for ValidateOptions {
    fn from(options: &crate::ImageOptions) -> Self {
        Self {
            raster: Some((options.scale, options.max_output_pixels)),
            encoding: options.encoding().err(),
            ..Self::new(options.page.clone())
        }
    }
}

#[cfg(feature = "raster")]
impl From<crate::ImageOptions> for ValidateOptions {
    fn from(options: crate::ImageOptions) -> Self {
        Self::from(&options)
    }
}

#[cfg(feature = "svg")]
impl From<&crate::SvgOptions> for ValidateOptions {
    fn from(options: &crate::SvgOptions) -> Self {
        Self::new(options.page.clone())
    }
}

#[cfg(feature = "svg")]
impl From<crate::SvgOptions> for ValidateOptions {
    fn from(options: crate::SvgOptions) -> Self {
        Self::new(options.page)
    }
}

#[cfg(feature = "pdf")]
impl From<&crate::PdfOptions> for ValidateOptions {
    fn from(options: &crate::PdfOptions) -> Self {
        Self {
            pdf: Some(options.needs()),
            ..Self::new(options.page.clone())
        }
    }
}

#[cfg(feature = "pdf")]
impl From<crate::PdfOptions> for ValidateOptions {
    fn from(options: crate::PdfOptions) -> Self {
        Self::from(&options)
    }
}

/// One problem [`validate`] found: an [`Error`] in a form to show, log or
/// send as JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Diagnostic {
    /// The stable code: `ERR_TREEFRAME_UNSUPPORTED`, `ERR_TREEFRAME_INVALID` or
    /// `ERR_TREEFRAME_LIMIT`; `ERR_TREEFRAME_CANCELLED` last, if checking was
    /// stopped.
    pub code: &'static str,
    /// The node at fault, as `div#invoice > p[2]`; `None` for problems
    /// with the options or the document as a whole.
    pub path: Option<String>,
    /// The class, `style` property, tag or attribute at fault, as written.
    pub subject: Option<String>,
    /// What is wrong.
    pub message: String,
    /// What to do instead, where Typeset has an alternative; or that there
    /// is none yet.
    pub hint: Option<String>,
    /// For `ERR_TREEFRAME_LIMIT`, the limit's option name, such as
    /// `max_depth`.
    pub limit: Option<&'static str>,
}

impl From<&Error> for Diagnostic {
    fn from(error: &Error) -> Self {
        Self {
            code: error.code_name(),
            path: error.path().map(ToString::to_string),
            subject: error.subject().map(str::to_owned),
            message: error.message().to_owned(),
            hint: error.hint().map(str::to_owned),
            limit: error.limit().map(Limit::name),
        }
    }
}

impl From<Error> for Diagnostic {
    fn from(error: Error) -> Self {
        Self::from(&error)
    }
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)?;
        if let Some(path) = &self.path {
            write!(f, " at {path}")?;
        }
        if let Some(hint) = &self.hint {
            write!(f, ". Hint: {hint}")?;
        }
        Ok(())
    }
}

impl Diagnostic {
    /// The diagnostic as a JSON object, with every field present
    /// (`null` where there is nothing):
    ///
    /// ```json
    /// {"code":"ERR_TREEFRAME_UNSUPPORTED","path":"div > p[2]","subject":"float-left",
    ///  "message":"class \"float-left\"","hint":"Floats are not supported: …","limit":null}
    /// ```
    pub fn to_json(&self) -> String {
        let mut out = String::from("{");
        field(&mut out, "code", Some(self.code));
        out.push(',');
        field(&mut out, "path", self.path.as_deref());
        out.push(',');
        field(&mut out, "subject", self.subject.as_deref());
        out.push(',');
        field(&mut out, "message", Some(&self.message));
        out.push(',');
        field(&mut out, "hint", self.hint.as_deref());
        out.push(',');
        field(&mut out, "limit", self.limit);
        out.push('}');
        out
    }

    /// `diagnostics` as a JSON array of [`to_json`](Self::to_json) objects.
    pub fn list_to_json(diagnostics: &[Diagnostic]) -> String {
        let mut out = String::from("[");
        for (i, d) in diagnostics.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&d.to_json());
        }
        out.push(']');
        out
    }
}

fn field(out: &mut String, name: &str, value: Option<&str>) {
    json_string(out, name);
    out.push(':');
    match value {
        Some(value) => json_string(out, value),
        None => out.push_str("null"),
    }
}

/// Writes `text` as a JSON string.
pub(crate) fn json_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Every problem rendering `tree` would stop at that the tree, its styles,
/// the images and the fonts decide, in the order rendering meets them: the
/// options (quality or compression level, scale, page size, output pixels, margins), then the tree in
/// document order (within an element: its SVG attributes, its classes as
/// written, its `style` properties), then its images, then for a PDF what its
/// profiles refuse and conic gradients, then what layout
/// checks before measuring (table structure and collapsed borders, an
/// inline element's `lang` and `dir`, `vertical-align` on inline boxes,
/// masks on inline elements, SVG paint and paths, text with no font).
///
/// The first diagnostic is the error
/// [`render_image`](crate::render_image), [`render_svg`](crate::render_svg)
/// or [`render_pdf`](crate::render_pdf) returns with the same options.
/// Empty means rendering can fail only on what needs the layout: more
/// pages than `max_pages`, or an `#id` link whose target lands on no
/// page.
///
/// ```
/// # #[cfg(feature = "tailwind")] {
/// use otf_typeset::{PageOptions, PageSize, Resources, Tree, validate};
///
/// let tree = Tree::from_json(br##"{"type": "div", "className": "p-4 float-left",
///     "children": [{"type": "p", "className": "hover:underline blur-md"}]}"##)?;
/// let found = validate(&tree, &Resources::new(), PageOptions::new(PageSize::A4));
/// let subjects: Vec<_> = found.iter().filter_map(|d| d.subject.as_deref()).collect();
/// assert_eq!(subjects, ["float-left", "hover:underline", "blur-md"]);
/// assert_eq!(found[2].path.as_deref(), Some("div > p[1]"));
/// assert!(found.iter().all(|d| d.hint.is_some()));
/// # }
/// # Ok::<(), otf_typeset::Error>(())
/// ```
pub fn validate(
    tree: &Tree,
    resources: &Resources,
    options: impl Into<ValidateOptions>,
) -> Vec<Diagnostic> {
    let options = options.into();
    let mut problems = Vec::new();
    let output = Output {
        raster: options.raster,
        #[cfg(feature = "pdf")]
        pdf: options.pdf,
    };
    #[cfg(feature = "raster")]
    if options.page.go_on().is_ok() {
        problems.extend(options.encoding);
    }
    if let Err(e) = before_layout(tree, resources, &options.page, &output, Some(&mut problems)) {
        problems.push(e);
    }
    problems.iter().map(Diagnostic::from).collect()
}

/// [`validate`] for JSON: a tree the reader refuses gives its one error;
/// otherwise the tree's diagnostics. Reads with the default
/// [`Limits`](otf_treeframe_nodes::Limits), as [`Tree::from_json`].
pub fn validate_json(
    json: &[u8],
    resources: &Resources,
    options: impl Into<ValidateOptions>,
) -> Vec<Diagnostic> {
    match Tree::from_json(json) {
        Ok(tree) => validate(&tree, resources, options),
        Err(e) => vec![Diagnostic::from(e)],
    }
}

/// What the checks before layout produce: the page area, the styles and
/// the decoded images.
pub(crate) struct Ready {
    /// The page area: the page less its margins.
    pub area: (f32, f32),
    pub styles: Styles,
    #[cfg(feature = "raster")]
    pub decoded: crate::images::Decoded,
}

/// The checks every render makes before layout, in order. With `problems`,
/// each problem is kept and checking goes on where it can; without, the
/// first is returned. Either way the order is the same, which is what
/// keeps [`validate`] and rendering in step.
pub(crate) fn before_layout(
    tree: &Tree,
    resources: &Resources,
    options: &PageOptions,
    output: &Output,
    mut problems: Option<&mut Vec<Error>>,
) -> Result<Option<Ready>, Error> {
    options.go_on()?;
    let report = |e: Error, problems: &mut Option<&mut Vec<Error>>| match problems {
        Some(p) => {
            p.push(e);
            Ok(())
        }
        None => Err(e),
    };
    let raster = output.raster;
    let mut page_ok = true;
    if let Some((scale, _)) = raster
        && !(scale.is_finite() && scale > 0.0)
    {
        report(Error::invalid(format!("scale {scale}")), &mut problems)?;
        page_ok = false;
    }
    if let Err(e) = page::check(options.width, options.height) {
        report(e, &mut problems)?;
        page_ok = false;
    }
    if !page_ok {
        // Nothing below means anything without a page.
        return Ok(None);
    }
    if let Some((scale, max)) = raster {
        let width = (f64::from(options.width) * f64::from(scale)).ceil();
        let height = (f64::from(options.height) * f64::from(scale)).ceil();
        if width * height > max as f64
            || width > f64::from(u32::MAX)
            || height > f64::from(u32::MAX)
        {
            report(
                Error::limit_exceeded(
                    Limit::OutputPixels,
                    usize::try_from(max).unwrap_or(usize::MAX),
                ),
                &mut problems,
            )?;
        }
    }
    let m = options.margins;
    let area = (
        options.width - m.horizontal(),
        options.height - m.vertical(),
    );
    if !(area.0 > 0.0 && area.1 > 0.0) {
        report(
            Error::invalid(format!(
                "page margins {} {} {} {} leave no page area in {} × {}",
                m.top, m.right, m.bottom, m.left, options.width, options.height
            )),
            &mut problems,
        )?;
        return Ok(None);
    }
    let media = Media::new(area.0, area.1).color_scheme(options.color_scheme);
    let checking = problems.is_some();
    // Checking computes the styles without what failed, to check layout's
    // part as well.
    let styles = match &mut problems {
        Some(p) => {
            let (styles, found) =
                otf_treeframe_style::compute_checked(tree, &resources.theme, options.base, media);
            p.extend(found.into_iter().map(Error::from));
            styles
        }
        None => Some(otf_treeframe_style::compute_cancellable(
            tree,
            &resources.theme,
            options.base,
            media,
            &options.token(),
        )?),
    };
    options.go_on()?;
    #[cfg(feature = "raster")]
    let decoded = crate::images::decode(
        tree,
        styles.as_ref().map_or(&[][..], Styles::as_slice),
        resources,
        options,
        problems.as_deref_mut(),
    )?;
    #[cfg(feature = "pdf")]
    if let (Some(pdf), Some(styles)) = (&output.pdf, &styles) {
        for e in pdf.check(tree, styles.as_slice()) {
            report(e, &mut problems)?;
        }
    }
    if checking {
        // What layout decides before measuring: rendering checks it in
        // `otf_treeframe_layout::layout`, in the same order.
        if let (Some(styles), Some(p)) = (&styles, problems) {
            #[cfg(feature = "raster")]
            let sizer = |node: usize,
                         source: &otf_treeframe_nodes::ImageSource|
             -> Result<(f32, f32), otf_treeframe_nodes::Error> {
                // An image that failed to decode is reported already.
                Ok(decoded.size(node, source).unwrap_or((1.0, 1.0)))
            };
            #[cfg(not(feature = "raster"))]
            let sizer = crate::no_raster_sizer;
            let text = |_: &str, _: usize, _: Option<usize>| Ok("1".to_owned());
            let options = otf_treeframe_layout::LayoutOptions::new(area.0, area.1)
                .image_size(&sizer)
                .fields(&text);
            let found = otf_treeframe_layout::check(tree, styles, &resources.fonts, &options);
            p.extend(found.into_iter().map(Error::from));
        }
        return Ok(None);
    }
    Ok(styles.map(|styles| Ready {
        area,
        styles,
        #[cfg(feature = "raster")]
        decoded,
    }))
}

/// Whether `code` is one a [`Diagnostic`] can carry. A guard for the
/// codes the JSON promises.
#[cfg(test)]
fn known(code: &str) -> bool {
    use otf_treeframe_nodes::ErrorCode;
    [
        ErrorCode::Unsupported,
        ErrorCode::Invalid,
        ErrorCode::Limit,
        ErrorCode::Cancelled,
    ]
    .iter()
    .any(|c| c.as_str() == code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_escapes_and_nulls() {
        let d = Diagnostic {
            code: "ERR_TREEFRAME_INVALID",
            path: None,
            subject: Some("a\"b\\c\n\u{1}".into()),
            message: "m".into(),
            hint: None,
            limit: None,
        };
        assert_eq!(
            d.to_json(),
            r#"{"code":"ERR_TREEFRAME_INVALID","path":null,"subject":"a\"b\\c\n\u0001","message":"m","hint":null,"limit":null}"#
        );
        assert!(known(d.code));
        assert_eq!(Diagnostic::list_to_json(&[]), "[]");
        assert_eq!(
            Diagnostic::list_to_json(&[d.clone(), d.clone()])
                .matches("\"code\"")
                .count(),
            2
        );
    }

    #[test]
    fn display_matches_the_error() {
        let e = Error::unsupported("class \"x\"")
            .with_subject("x")
            .with_hint(Some("do y"));
        assert_eq!(Diagnostic::from(&e).to_string(), e.to_string());
        let e = Error::limit_exceeded(Limit::Pages, 3);
        let d = Diagnostic::from(&e);
        assert_eq!(d.to_string(), e.to_string());
        assert_eq!(d.limit, Some("max_pages"));
    }
}
