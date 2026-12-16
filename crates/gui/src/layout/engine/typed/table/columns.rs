//! Column widths of an auto-layout table (CSS Tables 3 §3.9, "Computing
//! column measures" and "Distributing width to columns"), as pure functions of
//! the cells' widths: no node, no cache, no style. The engine driver
//! (`super`) measures each cell once for its min-content and max-content
//! width and hands the numbers here.
//!
//! The rules are Blink's (`references/chromium/third_party/blink/renderer/
//! core/layout/table/`): a cell's constraint from its content and its CSS
//! widths (`table_layout_algorithm_types.cc:121` CreateCellInlineConstraint),
//! cells of one column merged (`:236` CellInlineConstraint::Encompass,
//! `:260` Column::Encompass), spanning cells spread over their columns, the
//! shortest span first (`table_layout_utils.cc:88`
//! ApplyCellConstraintsToColumnConstraints, `:1010`
//! DistributeColspanCellToColumnsAuto), the grid's min and max
//! (`:1746` ComputeGridInlineMinMax), and the table's width shared out by the
//! four sizing guesses (`:466` DistributeInlineSizeToComputedInlineSizeAuto).
//!
//! Lengths are logical px in `f32`; Blink's are LayoutUnits (1/64 px) with
//! `MulDiv`. Each distribution gives what rounding left over to the last column
//! that took a share, as Blink does, so the sizes sum to the target exactly.
//! A percentage is 0–100, as in Blink.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "f32 layout arithmetic, as in the CSS algorithms beside it"
)]

use crate::convert::usize_to_f32;

/// One cell's widths as a column reads them (Blink `CellInlineConstraint`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CellWidths {
    /// Its min-content border-box width, raised to its `min-width`.
    pub min: f32,
    /// Its max-content border-box width, or its `width` when it has one,
    /// lowered to its `max-width`; never below `min`.
    pub max: f32,
    /// Its `width` as a percentage of the table (0–100).
    pub percent: Option<f32>,
    /// Whether it has a fixed `width`: its column then grows past its
    /// max-content width only when nothing else can (a "pixel column").
    pub constrained: bool,
}

impl CellWidths {
    /// A cell's widths from its content's min-content and max-content
    /// border-box widths and its style's border-box `width`, `min-width`,
    /// `max-width` (px, when they are lengths) and percentage `width`
    /// (`table_layout_algorithm_types.cc:173-212`).
    #[must_use]
    pub fn new(
        content_min: f32,
        content_max: f32,
        width: Option<f32>,
        min_width: Option<f32>,
        max_width: Option<f32>,
        percent: Option<f32>,
    ) -> Self {
        let mut min = content_min.max(min_width.unwrap_or(0.0));
        let mut max = width.unwrap_or(content_max);
        if let Some(cap) = max_width {
            max = max.min(cap);
            min = min.min(cap);
        }
        Self {
            min,
            max: min.max(max),
            percent: percent.filter(|p| *p > 0.0).map(|p| p.min(100.0)),
            constrained: width.is_some(),
        }
    }

    /// Merge `other`, a cell of the same column (`:236`): the larger min;
    /// a constrained cell's max wins over an unconstrained one's, which
    /// then counts only its min.
    fn encompass(&mut self, other: &Self) {
        self.min = self.min.max(other.min);
        if self.constrained == other.constrained {
            self.max = self.max.max(other.max);
        } else if self.constrained {
            self.max = self.max.max(other.min);
        } else {
            self.max = self.min.max(other.max);
        }
        self.constrained |= other.constrained;
        if other.percent > self.percent {
            self.percent = other.percent;
        }
    }
}

/// A column's constraint (Blink `TableTypes::Column`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    /// The width below which a cell starting in it overflows.
    pub min: f32,
    /// The width at which every cell starting in it fits on one line.
    pub max: f32,
    /// The largest percentage width of its cells (0–100).
    pub percent: Option<f32>,
    /// A cell of it has a fixed width.
    pub constrained: bool,
    /// No cell starts in it, only spanning cells cross it: it takes no
    /// share of the width and is merged into its neighbour (`:33`).
    pub mergeable: bool,
}

impl Default for Column {
    fn default() -> Self {
        Self {
            min: 0.0,
            max: 0.0,
            percent: None,
            constrained: false,
            mergeable: true,
        }
    }
}

impl Column {
    /// Its width when the table's assignable width is `basis`, for a
    /// percent column (`table_layout_algorithm_types.h:103`).
    fn percent_width(&self, basis: f32) -> f32 {
        self.min.max(self.percent.unwrap_or(0.0) * basis / 100.0)
    }

    fn encompass(&mut self, cell: &CellWidths, first: bool) {
        self.mergeable = false;
        if first {
            self.min = cell.min;
            self.max = cell.max;
        } else {
            self.min = self.min.max(cell.min);
            self.max = if self.constrained && !cell.constrained {
                self.max.max(cell.min)
            } else {
                self.max.max(cell.max)
            };
        }
        self.max = self.max.max(self.min);
        if cell.percent > self.percent {
            self.percent = cell.percent;
        }
        self.constrained |= cell.constrained;
    }
}

/// A cell spanning more than one column, by its first column.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spanning {
    start: usize,
    span: usize,
    widths: CellWidths,
}

/// The cells of a table gathered into column constraints. Its buffers are
/// kept on the table node and reused, so a steady relayout allocates
/// nothing once the table has run once.
#[derive(Clone, Debug, Default)]
pub struct Constraints {
    single: Vec<Option<CellWidths>>,
    spanning: Vec<Spanning>,
    columns: Vec<Column>,
    sizes: Vec<f32>,
}

impl Constraints {
    /// Forget the cells of the last run (keeping the buffers).
    pub fn clear(&mut self) {
        self.single.clear();
        self.spanning.clear();
        self.columns.clear();
        self.sizes.clear();
    }

    /// A cell starting in column `start` and spanning `span` columns
    /// (`table_layout_utils.cc:398` ComputeSectionInlineConstraints). An
    /// auto table grows by one column for a cell, whatever its span
    /// (`table_layout_utils.h:155` ComputeMaxColumn): a span past the last
    /// column is clipped to it.
    pub fn add(&mut self, start: usize, span: usize, widths: CellWidths) {
        let end = start.saturating_add(1);
        if self.single.len() < end {
            self.single.resize(end, None);
        }
        if span > 1 {
            self.spanning.push(Spanning { start, span, widths });
        } else if let Some(slot) = self.single.get_mut(start) {
            match slot {
                Some(merged) => merged.encompass(&widths),
                None => *slot = Some(widths),
            }
        }
    }

    /// The columns: single cells merged, then spanning cells spread over
    /// theirs, shortest first, ties by first column (`:88`), with `spacing`
    /// the border spacing between two columns.
    pub fn finish(&mut self, spacing: f32) -> &[Column] {
        self.columns.clear();
        self.columns.resize(self.single.len(), Column::default());
        for (column, cell) in self.columns.iter_mut().zip(&self.single) {
            if let Some(cell) = cell {
                column.encompass(cell, true);
            }
        }
        let count = self.columns.len();
        // A span clipped to one column is a cell of that column.
        for s in &mut self.spanning {
            s.span = s.span.min(count.saturating_sub(s.start));
            if s.span <= 1
                && let Some(column) = self.columns.get_mut(s.start)
            {
                let first = column.mergeable;
                column.encompass(&s.widths, first);
            }
        }
        self.spanning.retain(|s| s.span > 1);
        // Some column of every span takes a share (`:65`).
        for s in &self.spanning {
            if let Some(first) = self.columns.get_mut(s.start) {
                first.mergeable = false;
            }
        }
        self.spanning.sort_by_key(|s| (s.span, s.start));
        for s in &self.spanning {
            spread(s, spacing, &mut self.columns, &mut self.sizes);
        }
        // Percentages past 100 % are cut, earliest columns first (`:139`).
        let mut total = 0.0_f32;
        for column in &mut self.columns {
            if let Some(p) = column.percent {
                let p = p.min(100.0 - total).max(0.0);
                column.percent = Some(p);
                total += p;
            }
        }
        &self.columns
    }
}

/// Spread a spanning cell over its columns (`:1010`
/// DistributeColspanCellToColumnsAuto): its percentage over the columns
/// without one, by their max width; its min and its max each through the
/// width distribution, every column keeping at least what it had.
fn spread(s: &Spanning, spacing: f32, columns: &mut [Column], sizes: &mut Vec<f32>) {
    let end = s.start.saturating_add(s.span).min(columns.len());
    let Some(span) = columns.get_mut(s.start..end) else {
        return;
    };
    let shared = span.iter().filter(|c| !c.mergeable).count();
    let inner = spacing * usize_to_f32(shared.saturating_sub(1));
    let min = (s.widths.min - inner).max(0.0);
    let max = (s.widths.max - inner).max(0.0);
    if let Some(cell_percent) = s.widths.percent {
        let mut have = 0.0;
        let mut without = 0_usize;
        let mut without_max = 0.0;
        for c in span.iter().filter(|c| !c.mergeable) {
            match c.percent {
                Some(p) => have += p,
                None => {
                    without += 1;
                    without_max += c.max;
                }
            }
        }
        let surplus = cell_percent - have;
        if surplus > 0.0 && without > 0 {
            for c in span.iter_mut().filter(|c| !c.mergeable && c.percent.is_none()) {
                c.percent = Some(if without_max > 0.0 {
                    surplus * c.max / without_max
                } else {
                    surplus / usize_to_f32(without)
                });
            }
        }
    }
    distribute(min, span, true, sizes);
    for (c, size) in span.iter_mut().zip(sizes.iter()) {
        c.min = c.min.max(*size);
    }
    distribute(max, span, s.widths.constrained, sizes);
    for (c, size) in span.iter_mut().zip(sizes.iter()) {
        c.max = c.max.max(c.min).max(*size);
    }
}

/// The grid's min-content and max-content widths, `undistributable` (the
/// table's padding, border and border spacing) included (`:1746`
/// ComputeGridInlineMinMax, layout pass).
#[must_use]
pub fn grid_min_max(columns: &[Column], undistributable: f32) -> (f32, f32) {
    let mut min = 0.0_f32;
    let mut max = 0.0_f32;
    let mut percent_estimate = 0.0_f32;
    let mut non_percent_max = 0.0_f32;
    let mut percent_sum = 0.0_f32;
    for c in columns {
        min += c.min;
        max += c.max;
        match c.percent {
            Some(p) if p > 0.0 => {
                if c.max > 0.0 {
                    percent_estimate = percent_estimate.max(100.0 / p * c.max);
                }
                percent_sum += p;
            }
            _ => non_percent_max += c.max,
        }
    }
    let percent_sum = percent_sum.min(100.0);
    if percent_sum > 0.0 {
        if non_percent_max > 0.0 {
            // At 100 % the rest can never fit: as wide as a length may be
            // (Blink's kTableMaxInlineSize; ours is the layout extent).
            let from_percent = if percent_sum >= 100.0 {
                super::super::super::domain::EXTENT
            } else {
                100.0 / (100.0 - percent_sum) * non_percent_max
            };
            max = max.max(from_percent);
        }
        max = max.max(percent_estimate);
    }
    let max = max.max(min);
    (min + undistributable, max + undistributable)
}

/// Which of CSS Tables 3's sizing guesses first reaches the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Guess {
    Min,
    Percent,
    Specified,
    Max,
    AboveMax,
}

/// Share `target` among `columns` (`:466`
/// DistributeInlineSizeToComputedInlineSizeAuto), writing one size per
/// column into `out`: the smallest of the guesses min-content,
/// min-content-percentage, min-content-specified and max-content that
/// reaches the target is interpolated from the one below it, in proportion to
/// what each column grows between the two; past max-content, auto columns
/// grow by their max width, else fixed ones (when `constrained`), else
/// percent ones. A mergeable column gets 0. Never below the columns' min sum.
pub fn distribute(target: f32, columns: &[Column], constrained: bool, out: &mut Vec<f32>) {
    out.clear();
    out.resize(columns.len(), 0.0);
    let mut guess = [0.0_f32; 4];
    let mut increase = [0.0_f32; 4];
    let (mut percent_count, mut fixed_count, mut auto_count) = (0_usize, 0_usize, 0_usize);
    let (mut total_percent, mut auto_max, mut fixed_max) = (0.0_f32, 0.0_f32, 0.0_f32);
    for c in columns.iter().filter(|c| !c.mergeable) {
        if let Some(p) = c.percent {
            percent_count += 1;
            total_percent += p;
            let w = c.percent_width(target);
            guess[0] += c.min;
            guess[1] += w;
            guess[2] += w;
            guess[3] += w;
            increase[1] += w - c.min;
        } else if c.constrained {
            fixed_count += 1;
            fixed_max += c.max;
            guess[0] += c.min;
            guess[1] += c.min;
            guess[2] += c.max;
            guess[3] += c.max;
            increase[2] += c.max - c.min;
        } else {
            auto_count += 1;
            auto_max += c.max;
            guess[0] += c.min;
            guess[1] += c.min;
            guess[2] += c.min;
            guess[3] += c.max;
            increase[3] += c.max - c.min;
        }
    }
    let target = target.max(guess[0]);
    let start = match guess.iter().position(|g| *g >= target) {
        Some(0) => Guess::Min,
        Some(1) => Guess::Percent,
        Some(2) => Guess::Specified,
        Some(3) => Guess::Max,
        _ => Guess::AboveMax,
    };
    let mut share = Share::default();
    for (i, (size, c)) in out.iter_mut().zip(columns).enumerate() {
        if c.mergeable {
            continue;
        }
        *size = match start {
            Guess::Min => c.min,
            Guess::Percent => match c.percent {
                Some(_) => share.take(
                    i,
                    c.min,
                    target - guess[0],
                    c.percent_width(target) - c.min,
                    increase[1],
                    percent_count,
                ),
                None => c.min,
            },
            Guess::Specified => match (c.percent, c.constrained) {
                (Some(_), _) => c.percent_width(target),
                (None, true) => share.take(
                    i,
                    c.min,
                    target - guess[1],
                    c.max - c.min,
                    increase[2],
                    fixed_count,
                ),
                (None, false) => c.min,
            },
            Guess::Max => {
                // Equal to the max guess: every column at its max, with no
                // distribution math to round (Blink's `is_exact_match`).
                let exact = target == guess[3];
                match (c.percent, c.constrained || exact) {
                    (Some(_), _) => c.percent_width(target),
                    (None, true) => c.max,
                    (None, false) => share.take(
                        i,
                        c.min,
                        target - guess[2],
                        c.max - c.min,
                        increase[3],
                        auto_count,
                    ),
                }
            }
            Guess::AboveMax => {
                let extra = target - guess[3];
                if auto_count > 0 {
                    match (c.percent, c.constrained) {
                        (Some(_), _) => c.percent_width(target),
                        (None, true) => c.max,
                        (None, false) => share.take(i, c.max, extra, c.max, auto_max, auto_count),
                    }
                } else if fixed_count > 0 && constrained {
                    match c.percent {
                        Some(_) => c.percent_width(target),
                        None => share.take(i, c.max, extra, c.max, fixed_max, fixed_count),
                    }
                } else if let Some(p) = c.percent {
                    share.take(i, c.percent_width(target), extra, p, total_percent, percent_count)
                } else {
                    // Fixed columns of an unconstrained span past their max:
                    // they keep their max (`:722`, no branch taken).
                    c.max
                }
            }
        };
    }
    share.settle(out);
}

/// One distribution's running remainder: each share is `extra * weight /
/// total` (or an equal part when the total is 0), and what rounding leaves
/// goes to the last column that took one.
#[derive(Default)]
struct Share {
    given: f32,
    extra: f32,
    last: Option<usize>,
}

impl Share {
    /// Column `i`'s size: `base` plus its share of `extra`, by `weight` of
    /// `total` (an equal part of `count` when `total` is 0).
    fn take(&mut self, i: usize, base: f32, extra: f32, weight: f32, total: f32, count: usize) -> f32 {
        let delta = if total > 0.0 {
            extra * weight / total
        } else {
            extra / usize_to_f32(count.max(1))
        };
        self.extra = extra;
        self.given += delta;
        self.last = Some(i);
        base + delta
    }

    fn settle(self, out: &mut [f32]) {
        if let Some(last) = self.last
            && let Some(size) = out.get_mut(last)
        {
            *size += self.extra - self.given;
        }
    }
}

/// Each column's offset and width from the start of the first, with
/// `spacing` between two that take room (`table_layout_algorithm.cc:292`
/// ComputeLocationsFromColumns): a mergeable column of no width takes none.
pub fn locations(columns: &[Column], sizes: &[f32], spacing: f32, out: &mut Vec<(f32, f32)>) {
    out.clear();
    let mut offset = 0.0_f32;
    let mut first = true;
    for (c, size) in columns.iter().zip(sizes) {
        if c.mergeable && *size == 0.0 {
            out.push((offset, 0.0));
            continue;
        }
        if !first {
            offset += spacing;
        }
        first = false;
        out.push((offset, *size));
        offset += size;
    }
}

#[cfg(test)]
mod tests;
