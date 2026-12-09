//! Presence fan interaction.

use super::run_check::{column, note, row};
use super::swipe_reply::MicrointeractionContent;
use gui::component::once;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Key, NamedKey, Role, Signal, div};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
/// A person or agent currently viewing the document.
pub struct PresenceFanPerson {
    /// Stable person id.
    pub id: String,
    /// Full name used by accessibility.
    pub name: String,
    /// Avatar initials.
    pub initials: String,
    /// Live cursor colour.
    pub color: Option<gui::Color>,
}
impl PresenceFanPerson {
    /// Create an avatar from a name and initials.
    pub fn new(id: impl Into<String>, name: impl Into<String>, initials: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            initials: initials.into(),
            color: None,
        }
    }
}
impl Eq for PresenceFanPerson {}
fn face(person: impl Fn() -> PresenceFanPerson + Copy + 'static, open: bool) -> gui::Div {
    let c = crate::use_chatcn();
    div()
        .aria_hidden(true)
        .width(34.0)
        .height(34.0)
        .radius(17.0)
        .display(Display::Flex)
        .justify_content(Justify::Center)
        .align_items(Align::Center)
        .background(move || c.get().inset)
        .border(if open { 2.0 } else { 1.0 })
        .border_color(move || person().color.unwrap_or_else(|| c.get().border))
        .child(
            gui::text_bound(move || person().initials)
                .font_weight(650)
                .text_size(11.0),
        )
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct PresenceFanProps {
    /// people setting.
    pub people: Vec<PresenceFanPerson>,
    /// shown setting.
    pub shown: usize,
    /// action setting.
    pub action: Option<MicrointeractionContent>,
    /// open setting.
    pub open: Option<bool>,
    /// on open change setting.
    pub on_open_change: Option<gui::Callback<bool>>,
    /// highlighted setting.
    pub highlighted: Option<String>,
}
impl Default for PresenceFanProps {
    fn default() -> Self {
        Self {
            people: Default::default(),
            shown: 5,
            action: Default::default(),
            open: Default::default(),
            on_open_change: None,
            highlighted: Default::default(),
        }
    }
}
impl PresenceFanProps {
    setters!(people: Vec<PresenceFanPerson>, shown: usize, action: Option<MicrointeractionContent>, open: Option<bool>, highlighted: Option<String>);
    /// Install the on open change callback.
    #[must_use]
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the presence fan.
pub fn presence_fan<M>(props: impl IntoValue<PresenceFanProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let hover = Signal::new(false);
        let focus = gui::FocusHandle::new();
        let dismissed = Signal::new(false);
        let local = move || (hover.get() || focus.is_focused()) && !dismissed.get();
        let open = move || p.with(|p| p.open).unwrap_or_else(local);
        let _intent = gui::watch(local, move |open, _| {
            if let Some(f) = source.now(|p| p.on_open_change.clone()) {
                let _ = f.call(*open);
            }
        });
        let people = Computed::new(move || {
            p.with(|p| {
                let mut seen = std::collections::HashSet::new();
                p.people
                    .iter()
                    .rev()
                    .filter(|x| seen.insert(x.id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
            })
        });
        let shown = move || p.with(|p| p.shown).min(people.with(Vec::len));
        let folded = Computed::new(move || people.with(|v| v.iter().take(shown()).cloned().collect()));
        let (start, tick) = super::run_check::timed_phase(open, move |_, next| {
            let n = if *next { people.with(Vec::len) } else { shown() };
            Some(Duration::from_millis(
                280_u64.saturating_add(
                    u64::try_from(n.saturating_sub(1))
                        .unwrap_or(u64::MAX)
                        .saturating_mul(if *next { 35 } else { 22 }),
                ),
            ))
        });
        column()
            .named("presence-fan")
            .position(Position::Relative)
            .on_hover(move |over| {
                hover.set(over);
                if !over {
                    dismissed.set(false);
                }
            })
            .on_key_down(move |e| {
                if e.key == Key::Named(NamedKey::Escape) && open() {
                    dismissed.set(true);
                    if p.with(|p| p.open.is_some())
                        && let Some(f) = source.now(|p| p.on_open_change.clone())
                    {
                        let _ = f.call(false);
                    }
                    true
                } else {
                    false
                }
            })
            .child(
                row()
                    .child(
                        div()
                            .named("presence-fan-stack")
                            .track_focus(focus)
                            .role(Role::Group)
                            .aria_label(move || {
                                people.with(|v| {
                                    format!(
                                        "{} viewing: {}",
                                        v.len(),
                                        v.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")
                                    )
                                })
                            })
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(2.0)
                            .child(each(
                                move || folded.get(),
                                |x: &PresenceFanPerson| x.id.clone(),
                                move |item| face(move || item.item(), false),
                            ))
                            .child(show(
                                move || people.with(Vec::len) > shown(),
                                move || {
                                    note(move || format!("+{}", people.with(Vec::len).saturating_sub(shown())))
                                        .aria_hidden(true)
                                },
                            )),
                    )
                    .child(dynamic_view(
                        move || p.with(|p| p.action.clone()),
                        |part| div().child(part.map(|part| part.render())),
                    )),
            )
            .child(show(open, move || {
                row()
                    .named("presence-fan-open")
                    .aria_hidden(true)
                    .flex_wrap(true)
                    .gap(8.0)
                    .padding_y(8.0)
                    .child(each(
                        move || people.get(),
                        |item| item.id.clone(),
                        move |item| {
                            let hot = Signal::new(false);
                            let emphasis = move || {
                                hot.get() || p.with(|p| p.highlighted.as_ref().is_some_and(|id| *id == item.key()))
                            };
                            let arc = move || {
                                let index = crate::generative_ui::parts::fcount(item.index());
                                let n = crate::generative_ui::parts::fcount(people.with(Vec::len));
                                let dist = (index - (n - 1.0) / 2.0).abs();
                                let t = start.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |at| {
                                    ((tick.get().saturating_sub(at).as_secs_f32() - dist * 0.035) / 0.28)
                                        .clamp(0.0, 1.0)
                                });
                                let y = (dist.min(4.0) * 4.0 - 12.0) * crate::motion::EASE_OUT.at(t);
                                gui::style::Calc::px(if crate::motion::reduced() {
                                    0.0
                                } else {
                                    y - if emphasis() { 6.0 } else { 0.0 }
                                })
                            };
                            column()
                                .on_hover(move |on| hot.set(on))
                                .align_items(Align::Center)
                                .gap(3.0)
                                .translate_y(arc)
                                .child(face(move || item.item(), true))
                                .child(
                                    note(move || {
                                        item.with_item(|x| {
                                            if emphasis() {
                                                x.name.clone()
                                            } else {
                                                x.name.split_whitespace().next().unwrap_or("").to_owned()
                                            }
                                        })
                                    })
                                    .text_size(11.0),
                                )
                        },
                    ))
            }))
            .into_element()
    })
    .into_element()
}
