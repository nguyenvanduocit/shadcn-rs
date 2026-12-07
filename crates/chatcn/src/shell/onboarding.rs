//! An inline or modal sequence of welcome steps.

use super::shell_parts::{action, card, col, control, modal, row};
use super::shell_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Bounds, Callback, Element, IntoElement};
use gui::{Computed, Key, NamedKey, Role, text_bound};

/// A welcome step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnboardingStep {
    /// Stable step id.
    pub id: String,
    /// Heading.
    pub title: String,
    /// Explanation.
    pub description: String,
}

/// Where the flow appears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnboardingVariant {
    /// Modal focus scope.
    #[default]
    Dialog,
    /// Inside the containing screen.
    Inline,
}

/// One setup task.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnboardingTask {
    /// Stable task id.
    pub id: String,
    /// Task title.
    pub title: String,
    /// Additional explanation.
    pub description: String,
    /// Completion state.
    pub done: bool,
    /// Optional action callback.
    pub action: Option<Callback<()>>,
}

impl Eq for OnboardingTask {}

/// A collapsible progress checklist.
#[derive(Clone)]
#[non_exhaustive]
pub struct OnboardingChecklistProps {
    /// Setup tasks.
    pub tasks: Value<Vec<OnboardingTask>>,
    /// Heading while incomplete.
    pub title: Value<String>,
    /// Heading when complete.
    pub done_title: Value<String>,
    /// Expansion state.
    pub open: Bind<bool>,
    /// Dismissal callback.
    pub on_dismiss: Option<Callback<()>>,
}
impl Default for OnboardingChecklistProps {
    fn default() -> Self {
        Self {
            tasks: Value::Fixed(Vec::new()),
            title: Value::Fixed("Get set up".into()),
            done_title: Value::Fixed("You are all set".into()),
            open: Bind::default_value(true),
            on_dismiss: None,
        }
    }
}
impl OnboardingChecklistProps {
    reactive!(tasks: Vec<OnboardingTask>, title: String, done_title: String);
    binding!(open, bool, open_model, default_open, on_open_change);
    handler!(on_dismiss: ());
}

/// Render the setup checklist.
pub fn onboarding_checklist(props: OnboardingChecklistProps) -> Element {
    component(move || {
        let open = use_model(props.open);
        let tasks = props.tasks;
        let progress = tasks.clone();
        let counts = {
            let tasks = tasks.clone();
            Computed::new(move || {
                let all = read(&tasks);
                (all.iter().filter(|task| task.done).count(), all.len())
            })
        };
        let c = crate::use_chatcn();
        card()
            .named("onboarding-checklist")
            .child(
                control("onboarding-checklist-toggle", move || {
                    let tasks = read(&progress);
                    let done = tasks.iter().filter(|task| task.done).count();
                    if done == tasks.len() {
                        read(&props.done_title)
                    } else {
                        format!("{} · {done}/{}", read(&props.title), tasks.len())
                    }
                })
                .on_click(move |_| open.set(!open.get_untracked().unwrap_or_default())),
            )
            .children(props.on_dismiss.into_iter().map(|f| {
                action("onboarding-dismiss", "Dismiss", move || {
                    f.call(());
                })
            }))
            .child(show(
                move || open.get().unwrap_or_default(),
                move || {
                    let tasks = tasks.clone();
                    col(4.0)
                        .child(
                            gui::div()
                                .named("onboarding-checklist-progress")
                                .role(Role::ProgressIndicator)
                                .aria_label("Setup progress")
                                .aria_value_range(move || {
                                    let (done, total) = counts.get();
                                    gui::ValueRange::default()
                                        .min(0.0)
                                        .max(f64::from(u32::try_from(total).unwrap_or(u32::MAX)))
                                        .now(Some(f64::from(u32::try_from(done).unwrap_or(u32::MAX))))
                                        .text(Some(format!("{done} of {total} tasks done")))
                                })
                                .height(4.0)
                                .radius(2.0)
                                .background(move || c.get().inset)
                                .child(
                                    gui::div()
                                        .height(4.0)
                                        .radius(2.0)
                                        .background(move || c.get().accent)
                                        .width(move || {
                                            let (done, total) = counts.get();
                                            let done = u16::try_from(done).unwrap_or(u16::MAX);
                                            let total = u16::try_from(total).unwrap_or(u16::MAX).max(1);
                                            pct(100.0 * f32::from(done) / f32::from(total))
                                        }),
                                ),
                        )
                        .child(each(
                            move || read(&tasks),
                            |task| task.id.clone(),
                            |item| {
                                control("onboarding-task", move || {
                                    item.with_item(|task| {
                                        format!("{} {}", if task.done { "✓" } else { "○" }, task.title)
                                    })
                                })
                                .child(text_bound(move || item.with_item(|task| task.description.clone())))
                                .disabled(move || item.with_item(|task| task.action.is_none()))
                                .on_click(move |_| {
                                    if let Some(f) = item.with_item(|task| task.action.clone()) {
                                        f.call(());
                                    }
                                })
                            },
                        ))
                },
            ))
    })
    .into_element()
}

/// A tour step and the named target it describes.
#[derive(Clone, Debug, PartialEq)]
pub struct OnboardingTourStep {
    /// Stable step id.
    pub id: String,
    /// Target bounds relative to the containing screen.
    pub target: Bounds,
    /// Preferred side of the highlighted target.
    pub side: gui::Side,
    /// Heading.
    pub title: String,
    /// Explanation.
    pub description: String,
}

/// Settings for the capability tour.
#[derive(Clone)]
#[non_exhaustive]
pub struct OnboardingTourProps {
    /// The screen underneath the coach mark and highlight.
    pub children: Option<Element>,
    /// Steps and target bounds.
    pub steps: Value<Vec<OnboardingTourStep>>,
    /// Tour visibility.
    pub open: Bind<bool>,
    /// Current step.
    pub step: Bind<usize>,
    /// Final step callback.
    pub on_complete: Option<Callback<()>>,
    /// Skip callback.
    pub on_skip: Option<Callback<()>>,
    /// Final action label.
    pub done_label: Value<String>,
    /// Forward label.
    pub next_label: Value<String>,
    /// Back label.
    pub back_label: Value<String>,
    /// Skip label.
    pub skip_label: Value<String>,
}
impl Default for OnboardingTourProps {
    fn default() -> Self {
        Self {
            children: None,
            steps: Value::Fixed(Vec::new()),
            open: Bind::default_value(true),
            step: Bind::default_value(0),
            on_complete: None,
            on_skip: None,
            done_label: Value::Fixed("Done".into()),
            next_label: Value::Fixed("Next".into()),
            back_label: Value::Fixed("Back".into()),
            skip_label: Value::Fixed("Skip".into()),
        }
    }
}
impl OnboardingTourProps {
    setters!(children: Option<Element>);
    reactive!(steps: Vec<OnboardingTourStep>, done_label: String, next_label: String, back_label: String, skip_label: String);
    binding!(open, bool, open_model, default_open, on_open_change);
    binding!(step, usize, step_model, default_step, on_step_change);
    handler!(on_complete: (), on_skip: ());
}

fn coach_origin(step: &OnboardingTourStep) -> (f32, f32) {
    let (width, height) = gui::environment::window_size().unwrap_or((640.0, 480.0));
    let b = step.target;
    let (x, y) = match step.side {
        gui::Side::Top => (b.x, b.y - 160.0),
        gui::Side::Bottom => (b.x, b.bottom() + 8.0),
        gui::Side::Left => (b.x - 288.0, b.y),
        gui::Side::Right => (b.right() + 8.0, b.y),
    };
    (
        x.clamp(0.0, (width - 280.0).max(0.0)),
        y.clamp(0.0, (height - 160.0).max(0.0)),
    )
}

/// Show one nonmodal coach mark and its target ring.
pub fn onboarding_tour(props: OnboardingTourProps) -> Element {
    component(move || {
        let open = use_model(props.open);
        let step = use_model(props.step);
        let steps = Computed::new(move || read(&props.steps));
        let index = move || steps.with(|all| step.get().unwrap_or_default().min(all.len().saturating_sub(1)));
        let selected = Computed::new(move || steps.with(|all| all.get(index()).cloned()));
        let moving = move || open.get().unwrap_or_default() && selected.with(Option::is_some);
        let skip = move || {
            if !gui::untrack(moving) {
                return;
            }
            if let Some(f) = &props.on_skip {
                f.call(());
            }
            open.set(false);
        };
        let skip_key = skip.clone();
        let next = move || {
            let current = gui::untrack(index);
            if current.saturating_add(1) < steps.with_untracked(Vec::len) {
                step.set(current.saturating_add(1));
            } else {
                if let Some(f) = &props.on_complete {
                    f.call(());
                }
                open.set(false);
            }
        };
        let back = move || step.set(gui::untrack(index).saturating_sub(1));
        let c = crate::use_chatcn();
        col(0.0)
            .named("onboarding-tour")
            .position(Position::Relative)
            .on_window_key(move |e| {
                if e.key == Key::Named(NamedKey::Escape) && gui::untrack(moving) {
                    skip_key();
                    true
                } else {
                    false
                }
            })
            .children(props.children)
            .child(show(moving, move || {
                let title = props.done_label.clone();
                let forward = props.next_label.clone();
                let back_label = props.back_label.clone();
                let skip_label = props.skip_label.clone();
                let next_key = next.clone();
                let next = next.clone();
                let skip = skip.clone();
                let target = move || selected.with(|s| s.as_ref().map(|s| s.target).unwrap_or_default());
                let origin = move || selected.with(|s| s.as_ref().map(coach_origin).unwrap_or_default());
                col(0.0)
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .child(
                        gui::div()
                            .named("onboarding-tour-ring")
                            .position(Position::Absolute)
                            .left(move || target().x)
                            .top(move || target().y)
                            .width(move || target().width)
                            .height(move || target().height)
                            .border(1.0)
                            .border_color(move || c.get().accent)
                            .radius(move || c.get().radius.md),
                    )
                    .child(
                        card()
                            .named("onboarding-coach-mark")
                            .position(Position::Absolute)
                            .left(move || origin().0)
                            .top(move || origin().1)
                            .width(280.0)
                            .focusable()
                            .on_key_down(move |e| match e.key {
                                Key::Named(NamedKey::ArrowLeft) => {
                                    back();
                                    true
                                }
                                Key::Named(NamedKey::ArrowRight | NamedKey::Enter) => {
                                    next_key();
                                    true
                                }
                                _ => false,
                            })
                            .child(
                                text_bound(move || {
                                    selected.with(|s| s.as_ref().map(|s| s.title.clone()).unwrap_or_default())
                                })
                                .font_weight(600),
                            )
                            .child(text_bound(move || {
                                selected.with(|s| s.as_ref().map(|s| s.description.clone()).unwrap_or_default())
                            }))
                            .child(
                                text_bound(move || {
                                    format!("Step {} of {}", index().saturating_add(1), steps.with(Vec::len))
                                })
                                .role(Role::Status),
                            )
                            .child(
                                row(4.0)
                                    .child(
                                        control("onboarding-tour-skip", move || read(&skip_label))
                                            .on_click(move |_| skip()),
                                    )
                                    .child(
                                        control("onboarding-tour-back", move || read(&back_label))
                                            .disabled(move || index() == 0)
                                            .on_click(move |_| back()),
                                    )
                                    .child(
                                        control("onboarding-tour-next", move || {
                                            if index().saturating_add(1) >= steps.with(Vec::len) {
                                                read(&title)
                                            } else {
                                                read(&forward)
                                            }
                                        })
                                        .on_click(move |_| next()),
                                    ),
                            ),
                    )
            }))
    })
    .into_element()
}

/// Configuration for onboarding.
#[non_exhaustive]
#[derive(Clone)]
pub struct OnboardingProps {
    /// Ordered steps.
    pub steps: Value<Vec<OnboardingStep>>,
    /// Inline or modal presentation.
    pub variant: OnboardingVariant,
    /// Dialog visibility.
    pub open: Bind<bool>,
    /// Current step index.
    pub step: Bind<usize>,
    /// Completed the flow.
    pub on_complete: Option<Callback<()>>,
    /// Skipped the flow.
    pub on_skip: Option<Callback<()>>,
    /// Flow name.
    pub label: Value<String>,
    /// Last step button label.
    pub complete_label: Value<String>,
    /// Forward button label.
    pub next_label: Value<String>,
    /// Back button label.
    pub back_label: Value<String>,
    /// Skip button label.
    pub skip_label: Value<String>,
}

impl Default for OnboardingProps {
    fn default() -> Self {
        Self {
            steps: Value::Fixed(Vec::new()),
            variant: OnboardingVariant::Dialog,
            open: Bind::default_value(true),
            step: Bind::default_value(0),
            on_complete: None,
            on_skip: None,
            label: Value::Fixed("Welcome".into()),
            complete_label: Value::Fixed("Done".into()),
            next_label: Value::Fixed("Next".into()),
            back_label: Value::Fixed("Back".into()),
            skip_label: Value::Fixed("Skip".into()),
        }
    }
}

impl OnboardingProps {
    setters!(variant: OnboardingVariant);
    reactive!(steps: Vec<OnboardingStep>, label: String, complete_label: String, next_label: String, back_label: String, skip_label: String);
    handler!(on_complete: (), on_skip: ());
    binding!(open, bool, open_model, default_open, on_open_change);
    binding!(step, usize, step_model, default_step, on_step_change);
}

/// An inline or modal sequence of welcome steps.
pub fn onboarding(props: OnboardingProps) -> Element {
    component(move || {
        let open = use_model(props.open);
        let step = use_model(props.step);
        let steps = props.steps;
        let last = {
            let steps = steps.clone();
            move || read(&steps).len().saturating_sub(1)
        };
        let index = {
            let last = last.clone();
            move || step.get().unwrap_or_default().min(last())
        };
        let next = {
            let on_complete = props.on_complete;
            let last = last.clone();
            let index = index.clone();
            move || {
                let current = gui::untrack(&index);
                if current < gui::untrack(&last) {
                    step.set(current.saturating_add(1));
                } else {
                    if let Some(f) = &on_complete {
                        f.call(());
                    }
                    open.set(false);
                }
            }
        };
        let back = {
            let index = index.clone();
            move || step.set(gui::untrack(&index).saturating_sub(1))
        };
        let skip = move || {
            if let Some(f) = &props.on_skip {
                f.call(());
            }
            open.set(false);
        };
        let step_index = index.clone();
        let selected = Computed::new(move || read(&steps).get(step_index()).cloned());
        let c = crate::use_chatcn();
        let flow = col(12.0)
            .named("onboarding-flow")
            .padding(16.0)
            .on_key_down({
                let next = next.clone();
                let skip = skip.clone();
                let back = back.clone();
                move |e| match e.key {
                    Key::Named(NamedKey::ArrowRight) => {
                        next();
                        true
                    }
                    Key::Named(NamedKey::ArrowLeft) => {
                        back();
                        true
                    }
                    Key::Named(NamedKey::Escape) => {
                        skip();
                        true
                    }
                    _ => false,
                }
            })
            .child(
                text_bound(move || selected.with(|s| s.as_ref().map(|s| s.title.clone()).unwrap_or_default()))
                    .font_weight(600)
                    .role(Role::Status),
            )
            .child(
                text_bound(move || selected.with(|s| s.as_ref().map(|s| s.description.clone()).unwrap_or_default()))
                    .text_color(move || c.get().fg_muted),
            )
            .child(
                row(6.0)
                    .child(control("onboarding-skip", move || read(&props.skip_label)).on_click(move |_| skip()))
                    .child(
                        control("onboarding-back", move || read(&props.back_label))
                            .disabled({
                                let index = index.clone();
                                move || index() == 0
                            })
                            .on_click(move |_| back()),
                    )
                    .child(
                        control("onboarding-next", move || {
                            if index() == last() {
                                read(&props.complete_label)
                            } else {
                                read(&props.next_label)
                            }
                        })
                        .on_click(move |_| next()),
                    ),
            );
        match props.variant {
            OnboardingVariant::Inline => card().child(flow),
            OnboardingVariant::Dialog => col(0.0).child(modal(
                shadcn::dialog(text_bound(move || read(&props.label)), move |p| {
                    p.named("onboarding-dialog").child(flow)
                })
                .trigger(control("onboarding-trigger", || "Welcome".into())),
                open,
            )),
        }
    })
    .into_element()
}
