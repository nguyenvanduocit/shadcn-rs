//! Every tab an agent works in at once, as tiles that never reorder, each with its status and progress; open one
//! to watch it large while the others wait as chips above it.

use std::collections::{HashMap, HashSet};

use gui::component::{
    dynamic_view, each, on_mounted,
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, FocusHandle, Icon, NamedKey, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::Screen;
use super::parts::{announcer, col, glyph, row, site_letter, split_url};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// Where a tab's work stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabStatus {
    /// Not started.
    #[default]
    Queued,
    /// Working.
    Running,
    /// It needs you.
    Waiting,
    /// Held.
    Paused,
    /// Finished.
    Done,
    /// It failed.
    Failed,
}

impl TabStatus {
    /// The word for it: status never rests on colour alone.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Working",
            Self::Waiting => "Needs you",
            Self::Paused => "Paused",
            Self::Done => "Done",
            Self::Failed => "Failed",
        }
    }

    /// Its glyph: each state has its own.
    #[must_use]
    pub fn glyph(self) -> Icon {
        match self {
            Self::Queued => Icon::Clock,
            Self::Running => Icon::LoaderCircle,
            Self::Waiting => crate::icons::hand(),
            Self::Paused => crate::composer::glyphs::pause(),
            Self::Done => Icon::CircleCheck,
            Self::Failed => Icon::CircleX,
        }
    }

    fn tone(self, c: &crate::theme::ChatcnTokens) -> gui::Color {
        match self {
            Self::Waiting => c.status.amber.fg,
            Self::Done => c.status.green.fg,
            Self::Failed => c.status.red.fg,
            Self::Queued | Self::Paused => c.fg_subtle,
            Self::Running => c.fg_muted,
        }
    }
}

/// One tab the agent works in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParallelTab {
    /// Stable id.
    pub id: String,
    /// Its title (the site's name).
    pub title: String,
    /// Its address.
    pub url: String,
    /// Where its work stands.
    pub status: TabStatus,
    /// How far along, 0 to 1.
    pub progress: Option<f32>,
    /// What it is doing now.
    pub activity: Option<String>,
    /// What it found.
    pub result: Option<String>,
    /// What went wrong.
    pub error: Option<String>,
    /// Its live screen.
    pub screen: Option<Screen>,
}

// Compared field by field; a NaN progress only counts as changed on every commit (the tile's bindings rerun).
impl Eq for ParallelTab {}

impl ParallelTab {
    /// A tab `id` titled `title` at `url`, in `status`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, url: impl Into<String>, status: TabStatus) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            url: url.into(),
            status,
            ..Self::default()
        }
    }

    fn line(&self) -> String {
        match self.status {
            TabStatus::Done => self.result.clone(),
            TabStatus::Failed => self.error.clone(),
            _ => self.activity.clone(),
        }
        .unwrap_or_default()
    }
}

/// The tabs' props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ParallelTabsProps {
    /// The tabs, in the order they keep.
    pub tabs: Vec<ParallelTab>,
    /// Columns: 2, 3 or 4; none is 2, or 3 for five tabs or more.
    pub columns: Option<u8>,
    /// Skeleton tiles while the tabs open.
    pub loading: bool,
    /// The heading.
    pub title: String,
    /// Take over a waiting tab.
    pub on_take_over: Option<Callback<String>>,
    /// Retry a failed tab.
    pub on_retry: Option<Callback<String>>,
}

impl Default for ParallelTabsProps {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            columns: None,
            loading: false,
            title: "Tabs".to_owned(),
            on_take_over: None,
            on_retry: None,
        }
    }
}

impl ParallelTabsProps {
    setters!(tabs: Vec<ParallelTab>, columns: Option<u8>, loading: bool, title: String);

    /// Hear a take over.
    #[must_use]
    pub fn on_take_over(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_take_over = Some(Callback::new(f));
        self
    }

    /// Hear a retry.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(f));
        self
    }
}

/// The columns for `count` tabs given `columns`.
#[must_use]
pub fn tab_columns(count: usize, columns: Option<u8>) -> usize {
    match columns {
        Some(n @ 2..=4) => usize::from(n),
        _ if count >= 5 => 3,
        _ => 2,
    }
}

/// A builder for the tabs.
#[must_use]
pub struct ParallelTabs {
    props: Value<ParallelTabsProps>,
    focused: Bind<Option<String>>,
}

/// The agent's tabs as tiles.
pub fn parallel_tabs<M>(props: impl IntoValue<ParallelTabsProps, M>) -> ParallelTabs {
    ParallelTabs {
        props: props.into_value(),
        focused: Bind::default().with_default(None),
    }
}

impl ParallelTabs {
    bind_setters!(focused: Option<String>, focused_model, focused, default_focused, on_focused_change);
}

#[derive(Clone, Copy)]
struct Ctl {
    c: ChatcnHandle,
    data: Computed<ParallelTabsProps>,
    open: Computed<Option<String>>,
    handles: Signal<HashMap<String, FocusHandle>>,
    by_pointer: Signal<bool>,
    return_to: Signal<Option<String>>,
    /// The tabs whose Take over or Retry was pressed, each until its status changes.
    asked: Signal<HashSet<String>>,
}

/// Report `id` once to the callback `pick` chooses: a second press before the tab's status changes is the same
/// request.
fn act(
    live: &Value<ParallelTabsProps>,
    asked: Signal<HashSet<String>>,
    id: String,
    pick: fn(&ParallelTabsProps) -> Option<Callback<String>>,
) {
    if asked.with_untracked(|a| a.contains(&id)) {
        return;
    }
    asked.update(|a| {
        a.insert(id.clone());
    });
    let f = gui::untrack(|| pick(&read(live)));
    if let Some(f) = f {
        f.call(id);
    }
}

impl IntoElement for ParallelTabs {
    fn into_element(self) -> Element {
        let Self { props, focused } = self;
        component(move || {
            let c = use_chatcn();
            let live = props.clone();
            let data = Computed::new(move || read(&props));
            let focused = use_model(focused);
            // A focused id that left the data shows the grid.
            let open = Computed::new(move || {
                let id = focused.get().flatten()?;
                data.with(|p| p.tabs.iter().any(|t| t.id == id)).then_some(id)
            });
            let ids = Computed::new(move || data.with(|p| p.tabs.iter().map(|t| t.id.clone()).collect::<Vec<_>>()));
            let handles = Signal::new(
                ids.get_untracked()
                    .into_iter()
                    .map(|id| (id, FocusHandle::new()))
                    .collect::<HashMap<_, _>>(),
            );
            let _prune = gui::watch(
                move || ids.get(),
                move |ids, _| {
                    handles.update(|h| {
                        h.retain(|id, _| ids.contains(id));
                        for id in ids {
                            h.entry(id.clone()).or_insert_with(FocusHandle::new);
                        }
                    });
                },
            );
            // A tab's status change lifts its one-press guard.
            let asked = Signal::new(HashSet::<String>::new());
            let statuses = Computed::new(move || {
                data.with(|p| {
                    p.tabs
                        .iter()
                        .map(|t| (t.id.clone(), t.status))
                        .collect::<HashMap<_, _>>()
                })
            });
            let _asked = gui::watch(
                move || statuses.get(),
                move |now, before| {
                    asked.update(|a| a.retain(|id| now.get(id).is_some() && now.get(id) == before.get(id)));
                },
            );
            let ctl = Ctl {
                c,
                data,
                open,
                handles,
                by_pointer: Signal::new(false),
                return_to: Signal::new(None),
                asked,
            };
            let set_open = move |id: Option<String>, pointer: bool| {
                ctl.by_pointer.set(pointer);
                if id.is_none() {
                    ctl.return_to.set(open.get_untracked());
                }
                focused.set(id);
            };
            let summary = Computed::new(move || {
                data.with(|p| {
                    [
                        TabStatus::Waiting,
                        TabStatus::Running,
                        TabStatus::Failed,
                        TabStatus::Done,
                    ]
                    .into_iter()
                    .filter_map(|s| {
                        let n = p.tabs.iter().filter(|t| t.status == s).count();
                        (n > 0).then_some((s, n))
                    })
                    .collect::<Vec<_>>()
                })
            });
            let overall = move || {
                data.with(|p| {
                    let n = p.tabs.len();
                    if n == 0 {
                        return 0.0;
                    }
                    let sum: f32 = p
                        .tabs
                        .iter()
                        .map(|t| match t.status {
                            TabStatus::Done | TabStatus::Failed => 1.0,
                            _ => t.progress.filter(|v| v.is_finite()).unwrap_or(0.0).clamp(0.0, 1.0),
                        })
                        .sum();
                    sum / f32::from(u16::try_from(n).unwrap_or(u16::MAX))
                })
            };
            let live_grid = live.clone();
            col(10.0)
                .named("parallel-tabs")
                .text_color(move || c.get().fg)
                .text_size(13.0)
                .on_key_down(move |e| {
                    if e.is(NamedKey::Escape) && open.get_untracked().is_some() {
                        set_open(None, false);
                        return true;
                    }
                    false
                })
                .child(announcer("parallel-tabs-status", move || {
                    summary.with(|s| {
                        s.iter()
                            .map(|(st, n)| format!("{n} {}", st.word().to_lowercase()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                }))
                .child(
                    row(14.0)
                        .flex_wrap(true)
                        .child(
                            text_bound(move || data.with(|p| p.title.clone()))
                                .font_weight(600)
                                .text_size(15.0),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.tabs.len().to_string()))
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(each(
                            move || summary.get(),
                            |(s, _): &(TabStatus, usize)| *s,
                            move |item| {
                                let st = item.key();
                                row(5.0)
                                    .named("parallel-tabs-count")
                                    .text_color(move || st.tone(&c.get()))
                                    .child(glyph(st.glyph(), 14.0))
                                    .child(text_bound(move || {
                                        format!("{} {}", item.with_item(|(_, n)| *n), st.word().to_lowercase())
                                    }))
                            },
                        )),
                )
                .child(
                    div().height(2.0).background(move || Some(c.get().fill)).child(
                        div()
                            .named("parallel-tabs-overall")
                            .height(pct(100.0))
                            .width(move || pct(overall() * 100.0))
                            .transition(Properties::WIDTH)
                            .duration_ms(300.0)
                            .background(move || Some(c.get().fg)),
                    ),
                )
                .child(show(
                    move || data.with(|p| p.loading),
                    move || {
                        div()
                            .display(Display::Grid)
                            .grid_columns(gui::Tracks::repeat(2, gui::Track::Fr(1.0)))
                            .gap(12.0)
                            .children((0..4).map(|_| {
                                shadcn::skeleton()
                                    .named("parallel-tabs-skeleton")
                                    .aspect_ratio(1.4)
                                    .into_element()
                            }))
                    },
                ))
                .child(show(
                    move || !data.with(|p| p.loading) && open.with(Option::is_none),
                    move || grid(ctl, live_grid.clone(), set_open),
                ))
                .child(show(
                    move || open.with(Option::is_some),
                    move || expanded(ctl, live.clone(), set_open),
                ))
        })
        .into_element()
    }
}

fn status_line(c: ChatcnHandle, tab: impl Fn() -> Option<ParallelTab> + Copy + 'static) -> gui::Div {
    let status = move || tab().map(|t| t.status).unwrap_or_default();
    row(6.0)
        .padding_x(12.0)
        .height(40.0)
        .border_top(1.0)
        .border_color(move || Some(c.get().border))
        .child(
            row(5.0)
                .flex_shrink(0.0)
                .font_weight(600)
                .text_color(move || status().tone(&c.get()))
                .child(dynamic_view(status, |s| glyph(s.glyph(), 14.0)))
                .child(text_bound(move || status().word().to_owned())),
        )
        .child(
            text_bound(move || tab().map(|t| t.line()).unwrap_or_default())
                .truncate(true)
                .nowrap(true)
                .text_color(move || c.get().fg_muted),
        )
}

fn progress(c: ChatcnHandle, tab: impl Fn() -> Option<ParallelTab> + Copy + 'static) -> gui::Div {
    let share = move || {
        tab().map_or(0.0, |t| match t.status {
            TabStatus::Done => 1.0,
            _ => t.progress.filter(|v| v.is_finite()).unwrap_or(0.0).clamp(0.0, 1.0),
        })
    };
    div().height(2.0).child(
        div()
            .height(pct(100.0))
            .width(move || pct(share() * 100.0))
            .transition(Properties::WIDTH)
            .duration_ms(300.0)
            .background(move || Some(tab().map_or(c.get().fg, |t| t.status.tone(&c.get())))),
    )
}

fn head(c: ChatcnHandle, tab: impl Fn() -> Option<ParallelTab> + Copy + 'static) -> gui::Div {
    let title = move || tab().map(|t| t.title).unwrap_or_default();
    row(8.0)
        .padding_x(12.0)
        .height(40.0)
        .border_bottom(1.0)
        .border_color(move || Some(c.get().border))
        .child(site_letter(c, title))
        .child(
            text_bound(title)
                .font_weight(600)
                .flex_grow(1.0)
                .truncate(true)
                .nowrap(true),
        )
        .child(
            text_bound(move || tab().map(|t| split_url(&t.url).0).unwrap_or_default())
                .text_size(12.0)
                .nowrap(true)
                .text_color(move || c.get().fg_subtle),
        )
}

fn screen(c: ChatcnHandle, tab: impl Fn() -> Option<ParallelTab> + Copy + 'static) -> gui::Div {
    div()
        .position(Position::Relative)
        .aspect_ratio(1.6)
        .overflow(Overflow::Hidden)
        .background(move || Some(c.get().inset))
        .child(dynamic_view(
            move || tab().and_then(|t| t.screen),
            |s| match s {
                Some(s) => div().size(pct(100.0)).child(s.render()),
                None => div().size(pct(100.0)),
            },
        ))
}

fn actions(
    live: Value<ParallelTabsProps>,
    asked: Signal<HashSet<String>>,
    id: String,
    status: impl Fn() -> TabStatus + Copy + 'static,
) -> gui::Div {
    let (take_live, retry_live) = (live.clone(), live);
    let (take_id, retry_id) = (id.clone(), id);
    row(6.0)
        .child(show(
            move || status() == TabStatus::Waiting,
            move || {
                let (live, id) = (take_live.clone(), take_id.clone());
                button(ButtonVariant::Default, ButtonSize::Sm)
                    .child(glyph(crate::icons::hand(), 14.0))
                    .child(text("Take over"))
                    .into_div()
                    .named("parallel-tabs-take-over")
                    .on_click(move |_| act(&live, asked, id.clone(), |p| p.on_take_over.clone()))
            },
        ))
        .child(show(
            move || status() == TabStatus::Failed,
            move || {
                let (live, id) = (retry_live.clone(), retry_id.clone());
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .child(glyph(Icon::RotateCw, 14.0))
                    .child(text("Retry"))
                    .into_div()
                    .named("parallel-tabs-retry")
                    .on_click(move |_| act(&live, asked, id.clone(), |p| p.on_retry.clone()))
            },
        ))
}

fn grid(
    ctl: Ctl,
    live: Value<ParallelTabsProps>,
    set_open: impl Fn(Option<String>, bool) + Copy + 'static,
) -> gui::Div {
    let Ctl { c, data, .. } = ctl;
    let cols = move || data.with(|p| tab_columns(p.tabs.len(), p.columns));
    div()
        .named("parallel-tabs-grid")
        .display(Display::Grid)
        .grid_columns(move || gui::Tracks::repeat(cols(), gui::Track::Fr(1.0)))
        .gap(12.0)
        .child(each(
            move || data.with(|p| p.tabs.clone()),
            |t: &ParallelTab| t.id.clone(),
            move |item| {
                let id = item.key();
                let live = live.clone();
                let tab = move || Some(item.item());
                let status = move || item.with_item(|t| t.status);
                let handle = ctl.handles.with_untracked(|h| h.get(&id).copied()).unwrap_or_default();
                let mount_id = id.clone();
                on_mounted(move || {
                    if ctl.return_to.get_untracked().as_deref() == Some(mount_id.as_str()) {
                        ctl.return_to.set(None);
                        handle.focus();
                    }
                });
                let (open_id, key_id) = (id.clone(), id.clone());
                let waiting = move || status() == TabStatus::Waiting;
                col(0.0)
                    .named("parallel-tabs-tile")
                    .min_width(0.0)
                    .radius(move || c.get().radius.xl)
                    .border(1.0)
                    .border_color(move || {
                        Some(if waiting() {
                            c.get().status.amber.border
                        } else {
                            c.get().border
                        })
                    })
                    .background(move || Some(c.get().card))
                    .overflow(Overflow::Hidden)
                    .child(
                        col(0.0)
                            .named("parallel-tabs-open")
                            .role(Role::Button)
                            .focusable()
                            .track_focus(handle)
                            .aria_label(move || item.with_item(|t| format!("{}, {}", t.title, t.status.word())))
                            .on_click(move |_| set_open(Some(open_id.clone()), true))
                            .on_key_down(move |e| {
                                if e.is(NamedKey::Enter) || e.text.as_deref() == Some(" ") {
                                    set_open(Some(key_id.clone()), false);
                                    return true;
                                }
                                let ids =
                                    data.with_untracked(|p| p.tabs.iter().map(|t| t.id.clone()).collect::<Vec<_>>());
                                let Some(at) = ids.iter().position(|i| *i == key_id) else {
                                    return false;
                                };
                                let n = gui::untrack(cols);
                                let to = if e.is(NamedKey::ArrowRight) {
                                    at.checked_add(1)
                                } else if e.is(NamedKey::ArrowLeft) {
                                    at.checked_sub(1)
                                } else if e.is(NamedKey::ArrowDown) {
                                    at.checked_add(n)
                                } else if e.is(NamedKey::ArrowUp) {
                                    at.checked_sub(n)
                                } else {
                                    return false;
                                };
                                if let Some(next) = to.and_then(|i| ids.get(i)) {
                                    let h = ctl.handles.with_untracked(|h| h.get(next).copied());
                                    if let Some(h) = h {
                                        h.focus();
                                    }
                                }
                                true
                            })
                            .child(head(c, tab))
                            .child(screen(c, tab))
                            .child(status_line(c, tab)),
                    )
                    .child(show(
                        move || matches!(status(), TabStatus::Waiting | TabStatus::Failed),
                        move || {
                            div().padding_x(12.0).padding_bottom(10.0).child(actions(
                                live.clone(),
                                ctl.asked,
                                id.clone(),
                                status,
                            ))
                        },
                    ))
                    .child(progress(c, tab))
            },
        ))
}

fn expanded(
    ctl: Ctl,
    live: Value<ParallelTabsProps>,
    set_open: impl Fn(Option<String>, bool) + Copy + 'static,
) -> gui::Div {
    let Ctl { c, data, open, .. } = ctl;
    let tab = Computed::new(move || {
        let id = open.get()?;
        data.with(|p| p.tabs.iter().find(|t| t.id == id).cloned())
    });
    let current = move || tab.get();
    let status = move || tab.with(|t| t.as_ref().map(|t| t.status)).unwrap_or_default();
    let back = FocusHandle::new();
    on_mounted(move || back.focus());
    let enter = if ctl.by_pointer.get_untracked() {
        motion::enter(motion::PANEL)
    } else {
        motion::fade_in(0.0)
    };
    col(10.0)
        .named("parallel-tabs-expanded")
        .child(
            row(6.0)
                .flex_wrap(true)
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .child(glyph(Icon::ArrowLeft, 14.0))
                        .child(text("All tabs"))
                        .into_div()
                        .named("parallel-tabs-back")
                        .track_focus(back)
                        .on_click(move |_| set_open(None, true)),
                )
                .child(each(
                    move || {
                        let id = open.get();
                        data.with(|p| {
                            p.tabs
                                .iter()
                                .filter(|t| Some(&t.id) != id.as_ref())
                                .cloned()
                                .collect::<Vec<_>>()
                        })
                    },
                    |t: &ParallelTab| t.id.clone(),
                    move |item| {
                        let id = item.key();
                        row(6.0)
                            .named("parallel-tabs-chip")
                            .role(Role::Button)
                            .focusable()
                            .aria_label(move || item.with_item(|t| format!("{}, {}", t.title, t.status.word())))
                            .height(28.0)
                            .padding_x(10.0)
                            .radius(999.0)
                            .border(1.0)
                            .border_color(move || {
                                Some(if item.with_item(|t| t.status == TabStatus::Waiting) {
                                    c.get().status.amber.border
                                } else {
                                    c.get().border
                                })
                            })
                            .text_size(12.0)
                            .on_click(move |_| set_open(Some(id.clone()), true))
                            .child(
                                div()
                                    .text_color(move || item.with_item(|t| t.status.tone(&c.get())))
                                    .child(dynamic_view(
                                        move || item.with_item(|t| t.status),
                                        |s| glyph(s.glyph(), 12.0),
                                    )),
                            )
                            .child(text_bound(move || item.with_item(|t| t.title.clone())))
                    },
                )),
        )
        .child(
            col(0.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || {
                    Some(if status() == TabStatus::Waiting {
                        c.get().status.amber.border
                    } else {
                        c.get().border
                    })
                })
                .background(move || Some(c.get().card))
                .overflow(Overflow::Hidden)
                .animation(enter)
                .child(head(c, current))
                .child(screen(c, current))
                .child(status_line(c, current))
                .child(dynamic_view(
                    move || open.get().unwrap_or_default(),
                    move |id| {
                        div().padding_x(12.0).padding_bottom(10.0).child(actions(
                            live.clone(),
                            ctl.asked,
                            id.clone(),
                            status,
                        ))
                    },
                ))
                .child(progress(c, current)),
        )
}
