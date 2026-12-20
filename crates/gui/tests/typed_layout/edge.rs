//! The D440 referee receives executed proposals and the generated description.
//! No cache masks, algorithm metadata or engine counters enter the judgement.
use super::{Css, Desc, Kind};
use taffy::LayoutInput;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Work {
    pub w: usize,
    pub q: usize,
}

pub(super) fn work(ran: &[LayoutInput]) -> Work {
    let mut widths = Vec::new();
    for p in ran {
        let limit = match (p.known_dimensions.width, p.available_space.width) {
            (Some(v), _) => (0, v.to_bits()),
            (_, taffy::AvailableSpace::Definite(v)) => (1, v.to_bits()),
            (_, taffy::AvailableSpace::MinContent) => (2, 0),
            (_, taffy::AvailableSpace::MaxContent) => (3, 0),
        };
        if !widths.contains(&limit) {
            widths.push(limit);
        }
    }
    Work {
        w: widths.len(),
        q: ran.len(),
    }
}

pub(super) fn fault(parent: Work, child: Work, (fixed, probes): (usize, usize)) -> Option<&'static str> {
    match (child.w > parent.w + fixed, child.q > parent.q + probes * parent.w + 1) {
        (true, true) => Some("E1+E2"),
        (true, false) => Some("E1"),
        (false, true) => Some("E2"),
        _ => None,
    }
}

pub(super) const FLEX_ROW: (usize, usize) = (1, 1);

/// The referee derives the row from the generated container, before
/// style resolution. Each pair is (constant widths, probes per width).
pub(super) fn terms(d: &Desc) -> (&'static str, (usize, usize)) {
    if d.children.is_empty() || d.hidden {
        return ("leaf", (0, 0));
    }
    if !d.css {
        return match d.kind {
            Some(Kind::Row) => ("row", (1, 1)),
            Some(Kind::Column) => ("column", (1, 1)),
            Some(Kind::Stack) => ("stack", (0, 0)),
            // The generators make no table: its terms are not derived, so
            // one reaching here is held to no extra work and reported.
            Some(Kind::Table | Kind::TableRows | Kind::TableRow) => ("table", (0, 0)),
            None => ("inline", (1, 1)),
        };
    }
    match d.css_kind {
        Css::Block | Css::FlowRoot => ("block", (1, 0)),
        Css::FlexRow => ("flex-row", FLEX_ROW),
        Css::RowWrap => ("row-wrap", FLEX_ROW),
        Css::FlexColumn => ("flex-column", (1, 2)),
        Css::ColumnWrap => ("column-wrap", (1, 2)),
        Css::Grid | Css::FrGrid | Css::AutoFrGrid | Css::FixedGrid => ("grid", (2, 2)),
    }
}

pub(super) fn counts(d: &Desc, p: LayoutInput) -> bool {
    p.run_mode != taffy::RunMode::ComputeSize
        || p.axis != taffy::RequestedAxis::Horizontal
        || (d.css && !d.children.is_empty() && d.css_kind == Css::ColumnWrap)
}
