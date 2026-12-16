//! chatcn's scenario tests, one test binary for every category (BUILD-RAM).
//!
//! Each category was its own `tests/<category>.rs`, so its own binary: twenty links of the whole stack (about 4 GB of
//! objects each, more than 4 GB of ld memory each) and `support` compiled twenty times. One binary links once.
//! Filter by category as before: `cargo test -p chatcn --features gallery --test it agents::`.
//!
//! The categories share one process. No test sets an environment variable or a process-wide setting; the engine's
//! process globals are caches (fonts, icons, the GPU instance) and id counters, already shared by the tests of one
//! category, which run on parallel threads.

mod markdown_flow;
mod support;
mod table_layout;

mod agents;
mod app_builder;
mod apps_sdk;
mod apps_sdk_batch31;
mod billing;
mod blocks;
mod chat_layouts;
mod code;
mod collaboration;
mod commerce;
mod commerce_more;
mod composer;
mod computer_use;
mod content;
mod conversation;
mod data;
mod evals;
mod gallery;
mod generative_ui;
mod knowledge;
mod marketing;
mod observability;
mod planning;
mod playground;
mod research;
mod runs;
mod safety;
mod settings;
mod shell;
mod voice;
mod voice_b33;
mod workspace;
mod writing;
