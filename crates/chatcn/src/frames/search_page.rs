//! A search frame with inline citations and viewport-local navigation.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Element, ListState, NamedKey, Role, Signal, div, text, text_bound};
use std::collections::BTreeMap;

/// A result and its optional destination.
#[derive(Clone, Default, PartialEq)]
pub struct SearchFrameResult {
    /// Stable id used by citations.
    pub id: String,
    /// Site name or hostname.
    pub domain: String,
    /// Breadcrumbs after the hostname.
    pub path: Vec<String>,
    /// Linked title.
    pub title: String,
    /// Result extract.
    pub snippet: String,
    /// Paid placement.
    pub sponsored: bool,
    /// Destination displayed by the host app.
    pub href: Option<String>,
}
/// An answer and the mapping from citation number to result.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct SearchFrameAnswer {
    /// Answer containing optional bracketed decimal citations.
    pub text: String,
    /// Citation number to result id.
    pub cite: BTreeMap<u32, String>,
}
/// One token in an answer paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchCitation {
    /// Verbatim text.
    Text(String),
    /// Citation number.
    Number(u32),
}
/// Parse citation marks while preserving all surrounding text and malformed marks.
pub fn parse_citations(text: &str) -> Vec<SearchCitation> {
    citation_ranges(text)
        .into_iter()
        .filter_map(|(range, number)| {
            number
                .map(SearchCitation::Number)
                .or_else(|| text.get(range).map(|s| SearchCitation::Text(s.to_owned())))
        })
        .collect()
}
fn citation_ranges(text: &str) -> Vec<(std::ops::Range<usize>, Option<u32>)> {
    let mut tokens = Vec::new();
    let mut plain_start = 0;
    let mut begin = None;
    for (at, ch) in text.char_indices() {
        match ch {
            '[' => begin = Some(at),
            ']' => {
                if let Some(start) = begin.take()
                    && let Some(number) = text.get(start.saturating_add(1)..at)
                    && !number.is_empty()
                    && let Ok(number) = number.parse::<u32>()
                {
                    if plain_start < start {
                        tokens.push((plain_start..start, None));
                    }
                    let end = at.saturating_add(1);
                    tokens.push((start..end, Some(number)));
                    plain_start = end;
                }
            }
            ch if !ch.is_ascii_digit() => begin = None,
            _ => {}
        }
    }
    if plain_start < text.len() {
        tokens.push((plain_start..text.len(), None));
    }
    tokens
}
fn host(s: &str) -> String {
    let s = s.trim().split_once("://").map_or(s.trim(), |(_, tail)| tail);
    let s = s
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    s.strip_prefix("www.").unwrap_or(&s).to_owned()
}
/// Match the named site and its subdomains on hostname label boundaries.
pub fn matches_domain(domain: &str, highlight: &str) -> bool {
    let domain = host(domain);
    let highlight = host(highlight);
    !highlight.is_empty()
        && (domain == highlight
            || domain
                .strip_suffix(&highlight)
                .is_some_and(|prefix| prefix.ends_with('.')))
}

/// Configuration for SearchPage.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SearchPageProps {
    /// The query.
    pub query: String,
    /// The answer.
    pub answer: Option<SearchFrameAnswer>,
    /// The answer content.
    pub answer_content: Option<FrameSlot>,
    /// The results.
    pub results: Vec<SearchFrameResult>,
    /// The streaming.
    pub streaming: bool,
    /// The highlight.
    pub highlight: String,
    /// The active.
    pub active: Bind<Option<u32>>,
    /// The expanded.
    pub expanded: Bind<bool>,
    /// The aside.
    pub aside: Option<FrameSlot>,
    /// The brand.
    pub brand: String,
    /// The tabs.
    pub tabs: Vec<String>,
    /// The tab.
    pub tab: String,
    /// The on tab change.
    pub on_tab_change: Option<Callback<String>>,
    /// The on query change.
    pub on_query_change: Option<Callback<String>>,
    /// The on search.
    pub on_search: Option<Callback<String>>,
    /// The on open.
    pub on_open: Option<Callback<String>>,
    /// The chrome.
    pub chrome: FrameChrome,
    /// The address.
    pub address: String,
    /// The answer label.
    pub answer_label: String,
    /// The placeholder.
    pub placeholder: String,
    /// The empty.
    pub empty: Option<FrameSlot>,
    /// The clearing.
    pub clearing: bool,
    /// The frame.
    pub frame: FrameOptions,
}
impl Default for SearchPageProps {
    fn default() -> Self {
        Self {
            query: Default::default(),
            answer: Default::default(),
            answer_content: Default::default(),
            results: Default::default(),
            streaming: Default::default(),
            highlight: Default::default(),
            active: Default::default(),
            expanded: Default::default(),
            aside: Default::default(),
            brand: "Peruse".into(),
            tabs: ["All", "Images", "News", "Shopping"].map(str::to_owned).to_vec(),
            tab: "All".into(),
            on_tab_change: Default::default(),
            on_query_change: Default::default(),
            on_search: Default::default(),
            on_open: Default::default(),
            chrome: Default::default(),
            address: Default::default(),
            answer_label: "Overview".into(),
            placeholder: "Search or ask a question…".into(),
            empty: Default::default(),
            clearing: Default::default(),
            frame: FrameOptions::desktop(1280.0, 900.0),
        }
    }
}
impl SearchPageProps {
    setters!(query: String, answer: Option<SearchFrameAnswer>, answer_content: Option<FrameSlot>, results: Vec<SearchFrameResult>, streaming: bool, highlight: String, active: Bind<Option<u32>>, expanded: Bind<bool>, aside: Option<FrameSlot>, brand: String, tabs: Vec<String>, tab: String, on_tab_change: Option<Callback<String>>, on_query_change: Option<Callback<String>>, on_search: Option<Callback<String>>, on_open: Option<Callback<String>>, chrome: FrameChrome, address: String, answer_label: String, placeholder: String, empty: Option<FrameSlot>, clearing: bool, frame: FrameOptions);
}

/// Search results and cited answer with cross-linked sources.
pub fn search_page<M>(props: impl IntoValue<SearchPageProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let init = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let active = use_model(init.active);
        let expanded = use_model(init.expanded);
        let query = gui::TextField::new(init.query);
        let hovered = Signal::new(None::<u32>);
        let list = ListState::new(106.0);
        let results = Computed::new(move || data.with(|p| p.results.clone()));
        let answer = Computed::new(move || data.with(|p| p.answer.clone().unwrap_or_default()));
        let c = use_chatcn();
        let reveal = reveal_words(
            move || (answer.with(|a| a.text.clone()), data.with(|p| p.streaming)),
            std::time::Duration::from_millis(28),
        );
        let _external = gui::watch(
            move || data.with(|p| p.query.clone()),
            move |q, _| query.set_text(q.clone()),
        );
        let _edit = gui::watch(
            move || query.text(),
            move |new, _| {
                if let Some(cb) = latest.now(|p| (p.query != *new).then(|| p.on_query_change.clone()).flatten()) {
                    cb.call(new.clone());
                }
            },
        );
        let select = move |n| {
            active.set(Some(n));
            expanded.set(true);
            if let Some(id) = answer.with_untracked(|a| a.cite.get(&n).cloned())
                && let Some(at) = results.with_untracked(|r| r.iter().position(|r| r.id == id))
            {
                list.scroll_into_view(u64::try_from(at).unwrap_or(u64::MAX));
            }
        };
        let lit = move || {
            hovered
                .get()
                .or_else(|| active.get().flatten())
                .and_then(|n| answer.with(|a| a.cite.get(&n).cloned()))
        };
        let long = move || answer.with(|a| a.text.lines().count() > 7 || a.text.chars().count() > 470);
        frame_viewport(
            move || data.with(|p| p.frame),
            col(0.0)
                .named("search-page")
                .height(pct(100.0))
                .min_height(0.0)
                .child(chrome(
                    move || data.with(|p| p.chrome),
                    move || {
                        data.with(|p| {
                            if p.address.is_empty() {
                                format!("search.example  /  {}", p.query)
                            } else {
                                p.address.clone()
                            }
                        })
                    },
                ))
                .child(
                    row(16.0)
                        .padding(16.0)
                        .child(
                            text_bound(move || data.with(|p| p.brand.clone()))
                                .text_size(24.0)
                                .font_weight(650),
                        )
                        .child(
                            shadcn::input()
                                .field(query)
                                .named("search-page-query")
                                .placeholder(move || data.with(|p| p.placeholder.clone()))
                                .read_only(move || data.with(|p| p.on_query_change.is_none() && p.on_search.is_none()))
                                .map(move |input| {
                                    input.width(pct(75.0)).aria_label("Search").on_key_down(move |ev| {
                                        if ev.is(NamedKey::Enter)
                                            && !query.edit.with_untracked(|e| e.preedit().is_some())
                                        {
                                            if let Some(cb) = latest.now(|p| p.on_search.clone()) {
                                                cb.call(query.text());
                                                return true;
                                            }
                                        }
                                        false
                                    })
                                }),
                        ),
                )
                .child(gui::component::dynamic_view(
                    move || data.with(|p| p.tabs.clone()),
                    move |tabs| {
                        row(7.0)
                            .role(Role::TabList)
                            .padding_x(16.0)
                            .children(tabs.iter().cloned().map(|tab| {
                                let words = tab.clone();
                                let active = tab.clone();
                                div()
                                    .role(Role::Tab)
                                    .focusable()
                                    .padding(6.0)
                                    .aria_selected(move || Some(data.with(|p| p.tab == active)))
                                    .on_click(move |_| {
                                        if let Some(cb) = latest.now(|p| p.on_tab_change.clone()) {
                                            cb.call(tab.clone());
                                        }
                                    })
                                    .child(text(words))
                            }))
                    },
                ))
                .child(
                    row(16.0)
                        .min_height(0.0)
                        .flex_grow(1.0)
                        .align_items(Align::Stretch)
                        .padding(16.0)
                        .child(
                            col(12.0)
                                .min_width(0.0)
                                .flex_grow(1.0)
                                .opacity(move || if data.with(|p| p.clearing) { 0.0 } else { 1.0 })
                                .child(show(
                                    move || {
                                        data.with(|p| p.answer.is_some() || p.answer_content.is_some() || p.streaming)
                                    },
                                    move || {
                                        panel(8.0)
                                            .named("search-page-answer")
                                            .child(
                                                text_bound(move || data.with(|p| p.answer_label.clone()))
                                                    .font_weight(600),
                                            )
                                            .child(slot(move || data.with(|p| p.answer_content.clone())))
                                            .child(crate::conversation::thinking_indicator(
                                                crate::conversation::ThinkingIndicatorProps::default().active(
                                                    move || {
                                                        data.with(|p| p.streaming) && answer.with(|a| a.text.is_empty())
                                                    },
                                                ),
                                            ))
                                            .child(
                                                gui::text_spans(move || {
                                                    let shown = reveal.get();
                                                    let selected_result = lit();
                                                    let ink = c.get();
                                                    answer.with(|answer| {
                                                        let mut spans = Vec::new();
                                                        for (range, number) in citation_ranges(&answer.text) {
                                                            let Some(fragment) = answer.text.get(range.clone()) else {
                                                                continue;
                                                            };
                                                            if let Some(n) = number {
                                                                if range.end > shown {
                                                                    spans.push(
                                                                        gui::span(format!("\u{2060}{fragment}"))
                                                                            .text_color(ink.fg.opacity(0.0)),
                                                                    );
                                                                    continue;
                                                                }
                                                                let id = answer.cite.get(&n);
                                                                let title = id.and_then(|id| {
                                                                    results.with(|r| {
                                                                        r.iter()
                                                                            .find(|r| &r.id == id)
                                                                            .map(|r| r.title.clone())
                                                                    })
                                                                });
                                                                let span = gui::span(format!("\u{2060}{fragment}"))
                                                                    .radius(4.0)
                                                                    .background(if selected_result.as_ref() == id {
                                                                        ink.fill_active
                                                                    } else {
                                                                        ink.fill
                                                                    });
                                                                spans.push(if let Some(title) = title {
                                                                    span.acts(move |a| {
                                                                        a.aria_label(format!("Citation {n}: {title}"))
                                                                            .on_click(move |_| select(n))
                                                                            .on_hover(move |on| {
                                                                                hovered.set(on.then_some(n))
                                                                            })
                                                                    })
                                                                } else {
                                                                    span
                                                                });
                                                            } else {
                                                                let shown = shown
                                                                    .saturating_sub(range.start)
                                                                    .min(fragment.len());
                                                                spans.extend(reveal_spans(fragment, shown, ink.fg));
                                                            }
                                                        }
                                                        spans
                                                    })
                                                })
                                                .line_clamp(
                                                    move || {
                                                        if !expanded.get().unwrap_or(false) && long() {
                                                            7
                                                        } else {
                                                            u16::MAX
                                                        }
                                                    },
                                                ),
                                            )
                                            .child(gui::component::dynamic_view(
                                                move || {
                                                    answer.with(|a| {
                                                        a.cite
                                                            .iter()
                                                            .map(|(n, id)| (*n, id.clone()))
                                                            .collect::<Vec<_>>()
                                                    })
                                                },
                                                move |cites| {
                                                    row(6.0)
                                                        .named("search-page-sources")
                                                        .overflow(Overflow::Scroll)
                                                        .children(cites.iter().map(|(n, id)| {
                                                            let number = *n;
                                                            let id = id.clone();
                                                            let selected = id.clone();
                                                            panel(0.0)
                                                                .padding(4.0)
                                                                .flex_shrink(0.0)
                                                                .ring(move || {
                                                                    (lit().as_ref() == Some(&selected)
                                                                        || results.with(|r| {
                                                                            r.iter()
                                                                                .find(|r| r.id == selected)
                                                                                .is_some_and(|r| {
                                                                                    data.with(|cfg| {
                                                                                        matches_domain(
                                                                                            &r.domain,
                                                                                            &cfg.highlight,
                                                                                        )
                                                                                    })
                                                                                })
                                                                        }))
                                                                    .then(|| Ring::new(1.0, c.get().accent))
                                                                })
                                                                .child(button(
                                                                    "search-page-source",
                                                                    move || {
                                                                        results.with(|results| {
                                                                            results
                                                                                .iter()
                                                                                .find(|row| row.id == id)
                                                                                .map_or_else(
                                                                                    || format!("[{number}]"),
                                                                                    |r| {
                                                                                        format!(
                                                                                            "[{number}] {}",
                                                                                            r.domain
                                                                                        )
                                                                                    },
                                                                                )
                                                                        })
                                                                    },
                                                                    || false,
                                                                    move || select(number),
                                                                ))
                                                        }))
                                                },
                                            ))
                                            .child(show(long, move || {
                                                button(
                                                    "search-page-expand",
                                                    move || {
                                                        if expanded.get().unwrap_or(false) {
                                                            "Show less"
                                                        } else {
                                                            "Show more"
                                                        }
                                                        .into()
                                                    },
                                                    || false,
                                                    move || expanded.set(!expanded.get_untracked().unwrap_or(false)),
                                                )
                                            }))
                                    },
                                ))
                                .child(show(
                                    move || results.with(Vec::is_empty),
                                    move || div().child(slot(move || data.with(|p| p.empty.clone()))),
                                ))
                                .child(
                                    windowed(
                                        list,
                                        results,
                                        |r| &r.id,
                                        move |r| {
                                            let marked = move || {
                                                r.with(|r| data.with(|p| matches_domain(&r.domain, &p.highlight)))
                                            };
                                            let selected = move || r.with(|r| lit().as_ref() == Some(&r.id));
                                            col(4.0)
                                                .named("search-page-result")
                                                .padding(8.0)
                                                .radius(8.0)
                                                .role(Role::Article)
                                                .ring(move || {
                                                    (marked() || selected()).then(|| Ring::new(1.0, c.get().accent))
                                                })
                                                .child(muted(move || {
                                                    r.with(|r| {
                                                        format!(
                                                            "{}{}{}",
                                                            if r.sponsored { "Sponsored · " } else { "" },
                                                            r.domain,
                                                            if r.path.is_empty() {
                                                                String::new()
                                                            } else {
                                                                format!(" › {}", r.path.join(" › "))
                                                            }
                                                        )
                                                    })
                                                }))
                                                .child(show(
                                                    move || r.with(|r| r.href.is_some()),
                                                    move || {
                                                        div()
                                                            .role(Role::Link)
                                                            .focusable()
                                                            .child(
                                                                text_bound(move || r.with(|r| r.title.clone()))
                                                                    .font_weight(600),
                                                            )
                                                            .on_click(move |_| {
                                                                if let (Some(url), Some(cb)) = (
                                                                    r.with(|r| r.href.clone()),
                                                                    latest.now(|p| p.on_open.clone()),
                                                                ) {
                                                                    cb.call(url);
                                                                }
                                                            })
                                                    },
                                                ))
                                                .child(show(
                                                    move || r.with(|r| r.href.is_none()),
                                                    move || {
                                                        text_bound(move || r.with(|r| r.title.clone())).font_weight(600)
                                                    },
                                                ))
                                                .child(muted(move || r.with(|r| r.snippet.clone())).line_clamp(2))
                                                .child(show(
                                                    move || {
                                                        marked()
                                                            && r.with(|r| {
                                                                answer.with(|a| a.cite.values().any(|id| id == &r.id))
                                                            })
                                                    },
                                                    || text("Cited").text_size(11.0),
                                                ))
                                        },
                                    )
                                    .min_height(0.0)
                                    .flex_grow(1.0),
                                ),
                        )
                        .child(show(
                            move || data.with(|p| p.frame.viewport.width >= 1100.0 && p.aside.is_some()),
                            move || {
                                col(0.0)
                                    .width(280.0)
                                    .child(slot(move || data.with(|p| p.aside.clone())))
                            },
                        )),
                ),
        )
    })
    .into_element()
}
