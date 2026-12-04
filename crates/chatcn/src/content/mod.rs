//! Content: what a message is made of. Markdown and streaming text, code blocks and inline code, tables, math
//! and diagrams, images and image grids, file cards and link previews, the JSON viewer, terminal output and
//! snippets. Callers write `chatcn::content::markdown(...)`.
//!
//! Every element here is fed the text so far while a message streams, and holds its place: a token changes the
//! last line, block or cell alone, so a long answer costs the same per token as a short one.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

// A `with`-style setter per prop that can change while mounted: a value or a closure, read in a binding.
macro_rules! value_setters {
    ($($(#[$doc:meta])* $field:ident: $ty:ty),+ $(,)?) => {
        $(
            $(#[$doc])*
            #[must_use]
            pub fn $field<M>(mut self, value: impl gui::value::IntoValue<$ty, M>) -> Self {
                self.$field = value.into_value();
                self
            }
        )+
    };
}

mod glyphs;
mod rows;

mod ansi_output;
pub(crate) mod code_block;
mod file_card;
mod image;
mod image_grid;
mod inline_code;
mod json_viewer;
mod link_preview;
mod markdown;
mod markdown_parse;
mod math;
mod mermaid;
mod snippet;
mod streaming_text;
mod table;

pub use ansi_output::{
    AnsiBackground, AnsiLine, AnsiOutputProps, AnsiParser, AnsiRun, AnsiStyle, AnsiTone, ansi_output, parse_ansi,
    strip_ansi,
};
pub use code_block::{
    CodeBlock, CodeBlockProps, CodeBlockTabs, CodeFile, code_block, code_block_tabs, language_name, language_of,
    parse_lines,
};
pub use file_card::{FileCardProps, FileCardVariant, FileState, file_card, format_size, truncate_middle, type_label};
pub use image::{ImageFit, ImageItem, ImageLightbox, ImageProps, ImageStatus, image_lightbox, message_image};
pub use image_grid::{ImageGridProps, image_grid};
pub use inline_code::{InlineCodeProps, inline_code, inline_code_span};
pub use json_viewer::{JsonViewerProps, PathKey, json_path, json_viewer};
pub use link_preview::{LinkPreviewProps, LinkPreviewState, LinkPreviewVariant, domain_of, link_preview};
pub use markdown::{Density, ImageResolver, LinkCheck, MarkdownProps, markdown};
pub use math::{MathNode, MathProps, TexError, math, parse_tex, to_text as math_text};
pub use mermaid::{
    EdgeLine, FlowEdge, FlowNode, MermaidDiagram, MermaidError, MermaidProps, MermaidView, Message, NodeShape, mermaid,
    parse_mermaid,
};
pub use snippet::{SnippetChoices, SnippetProps, SnippetTab, package_manager_tabs, snippet};
pub use streaming_text::{CARET_WAIT, Cadence, StreamingTextProps, streaming_text};
pub use table::{CellRenderer, TableData, TableFormat, TableProps, table};
