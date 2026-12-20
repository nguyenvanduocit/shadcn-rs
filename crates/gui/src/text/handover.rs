//! What a layout pool thread shaped, handed to the text system that paints
//! (ADR-0014 "Text in the pool", amended by D491).
//!
//! A pool thread measures text with its own [`TextSystem`]; paint draws
//! with the UI thread's. At the end of a pass the pool's pieces move,
//! whole, into the UI thread's system: paint finds each by its hash and
//! draws it as layout measured it, shaping nothing again, and the pool
//! keeps none past the pass, so no piece is held twice.
//!
//! A piece moves as it is. Its hash is the same in every system (a fixed
//! hasher over its text and [`super::ShapeKey`]), every system shapes from
//! the one process-wide font collection, and a [`super::Shaped`] names no
//! interned face or coordinate set: those ids are given as a piece is
//! drawn, by the system that draws it (`Fonts::face`, `Fonts::axes`), so
//! nothing in it needs translating.

use super::{Map, Shaped, TextSystem};

/// The pieces a pool thread shaped in a pass ([`TextSystem::hand_over`]).
pub(crate) struct Handed(Map<u64, Shaped>);

impl TextSystem {
    /// A pool thread's pass ends: the pieces it shaped, detached for the
    /// UI thread's system ([`Self::adopt`]), and the rest it kept for the
    /// pass, forgotten as [`Self::forget_shaped`] forgets it (the caller
    /// frees both after unlocking its idle slot).
    pub(crate) fn hand_over(&mut self) -> (Handed, impl Sized + use<>) {
        let shaped = std::mem::take(&mut self.shaped);
        (Handed(shaped), self.forget_shaped())
    }

    /// Keep the pieces `handed` holds that this system lacks, used this
    /// frame, so the paint of this frame finds them; one it holds already
    /// stays as it is. A cold frame takes none: it reads and warms no live
    /// cache, and the pool lays out no cold frame.
    pub(crate) fn adopt(&mut self, handed: Handed) {
        if crate::engine::is_cold() {
            return;
        }
        let frame = self.frame;
        for (hash, mut s) in handed.0 {
            if let std::collections::hash_map::Entry::Vacant(free) = self.shaped.entry(hash) {
                s.used = frame;
                free.insert(s);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::compositor::Commit;
    use crate::element::{IntoElement, div, text};
    use crate::layout::{LayoutTree, Schedule, UiState};
    use crate::paint::Painter;
    use crate::prelude::*;
    use crate::text::TextSystem;
    use crate::{Color, Motion};

    /// Rows as cove's project page has them: a name, a long command line
    /// cut with an ellipsis, three numbers.
    fn rows(len: usize) -> crate::Element {
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(1200.0)
            .children((0..40_usize).map(|i| {
                let args: String = format!("{i} -c source /Users/x/.claude/snapshot-zsh.sh && eval 'cargo build' ")
                    .chars()
                    .cycle()
                    .take(len)
                    .collect();
                div()
                    .display(Display::Flex)
                    .height(28.0)
                    .min_width(0.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .overflow(Overflow::Hidden)
                            .child(text("zsh").truncate(true).min_width(0.0).flex_shrink(0.0))
                            .child(text(args).truncate(true).min_width(0.0)),
                    )
                    .child(text(format!("{i}%")).width(48.0).flex_shrink(0.0).nowrap(true))
                    .child(text("2 MB").width(66.0).flex_shrink(0.0).nowrap(true))
            }))
            .into_element()
    }

    /// Paint after a layout the pool ran shapes nothing: every piece the
    /// pool shaped is the UI thread's when the pass ends, cut and all. The
    /// pool is the process's: a test running beside this one whose pass
    /// ends first may take this pass's pieces, so an attempt is tried again.
    #[test]
    fn paint_after_a_pooled_layout_shapes_nothing_the_pool_shaped() {
        if crate::layout::engine::pool().current_num_threads() < 2 {
            return;
        }
        let attempt = |len: usize| {
            let mut tree = LayoutTree::with_schedule(Schedule {
                parallel: true,
                reverse: false,
            });
            let mut ts = TextSystem::new();
            tree.layout(
                &rows(len),
                1200.0,
                1200.0,
                &UiState::default(),
                &mut Motion::default(),
                &mut ts,
            );
            ts.take_shaped();
            let mut commit = Commit::default();
            Painter::default().record(
                tree.frame(),
                &mut ts,
                (1200, 1200),
                1.0,
                Color::WHITE,
                true,
                &mut commit,
            );
            (tree.stats().jobs, ts.take_shaped())
        };
        for len in [40, 1500] {
            let tries: Vec<_> = (0..8).map(|_| attempt(len)).collect();
            assert!(
                tries.iter().any(|&(jobs, shaped)| jobs > 0 && shaped == 0),
                "(pool jobs, pieces paint shaped) at len {len}: {tries:?}"
            );
        }
    }
}
