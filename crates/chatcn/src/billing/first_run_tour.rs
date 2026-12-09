//! First run tour.

use super::capability_card::{BillingLabels, BillingLocale, card, meter, provide_billing_text, reading, status_line};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bounds, Computed, Div, Element, FocusHandle, NamedKey, Role, Signal, div};
use std::collections::BTreeMap;
use std::rc::Rc;
/// A step in the first-run tour.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TourStep {
    /// Heading shown for the step.
    pub title: String,
    /// Instruction text for the step.
    pub body: String,
    /// Optional identifier of the interface element to highlight.
    pub target: Option<String>,
}

#[derive(Clone, Copy)]
struct TourTargets(Signal<BTreeMap<String, Bounds>>);

/// Registers the bounds of a named app control for a tour step.
#[must_use]
pub fn tour_target(id: impl Into<String>, child: impl IntoElement) -> Element {
    let id = id.into();
    let child = child.into_element();
    once::component(move || {
        let Some(TourTargets(targets)) = gui::use_context::<TourTargets>() else {
            return div().child(child);
        };
        let measure = id.clone();
        gui::component::on_unmounted(move || {
            if targets.is_alive() {
                targets.update(|all| {
                    all.remove(&id);
                });
            }
        });
        div().child(child).on_measured(move |gui::Placed { bounds, .. }| {
            if targets.with_untracked(|all| all.get(&measure) != Some(bounds)) {
                targets.update(|all| {
                    all.insert(measure.clone(), *bounds);
                });
            }
        })
    })
    .into_element()
}

fn spotlight(
    area: Signal<Option<Bounds>>,
    target: impl Fn() -> Option<Bounds> + Copy + 'static,
    keyboard: Signal<bool>,
) -> Div {
    let theme = crate::theme::use_chatcn();
    let rect = move |side| {
        let Some(area) = area.get() else {
            return (0.0, 0.0, 0.0, 0.0);
        };
        let Some(target) = target() else {
            return if side == 0 {
                (0.0, 0.0, area.width, area.height)
            } else {
                (0.0, 0.0, 0.0, 0.0)
            };
        };
        let x = (target.x - area.x - 4.0).clamp(0.0, area.width.max(0.0));
        let y = (target.y - area.y - 4.0).clamp(0.0, area.height.max(0.0));
        let right = (target.x - area.x + target.width + 4.0).clamp(x, area.width.max(x));
        let bottom = (target.y - area.y + target.height + 4.0).clamp(y, area.height.max(y));
        match side {
            0 => (0.0, 0.0, area.width, y),
            1 => (0.0, bottom, area.width, area.height - bottom),
            2 => (0.0, y, x, bottom - y),
            _ => (right, y, area.width - right, bottom - y),
        }
    };
    (0..4).fold(
        div().position(Position::Absolute).inset(0.0).aria_hidden(true),
        |shade, side| {
            shade.child(
                div()
                    .position(Position::Absolute)
                    .left(move || rect(side).0)
                    .top(move || rect(side).1)
                    .width(move || rect(side).2)
                    .height(move || rect(side).3)
                    .transition(Properties::WIDTH | Properties::HEIGHT | Properties::INSET)
                    .duration_ms(move || {
                        if keyboard.get() || crate::motion::reduced() {
                            0.0
                        } else {
                            360.0
                        }
                    })
                    .ease(crate::motion::EASE_OUT)
                    .background(move || theme.get().fg.opacity(0.35)),
            )
        },
    )
}

/// Inputs and application actions for first run tour.
#[non_exhaustive]
#[derive(Clone)]
pub struct FirstRunTourProps {
    labels: BillingLabels,
    locale: BillingLocale,
    steps: Value<Vec<TourStep>>,
    open: Value<Option<bool>>,
    default_open: bool,
    step: Value<Option<usize>>,
    default_step: usize,
    storage_key: Value<Option<String>>,
    back_label: Value<String>,
    next_label: Value<String>,
    done_label: Value<String>,
    children: Option<Element>,
    skip_label: Value<String>,
    rtl: Value<bool>,
    on_open_change: Option<Rc<dyn Fn(bool)>>,
    on_step_change: Option<Rc<dyn Fn(usize)>>,
    on_finish: Option<Rc<dyn Fn()>>,
    on_skip: Option<Rc<dyn Fn(usize)>>,
    on_remember: Option<Rc<dyn Fn(String, usize)>>,
}

impl Default for FirstRunTourProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            steps: Value::Fixed(Vec::new()),
            open: Value::Fixed(None),
            default_open: true,
            step: Value::Fixed(None),
            default_step: 0,
            storage_key: Value::Fixed(None),
            back_label: Value::Fixed("Back".to_owned()),
            next_label: Value::Fixed("Next".to_owned()),
            done_label: Value::Fixed("Finish".to_owned()),
            children: None,
            skip_label: Value::Fixed("Skip".to_owned()),
            rtl: Value::Fixed(false),
            on_open_change: None,
            on_step_change: None,
            on_finish: None,
            on_skip: None,
            on_remember: None,
        }
    }
}

impl FirstRunTourProps {
    /// Overrides the default Billing copy.
    #[must_use]
    pub fn labels(mut self, labels: BillingLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Supplies the application's locale formatters.
    #[must_use]
    pub fn locale(mut self, locale: BillingLocale) -> Self {
        self.locale = locale;
        self
    }

    /// Sets the steps.
    #[must_use]
    pub fn steps<M>(mut self, value: impl IntoValue<Vec<TourStep>, M>) -> Self {
        self.steps = value.into_value();
        self
    }

    /// Sets the open.
    #[must_use]
    pub fn open<M>(mut self, value: impl IntoValue<Option<bool>, M>) -> Self {
        self.open = value.into_value();
        self
    }

    /// Sets the default open.
    #[must_use]
    pub fn default_open(mut self, value: bool) -> Self {
        self.default_open = value;
        self
    }

    /// Sets the step.
    #[must_use]
    pub fn step<M>(mut self, value: impl IntoValue<Option<usize>, M>) -> Self {
        self.step = value.into_value();
        self
    }

    /// Sets the default step.
    #[must_use]
    pub fn default_step(mut self, value: usize) -> Self {
        self.default_step = value;
        self
    }

    /// Sets the storage key.
    #[must_use]
    pub fn storage_key<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.storage_key = value.into_value();
        self
    }

    /// Sets the back label.
    #[must_use]
    pub fn back_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.back_label = value.into_value();
        self
    }

    /// Sets the next label.
    #[must_use]
    pub fn next_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.next_label = value.into_value();
        self
    }

    /// Sets the done label.
    #[must_use]
    pub fn done_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.done_label = value.into_value();
        self
    }

    /// Sets the children.
    #[must_use]
    pub fn children(mut self, value: Option<Element>) -> Self {
        self.children = value;
        self
    }

    /// Sets the skip label.
    #[must_use]
    pub fn skip_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.skip_label = value.into_value();
        self
    }

    /// Sets the rtl.
    #[must_use]
    pub fn rtl<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.rtl = value.into_value();
        self
    }

    /// Registers the on open change handler.
    #[must_use]
    pub fn on_open_change(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on step change handler.
    #[must_use]
    pub fn on_step_change(mut self, handler: impl Fn(usize) + 'static) -> Self {
        self.on_step_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on finish handler.
    #[must_use]
    pub fn on_finish(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_finish = Some(Rc::new(handler));
        self
    }

    /// Registers the on skip handler.
    #[must_use]
    pub fn on_skip(mut self, handler: impl Fn(usize) + 'static) -> Self {
        self.on_skip = Some(Rc::new(handler));
        self
    }

    /// Registers the on remember handler.
    #[must_use]
    pub fn on_remember(mut self, handler: impl Fn(String, usize) + 'static) -> Self {
        self.on_remember = Some(Rc::new(handler));
        self
    }
}

/// Mounts first run tour.
#[must_use]
pub fn first_run_tour(props: FirstRunTourProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let steps = Computed::new(move || crate::read(&props.steps));
        let open = Computed::new(move || crate::read(&props.open));
        let default_open = props.default_open;
        let step = Computed::new(move || crate::read(&props.step));
        let default_step = props.default_step;
        let storage_key = Computed::new(move || crate::read(&props.storage_key));
        let back_label = Computed::new(move || crate::read(&props.back_label));
        let next_label = Computed::new(move || crate::read(&props.next_label));
        let done_label = Computed::new(move || crate::read(&props.done_label));
        let children = props.children;
        let skip_label = Computed::new(move || crate::read(&props.skip_label));
        let rtl = Computed::new(move || crate::read(&props.rtl));
        let on_open_change = props.on_open_change;
        let on_step_change = props.on_step_change;
        let on_finish = props.on_finish;
        let on_skip = props.on_skip;
        let on_remember = props.on_remember;
        let local_open = Signal::new(default_open);
        let local_index = Signal::new(default_step);
        let visible = move || open.get().unwrap_or_else(|| local_open.get()) && !steps.with(Vec::is_empty);
        let targets = Signal::new(BTreeMap::<String, Bounds>::new());
        gui::provide(TourTargets(targets));
        let area = Signal::new(None::<Bounds>);
        let has_app = children.is_some();
        let current = move || {
            step.get()
                .unwrap_or_else(|| local_index.get())
                .min(steps.with(Vec::len).saturating_sub(1))
        };
        let entry = Computed::new(move || steps.with(|rows| rows.get(current()).cloned()));
        let target = move || {
            entry.with(|entry| {
                entry
                    .as_ref()
                    .and_then(|entry| entry.target.as_ref())
                    .and_then(|id| targets.with(|all| all.get(id).copied()))
            })
        };
        let is_last = move || current().saturating_add(1) >= steps.with(Vec::len);
        let keyboard_motion = Signal::new(false);
        let set_page = Rc::new(move |next, by_keyboard| {
            keyboard_motion.set(by_keyboard);
            if step.get().is_none() {
                local_index.set(next);
            }
            if let Some(handler) = &on_step_change {
                handler(next);
            }
            if let (Some(key), Some(remember)) = (storage_key.get(), &on_remember) {
                remember(key, next);
            }
        });
        let guard = crate::evals::scores_parts::OnePress::new(visible);
        let close = Rc::new(move |complete| {
            if !visible() || !guard.take() {
                return;
            }
            if open.get().is_none() {
                local_open.set(false);
            }
            if let Some(handler) = &on_open_change {
                handler(false);
            }
            if complete {
                if let Some(handler) = &on_finish {
                    handler();
                }
            } else if let Some(handler) = &on_skip {
                handler(current());
            }
        });
        card("first-run-tour")
            .position(Position::Relative)
            .on_measured(move |gui::Placed { bounds, .. }| {
                if area.get_untracked() != Some(*bounds) {
                    area.set(Some(*bounds));
                }
            })
            .child(div().inert(visible).child(children))
            .child(show(
                move || has_app && visible(),
                move || spotlight(area, target, keyboard_motion),
            ))
            .child(show(
                move || visible() && entry.get().is_some(),
                move || {
                    let back = set_page.clone();
                    let forward = set_page.clone();
                    let keyboard = set_page.clone();
                    let done = close.clone();
                    let escape = close.clone();
                    let skip = close.clone();
                    let focus = FocusHandle::new();
                    let back_focus = FocusHandle::new();
                    let skip_focus = FocusHandle::new();
                    let previous = gui::untrack(gui::focus::focused);
                    let _step_focus = gui::watch(current, move |_, _| focus.focus());
                    gui::component::on_mounted(move || focus.focus());
                    gui::component::on_unmounted(move || {
                        if focus.is_focused()
                            || back_focus.is_focused()
                            || skip_focus.is_focused()
                            || gui::focus::focused().is_none()
                        {
                            gui::focus::set_focus(previous, false);
                        }
                    });
                    card("first-run-tour-step")
                        .position(if has_app {
                            Position::Absolute
                        } else {
                            Position::Relative
                        })
                        .transition(Properties::INSET)
                        .duration_ms(move || {
                            if keyboard_motion.get() || crate::motion::reduced() {
                                0.0
                            } else {
                                360.0
                            }
                        })
                        .ease(crate::motion::EASE_OUT)
                        .when(has_app, |view| {
                            view.left(16.0).right(16.0).top(move || {
                                let Some(area) = area.get() else {
                                    return 16.0;
                                };
                                let Some(target) = target() else {
                                    return (area.height / 2.0 - 84.0).max(0.0);
                                };
                                let relative = target.y - area.y;
                                if relative > area.height / 2.0 {
                                    (relative - 165.0).max(0.0)
                                } else {
                                    (relative + target.height + 10.0).max(0.0)
                                }
                            })
                        })
                        .role(Role::Dialog)
                        .aria_label(move || entry.with(|entry| entry.as_ref().map(|entry| entry.title.clone())))
                        .on_key_down(move |event| {
                            let right = event.is(NamedKey::ArrowRight);
                            let left = event.is(NamedKey::ArrowLeft);
                            if event.is(NamedKey::Tab) {
                                let before = current() > 0;
                                let next = if event.modifiers.shift {
                                    if skip_focus.is_focused() {
                                        focus
                                    } else if focus.is_focused() && before {
                                        back_focus
                                    } else {
                                        skip_focus
                                    }
                                } else if focus.is_focused() {
                                    skip_focus
                                } else if skip_focus.is_focused() && before {
                                    back_focus
                                } else {
                                    focus
                                };
                                next.focus();
                            } else if event.is(NamedKey::Escape) {
                                escape(false);
                            } else if right || left {
                                if right != rtl.get() {
                                    if !is_last() {
                                        keyboard(current().saturating_add(1), true);
                                    }
                                } else if current() > 0 {
                                    keyboard(current().saturating_sub(1), true);
                                }
                            } else {
                                return false;
                            }
                            true
                        })
                        .child(status_line(move || {
                            words.message(
                                "{0} of {1}",
                                &[
                                    ("0", format!("{}", current().saturating_add(1))),
                                    ("1", format!("{}", steps.with(Vec::len))),
                                ],
                            )
                        }))
                        .child(meter(move || {
                            let n = u32::try_from(steps.with(Vec::len)).ok()?;
                            let at = u32::try_from(current().saturating_add(1)).ok()?;
                            Some(f64::from(at) / f64::from(n))
                        }))
                        .child(
                            reading(move || {
                                entry.with(|entry| entry.as_ref().map_or_else(String::new, |entry| entry.title.clone()))
                            })
                            .font_weight(600),
                        )
                        .child(reading(move || {
                            entry.with(|entry| entry.as_ref().map_or_else(String::new, |entry| entry.body.clone()))
                        }))
                        .child(
                            shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                .named("first-run-tour-back")
                                .track_focus(back_focus)
                                .disabled(move || current() == 0)
                                .on_click(move |_| back(current().saturating_sub(1), false))
                                .child(reading(move || back_label.get())),
                        )
                        .child(
                            shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Sm)
                                .named("first-run-tour-next")
                                .track_focus(focus)
                                .on_click(move |_| {
                                    if is_last() {
                                        done(true);
                                    } else {
                                        forward(current().saturating_add(1), false);
                                    }
                                })
                                .child(reading(
                                    move || if is_last() { done_label.get() } else { next_label.get() },
                                )),
                        )
                        .child(
                            shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                .named("first-run-tour-skip")
                                .track_focus(skip_focus)
                                .on_click(move |_| skip(false))
                                .child(reading(move || skip_label.get())),
                        )
                },
            ))
    })
    .into_element()
}
