//! ADR-0055 referees. The adapter supplies proposals and fresh answers.
use super::{Css, Desc};
use taffy::{LayoutInput, LayoutOutput, RunMode};

/// Count proposal-introducing ancestors from the generated styles. A
/// fixed box terminates the path even when its parent is a grid.
pub(super) fn bounds(d: &Desc, ancestors: usize, out: &mut Vec<usize>) {
    walk(d, ancestors, 0, out);
}

fn walk(d: &Desc, inline: usize, block: usize, out: &mut Vec<usize>) {
    let e = inline + if block != 0 && reads_block(d) { block } else { 0 };
    out.push(2 + 2 * e);
    let fixed = d.size.is_some() && !d.auto_height && d.percent_height.is_none();
    let grid = d.css && matches!(d.css_kind, Css::Grid | Css::FrGrid | Css::AutoFrGrid);
    let new_width =
        d.css && !d.hidden && (d.css_kind == Css::ColumnWrap || grid && d.children.iter().any(depends_on_block));
    let new_height =
        d.css && !d.hidden && (d.ratio.is_some() || d.baseline && matches!(d.css_kind, Css::FlexRow | Css::RowWrap));
    let next = if fixed {
        (0, 0)
    } else {
        (
            inline + usize::from(new_width),
            block + usize::from(new_height && !new_width),
        )
    };
    for child in &d.children {
        walk(child, next.0, next.1, out);
    }
}

// A typed container's line can depend on an offset, its children's
// percentage sizes, or a slot distributing remaining height.
fn reads_block(d: &Desc) -> bool {
    use super::{Align, Justify, Kind, Slot};
    if d.percent_height.is_some() || d.max_height_percent.is_some() {
        return true;
    }
    if d.hidden {
        return false;
    }
    if d.children.is_empty() {
        return d.tall && d.text.is_some() || d.ratio.is_some();
    }
    if d.css {
        return true;
    }
    if d.kind == Some(Kind::Column) && (d.reverse || !matches!(d.justify, Justify::Start)) {
        return true;
    }
    d.children.iter().any(|c| {
        if reads_width_from_height(c) {
            return true;
        }
        if c.hidden || matches!(c.item.slot, Slot::Overlay(_)) {
            return false;
        }
        if c.percent_height.is_some() || c.max_height_percent.is_some() || c.ratio.is_some() {
            return true;
        }
        match d.kind {
            Some(Kind::Column) => matches!(c.item.slot, Slot::Fill(_) | Slot::Fit(_) | Slot::Spacer),
            Some(Kind::Stack) => {
                matches!(c.item.slot, Slot::Matching)
                    || matches!(c.item.slot,Slot::Child(p) if matches!(p.y,Align::Center|Align::End))
            }
            Some(Kind::Row) => match c.item.align.unwrap_or(d.align) {
                Align::Start => false,
                Align::Stretch => !c.children.is_empty() && reads_block(c),
                _ => true,
            },
            None => false,
        }
    })
}

fn reads_width_from_height(d: &Desc) -> bool {
    if d.hidden {
        return false;
    }
    if d.children.is_empty() {
        return d.size.is_none() && (d.ratio.is_some() || d.tall && d.text.is_some());
    }
    if d.css {
        return d.css_kind == Css::ColumnWrap
            || d.ratio.is_some()
            || d.children
                .iter()
                .any(|c| !c.hidden && (c.ratio.is_some() || c.tall && c.text.is_some() || reads_width_from_height(c)));
    }
    d.children.iter().any(reads_width_from_height)
}

fn depends_on_block(d: &Desc) -> bool {
    if d.size.is_some() && !d.auto_height && d.percent_height.is_none() {
        return false;
    }
    d.tall && d.text.is_some()
        || d.ratio.is_some()
        || !d.hidden && d.css && d.css_kind == Css::ColumnWrap
        || d.children.iter().any(depends_on_block)
}

#[derive(Default, Debug)]
pub(super) struct Findings {
    pub merges: usize,
    pub first_unequal: Option<(LayoutInput, LayoutInput)>,
    pub intrinsic_measures: usize,
    pub splits: usize,
    pub split_reads: Vec<&'static str>,
    pub repeats: usize,
    pub layouts: usize,
    pub measures: usize,
}

pub(super) struct Cold {
    pub output: LayoutOutput,
    pub boxes: Vec<u32>,
}

/// Keep both lines in the equality used for hits and for equal splits.
type Requested = ([Option<u32>; 4], Option<([taffy::CollapsibleMarginSet; 2], bool)>);

fn requested(
    raw: LayoutInput,
    size: [u32; 2],
    lines: [Option<u32>; 2],
    margins: [taffy::CollapsibleMarginSet; 2],
    through: bool,
) -> Requested {
    use taffy::RequestedAxis::{Horizontal, Vertical};
    match (raw.run_mode, raw.axis) {
        (RunMode::ComputeSize, Horizontal) => ([Some(size[0]), None, None, None], None),
        (RunMode::ComputeSize, Vertical) => ([None, Some(size[1]), None, None], None),
        _ => (
            [Some(size[0]), Some(size[1]), lines[0], lines[1]],
            Some((margins, through)),
        ),
    }
}

pub(super) fn inspect(events: &[super::Question], cold: impl Fn(LayoutInput) -> Cold) -> Findings {
    let mut result = Findings::default();
    let mut runs: Vec<(&super::Question, Requested, Vec<u32>)> = Vec::new();
    for q in events {
        let answer = cold(q.raw);
        let size = [answer.output.size.width, answer.output.size.height].map(f32::to_bits);
        let lines = answer.output.baselines;
        let expected = requested(
            q.raw,
            size,
            [lines.first.map(f32::to_bits), lines.last.map(f32::to_bits)],
            [answer.output.top_margin, answer.output.bottom_margin],
            answer.output.margins_can_collapse_through,
        );
        if requested(
            q.raw,
            q.answer.size,
            q.answer.baselines,
            q.answer.margins,
            q.answer.through,
        ) != expected
            || q.boxes != answer.boxes
        {
            result.merges += 1;
            result.first_unequal.get_or_insert((q.source, q.raw));
        }
        if !q.ran {
            continue;
        }
        result.layouts += usize::from(q.raw.run_mode == RunMode::PerformLayout);
        if runs
            .iter()
            .any(|(p, _, _)| p.same_measure(q) || super::same_request(&p.raw, &q.raw))
        {
            result.repeats += 1;
            continue;
        }
        result.measures += usize::from(q.kind() == super::QuestionKind::Measure);
        result.intrinsic_measures += usize::from(q.kind() == super::QuestionKind::Measure && q.intrinsic_origin);
        // Two actual executions of different proposals returning equal
        // requested fields are candidates for a smaller key.
        for (p, size, boxes) in &runs {
            if p.raw.run_mode == q.raw.run_mode
                && p.raw.axis == q.raw.axis
                && *size == expected
                && *boxes == answer.boxes
            {
                result.splits += 1;
                result.split_reads.push(q.split_read(p));
            }
        }
        runs.push((q, expected, answer.boxes));
    }
    result
}

/// Least-squares coefficient with a free intercept.
pub(super) fn slope(points: &[(f64, f64)]) -> f64 {
    let n = points.len() as f64;
    let x = points.iter().map(|p| p.0).sum::<f64>() / n;
    let y = points.iter().map(|p| p.1).sum::<f64>() / n;
    points.iter().map(|p| (p.0 - x) * (p.1 - y)).sum::<f64>() / points.iter().map(|p| (p.0 - x).powi(2)).sum::<f64>()
}

/// Fit total work to node count, then fit each interval's marginal
/// work per node to depth. Differencing removes fixed root costs.
pub(super) fn complexity(samples: &[(usize, u32, usize)]) -> (f64, f64, f64) {
    let total: Vec<_> = samples.iter().map(|&(_, n, w)| (f64::from(n), w as f64)).collect();
    let marginal: Vec<_> = samples
        .windows(2)
        .map(|w| {
            let (d, n, c) = w[0];
            let (d2, n2, c2) = w[1];
            ((d + d2) as f64 / 2.0, (c2 as f64 - c as f64) / f64::from(n2 - n))
        })
        .collect();
    // A counter resolves one request. An affine workload within one
    // request of each observation has a slope in every pair's interval.
    let mut lower = f64::NEG_INFINITY;
    let mut upper = f64::INFINITY;
    let mut intercepts = Vec::new();
    for (i, &(x, y)) in total.iter().enumerate() {
        for &(x2, y2) in &total[i + 1..] {
            let dx = x2 - x;
            lower = lower.max((y2 - y - 2.0) / dx);
            upper = upper.min((y2 - y + 2.0) / dx);
            intercepts.push(y - x * (y2 - y) / dx);
        }
    }
    if lower <= upper {
        return (slope(&total), 0.0, 0.0);
    }
    intercepts.sort_by(f64::total_cmp);
    let mid = intercepts.len() / 2;
    let fixed = (intercepts[mid] + intercepts[(intercepts.len() - 1) / 2]) / 2.0;
    let per_node: Vec<_> = samples
        .iter()
        .map(|&(d, n, w)| (d as f64, (w as f64 - fixed) / f64::from(n)))
        .collect();
    (slope(&total), slope(&per_node), slope(&marginal))
}
