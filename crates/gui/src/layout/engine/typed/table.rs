//! The table container (D352; ADR-0027 "Table container", accepted with
//! amendments A1–A5 as D468): CSS Tables 3 auto layout on typed containers.
//! Not wired yet: Phase B of TABLE-LAYOUT adds `mod table;` to `typed.rs`,
//! the kinds `Kind::Table`, `Kind::TableRows` and `Kind::TableRow` with
//! their arms, `IntrinsicCx::over`, the node field `Node::table`, the grid
//! in the cache key, `Site::Grid` and the style's table flag
//! (`docs/m10/table-layout-handoff.md`, "Phase B hooks").
//!
//! - **The table** (`Kind::Table`): its children are row groups
//!   (`Kind::TableRows`: a header, a body, a footer) or rows. It asks every
//!   cell of every row its min-content and max-content widths (one
//!   `Intrinsic` pair, kept in the cell's cache), gathers them into column
//!   constraints with colspan ([`columns`]), shares its width out by the
//!   auto-layout rule, and writes the resulting column grid on each group
//!   and row ([`Grid`]). Then it stacks its groups, each at its width.
//! - **A group** (`Kind::TableRows`): a column (`typed` lays it out as one)
//!   that holds its table's grid, so a group whose rows are clean (a header,
//!   when a body cell changed) misses on a new grid instead of hitting stale.
//! - **A row** (`Kind::TableRow`): a real box (role, background, hover,
//!   hit) whose cells are laid out on the grid its table wrote: each cell at
//!   its columns' width, all at the row's height (the tallest cell's), so a
//!   cell's own alignment places its content. A row outside a table lays its
//!   cells at their max-content widths.
//!
//! **The grid is keyed, not evicted (D468 A1).** A group's and a row's
//! answers depend on their grid, so the grid is in their cache keys by
//! value (`NodeCache` compares `Node::table`, ADR-0055 §3), as Blink keys
//! section and row layout on the `TableConstraintSpaceData` in their
//! constraint space (`table_constraint_space_data.h:99`). [`write_grids`]
//! stores it and drops nothing: a table asked at two widths in one pass
//! hits both, and no answer is evicted within a pass. A run reads the grid
//! only through [`grid_of`], the value its key holds; an `Intrinsic`
//! question carries none, so [`row_intrinsic`] never reads it. A cell's
//! change reaches the table through its row and group: the table read their
//! cells past them, so neither may settle the change by checking its own
//! answers ([`constraints_of`]). The table asks again, and the cells'
//! caches answer all but the changed one.
//!
//! **The grid crosses a node boundary (D468 A2).** Its offsets and widths
//! are sums of cell answers, admitted by `domain::admit` in its only
//! constructor ([`Grid::admitted`]), as a placement is (`Published`, D462).
//!
//! **The bound (D468 A3, ADR-0055).** Per cell per pass: one `Intrinsic`
//! pair, one `Measure` per column width it is given, one `Layout`; per
//! group and row, one `Layout`.
//!
//! Peers: Blink computes column constraints from every cell across sections
//! and hands rows the column locations in their constraint space
//! (`table_layout_utils.cc:1453`, `table_constraint_space_data.h`); Servo
//! and Ladybird lay every cell from the table and give rows and groups
//! boxes after (`servo/components/layout/table/layout.rs:2544`,
//! `ladybird/.../table_formatting_context.rs:3568`). The research note is
//! `docs/research-2026-12-16-table-layout.md`.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "f32 layout arithmetic, as in the CSS algorithms beside it"
)]

pub(crate) mod columns;

use std::sync::Arc;

use taffy::{
    BoxSizing, CompactLength, CoreStyle, Dimension, FlexboxContainerStyle, GridItemStyle, GridPlacement, LayoutOutput,
    MaybeMath, Point, Rect, ResolveOrZero, Size,
};

use self::columns::{CellWidths, Constraints};
use super::{Frame, Kind, Limit, Member, Q, Slot, ask, finish, gather, measured, outer};
// The engine is `layout::engine::retained` behind the `engine` facade
// (`engine/api.rs`), so its private modules are named relatively.
use super::super::domain::{Site, admit};
use super::super::intrinsic::{IntrinsicCx, Widths};
use super::super::{Measure, Node, NodeStyle, RunStats, Schedule, View};

/// The columns a table gave its groups and rows: each column's offset from
/// the start of the row's content box, and its width. Part of a group's and
/// a row's cache key, compared by value (D468 A1). Its fields are private
/// and [`Grid::admitted`] is its only constructor, so every length in it
/// was admitted to the layout domain (D468 A2).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Grid {
    /// `(offset, width)` per column, each admitted.
    columns: Vec<(f32, f32)>,
    /// The width of every column and the spacing between them: the last
    /// column's end, from admitted lengths.
    width: f32,
}

impl Grid {
    /// The grid of `columns` (`(offset, width)` each, from
    /// [`columns::locations`]), every length admitted at `Site::Grid`.
    pub(in super::super) fn admitted(mut columns: Vec<(f32, f32)>) -> Self {
        for (offset, width) in &mut columns {
            *offset = admit(*offset, Site::Grid);
            *width = admit(*width, Site::Grid);
        }
        let width = admit(columns.last().map_or(0.0, |&(o, w)| o + w), Site::Grid);
        Self { columns, width }
    }

    /// The width of every column and the spacing between them.
    #[cfg(test)]
    pub(crate) fn width(&self) -> f32 {
        self.width
    }

    /// The offset and width of a cell starting at `start` and spanning
    /// `span` columns: from its first column's start to its last's end, the
    /// spacing between included. A cell past the last column gets none.
    fn cell(&self, start: usize, span: usize) -> (f32, f32) {
        let Some(&(x, _)) = self.columns.get(start) else {
            return (self.width, 0.0);
        };
        let last = start
            .saturating_add(span.max(1))
            .min(self.columns.len())
            .saturating_sub(1);
        let end = self.columns.get(last).map_or(x, |&(o, w)| o + w);
        (x, (end - x).max(0.0))
    }
}

/// How many columns a cell spans: its `grid-column` span (the element API's
/// `colspan`), 1 when it says none.
fn span_of<S: NodeStyle, L>(cell: &Node<S, L>) -> usize {
    let style = cell.style.view();
    let line = GridItemStyle::grid_column(&style);
    match (line.start, line.end) {
        (GridPlacement::Span(n), _) | (_, GridPlacement::Span(n)) => usize::from(n.max(1)),
        _ => 1,
    }
}

fn is_row<S: NodeStyle, L>(node: &Node<S, L>) -> bool {
    node.typed.is_some_and(|t| t.kind == Kind::TableRow)
}

fn is_group<S: NodeStyle, L>(node: &Node<S, L>) -> bool {
    node.typed.is_some_and(|t| t.kind == Kind::TableRows)
}

fn shown<S: NodeStyle, L>(node: &Node<S, L>) -> bool {
    node.style.display() != taffy::Display::None
}

/// The grid a group's or a row's run reads: the value its cache key holds
/// (D468 A1; `NodeCache` keys on `Node::table`). Nothing else in a run
/// reads `Node::table`.
fn grid_of<S: NodeStyle, L>(node: &Node<S, L>) -> Option<Arc<Grid>> {
    node.table.clone()
}

/// A length's px and a percentage's 0–100, from a cell's `width`.
fn width_of(d: Dimension, pb: f32, content_box: bool) -> (Option<f32>, Option<f32>) {
    match d.tag() {
        CompactLength::LENGTH_TAG => (Some(d.value() + if content_box { pb } else { 0.0 }), None),
        CompactLength::PERCENT_TAG => (None, Some(d.value() * 100.0)),
        _ => (None, None),
    }
}

/// A cell's widths for its column (`table_layout_algorithm_types.cc:121`):
/// `content`, its min-content and max-content border-box widths, bounded by
/// its style's `width`, `min-width` and `max-width`.
fn cell_widths<S: NodeStyle, L>(cell: &Node<S, L>, content: Widths) -> CellWidths {
    let s = cell.style.view();
    let calc = S::calc;
    let pb = (s.padding().resolve_or_zero(None, calc) + s.border().resolve_or_zero(None, calc))
        .sum_axes()
        .width;
    let content_box = s.box_sizing() == BoxSizing::ContentBox;
    let (width, percent) = width_of(s.size().width, pb, content_box);
    let (min_width, _) = width_of(Dimension::from(s.min_size().width), pb, content_box);
    let (max_width, _) = width_of(Dimension::from(s.max_size().width), pb, content_box);
    CellWidths::new(content.min, content.max, width, min_width, max_width, percent)
}

/// Every visible cell of `row` into `constraints`, its columns counted
/// from 0. Each cell is asked its min-content and max-content widths in one
/// question (`IntrinsicCx::child`), kept in its own cache as any
/// container's intrinsic question is; the cell is then no relayout
/// boundary, as its content was read.
fn row_constraints<S: NodeStyle, L: Measure>(
    row: &mut Node<S, L>,
    worker: &mut L::Cx,
    stats: &mut RunStats,
    schedule: Schedule,
    constraints: &mut Constraints,
) {
    cells_constraints(&mut row.children, worker, stats, schedule, constraints);
}

/// The cells `cells` of one row into `constraints`, from column 0.
fn cells_constraints<S: NodeStyle, L: Measure>(
    cells: &mut [Node<S, L>],
    worker: &mut L::Cx,
    stats: &mut RunStats,
    schedule: Schedule,
    constraints: &mut Constraints,
) {
    let mut cx = IntrinsicCx::over(cells, worker, stats, schedule);
    let mut column = 0_usize;
    for i in 0..cx.children().len() {
        let Some(cell) = cx.children().get(i) else {
            break;
        };
        if !shown(cell) {
            continue;
        }
        let span = span_of(cell);
        let content = cx.child(i, None);
        let Some(cell) = cx.children().get(i) else {
            break;
        };
        constraints.add(column, span, cell_widths(cell, content));
        column = column.saturating_add(span);
    }
}

/// The cells of every row of the table whose children are `children`
/// (row groups and rows; any other child, a caption, has no cells) into
/// `constraints`. The cells are read past their row and group, which are
/// asked nothing here, so each is told: checked alone at its old columns, a
/// row as tall as it was would hide a changed cell from the table.
fn constraints_of<S: NodeStyle, L: Measure>(
    children: &mut [Node<S, L>],
    worker: &mut L::Cx,
    stats: &mut RunStats,
    schedule: Schedule,
    constraints: &mut Constraints,
) {
    constraints.clear();
    for child in children.iter_mut().filter(|c| shown(c)) {
        if is_row(child) {
            child.cache.lose();
            row_constraints(child, worker, stats, schedule, constraints);
        } else if is_group(child) {
            child.cache.lose();
            for row in child.children.iter_mut().filter(|r| is_row(r) && shown(r)) {
                row.cache.lose();
                row_constraints(row, worker, stats, schedule, constraints);
            }
        }
    }
}

/// The spacing the columns of `columns` put between them: `spacing` each,
/// between two that take room.
fn between(columns: &[columns::Column], spacing: f32) -> f32 {
    let taking = columns.iter().filter(|c| !c.mergeable).count();
    spacing * crate::convert::usize_to_f32(taking.saturating_sub(1))
}

/// Whether `node` is a caption: a table's child in the flow that is no row
/// and no group.
fn is_caption<S: NodeStyle, L: Measure>(node: &Node<S, L>) -> bool {
    !is_row(node) && !is_group(node) && !node.out_of_flow() && !matches!(node.item.slot, Slot::Overlay(_))
}

/// The least content width the captions among `children` leave a table: the
/// widest min-content width of one and its margins (CSS Tables 3 §3.9.3,
/// CAPMIN).
fn caption_min<S: NodeStyle, L: Measure>(
    children: &mut [Node<S, L>],
    worker: &mut L::Cx,
    stats: &mut RunStats,
    schedule: Schedule,
) -> f32 {
    let mut cx = IntrinsicCx::over(children, worker, stats, schedule);
    let mut least = 0.0_f32;
    for i in 0..cx.children().len() {
        let Some(child) = cx.children().get(i).filter(|c| shown(c) && is_caption(c)) else {
            continue;
        };
        let margin = child.style.view().margin().resolve_or_zero(None, S::calc);
        least = least.max(cx.child(i, None).min + margin.left + margin.right);
    }
    least
}

/// A table's min-content and max-content content widths (GRIDMIN and
/// GRIDMAX less its padding and border, which the intrinsic frame adds
/// back), for a parent's intrinsic question (`intrinsic.rs`, the typed
/// arm): what [`table`] answers to a width question at `MinContent` and
/// `Unbounded`. The padding and border go into the sum first, as Blink's
/// undistributable space does, so a percentage column scales them alike.
pub(in super::super) fn intrinsic<S: NodeStyle, L: Measure>(
    cx: &mut IntrinsicCx<'_, S, L>,
    style: &impl FlexboxContainerStyle,
) -> Widths {
    let calc = S::calc;
    let pb = (style.padding().resolve_or_zero(None, calc) + style.border().resolve_or_zero(None, calc))
        .sum_axes()
        .width;
    let spacing = style.gap().resolve_or_zero(Size::NONE, calc).width;
    let mut constraints = Constraints::default();
    let (children, worker, stats, schedule) = cx.parts();
    let captions = caption_min(children, worker, stats, schedule);
    constraints_of(children, worker, stats, schedule, &mut constraints);
    let columns = constraints.finish(spacing);
    let (min, max) = columns::grid_min_max(columns, pb + between(columns, spacing));
    Widths {
        min: (min - pb).max(captions),
        max: (max - pb).max(captions),
    }
}

/// A row's min-content and max-content content widths, for a parent's
/// intrinsic question: its cells side by side. It never reads the grid
/// (D468 A1): an `Intrinsic` question carries none, so the pair is the
/// row's cells alone, and the pair cache needs no grid in its key.
pub(in super::super) fn row_intrinsic<S: NodeStyle, L: Measure>(cx: &mut IntrinsicCx<'_, S, L>) -> Widths {
    let mut constraints = Constraints::default();
    let (children, worker, stats, schedule) = cx.parts();
    cells_constraints(children, worker, stats, schedule, &mut constraints);
    let columns = constraints.finish(0.0);
    let (min, max) = columns::grid_min_max(columns, 0.0);
    Widths { min, max }
}

/// Give `grid` to a group or a row. It only stores (D468 A1): the grid is
/// in the node's cache key by value, so an answer at another grid stays
/// and misses, and nothing is evicted within a pass. A grid equal to the
/// one held keeps the held `Arc`, so keys mostly compare by pointer.
fn write_grid<S: NodeStyle, L>(node: &mut Node<S, L>, grid: &Arc<Grid>) {
    if node.table.as_deref() != Some(&**grid) {
        node.table = Some(Arc::clone(grid));
    }
    // Every time, not only on a change: the key's id follows the grid the
    // node holds, also after its cache was cleared or rebuilt.
    node.cache.set_grid(node.table.as_ref());
}

/// Give `grid` to every group and row of the table whose children are
/// `children`.
fn write_grids<S: NodeStyle, L>(children: &mut [Node<S, L>], grid: &Arc<Grid>) {
    for child in children {
        if is_row(child) {
            write_grid(child, grid);
        } else if is_group(child) {
            write_grid(child, grid);
            for row in child.children.iter_mut().filter(|r| is_row(r)) {
                write_grid(row, grid);
            }
        }
    }
}

/// `grid` as an `Arc`: the one the table's first group or row already
/// holds when equal, so every group and row of a steady table shares one.
fn shared<S: NodeStyle, L>(children: &[Node<S, L>], grid: Grid) -> Arc<Grid> {
    children
        .iter()
        .find(|c| is_row(c) || is_group(c))
        .and_then(|c| c.table.as_ref())
        .filter(|held| ***held == grid)
        .map_or_else(|| Arc::new(grid), Arc::clone)
}

/// The table's own algorithm (`Kind::Table`).
pub(super) fn table<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    f: &Frame,
    q: Q,
    cells: &mut Vec<Member>,
) -> LayoutOutput {
    let spacing = f.gap.width;
    let mut constraints = Constraints::default();
    let captions = {
        let schedule = view.schedule;
        let View { node, cx, stats, .. } = view;
        constraints_of(&mut node.children, cx, stats, schedule, &mut constraints);
        caption_min(&mut node.children, cx, stats, schedule) + f.pb.width
    };
    let columns = constraints.finish(spacing);
    let gaps = between(columns, spacing);
    let (grid_min, grid_max) = columns::grid_min_max(columns, f.pb.width + gaps);
    let (grid_min, grid_max) = (grid_min.max(captions), grid_max.max(captions));
    // The used width of the table (CSS Tables 3 §3.9.3): its own or its
    // parent's where fixed, else shrink-to-fit; within its min and max, and
    // never below the min-content width of its grid or a caption, whatever
    // it was given.
    let given = match f.w {
        Limit::Exact(v) => v,
        Limit::AtMost(v) => grid_max.min(v),
        Limit::Unbounded => grid_max,
        Limit::MinContent => grid_min,
    }
    .maybe_clamp(f.min.width, f.max.width)
    .max(f.pb.width);
    let used = given.max(grid_min);
    // A table that scrolls (`overflow-x` scroll, shadcn's `table-container`
    // and its `<table>` in one box) keeps the width it was given and scrolls
    // the rest; any other is as wide as it is used, as a CSS table is.
    // Its own size from its content: a fixed-point `Sum` site (D462 (3)d).
    let width = admit(if f.scroll { given } else { used }, Site::Sum);
    if q == Q::Width {
        return LayoutOutput::from_outer_size(Size { width, height: 0.0 });
    }
    let assignable = (used - f.pb.width - gaps).max(0.0);
    let mut sizes = Vec::new();
    columns::distribute(assignable, columns, true, &mut sizes);
    let mut located = Vec::new();
    columns::locations(columns, &sizes, spacing, &mut located);
    let grid = shared(&view.node.children, Grid::admitted(located));
    write_grids(&mut view.node.children, &grid);

    // The groups, top to bottom, each the width of the grid; a caption the
    // same less its margins, which never collapse. CSS gives a group and a
    // row no margins.
    let inner = (used - f.pb.width).max(0.0);
    gather(&view.node.children, false, f, cells);
    let parent = Size {
        width: Some(inner),
        height: None,
    };
    let left = f.border.left + f.padding.left;
    let mut y = f.border.top + f.padding.top;
    let mut first = true;
    for i in 0..cells.len() {
        let Some(c) = cells.get(i) else { break };
        if !c.in_line() {
            continue;
        }
        if !first {
            y += f.gap.height;
        }
        first = false;
        let margin = if view.node.children.get(i).is_some_and(is_caption) {
            c.margin
        } else {
            Rect::ZERO
        };
        let across = (inner - margin.left - margin.right).max(0.0);
        y += margin.top;
        let mut out = ask(view, i, (Limit::Exact(across), Limit::Unbounded), parent, Q::Both);
        let height = out.size.height;
        if q == Q::Layout {
            out = ask(view, i, (Limit::Exact(across), Limit::Exact(height)), parent, Q::Layout);
        }
        if let Some(c) = cells.get_mut(i) {
            c.keep(&mut out);
            c.pos = Point {
                x: left + margin.left,
                y,
            };
            c.size = Size { width: across, height };
        }
        y += height + margin.bottom;
    }
    let content = y - f.border.top - f.padding.top;
    let size = Size {
        width,
        height: outer(f.h, content, f.pb.height, f.min.height, f.max.height),
    };
    if q == Q::Both {
        return measured(size, cells);
    }
    finish(view, f, size, cells)
}

/// A row's own algorithm (`Kind::TableRow`): its cells on its table's grid.
pub(super) fn row<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    f: &Frame,
    q: Q,
    cells: &mut Vec<Member>,
) -> LayoutOutput {
    let grid = match grid_of(view.node) {
        Some(grid) => grid,
        None => Arc::new(alone(view)),
    };
    let width = match f.w {
        Limit::Exact(v) => v,
        _ => admit(
            (grid.width + f.pb.width).maybe_clamp(f.min.width, f.max.width),
            Site::Sum,
        ),
    };
    if q == Q::Width {
        return LayoutOutput::from_outer_size(Size { width, height: 0.0 });
    }
    gather(&view.node.children, true, f, cells);
    let inner_h = f.h.less(f.pb.height).known();
    let parent = Size {
        width: Some((width - f.pb.width).max(0.0)),
        height: inner_h,
    };
    // Each cell's place on the grid, and its height at its width.
    let mut column = 0_usize;
    let mut tallest = 0.0_f32;
    for i in 0..cells.len() {
        let Some(c) = cells.get(i) else { break };
        if !c.in_line() {
            continue;
        }
        let span = view.node.children.get(i).map_or(1, span_of);
        let (x, w) = grid.cell(column, span);
        column = column.saturating_add(span);
        let out = ask(view, i, (Limit::Exact(w), Limit::Unbounded), parent, Q::Both);
        tallest = tallest.max(out.size.height);
        if let Some(c) = cells.get_mut(i) {
            c.pos = Point {
                x: f.border.left + f.padding.left + x,
                y: f.border.top + f.padding.top,
            };
            c.size = Size {
                width: w,
                height: out.size.height,
            };
            c.baseline = out.baselines.first;
        }
    }
    let height = outer(f.h, tallest, f.pb.height, f.min.height, f.max.height);
    let size = Size { width, height };
    if q == Q::Both {
        return measured(size, cells);
    }
    // Every cell as tall as the row: its own alignment places its content.
    let row_h = (height - f.pb.height).max(0.0);
    for i in 0..cells.len() {
        let Some(c) = cells.get(i) else { break };
        if !c.in_line() {
            continue;
        }
        let w = c.size.width;
        let mut out = ask(view, i, (Limit::Exact(w), Limit::Exact(row_h)), parent, Q::Layout);
        if let Some(c) = cells.get_mut(i) {
            c.keep(&mut out);
            c.size = Size {
                width: w,
                height: row_h,
            };
        }
    }
    finish(view, f, size, cells)
}

/// A row outside a table: its cells side by side at their max-content
/// widths, as the grid a table of this one row would give it with room.
fn alone<S: NodeStyle, L: Measure>(view: &mut View<'_, S, L>) -> Grid {
    let mut constraints = Constraints::default();
    let schedule = view.schedule;
    let View { node, cx, stats, .. } = view;
    row_constraints(node, cx, stats, schedule, &mut constraints);
    let columns = constraints.finish(0.0);
    let sizes: Vec<f32> = columns.iter().map(|c| c.max).collect();
    let mut located = Vec::new();
    columns::locations(columns, &sizes, 0.0, &mut located);
    Grid::admitted(located)
}

#[cfg(test)]
mod tests {
    use super::super::super::domain::EXTENT;
    use super::Grid;

    #[test]
    fn a_span_covers_its_columns_and_the_spacing_between() {
        let grid = Grid::admitted(vec![(0.0, 10.0), (12.0, 20.0), (34.0, 30.0)]);
        assert_eq!(grid.width(), 64.0);
        assert_eq!(grid.cell(0, 1), (0.0, 10.0));
        assert_eq!(grid.cell(1, 2), (12.0, 52.0));
        assert_eq!(grid.cell(2, 9), (34.0, 30.0));
        assert_eq!(grid.cell(5, 1), (64.0, 0.0));
    }

    /// D468 A2 (class 63): a grid's lengths are admitted where it is made,
    /// so a column summed past the domain, or a NaN, never reaches a row.
    #[test]
    fn a_grid_admits_its_lengths() {
        let grid = Grid::admitted(vec![(0.0, f32::INFINITY), (f32::MAX, f32::NAN)]);
        for &(o, w) in &grid.columns {
            assert!(o.is_finite() && o.abs() <= EXTENT, "offset {o}");
            assert!(w.is_finite() && w.abs() <= EXTENT, "width {w}");
        }
        assert!(grid.width().is_finite() && grid.width() <= EXTENT);
    }
}
