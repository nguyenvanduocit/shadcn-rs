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
//! Each category is a feature of the same name that enables the categories it uses (D466); `full`, the default,
//! is every category. The foundation is always built.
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
#[cfg(any(feature = "evals", feature = "coding-agent"))]
mod one_press;
pub mod primitives;
pub mod stream;
pub mod theme;

#[cfg(feature = "adapters")]
pub mod adapters;
#[cfg(feature = "agents")]
pub mod agents;
#[cfg(feature = "app_builder")]
pub mod app_builder;
#[cfg(feature = "apps_sdk")]
pub mod apps_sdk;
#[cfg(feature = "audio")]
pub mod audio;
#[cfg(feature = "billing")]
pub mod billing;
#[cfg(any(feature = "blocks", feature = "coding-agent"))]
pub mod blocks;
#[cfg(feature = "chat_layouts")]
pub mod chat_layouts;
#[cfg(feature = "code")]
pub mod code;
#[cfg(feature = "collaboration")]
pub mod collaboration;
#[cfg(feature = "commerce")]
pub mod commerce;
#[cfg(feature = "composer")]
pub mod composer;
#[cfg(feature = "computer_use")]
pub mod computer_use;
#[cfg(feature = "content")]
pub mod content;
#[cfg(feature = "conversation")]
pub mod conversation;
#[cfg(feature = "data")]
pub mod data;
#[cfg(feature = "effects")]
pub mod effects;
#[cfg(feature = "evals")]
pub mod evals;
#[cfg(feature = "frames")]
pub mod frames;
#[cfg(feature = "generative_ui")]
pub mod generative_ui;
#[cfg(feature = "image_studio")]
pub mod image_studio;
#[cfg(feature = "knowledge")]
pub mod knowledge;
#[cfg(feature = "marketing")]
pub mod marketing;
#[cfg(feature = "media")]
pub mod media;
#[cfg(feature = "microinteractions")]
pub mod microinteractions;
#[cfg(feature = "observability")]
pub mod observability;
#[cfg(feature = "planning")]
pub mod planning;
#[cfg(feature = "playground")]
pub mod playground;
#[cfg(feature = "research")]
pub mod research;
#[cfg(feature = "runs")]
pub mod runs;
#[cfg(feature = "safety")]
pub mod safety;
#[cfg(feature = "settings")]
pub mod settings;
#[cfg(feature = "shell")]
pub mod shell;
#[cfg(feature = "templates")]
pub mod templates;
#[cfg(feature = "video")]
pub mod video;
#[cfg(feature = "voice")]
pub mod voice;
#[cfg(feature = "workspace")]
pub mod workspace;
#[cfg(feature = "writing")]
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
