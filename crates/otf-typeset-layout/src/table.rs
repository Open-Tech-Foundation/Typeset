//! Table layout (docs/PLAN.md §5): row groups, rows and cells; `colspan`;
//! automatic and fixed column widths; the separate and collapsing border
//! models; vertical alignment in cells. `rowspan`, captions and column
//! elements come later.
//!
//! In the collapsing model (Tailwind's preflight default) each grid line
//! between cells gets one border, chosen as CSS 2 §17.6.2.1 says: the
//! widest, then by style (double, solid, dashed, dotted), then cell over
//! row over row group over table, then the one above or to the left. The
//! lines take room between the tracks, the whole width of the widest
//! border on each line: the outer ones inside the table's box, where CSS
//! puts half outside it.

use std::ops::Range;

use otf_typeset_style::{
    BorderCollapse, BorderStyle, Color, ComputedStyle, Direction, Display, Length, Size,
    TableLayout, VerticalAlign,
};
use otf_typeset_tree::Error;

use crate::block::{Ctx, Sizing, definite, definite_box, len, place};
use crate::boxtree::{BoxKind, BoxNode};
use crate::fragment::{Content, Fragment, Rect, TableBorder};

/// What laying out a table gives its block.
pub(crate) struct TableOut {
    pub children: Vec<Fragment>,
    /// The content box's height.
    pub height: f32,
    pub baseline: Option<f32>,
    /// Collapsed borders, relative to the content box.
    pub borders: Vec<TableBorder>,
}

/// Each column's min- and max-content width, and whether a cell sets it.
type Columns = (Vec<f32>, Vec<f32>, Vec<bool>);

/// The room between columns and between rows, and the collapsed lines.
type Between = (Vec<f32>, Vec<f32>, Option<Lines>);

/// A row, in display order.
struct Row<'b> {
    node: &'b BoxNode,
    /// Its row group, as an index into the groups.
    group: Option<usize>,
    /// Each cell, its first column and its span.
    cells: Vec<(&'b BoxNode, usize, usize)>,
}

struct Group<'b> {
    node: &'b BoxNode,
    rows: Range<usize>,
}

/// One border candidate on a grid line.
#[derive(Clone, Debug)]
struct Edge {
    width: f32,
    style: BorderStyle,
    color: Color,
    /// The style its `currentcolor` reads.
    owner: usize,
    /// Cell 3, row 2, row group 1, table 0.
    rank: u8,
}

impl Edge {
    fn style_rank(style: BorderStyle) -> u8 {
        match style {
            BorderStyle::Double => 4,
            BorderStyle::Solid => 3,
            BorderStyle::Dashed => 2,
            BorderStyle::Dotted => 1,
            BorderStyle::None => 0,
        }
    }

    /// Whether `self` wins over what holds the line now.
    fn beats(&self, now: Option<&Edge>) -> bool {
        let Some(now) = now else { return true };
        if self.width != now.width {
            return self.width > now.width;
        }
        let (a, b) = (Self::style_rank(self.style), Self::style_rank(now.style));
        if a != b {
            return a > b;
        }
        self.rank > now.rank
    }
}

/// A box's border on one side as a candidate, if it has one.
fn edge(style: &ComputedStyle, owner: usize, rank: u8, side: Side) -> Option<Edge> {
    let (width, bstyle, color) = match side {
        Side::Top => (
            style.border_top_width,
            style.border_top_style,
            &style.border_top_color,
        ),
        Side::Right => (
            style.border_right_width,
            style.border_right_style,
            &style.border_right_color,
        ),
        Side::Bottom => (
            style.border_bottom_width,
            style.border_bottom_style,
            &style.border_bottom_color,
        ),
        Side::Left => (
            style.border_left_width,
            style.border_left_style,
            &style.border_left_color,
        ),
    };
    let width = len(width, 0.0);
    (width > 0.0 && bstyle != BorderStyle::None).then(|| Edge {
        width,
        style: bstyle,
        color: color.clone(),
        owner,
        rank,
    })
}

#[derive(Clone, Copy)]
enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

/// The collapsed borders of every grid line: `h[j][c]` above row `j` in
/// column `c`, `v[r][i]` left of column `i` in row `r`.
struct Lines {
    h: Vec<Vec<Option<Edge>>>,
    v: Vec<Vec<Option<Edge>>>,
}

impl Lines {
    fn offer(slot: &mut Option<Edge>, candidate: Option<Edge>) {
        if let Some(c) = candidate
            && c.beats(slot.as_ref())
        {
            *slot = Some(c);
        }
    }

    /// The widest border on each vertical and horizontal line.
    fn widths(&self, ncols: usize, nrows: usize) -> (Vec<f32>, Vec<f32>) {
        let w = |e: &Option<Edge>| e.as_ref().map_or(0.0, |e| e.width);
        let v = (0..=ncols)
            .map(|i| {
                self.v
                    .iter()
                    .map(|row| row.get(i).map_or(0.0, w))
                    .fold(0.0, f32::max)
            })
            .collect();
        let h = (0..=nrows)
            .map(|j| {
                self.h
                    .get(j)
                    .map_or(0.0, |line| line.iter().map(w).fold(0.0, f32::max))
            })
            .collect();
        (v, h)
    }
}

impl<'a, 'b> Ctx<'a, 'b> {
    /// Whether a box's own border is replaced by collapsed lines: a table
    /// or a cell in the collapsing model. (A collapsing table's padding is
    /// ignored too.)
    pub(crate) fn collapsed(&self, b: &BoxNode) -> bool {
        let style = self.style(b.style);
        style.border_collapse == BorderCollapse::Collapse
            && (matches!(b.kind, BoxKind::Table(_)) || style.display == Display::TableCell)
    }

    /// For a collapsing table: resolves its borders as layout will, for
    /// the styles it refuses there (dashed and dotted lines).
    pub(crate) fn check_collapsed(&self, table: &'b BoxNode) -> Result<(), Error> {
        let BoxKind::Table(parts) = &table.kind else {
            return Ok(());
        };
        if self.style(table.style).border_collapse != BorderCollapse::Collapse {
            return Ok(());
        }
        let (rows, groups, ncols) = self.rows(parts);
        self.resolve_lines(table, &rows, &groups, ncols).map(|_| ())
    }

    /// Rows in display order (the first header group first, the first
    /// footer group last) and their groups.
    fn rows(&self, parts: &'b [BoxNode]) -> (Vec<Row<'b>>, Vec<Group<'b>>, usize) {
        let display = |b: &BoxNode| self.style(b.style).display;
        let head = parts
            .iter()
            .position(|p| display(p) == Display::TableHeaderGroup);
        let foot = parts
            .iter()
            .position(|p| display(p) == Display::TableFooterGroup);
        let mut order: Vec<usize> = Vec::new();
        order.extend(head);
        order.extend((0..parts.len()).filter(|i| Some(*i) != head && Some(*i) != foot));
        order.extend(foot);
        let (mut rows, mut groups) = (Vec::new(), Vec::new());
        let mut ncols = 0;
        let mut add_row = |node: &'b BoxNode, group: Option<usize>, rows: &mut Vec<Row<'b>>| {
            let mut cells = Vec::new();
            let mut col = 0;
            if let BoxKind::TableRow(list) = &node.kind {
                for (cell, span) in list {
                    let span = usize::try_from(*span).unwrap_or(1).max(1);
                    cells.push((cell, col, span));
                    col += span;
                }
            }
            ncols = ncols.max(col);
            rows.push(Row { node, group, cells });
        };
        for i in order {
            let Some(part) = parts.get(i) else { continue };
            match &part.kind {
                BoxKind::TableGroup(list) => {
                    let start = rows.len();
                    let g = groups.len();
                    for row in list {
                        add_row(row, Some(g), &mut rows);
                    }
                    groups.push(Group {
                        node: part,
                        rows: start..rows.len(),
                    });
                }
                _ => add_row(part, None, &mut rows),
            }
        }
        (rows, groups, ncols)
    }

    fn resolve_lines(
        &self,
        table: &BoxNode,
        rows: &[Row<'b>],
        groups: &[Group<'b>],
        ncols: usize,
    ) -> Result<Lines, Error> {
        let nrows = rows.len();
        let mut lines = Lines {
            h: vec![vec![None; ncols]; nrows + 1],
            v: vec![vec![None; ncols + 1]; nrows],
        };
        let set_h = |lines: &mut Lines, j: usize, cols: Range<usize>, e: Option<Edge>| {
            if let Some(line) = lines.h.get_mut(j) {
                for c in cols {
                    if let Some(slot) = line.get_mut(c) {
                        Lines::offer(slot, e.clone());
                    }
                }
            }
        };
        let set_v = |lines: &mut Lines, r: usize, i: usize, e: Option<Edge>| {
            if let Some(slot) = lines.v.get_mut(r).and_then(|row| row.get_mut(i)) {
                Lines::offer(slot, e);
            }
        };
        // Lowest rank first: a later equal one wins only by rank.
        let ts = self.style(table.style);
        set_h(&mut lines, 0, 0..ncols, edge(ts, table.style, 0, Side::Top));
        set_h(
            &mut lines,
            nrows,
            0..ncols,
            edge(ts, table.style, 0, Side::Bottom),
        );
        for r in 0..nrows {
            set_v(&mut lines, r, 0, edge(ts, table.style, 0, Side::Left));
            set_v(&mut lines, r, ncols, edge(ts, table.style, 0, Side::Right));
        }
        for g in groups {
            let s = self.style(g.node.style);
            set_h(
                &mut lines,
                g.rows.start,
                0..ncols,
                edge(s, g.node.style, 1, Side::Top),
            );
            set_h(
                &mut lines,
                g.rows.end,
                0..ncols,
                edge(s, g.node.style, 1, Side::Bottom),
            );
            for r in g.rows.clone() {
                set_v(&mut lines, r, 0, edge(s, g.node.style, 1, Side::Left));
                set_v(&mut lines, r, ncols, edge(s, g.node.style, 1, Side::Right));
            }
        }
        for (r, row) in rows.iter().enumerate() {
            let s = self.style(row.node.style);
            set_h(
                &mut lines,
                r,
                0..ncols,
                edge(s, row.node.style, 2, Side::Top),
            );
            set_h(
                &mut lines,
                r + 1,
                0..ncols,
                edge(s, row.node.style, 2, Side::Bottom),
            );
            set_v(&mut lines, r, 0, edge(s, row.node.style, 2, Side::Left));
            set_v(
                &mut lines,
                r,
                ncols,
                edge(s, row.node.style, 2, Side::Right),
            );
        }
        // Cells, top left first: of two equal cell borders the earlier (the
        // one above or to the left) stays.
        for (r, row) in rows.iter().enumerate() {
            for &(cell, col, span) in &row.cells {
                let s = self.style(cell.style);
                let cols = col..col + span;
                set_h(
                    &mut lines,
                    r,
                    cols.clone(),
                    edge(s, cell.style, 3, Side::Top),
                );
                set_h(
                    &mut lines,
                    r + 1,
                    cols,
                    edge(s, cell.style, 3, Side::Bottom),
                );
                set_v(&mut lines, r, col, edge(s, cell.style, 3, Side::Left));
                set_v(
                    &mut lines,
                    r,
                    col + span,
                    edge(s, cell.style, 3, Side::Right),
                );
            }
        }
        // No line inside a spanning cell.
        for (r, row) in rows.iter().enumerate() {
            for &(_, col, span) in &row.cells {
                for i in col + 1..col + span {
                    if let Some(slot) = lines.v.get_mut(r).and_then(|row| row.get_mut(i)) {
                        *slot = None;
                    }
                }
            }
        }
        let mut styled = lines.h.iter().chain(lines.v.iter()).flatten().flatten();
        if styled.any(|e| matches!(e.style, BorderStyle::Dashed | BorderStyle::Dotted)) {
            return Err(Error::unsupported(
                "dashed or dotted borders in a collapsing table (border-collapse: collapse)",
            )
            .with_hint(otf_typeset_style::gaps::layout_hint(
                "dashed or dotted collapsed borders",
            )));
        }
        Ok(lines)
    }

    /// Each column's min- and max-content width (cells' padding and their
    /// own borders included), and whether a cell gives it a width.
    fn column_widths(
        &mut self,
        rows: &[Row<'b>],
        ncols: usize,
        width: Option<f32>,
        between: &[f32],
    ) -> Result<Columns, Error> {
        let (mut min, mut max, mut fixed) =
            (vec![0.0f32; ncols], vec![0.0f32; ncols], vec![false; ncols]);
        let mut spanning = Vec::new();
        for row in rows {
            for &(cell, col, span) in &row.cells {
                let (mut cmin, mut cmax) = self.intrinsic(cell)?;
                let specified = self.cell_width(cell, width);
                if let Some(w) = specified {
                    cmin = cmin.max(w);
                    cmax = cmin.max(w);
                }
                if span == 1 {
                    if let (Some(m), Some(x)) = (min.get_mut(col), max.get_mut(col)) {
                        *m = m.max(cmin);
                        *x = x.max(cmax);
                    }
                    if specified.is_some()
                        && let Some(f) = fixed.get_mut(col)
                    {
                        *f = true;
                    }
                } else {
                    spanning.push((col, span, cmin, cmax));
                }
            }
        }
        for v in max.iter_mut().zip(&min) {
            *v.0 = v.0.max(*v.1);
        }
        // Spanning cells: what the columns lack, shared equally.
        spanning.sort_by_key(|s| s.1);
        for (col, span, cmin, cmax) in spanning {
            let end = (col + span).min(ncols);
            let inner: f32 = between.get(col + 1..end).map_or(0.0, |b| b.iter().sum());
            for (list, want) in [(&mut min, cmin), (&mut max, cmax)] {
                let have: f32 = list.get(col..end).map_or(0.0, |l| l.iter().sum());
                let extra = want - have - inner;
                if extra > 0.0 && end > col {
                    let share = extra / (end - col) as f32;
                    for v in list.get_mut(col..end).into_iter().flatten() {
                        *v += share;
                    }
                }
            }
            for i in col..end {
                if let (Some(m), Some(x)) = (min.get(i).copied(), max.get_mut(i)) {
                    *x = x.max(m);
                }
            }
        }
        Ok((min, max, fixed))
    }

    /// The table's min- and max-content widths: its columns and what is
    /// between them, with the table's own padding and border added by the
    /// caller.
    pub(crate) fn table_intrinsic(
        &mut self,
        b: &'b BoxNode,
        parts: &'b [BoxNode],
    ) -> Result<(f32, f32), Error> {
        let (rows, groups, ncols) = self.rows(parts);
        let between = self.between(b, &rows, &groups, ncols)?.0;
        let (min, max, _) = self.column_widths(&rows, ncols, None, &between)?;
        let lines: f32 = between.iter().sum();
        Ok((
            min.iter().sum::<f32>() + lines,
            max.iter().sum::<f32>() + lines,
        ))
    }

    /// What lies between columns (`ncols + 1` of them, the outer edges
    /// included) and between rows: collapsed lines or border spacing.
    fn between(
        &self,
        b: &BoxNode,
        rows: &[Row<'b>],
        groups: &[Group<'b>],
        ncols: usize,
    ) -> Result<Between, Error> {
        let style = self.style(b.style);
        if style.border_collapse == BorderCollapse::Collapse {
            let lines = self.resolve_lines(b, rows, groups, ncols)?;
            let (v, h) = lines.widths(ncols, rows.len());
            Ok((v, h, Some(lines)))
        } else {
            let sx = len(style.border_spacing.x, 0.0);
            let sy = len(style.border_spacing.y, 0.0);
            let v = if ncols == 0 {
                Vec::new()
            } else {
                vec![sx; ncols + 1]
            };
            let h = if rows.is_empty() {
                Vec::new()
            } else {
                vec![sy; rows.len() + 1]
            };
            Ok((v, h, None))
        }
    }

    /// Lays out a table's rows in a content box `width` wide.
    pub(crate) fn table(
        &mut self,
        b: &'b BoxNode,
        parts: &'b [BoxNode],
        width: f32,
        height: Option<f32>,
    ) -> Result<TableOut, Error> {
        let style = self.style(b.style);
        let rtl = style.direction == Direction::Rtl;
        let (rows, groups, ncols) = self.rows(parts);
        let (vlines, hlines, lines) = self.between(b, &rows, &groups, ncols)?;
        let assignable = (width - vlines.iter().sum::<f32>()).max(0.0);

        // Column widths.
        let cols = if style.table_layout == TableLayout::Fixed && style.width != Size::Auto {
            self.fixed_columns(&rows, ncols, assignable)
        } else {
            let (min, max, fixed) = self.column_widths(&rows, ncols, Some(assignable), &vlines)?;
            distribute(&min, &max, &fixed, assignable)
        };
        let mut col_x = Vec::with_capacity(ncols);
        let mut x = vlines.first().copied().unwrap_or(0.0);
        for (i, w) in cols.iter().enumerate() {
            col_x.push(x);
            x += w + vlines.get(i + 1).copied().unwrap_or(0.0);
        }
        let span_w = |col: usize, span: usize| {
            let end = (col + span).min(ncols);
            cols.get(col..end).map_or(0.0, |c| c.iter().sum::<f32>())
                + vlines
                    .get(col + 1..end)
                    .map_or(0.0, |v| v.iter().sum::<f32>())
        };

        // Row heights, from each cell's height at its width.
        let mut heights = Vec::with_capacity(rows.len());
        let mut naturals: Vec<Vec<(f32, Option<f32>)>> = Vec::with_capacity(rows.len());
        for row in &rows {
            let rs = self.style(row.node.style);
            let mut h = definite(rs.height, None).unwrap_or(0.0);
            let (mut above, mut below) = (0.0f32, 0.0f32);
            let mut list = Vec::new();
            for &(cell, col, span) in &row.cells {
                let w = span_w(col, span);
                let laid = self.layout(cell, w, None, cell_sizing(w, None))?;
                let ch = laid.frag.rect.height;
                h = h.max(ch);
                if self.style(cell.style).vertical_align == VerticalAlign::Baseline {
                    let base = laid.first_baseline.unwrap_or(ch);
                    above = above.max(base);
                    below = below.max(ch - base);
                }
                list.push((ch, laid.first_baseline));
            }
            heights.push(h.max(above + below));
            naturals.push(list);
        }
        // A taller table shares the extra among its rows.
        let used = heights.iter().sum::<f32>() + hlines.iter().sum::<f32>();
        if let Some(h) = height
            && h > used
            && !heights.is_empty()
        {
            let share = (h - used) / heights.len() as f32;
            for row_h in &mut heights {
                *row_h += share;
            }
        }
        let mut row_y = Vec::with_capacity(rows.len());
        let mut y = hlines.first().copied().unwrap_or(0.0);
        for (r, h) in heights.iter().enumerate() {
            row_y.push(y);
            y += h + hlines.get(r + 1).copied().unwrap_or(0.0);
        }
        let content_h = y;

        // The span of the columns, which rows and groups cover.
        let first_x = col_x.first().copied().unwrap_or(0.0);
        let cover_w = span_w(0, ncols);
        let mirror = |x: f32, w: f32| if rtl { width - x - w } else { x };

        let mut row_frags: Vec<Fragment> = Vec::with_capacity(rows.len());
        let mut baseline = None;
        for (r, row) in rows.iter().enumerate() {
            let row_h = heights.get(r).copied().unwrap_or(0.0);
            let max_base = row
                .cells
                .iter()
                .zip(naturals.get(r).into_iter().flatten())
                .filter(|((cell, _, _), _)| {
                    self.style(cell.style).vertical_align == VerticalAlign::Baseline
                })
                .filter_map(|(_, (_, b))| *b)
                .fold(None, |m: Option<f32>, b| Some(m.map_or(b, |m| m.max(b))));
            let rx = mirror(first_x, cover_w);
            let mut row_frag = Fragment::new(
                row.node.style,
                row.node.node,
                Rect::new(rx, row_y.get(r).copied().unwrap_or(0.0), cover_w, row_h),
            );
            for (k, &(cell, col, span)) in row.cells.iter().enumerate() {
                let w = span_w(col, span);
                let mut laid = self.layout(cell, w, Some(row_h), cell_sizing(w, Some(row_h)))?;
                self.adopt(std::mem::take(&mut laid.pending));
                let (natural, base) = naturals
                    .get(r)
                    .and_then(|l| l.get(k))
                    .copied()
                    .unwrap_or((row_h, None));
                let cs = self.style(cell.style);
                let dy = match cs.vertical_align {
                    VerticalAlign::Middle => (row_h - natural) / 2.0,
                    VerticalAlign::Bottom | VerticalAlign::TextBottom => row_h - natural,
                    VerticalAlign::Top | VerticalAlign::TextTop => 0.0,
                    _ => match (max_base, base) {
                        (Some(m), Some(b)) => m - b,
                        _ => 0.0,
                    },
                };
                let mut frag = laid.frag;
                shift_content(&mut frag, dy.max(0.0));
                if baseline.is_none() && r == 0 {
                    baseline = base.map(|b| b + dy.max(0.0) + row_frag.rect.y);
                }
                let cx = mirror(col_x.get(col).copied().unwrap_or(0.0), w) - rx;
                place(&mut frag, cx, 0.0, cs, w, Some(row_h));
                row_frag.children.push(frag);
            }
            row_frags.push(row_frag);
        }

        // Groups take their rows; rows without one go straight in.
        let mut children = Vec::new();
        let mut row_frags: Vec<Option<Fragment>> = row_frags.into_iter().map(Some).collect();
        let mut r = 0;
        while r < rows.len() {
            match rows.get(r).and_then(|row| row.group) {
                Some(g) => {
                    let Some(group) = groups.get(g) else { break };
                    let top = row_y.get(group.rows.start).copied().unwrap_or(0.0);
                    let bottom = group.rows.clone().last().map_or(top, |last| {
                        row_y.get(last).copied().unwrap_or(0.0)
                            + heights.get(last).copied().unwrap_or(0.0)
                    });
                    let gx = mirror(first_x, cover_w);
                    let mut frag = Fragment::new(
                        group.node.style,
                        group.node.node,
                        Rect::new(gx, top, cover_w, bottom - top),
                    );
                    for i in group.rows.clone() {
                        if let Some(mut row) = row_frags.get_mut(i).and_then(Option::take) {
                            row.shift(-gx, -top);
                            frag.children.push(row);
                        }
                    }
                    children.push(frag);
                    r = group.rows.end.max(r + 1);
                }
                None => {
                    if let Some(row) = row_frags.get_mut(r).and_then(Option::take) {
                        children.push(row);
                    }
                    r += 1;
                }
            }
        }

        // Collapsed lines: verticals within rows, then horizontals across
        // the joints.
        let mut borders = Vec::new();
        if let Some(lines) = lines {
            let line_x = |i: usize| {
                if i < ncols {
                    col_x.get(i).copied().unwrap_or(0.0) - vlines.get(i).copied().unwrap_or(0.0)
                } else {
                    col_x.last().copied().unwrap_or(0.0) + cols.last().copied().unwrap_or(0.0)
                }
            };
            let line_y = |j: usize| {
                if j < rows.len() {
                    row_y.get(j).copied().unwrap_or(0.0) - hlines.get(j).copied().unwrap_or(0.0)
                } else {
                    content_h - hlines.last().copied().unwrap_or(0.0)
                }
            };
            for (r, row) in lines.v.iter().enumerate() {
                for (i, e) in row.iter().enumerate() {
                    let Some(e) = e else { continue };
                    let x = mirror(line_x(i), e.width);
                    let rect = Rect::new(
                        x,
                        row_y.get(r).copied().unwrap_or(0.0),
                        e.width,
                        heights.get(r).copied().unwrap_or(0.0),
                    );
                    borders.push(TableBorder::new(
                        rect,
                        e.color.clone(),
                        e.owner,
                        e.style,
                        true,
                    ));
                }
            }
            for (j, line) in lines.h.iter().enumerate() {
                for (c, e) in line.iter().enumerate() {
                    let Some(e) = e else { continue };
                    let x0 = line_x(c);
                    let w = vlines.get(c).copied().unwrap_or(0.0)
                        + cols.get(c).copied().unwrap_or(0.0)
                        + vlines.get(c + 1).copied().unwrap_or(0.0);
                    let rect = Rect::new(mirror(x0, w), line_y(j), w, e.width);
                    borders.push(TableBorder::new(
                        rect,
                        e.color.clone(),
                        e.owner,
                        e.style,
                        false,
                    ));
                }
            }
        }
        Ok(TableOut {
            children,
            height: content_h,
            baseline,
            borders,
        })
    }

    /// A cell's own `width`, as a border-box width. A percentage is a share
    /// of the table, padding and borders included, whatever `box-sizing`.
    fn cell_width(&self, cell: &BoxNode, base: Option<f32>) -> Option<f32> {
        let style = self.style(cell.style);
        if matches!(style.width, Size::Length(Length::Percent(_))) {
            return definite(style.width, base);
        }
        let (pad, bord) = self.frame(cell, 0.0);
        definite_box(
            style,
            style.width,
            base,
            pad.horizontal() + bord.horizontal(),
        )
    }

    /// `table-layout: fixed`: the first row's widths, the rest shared.
    fn fixed_columns(&self, rows: &[Row<'b>], ncols: usize, assignable: f32) -> Vec<f32> {
        let mut cols: Vec<Option<f32>> = vec![None; ncols];
        if let Some(first) = rows.first() {
            for &(cell, col, span) in &first.cells {
                if let Some(w) = self.cell_width(cell, Some(assignable)) {
                    let each = w / span as f32;
                    for c in cols.get_mut(col..col + span).into_iter().flatten() {
                        *c = Some(each);
                    }
                }
            }
        }
        let set: f32 = cols.iter().flatten().sum();
        let unset = cols.iter().filter(|c| c.is_none()).count();
        let left = (assignable - set).max(0.0);
        if unset > 0 {
            let each = left / unset as f32;
            cols.iter().map(|c| c.unwrap_or(each)).collect()
        } else {
            let extra = if ncols > 0 { left / ncols as f32 } else { 0.0 };
            cols.iter().map(|c| c.unwrap_or(0.0) + extra).collect()
        }
    }
}

/// How a cell lays out: exactly `width` wide, stretched to `height` when
/// given, in a formatting context of its own.
fn cell_sizing(width: f32, height: Option<f32>) -> Sizing {
    Sizing {
        width: Some(width),
        height,
        bfc: true,
        ..Sizing::default()
    }
}

/// Moves a cell's content down (vertical alignment), its box staying put.
fn shift_content(frag: &mut Fragment, dy: f32) {
    if dy == 0.0 {
        return;
    }
    for child in &mut frag.children {
        child.shift(0.0, dy);
    }
    match &mut frag.content {
        Content::Text(text) => text.y += dy,
        Content::Image { dest, clip, .. } => {
            dest.y += dy;
            clip.y += dy;
        }
        _ => {}
    }
}

/// Automatic column widths (CSS 2 §17.5.2.2, as browsers do it): columns
/// get their max-content widths when there is room, extra going to those
/// without a width of their own in proportion; between min- and
/// max-content, each gets the same share of its range; below that, their
/// min-content widths.
fn distribute(min: &[f32], max: &[f32], fixed: &[bool], space: f32) -> Vec<f32> {
    let sum_min: f32 = min.iter().sum();
    let sum_max: f32 = max.iter().sum();
    if space <= sum_min {
        return min.to_vec();
    }
    if space <= sum_max {
        let t = (space - sum_min) / (sum_max - sum_min).max(f32::EPSILON);
        return min.iter().zip(max).map(|(a, b)| a + (b - a) * t).collect();
    }
    let extra = space - sum_max;
    let growing: Vec<bool> = if fixed.iter().all(|f| *f) {
        vec![true; max.len()]
    } else {
        fixed.iter().map(|f| !f).collect()
    };
    let weight: f32 = max
        .iter()
        .zip(&growing)
        .filter(|(_, g)| **g)
        .map(|(m, _)| *m)
        .sum();
    let count = growing.iter().filter(|g| **g).count();
    max.iter()
        .zip(&growing)
        .map(|(m, g)| {
            if !g {
                *m
            } else if weight > 0.0 {
                m + extra * m / weight
            } else {
                m + extra / count.max(1) as f32
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::distribute;

    #[test]
    fn columns_share_space_as_browsers_do() {
        // Room for every max: extra in proportion to max, skipping fixed.
        assert_eq!(
            distribute(&[10.0, 10.0], &[100.0, 300.0], &[false, false], 800.0),
            [200.0, 600.0]
        );
        assert_eq!(
            distribute(&[10.0, 10.0], &[100.0, 300.0], &[true, false], 800.0),
            [100.0, 700.0]
        );
        // Between: each the same share of its range.
        assert_eq!(
            distribute(&[0.0, 100.0], &[100.0, 300.0], &[false, false], 250.0),
            [50.0, 200.0]
        );
        // Too narrow: min-content, overflowing.
        assert_eq!(
            distribute(&[60.0, 60.0], &[100.0, 100.0], &[false, false], 50.0),
            [60.0, 60.0]
        );
    }
}
