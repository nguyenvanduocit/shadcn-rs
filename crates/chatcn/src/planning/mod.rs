//! Planning: the elements of chatcn's Planning category. Callers write `chatcn::planning::task(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).
