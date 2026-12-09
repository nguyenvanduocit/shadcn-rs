//! Marketing demonstrations selected with accessible tabs.
use super::section::{Slot, Visibility, after, column, frame, section};
use gui::component::once::{component, use_model};
use gui::prelude::*;
use gui::{Bind, Element, Interaction, Scope, Signal, div, text};
use std::rc::Rc;

/// A named demonstration factory. The selected panel owns the mounted demo.
#[derive(Clone)]
pub struct UseCaseItem {
    /// Stable identifier.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Supporting description.
    pub description: String,
    /// Optional icon factory.
    pub icon: Option<Slot>,
    /// Builds this tab’s demo.
    pub demo: Slot,
}

/// Tab selection and autoplay settings.
#[derive(Clone)]
#[non_exhaustive]
pub struct UseCaseSwitcherProps {
    /// Heading shown above the demo.
    pub title: String,
    /// Supporting description.
    pub description: String,
    /// Entries shown in this group.
    pub items: Vec<UseCaseItem>,
    /// Value displayed with the label.
    pub value: Option<Bind<String>>,
    /// Whether playback begins automatically.
    pub autoplay: bool,
    /// Delay between automatic advances in milliseconds.
    pub interval: u64,
    /// Display label.
    pub label: String,
    /// Stage height in logical pixels.
    pub height: f32,
    /// Host visibility gate for playback.
    pub visible: gui::value::Value<bool>,
}
impl Default for UseCaseSwitcherProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            items: Vec::new(),
            value: None,
            autoplay: true,
            interval: 8000,
            label: "Use cases".to_owned(),
            height: 440.0,
            visible: gui::value::Value::Fixed(true),
        }
    }
}
impl UseCaseSwitcherProps {
    setters!(title: String, description: String, items: Vec<UseCaseItem>, autoplay: bool,
        interval: u64, label: String, height: f32);
    /// Set the value binding.
    pub fn value(mut self, value: impl Into<Bind<String>>) -> Self {
        self.value = Some(value.into());
        self
    }
    /// Set the visible binding.
    pub fn visible<M>(mut self, value: impl gui::value::IntoValue<bool, M>) -> Self {
        self.visible = value.into_value();
        self
    }
}

#[derive(Clone)]
struct Cycle {
    scope: Scope,
    selected: gui::component::once::UseModel<String>,
    ids: Rc<[String]>,
    elapsed: Signal<u64>,
    timer: Signal<Option<gui::clock::TimerId>>,
    interval: u64,
}
impl Cycle {
    fn stop(&self) {
        if let Some(timer) = self.timer.get_untracked() {
            gui::clock::cancel(timer);
        }
        self.timer.set(None);
    }

    fn start(&self) {
        self.stop();
        let delay = self.interval.saturating_sub(self.elapsed.get_untracked()).clamp(1, 32);
        let next = self.clone();
        self.timer.set(Some(after(self.scope, delay, move || {
            let elapsed = next.elapsed.get_untracked().saturating_add(delay);
            if elapsed >= next.interval {
                next.elapsed.set(0);
                let current = next.selected.get_untracked();
                let following = next
                    .ids
                    .iter()
                    .position(|id| Some(id) == current.as_ref())
                    .and_then(|index| next.ids.get(index.saturating_add(1)))
                    .or_else(|| next.ids.first());
                if let Some(id) = following {
                    next.selected.set(id.clone());
                }
            } else {
                next.elapsed.set(elapsed);
            }
            if next.scope.is_alive() {
                next.start();
            }
        })));
    }
}

/// Mount the use case switcher.
#[must_use]
pub fn use_case_switcher(props: UseCaseSwitcherProps) -> Element {
    component(move || {
        let p = props;
        let items: Rc<[_]> = p.items.into();
        let default = items.first().map_or_else(String::new, |item| item.id.clone());
        let selected = use_model(p.value.unwrap_or_else(|| Bind::default_value(default)));
        let interaction = Interaction::new();
        let elapsed = Signal::new(0);
        let interval = p.interval.max(1);
        let cycle = Cycle {
            scope: Scope::new(),
            selected,
            ids: items.iter().map(|item| item.id.clone()).collect(),
            elapsed,
            timer: Signal::new(None),
            interval,
        };
        let viewport = Visibility::new();
        let visible = p.visible;
        let active = p.autoplay && items.len() > 1;
        let running = move || {
            active
                && viewport.share() > 0.0
                && crate::read(&visible)
                && !gui::environment::reduced_motion()
                && !interaction.hovered()
                && !interaction.focus_within()
        };
        let first = cycle.clone();
        let initial = running.clone();
        gui::on_mounted(move || {
            if initial() {
                first.start();
            }
        });
        let _active = gui::watch(running, move |running, _| {
            if *running {
                cycle.start();
            } else {
                cycle.stop();
            }
        });
        let _selected = gui::watch(move || selected.get(), move |_, _| elapsed.set(0));
        let label = p.label;
        let height = p.height;
        let t = crate::use_chatcn();
        let width = Signal::new(0.0);
        let wide = move || width.get() >= 896.0;
        let direction = primitives::use_direction(None);
        // The styled tabs wrapper fixes its orientation at mount.
        let tabs = primitives::tabs::Tabs::new(
            selected,
            move || {
                primitives::tabs::TabsOptions::default().orientation(if wide() {
                    Axis::Vertical
                } else {
                    Axis::Horizontal
                })
            },
            direction,
        );
        let mut list = column(4.0)
            .flex_direction(move || {
                if wide() {
                    FlexDirection::Column
                } else {
                    FlexDirection::Row
                }
            })
            .overflow_x(move || if wide() { Overflow::Visible } else { Overflow::Scroll })
            .aria_label(Some(label));
        let mut panels = column(0.0).flex_grow(1.0).min_width(0.0);
        for item in items.iter() {
            let id = item.id.clone();
            let selected_tab = tabs.selection(&id);
            let mut trigger = column(4.0)
                .named("use-case-switcher-tab")
                .min_height(44.0)
                .flex_shrink(0.0)
                .padding(8.0)
                .radius(move || t.get().radius.md)
                .background(move || selected_tab.get().then(|| t.get().card));
            if let Some(icon) = &item.icon {
                trigger = trigger.child(icon());
            }
            let description = item.description.clone();
            trigger = trigger
                .child(text(item.label.clone()))
                .child(gui::component::show(wide, move || {
                    text(description.clone()).text_color(move || t.get().fg_muted)
                }))
                .child(
                    div()
                        .height(1.0)
                        .aria_hidden(true)
                        .background(move || t.get().primary)
                        .width(move || {
                            pct(if !selected_tab.get() {
                                0.0
                            } else if !active || gui::environment::reduced_motion() {
                                100.0
                            } else {
                                100.0 * super::section::progress(elapsed.get(), interval)
                            })
                        }),
                );
            list = list.child(tabs.trigger(
                trigger,
                id.clone(),
                primitives::Availability::Enabled,
                gui::FocusHandle::new(),
            ));
            let demo = item.demo.clone();
            let description = item.description.clone();
            panels = panels.child(
                tabs.panel(
                    column(8.0)
                        .min_height(height)
                        .child(component(move || {
                            let mut demo = column(0.0).child(demo());
                            if gui::focus::modality() != gui::Modality::Keyboard && !gui::environment::reduced_motion()
                            {
                                demo = demo.animation(crate::motion::fade_in(0.2));
                            }
                            demo
                        }))
                        .child(gui::component::show(
                            move || !wide(),
                            move || text(description.clone()).text_color(move || t.get().fg_muted),
                        )),
                    &id,
                ),
            );
        }
        let stage = frame()
            .named("use-case-switcher")
            .direction(move || direction.tracked())
            .interaction(interaction)
            .on_measured(move |gui::Placed { bounds, .. }| {
                width.set(bounds.width);
                viewport.update(bounds);
            })
            .flex_direction(move || {
                if wide() {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                }
            })
            .child(tabs.list(list))
            .child(panels);
        section(&p.title, &p.description, None, stage, false, false, false)
    })
    .into_element()
}
