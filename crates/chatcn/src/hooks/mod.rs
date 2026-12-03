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
