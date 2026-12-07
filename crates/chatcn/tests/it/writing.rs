//! Writing elements, as a user meets them: what they see, what the reader hears, what a press or a key does.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]
#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use crate::support;

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use gui::component::once;
use gui::prelude::*;
use gui::{IntoElement, Signal};

// Each group's tests, in `tests/writing/<group>.rs`.
mod compose;
mod meeting;
mod review;
mod rewrite;

/// `make` mounted with a signal the test drives, in a `width`×`height` window.
pub(crate) fn rig<T: Clone + PartialEq + 'static, E: IntoElement>(
    width: u32,
    height: u32,
    initial: T,
    make: impl Fn(Signal<T>) -> E + Clone + 'static,
) -> (gui::Scenario, Signal<T>) {
    let slot: Rc<OnceCell<Signal<T>>> = Rc::default();
    let keep = slot.clone();
    let s = support::mount_sized(width, height, move || {
        once::component(move || {
            let v = Signal::new(initial.clone());
            slot.get_or_init(|| v);
            gui::div().width(pct(100.0)).padding(16.0).child(make(v))
        })
    });
    let v = *keep.get().expect("mounted");
    (s, v)
}

/// What a callback heard, shared with the test.
pub(crate) type Log<T> = Rc<RefCell<Vec<T>>>;

/// Every Writing gallery page builds and plays its script headless (as `tests/gallery.rs` does for the registered
/// categories), plain and, with `GUI_COLD_CHECK=1`, against a cold rebuild.
#[test]
fn every_writing_gallery_page_plays_its_script() {
    for page in chatcn::gallery::writing::PAGES {
        let mut s = support::mount_sized(1_100, 1_200, page.render);
        (page.script)(&mut s).unwrap_or_else(|e| panic!("Writing / {}: {e}", page.name));
    }
}
