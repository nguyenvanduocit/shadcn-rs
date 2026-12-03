//! Composer: the elements of chatcn's Composer category. Callers write `chatcn::composer::send_button(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

mod send_button;

pub use send_button::{SendButtonLabels, SendButtonProps, SendButtonShape, SendButtonSize, SendStatus, send_button};
