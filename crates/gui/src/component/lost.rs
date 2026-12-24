//! State lost with a redrawn view (ADR-0026, "Which view, and what it
//! shows").
//!
//! [`super::redraw`] throws its view away whenever its value changes, and
//! what the engine keeps for the old one goes with it: a scroll offset, the
//! focus, a drag. That is right for a label and wrong for a list, and it
//! shows only once a person has scrolled. So a `redraw`'s commit tells which
//! view it replaced ([`replaced`]), whether it goes at once or plays an exit,
//! and the window's layout reads what that view held in the frame that last
//! showed it ([`Losses::note`]).
//!
//! What the app made outside the view is not lost with it: a scroll handle
//! made above it keeps its offset, and a focus the new view takes up again
//! is where it was once the frame is laid out ([`Losses::settle`]).
//!
//! Only a `redraw` is held to it. A [`super::dynamic_view`] or a
//! [`super::keyed`] whose choice changed shows another view: a page left, a
//! session switched, whose state is meant to go.

use std::cell::RefCell;
use std::fmt;
use std::panic::Location;

use crate::focus::FocusId;
use crate::layout::Frame;
use crate::reactive::{OwnerId, Scope};

/// State a [`super::redraw`] threw away with the view it replaced. Show the
/// data with [`super::keyed`] or [`super::each`], which keep their views.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LostState {
    /// Where the `redraw` was made.
    pub site: &'static Location<'static>,
    /// A container in it was scrolled, its offset kept by the engine or by a
    /// handle made in the view.
    pub scrolled: bool,
    /// It held the keyboard focus, which did not stay where it was.
    pub focused: bool,
    /// A drag, or a touch it takes itself, was under way in it.
    pub dragged: bool,
}

impl fmt::Display for LostState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`redraw` at {} started its view again and lost", self.site)?;
        let lost = [
            (self.scrolled, "its scroll offset"),
            (self.focused, "the focus"),
            (self.dragged, "a drag"),
        ];
        for (n, (_, what)) in lost.iter().filter(|(held, _)| *held).enumerate() {
            write!(f, "{} {what}", if n == 0 { "" } else { "," })?;
        }
        write!(f, "; show the data with `keyed` or `each`, which keep the view")
    }
}

/// A view a [`super::redraw`] replaced: where the `redraw` was made, and the
/// scope the view ran in.
pub(crate) struct Replaced {
    site: &'static Location<'static>,
    view: OwnerId,
}

crate::engine::parts_whole!(Replaced);

/// How many losses are kept for a frame's report.
const KEPT: usize = 64;

crate::engine::engine_local! {
    /// The views replaced since the last [`take_replaced`].
    [Fresh] static REPLACED: RefCell<Vec<Replaced>> = const { RefCell::new(Vec::new()) };
}

/// The `redraw` made at `site` replaces the view that ran in `view`. Kept
/// only in a window's resolve, whose layout takes it.
pub(super) fn replaced(site: &'static Location<'static>, view: Scope) {
    if super::LEAVING.with(|leaving| leaving.borrow().is_some()) {
        REPLACED.with_borrow_mut(|all| {
            all.push(Replaced {
                site,
                view: view.id().owner_id(),
            });
        });
    }
}

/// The views replaced since the last call: a window's layout asks before its
/// resolve, to let go of what others left, and right after it, for its own.
pub(crate) fn take_replaced() -> Vec<Replaced> {
    REPLACED.with_borrow_mut(std::mem::take)
}

/// A replaced view that held something, until the frame is laid out.
struct Pending {
    lost: LostState,
    /// The focus it held.
    focus: Option<FocusId>,
}

/// What one window's redraws lost since its last frame report.
#[derive(Default)]
pub(crate) struct Losses {
    pending: Vec<Pending>,
    lost: Vec<LostState>,
}

impl Losses {
    /// Note what the views of `replaced` hold in `frame`, the last that
    /// shows them, before anything of theirs is let go. `dragged`: whether a
    /// drag is held by a node of the owners its argument picks.
    pub(crate) fn note(
        &mut self,
        replaced: Vec<Replaced>,
        frame: &Frame,
        dragged: impl Fn(&dyn Fn(OwnerId) -> bool) -> bool,
    ) {
        if replaced.is_empty() {
            return;
        }
        // What is held in the frame is found once, then asked of each view.
        let scrolled: Vec<Scrolled> = frame.entries().filter_map(|(i, _)| Scrolled::of(frame, i)).collect();
        let focused = crate::focus::focused_now().and_then(|id| {
            let i = crate::focus::node_of(frame, id)?;
            Some((id, crate::interact::owner_of(frame, i)?))
        });
        for Replaced { site, view } in replaced {
            let of_view = |owner: OwnerId| within(owner, view);
            let lost = LostState {
                site,
                scrolled: scrolled
                    .iter()
                    .any(|s| of_view(s.shown_by) && s.kept_by.is_none_or(of_view)),
                focused: false,
                dragged: dragged(&of_view),
            };
            let focus = focused.and_then(|(id, owner)| of_view(owner).then_some(id));
            if (lost.scrolled || lost.dragged || focus.is_some()) && self.pending.len() < KEPT {
                self.pending.push(Pending { lost, focus });
            }
        }
    }

    /// The window is laid out: a focus noted is lost unless it is still
    /// where it was.
    pub(crate) fn settle(&mut self) {
        for Pending { mut lost, focus } in self.pending.drain(..) {
            lost.focused = focus.is_some_and(|id| crate::focus::focused_now() != Some(id));
            if (lost.scrolled || lost.focused || lost.dragged) && self.lost.len() < KEPT {
                self.lost.push(lost);
            }
        }
    }

    /// The losses since the last call, for the frame's report.
    pub(crate) fn take(&mut self) -> Vec<LostState> {
        std::mem::take(&mut self.lost)
    }
}

/// A container scrolled away from where it opens.
struct Scrolled {
    /// What made its node.
    shown_by: OwnerId,
    /// What made the handle that keeps its offset; `None` when the engine
    /// keeps it, by the node.
    kept_by: Option<OwnerId>,
}

impl Scrolled {
    /// Node `i` of `frame`, if it is one whose offset can go with a view: a
    /// text field keeps its own, and a handle made outside any scope lives
    /// until it is disposed.
    fn of(frame: &Frame, i: usize) -> Option<Self> {
        if !crate::interact::scrolled_away(frame, i) {
            return None;
        }
        let behaviour = frame.behaviour(i);
        if behaviour.is_some_and(|b| b.field.is_some()) {
            return None;
        }
        let kept_by = match behaviour.and_then(|b| b.scroll) {
            Some(handle) => Some(handle.made_in()?),
            None => None,
        };
        Some(Self {
            shown_by: crate::interact::owner_of(frame, i)?,
            kept_by,
        })
    }
}

/// Whether `owner` is `view` or lives under it.
fn within(owner: OwnerId, view: OwnerId) -> bool {
    let mut found = false;
    crate::reactive::field_owners(owner, |over| {
        found = over == view;
        !found
    });
    found
}
