//! Content: what a message is made of. Markdown and streaming text, code blocks and inline code, tables, math
//! and diagrams, images and image grids, file cards and link previews, the JSON viewer, terminal output and
//! snippets. Callers write `chatcn::content::markdown(...)`.
//!
//! Every element here is fed the text so far while a message streams, and holds its place: a token changes the
//! last line, block or cell alone, so a long answer costs the same per token as a short one.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).
