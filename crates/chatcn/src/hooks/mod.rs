//! State helpers several elements share, each made in a component's setup and owned by it (its timers are
//! cancelled with it):
//!
//! - [`elapsed`]: seconds since something started, ticking once a second on `gui::clock`, and its final duration.
//! - [`copy`]: a clipboard write and the two-second "Copied" confirmation.
//! - Stick to bottom: `shadcn::message_scroller_provider` with `MessageScrollerProps::auto_scroll(true)` already
//!   follows a growing tail until the reader scrolls away; use it, there is no second one here.

pub mod copy;
pub mod elapsed;

pub use copy::{COPIED_FOR, Copier, use_copy};
pub use elapsed::{Elapsed, use_elapsed};

#[cfg(feature = "content")]
/// Streaming panes resume following within two logical pixels of the end.
pub(crate) fn follow_while(scroll: gui::ScrollHandle, live: impl Fn() -> bool + 'static) {
    scroll.set_end_tolerance(2.0);
    let live = gui::Computed::new(live);
    if live.get_untracked() {
        scroll.scroll_to_end();
    }
    gui::Effect::new(move || scroll.follow_end(live.get()));
}
