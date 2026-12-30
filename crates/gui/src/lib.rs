#![warn(missing_docs)]

//! A native GUI framework in Rust: fine-grained reactive state, an element tree
//! whose properties take values or closures, Taffy layout, Parley text, and a
//! scene of primitives painted on the GPU (wgpu), in a window and headless.

// Declare testing-only fields and by-value setters for app-written records.
macro_rules! gui_api {
    // Testing exposes engine fixtures by name. In release builds their fields also stay private
    // when a caller obtains a record through type inference.
    (internal $(#[$attr:meta])* pub struct $name:ident $(<$lt:lifetime>)? {
        $($(#[$doc:meta])* $visibility:vis $field:ident: $ty:ty),* $(,)?
    }) => {
        $(#[$attr])*
        pub struct $name $(<$lt>)? {
            $(
                $(#[$doc])*
                #[cfg(any(test, feature = "testing"))]
                $visibility $field: $ty,
                $(#[$doc])*
                #[cfg(not(any(test, feature = "testing")))]
                pub(crate) $field: $ty,
            )*
        }
    };
    ($($(#[$attr:meta])* $field:ident: $ty:ty => [$($qual:tt)*]),+ $(,)?) => {
        $(
            $(#[$attr])*
            #[must_use]
            pub $($qual)* fn $field(mut self, value: $ty) -> Self {
                self.$field = value;
                self
            }
        )+
    };
}

pub mod access;
pub mod app;
mod cache;
pub mod canvas;
pub mod chunk;
mod clip;
pub mod clipboard;
pub mod clock;
pub mod color;
pub mod component;
#[path = "compositor/mod.rs"]
mod compositor_state;

/// Published frame measurements and input timing.
pub mod compositor {
    #[cfg(not(any(test, feature = "testing")))]
    pub use crate::compositor_state::{FrameStat, NodeKey, WheelPhase};

    #[cfg(any(test, feature = "testing"))]
    pub use crate::compositor_state::*;

    #[cfg(not(any(test, feature = "testing")))]
    pub(crate) use crate::compositor_state::*;
}
mod convert;
pub mod devtools;
pub mod edit;
mod effects;
pub mod element;
#[doc(hidden)]
pub mod engine;
pub mod environment;
pub mod events;
pub mod field;
pub mod figure;
pub mod focus;
pub mod geometry;
pub mod gesture;
pub mod gpu;
pub mod grid;
mod haptic;
pub mod hash;
pub mod heap;
pub mod holder;
pub mod icon;
pub mod image;
pub mod inspect;
pub mod instructions;
pub mod interact;
pub mod layer;
pub mod layout;
pub mod list;
pub mod mailbox;
pub mod members;
pub mod motion;
pub mod observe;
pub mod open;
pub mod overlay;
pub mod paint;
pub mod pick;
pub mod place;
pub mod placement;
pub mod port;
pub mod priority;
pub mod process;
pub mod profile;
pub mod random;
pub mod reactive;
#[path = "scene.rs"]
mod scene_types;

/// Paint primitives accepted from a picture and measurements reported by the renderer.
pub mod scene {
    pub use crate::scene_types::{ChunkId, Drawn, GpuPasses, Gradient, Held, Item, PixelRect};

    #[cfg(any(test, feature = "testing"))]
    pub use crate::scene_types::{
        Changed, Chunk, Clip, ClipNode, Depends, Display, EffectNode, GroupTransform, Groups, LayerStage, Properties,
        Renderer, Scene, State, TransformNode,
    };

    #[cfg(not(any(test, feature = "testing")))]
    pub(crate) use crate::scene_types::{
        Changed, Chunk, Clip, ClipNode, Depends, Display, EffectNode, GroupTransform, Groups, LayerStage, Properties,
        Renderer, Scene, State, TransformNode,
    };
    pub(crate) use crate::scene_types::{Marks, Sliding};
}
pub mod scroll;
pub mod shape;
pub mod speech;
pub mod style;
pub mod styled;
pub(crate) mod sum_tree;
mod svg;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
#[path = "text/mod.rs"]
mod text_engine;

/// Text shaping, font settings and coordinate conversion.
pub mod text {
    #[cfg(any(test, feature = "testing"))]
    pub use crate::text_engine::*;

    #[cfg(not(any(test, feature = "testing")))]
    pub use crate::text_engine::{
        ColorRun, Coverage, FontError, GlyphContent, GlyphKey, GlyphUpdate, Glyphs, LineBox, LineColors, OBJECT,
        RangeRect, Step, TextRef, TextSystem, logical, physical, physical_pos, readable, register_fallback_font,
        register_font, settings,
    };

    #[cfg(not(any(test, feature = "testing")))]
    pub(crate) use crate::text_engine::*;
}
mod selection;
pub mod services;
pub mod text_menu;
pub mod value;
pub mod window;

/// gui's version: its Cargo package version, as built (D312).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// gui's source revision: `GUI_COMMIT` when set at build time, else the commit
/// of gui's Git checkout in a release build. `None` in a debug build without
/// `GUI_COMMIT`, so that a new commit does not recompile gui (D544).
pub const COMMIT: Option<&str> = option_env!("GUI_COMMIT");

pub use access::NodeRef;
pub use app::{
    DebugTools, ExitObserver, FrameObserver, RunOptions, Scenario, ScenarioError, offscreen, run, run_until_closed,
    run_until_closed_with, snapshot,
};
pub use color::Color;
pub use component::{
    Bind, Callback, ComponentElement, Derive, Model, Owner, Root, Shared, UseModel, after_layout, component,
    on_mounted, on_unmounted, once, provide, use_context, use_model,
};
pub use edit::TextRange;
pub use edit::{Preedit, TextEdit, TextField};
pub use element::{
    Announce, AriaCurrent, AutoComplete, Deferred, Div, Drawn, Element, ElementKey, Figures, HasPopup, IconElement,
    Image, InputMode, InputType, IntoElement, Live, Positioning, Relations, Role, Semantics, Side, SideAlign, Span,
    SpanActs, Text, TextInput, Toggled, ValueRange, View, deferred, deferred_at, div, drawing, figures, icon, image,
    key_of, span, text, text_bound, text_input, text_spans,
};
pub use element::{MarkKey, MarkMeaning, TextMark};
pub use events::{
    CaptureGroup, ClickEvent, DragEvent, DragPhase, FileDrop, ImeEvent, Key, KeyEvent, Modifiers, NamedKey,
    PointerEvent, PointerId, TouchEvent, TouchPhase, WheelEvent,
};
pub use figure::{Cap, Dash, Draw, Figure, FillRule, Join, Path, PathBuilder, PathStyle, Stroke};
pub use focus::{AutoFocus, FocusHandle, FocusScope, Modality};
pub use geometry::Bounds;
pub use holder::{Holder, Keyed, Registration, Registry, while_mounted};
pub use icon::{Icon, SvgIcon};
pub use image::{ImageSource, Pixels, PixelsError, demultiply};
pub use interact::Interaction;
pub use layer::{
    Dismiss, DismissPolicy, DismissReason, Layer, LayerHandle, PointerButton, PointerKind, PointerOutside,
};
pub use layout::{Lay, Placed, Reverse, column, row, stack};
pub use list::{ListState, virtual_each};
pub use mailbox::{Closed, Sender, mailbox};
pub use members::Members;
pub use motion::{Animation, Easing, Motion, Properties, Slide, Stage};
pub use place::Place;
pub use placement::Placement;
pub use port::{Cancel, Port, Task, port, spawn};
pub use reactive::{
    Collection, Computed, Effect, Scope, Selector, Signal, batch, detached, on_cleanup, trigger, untrack, untracked,
    watch,
};
pub use scroll::{ScrollChild, ScrollHandle, ScrollLayout};
pub use selection::{Selected, SelectionArea, SelectionGroup, TextAction};
pub use shape::{Backdrop, Blend, Decoration, EdgeBar, InsetLayer, OverlayBorder, Shape};
pub use style::{
    Align, Axis, BackgroundImage, BorderStyle, Calc, ContentStyle, Corners, Cursor, DecorationStyle, Direction,
    Display, Edges, Filter, Filters, Flex, FlexDirection, FontFamily, GenericFamily, GridAutoFlow, GridSpan, Justify,
    Length, LineHeight, LinearGradient, MaskImage, Origin, Overflow, Position, Ring, RingCorners, ScrollFade, Shadow,
    Shadows, Sticky, Stop, StopColor, Stops, Style, TextAlign, TextStyle, Track, Tracks, WrapStyle, pct, px,
};
pub use styled::{Fluent, Styled};
pub use text::{ColorRun, LineBox, LineColors, RangeRect, TextRef};
pub use text_menu::{TextMenu, text_menu};
pub use value::Preset;

/// The traits a component file needs in scope, and the values its setters take.
pub mod prelude {
    pub use crate::element::IntoElement;
    pub use crate::interact::Interaction;
    pub use crate::motion::{Animation, Easing, Properties, Slide};
    pub use crate::shape::{Backdrop, Blend, EdgeBar, InsetLayer, OverlayBorder, Shape};
    pub use crate::style::{
        Align, Axis, BackgroundImage, BorderStyle, Calc, ContentStyle, Corners, Cursor, DecorationStyle, Direction,
        Display, Edges, Filter, Flex, FlexDirection, FontFamily, GridAutoFlow, GridSpan, Justify, Length, LineHeight,
        LinearGradient, MaskImage, Origin, Overflow, Position, Ring, RingCorners, ScrollFade, Shadow, Shadows, Sticky,
        Stop, StopColor, Stops, TextAlign, TextStyle, Track, Tracks, WrapStyle, pct, px,
    };
    pub use crate::styled::{Fluent, Styled};
}

#[cfg(target_arch = "wasm32")]
pub mod web;
