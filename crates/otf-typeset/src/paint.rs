//! Painting: a laid-out page into a 2D-Engine scene.
//!
//! Boxes paint in CSS's order (CSS 2 Appendix E). A stacking context (the
//! page, a positioned box or flex item with a `z-index`, a box with
//! opacity below 1 or a transform) paints its background and borders, then
//! the stacking contexts inside it with negative `z-index`, then its
//! in-flow content, then its positioned boxes and the contexts with
//! `z-index` 0 or `auto` in document order, then those with positive
//! `z-index`, lowest first. Positioned boxes paint with their stacking
//! context, not their parent, under the clips of the boxes around them.

use std::collections::HashMap;

use otf_2d_engine_color::{BlendMode, Color as EngineColor};
use otf_2d_engine_draw::{Ink, parse_path};
use otf_2d_engine_geom::{
    Affine, Path, PathBuilder, PathEl, Point, Rect as GeomRect, RectRadii, Vec2,
};
use otf_2d_engine_scene::{
    Cap, ColorStop, Dash, EncodeError, Extend, FillRule, FontIdentity, FontRef, Glyph,
    GlyphOptions, ImageRef, Join, Paint, PaintColor, Sampling, Scene, SceneBuilder, SceneUnit,
    StrokeStyle,
};
use otf_fonts::FaceId;
use otf_typeset_layout::{Content, Face, Fragment, InlineBox, Rect, Sides, TableBorder, Text};
use otf_typeset_style::{
    BackgroundImage, BlendMode as CssBlend, BorderStyle, Color, ComputedStyle, DecorationStyle,
    DecorationThickness, Display, GradientDirection, GradientStop, Interpolation, Length,
    LinearGradient, Overflow, PositionAxis, RadialExtent, RadialGradient, RadialShape, RadialSize,
    Radius, ZIndex, svg_paint,
};
use otf_typeset_tree::{Error, LineCap, LineJoin, Paint as TreePaint, Shape, ShapeKind, Vector};

fn encode(e: EncodeError) -> Error {
    Error::invalid(format!("painting: {e}"))
}

/// The font and image handles of one or more scenes: pages of one document
/// share them, so a face or an image has one handle throughout.
#[derive(Default)]
pub(crate) struct Registry {
    /// The faces: `FontRef::new(i)` is `fonts[i]`.
    pub fonts: Vec<Face>,
    font_refs: HashMap<FaceId, u32>,
    /// The `img` elements: `ImageRef::new(i)` is `images[i]`.
    pub images: Vec<usize>,
    image_refs: HashMap<usize, u32>,
}

struct Painter<'p, 's> {
    styles: &'p [ComputedStyle],
    sizes: &'p HashMap<usize, (f32, f32)>,
    sb: SceneBuilder<'s>,
    reg: &'p mut Registry,
    /// The font handles this scene has recorded.
    declared: std::collections::HashSet<u32>,
}

/// Paints the page box `root` into a new scene, its handles from `reg`.
pub(crate) fn paint_root(
    styles: &[ComputedStyle],
    root: &Fragment,
    sizes: &HashMap<usize, (f32, f32)>,
    reg: &mut Registry,
) -> Result<Scene, Error> {
    let mut scene = Scene::with_unit(SceneUnit::Pixel);
    {
        let mut painter = Painter {
            styles,
            sizes,
            sb: SceneBuilder::new(&mut scene),
            reg,
            declared: std::collections::HashSet::new(),
        };
        painter.context(root, Affine::IDENTITY, 0.0, 0.0)?;
        painter.sb.finish().map_err(encode)?;
    }
    Ok(scene)
}

/// The paint an SVG shape draws with.
#[derive(Clone)]
struct SvgPaint {
    fill: Color,
    stroke: Color,
    width: f32,
    cap: LineCap,
    join: LineJoin,
}

impl SvgPaint {
    /// This paint under a shape's or group's own attributes.
    fn with(&self, own: &TreePaint) -> Result<Self, Error> {
        let color = |name: &str, text: &Option<String>, inherited: &Color| match text {
            Some(text) => svg_paint(text)
                .map_err(|why| Error::invalid(format!("svg {name} \"{text}\": {why}"))),
            None => Ok(inherited.clone()),
        };
        Ok(Self {
            fill: color("fill", &own.fill, &self.fill)?,
            stroke: color("stroke", &own.stroke, &self.stroke)?,
            width: own.stroke_width.map_or(self.width, |w| w as f32),
            cap: own.stroke_linecap.unwrap_or(self.cap),
            join: own.stroke_linejoin.unwrap_or(self.join),
        })
    }
}

/// A shape's outline in user units, and whether it takes a fill: all but
/// `line` do, an open `path` or `polyline` as if closed (SVG 2 §13.2).
fn shape_path(kind: &ShapeKind) -> Result<(Path, bool), Error> {
    let mut b = PathBuilder::new();
    let closed = match kind {
        ShapeKind::Path { d } => {
            let path = parse_path(d)
                .map_err(|e| Error::invalid(format!("svg path \"{}\": {e}", short(d))))?;
            return Ok((path, true));
        }
        ShapeKind::Rect {
            x,
            y,
            width,
            height,
            rx,
            ry,
        } => {
            // SVG 2 §10.2: a missing radius takes the other's value, and
            // each is at most half the side.
            let rx = rx.or(*ry).unwrap_or(0.0).min(width / 2.0);
            let ry = ry.or(Some(rx)).unwrap_or(0.0).min(height / 2.0);
            if *width <= 0.0 || *height <= 0.0 {
                return Ok((b.build(), true));
            }
            if rx > 0.0 && ry > 0.0 {
                let d = format!(
                    "M{} {y}H{}A{rx} {ry} 0 0 1 {} {}V{}A{rx} {ry} 0 0 1 {} {}H{}A{rx} {ry} 0 0 1 {x} {}V{}A{rx} {ry} 0 0 1 {} {y}Z",
                    x + rx,
                    x + width - rx,
                    x + width,
                    y + ry,
                    y + height - ry,
                    x + width - rx,
                    y + height,
                    x + rx,
                    y + height - ry,
                    y + ry,
                    x + rx,
                );
                let path = parse_path(&d).map_err(|e| Error::invalid(format!("svg rect: {e}")))?;
                return Ok((path, true));
            }
            b.rect(GeomRect::new(*x, *y, x + width, y + height));
            true
        }
        ShapeKind::Circle { cx, cy, r } => {
            if *r > 0.0 {
                b.circle(Point::new(*cx, *cy), *r);
            }
            true
        }
        ShapeKind::Ellipse { cx, cy, rx, ry } => {
            if *rx > 0.0 && *ry > 0.0 {
                b.ellipse(Point::new(*cx, *cy), Vec2::new(*rx, *ry));
            }
            true
        }
        ShapeKind::Line { x1, y1, x2, y2 } => {
            b.move_to(Point::new(*x1, *y1));
            b.line_to(Point::new(*x2, *y2));
            false
        }
        ShapeKind::Polyline { points } | ShapeKind::Polygon { points } => {
            for (i, [px, py]) in points.iter().enumerate() {
                if i == 0 {
                    b.move_to(Point::new(*px, *py));
                } else {
                    b.line_to(Point::new(*px, *py));
                }
            }
            if matches!(kind, ShapeKind::Polygon { .. }) && !points.is_empty() {
                b.close();
            }
            true
        }
        ShapeKind::Group { .. } => true,
        other => {
            return Err(Error::unsupported(format!("svg <{}>", other.name())));
        }
    };
    Ok((b.build(), closed))
}

/// The start of `text`, for error messages.
fn short(text: &str) -> String {
    match text.char_indices().nth(40) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text.to_owned(),
    }
}

/// A text decoration's line: from `x0` to `x1`, its top edge at `top`.
#[derive(Clone, Copy)]
struct DecorationLine {
    x0: f32,
    x1: f32,
    top: f32,
    thickness: f32,
    style: DecorationStyle,
}

/// A box painted with its stacking context rather than its parent.
struct Layer<'f> {
    frag: &'f Fragment,
    /// The space its parent paints in.
    outer: Affine,
    /// Its parent's border box.
    px: f32,
    py: f32,
    /// The clips of the boxes between it and its context.
    clips: Vec<Path>,
    z: i32,
    /// It is a stacking context itself.
    context: bool,
}

/// Whether a box has a transform (and so is a stacking context).
fn transformed(style: &ComputedStyle) -> bool {
    px(style.translate.x, 1.0) != 0.0
        || px(style.translate.y, 1.0) != 0.0
        || style.rotate != 0.0
        || style.scale.x != 1.0
        || style.scale.y != 1.0
}

/// The corner radii of a box `w` × `h`, scaled down together where they
/// overlap (CSS Backgrounds 3 §5.5).
/// A box's corner radii and border widths as this piece of it draws them:
/// none at an edge a page break cut (`box-decoration-break: slice`).
fn sliced(frag: &Fragment, style: &ComputedStyle, w: f32, h: f32) -> ([f32; 4], Sides) {
    let mut r = radii(style, w, h);
    let mut b = frag.border;
    if frag.cut_before {
        r[0] = 0.0;
        r[1] = 0.0;
        b.top = 0.0;
    }
    if frag.cut_after {
        r[2] = 0.0;
        r[3] = 0.0;
        b.bottom = 0.0;
    }
    (r, b)
}

fn radii(style: &ComputedStyle, w: f32, h: f32) -> [f32; 4] {
    let r = |radius: Radius| match radius {
        Radius::Full => f32::INFINITY,
        Radius::Length(Length::Px(px)) => px.max(0.0),
        Radius::Length(Length::Percent(p)) => (p / 100.0 * w.min(h)).max(0.0),
        Radius::Length(_) => 0.0,
    };
    let mut c = [
        r(style.border_top_left_radius),
        r(style.border_top_right_radius),
        r(style.border_bottom_right_radius),
        r(style.border_bottom_left_radius),
    ];
    let half = w.min(h) / 2.0;
    for v in &mut c {
        if v.is_infinite() {
            *v = half;
        }
    }
    let [tl, tr, br, bl] = c;
    let mut f = 1.0f32;
    for (sum, side) in [(tl + tr, w), (bl + br, w), (tl + bl, h), (tr + br, h)] {
        if sum > side && sum > 0.0 {
            f = f.min(side / sum);
        }
    }
    c.map(|v| v * f)
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: [f32; 4]) -> Path {
    let rect = GeomRect::new(
        f64::from(x),
        f64::from(y),
        f64::from(x + w),
        f64::from(y + h),
    );
    let mut b = PathBuilder::new();
    if r.iter().all(|v| *v <= 0.0) {
        b.rect(rect);
    } else {
        let [tl, tr, br, bl] = r.map(f64::from);
        b.rounded_rect(rect, RectRadii::new(tl, tr, br, bl));
    }
    b.build()
}

/// The radii of a box inset by `d` on each side.
fn inset_radii(r: [f32; 4], d: &Sides) -> [f32; 4] {
    let [tl, tr, br, bl] = r;
    [
        (tl - d.top.max(d.left)).max(0.0),
        (tr - d.top.max(d.right)).max(0.0),
        (br - d.bottom.max(d.right)).max(0.0),
        (bl - d.bottom.max(d.left)).max(0.0),
    ]
}

/// A colour as the engine paints it; `currentcolor` takes `current`.
fn ink(color: &Color, current: &Color) -> Option<EngineColor> {
    match color {
        Color::Ink(Ink::Rgb(c)) => Some(*c),
        Color::CurrentColor(alpha) => match current {
            Color::Ink(Ink::Rgb(c)) => Some(c.with_alpha_multiplied(*alpha)),
            _ => None,
        },
        _ => None,
    }
}

fn solid(color: EngineColor) -> Paint {
    Paint::Solid(PaintColor::from(color))
}

fn px(length: Length, base: f32) -> f32 {
    match length {
        Length::Px(v) => v,
        Length::Percent(p) => p / 100.0 * base,
        _ => 0.0,
    }
}

impl Painter<'_, '_> {
    fn style(&self, index: usize) -> &ComputedStyle {
        static INITIAL: std::sync::OnceLock<ComputedStyle> = std::sync::OnceLock::new();
        self.styles
            .get(index)
            .unwrap_or_else(|| INITIAL.get_or_init(ComputedStyle::initial))
    }

    /// Whether a box makes a stacking context, and its `z-index` there
    /// (`z-index` applies to positioned boxes and flex items).
    fn stacking(&self, frag: &Fragment, in_flex: bool) -> (bool, i32) {
        let style = self.style(frag.style);
        let z = match style.z_index {
            ZIndex::Index(z) if frag.positioned || in_flex => Some(z),
            _ => None,
        };
        let context = z.is_some()
            || style.opacity < 1.0
            || transformed(style)
            || style.mix_blend_mode != CssBlend::Normal;
        (context, z.unwrap_or(0))
    }

    /// A box's content clip (`overflow-hidden`), at border box (`x`, `y`).
    fn clip_of(&self, frag: &Fragment, x: f32, y: f32) -> Option<Path> {
        let style = self.style(frag.style);
        if style.overflow == Overflow::Visible {
            return None;
        }
        let (w, h) = (frag.rect.width, frag.rect.height);
        let (r, b) = sliced(frag, style, w, h);
        Some(rounded(
            x + b.left,
            y + b.top,
            (w - b.left - b.right).max(0.0),
            (h - b.top - b.bottom).max(0.0),
            inset_radii(r, &b),
        ))
    }

    /// Paints a stacking context whose parent's border box is at (`px0`,
    /// `py0`) in the space `outer` maps to the page.
    fn context(&mut self, frag: &Fragment, outer: Affine, px0: f32, py0: f32) -> Result<(), Error> {
        let style = self.style(frag.style).clone();
        let (x, y) = (px0 + frag.rect.x, py0 + frag.rect.y);
        let (w, h) = (frag.rect.width, frag.rect.height);
        if style.opacity <= 0.0 {
            return Ok(());
        }
        if style.mix_blend_mode != CssBlend::Normal {
            return Err(Error::unsupported(
                "mix-blend-mode other than normal (2D-Engine composites source-over only)",
            )
            .with_subject("mix-blend-mode")
            .with_hint(otf_typeset_style::gaps::layout_hint("mix-blend-mode")));
        }
        // Transforms, about the box's centre (`origin-center`).
        let inner = if transformed(&style) {
            let tx = px(style.translate.x, w);
            let ty = px(style.translate.y, h);
            let c = Vec2::new(f64::from(x + w / 2.0), f64::from(y + h / 2.0));
            Affine::translate(-c)
                .then(Affine::scale_non_uniform(
                    f64::from(style.scale.x),
                    f64::from(style.scale.y),
                ))
                .then(Affine::rotate(f64::from(style.rotate).to_radians()))
                .then(Affine::translate(
                    c + Vec2::new(f64::from(tx), f64::from(ty)),
                ))
                .then(outer)
        } else {
            outer
        };
        let layered = style.opacity < 1.0;
        if layered {
            self.sb
                .push_layer(BlendMode::SrcOver, style.opacity, Affine::IDENTITY, None)
                .map_err(encode)?;
        }
        let (r, b) = sliced(frag, &style, w, h);
        self.background(&style, x, y, w, h, r, frag, inner)?;
        self.borders(&style, x, y, w, h, r, &b, inner)?;
        let clip = self.clip_of(frag, x, y);
        if let Some(clip) = &clip {
            self.sb
                .push_layer(BlendMode::SrcOver, 1.0, inner, Some(clip))
                .map_err(encode)?;
        }
        let mut layers = Vec::new();
        self.collect(frag, inner, x, y, &mut Vec::new(), &mut layers);
        // Stable: equal z-index keeps document order.
        layers.sort_by_key(|l| l.z);
        for layer in layers.iter().filter(|l| l.z < 0) {
            self.layer(layer)?;
        }
        self.content(frag, &style, x, y, r, inner)?;
        for layer in layers.iter().filter(|l| l.z >= 0) {
            self.layer(layer)?;
        }
        if clip.is_some() {
            self.sb.pop_layer().map_err(encode)?;
        }
        if layered {
            self.sb.pop_layer().map_err(encode)?;
        }
        Ok(())
    }

    /// Finds the boxes inside `frag` that paint with its stacking context:
    /// positioned boxes and nested contexts, not looking inside the latter.
    fn collect<'f>(
        &self,
        frag: &'f Fragment,
        outer: Affine,
        x: f32,
        y: f32,
        clips: &mut Vec<Path>,
        out: &mut Vec<Layer<'f>>,
    ) {
        let in_flex = self.style(frag.style).display == Display::Flex;
        for child in &frag.children {
            let (context, z) = self.stacking(child, in_flex);
            if context || child.positioned {
                out.push(Layer {
                    frag: child,
                    outer,
                    px: x,
                    py: y,
                    clips: clips.clone(),
                    z,
                    context,
                });
                if context {
                    continue;
                }
            }
            let (cx, cy) = (x + child.rect.x, y + child.rect.y);
            let clip = self.clip_of(child, cx, cy);
            let clipped = clip.is_some();
            if let Some(clip) = clip {
                clips.push(clip);
            }
            self.collect(child, outer, cx, cy, clips, out);
            if clipped {
                clips.pop();
            }
        }
    }

    /// Paints a box that its stacking context collected, under the clips of
    /// the boxes between them.
    fn layer(&mut self, layer: &Layer<'_>) -> Result<(), Error> {
        for clip in &layer.clips {
            self.sb
                .push_layer(BlendMode::SrcOver, 1.0, layer.outer, Some(clip))
                .map_err(encode)?;
        }
        if layer.context {
            self.context(layer.frag, layer.outer, layer.px, layer.py)?;
        } else {
            self.plain(layer.frag, layer.outer, layer.px, layer.py)?;
        }
        for _ in &layer.clips {
            self.sb.pop_layer().map_err(encode)?;
        }
        Ok(())
    }

    /// Paints a box that is no stacking context: its background, borders
    /// and content, leaving its positioned descendants to its context.
    fn plain(&mut self, frag: &Fragment, outer: Affine, px0: f32, py0: f32) -> Result<(), Error> {
        let style = self.style(frag.style).clone();
        let (x, y) = (px0 + frag.rect.x, py0 + frag.rect.y);
        let (w, h) = (frag.rect.width, frag.rect.height);
        let (r, b) = sliced(frag, &style, w, h);
        self.background(&style, x, y, w, h, r, frag, outer)?;
        self.borders(&style, x, y, w, h, r, &b, outer)?;
        let clip = self.clip_of(frag, x, y);
        if let Some(clip) = &clip {
            self.sb
                .push_layer(BlendMode::SrcOver, 1.0, outer, Some(clip))
                .map_err(encode)?;
        }
        self.content(frag, &style, x, y, r, outer)?;
        if clip.is_some() {
            self.sb.pop_layer().map_err(encode)?;
        }
        Ok(())
    }

    /// A box's in-flow content: its image, its in-flow children, its text.
    fn content(
        &mut self,
        frag: &Fragment,
        style: &ComputedStyle,
        x: f32,
        y: f32,
        r: [f32; 4],
        outer: Affine,
    ) -> Result<(), Error> {
        if let Content::Vector { vector, clip } = &frag.content {
            self.vector(vector, *clip, x, y, style, outer)?;
        }
        if let Content::Image { node, dest, clip } = &frag.content {
            self.image(
                *node,
                *dest,
                *clip,
                x,
                y,
                inset_radii(r, &add(&frag.border, &frag.padding)),
                outer,
            )?;
        }
        if let Some(marker) = &frag.marker {
            self.plain(marker, outer, x, y)?;
        }
        let in_flex = style.display == Display::Flex;
        for child in &frag.children {
            let (context, _) = self.stacking(child, in_flex);
            if !context && !child.positioned {
                self.plain(child, outer, x, y)?;
            }
        }
        if let Content::TableBorders(borders) = &frag.content {
            self.table_borders(borders, x, y, outer)?;
        }
        if let Content::Text(text) = &frag.content {
            self.text(text, x, y, outer)?;
        }
        Ok(())
    }

    /// A collapsing table's lines, over its cells: solid, or two lines a
    /// third as wide each for double (from 3 px, as in Chrome).
    fn table_borders(
        &mut self,
        borders: &[TableBorder],
        x: f32,
        y: f32,
        outer: Affine,
    ) -> Result<(), Error> {
        for border in borders {
            let owner = self.style(border.owner);
            let Some(color) = ink(&border.color, &owner.color) else {
                continue;
            };
            if color.a <= 0.0 {
                continue;
            }
            let r = border.rect;
            let (bx, by) = (x + r.x, y + r.y);
            let thick = if border.vertical { r.width } else { r.height };
            let mut parts = Vec::with_capacity(2);
            if border.style == BorderStyle::Double && thick >= 3.0 {
                let third = thick / 3.0;
                if border.vertical {
                    parts.push((bx, by, third, r.height));
                    parts.push((bx + thick - third, by, third, r.height));
                } else {
                    parts.push((bx, by, r.width, third));
                    parts.push((bx, by + thick - third, r.width, third));
                }
            } else {
                parts.push((bx, by, r.width, r.height));
            }
            for (px, py, pw, ph) in parts {
                let area = rounded(px, py, pw, ph, [0.0; 4]);
                self.sb
                    .fill(FillRule::NonZero, outer, &solid(color), &area)
                    .map_err(encode)?;
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn background(
        &mut self,
        style: &ComputedStyle,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: [f32; 4],
        frag: &Fragment,
        outer: Affine,
    ) -> Result<(), Error> {
        if w <= 0.0 || h <= 0.0 {
            return Ok(());
        }
        let area = rounded(x, y, w, h, r);
        if let Some(color) = ink(&style.background_color, &style.color)
            && color.a > 0.0
        {
            self.sb
                .fill(FillRule::NonZero, outer, &solid(color), &area)
                .map_err(encode)?;
        }
        // Positioned on the padding box, painted over the border box.
        let b = &frag.border;
        self.background_image(
            style,
            x + b.left,
            y + b.top,
            (w - b.left - b.right).max(0.0),
            (h - b.top - b.bottom).max(0.0),
            &area,
            outer,
        )
    }

    /// Fills `area` with `style`'s gradient, laid over the gradient box at
    /// (`x`, `y`), `w` × `h`.
    #[allow(clippy::too_many_arguments)]
    fn background_image(
        &mut self,
        style: &ComputedStyle,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        area: &Path,
        outer: Affine,
    ) -> Result<(), Error> {
        let (paint, shape) = match &style.background_image {
            BackgroundImage::None => return Ok(()),
            BackgroundImage::Linear(g) => match self.gradient(g, &style.color, x, y, w, h)? {
                Some(paint) => (paint, Affine::IDENTITY),
                None => return Ok(()),
            },
            BackgroundImage::Radial(g) => match self.radial(g, &style.color, x, y, w, h)? {
                Some(drawn) => drawn,
                None => return Ok(()),
            },
        };
        // An ellipse is a circle under `shape`; the area goes in with the
        // inverse, so it lands where it was.
        let area = match shape.inverse() {
            Some(inverse) if shape != Affine::IDENTITY => area.transformed(inverse),
            _ => area.clone(),
        };
        self.sb
            .fill(FillRule::NonZero, shape.then(outer), &paint, &area)
            .map_err(encode)
    }

    /// A `radial-gradient()` over the box at (`x`, `y`), `w` × `h` (CSS
    /// Images 3 §3.2): its paint, and the transform that stretches its
    /// circle into an ellipse.
    #[allow(clippy::too_many_arguments)]
    fn radial(
        &mut self,
        g: &RadialGradient,
        current: &Color,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> Result<Option<(Paint, Affine)>, Error> {
        let axis = |a: PositionAxis, size: f32| {
            let offset = px(a.offset, size);
            if a.from_end { size - offset } else { offset }
        };
        let (cx, cy) = (axis(g.center.x, w), axis(g.center.y, h));
        // Distances to the sides, and the corners as offsets from the centre.
        let (left, right, top, bottom) = (cx.abs(), (w - cx).abs(), cy.abs(), (h - cy).abs());
        let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
        let hypot = |(a, b): (f32, f32)| (a * a + b * b).sqrt();
        let pick = |farthest: bool| {
            let mut best = corners[0];
            for c in corners {
                let better = if farthest {
                    hypot(c) > hypot(best)
                } else {
                    hypot(c) < hypot(best)
                };
                if better {
                    best = c;
                }
            }
            best
        };
        let sides = |farthest: bool| {
            if farthest {
                (left.max(right), top.max(bottom))
            } else {
                (left.min(right), top.min(bottom))
            }
        };
        let (rx, ry) = match (g.shape, g.size) {
            (_, RadialSize::Radius(r)) => {
                let r = px(r, w);
                (r, r)
            }
            (_, RadialSize::Radii(a, b)) => (px(a, w), px(b, h)),
            (RadialShape::Circle, RadialSize::Extent(e)) => {
                let r = match e {
                    RadialExtent::ClosestSide => left.min(right).min(top).min(bottom),
                    RadialExtent::FarthestSide => left.max(right).max(top).max(bottom),
                    RadialExtent::ClosestCorner => hypot(pick(false)),
                    RadialExtent::FarthestCorner => hypot(pick(true)),
                };
                (r, r)
            }
            (RadialShape::Ellipse, RadialSize::Extent(e)) => match e {
                RadialExtent::ClosestSide => sides(false),
                RadialExtent::FarthestSide => sides(true),
                // Through the corner, with the aspect ratio of the
                // matching side size.
                RadialExtent::ClosestCorner | RadialExtent::FarthestCorner => {
                    let farthest = e == RadialExtent::FarthestCorner;
                    let (sx, sy) = sides(farthest);
                    let (dx, dy) = pick(farthest);
                    if sx <= 0.0 || sy <= 0.0 {
                        (0.0, 0.0)
                    } else {
                        let k = sx / sy;
                        let ry = ((dx / k).powi(2) + dy * dy).sqrt();
                        (k * ry, ry)
                    }
                }
            },
        };
        if g.stops.is_empty() {
            return Ok(None);
        }
        // A shape with no size paints as its last colour (CSS Images 3
        // §3.2.3), as a zero-height ellipse does and as near as matters for
        // the others.
        if rx <= 0.01 || ry <= 0.01 || !rx.is_finite() || !ry.is_finite() {
            let last = g.stops.last().map(|s| &s.color);
            let color = last
                .and_then(|c| ink(c, current))
                .unwrap_or(EngineColor::TRANSPARENT);
            return Ok(Some((solid(color), Affine::IDENTITY)));
        }
        // The gradient ray runs right from the centre; stops past 100% go
        // further out, so the circle grows to reach the last one.
        let stops = self.stops(&g.stops, g.interpolation, current, rx, true)?;
        let Some((stops, reach)) = stops else {
            return Ok(None);
        };
        let center = Point::new(f64::from(x + cx), f64::from(y + cy));
        let paint = Paint::RadialGradient {
            center,
            radius: f64::from(rx * reach),
            focal: None,
            stops,
            extend: Extend::Pad,
        };
        let shape = if (ry - rx).abs() <= f32::EPSILON * rx {
            Affine::IDENTITY
        } else {
            let c = Vec2::new(center.x, center.y);
            Affine::translate(-c)
                .then(Affine::scale_non_uniform(1.0, f64::from(ry / rx)))
                .then(Affine::translate(c))
        };
        Ok(Some((paint, shape)))
    }

    /// A gradient's stops along a ray `length` px long (CSS Images 3
    /// §3.5.3). With `stretch`, stops past the ray's end stretch it: the
    /// second value is how far (at least 1), and positions are fractions of
    /// that reach; without, they are clamped to the end.
    fn stops(
        &mut self,
        list: &[GradientStop],
        interpolation: Interpolation,
        current: &Color,
        length: f32,
        stretch: bool,
    ) -> Result<Option<(otf_2d_engine_scene::StopsRef, f32)>, Error> {
        let n = list.len();
        if n == 0 {
            return Ok(None);
        }
        let mut pos: Vec<Option<f32>> = list
            .iter()
            .map(|s| s.position.map(|p| px(p, length) / length.max(f32::EPSILON)))
            .collect();
        if let Some(first) = pos.first_mut()
            && first.is_none()
        {
            *first = Some(0.0);
        }
        if let Some(last) = pos.last_mut()
            && last.is_none()
        {
            *last = Some(1.0);
        }
        let mut max = f32::NEG_INFINITY;
        for p in pos.iter_mut().flatten() {
            max = max.max(*p);
            *p = max;
        }
        let mut i = 0;
        while i < n {
            if pos.get(i).copied().flatten().is_none() {
                let start_i = i - 1;
                let mut end_i = i;
                while pos.get(end_i).copied().flatten().is_none() {
                    end_i += 1;
                }
                let a = pos.get(start_i).copied().flatten().unwrap_or(0.0);
                let b = pos.get(end_i).copied().flatten().unwrap_or(1.0);
                let steps = (end_i - start_i) as f32;
                for k in i..end_i {
                    if let Some(p) = pos.get_mut(k) {
                        *p = Some(a + (b - a) * (k - start_i) as f32 / steps);
                    }
                }
                i = end_i;
            }
            i += 1;
        }
        let reach = if stretch {
            pos.last().copied().flatten().unwrap_or(1.0).max(1.0)
        } else {
            1.0
        };
        let colors: Vec<EngineColor> = list
            .iter()
            .map(|s| ink(&s.color, current).unwrap_or(EngineColor::TRANSPARENT))
            .collect();
        let mut stops = Vec::new();
        for k in 0..n {
            let (Some(Some(p)), Some(color)) = (pos.get(k), colors.get(k)) else {
                continue;
            };
            let p = p / reach;
            stops.push(ColorStop::new(p.clamp(0.0, 1.0), *color));
            // Oklab is not a space the engine blends in: steps along the
            // way, blended here, make the gradient follow it.
            if interpolation == Interpolation::Oklab
                && let (Some(Some(q)), Some(next)) = (pos.get(k + 1), colors.get(k + 1))
                && q / reach > p
            {
                let q = q / reach;
                const STEPS: u32 = 16;
                for step in 1..STEPS {
                    let t = step as f32 / STEPS as f32;
                    let at = p + (q - p) * t;
                    stops.push(ColorStop::new(
                        at.clamp(0.0, 1.0),
                        oklab_mix(*color, *next, t),
                    ));
                }
            }
        }
        let stops = self.sb.intern_stops(&stops).map_err(encode)?;
        Ok(Some((stops, reach)))
    }

    /// A `linear-gradient()` over the box at (`x`, `y`), `w` × `h` (CSS
    /// Images 3 §3.1).
    fn gradient(
        &mut self,
        g: &LinearGradient,
        current: &Color,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> Result<Option<Paint>, Error> {
        let angle = match g.direction {
            GradientDirection::Angle(deg) => deg,
            GradientDirection::To { x: dx, y: dy } => match (dx, dy) {
                (0, -1) => 0.0,
                (1, 0) => 90.0,
                (0, 1) => 180.0,
                (-1, 0) => 270.0,
                // Corners: the angle that makes the corner's perpendicular
                // pass through the neighbouring corners.
                (sx, sy) => {
                    let a = (w / h.max(f32::EPSILON)).atan().to_degrees();
                    match (sx > 0, sy > 0) {
                        (true, false) => a,
                        (true, true) => 180.0 - a,
                        (false, true) => 180.0 + a,
                        (false, false) => 360.0 - a,
                    }
                }
            },
        };
        let rad = angle.to_radians();
        let (s, c) = rad.sin_cos();
        let length = (w * s).abs() + (h * c).abs();
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let start = Point::new(
            f64::from(cx - s * length / 2.0),
            f64::from(cy + c * length / 2.0),
        );
        let end = Point::new(
            f64::from(cx + s * length / 2.0),
            f64::from(cy - c * length / 2.0),
        );

        // Stop positions (CSS Images 3 §3.5.3). A linear gradient's line
        // stays put: stops past its end are clamped to it.
        let Some((stops, _)) = self.stops(&g.stops, g.interpolation, current, length, false)?
        else {
            return Ok(None);
        };
        Ok(Some(Paint::LinearGradient {
            start,
            end,
            stops,
            extend: Extend::Pad,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    fn borders(
        &mut self,
        style: &ComputedStyle,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: [f32; 4],
        b: &Sides,
        outer: Affine,
    ) -> Result<(), Error> {
        if b.top + b.right + b.bottom + b.left <= 0.0 || w <= 0.0 || h <= 0.0 {
            return Ok(());
        }
        let sides = [
            (b.top, &style.border_top_color, style.border_top_style),
            (b.right, &style.border_right_color, style.border_right_style),
            (
                b.bottom,
                &style.border_bottom_color,
                style.border_bottom_style,
            ),
            (b.left, &style.border_left_color, style.border_left_style),
        ];
        let colors: Vec<Option<EngineColor>> =
            sides.iter().map(|(_, c, _)| ink(c, &style.color)).collect();
        let first = colors.first().copied().flatten();
        let same_color = colors.iter().all(|c| *c == first);
        let first_style = style.border_top_style;
        let same_style = sides
            .iter()
            .all(|(width, _, s)| *width <= 0.0 || *s == first_style);
        let uniform = (b.top - b.right).abs() < 0.01
            && (b.top - b.bottom).abs() < 0.01
            && (b.top - b.left).abs() < 0.01;

        // Dashed and dotted borders of one width and colour: a stroke along
        // the middle of the border.
        if uniform
            && same_color
            && same_style
            && matches!(first_style, BorderStyle::Dashed | BorderStyle::Dotted)
        {
            let Some(color) = first else { return Ok(()) };
            let width = b.top;
            let half = width / 2.0;
            let path = rounded(
                x + half,
                y + half,
                (w - width).max(0.0),
                (h - width).max(0.0),
                r.map(|v| (v - half).max(0.0)),
            );
            let mut stroke = StrokeStyle::new(width);
            if first_style == BorderStyle::Dotted {
                stroke.start_cap = Cap::Round;
                stroke.end_cap = Cap::Round;
                stroke.dash = Some(Dash::new(&[0.0, width * 2.0], 0.0));
            } else {
                stroke.dash = Some(Dash::new(&[width * 3.0, width * 3.0], 0.0));
            }
            return self
                .sb
                .stroke(&stroke, outer, &solid(color), &path)
                .map_err(encode);
        }

        // Solid (and mixed) borders: the ring between the border box and
        // the padding box, the inner edge wound the other way. A `double`
        // side 3 px or wider (thinner ones draw solid, as in Chrome) is
        // its outer and inner thirds: two rings, which meet in the middle
        // of every other side.
        let inset = |d: &Sides| {
            rounded(
                x + d.left,
                y + d.top,
                (w - d.left - d.right).max(0.0),
                (h - d.top - d.bottom).max(0.0),
                inset_radii(r, d),
            )
        };
        let double = |width: f32, style: BorderStyle| style == BorderStyle::Double && width >= 3.0;
        let part = |width: f32, s: BorderStyle, fraction: f32| {
            width * if double(width, s) { fraction } else { 0.5 }
        };
        let split = |fraction: f32| Sides {
            top: part(b.top, style.border_top_style, fraction),
            right: part(b.right, style.border_right_style, fraction),
            bottom: part(b.bottom, style.border_bottom_style, fraction),
            left: part(b.left, style.border_left_style, fraction),
        };
        let any_double = sides.iter().any(|(width, _, s)| double(*width, *s));
        // The ring's contours from the outside in: one band, or two for a
        // double border (where a side is single its middle contours
        // coincide and the band is whole).
        let contours = if any_double {
            vec![
                rounded(x, y, w, h, r),
                inset(&split(1.0 / 3.0)),
                inset(&split(2.0 / 3.0)),
                inset(b),
            ]
        } else {
            vec![rounded(x, y, w, h, r), inset(b)]
        };
        let ring = ring(&contours);
        if same_color {
            let Some(color) = first else { return Ok(()) };
            return self
                .sb
                .fill(FillRule::NonZero, outer, &solid(color), &ring)
                .map_err(encode);
        }
        // Each side's colour in its trapezoid, cut by the ring.
        self.sb
            .push_layer(BlendMode::SrcOver, 1.0, outer, Some(&ring))
            .map_err(encode)?;
        let (x0, y0, x1, y1) = (x, y, x + w, y + h);
        let (ix0, iy0, ix1, iy1) = (x + b.left, y + b.top, x + w - b.right, y + h - b.bottom);
        let quads = [
            [(x0, y0), (x1, y0), (ix1, iy0), (ix0, iy0)],
            [(x1, y0), (x1, y1), (ix1, iy1), (ix1, iy0)],
            [(x1, y1), (x0, y1), (ix0, iy1), (ix1, iy1)],
            [(x0, y1), (x0, y0), (ix0, iy0), (ix0, iy1)],
        ];
        for ((quad, color), (width, _, _)) in quads.iter().zip(&colors).zip(&sides) {
            let Some(color) = color else { continue };
            if *width <= 0.0 || color.a <= 0.0 {
                continue;
            }
            let mut p = PathBuilder::new();
            for (k, (qx, qy)) in quad.iter().enumerate() {
                let pt = Point::new(f64::from(*qx), f64::from(*qy));
                if k == 0 {
                    p.move_to(pt);
                } else {
                    p.line_to(pt);
                }
            }
            p.close();
            self.sb
                .fill(
                    FillRule::NonZero,
                    Affine::IDENTITY.then(outer),
                    &solid(*color),
                    &p.build(),
                )
                .map_err(encode)?;
        }
        self.sb.pop_layer().map_err(encode)
    }

    /// An inline `svg`: its `viewBox` scaled into the content box, centred
    /// (`xMidYMid meet`), clipped to it (`svg { overflow: hidden }`), each
    /// shape filled and then stroked (SVG 2 §13.1) with the paint it has or
    /// inherits: from the shape, its groups, then the `svg`'s CSS.
    fn vector(
        &mut self,
        vector: &Vector,
        clip: Rect,
        x: f32,
        y: f32,
        style: &ComputedStyle,
        outer: Affine,
    ) -> Result<(), Error> {
        if clip.width <= 0.0 || clip.height <= 0.0 {
            return Ok(());
        }
        let (cx, cy) = (f64::from(x + clip.x), f64::from(y + clip.y));
        let (cw, ch) = (f64::from(clip.width), f64::from(clip.height));
        let user = match vector.view_box {
            Some(vb) => {
                let s = (cw / vb.width).min(ch / vb.height);
                Affine::translate(Vec2::new(-vb.x, -vb.y))
                    .then(Affine::scale(s))
                    .then(Affine::translate(Vec2::new(
                        cx + (cw - vb.width * s) / 2.0,
                        cy + (ch - vb.height * s) / 2.0,
                    )))
            }
            None => Affine::translate(Vec2::new(cx, cy)),
        }
        .then(outer);
        let area = rounded(x + clip.x, y + clip.y, clip.width, clip.height, [0.0; 4]);
        self.sb
            .push_layer(BlendMode::SrcOver, 1.0, outer, Some(&area))
            .map_err(encode)?;
        let base = SvgPaint {
            fill: style.fill.clone(),
            stroke: style.stroke.clone(),
            width: px(style.stroke_width, 1.0),
            cap: vector.paint.stroke_linecap.unwrap_or(LineCap::Butt),
            join: vector.paint.stroke_linejoin.unwrap_or(LineJoin::Miter),
        };
        let mut stack: Vec<(&Shape, SvgPaint)> = vector
            .children
            .iter()
            .rev()
            .map(|s| (s, base.clone()))
            .collect();
        while let Some((shape, inherited)) = stack.pop() {
            let paint = inherited.with(&shape.paint)?;
            if let ShapeKind::Group { children } = &shape.kind {
                stack.extend(children.iter().rev().map(|s| (s, paint.clone())));
                continue;
            }
            let (path, fillable) = shape_path(&shape.kind)?;
            if fillable
                && let Some(color) = ink(&paint.fill, &style.color)
                && color.a > 0.0
            {
                self.sb
                    .fill(FillRule::NonZero, user, &solid(color), &path)
                    .map_err(encode)?;
            }
            if let Some(color) = ink(&paint.stroke, &style.color)
                && color.a > 0.0
                && paint.width > 0.0
            {
                let mut stroke = StrokeStyle::new(paint.width);
                let cap = match paint.cap {
                    LineCap::Butt => Cap::Butt,
                    LineCap::Round => Cap::Round,
                    LineCap::Square => Cap::Square,
                };
                stroke.start_cap = cap;
                stroke.end_cap = cap;
                stroke.join = match paint.join {
                    LineJoin::Miter => Join::Miter { limit: 4.0 },
                    LineJoin::Round => Join::Round,
                    LineJoin::Bevel => Join::Bevel,
                };
                self.sb
                    .stroke(&stroke, user, &solid(color), &path)
                    .map_err(encode)?;
            }
        }
        self.sb.pop_layer().map_err(encode)
    }

    #[allow(clippy::too_many_arguments)]
    fn image(
        &mut self,
        node: usize,
        dest: Rect,
        clip: Rect,
        x: f32,
        y: f32,
        r: [f32; 4],
        outer: Affine,
    ) -> Result<(), Error> {
        if dest.width <= 0.0 || dest.height <= 0.0 || clip.width <= 0.0 || clip.height <= 0.0 {
            return Ok(());
        }
        let index = match self.reg.image_refs.get(&node) {
            Some(i) => *i,
            None => {
                let i = u32::try_from(self.reg.images.len())
                    .map_err(|_| Error::invalid("too many images"))?;
                self.reg.images.push(node);
                self.reg.image_refs.insert(node, i);
                i
            }
        };
        // The image's pixels map onto `dest`; the scene draws an image
        // pixel-for-unit, so the transform scales its intrinsic size.
        let (iw, ih) = self.intrinsic(node);
        let place = Affine::scale_non_uniform(
            f64::from(dest.width / iw.max(f32::EPSILON)),
            f64::from(dest.height / ih.max(f32::EPSILON)),
        )
        .then(Affine::translate(Vec2::new(
            f64::from(x + dest.x),
            f64::from(y + dest.y),
        )))
        .then(outer);
        let overflows = dest.x < clip.x - 0.01
            || dest.y < clip.y - 0.01
            || dest.x + dest.width > clip.x + clip.width + 0.01
            || dest.y + dest.height > clip.y + clip.height + 0.01;
        let round = r.iter().any(|v| *v > 0.0);
        if overflows || round {
            let path = rounded(x + clip.x, y + clip.y, clip.width, clip.height, r);
            self.sb
                .push_layer(BlendMode::SrcOver, 1.0, outer, Some(&path))
                .map_err(encode)?;
        }
        self.sb
            .draw_image(ImageRef::new(index), place, Sampling::Bilinear, 1.0)
            .map_err(encode)?;
        if overflows || round {
            self.sb.pop_layer().map_err(encode)?;
        }
        Ok(())
    }

    /// An image's size in pixels.
    fn intrinsic(&self, node: usize) -> (f32, f32) {
        self.sizes.get(&node).copied().unwrap_or((1.0, 1.0))
    }

    fn font(&mut self, face: &Face) -> Result<FontRef, Error> {
        let i = match self.reg.font_refs.get(&face.id) {
            Some(i) => *i,
            None => {
                let i = u32::try_from(self.reg.fonts.len())
                    .map_err(|_| Error::invalid("too many fonts"))?;
                self.reg.fonts.push(face.clone());
                self.reg.font_refs.insert(face.id, i);
                i
            }
        };
        // Each scene records which face each handle stands for; renderers
        // refuse a font that does not match it.
        if self.declared.insert(i) {
            let identity = FontIdentity::new(face.font.fingerprint(), face.font.index());
            self.sb
                .add_font(FontRef::new(i), identity)
                .map_err(encode)?;
        }
        Ok(FontRef::new(i))
    }

    fn text(&mut self, text: &Text, x: f32, y: f32, outer: Affine) -> Result<(), Error> {
        let (ox, oy) = (x + text.x, y + text.y);
        for b in &text.boxes {
            self.inline_box(b, ox, oy, &text.lines, outer)?;
        }
        // Only the lines on this page.
        let lines = text
            .layout
            .lines
            .get(text.lines.clone())
            .unwrap_or_default();
        for line in lines {
            for run in &line.runs {
                let span = match run.span {
                    Some(i) => text.spans.get(i),
                    None => Some(&text.base),
                };
                let Some(span) = span else { continue };
                // Relative offsets of the inline boxes around it.
                let place = Affine::translate(Vec2::new(
                    f64::from(ox + span.offset.0),
                    f64::from(oy + span.offset.1),
                ))
                .then(outer);
                let Some(stack) = &span.stack else { continue };
                let Some(face) = stack.faces.get(run.font) else {
                    continue;
                };
                let style = self.style(span.style).clone();
                let Some(color) = ink(&style.color, &Color::black()) else {
                    continue;
                };
                if run.glyphs.is_empty() {
                    continue;
                }
                let font = self.font(face)?;
                let glyphs: Vec<Glyph> = run
                    .glyphs
                    .iter()
                    .map(|g| Glyph {
                        id: g.id.0,
                        x: g.x,
                        y: g.y,
                    })
                    .collect();
                let coords = variation_coords(face);
                let variations = if coords.is_empty() {
                    GlyphOptions::default().variations
                } else {
                    self.sb.intern_variations(&coords).map_err(encode)?
                };
                let options = GlyphOptions {
                    synthetic_bold: if face.synthetic_bold { 0.02 } else { 0.0 },
                    synthetic_skew: if face.synthetic_italic { 0.2 } else { 0.0 },
                    variations,
                    ..GlyphOptions::default()
                };
                if color.a > 0.0 {
                    self.sb
                        .draw_glyphs(
                            font,
                            span.size,
                            place,
                            &solid(color),
                            &glyphs,
                            options,
                            None,
                        )
                        .map_err(encode)?;
                }
                // Decorations: the span's and its boxes', each in its own
                // box's colour.
                let decorations = if run.span.is_some() {
                    span.decorations.as_slice()
                } else {
                    &[]
                };
                if decorations.is_empty() {
                    continue;
                }
                let start = run.glyphs.first().map_or(0.0, |g| g.x);
                let end = run.glyphs.last().map_or(0.0, |g| g.x + g.advance);
                let baseline = run.baseline;
                for d in decorations {
                    // The decorating box's colour, style and thickness.
                    let owner = self.style(d.style).clone();
                    let Some(dcolor) = ink(&owner.text_decoration_color, &owner.color) else {
                        continue;
                    };
                    let metric = if d.underline {
                        run.underline
                    } else {
                        run.strikeout
                    };
                    let (offset, font_thickness) = match metric {
                        Some(m) => (m.offset, m.thickness.max(1.0)),
                        None if d.underline => (-0.1 * span.size, (span.size / 16.0).max(1.0)),
                        None => (0.3 * span.size, (span.size / 16.0).max(1.0)),
                    };
                    let thickness = match owner.text_decoration_thickness {
                        DecorationThickness::Auto | DecorationThickness::FromFont => font_thickness,
                        DecorationThickness::Length(Length::Percent(p)) => {
                            p / 100.0 * px(owner.font_size, 16.0)
                        }
                        DecorationThickness::Length(l) => px(l, 0.0),
                    };
                    if thickness <= 0.0 || dcolor.a <= 0.0 {
                        continue;
                    }
                    let line = DecorationLine {
                        x0: start,
                        x1: end,
                        top: baseline - offset,
                        thickness,
                        style: owner.text_decoration_style,
                    };
                    self.decoration(&line, dcolor, place)?;
                }
            }
        }
        Ok(())
    }

    /// One text decoration line in its style: a filled bar (two for
    /// `double`, the second a thickness below), dots, dashes or a wave.
    fn decoration(
        &mut self,
        line: &DecorationLine,
        color: EngineColor,
        place: Affine,
    ) -> Result<(), Error> {
        let DecorationLine {
            x0,
            x1,
            top,
            thickness: t,
            style,
        } = *line;
        let width = (x1 - x0).max(0.0);
        let mid = f64::from(top + t / 2.0);
        let bar = |top: f32| rounded(x0, top, width, t, [0.0; 4]);
        let along = |dash: Option<Dash>, round: bool| {
            let mut stroke = StrokeStyle::new(t);
            if round {
                stroke.start_cap = Cap::Round;
                stroke.end_cap = Cap::Round;
            }
            stroke.dash = dash;
            stroke
        };
        let straight = || {
            let mut p = PathBuilder::new();
            p.move_to(Point::new(f64::from(x0), mid));
            p.line_to(Point::new(f64::from(x1), mid));
            p.build()
        };
        match style {
            DecorationStyle::Solid => self
                .sb
                .fill(FillRule::NonZero, place, &solid(color), &bar(top))
                .map_err(encode),
            DecorationStyle::Double => {
                for top in [top, top + 2.0 * t] {
                    self.sb
                        .fill(FillRule::NonZero, place, &solid(color), &bar(top))
                        .map_err(encode)?;
                }
                Ok(())
            }
            DecorationStyle::Dotted => self
                .sb
                .stroke(
                    &along(Some(Dash::new(&[0.0, t * 2.0], 0.0)), true),
                    place,
                    &solid(color),
                    &straight(),
                )
                .map_err(encode),
            DecorationStyle::Dashed => self
                .sb
                .stroke(
                    &along(Some(Dash::new(&[t * 3.0, t * 3.0], 0.0)), false),
                    place,
                    &solid(color),
                    &straight(),
                )
                .map_err(encode),
            DecorationStyle::Wavy => {
                // Half-waves about 3 thicknesses long, a whole number of them
                // so the wave ends with the text, swinging 1.5 thicknesses
                // either side of the line.
                let span = f64::from(width);
                let count = (span / f64::from((3.0 * t).max(1.0))).ceil().max(1.0);
                let half = span / count;
                let amp = f64::from(1.5 * t);
                let mut p = PathBuilder::new();
                let mut x = f64::from(x0);
                p.move_to(Point::new(x, mid));
                let mut up = true;
                for _ in 0..count as usize {
                    let next = x + half;
                    let peak = if up { mid - amp * 2.0 } else { mid + amp * 2.0 };
                    p.quad_to(Point::new(x + half / 2.0, peak), Point::new(next, mid));
                    x = next;
                    up = !up;
                }
                self.sb
                    .stroke(&along(None, false), place, &solid(color), &p.build())
                    .map_err(encode)
            }
        }
    }

    /// An inline box's background and border on each line it touches,
    /// sliced as CSS's `box-decoration-break: slice`: the left border and
    /// corners only where the line holds its start edge, the right where
    /// it holds its end.
    fn inline_box(
        &mut self,
        b: &InlineBox,
        ox: f32,
        oy: f32,
        lines: &std::ops::Range<usize>,
        outer: Affine,
    ) -> Result<(), Error> {
        let style = self.style(b.style).clone();
        for piece in b.pieces.iter().filter(|p| lines.contains(&p.line)) {
            let top = piece.baseline - b.ascent - b.padding.top - b.border.top;
            let bottom = piece.baseline + b.descent + b.padding.bottom + b.border.bottom;
            let (x, y) = (ox + b.offset.0 + piece.x, oy + b.offset.1 + top);
            let (w, h) = (piece.width, bottom - top);
            let [tl, tr, br, bl] = radii(&style, w, h);
            let r = [
                if piece.left { tl } else { 0.0 },
                if piece.right { tr } else { 0.0 },
                if piece.right { br } else { 0.0 },
                if piece.left { bl } else { 0.0 },
            ];
            let area = rounded(x, y, w, h, r);
            if let Some(color) = ink(&style.background_color, &style.color)
                && color.a > 0.0
            {
                self.sb
                    .fill(FillRule::NonZero, outer, &solid(color), &area)
                    .map_err(encode)?;
            }
            self.background_image(&style, x, y, w, h, &area, outer)?;
            let sides = Sides {
                left: if piece.left { b.border.left } else { 0.0 },
                right: if piece.right { b.border.right } else { 0.0 },
                ..b.border
            };
            self.borders(&style, x, y, w, h, r, &sides, outer)?;
        }
        Ok(())
    }
}

/// A ring's bands as one path, filled non-zero: contours from the outside
/// in, every other one traced backwards. It also clips the sides' colours,
/// and clips are always non-zero (2D-Engine D-73), so one path serves both.
fn ring(contours: &[Path]) -> Path {
    let mut b = PathBuilder::new();
    for (i, path) in contours.iter().enumerate() {
        if i % 2 == 0 {
            append(path, &mut b);
        } else {
            reverse_into(path, &mut b);
        }
    }
    b.build()
}

/// Appends `path`'s contours to `b` as they are.
fn append(path: &Path, b: &mut PathBuilder) {
    for el in path.elements() {
        match el {
            PathEl::MoveTo(p) => {
                b.move_to(p);
            }
            PathEl::LineTo(p) => {
                b.line_to(p);
            }
            PathEl::QuadTo(c, p) => {
                b.quad_to(c, p);
            }
            PathEl::CurveTo(c1, c2, p) => {
                b.curve_to(c1, c2, p);
            }
            PathEl::ClosePath => {
                b.close();
            }
        }
    }
}

/// Appends `path`'s contours to `b`, each traced backwards.
fn reverse_into(path: &Path, b: &mut PathBuilder) {
    // Segments of the current contour: (start, element).
    let mut contour: Vec<(Point, PathEl)> = Vec::new();
    let mut start = Point::new(0.0, 0.0);
    let mut current = start;
    let flush = |contour: &mut Vec<(Point, PathEl)>, b: &mut PathBuilder, current: Point| {
        if contour.is_empty() {
            return;
        }
        b.move_to(current);
        for (from, el) in contour.drain(..).rev() {
            match el {
                PathEl::LineTo(_) => {
                    b.line_to(from);
                }
                PathEl::QuadTo(c, _) => {
                    b.quad_to(c, from);
                }
                PathEl::CurveTo(c1, c2, _) => {
                    b.curve_to(c2, c1, from);
                }
                PathEl::MoveTo(_) | PathEl::ClosePath => {}
            }
        }
        b.close();
    };
    for el in path.elements() {
        match el {
            PathEl::MoveTo(p) => {
                flush(&mut contour, b, current);
                start = p;
                current = p;
            }
            PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => {
                contour.push((current, el));
                current = p;
            }
            PathEl::ClosePath => {
                if current != start {
                    contour.push((current, PathEl::LineTo(start)));
                }
                current = start;
                flush(&mut contour, b, current);
            }
        }
    }
    flush(&mut contour, b, current);
}

fn add(a: &Sides, b: &Sides) -> Sides {
    Sides {
        top: a.top + b.top,
        right: a.right + b.right,
        bottom: a.bottom + b.bottom,
        left: a.left + b.left,
    }
}

/// A face's variation coordinates in `fvar` order, in user units.
fn variation_coords(face: &Face) -> Vec<f32> {
    let axes = face.font.info().axes;
    if axes.is_empty() {
        return Vec::new();
    }
    let settings = face.variations.settings();
    axes.iter()
        .map(|axis| {
            settings
                .iter()
                .find(|(tag, _)| *tag == axis.tag)
                .map_or(axis.default, |(_, v)| v.clamp(axis.min, axis.max))
        })
        .collect()
}

/// Linear sRGB to Oklab (Björn Ottosson's matrices).
fn to_oklab([r, g, b]: [f32; 3]) -> [f32; 3] {
    let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn from_oklab([l, a, b]: [f32; 3]) -> [f32; 3] {
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l, m, s) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

/// The colour `t` of the way from `a` to `b`, blended in premultiplied
/// Oklab as CSS Color 4 §12 blends.
fn oklab_mix(a: EngineColor, b: EngineColor, t: f32) -> EngineColor {
    let [ar, ag, ab, aa] = a.to_straight();
    let [br, bg, bb, ba] = b.to_straight();
    let la = to_oklab([ar, ag, ab]);
    let lb = to_oklab([br, bg, bb]);
    let alpha = aa + (ba - aa) * t;
    if alpha <= 0.0 {
        return EngineColor::TRANSPARENT;
    }
    let mix = |x: f32, y: f32| (x * aa + (y * ba - x * aa) * t) / alpha;
    let lab = [mix(la[0], lb[0]), mix(la[1], lb[1]), mix(la[2], lb[2])];
    let [r, g, b] = from_oklab(lab);
    EngineColor::from_rgba_f32(r.max(0.0), g.max(0.0), b.max(0.0), alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklab_round_trips_and_mixes() {
        let c = [0.2, 0.5, 0.9];
        let back = from_oklab(to_oklab(c));
        for (x, y) in c.iter().zip(back) {
            assert!((x - y).abs() < 1e-4, "{c:?} → {back:?}");
        }
        let red = EngineColor::from_rgba_f32(1.0, 0.0, 0.0, 1.0);
        let clear = EngineColor::TRANSPARENT;
        // Towards transparent, the hue stays: premultiplied blending.
        let half = oklab_mix(red, clear, 0.5).to_straight();
        assert!((half[3] - 0.5).abs() < 1e-5);
        assert!(half[0] > 0.99 && half[1] < 0.01, "{half:?}");
    }

    #[test]
    fn radii_scale_down_together() {
        let mut style = ComputedStyle::initial();
        style.border_top_left_radius = Radius::Full;
        style.border_top_right_radius = Radius::Full;
        style.border_bottom_left_radius = Radius::Length(Length::Px(100.0));
        let r = radii(&style, 40.0, 20.0);
        assert!(r.iter().all(|v| v.is_finite()));
        assert!(
            r[0] + r[3] <= 20.0 + 1e-4 && r[0] + r[1] <= 40.0 + 1e-4,
            "{r:?}"
        );
    }
}
