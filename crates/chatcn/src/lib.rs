#![warn(missing_docs)]

//! chatcn for `gui`: the AI chat and agent elements chatcn.dev documents, built on shadcn-rs (`shadcn`), its
//! behaviour primitives (`primitives`) and `gui`. Clean room: built from the behaviour the docs describe.
//!
//! One module per category (`chatcn::conversation`, `chatcn::agents`, …); an element's items carry its prefix
//! (`ToolCallProps`, `tool_call(…)`). The foundation every element reads sits beside them:
//!
//! - [`contract`]: the message and part types ([`Json`] for tool input, output and data),
//! - [`stream`]: deterministic scripted streams on `gui::clock`,
//! - [`theme`]: the chatcn tokens, read with [`use_chatcn`], following the shadcn theme or a preset,
//! - [`motion`]: the motion rules as durations, easings and helpers,
//! - [`hooks`]: elapsed time and copy confirmation,
//! - [`primitives`]: chatcn's menu, popover and dialog over shadcn's.
//!
//! With the `gallery` feature, [`gallery`] holds a page and a script per built element.

/// A JSON value: tool input and output and data parts (D183).
pub use serde_json::Value as Json;

pub use contract::{ChatcnMessage, ChatcnPart, Role, ToolDisplayState, ToolState};
pub use stream::{ChatcnStream, Script, StreamStatus, script};
pub use theme::{ChatcnHandle, ChatcnTheme, ChatcnTokens, Preset, use_chatcn};

// Generate by-value setters beside the public fields they configure (as `shadcn`'s).
macro_rules! setters {
    ($($field:ident: $ty:ty),+ $(,)?) => {
        $(setters!(@method [] $field: $ty);)+
    };
    (const $($field:ident: $ty:ty),+ $(,)?) => {
        $(setters!(@method [const] $field: $ty);)+
    };
    (@method [$($qual:tt)*] $field:ident: $ty:ty) => {
        #[doc = concat!("Set [`", stringify!($field), "`](Self::", stringify!($field), ").")]
        #[must_use]
        pub $($qual)* fn $field(mut self, value: $ty) -> Self {
            self.$field = value;
            self
        }
    };
}

pub mod contract;
pub mod hooks;
pub mod icons;
pub mod motion;
pub mod primitives;
pub mod stream;
pub mod theme;

pub mod adapters;
pub mod agents;
pub mod app_builder;
pub mod apps_sdk;
pub mod audio;
pub mod billing;
pub mod blocks;
pub mod chat_layouts;
pub mod code;
pub mod collaboration;
pub mod commerce;
pub mod composer;
pub mod computer_use;
pub mod content;
pub mod conversation;
pub mod data;
pub mod effects;
pub mod evals;
pub mod frames;
pub mod generative_ui;
pub mod image_studio;
pub mod knowledge;
pub mod marketing;
pub mod media;
pub mod microinteractions;
pub mod observability;
pub mod planning;
pub mod playground;
pub mod research;
pub mod runs;
pub mod safety;
pub mod settings;
pub mod shell;
pub mod templates;
pub mod video;
pub mod voice;
pub mod workspace;
pub mod writing;

#[cfg(feature = "gallery")]
pub mod gallery;

/// The value `v` holds now: a fixed one, or what its closure gives (tracked where it is called).
pub(crate) fn read<T: Clone>(v: &gui::value::Value<T>) -> T {
    match v {
        gui::value::Value::Fixed(v) => v.clone(),
        gui::value::Value::Bound(f) => f(),
    }
}
