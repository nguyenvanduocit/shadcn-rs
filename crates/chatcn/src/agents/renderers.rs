//! Tool renderers: a map from tool names to the element that draws a call to that tool, and
//! [`render_tool_part`], which draws a part with the renderer its name picks, or the fallback
//! ([`crate::agents::tool_fallback`] unless the map names another). Every renderer of the kit plugs in here: [`ToolRenderers::all`] holds them all, and
//! each renderer's module gives its own map (`tool_bash_renderers()`), so an app spreads in what it wants:
//! `ToolRenderers::new().extend(tool_bash_renderers()).with("deploy", my_deploy)`.
//!
//! A renderer gets a [`ToolSource`]: the tool call's props (from the part, with the caller's variant and
//! handlers), read again whenever the part changes. The kit's renderers are a [`tool_call`] with the tool's own
//! title, header words and body, so the lifecycle (streaming input, approval, running, output, failure, denial,
//! cancellation) and its keys are the same everywhere.

use std::rc::Rc;

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Div, Element, Signal, div};

use crate::Json;
use crate::agents::parts::Latest;
use crate::agents::tool_call::{ToolCallProps, tool_call};
use crate::theme::{ChatcnHandle, Radii, use_chatcn};

/// A tool call's props as a renderer reads them: from the part, with the caller's variant and handlers. Read it in
/// a binding or a closure given to an element, so the renderer follows the part.
#[derive(Clone)]
pub struct ToolSource(Rc<dyn Fn() -> ToolCallProps>);

impl ToolSource {
    /// A source reading `f`.
    pub fn new(f: impl Fn() -> ToolCallProps + 'static) -> Self {
        Self(Rc::new(f))
    }

    /// The props now (tracked in a binding).
    #[must_use]
    pub fn get(&self) -> ToolCallProps {
        (self.0)()
    }
}

/// Draws a call: a [`ToolSource`] in, an element out.
pub type ToolRenderer = Rc<dyn Fn(ToolSource) -> Element>;

/// Tool names and the renderer each picks, and the fallback for the rest.
#[derive(Clone, Default)]
pub struct ToolRenderers {
    entries: Vec<(String, ToolRenderer)>,
    fallback: Option<ToolRenderer>,
}

impl ToolRenderers {
    /// No renderers: every call is a [`crate::agents::tool_fallback`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Every renderer of the kit.
    #[must_use]
    pub fn all() -> Self {
        Self::new()
            .extend(crate::agents::tool_web_search_renderers())
            .extend(crate::agents::tool_web_fetch_renderers())
            .extend(crate::agents::tool_file_read_renderers())
            .extend(crate::agents::tool_file_edit_renderers())
            .extend(crate::agents::tool_file_write_renderers())
            .extend(crate::agents::tool_search_code_renderers())
            .extend(crate::agents::tool_bash_renderers())
            .extend(crate::agents::tool_code_exec_renderers())
            .extend(crate::agents::tool_mcp_renderers())
            .extend(crate::agents::tool_browser_renderers())
    }

    /// Calls to `name` draw with `f`; a name given again takes the later renderer.
    #[must_use]
    pub fn with<E: IntoElement>(self, name: impl Into<String>, f: impl Fn(ToolSource) -> E + 'static) -> Self {
        self.with_renderer(name, Rc::new(move |s| f(s).into_element()))
    }

    /// Calls to any of `names` draw with `f`.
    #[must_use]
    pub fn with_names<E: IntoElement>(self, names: &[&str], f: impl Fn(ToolSource) -> E + 'static) -> Self {
        let r: ToolRenderer = Rc::new(move |s| f(s).into_element());
        names.iter().fold(self, |m, n| m.with_renderer(*n, r.clone()))
    }

    /// Calls to `name` draw with `renderer`.
    #[must_use]
    pub fn with_renderer(mut self, name: impl Into<String>, renderer: ToolRenderer) -> Self {
        let name = name.into();
        self.entries.retain(|(n, _)| *n != name);
        self.entries.push((name, renderer));
        self
    }

    /// `other`'s renderers added, winning where both name a tool; its fallback too when it has one.
    #[must_use]
    pub fn extend(mut self, other: Self) -> Self {
        for (name, r) in other.entries {
            self = self.with_renderer(name, r);
        }
        if other.fallback.is_some() {
            self.fallback = other.fallback;
        }
        self
    }

    /// Calls no renderer names draw with `f` ([`crate::agents::tool_fallback`] when not set).
    #[must_use]
    pub fn fallback<E: IntoElement>(mut self, f: impl Fn(ToolSource) -> E + 'static) -> Self {
        self.fallback = Some(Rc::new(move |s| f(s).into_element()));
        self
    }

    /// The renderer for calls to `name`: its own, else the one a name equal to it but for case and separators
    /// names (`readFile`, `read-file` and `read_file` are one), else, for an MCP tool (`mcp__server__tool`), the
    /// one `mcp` names.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<ToolRenderer> {
        let find = |n: &str| self.entries.iter().find(|(k, _)| k == n).map(|(_, r)| r.clone());
        let loose = loose_name(name);
        find(name)
            .or_else(|| {
                self.entries
                    .iter()
                    .find(|(k, _)| loose_name(k) == loose)
                    .map(|(_, r)| r.clone())
            })
            .or_else(|| name.starts_with("mcp__").then(|| find("mcp")).flatten())
    }

    /// The tool names it holds, in the order they were added.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(n, _)| n.as_str())
    }

    /// `source` drawn with the renderer `name` picks, or the fallback ([`crate::agents::tool_fallback`] unless
    /// one is set).
    #[must_use]
    pub fn render(&self, name: &str, source: ToolSource) -> Element {
        match self.get(name).or_else(|| self.fallback.clone()) {
            Some(r) => r(source),
            None => crate::agents::tool_fallback_part(move || source.get()).into_element(),
        }
    }
}

/// A tool name with case and separators (`_`, `-`, `.`, space) dropped: `readFile` and `read_file` are `readfile`.
fn loose_name(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '_' | '-' | '.' | ' '))
        .flat_map(char::to_lowercase)
        .collect()
}

/// A tool part drawn by the renderer its name picks in `renderers` (the fallback for the rest). `props` is a value
/// or a closure reading the part: `render_tool_part(move || ToolCallProps::from_part(&part()), &renderers)`. A
/// change of the tool's name swaps the renderer; any other change flows into it.
pub fn render_tool_part<M>(props: impl IntoValue<ToolCallProps, M>, renderers: &ToolRenderers) -> Element {
    let props = props.into_value();
    let renderers = renderers.clone();
    once::component(move || {
        // The name is held in a signal a watch writes only when it changes, not a `Computed` over the props: a
        // `dynamic_view` keyed on a `Computed` that re-ran to an equal value leaves the row's `show`s stale
        // (filed for gui), and the props re-run on every change of the part.
        let read_name = {
            let props = props.clone();
            move || crate::read(&props).name
        };
        let name = Signal::new(gui::untrack(read_name.clone()));
        let _follow = gui::watch(read_name, move |n: &String, _| name.set(n.clone()));
        dynamic_view(
            move || name.get(),
            move |n: &String| {
                let props = props.clone();
                renderers.render(n, ToolSource::new(move || crate::read(&props)))
            },
        )
    })
    .into_element()
}

/// The first of `keys` the object `v` has.
pub(crate) fn field<'a>(v: Option<&'a Json>, keys: &[&str]) -> Option<&'a Json> {
    let v = v?;
    keys.iter().find_map(|k| v.get(k).filter(|x| !x.is_null()))
}

/// The first of `keys` as text: a string as itself, a number or a bool written out.
pub(crate) fn text_field(v: Option<&Json>, keys: &[&str]) -> Option<String> {
    match field(v, keys)? {
        Json::String(s) => Some(s.clone()),
        Json::Number(n) => Some(n.to_string()),
        Json::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The first of `keys` as a whole number (a number, or a string of one).
pub(crate) fn int_field(v: Option<&Json>, keys: &[&str]) -> Option<i64> {
    match field(v, keys)? {
        Json::Number(n) => n.as_i64(),
        Json::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// A labelled section of a tool's body: "Code", "Output".
pub(crate) fn section(c: ChatcnHandle, label: &'static str, child: impl IntoElement) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(
            gui::text(label)
                .text_size(12.0)
                .font_weight(500)
                .text_color(move || c.get().fg_subtle),
        )
        .child(child)
}

/// The inset mono box a tool's text sits in.
pub(crate) fn well(c: ChatcnHandle) -> Div {
    div()
        .padding_x(12.0)
        .padding_y(10.0)
        .radius(move || Radii::concentric(c.get().radius.lg, 4.0))
        .background(move || c.get().inset)
        .font_family(move || c.mono())
        .text_size(12.0)
        .line_height(LineHeight::Px(20.0))
        .text_color(move || c.get().fg)
}

/// A tool renderer's props: the tool call it is, its header words and its body.
pub(crate) trait ToolKind: Clone + PartialEq + 'static {
    /// Open the details each time it starts running.
    const OPEN_WHILE_RUNNING: bool = false;

    /// The tool call it is: name, title, detail, state and the shared lifecycle props.
    fn call(&self) -> ToolCallProps;

    /// The body in place of the input and output wells.
    fn view(c: ChatcnHandle, data: Computed<Self>, latest: Latest<Self>) -> Element;

    /// Words beside the detail in the header.
    fn meta(_c: ChatcnHandle, _data: Computed<Self>) -> Option<Element> {
        None
    }
}

/// A renderer's element: a tool call with its title, header words and body. The tool call reads the props as
/// given, so its handlers are the ones the props hold when pressed.
pub(crate) fn render_kind<P: ToolKind>(props: Value<P>, open: Bind<bool>) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new({
            let props = props.clone();
            move || crate::read(&props)
        });
        let call = tool_call(move || crate::read(&props).call())
            .with_bind(open)
            .open_while_running(P::OPEN_WHILE_RUNNING)
            .view(move || P::view(c, data, latest));
        match P::meta(c, data) {
            Some(meta) => call.meta(move || meta.clone()),
            None => call,
        }
    })
    .into_element()
}

/// The lifecycle setters every renderer's props share, writing into its `call` (a [`ToolCallProps`]).
macro_rules! tool_setters {
    () => {
        /// Set the display state.
        #[must_use]
        pub fn state(mut self, state: $crate::contract::ToolDisplayState) -> Self {
            self.call.state = state;
            self
        }

        /// Set the approval asked for.
        #[must_use]
        pub fn approval(mut self, approval: Option<$crate::contract::Approval>) -> Self {
            self.call.approval = approval;
            self
        }

        /// Set the user's answer.
        #[must_use]
        pub fn decision(mut self, decision: Option<$crate::contract::Decision>) -> Self {
            self.call.decision = decision;
            self
        }

        /// Set the error shown on a failure.
        #[must_use]
        pub fn error_text(mut self, error: Option<String>) -> Self {
            self.call.error_text = error;
            self
        }

        /// Set how long it ran.
        #[must_use]
        pub fn duration(mut self, duration: Option<std::time::Duration>) -> Self {
            self.call.duration = duration;
            self
        }

        /// Set when it started on `gui::clock`.
        #[must_use]
        pub fn started_at(mut self, at: Option<std::time::Duration>) -> Self {
            self.call.started_at = at;
            self
        }

        /// Set card or inline.
        #[must_use]
        pub fn variant(mut self, variant: $crate::agents::ToolCallVariant) -> Self {
            self.call.variant = variant;
            self
        }

        /// Set what Allow calls: `f(approval_id, scope)`.
        #[must_use]
        pub fn on_approve(mut self, f: impl Fn(String, $crate::contract::ApprovalScope) + 'static) -> Self {
            self.call = self.call.on_approve(f);
            self
        }

        /// Set what Deny calls: `f(approval_id, note)`.
        #[must_use]
        pub fn on_deny(mut self, f: impl Fn(String, Option<String>) + 'static) -> Self {
            self.call = self.call.on_deny(f);
            self
        }

        /// Set what Retry calls; Retry shows on a failure once set.
        #[must_use]
        pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
            self.call = self.call.on_retry(f);
            self
        }
    };
}

/// A renderer's builder: `$ty` over `$props`, made by `$make(props)` or `$part(tool call props)`, with the open
/// state the caller's or its own, drawn by [`render_kind`].
macro_rules! tool_builder {
    ($ty:ident, $props:ident, $make:ident, $part:ident, $what:literal) => {
        #[doc = concat!("A ", $what, " being built: its details are the caller's (`open`) or its own (`default_open`).")]
        #[must_use]
        pub struct $ty {
            props: gui::value::Value<$props>,
            open: gui::Bind<bool>,
        }

        #[doc = concat!("A ", $what, " showing `props` (a value, or a closure that reads the run).")]
        pub fn $make<M>(props: impl gui::value::IntoValue<$props, M>) -> $ty {
            $ty {
                props: props.into_value(),
                open: gui::Bind::default(),
            }
        }

        #[doc = concat!(
                    "A ", $what, " of a tool part: `call` is the part's tool call props (a value or a closure, as ",
                    "`render_tool_part` gives), read through [`", stringify!($props), "::from_call`]."
                )]
        pub fn $part<M>(call: impl gui::value::IntoValue<$crate::agents::ToolCallProps, M>) -> $ty {
            let call = call.into_value();
            $make(move || $props::from_call(&$crate::read(&call)))
        }

        impl $ty {
            /// Whether the details are open is the caller's, both ways.
            pub fn open(mut self, open: impl Into<gui::Model<bool>>) -> Self {
                self.open = self.open.with_model(open);
                self
            }

            /// The details start open (or not), kept by the element.
            pub fn default_open(mut self, open: bool) -> Self {
                self.open = self.open.with_default(open);
                self
            }

            /// Hears every change of the open state.
            pub fn on_open_change(mut self, f: impl Into<gui::Callback<bool>>) -> Self {
                self.open = self.open.on_change(f);
                self
            }
        }

        impl gui::IntoElement for $ty {
            fn into_element(self) -> gui::Element {
                $crate::agents::renderers::render_kind(self.props, self.open)
            }
        }
    };
}

pub(crate) use {tool_builder, tool_setters};
