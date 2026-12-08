//! News stack for an app response.

use super::widget_skeletons::{action, card, column, heading, line, move_index, toggle};
use crate::agents::parts::Latest;
use crate::commerce::parts::windowed;
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Computed, Element};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewsStackItem {
    /// id value.
    pub id: String,
    /// title value.
    pub title: String,
    /// source value.
    pub source: String,
    /// published at value.
    pub published_at: Option<std::time::SystemTime>,
    /// summary value.
    pub summary: Option<String>,
    /// image value.
    pub image: Option<gui::ImageSource>,
    /// url value.
    pub url: Option<String>,
    /// kind value.
    pub kind: Option<String>,
    /// also from value.
    pub also_from: Vec<String>,
}
impl NewsStackItem {
    setters!(id: String, title: String, source: String, published_at: Option<std::time::SystemTime>, summary: Option<String>, image: Option<gui::ImageSource>, url: Option<String>, kind: Option<String>, also_from: Vec<String>);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct NewsStackProps {
    /// items setting.
    pub items: Vec<NewsStackItem>,
    /// title setting.
    pub title: String,
    /// updated at setting.
    pub updated_at: Option<std::time::SystemTime>,
    /// now setting.
    pub now: Option<std::time::SystemTime>,
    /// new since setting.
    pub new_since: Option<std::time::SystemTime>,
    /// open setting.
    pub open: Option<Option<String>>,
    /// default open setting.
    pub default_open: Option<String>,
    /// on open change setting.
    pub on_open_change: Option<Callback<Option<String>, ()>>,
    /// on read setting.
    pub on_read: Option<Callback<NewsStackItem, ()>>,
    /// visible items setting.
    pub visible_items: usize,
    /// status setting.
    pub status: NewsStackStatus,
    /// on retry setting.
    pub on_retry: Option<Callback<(), ()>>,
    /// on expand setting.
    pub on_expand: Option<Callback<(), ()>>,
    /// locale setting.
    pub locale: String,
    /// read label setting.
    pub read_label: String,
}
impl Default for NewsStackProps {
    fn default() -> Self {
        Self {
            items: Default::default(),
            title: "Headlines".to_owned(),
            updated_at: Default::default(),
            now: Default::default(),
            new_since: Default::default(),
            open: Default::default(),
            default_open: Default::default(),
            on_open_change: None,
            on_read: None,
            visible_items: 4,
            status: Default::default(),
            on_retry: None,
            on_expand: None,
            locale: "en".to_owned(),
            read_label: "Read at source".to_owned(),
        }
    }
}
impl NewsStackProps {
    setters!(items: Vec<NewsStackItem>, title: String, updated_at: Option<std::time::SystemTime>, now: Option<std::time::SystemTime>, new_since: Option<std::time::SystemTime>, open: Option<Option<String>>, default_open: Option<String>, visible_items: usize, status: NewsStackStatus, locale: String, read_label: String);
    /// Install the on open change handler.
    #[must_use]
    pub fn on_open_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_open_change = Some(Callback::new(f));
        self
    }
    /// Install the on read handler.
    #[must_use]
    pub fn on_read(mut self, f: impl Fn(NewsStackItem) + 'static) -> Self {
        self.on_read = Some(Callback::new(f));
        self
    }
    /// Install the on retry handler.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
    /// Install the on expand handler.
    #[must_use]
    pub fn on_expand(mut self, f: impl Fn() + 'static) -> Self {
        self.on_expand = Some(Callback::new(move |()| f()));
        self
    }
}

/// Feed state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NewsStackStatus {
    /// Headlines available.
    #[default]
    Ready,
    /// Fetching stories.
    Loading,
    /// Fetch failed.
    Error,
}

/// Build the news stack.
pub fn news_stack<M>(props: impl IntoValue<NewsStackProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let open = Signal::new(gui::untrack(|| p.with(|p| p.default_open.clone())));
        let expanded = Signal::new(false);
        let tick =
            crate::agents::parts::use_now(std::time::Duration::from_secs(60), move || p.with(|p| p.now.is_none()));
        let active = move || p.with(|p| p.open.clone()).unwrap_or_else(|| open.get());
        let change = move |next: Option<String>| {
            if source.now(|p| p.open.is_none()) {
                open.set(next.clone());
            }
            if let Some(f) = source.now(|p| p.on_open_change.clone()) {
                let _ = f.call(next);
            }
        };
        let articles = move || {
            p.with(|p| {
                let limit = if expanded.get() { usize::MAX } else { p.visible_items };
                p.items.iter().take(limit).cloned().collect::<Vec<_>>()
            })
        };
        card("news-stack")
            .child(heading(move || p.with(|p| p.title.clone())))
            .on_key_down(move |e| {
                let ids = articles().into_iter().map(|a| a.id).collect::<Vec<_>>();
                let current = active().and_then(|id| ids.iter().position(|item| *item == id));
                let index = match e.key {
                    Key::Named(NamedKey::ArrowUp) => current.map_or(0, |i| move_index(i, ids.len(), true)),
                    Key::Named(NamedKey::ArrowDown) => current.map_or(0, |i| move_index(i, ids.len(), false)),
                    Key::Named(NamedKey::Home) => 0,
                    Key::Named(NamedKey::End) => ids.len().saturating_sub(1),
                    _ => return false,
                };
                if let Some(id) = ids.get(index) {
                    change(Some(id.clone()));
                }
                true
            })
            .child(show(
                move || p.with(|p| p.on_expand.is_some()),
                move || {
                    action(
                        "news-stack-expand",
                        || "Expand".into(),
                        move || {
                            if let Some(f) = source.now(|p| p.on_expand.clone()) {
                                let _ = f.call(());
                            }
                        },
                    )
                },
            ))
            .child(
                show(
                    move || p.with(|p| p.status == NewsStackStatus::Ready),
                    move || {
                        column()
                            .child(windowed(
                                52.0,
                                340.0,
                                Computed::new(articles),
                                |a| a.id.clone(),
                                move |item| {
                                    let id = item;
                                    let meta = item;
                                    let text = item;
                                    let read = item;
                                    let selected = move || active().as_ref() == Some(&id.with(|a| a.id.clone()));
                                    column()
                                        .child(
                                            toggle(
                                                "news-stack-headline",
                                                move || item.with(|a| a.title.clone()),
                                                selected,
                                                move || {
                                                    change((!selected()).then(|| id.with_untracked(|a| a.id.clone())))
                                                },
                                            )
                                            .aria_expanded(move || Some(selected())),
                                        )
                                        .child(line(move || {
                                            let _ = tick.get();
                                            let now = p.with(|p| p.now).unwrap_or_else(gui::clock::wall_time);
                                            meta.with(|a| {
                                                let mut out = vec![a.source.clone()];
                                                if let Some(published) = a.published_at {
                                                    let delta =
                                                        now.duration_since(published).unwrap_or_default().as_secs();
                                                    out.push(if delta < 3600 {
                                                        format!("{} min ago", delta / 60)
                                                    } else if delta < 86400 {
                                                        format!("{} h ago", delta / 3600)
                                                    } else {
                                                        format!("{} d ago", delta / 86400)
                                                    });
                                                    if p.with(|p| p.new_since.is_some_and(|n| published > n)) {
                                                        out.push("New".into());
                                                    }
                                                }
                                                out.extend(a.kind.clone());
                                                out.join(" · ")
                                            })
                                        }))
                                        .child(show(selected, move || {
                                            let related = text;
                                            let summary = text;
                                            column()
                                                .child(gui::text_bound(move || {
                                                    summary.with(|a| a.summary.clone().unwrap_or_default())
                                                }))
                                                .child(gui::component::dynamic_view(
                                                    move || {
                                                        crate::agents::parts::Pic(related.with(|a| a.image.clone()))
                                                    },
                                                    |img| {
                                                        img.0.clone().map(|src| {
                                                            gui::image(src)
                                                                .width(pct(100.0))
                                                                .height(112.0)
                                                                .aria_hidden(true)
                                                        })
                                                    },
                                                ))
                                                .child(line(move || related.with(|a| a.also_from.join(" · "))))
                                                .child(
                                                    action(
                                                        "news-stack-read",
                                                        move || p.with(|p| p.read_label.clone()),
                                                        move || {
                                                            if let Some(f) = source.now(|p| p.on_read.clone()) {
                                                                let _ = f.call(read.get_untracked());
                                                            }
                                                        },
                                                    )
                                                    .disabled(move || p.with(|p| p.on_read.is_none())),
                                                )
                                        }))
                                },
                            ))
                            .child(show(
                                move || p.with(|p| p.items.len() > p.visible_items),
                                move || {
                                    action(
                                        "news-stack-more",
                                        move || {
                                            if expanded.get() {
                                                "Show fewer".into()
                                            } else {
                                                "Show all headlines".into()
                                            }
                                        },
                                        move || expanded.set(!expanded.get_untracked()),
                                    )
                                },
                            ))
                    },
                )
                .or_else(move || {
                    column()
                        .child(line(move || {
                            p.with(|p| {
                                if p.status == NewsStackStatus::Loading {
                                    "Loading headlines".into()
                                } else {
                                    "News unavailable".into()
                                }
                            })
                        }))
                        .child(show(
                            move || p.with(|p| p.status == NewsStackStatus::Error && p.on_retry.is_some()),
                            move || {
                                action(
                                    "news-stack-retry",
                                    || "Retry".into(),
                                    move || {
                                        if let Some(f) = source.now(|p| p.on_retry.clone()) {
                                            let _ = f.call(());
                                        }
                                    },
                                )
                            },
                        ))
                }),
            )
            .into_element()
    })
    .into_element()
}
