//! Painting: a laid-out page into a 2D-Engine scene.
//!
//! Boxes paint in CSS's order, simplified (CSS 2 Appendix E): a box's
//! background and borders, then its in-flow children, then its text, then
//! its positioned children in document order. `z-index` is not read.

use std::collections::HashMap;

use otf_2d_engine_color::{BlendMode, Color as EngineColor};
use otf_2d_engine_draw::Ink;
use otf_2d_engine_geom::{
    Affine, Path, PathBuilder, PathEl, Point, Rect as GeomRect, RectRadii, Vec2,
};
use otf_2d_engine_scene::{
    Cap, ColorStop, Dash, EncodeError, Extend, FillRule, FontRef, Glyph, GlyphOptions, ImageRef,
    Paint, PaintColor, Sampling, Scene, SceneBuilder, StrokeStyle,
};
use otf_fonts::FaceId;
use otf_typeset_layout::{Content, Face, Fragment, InlineBox, Page, Rect, Sides, Text};
use otf_typeset_style::{
    BackgroundImage, BlendMode as CssBlend, BorderStyle, Color, ComputedStyle, GradientDirection,
    Interpolation, Length, LinearGradient, Overflow, Radius,
};
use otf_typeset_tree::Error;

/// A page painted: its scene and the fonts and images it draws, in the order
/// of their scene handles.
pub struct Painted {
    /// The scene, in CSS px.
    pub scene: Scene,
    /// The faces glyph runs use: `FontRef::new(i)` is `fonts[i]`.
    pub fonts: Vec<Face>,
    /// The images drawn: `ImageRef::new(i)` is the `img` element
    /// `images[i]` in document order.
    pub images: Vec<usize>,
}

fn encode(e: EncodeError) -> Error {
    Error::invalid(format!("painting: {e}"))
}

struct Painter<'p, 's> {
    page: &'p Page,
    sizes: &'p HashMap<usize, (f32, f32)>,
    sb: SceneBuilder<'s>,
    fonts: Vec<Face>,
    font_refs: HashMap<FaceId, u32>,
    images: Vec<usize>,
    image_refs: HashMap<usize, u32>,
}

/// Paints `page` into a new scene. `sizes` gives each `img` element's pixel
/// size by its index in document order.
pub(crate) fn paint(page: &Page, sizes: &HashMap<usize, (f32, f32)>) -> Result<Painted, Error> {
    let mut scene = Scene::new();
    let (fonts, images) = {
        let mut painter = Painter {
            page,
            sizes,
            sb: SceneBuilder::new(&mut scene),
            fonts: Vec::new(),
            font_refs: HashMap::new(),
            images: Vec::new(),
            image_refs: HashMap::new(),
        };
        painter.fragment(&page.root, Affine::IDENTITY, 0.0, 0.0)?;
        let Painter {
            sb, fonts, images, ..
        } = painter;
        sb.finish().map_err(encode)?;
        (fonts, images)
    };
    Ok(Painted {
        scene,
        fonts,
        images,
    })
}

/// The corner radii of a box `w` × `h`, scaled down together where they
/// overlap (CSS Backgrounds 3 §5.5).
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
        self.page
            .styles
            .get(index)
            .unwrap_or_else(|| INITIAL.get_or_init(ComputedStyle::initial))
    }

    /// Paints a fragment whose parent's border box is at (`px`, `py`) in
    /// the space `outer` maps to the page.
    fn fragment(
        &mut self,
        frag: &Fragment,
        outer: Affine,
        px0: f32,
        py0: f32,
    ) -> Result<(), Error> {
        let style = self.style(frag.style).clone();
        let (x, y) = (px0 + frag.rect.x, py0 + frag.rect.y);
        let (w, h) = (frag.rect.width, frag.rect.height);
        if style.opacity <= 0.0 {
            return Ok(());
        }
        if style.mix_blend_mode != CssBlend::Normal {
            return Err(Error::unsupported(
                "mix-blend-mode other than normal (2D-Engine 0.2 composites source-over only)",
            ));
        }
        // Transforms, about the box's centre (`origin-center`).
        let tx = px(style.translate.x, w);
        let ty = px(style.translate.y, h);
        let transformed = tx != 0.0
            || ty != 0.0
            || style.rotate != 0.0
            || style.scale.x != 1.0
            || style.scale.y != 1.0;
        let inner = if transformed {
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
        let r = radii(&style, w, h);
        self.background(&style, x, y, w, h, r, frag, inner)?;
        self.borders(&style, x, y, w, h, r, &frag.border, inner)?;

        let clipped = style.overflow != Overflow::Visible;
        if clipped {
            let b = &frag.border;
            let clip = rounded(
                x + b.left,
                y + b.top,
                (w - b.left - b.right).max(0.0),
                (h - b.top - b.bottom).max(0.0),
                inset_radii(r, b),
            );
            self.sb
                .push_layer(BlendMode::SrcOver, 1.0, inner, Some(&clip))
                .map_err(encode)?;
        }
        if let Content::Image { node, dest, clip } = &frag.content {
            self.image(
                *node,
                *dest,
                *clip,
                x,
                y,
                inset_radii(r, &add(&frag.border, &frag.padding)),
                inner,
            )?;
        }
        for child in frag.children.iter().filter(|c| !c.positioned) {
            self.fragment(child, inner, x, y)?;
        }
        if let Content::Text(text) = &frag.content {
            self.text(text, x, y, inner)?;
        }
        for child in frag.children.iter().filter(|c| c.positioned) {
            self.fragment(child, inner, x, y)?;
        }
        if clipped {
            self.sb.pop_layer().map_err(encode)?;
        }
        if layered {
            self.sb.pop_layer().map_err(encode)?;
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
        if let BackgroundImage::Linear(gradient) = &style.background_image {
            // Positioned on the padding box, painted over the border box.
            let b = &frag.border;
            let paint = self.gradient(
                gradient,
                &style.color,
                x + b.left,
                y + b.top,
                (w - b.left - b.right).max(0.0),
                (h - b.top - b.bottom).max(0.0),
            )?;
            if let Some(paint) = paint {
                self.sb
                    .fill(FillRule::NonZero, outer, &paint, &area)
                    .map_err(encode)?;
            }
        }
        Ok(())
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

        // Stop positions (CSS Images 3 §3.5.3).
        let n = g.stops.len();
        if n == 0 {
            return Ok(None);
        }
        let mut pos: Vec<Option<f32>> = g
            .stops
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
        let colors: Vec<EngineColor> = g
            .stops
            .iter()
            .map(|s| ink(&s.color, current).unwrap_or(EngineColor::TRANSPARENT))
            .collect();
        let mut stops = Vec::new();
        for k in 0..n {
            let (Some(Some(p)), Some(color)) = (pos.get(k), colors.get(k)) else {
                continue;
            };
            stops.push(ColorStop::new(p.clamp(0.0, 1.0), *color));
            // Oklab is not a space the engine blends in: steps along the
            // way, blended here, make the gradient follow it.
            if g.interpolation == Interpolation::Oklab
                && let (Some(Some(q)), Some(next)) = (pos.get(k + 1), colors.get(k + 1))
                && q > p
            {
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
        // the padding box, the inner edge wound the other way.
        let inner_r = inset_radii(r, b);
        let ring = ring(
            &rounded(x, y, w, h, r),
            &rounded(
                x + b.left,
                y + b.top,
                (w - b.left - b.right).max(0.0),
                (h - b.top - b.bottom).max(0.0),
                inner_r,
            ),
        );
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
        let index = match self.image_refs.get(&node) {
            Some(i) => *i,
            None => {
                let i = u32::try_from(self.images.len())
                    .map_err(|_| Error::invalid("too many images"))?;
                self.images.push(node);
                self.image_refs.insert(node, i);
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
        if let Some(i) = self.font_refs.get(&face.id) {
            return Ok(FontRef::new(*i));
        }
        let i = u32::try_from(self.fonts.len()).map_err(|_| Error::invalid("too many fonts"))?;
        self.fonts.push(face.clone());
        self.font_refs.insert(face.id, i);
        Ok(FontRef::new(i))
    }

    fn text(&mut self, text: &Text, x: f32, y: f32, outer: Affine) -> Result<(), Error> {
        let (ox, oy) = (x + text.x, y + text.y);
        for b in &text.boxes {
            self.inline_box(text, b, ox, oy, outer)?;
        }
        let place = Affine::translate(Vec2::new(f64::from(ox), f64::from(oy))).then(outer);
        for line in &text.layout.lines {
            for run in &line.runs {
                let span = match run.span {
                    Some(i) => text.spans.get(i),
                    None => Some(&text.base),
                };
                let Some(span) = span else { continue };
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
                let baseline = run.glyphs.first().map_or(line.baseline, |_| line.baseline);
                for d in decorations {
                    let owner = self.style(d.style);
                    let Some(dcolor) = ink(&owner.color, &Color::black()) else {
                        continue;
                    };
                    let metric = if d.underline {
                        run.underline
                    } else {
                        run.strikeout
                    };
                    let (offset, thickness) = match metric {
                        Some(m) => (m.offset, m.thickness.max(1.0)),
                        None if d.underline => (-0.1 * span.size, (span.size / 16.0).max(1.0)),
                        None => (0.3 * span.size, (span.size / 16.0).max(1.0)),
                    };
                    let top = baseline - offset;
                    let rect = rounded(start, top, (end - start).max(0.0), thickness, [0.0; 4]);
                    self.sb
                        .fill(FillRule::NonZero, place, &solid(dcolor), &rect)
                        .map_err(encode)?;
                }
            }
        }
        Ok(())
    }

    /// An inline box's background and border on each line it touches.
    fn inline_box(
        &mut self,
        text: &Text,
        b: &InlineBox,
        ox: f32,
        oy: f32,
        outer: Affine,
    ) -> Result<(), Error> {
        let style = self.style(b.style).clone();
        let n = text.layout.lines.len();
        for (li, line) in text.layout.lines.iter().enumerate() {
            let mut lo = f32::INFINITY;
            let mut hi = f32::NEG_INFINITY;
            for run in &line.runs {
                if let Some(s) = run.span
                    && b.spans.contains(&s)
                {
                    for g in &run.glyphs {
                        lo = lo.min(g.x);
                        hi = hi.max(g.x + g.advance);
                    }
                }
            }
            for atom in &line.atoms {
                if b.spans.contains(&atom.span) {
                    lo = lo.min(atom.x);
                    hi = hi.max(atom.x + atom.width);
                }
            }
            if lo > hi {
                continue;
            }
            let _ = (li, n);
            let top = line.baseline - b.ascent - b.padding.top - b.border.top;
            let bottom = line.baseline + b.descent + b.padding.bottom + b.border.bottom;
            let (x, y, w, h) = (ox + lo, oy + top, hi - lo, bottom - top);
            let r = radii(&style, w, h);
            let area = rounded(x, y, w, h, r);
            if let Some(color) = ink(&style.background_color, &style.color)
                && color.a > 0.0
            {
                self.sb
                    .fill(FillRule::NonZero, outer, &solid(color), &area)
                    .map_err(encode)?;
            }
            if let BackgroundImage::Linear(g) = &style.background_image
                && let Some(paint) = self.gradient(g, &style.color, x, y, w, h)?
            {
                self.sb
                    .fill(FillRule::NonZero, outer, &paint, &area)
                    .map_err(encode)?;
            }
            self.borders(&style, x, y, w, h, r, &b.border, outer)?;
        }
        Ok(())
    }
}

/// The area between `outer` and `inner` (one closed contour each) as one
/// path filled non-zero: `inner` reversed. (Even-odd would say the same,
/// but 2D-Engine 0.2's CPU renderer fills even-odd rings solid across
/// whole tiles.)
fn ring(outer: &Path, inner: &Path) -> Path {
    let mut b = PathBuilder::new();
    for el in outer.elements() {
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
    reverse_into(inner, &mut b);
    b.build()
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
