//! Resolution of CSS sizing keywords for the ported containers.

use taffy::{AvailableSpace, CompactLength, Dimension};

/// What a sizing keyword resolves to (Taffy's `SizingKeywordResolution`).
pub(super) enum Keyword {
    /// Measure the box under this constraint.
    Measure(AvailableSpace),
    /// This size exactly.
    Exact(f32),
}

/// Taffy's `resolve_sizing_keyword`.
pub(super) fn keyword(
    style: Dimension,
    stretch_size: Option<f32>,
    percent_basis: Option<f32>,
    calc: impl Fn(*const (), f32) -> f32,
) -> Option<Keyword> {
    match style.tag() {
        CompactLength::MIN_CONTENT_TAG => Some(Keyword::Measure(AvailableSpace::MinContent)),
        CompactLength::MAX_CONTENT_TAG => Some(Keyword::Measure(AvailableSpace::MaxContent)),
        CompactLength::FIT_CONTENT_PX_TAG => Some(Keyword::Measure(AvailableSpace::Definite(style.value()))),
        CompactLength::FIT_CONTENT_PERCENT_TAG => {
            percent_basis.map(|basis| Keyword::Measure(AvailableSpace::Definite(basis * style.value())))
        }
        CompactLength::FIT_CONTENT_KEYWORD_TAG => {
            stretch_size.map(|size| Keyword::Measure(AvailableSpace::Definite(size)))
        }
        _ if style.is_fit_content_calc() => {
            percent_basis.map(|basis| Keyword::Measure(AvailableSpace::Definite(calc(style.calc_value(), basis))))
        }
        CompactLength::STRETCH_TAG => stretch_size.map(Keyword::Exact),
        _ => None,
    }
}
