//! The handles a finger moves the two ends of a selection by (ADR-0059): a
//! line as tall as the text's with a knob, above it at the first end and below
//! it at the last, as UIKit has them. Pure, and the same for an input and for
//! text in an area.

use crate::color::Color;
use crate::geometry::Bounds;

/// How wide its line is, and how far across its knob, as UIKit draws them.
const LINE: f32 = 2.0;
const KNOB: f32 = 14.0;

/// The least a finger is given to take hold of, either way (Apple's own
/// guidelines for touch).
const TARGET: f32 = 44.0;

/// How far beside the knob a tap is still one on it.
const NEAR: f32 = 10.0;

/// The end of a selection, in reading order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    First,
    Last,
}

/// A handle as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Handle {
    pub(crate) end: End,
    /// Its end's place in the text: no width, the height of the text's line.
    pub(crate) at: Bounds,
    pub(crate) color: Color,
}

/// The line of a handle at `at`.
pub(crate) fn line(at: Bounds) -> Bounds {
    Bounds {
        x: at.x - LINE / 2.0,
        width: LINE,
        ..at
    }
}

/// The knob of the handle of `end` at `at`.
pub(crate) fn knob(end: End, at: Bounds) -> Bounds {
    Bounds {
        x: at.x - KNOB / 2.0,
        y: match end {
            End::First => at.y - KNOB,
            End::Last => at.bottom(),
        },
        width: KNOB,
        height: KNOB,
    }
}

/// What a selection within `bounds` covers with its handles: the bar is put
/// beside that.
pub(crate) fn with_knobs(bounds: Bounds) -> Bounds {
    Bounds {
        y: bounds.y - KNOB,
        height: bounds.height + KNOB * 2.0,
        ..bounds
    }
}

/// How far `point` is from the middle of the handle of `end` at `at`, when a
/// finger that goes down there may take hold of it.
pub(crate) fn takes(end: End, at: Bounds, point: (f32, f32)) -> Option<f32> {
    let whole = line(at).union(&knob(end, at));
    let middle = (whole.x + whole.width / 2.0, whole.y + whole.height / 2.0);
    let (dx, dy) = (point.0 - middle.0, point.1 - middle.1);
    let within = dx.abs() <= whole.width.max(TARGET) / 2.0 && dy.abs() <= whole.height.max(TARGET) / 2.0;
    within.then(|| dx.hypot(dy))
}

/// Whether a tap at `point` is one on the knob, and not on the text beside it.
pub(crate) fn tapped(end: End, at: Bounds, point: (f32, f32)) -> bool {
    let knob = knob(end, at);
    let beside = match end {
        End::First => point.1 < at.y,
        End::Last => point.1 > at.bottom(),
    };
    beside && knob.outset(NEAR).contains(point.0, point.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Bounds = Bounds {
        x: 100.0,
        y: 50.0,
        width: 0.0,
        height: 20.0,
    };

    #[test]
    fn a_finger_takes_the_nearer_of_two_handles_and_none_far_off() {
        // One letter selected: both are under the finger.
        let last = Bounds { x: 108.0, ..AT };
        let nearer = |point| {
            let first = takes(End::First, AT, point).expect("in reach");
            let second = takes(End::Last, last, point).expect("in reach");
            if first < second { End::First } else { End::Last }
        };
        assert_eq!(nearer((104.0, 50.0)), End::First);
        assert_eq!(nearer((104.0, 70.0)), End::Last);
        assert_eq!(takes(End::First, AT, (130.0, 60.0)), None);
        assert_eq!(takes(End::First, AT, (100.0, 90.0)), None);
    }

    #[test]
    fn a_tap_on_the_text_beside_a_knob_is_the_texts() {
        assert!(tapped(End::Last, AT, (104.0, 76.0)));
        assert!(!tapped(End::Last, AT, (104.0, 62.0)));
        assert!(tapped(End::First, AT, (104.0, 44.0)));
        assert!(!tapped(End::First, AT, (104.0, 52.0)));
    }
}
