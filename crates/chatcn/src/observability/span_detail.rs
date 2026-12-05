//! Inspect a selected span and copy a credential-redacted HTTP command.

use gui::component::{
    dynamic_view, each,
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Role, ValueRange, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, tabs};

use crate::code::{HttpRequest, SECRET_HEADERS, StackTraceProps, StackTraceVariant, curl_command, stack_trace};
use crate::content::{JsonViewerProps, json_viewer};
use crate::hooks::use_copy;
use crate::theme::use_chatcn;
use crate::{Json, read};

use super::parts::{TraceSpan, col, format_span_ms, panel, row, segmented};

/// A section of span details.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpanDetailTab {
    /// Data the span received.
    #[default]
    Input,
    /// Data the span produced.
    Output,
    /// Extra recorded attributes.
    Metadata,
    /// Events during the span.
    Events,
    /// Evaluation scores.
    Scores,
}

impl SpanDetailTab {
    const ALL: [(Self, &'static str); 5] = [
        (Self::Input, "Input"),
        (Self::Output, "Output"),
        (Self::Metadata, "Metadata"),
        (Self::Events, "Events"),
        (Self::Scores, "Scores"),
    ];
}

/// How to present structured span data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpanDetailView {
    /// Readable layout for data.
    #[default]
    Pretty,
    /// Structured JSON tree.
    Json,
}

/// The surface behind the detail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpanDetailVariant {
    /// Standalone card.
    #[default]
    Card,
    /// Appearance inside an existing panel.
    Plain,
}

/// Data supplied to the detail panel.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpanDetailProps {
    /// The selected span.
    pub span: Option<TraceSpan>,
    /// Maximum scrollable detail height in pixels.
    pub max_height: f32,
    /// Surface treatment.
    pub variant: SpanDetailVariant,
    /// Show a placeholder while loading.
    pub loading: bool,
    /// Caption when no span is selected.
    pub title: String,
    /// Message when no span is selected.
    pub empty: String,
    /// Locale for readouts.
    pub locale: String,
    /// Handler for the close action.
    pub on_close: Option<Callback<()>>,
}

impl Default for SpanDetailProps {
    fn default() -> Self {
        Self {
            span: None,
            max_height: 360.0,
            variant: SpanDetailVariant::Card,
            loading: false,
            title: "Span detail".to_owned(),
            empty: "Select a span to inspect it.".to_owned(),
            locale: "en".to_owned(),
            on_close: None,
        }
    }
}

impl SpanDetailProps {
    setters!(span: Option<TraceSpan>, max_height: f32, variant: SpanDetailVariant,
        loading: bool, title: String, empty: String, locale: String);

    #[must_use]
    /// Handler for the close action.
    pub fn on_close(mut self, f: impl Fn() + 'static) -> Self {
        self.on_close = Some(Callback::new(move |()| f()));
        self
    }
}

/// A span detail builder.
#[must_use]
pub struct SpanDetail {
    props: Value<SpanDetailProps>,
    tab: Bind<SpanDetailTab>,
    view: Bind<SpanDetailView>,
}

/// Inspect a selected span.
pub fn span_detail<M>(props: impl IntoValue<SpanDetailProps, M>) -> SpanDetail {
    SpanDetail {
        props: props.into_value(),
        tab: Bind::default(),
        view: Bind::default(),
    }
}

impl SpanDetail {
    bind_setters!(tab: SpanDetailTab, tab_model, tab, default_tab, on_tab_change);
    bind_setters!(view: SpanDetailView, view_model, view, default_view, on_view_change);
}

fn curl(request: &super::parts::SpanRequest) -> String {
    let valid_method = !request.method.is_empty() && request.method.bytes().all(|byte| byte.is_ascii_alphabetic());
    if !valid_method {
        return String::new();
    }
    let headers = request
        .headers
        .iter()
        .map(|(name, value)| {
            if let Some(secret) = SECRET_HEADERS.iter().find(|secret| name.eq_ignore_ascii_case(secret)) {
                ((*secret).to_owned(), String::new())
            } else {
                (name.clone(), value.clone())
            }
        })
        .collect();
    curl_command(
        &HttpRequest::new(&request.method, &request.url)
            .headers(headers)
            .body(request.body.clone()),
        |name| SECRET_HEADERS.contains(&name),
    )
    .replace("authorization: $AUTHORIZATION", "Authorization: $API_KEY")
}

fn readable(value: &Json) -> String {
    let messages = value.as_array().or_else(|| value.get("messages")?.as_array());
    if let Some(messages) = messages
        && !messages.is_empty()
        && messages.iter().all(|m| m.get("role").is_some())
    {
        return messages
            .iter()
            .map(|message| {
                let role = message.get("role").and_then(Json::as_str).unwrap_or("Message");
                let content = message
                    .get("content")
                    .map(|part| part.as_str().map_or_else(|| part.to_string(), str::to_owned))
                    .unwrap_or_default();
                format!("{role}\n{content}")
            })
            .collect::<Vec<_>>()
            .join("\n\n");
    }
    match value {
        Json::Object(fields) => fields
            .iter()
            .map(|(key, value)| {
                format!(
                    "{key}: {}",
                    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Json::String(words) => words.clone(),
        Json::Null => "No data recorded".to_owned(),
        _ => value.to_string(),
    }
}

impl IntoElement for SpanDetail {
    fn into_element(self) -> Element {
        let Self { props, tab, view } = self;
        component(move || {
            let c = use_chatcn();
            let close = props.clone();
            let close_visible = props.clone();
            let data = Computed::new(move || read(&props));
            let tab = use_model(tab);
            let view = use_model(view);
            let span = Computed::new(move || data.with(|p| p.span.clone()));
            let copy = use_copy();
            let request = Computed::new(move || span.with(|span| span.as_ref()?.request.as_ref().map(curl)));
            let content = tabs(
                Bind::value(move || tab.get().unwrap_or_default()).on_change(move |value| tab.set(value)),
                move |parts| {
                    let mut output = vec![parts.list(|list| {
                        SpanDetailTab::ALL
                            .into_iter()
                            .map(|(tab, label)| {
                                list.trigger(tab, move || {
                                    span.with(|span| match (tab, span.as_ref()) {
                                        (SpanDetailTab::Output, Some(span)) if span.error.is_some() => {
                                            "Output · Failed".to_owned()
                                        }
                                        (SpanDetailTab::Scores, Some(span))
                                            if span.scores.iter().any(|s| s.passed() == Some(false)) =>
                                        {
                                            "Scores · Failed".to_owned()
                                        }
                                        _ => label.to_owned(),
                                    })
                                })
                            })
                            .collect()
                    })];
                    for (tab, _) in SpanDetailTab::ALL {
                        let area = col(8.0)
                            .max_height(move || data.with(|p| p.max_height))
                            .overflow_y(Overflow::Scroll);
                        let area = match tab {
                            SpanDetailTab::Events => area.child(text_bound(move || {
                                span.with(|span| {
                                    span.as_ref()
                                        .map(|span| {
                                            span.events
                                                .iter()
                                                .map(|event| {
                                                    format!(
                                                        "{} · {} {}",
                                                        format_span_ms(event.at_ms),
                                                        event.name,
                                                        event.detail.as_deref().unwrap_or("")
                                                    )
                                                })
                                                .collect::<Vec<_>>()
                                                .join("\n")
                                        })
                                        .unwrap_or_default()
                                })
                            })),
                            SpanDetailTab::Scores => area.child(each(
                                move || {
                                    span.with(|span| {
                                        (0..span.as_ref().map_or(0, |span| span.scores.len())).collect::<Vec<_>>()
                                    })
                                },
                                |index| *index,
                                move |score| {
                                    let score = score.key();
                                    let value = move || {
                                        span.with(|span| {
                                            span.as_ref()
                                                .and_then(|s| s.scores.get(score))
                                                .cloned()
                                                .unwrap_or_default()
                                        })
                                    };
                                    col(3.0)
                                        .role(Role::Meter)
                                        .aria_label(move || Some(value().name))
                                        .aria_value_range(move || {
                                            let score = value();
                                            let status = match score.passed() {
                                                Some(true) => " · Passed",
                                                Some(false) => " · Failed",
                                                None => "",
                                            };
                                            ValueRange::default()
                                                .min(0.0)
                                                .max(1.0)
                                                .now(score.value.is_finite().then(|| score.value.clamp(0.0, 1.0)))
                                                .text(Some(format!("{:.0}%{status}", score.value * 100.0)))
                                        })
                                        .child(text_bound(move || {
                                            let score = value();
                                            let status = match score.passed() {
                                                Some(true) => " · Passed",
                                                Some(false) => " · Failed",
                                                None => "",
                                            };
                                            format!("{} · {:.0}%{status}", score.name, score.value * 100.0)
                                        }))
                                },
                            )),
                            _ => {
                                let json = move || {
                                    span.with(|span| {
                                        span.as_ref()
                                            .and_then(|span| match tab {
                                                SpanDetailTab::Input => span.input.clone(),
                                                SpanDetailTab::Output => span.output.clone(),
                                                SpanDetailTab::Metadata => span.metadata.clone(),
                                                _ => None,
                                            })
                                            .unwrap_or_default()
                                    })
                                };
                                area.child(
                                    show(
                                        move || view.get() == Some(SpanDetailView::Json),
                                        move || json_viewer(JsonViewerProps::default().data(json)),
                                    )
                                    .or_else(move || {
                                        let full = gui::Signal::new(false);
                                        let pretty = Computed::new(move || readable(&json()));
                                        col(4.0)
                                            .child(
                                                text_bound(move || {
                                                    pretty.with(|value| {
                                                        if full.get() {
                                                            value.clone()
                                                        } else {
                                                            value.lines().take(5).collect::<Vec<_>>().join("\n")
                                                        }
                                                    })
                                                })
                                                .named("span-detail-readable"),
                                            )
                                            .child(show(
                                                move || pretty.with(|value| value.lines().count() > 5),
                                                move || {
                                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                                        .child(text_bound(move || {
                                                            if full.get() {
                                                                "Show less".to_owned()
                                                            } else {
                                                                "Show all".to_owned()
                                                            }
                                                        }))
                                                        .into_div()
                                                        .on_click(move |_| full.update(|full| *full = !*full))
                                                },
                                            ))
                                    }),
                                )
                            }
                        };
                        output.push(parts.content(tab).child(area).finish());
                    }
                    output
                },
            );
            panel(c, "span-detail")
                .padding(14.0)
                .gap(10.0)
                .border(move || {
                    if data.with(|p| p.variant == SpanDetailVariant::Plain) {
                        0.0
                    } else {
                        1.0
                    }
                })
                .background(move || data.with(|p| (p.variant == SpanDetailVariant::Card).then(|| c.get().card)))
                .child(
                    row(6.0)
                        .child(
                            text_bound(move || {
                                span.with(|span| span.as_ref().map(|span| span.name.clone()))
                                    .unwrap_or_else(|| data.with(|p| p.title.clone()))
                            })
                            .flex_grow(1.0)
                            .font_weight(600),
                        )
                        .child(show(
                            move || read(&close_visible).on_close.is_some(),
                            move || {
                                let close = close.clone();
                                button(ButtonVariant::Ghost, ButtonSize::Sm)
                                    .child(text("Close"))
                                    .into_div()
                                    .on_click(move |_| {
                                        if let Some(action) = gui::untrack(|| read(&close).on_close) {
                                            action.call(());
                                        }
                                    })
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| p.loading),
                    || shadcn::skeleton().height(104.0),
                ))
                .child(show(
                    move || !data.with(|p| p.loading) && span.with(Option::is_none),
                    move || text_bound(move || data.with(|p| p.empty.clone())),
                ))
                .child(show(
                    move || span.with(|span| span.as_ref().is_some_and(|span| span.error.is_some())),
                    move || {
                        dynamic_view(
                            move || {
                                span.with(|span| {
                                    span.as_ref()
                                        .and_then(|span| span.error.as_ref())
                                        .map(|error| (error.message.clone(), error.stack.clone()))
                                        .unwrap_or_default()
                                })
                            },
                            |(message, stack)| {
                                stack_trace(
                                    StackTraceProps::new(stack.clone().unwrap_or_default())
                                        .message(Some(message.clone()))
                                        .variant(StackTraceVariant::Compact),
                                )
                            },
                        )
                    },
                ))
                .child(show(
                    move || !data.with(|p| p.loading) && span.with(Option::is_some),
                    move || {
                        col(8.0)
                            .child(segmented(
                                c,
                                "span-detail-view",
                                "Structured data view",
                                vec![("Readable", SpanDetailView::Pretty), ("JSON", SpanDetailView::Json)],
                                move || view.get().unwrap_or_default(),
                                move |which| view.set(which),
                            ))
                            .child(show(
                                move || {
                                    request.with(|request| request.as_ref().is_some_and(|request| !request.is_empty()))
                                },
                                move || {
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .child(text_bound(move || {
                                            if copy.copied() {
                                                "Copied".to_owned()
                                            } else {
                                                "Copy as cURL".to_owned()
                                            }
                                        }))
                                        .into_div()
                                        .named("span-detail-curl")
                                        .on_click(move |_| copy.copy(request.get_untracked().unwrap_or_default()))
                                },
                            ))
                    },
                ))
                .child(
                    div()
                        .display(move || {
                            if !data.with(|p| p.loading) && span.with(Option::is_some) {
                                Display::Flex
                            } else {
                                Display::None
                            }
                        })
                        .child(content),
                )
        })
        .into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_curl_replaces_credentials_and_rejects_an_invalid_method() {
        let mut request = super::super::parts::SpanRequest {
            method: "POST".to_owned(),
            url: "https://example.invalid".to_owned(),
            headers: vec![("Authorization".to_owned(), "Bearer private-token".to_owned())],
            body: None,
        };
        let command = curl(&request);
        assert!(command.contains("$API_KEY"));
        assert!(!command.contains("private-token"));
        request.method = "GET; invalid".to_owned();
        assert!(curl(&request).is_empty());
    }
}
