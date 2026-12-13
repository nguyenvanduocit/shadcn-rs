//! Main-axis sizing shared by flex item construction and the single-line row (D438).

use super::axes::rect_add;
use taffy::{BoxSizing, MaybeMath, Overflow, Rect, Size};

/// The caller resolves lengths and owns all child questions. These
/// functions see only the resulting values, in border-box coordinates.
#[inline]
pub(super) fn adjustment(sizing: BoxSizing, padding: Rect<f32>, border: Rect<f32>) -> Size<f32> {
    if sizing == BoxSizing::ContentBox {
        rect_add(padding, border).sum_axes()
    } else {
        Size::ZERO
    }
}

/// CSS Flexbox §9.2. An auto basis uses the already adjusted preferred
/// size. An indefinite percentage still requires a content answer.
#[inline]
pub(super) fn adjusted_basis(
    resolved: Option<f32>,
    adjustment: f32,
    auto: bool,
    preferred: Option<f32>,
) -> Option<f32> {
    resolved.maybe_add(adjustment).or(preferred.filter(|_| auto))
}

/// Floor the inner basis at zero. Preserve Taffy's addition order here:
/// sum padding and border separately, unlike the edge-wise minimum floor.
#[inline]
pub(super) fn flex_basis(answer: f32, padding: f32, border: f32) -> (f32, f32) {
    let inset = padding + border;
    let basis = answer.max(inset);
    (basis, basis - inset)
}

/// CSS Flexbox §4.5. Only a remaining auto minimum needs a content probe.
#[inline]
pub(super) fn minimum(min: Option<f32>, overflow: Overflow) -> Option<f32> {
    min.or(overflow.is_scroll_container().then_some(0.0))
}

#[inline]
pub(super) fn resolved_minimum(
    minimum: Option<f32>,
    content: f32,
    preferred: Option<f32>,
    maximum: Option<f32>,
    floor: f32,
) -> f32 {
    minimum.unwrap_or_else(|| content.maybe_min(preferred).maybe_min(maximum).max(floor))
}

/// CSS Flexbox §9.2 step 3. Transferred limits apply to the hypothetical
/// size. The original basis is retained for distributing free space.
#[inline]
pub(super) fn hypothetical(
    basis: f32,
    minimum: f32,
    min_limit: Option<f32>,
    max_limit: Option<f32>,
    floor: f32,
    margin: f32,
    #[cfg(any(test, feature = "testing"))] variant: super::TraceVariant,
) -> (f32, f32) {
    #[cfg(any(test, feature = "testing"))]
    let max_limit = max_limit.filter(|_| variant != super::TraceVariant::UnclampedFlexItem);
    let lower = minimum.maybe_max(min_limit).max(floor);
    let inner = basis.maybe_clamp(Some(lower), max_limit);
    (inner, inner + margin)
}

/// CSS Flexbox §9.3. Inputs for one item's contribution when the
/// container's main size is indefinite. The caller owns the probe if
/// the item's limits and preferred size leave the answer open.
pub(super) struct Contribution {
    pub row: bool,
    pub basis: f32,
    pub preferred: Option<f32>,
    pub min: Option<f32>,
    pub max: Option<f32>,
    pub margin: f32,
}

impl Contribution {
    #[inline]
    pub(super) fn definite(&self, minimum: f32, shrink: f32, grow: f32, scroll: bool, inset: f32) -> Option<f32> {
        let basis = Some(self.basis).maybe_max(self.preferred.filter(|_| self.row));
        let lower = basis.filter(|_| shrink == 0.0);
        let upper = basis.filter(|_| grow == 0.0);
        let min = self.min.maybe_max(lower).or(lower).unwrap_or(minimum).max(minimum);
        let max = self.max.maybe_min(upper).or(upper).unwrap_or(f32::INFINITY);
        match self.preferred {
            Some(pref) if max <= min || max <= pref => Some(pref.min(max).max(min) + self.margin),
            _ if max <= min => Some(min + self.margin),
            _ if scroll => Some(self.basis + self.margin),
            Some(pref) => Some(self.clamp(pref.max(inset))),
            None => None,
        }
    }

    #[inline]
    pub(super) fn clamp(&self, size: f32) -> f32 {
        let inner = if self.row { size } else { size.max(self.basis) };
        (inner + self.margin).maybe_clamp(self.min, self.max)
    }
}

#[inline]
pub(super) fn line_length(basis: f32, min: Option<f32>, margin: f32, floor: f32) -> f32 {
    (basis.maybe_max(min) + margin).max(floor)
}

#[inline]
pub(super) fn clamp_target(target: f32, minimum: f32, maximum: Option<f32>) -> f32 {
    target.maybe_clamp(Some(minimum), maximum).max(0.0)
}

/// Convert the item's content contribution to its flex fraction and back
/// in the same float order for both layout paths. A zero inner basis
/// cannot shrink, even when the content contribution is smaller.
#[inline]
pub(super) fn content_main_size(contribution: f32, margin: f32, basis: f32, inner: f32, grow: f32, shrink: f32) -> f32 {
    let diff = contribution - margin - basis;
    let grow = grow.max(1.);
    let scaled = shrink.max(1.) * inner;
    let fraction = if diff > 0. {
        diff / grow
    } else if diff < 0. && scaled != 0. {
        diff / scaled
    } else {
        0.
    };
    let delta = if fraction > 0. {
        grow * fraction
    } else if fraction < 0. {
        scaled * fraction
    } else {
        0.
    };
    basis + delta + margin
}
