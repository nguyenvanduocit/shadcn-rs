//! Trace (`ui/trace`): what an agent did, one line per step (ran a command,
//! thought, used sources), each with an icon, a title and a status, and steps
//! that open to show their output.
//!
//! A line takes its muted colour from [`trace`](fn@crate::trace) or the
//! [`TraceCollapsible::trigger`] it sits in, so hovering the trigger
//! brightens the line, as Vue's `in-[button:hover]:text-foreground` does.

use gui::prelude::*;
use gui::{Animation, Div, Element, Icon, Text, div, icon, text};

use crate::focus::StateLook;
use crate::theme::{ColorRole, use_theme};
use gui::Bind;
use primitives::collapsible::Collapsible;
use primitives::listbox::{Held, HeldFork};

/// A step's state; `None` on [`trace_line`] is a finished step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceStatus {
    /// In progress. Vue runs a shimmer across the title; `gui` text has one
    /// colour per run, so the title shows plain.
    Running,
    /// Failed: the line turns red.
    Error,
    /// Not started: the line is faded.
    Pending,
}

impl gui::component::Choice for TraceStatus {}

/// A column of steps.
#[must_use]
pub fn trace() -> Div {
    let d = crate::use_design();
    let t = use_theme();
    div()
        .named("trace")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .min_width(0.0)
        .gap(move || d.trace().gap)
        .text_color(move || t.color(ColorRole::MutedForeground))
}

/// One step: a [`trace_icon`], a [`trace_title`] and maybe a [`trace_description`].
#[must_use]
pub fn trace_line(status: Option<TraceStatus>) -> Div {
    let d = crate::use_design();
    let t = use_theme();
    div()
        .named("trace-line")
        .display(Display::Flex)
        .align_self(Align::Start)
        .max_width(pct(100.0))
        .min_width(0.0)
        .align_items(Align::Center)
        .gap(8.0)
        .provide_content(t.bind_text(move || d.text().body))
        .transition(Properties::COLORS)
        .when(status == Some(TraceStatus::Error), |d| {
            d.text_color(move || t.color(ColorRole::Destructive))
        })
        .when(status == Some(TraceStatus::Pending), |d| d.opacity(0.6))
}

/// A step that is a button or a link (Vue's `<button>` or `<a>` holding a
/// [`trace_line`] in a [`trace`]): it fits its line, takes focus, and
/// brightens the line while hovered, unless the line failed (`failed`).
/// Give it `.on_click`.
#[must_use]
pub fn trace_action(failed: bool, line: impl IntoElement) -> Div {
    let design = crate::use_design();
    let t = use_theme();
    div()
        .named("trace-action")
        .display(Display::Flex)
        .align_self(Align::Start)
        .max_width(pct(100.0))
        .min_width(0.0)
        .radius(move || t.corner(design.trace().corner))
        .text_align(TextAlign::Left)
        .focusable()
        .cursor(Cursor::Pointer)
        .with_interaction(|d, i| {
            d.when(!failed, |d| {
                d.text_color(move || i.hovered().then(|| t.color(ColorRole::Foreground)))
            })
            .bound_focus_ring(i, || gui::Color::TRANSPARENT)
        })
        .child(line)
}

/// The 16px slot an icon or spinner sits in.
#[must_use]
pub fn trace_icon(child: impl IntoElement) -> Div {
    let design = crate::use_design();
    use gui::layout::engine::typed::{Align as StackAlign, Place};
    gui::stack(|lay| {
        lay.child(
            Place {
                x: StackAlign::Center,
                y: StackAlign::Center,
            },
            child,
        );
    })
    .named("trace-icon")
    .size(move || design.trace().icon)
    .icon_size(move || design.trace().icon)
    .flex_shrink(0.0)
}

/// A [`trace_icon`] after the title (a chevron, an external-link arrow):
/// Vue's `[[data-slot=trace-title]~&]:-ml-1` pulls it 4px towards the title.
#[must_use]
pub fn trace_end_icon(child: impl IntoElement) -> Div {
    trace_icon(child).margin_left(-4.0)
}

/// What the step did, cut to one line.
#[must_use]
pub fn trace_title(title: impl Into<String>) -> Text {
    text(title)
        .named("trace-title")
        .truncate(true)
        .nowrap(true)
        .overflow_x(Overflow::Hidden)
        .min_width(0.0)
}

/// A detail after the title (a duration, a count), fainter.
#[must_use]
pub fn trace_description(description: impl Into<String>) -> Text {
    let t = use_theme();
    text(description)
        .named("trace-description")
        .flex(Flex::NONE)
        .tabular_nums(true)
        .text_color(move || t.color(ColorRole::MutedForeground).opacity(0.7))
}

/// The model for a collapsible trace step, before its required trigger is supplied.
///
/// ```compile_fail
/// shadcn::trace_collapsible().content(|body| body.child("Missing trigger"));
/// ```
#[derive(Clone, Default)]
pub struct TraceCollapsible {
    bind: Bind<bool>,
    shown: Option<gui::Derive<(), bool>>,
}

/// Starts a disclosure for a trace line and its expanded details.
#[must_use]
pub fn trace_collapsible() -> TraceCollapsible {
    TraceCollapsible::default()
}

impl TraceCollapsible {
    /// Binds the current value to a caller-supplied model.
    #[must_use]
    pub fn model(mut self, model: impl Into<gui::Model<bool>>) -> Self {
        self.bind = self.bind.with_model(model);
        self.shown = None;
        self
    }
    /// Derives the expanded state from the supplied reader.
    #[must_use]
    pub fn open(mut self, read: impl Fn() -> bool + 'static) -> Self {
        self.shown = Some(gui::Derive::new(move |()| read()));
        self
    }
    /// Calls the supplied callback with the updated value.
    #[must_use]
    pub fn on_change(mut self, write: impl Into<gui::Callback<bool>>) -> Self {
        self.bind = self.bind.on_change(write);
        self
    }
    /// Uses the supplied trace line as the disclosure trigger and binds its failure styling.
    #[must_use]
    pub fn trigger<M>(self, failed: impl gui::value::IntoValue<bool, M>, line: impl IntoElement) -> TraceTrigger {
        TraceTrigger {
            root: self,
            failed: failed.into_value(),
            line: line.into_element(),
        }
    }
}

struct TraceOpen {
    model: gui::component::once::UseModel<bool>,
    controlled: TraceCollapsible,
}

impl Held<bool> for TraceOpen {
    fn fork_policy(&self) -> HeldFork {
        HeldFork::Signals
    }
    fn get(&self) -> bool {
        self.controlled
            .shown
            .as_ref()
            .map_or_else(|| self.model.get().unwrap_or(false), |read| read.call(()))
    }
    fn get_untracked(&self) -> bool {
        gui::untracked(|| self.get())
    }
    fn set(&self, value: bool) {
        if self.controlled.shown.is_some() {
            if value != self.get_untracked() {
                self.controlled.bind.emit(value);
            }
        } else {
            self.model.set(value);
        }
    }
}

/// A trigger belongs to its step. Supplying its content finishes the disclosure.
///
/// ```compile_fail
/// gui::div().child(shadcn::trace_collapsible().trigger(false, "Missing content"));
/// ```
pub struct TraceTrigger {
    root: TraceCollapsible,
    failed: gui::value::Value<bool>,
    line: Element,
}

impl TraceTrigger {
    /// Assembles the clickable trace line and the details revealed when expanded.
    pub fn content(self, body: impl FnOnce(Div) -> Div) -> gui::ComponentElement {
        let t = crate::theme::use_theme();
        let design = crate::use_design();
        let ruled = body(
            div()
                .min_width(0.0)
                .margin_top(move || design.trace().body_top)
                .margin_bottom(4.0)
                .margin_left(move || design.trace().icon / 2.0 - 1.0)
                .border_left(1.0)
                .border_color(move || t.color(ColorRole::Border))
                .padding_right(4.0)
                .padding_left(move || design.trace().body_padding)
                .provide_content(move || {
                    let mut content = gui::style::ContentStyle::default();
                    content.text.line_height = design.trace().body_leading.map(|leading| {
                        use crate::design::Leading;
                        let scale = t.type_scale();
                        match leading {
                            Leading::Step => {
                                LineHeight::Px(t.text(design.text().body.leading(Leading::Step)).line_height)
                            }
                            Leading::Normal => LineHeight::Relative(scale.leading.normal),
                            Leading::Snug => LineHeight::Relative(scale.leading.snug),
                            Leading::Relaxed => LineHeight::Relative(scale.leading.relaxed),
                            Leading::None => LineHeight::Relative(1.0),
                        }
                    });
                    content
                })
                .text_color(move || t.color(ColorRole::MutedForeground)),
        );
        let Self { root, failed, line } = self;
        gui::component::once::component(move || {
            let state = Collapsible::new(
                TraceOpen {
                    model: gui::component::once::use_model(root.bind.clone()),
                    controlled: root,
                },
                || primitives::Availability::Enabled,
                || false,
            );
            let control = div()
                .named("trace-collapsible-trigger")
                .display(Display::Flex)
                .align_self(Align::Start)
                .max_width(pct(100.0))
                .min_width(0.0)
                .align_items(Align::Center)
                .gap(4.0)
                .radius(move || t.corner(design.trace().corner))
                .cursor(Cursor::Pointer)
                .text_align(TextAlign::Left)
                .transition(Properties::COLORS)
                .with_interaction(|d, i| {
                    d.text_color(move || {
                        let failed = match &failed {
                            gui::value::Value::Fixed(v) => *v,
                            gui::value::Value::Bound(f) => f(),
                        };
                        t.color(if failed {
                            ColorRole::Destructive
                        } else if i.hovered() {
                            ColorRole::Foreground
                        } else {
                            ColorRole::MutedForeground
                        })
                    })
                    .bound_focus_ring(i, || gui::Color::TRANSPARENT)
                })
                .child(line)
                .child(
                    trace_icon(icon(Icon::ChevronRight))
                        .transition(Properties::TRANSFORM)
                        .rotate(move || if state.is_open() { 90.0 } else { 0.0 }),
                );
            gui::column(|lay| {
                lay.hug(state.trigger(control));
                lay.hug(
                    state.content(
                        div()
                            .named("trace-collapsible-content")
                            .min_width(0.0)
                            .overflow(Overflow::Hidden)
                            .animation(Animation::accordion_down().after_mount(true))
                            .exit_animation(Animation::accordion_up())
                            .duration_ms(200.0)
                            .child(ruled),
                    ),
                );
            })
            .named("trace-collapsible")
            .width(pct(100.0))
            .min_width(0.0)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mira_trace_body_inherits_custom_parent_leading() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(
            || {
                crate::with_design(
                    |d| *d = crate::design::MIRA,
                    || {
                        div().line_height(37.0).child(
                            trace_collapsible()
                                .open(|| true)
                                .trigger(false, "Open")
                                .content(|body| body.child("Details")),
                        )
                    },
                )
                .into_element()
            },
            300,
            200,
            1.0,
        )?;
        scene.settle()?;
        let leading = scene.last().walk().find_map(|n| match &n.content {
            gui::layout::Content::Text { content, text, .. } if content.as_ref() == "Details" => Some(text.line_height),
            _ => None,
        });
        assert_eq!(leading, Some(37.0));
        Ok(())
    }
}
