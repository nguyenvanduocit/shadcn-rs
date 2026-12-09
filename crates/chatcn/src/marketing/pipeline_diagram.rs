//! A timed diagram of a request moving through a pipeline.
use super::section::{Slot, Visibility, after, button, column, frame, row, section};
use gui::component::once::{component, use_model};
use gui::prelude::*;
use gui::{Bind, Callback, Element, Scope, Signal, div, text};
use std::rc::Rc;

/// A pipeline stage, its description, and the items it processes.
#[derive(Clone)]
pub struct PipelineStep {
    /// Stable identifier.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Supporting description.
    pub description: String,
    /// Optional icon factory.
    pub icon: Option<Slot>,
    /// Entries shown in this group.
    pub items: Vec<String>,
    /// Optional metadata for the preview.
    pub meta: String,
}

/// Diagram orientation relative to the section.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PipelineOrientation {
    #[default]
    /// Follow the available width.
    Auto,
    /// Lay out the steps horizontally.
    Horizontal,
    /// Lay out the steps vertically.
    Vertical,
}

/// Steps and playback configuration.
#[derive(Clone)]
#[non_exhaustive]
pub struct PipelineDiagramProps {
    /// Heading shown above the demo.
    pub title: String,
    /// Supporting description.
    pub description: String,
    /// Ordered steps.
    pub steps: Vec<PipelineStep>,
    /// Delay between steps in milliseconds.
    pub step_ms: u64,
    /// Packet travel time in milliseconds.
    pub travel_ms: u64,
    /// Number of packets drawn between steps.
    pub packets: usize,
    /// Controlled or initial pause state.
    pub paused: Bind<bool>,
    /// Called with the active step’s identifier.
    pub on_step_change: Option<Callback<Option<String>>>,
    /// Preferred diagram orientation.
    pub orientation: PipelineOrientation,
    /// Display label.
    pub label: String,
    /// Host visibility gate for playback.
    pub visible: gui::value::Value<bool>,
}
impl Default for PipelineDiagramProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            steps: Vec::new(),
            step_ms: 1100,
            travel_ms: 750,
            packets: 3,
            paused: Bind::default(),
            on_step_change: None,
            orientation: PipelineOrientation::Auto,
            label: "Pipeline".to_owned(),
            visible: gui::value::Value::Fixed(true),
        }
    }
}
impl PipelineDiagramProps {
    setters!(title: String, description: String, steps: Vec<PipelineStep>, step_ms: u64,
        travel_ms: u64, packets: usize, orientation: PipelineOrientation, label: String);
    /// Set the paused binding.
    pub fn paused(mut self, value: impl Into<Bind<bool>>) -> Self {
        self.paused = value.into();
        self
    }
    /// Set the visible binding.
    pub fn visible<M>(mut self, value: impl gui::value::IntoValue<bool, M>) -> Self {
        self.visible = value.into_value();
        self
    }
    /// Set the step change callback.
    pub fn on_step_change(mut self, action: impl Fn(Option<String>) + 'static) -> Self {
        self.on_step_change = Some(Callback::new(action));
        self
    }
}

#[derive(Clone)]
struct Loop {
    scope: Scope,
    position: Signal<usize>,
    spent: Signal<u64>,
    timer: Signal<Option<gui::clock::TimerId>>,
    steps: Rc<[PipelineStep]>,
    step_ms: u64,
    travel_ms: u64,
}
impl Loop {
    fn stop(&self) {
        if let Some(timer) = self.timer.get_untracked() {
            gui::clock::cancel(timer);
        }
        self.timer.set(None);
    }

    fn start(&self) {
        self.stop();
        let position = self.position.get_untracked();
        let spent = self.spent.get_untracked();
        let limit = if position.is_multiple_of(2) {
            self.step_ms
        } else {
            self.travel_ms
        };
        let delay = limit.saturating_sub(spent).clamp(1, 32);
        let next = self.clone();
        self.timer.set(Some(after(self.scope, delay, move || {
            let elapsed = spent.saturating_add(delay);
            if elapsed >= limit {
                let end = next.steps.len().saturating_mul(2);
                next.spent.set(0);
                let position = position.saturating_add(1);
                next.position.set(if position >= end { 0 } else { position });
            } else {
                next.spent.set(elapsed);
            }
            next.start();
        })));
    }
}

/// Mount the pipeline.
#[must_use]
pub fn pipeline_diagram(props: PipelineDiagramProps) -> Element {
    component(move || {
        let p = props;
        let steps: Rc<[_]> = p.steps.into();
        let position = Signal::new(0_usize);
        let spent = Signal::new(0_u64);
        let paused = use_model(p.paused);
        let playback = Loop {
            scope: Scope::new(),
            position,
            spent,
            timer: Signal::new(None),
            steps: steps.clone(),
            step_ms: p.step_ms,
            travel_ms: p.travel_ms,
        };
        let viewport = Visibility::new();
        let visible = p.visible;
        let has_steps = !steps.is_empty();
        let running = move || {
            has_steps
                && viewport.share() > 0.0
                && crate::read(&visible)
                && paused.get() != Some(true)
                && !gui::environment::reduced_motion()
        };
        let first = playback.clone();
        let initial = running.clone();
        gui::on_mounted(move || {
            if initial() {
                first.start();
            }
        });
        let _active = gui::watch(running, move |running, _| {
            if *running {
                playback.start();
            } else {
                playback.stop();
            }
        });
        if let Some(report) = p.on_step_change {
            let report_steps = steps.clone();
            let _report = gui::watch(
                move || position.get(),
                move |position, _| {
                    report.call(if position.is_multiple_of(2) {
                        report_steps.get(position / 2).map(|step| step.id.clone())
                    } else {
                        None
                    });
                },
            );
        }
        let width = Signal::new(0.0);
        let orientation = p.orientation;
        let horizontal = move || {
            orientation == PipelineOrientation::Horizontal
                || (orientation == PipelineOrientation::Auto && width.get() >= 768.0)
        };
        let direction = primitives::use_direction(None);
        let c = crate::use_chatcn();
        let mut diagram = column(4.0)
            .direction(move || direction.tracked())
            .flex_direction(move || {
                if horizontal() {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                }
            })
            .on_measured(move |gui::Placed { bounds, .. }| {
                width.set(bounds.width);
                viewport.update(bounds);
            })
            .role(gui::Role::List)
            .aria_label(Some(p.label.clone()));
        for (index, step) in steps.iter().enumerate() {
            let at = index.saturating_mul(2);
            let lit = move || position.get() == at && !gui::environment::reduced_motion();
            let mut card = frame()
                .flex_grow(1.0)
                .role(gui::Role::ListItem)
                .aria_current(move || lit().then_some(gui::AriaCurrent::Step))
                .border_color(move || if lit() { c.get().primary } else { c.get().border });
            if let Some(icon) = &step.icon {
                card = card.child(icon());
            }
            card = card
                .child(text(step.label.clone()))
                .child(text(step.description.clone()))
                .child(
                    row(5.0).children(
                        step.items
                            .iter()
                            .cloned()
                            .map(|item| text(item).font_family(move || c.mono())),
                    ),
                )
                .child(text(step.meta.clone()));
            diagram = diagram.child(card);
            if index.saturating_add(1) < steps.len() {
                let travel = p.travel_ms.max(1);
                let packets = p.packets;
                let travel_progress = move || {
                    (position.get() == at.saturating_add(1))
                        .then(|| super::section::progress(spent.get(), travel).clamp(0.0, 1.0))
                };
                let rtl = move || direction.tracked() == Direction::Rtl;
                let length = 44.0;
                let track = div()
                    .position(Position::Relative)
                    .aria_hidden(true)
                    .align_self(Align::Center)
                    .flex_shrink(0.0)
                    .width(move || if horizontal() { length } else { 8.0 })
                    .height(move || if horizontal() { 8.0 } else { length })
                    .child(
                        div()
                            .position(Position::Absolute)
                            .background(move || c.get().border)
                            .width(move || if horizontal() { length } else { 1.0 })
                            .height(move || if horizontal() { 1.0 } else { length })
                            .left(move || px(if horizontal() { 0.0 } else { 3.5 }))
                            .top(move || px(if horizontal() { 3.5 } else { 0.0 })),
                    )
                    .child(
                        div()
                            .position(Position::Absolute)
                            .background(move || c.get().primary)
                            .height(move || {
                                if horizontal() {
                                    px(1.0)
                                } else {
                                    pct(100.0 * travel_progress().unwrap_or(0.0))
                                }
                            })
                            .width(move || {
                                if horizontal() {
                                    pct(100.0 * travel_progress().unwrap_or(0.0))
                                } else {
                                    px(1.0)
                                }
                            })
                            .left(move || {
                                if horizontal() && rtl() {
                                    pct(100.0 * (1.0 - travel_progress().unwrap_or(0.0)))
                                } else {
                                    px(if horizontal() { 0.0 } else { 3.5 })
                                }
                            })
                            .top(move || px(if horizontal() { 3.5 } else { 0.0 })),
                    )
                    .children((0..packets).map(|packet| {
                        let spacing = super::section::progress(
                            u64::try_from(packet).unwrap_or(u64::MAX),
                            u64::try_from(packets).unwrap_or(u64::MAX),
                        ) * 0.48;
                        let distance = move || travel_progress().map(|p| (p - spacing) / (1.0 - spacing));
                        div()
                            .position(Position::Absolute)
                            .width(6.0)
                            .height(6.0)
                            .radius(1.5)
                            .background(move || c.get().primary)
                            .opacity(move || {
                                distance().map_or(0.0, |p| (p * 10.0).min((1.0 - p) * 10.0).clamp(0.0, 1.0))
                            })
                            .left(move || {
                                px(if horizontal() {
                                    let t = distance().unwrap_or(0.0).clamp(0.0, 1.0);
                                    let eased = t * t * (3.0 - 2.0 * t);
                                    (length - 6.0) * if rtl() { 1.0 - eased } else { eased }
                                } else {
                                    1.0
                                })
                            })
                            .top(move || {
                                px(if horizontal() {
                                    1.0
                                } else {
                                    let t = distance().unwrap_or(0.0).clamp(0.0, 1.0);
                                    (length - 6.0) * t * t * (3.0 - 2.0 * t)
                                })
                            })
                    }));
                diagram = diagram.child(track);
            }
        }
        let stage = frame()
            .named("pipeline-diagram")
            .child(text(p.label))
            .child(diagram)
            .child(button(
                "pipeline-diagram-pause",
                move || if paused.get() == Some(true) { "Play" } else { "Pause" }.to_owned(),
                move || paused.set(paused.get_untracked() != Some(true)),
            ));
        section(&p.title, &p.description, None, stage, false, false, false)
    })
    .into_element()
}
