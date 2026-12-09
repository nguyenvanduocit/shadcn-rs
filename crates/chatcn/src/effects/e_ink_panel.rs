//! Refresh changed rows of a paper-like reading panel.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use crate::observability::parts::col;
use crate::theme::use_chatcn;
use gui::component::{each, show};
use gui::{Callback, Role, Signal, clock, div, text_bound};
use std::collections::BTreeMap;
use std::time::Duration;

/// Refresh sequence selected for the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EInkRefresh {
    /// Update just the changed rows.
    #[default]
    Partial,
    /// Clear residual ink and refresh the sheet.
    Full,
}

/// A keyed block of readable copy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EInkRow {
    /// Stable row id.
    pub id: String,
    /// Optional heading.
    pub heading: String,
    /// The row's body.
    pub body: String,
}

/// A standalone word-chunk reader.
pub fn e_ink_text<M>(text: impl IntoValue<String, M>, chunk_ms: u16) -> Element {
    let text = text.into_value();
    once::component(move || {
        let text = text.clone();
        let target = Computed::new(move || crate::read(&text));
        let shown = Signal::new(String::new());
        let timer = Signal::new(None::<clock::TimerId>);
        gui::component::on_mounted(move || shown.set(target.get_untracked()));
        let instant = move || crate::motion::reduced() || !super::line_draw_reveal::visible();
        gui::watch(
            move || (target.get(), instant()),
            move |(next, instant), _old| {
                let previous = shown.get_untracked();
                if *instant || !next.starts_with(&previous) || chunk_ms == 0 {
                    if let Some(id) = timer.get_untracked() {
                        clock::cancel(id);
                    }
                    timer.set(None);
                    shown.set(next.clone());
                } else if timer.get_untracked().is_none() {
                    timer.set(Some(clock::after(
                        Duration::from_millis(u64::from(chunk_ms)),
                        move || {
                            timer.set(None);
                            shown.set(target.get_untracked());
                        },
                    )));
                }
            },
        );
        div().named("e-ink-text").child(text_bound(move || shown.get()))
    })
    .into_element()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Sheet {
    count: u32,
    ghosts: BTreeMap<String, (String, u8)>,
    changed: Vec<String>,
    phase: u8,
}

/// Inputs to [e_ink_panel].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct EInkPanelProps {
    /// refresh key.
    pub refresh_key: u64,
    /// mode.
    pub mode: EInkRefresh,
    /// full every.
    pub full_every: u32,
    /// ghost.
    pub ghost: bool,
    /// on refresh.
    pub on_refresh: Option<Callback<EInkRefresh>>,
    /// padding.
    pub padding: f32,
    /// reduced motion.
    pub reduced_motion: Option<bool>,
    /// rows.
    pub rows: Vec<EInkRow>,
}

impl Default for EInkPanelProps {
    fn default() -> Self {
        Self {
            refresh_key: Default::default(),
            mode: Default::default(),
            full_every: 5,
            ghost: true,
            on_refresh: Default::default(),
            padding: 20.0,
            reduced_motion: Default::default(),
            rows: Default::default(),
        }
    }
}

impl EInkPanelProps {
    /// Set refresh key.
    #[must_use]
    pub fn refresh_key(mut self, value: u64) -> Self {
        self.refresh_key = value;
        self
    }

    /// Set mode.
    #[must_use]
    pub fn mode(mut self, value: EInkRefresh) -> Self {
        self.mode = value;
        self
    }

    /// Set full every.
    #[must_use]
    pub fn full_every(mut self, value: u32) -> Self {
        self.full_every = value;
        self
    }

    /// Set ghost.
    #[must_use]
    pub fn ghost(mut self, value: bool) -> Self {
        self.ghost = value;
        self
    }

    /// Set the on refresh callback.
    #[must_use]
    pub fn on_refresh(mut self, callback: impl Fn(EInkRefresh) + 'static) -> Self {
        self.on_refresh = Some(Callback::new(callback));
        self
    }

    /// Set padding.
    #[must_use]
    pub fn padding(mut self, value: f32) -> Self {
        self.padding = value;
        self
    }

    /// Set reduced motion.
    #[must_use]
    pub fn reduced_motion(mut self, value: Option<bool>) -> Self {
        self.reduced_motion = value;
        self
    }

    /// Set rows.
    #[must_use]
    pub fn rows(mut self, value: Vec<EInkRow>) -> Self {
        self.rows = value;
        self
    }
}

/// Refresh changed rows of a paper-like reading panel.
pub fn e_ink_panel<M>(props: impl IntoValue<EInkPanelProps, M>) -> Element {
    let props: Value<EInkPanelProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let sheet = Signal::new(Sheet::default());
        let previous = Signal::new(Vec::<EInkRow>::new());
        let timer = Signal::new(None::<clock::TimerId>);
        let last_full = Signal::new(None::<Duration>);
        let instant = move || {
            data.with(|p| p.reduced_motion).unwrap_or_else(crate::motion::reduced)
                || !super::line_draw_reveal::visible()
        };
        gui::component::on_mounted(move || previous.set(data.with_untracked(|p| p.rows.clone())));
        let clear = move || {
            if let Some(timer) = timer.get_untracked() {
                clock::cancel(timer);
            }
            timer.set(None);
            sheet.update(|sheet| sheet.phase = 0);
        };
        gui::watch(instant, move |instant, _| {
            if *instant {
                clear();
            }
        });
        gui::watch(
            move || data.with(|p| p.refresh_key),
            move |_, _| {
                let next = data.with_untracked(|p| p.rows.clone());
                let old = previous.get_untracked();
                previous.set(next.clone());
                let now = clock::current_time();
                let current = sheet.get_untracked();
                let count = current.count.saturating_add(1);
                let request_full = data.with_untracked(|p| {
                    p.mode == EInkRefresh::Full || (p.full_every != 0 && count.checked_rem(p.full_every) == Some(0))
                });
                let full = request_full
                    && last_full
                        .get_untracked()
                        .is_none_or(|t| now.saturating_sub(t) >= Duration::from_secs(1));
                let changed = next
                    .iter()
                    .filter(|r| old.iter().find(|old| old.id == r.id) != Some(*r))
                    .map(|r| r.id.clone())
                    .collect::<Vec<_>>();
                let mut ghosts = current.ghosts;
                ghosts.retain(|id, (_, age)| {
                    *age = age.saturating_add(1);
                    *age < 2 && next.iter().any(|r| r.id == *id)
                });
                if full {
                    ghosts.clear();
                } else if data.with_untracked(|p| p.ghost) {
                    for r in old.iter().filter(|r| changed.contains(&r.id)) {
                        ghosts.insert(r.id.clone(), (r.body.clone(), 0));
                    }
                }
                if !data.with_untracked(|p| p.ghost) {
                    ghosts.clear();
                }
                clear();
                let animate = !gui::untrack(instant) && (!changed.is_empty() || full);
                sheet.set(Sheet {
                    count,
                    ghosts,
                    changed,
                    phase: if animate { if full { 4 } else { 2 } } else { 0 },
                });
                if full && animate {
                    last_full.set(Some(now));
                }
                if animate {
                    let hold = if full { 95 } else { 30 };
                    timer.set(Some(clock::after(Duration::from_millis(hold), move || {
                        sheet.update(|sheet| sheet.phase = 1);
                        timer.set(Some(clock::after(
                            Duration::from_millis(if full { 135 } else { 60 }),
                            move || {
                                timer.set(None);
                                sheet.update(|sheet| sheet.phase = 0);
                            },
                        )));
                    })));
                }
                source.now(|p| {
                    if let Some(call) = &p.on_refresh {
                        call.call(if full { EInkRefresh::Full } else { EInkRefresh::Partial });
                    }
                });
            },
        );
        let rows = Computed::new(move || data.with(|p| p.rows.clone()));
        col(12.0)
            .named("e-ink-panel")
            .role(Role::Region)
            .aria_label(Some("Paper brief".into()))
            .aria_busy(move || sheet.with(|s| s.phase > 0) && !instant())
            .padding(move || data.with(|p| p.padding.max(0.0)))
            .radius(move || c.get().radius.md)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .child(each(
                move || rows.get(),
                |row| row.id.clone(),
                move |row| {
                    let id = row.key();
                    let tint_id = id.clone();
                    let ghost_id = id.clone();
                    let ghost = Computed::new(move || sheet.with(|s| s.ghosts.get(&ghost_id).cloned()));
                    col(3.0)
                        .position(Position::Relative)
                        .background(move || {
                            sheet.with(|s| {
                                if !instant() && (s.phase == 4 || s.phase > 0 && s.changed.contains(&tint_id)) {
                                    c.get().fg.opacity(if s.phase == 1 { 0.04 } else { 0.085 })
                                } else {
                                    gui::Color::TRANSPARENT
                                }
                            })
                        })
                        .child(text_bound(move || row.with_item(|r| r.heading.clone())).font_weight(600))
                        .child(text_bound(move || row.with_item(|r| r.body.clone())))
                        .child(show(
                            move || ghost.with(Option::is_some) && data.with(|p| p.ghost),
                            move || {
                                text_bound(move || {
                                    ghost.with(|g| g.as_ref().map_or_else(String::new, |(text, _)| text.clone()))
                                })
                                .position(Position::Absolute)
                                .bottom(0.0)
                                .left(0.0)
                                .aria_hidden(true)
                                .opacity(move || {
                                    ghost.with(|g| {
                                        if g.as_ref().is_some_and(|(_, age)| *age == 0) {
                                            0.05
                                        } else {
                                            0.025
                                        }
                                    })
                                })
                            },
                        ))
                },
            ))
    })
    .into_element()
}
