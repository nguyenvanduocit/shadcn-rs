//! Context window map: what fills a model's context window, as one stacked bar and a table. System prompt, tools,
//! history, files, the reply's reserve and what is free; open a category to see its items largest first, in steps of
//! its colour, so the one tool result that ate 28 000 tokens stands out.
//!
//! Past `warn_at` the map turns amber and quotes what compaction would free; past the limit it turns red and says the
//! request will fail. `compact_at` draws the point where the app compacts on its own. Rows with items are buttons:
//! Enter opens one and focus moves to Back; Escape goes back and focus returns to the row. The bar is an image
//! named by its totals; the table carries every number in text.

use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, FocusHandle, Icon, NamedKey, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::scores_parts::{OnePress, by_key, keys};
use crate::data::group_number;
use crate::data::parts::{chart_color, fl, now, px32};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One thing inside a category: a tool schema, a turn, a file.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct ContextItem {
    /// Stable id.
    pub id: String,
    /// What it is.
    pub label: String,
    /// Its tokens.
    pub tokens: u64,
    /// One more line about it.
    pub detail: Option<String>,
}

impl ContextItem {
    /// Item `id` named `label` taking `tokens`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, tokens: u64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tokens,
            detail: None,
        }
    }
    setters!(detail: Option<String>);
}

/// One part of the context.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct ContextCategory {
    /// Stable key.
    pub key: String,
    /// Its name.
    pub label: String,
    /// One line about it.
    pub description: Option<String>,
    /// Its tokens; `None` sums its items.
    pub tokens: Option<u64>,
    /// What it is made of.
    pub items: Vec<ContextItem>,
}

impl ContextCategory {
    /// Category `key` named `label`.
    #[must_use]
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            description: None,
            tokens: None,
            items: Vec::new(),
        }
    }
    setters!(description: Option<String>, tokens: Option<u64>, items: Vec<ContextItem>);

    /// Its tokens: given, or the sum of its items.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.tokens
            .unwrap_or_else(|| self.items.iter().map(|i| i.tokens).fold(0, u64::saturating_add))
    }
}

/// A context window map's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ContextWindowMapProps {
    /// The window, tokens.
    pub limit: u64,
    /// The model.
    pub model: String,
    /// What fills it.
    pub categories: Vec<ContextCategory>,
    /// Tokens held for the reply.
    pub reserved_output: u64,
    /// Share of the window that warns. Default 0.8.
    pub warn_at: f64,
    /// Share of the window where the app compacts on its own.
    pub compact_at: Option<f64>,
    /// What compaction would free, tokens.
    pub compact_saves: Option<u64>,
    /// Shows Compact.
    pub on_compact: Option<Callback<()>>,
    /// The category opened, controlled; `None` lets the map keep it.
    pub open: Option<Option<String>>,
    /// The category opened at first.
    pub default_open: Option<String>,
    /// Told each open and back.
    pub on_open_change: Option<Callback<Option<String>>>,
    /// Counting is still running.
    pub loading: bool,
}

impl ContextWindowMapProps {
    /// A `limit` token window.
    #[must_use]
    pub fn new(limit: u64) -> Self {
        Self {
            limit,
            warn_at: 0.8,
            ..Self::default()
        }
    }
    setters!(
        model: String,
        categories: Vec<ContextCategory>,
        reserved_output: u64,
        warn_at: f64,
        compact_at: Option<f64>,
        compact_saves: Option<u64>,
        open: Option<Option<String>>,
        default_open: Option<String>,
        loading: bool,
    );

    /// Show Compact, calling `f`.
    #[must_use]
    pub fn on_compact(mut self, f: impl Fn() + 'static) -> Self {
        self.on_compact = Some(Callback::new(move |()| f()));
        self
    }

    /// Tell `f` each open and back.
    #[must_use]
    pub fn on_open_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_open_change = Some(Callback::new(f));
        self
    }

    fn used(&self) -> u64 {
        self.categories
            .iter()
            .map(ContextCategory::total)
            .fold(0, u64::saturating_add)
    }

    /// Used plus the reserve, as a share of the window.
    fn fill(&self) -> f64 {
        if self.limit == 0 {
            0.0
        } else {
            fl64(self.used().saturating_add(self.reserved_output)) / fl64(self.limit)
        }
    }

    fn warn(&self) -> f64 {
        if self.warn_at > 0.0 && self.warn_at.is_finite() {
            self.warn_at
        } else {
            0.8
        }
    }
}

/// A token count as a float; counts stay far below 2^53, so it is exact.
#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "token counts are far below 2^53"
)]
pub(crate) fn fl64(n: u64) -> f64 {
    n as f64
}

fn tokens(n: u64) -> String {
    group_number(fl64(n), 0)
}

/// How full the window is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Fine,
    Warn,
    Over,
    /// No window size (a zero limit): how full it is cannot be said, so it is never read as fine.
    Unknown,
}

fn level(p: &ContextWindowMapProps) -> Level {
    let f = p.fill();
    if p.limit == 0 {
        Level::Unknown
    } else if f > 1.0 {
        Level::Over
    } else if f >= p.warn() {
        Level::Warn
    } else {
        Level::Fine
    }
}

type Pick = std::rc::Rc<dyn Fn(Option<String>)>;

/// A context window map.
#[must_use]
pub fn context_window_map<M>(props: impl IntoValue<ContextWindowMapProps, M>) -> Element {
    let source: Value<ContextWindowMapProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let local = Signal::new(gui::untracked(|| data.with(|p| p.default_open.clone())));
        // The category open, while it exists and has items.
        let open = Computed::new(move || {
            let chosen = data.with(|p| p.open.clone()).unwrap_or_else(|| local.get());
            data.with(|p| chosen.filter(|k| p.categories.iter().any(|x| x.key == *k && !x.items.is_empty())))
        });
        // Where focus goes once the next view is mounted: "back", or a row's key.
        let focus_to: Signal<Option<String>> = Signal::new(None);
        let s1 = source.clone();
        let pick: Pick = std::rc::Rc::new(move |k: Option<String>| {
            let p = now(&s1);
            let was = open.get_untracked();
            focus_to.set(if k.is_some() { Some("back".to_owned()) } else { was });
            if p.open.is_none() {
                local.set(k.clone());
            }
            if let Some(f) = p.on_open_change {
                let _ = f.call(k);
            }
        });
        let pick_esc = pick.clone();
        div()
            .named("context-window-map")
            .role(Role::Region)
            .aria_label(move || {
                Some(data.with(|p| {
                    if p.model.is_empty() {
                        "Context window".to_owned()
                    } else {
                        format!("Context window, {}", p.model)
                    }
                }))
            })
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(14.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || match data.with(level) {
                Level::Fine | Level::Unknown => c.get().border,
                Level::Warn => c.get().status.amber.fg.opacity(0.5),
                Level::Over => c.get().status.red.fg.opacity(0.6),
            })
            .background(move || c.get().card)
            .on_key_down(move |ev| {
                if ev.is(NamedKey::Escape) && open.get_untracked().is_some() {
                    pick_esc(None);
                    true
                } else {
                    false
                }
            })
            .child(header(c, data))
            .child(bar(c, data, open))
            .child(notice(c, data, source))
            .child(
                show(
                    move || data.with(|p| p.loading),
                    move || {
                        text("Counting tokens…")
                            .named("context-window-map-loading")
                            .text_size(12.5)
                            .text_color(move || c.get().fg_muted)
                    },
                )
                .or_else(move || {
                    let pick = pick.clone();
                    show(move || open.with(Option::is_some), {
                        let pick = pick.clone();
                        move || drill(c, data, open, focus_to, pick.clone())
                    })
                    .or_else(move || table(c, data, focus_to, pick.clone()))
                }),
            )
            .into_element()
    })
    .into_element()
}

fn header(c: ChatcnHandle, data: Computed<ContextWindowMapProps>) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::End)
        .justify_content(Justify::Between)
        .gap(12.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::End)
                .gap(10.0)
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            if p.limit == 0 {
                                "–".to_owned()
                            } else {
                                format!("{:.0}%", p.fill() * 100.0)
                            }
                        })
                    })
                    .named("context-window-map-share")
                    .text_size(26.0)
                    .font_weight(600)
                    .tabular_nums(true)
                    .text_color(move || match data.with(level) {
                        Level::Fine | Level::Unknown => c.get().fg,
                        Level::Warn => c.get().status.amber.fg,
                        Level::Over => c.get().status.red.fg,
                    }),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            let used = tokens(p.used().saturating_add(p.reserved_output));
                            if p.limit == 0 {
                                format!("{used} tokens · No window size")
                            } else {
                                format!("{used} of {} tokens", tokens(p.limit))
                            }
                        })
                    })
                    .named("context-window-map-total")
                    .padding_bottom(4.0)
                    .text_size(12.5)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_muted),
                ),
        )
        .child(
            text_bound(move || data.with(|p| p.model.clone()))
                .padding_bottom(4.0)
                .text_size(12.5)
                .text_color(move || c.get().fg_subtle),
        )
}

/// The stacked bar: each category, then the reserve, then what is free; the items of the open category instead.
fn bar(c: ChatcnHandle, data: Computed<ContextWindowMapProps>, open: Computed<Option<String>>) -> Div {
    // Segments as `(key, share of the window, colour slot, is the reserve)`.
    let segments = Computed::new(move || {
        data.with(|p| {
            // With no window size the bar shows each part's share of what is used.
            let lim = if p.limit == 0 {
                fl64(p.used().saturating_add(p.reserved_output).max(1))
            } else {
                fl64(p.limit)
            };
            let mut v: Vec<(String, f64, usize, bool)> = Vec::new();
            match open.get() {
                Some(k) => {
                    let slot = p.categories.iter().position(|x| x.key == k).unwrap_or(0);
                    if let Some(cat) = p.categories.iter().find(|x| x.key == k) {
                        let mut items = cat.items.clone();
                        items.sort_by_key(|i| std::cmp::Reverse(i.tokens));
                        for it in items {
                            v.push((it.id, fl64(it.tokens) / lim, slot, false));
                        }
                    }
                }
                None => {
                    for (slot, cat) in p.categories.iter().enumerate() {
                        v.push((cat.key.clone(), fl64(cat.total()) / lim, slot, false));
                    }
                    if p.reserved_output > 0 {
                        v.push(("reserve".to_owned(), fl64(p.reserved_output) / lim, 0, true));
                    }
                }
            }
            v
        })
    });
    let label = move || {
        data.with(|p| {
            let parts: Vec<String> = p
                .categories
                .iter()
                .map(|x| format!("{} {}", x.label, tokens(x.total())))
                .chain((p.reserved_output > 0).then(|| format!("reserved for the reply {}", tokens(p.reserved_output))))
                .collect();
            if p.limit == 0 {
                format!(
                    "{} tokens used, window size unknown: {}",
                    tokens(p.used().saturating_add(p.reserved_output)),
                    parts.join(", ")
                )
            } else {
                format!(
                    "{:.0}% of {} tokens used: {}",
                    p.fill() * 100.0,
                    tokens(p.limit),
                    parts.join(", ")
                )
            }
        })
    };
    div()
        .named("context-window-map-bar")
        .role(Role::Image)
        .aria_label(move || Some(label()))
        .position(Position::Relative)
        .display(Display::Flex)
        .height(14.0)
        .radius(999.0)
        .overflow(Overflow::Hidden)
        .background(move || c.get().fill)
        .child(each(
            move || segments.with(|v| keys(v.iter().map(|s| s.0.as_str()))),
            Clone::clone,
            move |row| {
                let k = row.key();
                let seg = Computed::new(move || segments.with(|v| by_key(v, &k, |s| s.0.as_str()).cloned()));
                let rank = {
                    let k = row.key();
                    Computed::new(move || segments.with(|v| v.iter().position(|s| s.0 == k.0).unwrap_or(0)))
                };
                div()
                    .height(14.0)
                    .flex_shrink(0.0)
                    .width(move || {
                        pct(px32(
                            seg.with(|s| s.as_ref().map_or(0.0, |s| s.1)).clamp(0.0, 1.0) * 100.0,
                        ))
                    })
                    .border_right(1.0)
                    .border_color(move || c.get().card)
                    .background(move || {
                        let t = c.get();
                        seg.with(|s| match s {
                            Some((_, _, _, true)) => t.gray.get(400),
                            Some((_, _, slot, false)) => {
                                let base = chart_color(&t, slot.saturating_add(1));
                                if open.with(Option::is_some) {
                                    // Largest first, each step a little lighter.
                                    base.opacity(px32((1.0 - 0.12 * fl(rank.get())).max(0.3)))
                                } else {
                                    base
                                }
                            }
                            None => gui::Color::TRANSPARENT,
                        })
                    })
            },
        ))
        .child(show(
            move || data.with(|p| p.compact_at.is_some()),
            move || {
                div()
                    .named("context-window-map-compact-at")
                    .position(Position::Absolute)
                    .top(0.0)
                    .bottom(0.0)
                    .left(move || pct(px32(data.with(|p| p.compact_at.unwrap_or(1.0)).clamp(0.0, 1.0) * 100.0)))
                    .width(2.0)
                    .background(move || c.get().fg)
            },
        ))
}

fn notice(c: ChatcnHandle, data: Computed<ContextWindowMapProps>, source: Value<ContextWindowMapProps>) -> Div {
    // Compact asks once; the next press waits until the context it would shrink has changed.
    let compact = OnePress::new(move || data.with(|p| (p.used(), p.reserved_output, p.limit, p.compact_saves)));
    div().child(show(
        move || data.with(level) != Level::Fine && !data.with(|p| p.loading),
        move || {
            let source = source.clone();
            let over = move || data.with(level) == Level::Over;
            div()
                .named("context-window-map-notice")
                .role(Role::Status)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .padding(10.0)
                .radius(move || c.get().radius.lg)
                .background(move || {
                    if over() {
                        c.get().status.red.bg
                    } else {
                        c.get().status.amber.bg
                    }
                })
                .child(
                    icon(Icon::TriangleAlert)
                        .aria_hidden(true)
                        .size(15.0)
                        .text_color(move || {
                            if over() {
                                c.get().status.red.fg
                            } else {
                                c.get().status.amber.fg
                            }
                        }),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            let total = p.used().saturating_add(p.reserved_output);
                            if p.limit == 0 {
                                "No window size. Set the model's context limit to see how full it is.".to_owned()
                            } else if total > p.limit {
                                format!(
                                    "Over the window by {} tokens. The request will fail until something is removed.",
                                    tokens(total.saturating_sub(p.limit))
                                )
                            } else {
                                let mut s = format!("Past {:.0}% of the window.", p.warn() * 100.0);
                                if let Some(n) = p.compact_saves {
                                    s.push_str(&format!(" Compacting would free about {} tokens.", tokens(n)));
                                }
                                s
                            }
                        })
                    })
                    .flex_grow(1.0)
                    .text_size(12.5)
                    .text_color(move || c.get().fg),
                )
                .child(show(
                    move || data.with(|p| p.on_compact.is_some()),
                    move || {
                        let source = source.clone();
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("context-window-map-compact")
                            .child("Compact")
                            .disabled(move || compact.held())
                            .on_click(move |_| {
                                compact.run(|| {
                                    if let Some(f) = now(&source).on_compact {
                                        let _ = f.call(());
                                    }
                                });
                            })
                    },
                ))
        },
    ))
}

fn table(c: ChatcnHandle, data: Computed<ContextWindowMapProps>, focus_to: Signal<Option<String>>, pick: Pick) -> Div {
    div()
        .named("context-window-map-table")
        .role(Role::Table)
        .aria_label("What fills the context")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(each(
            move || data.with(|p| keys(p.categories.iter().map(|x| x.key.as_str()))),
            Clone::clone,
            move |row| {
                let pick = pick.clone();
                let k = row.key();
                let slot = {
                    let k = row.key();
                    Computed::new(move || data.with(|p| p.categories.iter().position(|x| x.key == k.0).unwrap_or(0)))
                };
                let cat = Computed::new(move || {
                    data.with(|p| {
                        by_key(&p.categories, &k, |x| x.key.as_str())
                            .cloned()
                            .unwrap_or_default()
                    })
                });
                // The category's share of the window, as text; "–" while the window size is unknown.
                let share = move || {
                    data.with(|p| {
                        if p.limit == 0 {
                            "–".to_owned()
                        } else {
                            format!("{:.0}%", fl64(cat.with(ContextCategory::total)) / fl64(p.limit) * 100.0)
                        }
                    })
                };
                let has_items = move || cat.with(|x| !x.items.is_empty());
                let focus = FocusHandle::new();
                // Back from this row's items: focus returns here once it is mounted again.
                let me = cat.with_untracked(|x| x.key.clone());
                let _ = gui::clock::after(Duration::ZERO, move || {
                    if focus_to.is_alive() && focus_to.get_untracked().as_deref() == Some(me.as_str()) {
                        focus_to.set(None);
                        focus.focus();
                    }
                });
                let i = Interaction::new();
                let open_me = move || {
                    if has_items() {
                        pick(Some(cat.with_untracked(|x| x.key.clone())));
                    }
                };
                let open_key = open_me.clone();
                div()
                    .named("context-window-map-row")
                    .interaction(i)
                    .role(Role::Row)
                    .track_focus(focus)
                    .tab_stop(has_items)
                    .aria_label(move || {
                        Some(cat.with(|x| {
                            let mut s = format!("{}, {} tokens, {}", x.label, tokens(x.total()), share());
                            if !x.items.is_empty() {
                                s.push_str(&format!(", {} items", x.items.len()));
                            }
                            s
                        }))
                    })
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(10.0)
                    .padding_x(8.0)
                    .padding_y(8.0)
                    .radius(move || c.get().radius.md)
                    .background(move || {
                        if has_items() && i.hovered() {
                            c.get().fill_hover
                        } else {
                            gui::Color::TRANSPARENT
                        }
                    })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| open_me())
                    .on_key_down(move |ev| {
                        if ev.is(NamedKey::Enter) {
                            open_key();
                            true
                        } else {
                            false
                        }
                    })
                    .child(
                        div()
                            .aria_hidden(true)
                            .size(10.0)
                            .radius(3.0)
                            .background(move || chart_color(&c.get(), slot.get().saturating_add(1))),
                    )
                    .child(
                        div()
                            .role(Role::RowHeader)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .child(
                                text_bound(move || cat.with(|x| x.label.clone()))
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg),
                            )
                            .child(show(
                                move || cat.with(|x| x.description.is_some()),
                                move || {
                                    text_bound(move || cat.with(|x| x.description.clone().unwrap_or_default()))
                                        .text_size(11.5)
                                        .text_color(move || c.get().fg_subtle)
                                },
                            )),
                    )
                    .child(
                        text_bound(move || cat.with(|x| tokens(x.total())))
                            .role(Role::Cell)
                            .text_size(12.5)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg),
                    )
                    .child(
                        text_bound(share)
                            .role(Role::Cell)
                            .width(44.0)
                            .text_align(TextAlign::Right)
                            .text_size(12.5)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(show(has_items, move || {
                        icon(Icon::ChevronRight)
                            .aria_hidden(true)
                            .size(14.0)
                            .text_color(move || c.get().fg_subtle)
                    }))
            },
        ))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .padding_x(8.0)
                .padding_y(8.0)
                .child(
                    div()
                        .aria_hidden(true)
                        .size(10.0)
                        .radius(3.0)
                        .background(move || c.get().gray.get(400)),
                )
                .child(
                    text("Reserved for the reply")
                        .flex_grow(1.0)
                        .text_size(13.0)
                        .text_color(move || c.get().fg),
                )
                .child(
                    text_bound(move || data.with(|p| tokens(p.reserved_output)))
                        .text_size(12.5)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg),
                ),
        )
        .child(
            div()
                .named("context-window-map-free")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .padding_x(8.0)
                .padding_y(8.0)
                .child(
                    div()
                        .aria_hidden(true)
                        .size(10.0)
                        .radius(3.0)
                        .border(1.0)
                        .border_color(move || c.get().border_strong),
                )
                .child(
                    text("Free")
                        .flex_grow(1.0)
                        .text_size(13.0)
                        .text_color(move || c.get().fg),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            if p.limit == 0 {
                                "–".to_owned()
                            } else {
                                tokens(p.limit.saturating_sub(p.used().saturating_add(p.reserved_output)))
                            }
                        })
                    })
                    .text_size(12.5)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg),
                ),
        )
}

fn drill(
    c: ChatcnHandle,
    data: Computed<ContextWindowMapProps>,
    open: Computed<Option<String>>,
    focus_to: Signal<Option<String>>,
    pick: Pick,
) -> Div {
    let cat = Computed::new(move || {
        open.with(|k| {
            data.with(|p| {
                k.as_ref()
                    .and_then(|k| p.categories.iter().find(|x| x.key == *k).cloned())
            })
        })
        .unwrap_or_default()
    });
    let items = Computed::new(move || {
        let mut v = cat.with(|x| x.items.clone());
        v.sort_by(|a, b| b.tokens.cmp(&a.tokens).then(a.label.cmp(&b.label)));
        v
    });
    let back = FocusHandle::new();
    let _ = gui::clock::after(Duration::ZERO, move || {
        if focus_to.is_alive() && focus_to.get_untracked().as_deref() == Some("back") {
            focus_to.set(None);
            back.focus();
        }
    });
    div()
        .named("context-window-map-drill")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("context-window-map-back")
                        .track_focus(back)
                        .aria_label("Back to all context")
                        .child(icon(Icon::ArrowLeft).aria_hidden(true))
                        .child("All context")
                        .on_click(move |_| pick(None)),
                )
                .child(
                    text_bound(move || cat.with(|x| format!("{}, {} tokens", x.label, tokens(x.total()))))
                        .named("context-window-map-drill-title")
                        .text_size(13.0)
                        .font_weight(600)
                        .text_color(move || c.get().fg),
                ),
        )
        .child(
            div()
                .role(Role::Table)
                .aria_label(move || Some(cat.with(|x| x.label.clone())))
                .child(each(
                    move || items.with(|v| keys(v.iter().map(|i| i.id.as_str()))),
                    Clone::clone,
                    move |row| {
                        let k = row.key();
                        let it = Computed::new(move || {
                            items.with(|v| by_key(v, &k, |i| i.id.as_str()).cloned().unwrap_or_default())
                        });
                        div()
                            .named("context-window-map-item")
                            .role(Role::Row)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(10.0)
                            .padding_x(8.0)
                            .padding_y(6.0)
                            .child(
                                div()
                                    .role(Role::RowHeader)
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .flex_grow(1.0)
                                    .min_width(0.0)
                                    .child(
                                        text_bound(move || it.with(|i| i.label.clone()))
                                            .line_clamp(1)
                                            .text_size(13.0)
                                            .text_color(move || c.get().fg),
                                    )
                                    .child(show(
                                        move || it.with(|i| i.detail.is_some()),
                                        move || {
                                            text_bound(move || it.with(|i| i.detail.clone().unwrap_or_default()))
                                                .text_size(11.5)
                                                .text_color(move || c.get().fg_subtle)
                                        },
                                    )),
                            )
                            .child(
                                text_bound(move || it.with(|i| tokens(i.tokens)))
                                    .role(Role::Cell)
                                    .text_size(12.5)
                                    .tabular_nums(true)
                                    .text_color(move || c.get().fg),
                            )
                    },
                )),
        )
}
