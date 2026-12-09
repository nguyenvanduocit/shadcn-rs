//! Thread bump interaction.

use super::run_check::{column, icon_mark, note, pointer_motion, row};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{AriaCurrent, Icon, Role, Signal, text_bound};
use gui::{Computed, Element};
use std::collections::BTreeMap;
use std::time::Duration;

/// One thread in newest-activity order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadBumpThread {
    /// Stable thread id.
    pub id: String,
    /// Visible thread title.
    pub title: String,
    /// Secondary preview.
    pub preview: Option<String>,
    /// Display time.
    pub time: Option<String>,
    /// Unread activity.
    pub unread: bool,
}
impl ThreadBumpThread {
    /// Create a keyed row.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            ..Self::default()
        }
    }
    setters!(preview:Option<String>,time:Option<String>,unread:bool);
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadBumpProps {
    /// threads setting.
    pub threads: Vec<ThreadBumpThread>,
    /// active id setting.
    pub active_id: Option<String>,
    /// on select setting.
    pub on_select: Option<gui::Callback<String>>,
}
impl Default for ThreadBumpProps {
    fn default() -> Self {
        Self {
            threads: Default::default(),
            active_id: Default::default(),
            on_select: None,
        }
    }
}
impl ThreadBumpProps {
    setters!(threads: Vec<ThreadBumpThread>, active_id: Option<String>);
    /// Install the on select callback.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_select = Some(gui::Callback::new(f));
        self
    }
}

/// Build the thread bump.
pub fn thread_bump<M>(props: impl IntoValue<ThreadBumpProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let data = Computed::new(move || {
            p.with(|p| {
                let mut seen = std::collections::HashSet::new();
                let mut threads = p
                    .threads
                    .iter()
                    .rev()
                    .filter(|row| seen.insert(row.id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>();
                threads.reverse();
                threads
            })
        });
        let positions = Computed::new(move || {
            data.with(|rows| {
                rows.iter()
                    .enumerate()
                    .map(|(i, row)| (row.id.clone(), i))
                    .collect::<BTreeMap<_, _>>()
            })
        });
        column()
            .named("thread-bump")
            .role(Role::List)
            .aria_label("Threads")
            .child(crate::commerce::parts::windowed(
                52.0,
                320.0,
                data,
                |row| row.id.clone(),
                move |item| {
                    let position = move || item.with(|row| positions.with(|m| m.get(&row.id).copied()));
                    let active = move || p.with(|p| p.active_id.as_ref() == Some(&item.with(|row| row.id.clone())));
                    let unread = move || item.with(|row| row.unread);
                    let movement = Signal::new(None::<(Duration, Duration, f32)>);
                    let tick = crate::agents::parts::use_now(Duration::from_millis(16), move || {
                        movement.get().is_some() && !crate::motion::reduced()
                    });
                    let timer = crate::generative_ui::parts::Timer::scoped();
                    let sample = move || {
                        if crate::motion::reduced() {
                            (0.0, 0.0)
                        } else {
                            movement.get().map_or((0.0, 0.0), |(at, span, from)| {
                                let elapsed = tick.get().saturating_sub(at).as_secs_f32();
                                let left =
                                    1.0 - crate::motion::EASE_OUT.at((elapsed / span.as_secs_f32()).clamp(0.0, 1.0));
                                (from * left, left)
                            })
                        }
                    };
                    let _move = gui::watch(position, move |new, old| {
                        timer.stop();
                        if pointer_motion()
                            && let (Some(new), Some(old)) = (*new, *old)
                        {
                            let rise = old > new;
                            let span = Duration::from_millis(if rise { 520 } else { 380 });
                            let distance = (crate::generative_ui::parts::fcount(old)
                                - crate::generative_ui::parts::fcount(new))
                                * 52.0;
                            let from = sample().0 + distance;
                            movement.set(Some((gui::clock::current_time(), span, from)));
                            timer.start(span, move || movement.set(None));
                        } else {
                            movement.set(None);
                        }
                    });
                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                        .named("thread-bump-row")
                        .aria_label(move || {
                            item.with(|row| {
                                if row.unread {
                                    format!("{} · unread", row.title)
                                } else {
                                    row.title.clone()
                                }
                            })
                        })
                        .height(52.0)
                        .width(pct(100.0))
                        .justify_content(Justify::Start)
                        .translate_y(move || gui::style::Calc::px(sample().0))
                        .background(move || {
                            if active() {
                                c.get().fill_active
                            } else {
                                c.get().accent.opacity(0.12 * sample().1)
                            }
                        })
                        .child(
                            row()
                                .child(show(unread, move || {
                                    icon_mark(Icon::Dot, 14.0).text_color(move || c.get().accent)
                                }))
                                .child(
                                    column()
                                        .gap(2.0)
                                        .child(
                                            text_bound(move || item.with(|row| row.title.clone()))
                                                .truncate(true)
                                                .font_weight(move || if unread() { 650 } else { 500 }),
                                        )
                                        .child(
                                            note(move || item.with(|row| row.preview.clone().unwrap_or_default()))
                                                .truncate(true),
                                        ),
                                )
                                .child(
                                    note(move || item.with(|row| row.time.clone().unwrap_or_default()))
                                        .text_color(move || if unread() { c.get().accent } else { c.get().fg_muted }),
                                ),
                        )
                        .on_click(move |_| {
                            let id = item.with_untracked(|row| row.id.clone());
                            if source.now(|p| p.threads.iter().any(|row| row.id == id))
                                && let Some(f) = source.now(|p| p.on_select.clone())
                            {
                                let _ = f.call(id);
                            }
                        })
                        .into_div()
                        .aria_current(move || active().then_some(AriaCurrent::Page))
                },
            ))
            .into_element()
    })
    .into_element()
}
