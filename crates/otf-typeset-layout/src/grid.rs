//! Grid layout, the simple kind (docs/PLAN.md §5): explicit tracks of
//! lengths, `fr`, `auto`, `min-content`, `max-content` and `minmax()`;
//! implicit `auto` tracks; gaps; column and row spans; items placed in
//! order (row flow, sparse). No named lines or areas, no explicit
//! placement and no subgrid.
//!
//! Track sizing follows CSS Grid 1 §11–12 in outline: fixed sizes, then
//! intrinsic contributions (single-track items, then spanning ones), then
//! growing tracks to their limits, then `fr`, then stretching `auto`
//! tracks into what is left.

use otf_typeset_style::{
    Breadth, ComputedStyle, Direction, GridSpan, ItemAlign, Length, Size, Track, Tracks,
};
use otf_typeset_tree::Error;

use crate::block::{Ctx, Sizing, len, place};
use crate::boxtree::BoxNode;
use crate::flex::{FlexOut, align_self, margin};
use crate::fragment::{Content, Fragment, Rect};

/// An item's place: its first column and row, and how many it spans.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    col: usize,
    row: usize,
    cols: usize,
    rows: usize,
}

/// What an item asks of the tracks it spans, in one axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Contribution {
    pub start: usize,
    pub span: usize,
    /// Its min-content size, margins included.
    pub min: f32,
    /// Its max-content size, margins included.
    pub max: f32,
}

impl<'a, 'b> Ctx<'a, 'b> {
    /// Lays out a grid container's items in a content box `width` wide and,
    /// when known, `height` tall.
    pub(crate) fn grid(
        &mut self,
        b: &'b BoxNode,
        nodes: &'b [BoxNode],
        width: f32,
        height: Option<f32>,
    ) -> Result<FlexOut, Error> {
        let style = self.style(b.style);
        let col_gap = len(style.column_gap, width);
        let row_gap = len(style.row_gap, height.unwrap_or(0.0));
        let rtl = style.direction == Direction::Rtl;

        let mut children = Vec::new();
        let mut items: Vec<&'b BoxNode> = Vec::new();
        for node in nodes {
            if node.out_of_flow {
                let id = self.defer(node);
                let mut placeholder = Fragment::new(node.style, None, Rect::default());
                placeholder.content = Content::Placeholder(id);
                children.push(placeholder);
            } else {
                items.push(node);
            }
        }
        let (areas, cols, rows) = self.place_items(style, &items);

        // Columns, from each item's min- and max-content width.
        let mut contributions = Vec::new();
        for (node, area) in items.iter().zip(&areas) {
            let (min, max) = self.intrinsic(node)?;
            let m = self.inline_margins(node, width);
            contributions.push(Contribution {
                start: area.col,
                span: area.cols,
                min: min + m,
                max: max + m,
            });
        }
        let col_sizes = size_tracks(&cols, &contributions, Some(width), col_gap);
        let col_x = offsets(&col_sizes, col_gap);

        // Rows, from each item's height at its columns' width.
        let mut contributions = Vec::new();
        for (node, area) in items.iter().zip(&areas) {
            let area_w = span_size(&col_sizes, area.col, area.cols, col_gap);
            let laid = self.layout(node, area_w, None, item_sizing(None))?;
            let h = laid.frag.rect.height + laid.margin.top + laid.margin.bottom;
            contributions.push(Contribution {
                start: area.row,
                span: area.rows,
                min: h,
                max: h,
            });
        }
        let row_sizes = size_tracks(&rows, &contributions, height, row_gap);
        let row_y = offsets(&row_sizes, row_gap);

        // Each item in its area.
        let mut baseline = None;
        for (node, area) in items.iter().zip(&areas) {
            let item_style = self.style(node.style);
            let area_x = col_x.get(area.col).copied().unwrap_or(0.0);
            let area_y = row_y.get(area.row).copied().unwrap_or(0.0);
            let area_w = span_size(&col_sizes, area.col, area.cols, col_gap);
            let area_h = span_size(&row_sizes, area.row, area.rows, row_gap);
            let (mt, mb) = (
                margin(item_style.margin_top, width).unwrap_or(0.0),
                margin(item_style.margin_bottom, width).unwrap_or(0.0),
            );
            let align = align_self(item_style, style);
            let stretch = matches!(align, ItemAlign::Stretch | ItemAlign::Normal)
                && item_style.height == Size::Auto
                && !matches!(node.kind, crate::boxtree::BoxKind::Image { .. });
            let target = stretch.then(|| (area_h - mt - mb).max(0.0));
            let mut laid = self.layout(node, area_w, Some(area_h), item_sizing(target))?;
            self.adopt(std::mem::take(&mut laid.pending));
            let (w, h) = (laid.frag.rect.width, laid.frag.rect.height);
            let outer_h = h + mt + mb;
            let dy = match align {
                ItemAlign::End => area_h - outer_h,
                ItemAlign::Center => (area_h - outer_h) / 2.0,
                _ => 0.0,
            };
            let ml = laid.margin.left;
            let mut x = area_x + ml;
            if rtl {
                // Columns run right to left: mirror the area, and start the
                // item at its right edge.
                let right = width - area_x;
                x = right - laid.margin.right - w;
                if laid.margin.left + w + laid.margin.right > area_w {
                    x = right - area_w + ml;
                }
            }
            let y = area_y + mt + dy;
            if baseline.is_none() {
                baseline = laid.first_baseline.map(|b| b + y);
            }
            let mut frag = laid.frag;
            place(&mut frag, x, y, item_style, width, height);
            children.push(frag);
        }
        let content_h =
            row_y.last().copied().unwrap_or(0.0) + row_sizes.last().copied().unwrap_or(0.0);
        Ok(FlexOut {
            children,
            height: content_h,
            baseline,
        })
    }

    /// Min- and max-content widths of a grid container's content.
    pub(crate) fn grid_intrinsic(
        &mut self,
        b: &'b BoxNode,
        nodes: &'b [BoxNode],
    ) -> Result<(f32, f32), Error> {
        let style = self.style(b.style);
        let gap = len(style.column_gap, 0.0);
        let items: Vec<&'b BoxNode> = nodes.iter().filter(|n| !n.out_of_flow).collect();
        let (areas, cols, _) = self.place_items(style, &items);
        let mut contributions = Vec::new();
        for (node, area) in items.iter().zip(&areas) {
            let (min, max) = self.intrinsic(node)?;
            let m = self.inline_margins(node, 0.0);
            contributions.push(Contribution {
                start: area.col,
                span: area.cols,
                min: min + m,
                max: max + m,
            });
        }
        let min_only: Vec<Contribution> = contributions
            .iter()
            .map(|c| Contribution { max: c.min, ..*c })
            .collect();
        let total = |sizes: Vec<f32>| {
            sizes.iter().sum::<f32>() + gap * sizes.len().saturating_sub(1) as f32
        };
        Ok((
            total(size_tracks(&cols, &min_only, None, gap)),
            total(size_tracks(&cols, &contributions, None, gap)),
        ))
    }

    fn inline_margins(&self, node: &BoxNode, width: f32) -> f32 {
        let s = self.style(node.style);
        margin(s.margin_left, width).unwrap_or(0.0) + margin(s.margin_right, width).unwrap_or(0.0)
    }

    /// Places items in order (`grid-auto-flow: row`, sparse) and gives the
    /// column and row tracks, explicit then implicit `auto` ones.
    fn place_items(
        &self,
        style: &ComputedStyle,
        items: &[&BoxNode],
    ) -> (Vec<Area>, Vec<Track>, Vec<Track>) {
        let explicit = |tracks: &Tracks| match tracks {
            Tracks::List(list) => list.clone(),
            Tracks::None => Vec::new(),
        };
        let mut cols = explicit(&style.grid_template_columns);
        let mut rows = explicit(&style.grid_template_rows);
        let spans: Vec<(usize, usize)> = items
            .iter()
            .map(|node| {
                let s = self.style(node.style);
                (
                    span(s.grid_column, cols.len()),
                    span(s.grid_row, rows.len()),
                )
            })
            .collect();
        // A span wider than the explicit columns adds implicit ones.
        let ncols = spans
            .iter()
            .map(|(c, _)| *c)
            .max()
            .unwrap_or(1)
            .max(cols.len())
            .max(1);
        let mut taken: Vec<Vec<bool>> = Vec::new();
        let free = |taken: &Vec<Vec<bool>>, area: &Area| {
            (area.row..area.row + area.rows).all(|r| {
                (area.col..area.col + area.cols).all(|c| {
                    !taken
                        .get(r)
                        .and_then(|row| row.get(c))
                        .copied()
                        .unwrap_or(false)
                })
            })
        };
        let (mut row, mut col) = (0usize, 0usize);
        let mut areas = Vec::with_capacity(items.len());
        for &(cs, rs) in &spans {
            loop {
                if col + cs > ncols {
                    row += 1;
                    col = 0;
                    continue;
                }
                let area = Area {
                    col,
                    row,
                    cols: cs,
                    rows: rs,
                };
                if free(&taken, &area) {
                    if taken.len() < row + rs {
                        taken.resize(row + rs, vec![false; ncols]);
                    }
                    for r in row..row + rs {
                        for c in col..col + cs {
                            if let Some(cell) = taken.get_mut(r).and_then(|t| t.get_mut(c)) {
                                *cell = true;
                            }
                        }
                    }
                    areas.push(area);
                    col += cs;
                    break;
                }
                col += 1;
            }
        }
        let auto = Track {
            min: Breadth::Auto,
            max: Breadth::Auto,
        };
        cols.resize(ncols, auto);
        let nrows = taken.len().max(rows.len());
        rows.resize(nrows, auto);
        (areas, cols, rows)
    }
}

/// How a grid item is laid out in its area: as a block that fills the
/// area's width, in a formatting context of its own, stretched to `height`
/// when given.
fn item_sizing(height: Option<f32>) -> Sizing {
    Sizing {
        height,
        bfc: true,
        ..Sizing::default()
    }
}

/// How many tracks a `grid-column` or `grid-row` spans; `Full` spans the
/// explicit ones.
fn span(span: GridSpan, explicit: usize) -> usize {
    match span {
        GridSpan::Auto => 1,
        GridSpan::Span(n) => usize::try_from(n).unwrap_or(1).max(1),
        GridSpan::Full => explicit.max(1),
    }
}

/// Where each track starts.
fn offsets(sizes: &[f32], gap: f32) -> Vec<f32> {
    let mut at = 0.0;
    sizes
        .iter()
        .map(|s| {
            let start = at;
            at += s + gap;
            start
        })
        .collect()
}

/// The size of `count` tracks from `start`, with the gaps between them.
fn span_size(sizes: &[f32], start: usize, count: usize, gap: f32) -> f32 {
    let tracks = sizes.iter().skip(start).take(count);
    let n = tracks.clone().count();
    tracks.sum::<f32>() + gap * n.saturating_sub(1) as f32
}

/// One track while sizing.
#[derive(Clone, Copy, Debug)]
struct Sizer {
    base: f32,
    /// The growth limit; infinite until an intrinsic one is known.
    limit: f32,
    /// The `fr` factor of a flexible track.
    fr: Option<f32>,
    /// The minimum and maximum come from the content.
    min_content: Option<Breadth>,
    max_content: Option<Breadth>,
}

/// Sizes tracks in a space `space` long (`None`: indefinite, as when
/// measuring), separated by `gap`, for items' contributions.
pub(crate) fn size_tracks(
    tracks: &[Track],
    items: &[Contribution],
    space: Option<f32>,
    gap: f32,
) -> Vec<f32> {
    let fixed = |b: Breadth| match b {
        Breadth::Length(Length::Px(px)) => Some(px),
        Breadth::Length(Length::Percent(p)) => space.map(|s| s * p / 100.0),
        _ => None,
    };
    let mut t: Vec<Sizer> = tracks
        .iter()
        .map(|track| {
            let base = fixed(track.min);
            let limit = fixed(track.max);
            let fr = match track.max {
                Breadth::Fr(f) => Some(f),
                _ => None,
            };
            // An `fr` minimum is not allowed; `auto` stands in, as does a
            // percentage in an indefinite space.
            let min_content = base.is_none().then_some(match track.min {
                Breadth::MinContent | Breadth::MaxContent => track.min,
                _ => Breadth::Auto,
            });
            let max_content = (limit.is_none() && fr.is_none()).then_some(match track.max {
                Breadth::MinContent | Breadth::MaxContent => track.max,
                _ => Breadth::Auto,
            });
            let base = base.unwrap_or(0.0);
            Sizer {
                base,
                limit: limit.map_or(f32::INFINITY, |l| l.max(base)),
                fr,
                min_content,
                max_content,
            }
        })
        .collect();
    let n = t.len();
    let gaps = gap * n.saturating_sub(1) as f32;

    // Intrinsic sizes: items in one track, then spanning items, fewest
    // tracks first.
    let mut spanning: Vec<&Contribution> = items.iter().filter(|c| c.start < n).collect();
    spanning.sort_by_key(|c| c.span);
    for c in spanning {
        let end = (c.start + c.span).min(n);
        let range = c.start..end;
        let inner_gaps = gap * (end - c.start).saturating_sub(1) as f32;
        let min_of = |b: Option<Breadth>| match b {
            Some(Breadth::MaxContent) => c.max,
            _ => c.min,
        };
        if c.span == 1 {
            let Some(s) = t.get_mut(c.start) else {
                continue;
            };
            if s.min_content.is_some() {
                s.base = s.base.max(min_of(s.min_content));
            }
            if let Some(max) = s.max_content {
                let want = match max {
                    Breadth::MinContent => c.min,
                    _ => c.max,
                };
                s.limit = if s.limit.is_finite() {
                    s.limit.max(want)
                } else {
                    want
                };
            }
            continue;
        }
        // Spanning: grow the bases, then the limits, of the content-sized
        // tracks it crosses, equally.
        let spans_fr = t
            .get(range.clone())
            .is_some_and(|s| s.iter().any(|s| s.fr.is_some()));
        let have: f32 = t
            .get(range.clone())
            .map_or(0.0, |s| s.iter().map(|s| s.base).sum());
        let extra = c.min - have - inner_gaps;
        let grow: Vec<usize> = range
            .clone()
            .filter(|&i| {
                t.get(i)
                    .is_some_and(|s| s.min_content.is_some() && (s.fr.is_none() || spans_fr))
            })
            .collect();
        if extra > 0.0 && !grow.is_empty() {
            let share = extra / grow.len() as f32;
            for i in &grow {
                if let Some(s) = t.get_mut(*i) {
                    s.base += share;
                    // A limit is never under its base (§11.5.3).
                    if s.limit.is_finite() && s.limit < s.base {
                        s.limit = s.base;
                    }
                }
            }
        }
        if !spans_fr {
            let have: f32 = t.get(range.clone()).map_or(0.0, |s| {
                s.iter()
                    .map(|s| if s.limit.is_finite() { s.limit } else { s.base })
                    .sum()
            });
            let extra = c.max - have - inner_gaps;
            let grow: Vec<usize> = range
                .filter(|&i| t.get(i).is_some_and(|s| s.max_content.is_some()))
                .collect();
            if extra > 0.0 && !grow.is_empty() {
                let share = extra / grow.len() as f32;
                for i in &grow {
                    if let Some(s) = t.get_mut(*i) {
                        let from = if s.limit.is_finite() { s.limit } else { s.base };
                        s.limit = from + share;
                    }
                }
            }
        }
    }
    for s in &mut t {
        if s.fr.is_some() || !s.limit.is_finite() {
            s.limit = s.base;
        }
        s.limit = s.limit.max(s.base);
    }

    // Grow to the limits: into the free space, or all the way when it is
    // indefinite.
    match space {
        None => {
            for s in &mut t {
                s.base = s.limit;
            }
        }
        Some(space) => {
            let mut free = space - gaps - t.iter().map(|s| s.base).sum::<f32>();
            while free > 0.001 {
                let growing: Vec<usize> = (0..n)
                    .filter(|&i| t.get(i).is_some_and(|s| s.fr.is_none() && s.base < s.limit))
                    .collect();
                if growing.is_empty() {
                    break;
                }
                let share = free / growing.len() as f32;
                for i in growing {
                    if let Some(s) = t.get_mut(i) {
                        let add = share.min(s.limit - s.base);
                        s.base += add;
                        free -= add;
                    }
                }
            }
        }
    }

    // `fr` tracks share what is left, none below its base (§12.7).
    if t.iter().any(|s| s.fr.is_some()) {
        let unit = match space {
            Some(space) => {
                let mut inflexible: Vec<bool> = t.iter().map(|s| s.fr.is_none()).collect();
                loop {
                    let used: f32 = t
                        .iter()
                        .zip(&inflexible)
                        .filter(|(_, fixed)| **fixed)
                        .map(|(s, _)| s.base)
                        .sum();
                    let factors: f32 = t
                        .iter()
                        .zip(&inflexible)
                        .filter(|(_, fixed)| !**fixed)
                        .filter_map(|(s, _)| s.fr)
                        .sum();
                    let unit = (space - gaps - used).max(0.0) / factors.max(1.0);
                    let mut changed = false;
                    for (s, fixed) in t.iter().zip(inflexible.iter_mut()) {
                        if !*fixed && s.fr.is_some_and(|f| f * unit < s.base) {
                            *fixed = true;
                            changed = true;
                        }
                    }
                    if !changed {
                        break unit;
                    }
                }
            }
            // Indefinite: the largest base per `fr`, so each track fits.
            None => t
                .iter()
                .filter_map(|s| s.fr.filter(|f| *f > 0.0).map(|f| s.base / f.max(1.0)))
                .fold(0.0, f32::max),
        };
        for s in &mut t {
            if let Some(f) = s.fr {
                s.base = s.base.max(f * unit);
            }
        }
    } else if let Some(space) = space {
        // Stretch `auto` tracks into what is left.
        let free = space - gaps - t.iter().map(|s| s.base).sum::<f32>();
        let autos: Vec<usize> = (0..n)
            .filter(|&i| tracks.get(i).is_some_and(|tr| tr.max == Breadth::Auto))
            .collect();
        if free > 0.0 && !autos.is_empty() {
            let share = free / autos.len() as f32;
            for i in autos {
                if let Some(s) = t.get_mut(i) {
                    s.base += share;
                }
            }
        }
    }
    t.iter().map(|s| s.base).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(min: Breadth, max: Breadth) -> Track {
        Track { min, max }
    }
    const AUTO: Breadth = Breadth::Auto;
    fn px(v: f32) -> Breadth {
        Breadth::Length(Length::Px(v))
    }
    fn item(start: usize, span: usize, min: f32, max: f32) -> Contribution {
        Contribution {
            start,
            span,
            min,
            max,
        }
    }

    #[test]
    fn fixed_fr_and_auto_tracks_share_the_space() {
        // grid-cols-3: repeat(3, minmax(0, 1fr)).
        let fr = track(px(0.0), Breadth::Fr(1.0));
        assert_eq!(
            size_tracks(&[fr, fr, fr], &[], Some(320.0), 10.0),
            [100.0; 3]
        );
        // 200px 1fr auto, in 600 with no gaps: auto takes its max-content
        // before fr shares the rest.
        let tracks = [
            track(px(200.0), px(200.0)),
            track(AUTO, Breadth::Fr(1.0)),
            track(AUTO, AUTO),
        ];
        let items = [item(2, 1, 30.0, 80.0)];
        assert_eq!(
            size_tracks(&tracks, &items, Some(600.0), 0.0),
            [200.0, 320.0, 80.0]
        );
        // Without fr, auto tracks grow to their max-content, then share
        // what is left equally.
        let tracks = [track(AUTO, AUTO), track(AUTO, AUTO)];
        let items = [item(0, 1, 10.0, 50.0), item(1, 1, 10.0, 150.0)];
        assert_eq!(
            size_tracks(&tracks, &items, Some(400.0), 0.0),
            [150.0, 250.0]
        );
        // With too little room, each grows equally until it is full.
        assert_eq!(size_tracks(&tracks, &items, Some(120.0), 0.0), [50.0, 70.0]);
    }

    #[test]
    fn a_1fr_track_does_not_shrink_below_its_content() {
        // 1fr is minmax(auto, 1fr): a wide min-content keeps its track wide.
        let fr = track(AUTO, Breadth::Fr(1.0));
        let items = [item(0, 1, 250.0, 250.0)];
        assert_eq!(
            size_tracks(&[fr, fr], &items, Some(300.0), 0.0),
            [250.0, 50.0]
        );
        // minmax(0, 1fr) does.
        let fr0 = track(px(0.0), Breadth::Fr(1.0));
        assert_eq!(
            size_tracks(&[fr0, fr0], &items, Some(300.0), 0.0),
            [150.0, 150.0]
        );
    }

    #[test]
    fn spanning_items_grow_the_tracks_they_cross() {
        let tracks = [track(AUTO, AUTO), track(AUTO, AUTO)];
        let items = [item(0, 1, 20.0, 20.0), item(0, 2, 100.0, 100.0)];
        // Indefinite space: the 100 spread over both after the 20.
        assert_eq!(size_tracks(&tracks, &items, None, 10.0), [55.0, 35.0]);
    }

    #[test]
    fn indefinite_fr_tracks_fit_their_content() {
        let fr = track(AUTO, Breadth::Fr(1.0));
        let fr2 = track(AUTO, Breadth::Fr(2.0));
        let items = [item(0, 1, 60.0, 60.0), item(1, 1, 40.0, 40.0)];
        assert_eq!(size_tracks(&[fr, fr2], &items, None, 0.0), [60.0, 120.0]);
    }
}
