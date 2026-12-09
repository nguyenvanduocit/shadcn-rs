//! Interactive, streamed API examples.
use super::section::{after, button, column, frame, live, section};
use gui::component::once::{component, use_model};
use gui::prelude::*;
use gui::{Bind, Callback, Element, Scope, Signal, text, text_bound};
use std::rc::Rc;

/// A language tab and the corresponding request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiSnippetSample {
    /// Stable identifier.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Syntax highlighting language.
    pub language: String,
    /// Source code shown for this sample.
    pub code: String,
}

/// A complete response, with a hint for error cases.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApiSnippetResponse {
    /// Current status.
    pub status: u16,
    /// Response body.
    pub body: String,
    /// Reported request latency in milliseconds.
    pub latency_ms: Option<u64>,
    /// Help content shown with the demo.
    pub hint: String,
}

/// Receive the real reply through a port. Echo the request ID with the response.
pub type ApiSnippetRequest = Rc<dyn Fn(ApiSnippetSample, u64, gui::Port<(u64, ApiSnippetResponse)>)>;

/// Snippet data, sample selection and response pacing.
#[derive(Clone)]
#[non_exhaustive]
pub struct ApiSnippetProps {
    /// Heading shown above the demo.
    pub title: String,
    /// Supporting description.
    pub description: String,
    /// Code examples available in the language tabs.
    pub samples: Vec<ApiSnippetSample>,
    /// Syntax highlighting language.
    pub language: Option<Bind<String>>,
    /// Recorded response used when no request callback is supplied.
    pub response: ApiSnippetResponse,
    /// Host handler that delivers a response through the reply port.
    pub request: Option<ApiSnippetRequest>,
    /// Delay in milliseconds.
    pub delay: u64,
    /// Number of characters revealed per chunk.
    pub chunk_size: usize,
    /// Delay between response chunks in milliseconds.
    pub chunk_ms: u64,
    /// API endpoint displayed above the response.
    pub endpoint: String,
    /// Text shown before the first request.
    pub empty_text: String,
    /// Stage height in logical pixels.
    pub height: f32,
    /// Called when a demonstration request starts.
    pub on_run: Option<Callback<ApiSnippetSample>>,
}
impl Default for ApiSnippetProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            samples: Vec::new(),
            language: None,
            response: ApiSnippetResponse::default(),
            request: None,
            delay: 650,
            chunk_size: 14,
            chunk_ms: 28,
            endpoint: String::new(),
            empty_text: "Run the request to see its response.".to_owned(),
            height: 340.0,
            on_run: None,
        }
    }
}
impl ApiSnippetProps {
    setters!(title: String, description: String, samples: Vec<ApiSnippetSample>, response: ApiSnippetResponse,
        request: Option<ApiSnippetRequest>, delay: u64, chunk_size: usize, chunk_ms: u64,
        endpoint: String, empty_text: String, height: f32);
    /// Set the language binding.
    pub fn language(mut self, value: impl Into<Bind<String>>) -> Self {
        self.language = Some(value.into());
        self
    }
    /// Set the run callback.
    pub fn on_run(mut self, action: impl Fn(ApiSnippetSample) + 'static) -> Self {
        self.on_run = Some(Callback::new(action));
        self
    }
}

#[derive(Clone, Copy)]
struct Run {
    scope: Scope,
    id: Signal<u64>,
    busy: Signal<bool>,
    waiting: Signal<Option<u64>>,
    started: Signal<u64>,
    replied: Signal<bool>,
    body: Signal<String>,
    result: Signal<Option<ApiSnippetResponse>>,
    timer: Signal<Option<gui::clock::TimerId>>,
    waiting_timer: Signal<Option<gui::clock::TimerId>>,
    chunk_size: usize,
    chunk_ms: u64,
}
impl Run {
    fn current(self, id: u64) -> bool {
        self.scope.is_alive() && self.busy.get_untracked() && self.id.get_untracked() == id
    }

    fn stop(self) {
        for timer in [self.timer, self.waiting_timer] {
            if let Some(id) = timer.get_untracked() {
                gui::clock::cancel(id);
            }
            timer.set(None);
        }
        self.busy.set(false);
        self.waiting.set(None);
    }

    fn reply(self, id: u64, mut reply: ApiSnippetResponse) {
        if !self.current(id) || self.replied.get_untracked() {
            return;
        }
        self.replied.set(true);
        if let Some(timer) = self.waiting_timer.get_untracked() {
            gui::clock::cancel(timer);
        }
        self.waiting_timer.set(None);
        let elapsed = gui::clock::current_nanos().saturating_sub(self.started.get_untracked()) / 1_000_000;
        reply.latency_ms = Some(reply.latency_ms.unwrap_or(elapsed));
        let wait = self.waiting.get_untracked().map_or(0, |shown_at| {
            let visible_ms = gui::clock::current_nanos().saturating_sub(shown_at) / 1_000_000;
            400_u64.saturating_sub(visible_ms)
        });
        if wait == 0 {
            self.append(id, Rc::new(reply), 0);
        } else {
            let reply = Rc::new(reply);
            self.timer
                .set(Some(after(self.scope, wait, move || self.append(id, reply.clone(), 0))));
        }
    }

    fn append(self, id: u64, reply: Rc<ApiSnippetResponse>, from: usize) {
        if !self.current(id) {
            return;
        }
        self.waiting.set(None);
        let Some(rest) = reply.body.get(from..) else {
            self.stop();
            return;
        };
        let to = rest
            .char_indices()
            .nth(self.chunk_size)
            .map_or(reply.body.len(), |(offset, _)| from.saturating_add(offset));
        if let Some(chunk) = reply.body.get(from..to) {
            self.body.update(|body| body.push_str(chunk));
        }
        if to >= reply.body.len() {
            self.result.set(Some((*reply).clone()));
            self.stop();
        } else {
            self.timer.set(Some(after(self.scope, self.chunk_ms, move || {
                self.append(id, reply.clone(), to)
            })));
        }
    }
}

/// Mount an API example.
#[must_use]
pub fn api_snippet(props: ApiSnippetProps) -> Element {
    component(move || {
        let p = props;
        let default = p.samples.first().map_or_else(String::new, |sample| sample.id.clone());
        let language = use_model(p.language.unwrap_or_else(|| Bind::default_value(default)));
        let run = Run {
            scope: Scope::new(),
            id: Signal::new(0),
            busy: Signal::new(false),
            waiting: Signal::new(None),
            started: Signal::new(0),
            replied: Signal::new(false),
            body: Signal::new(String::new()),
            result: Signal::new(None),
            timer: Signal::new(None),
            waiting_timer: Signal::new(None),
            chunk_size: p.chunk_size.max(1),
            chunk_ms: p.chunk_ms,
        };
        let answer = gui::port(move |(id, reply)| run.reply(id, reply));
        let samples = Rc::new(p.samples);
        let action_samples = samples.clone();
        let delay = p.delay;
        let response = p.response;
        let guard = crate::evals::scores_parts::OnePress::new(|| ());
        let toggle = move || {
            guard.run(|| {
                if run.busy.get_untracked() {
                    run.stop();
                    return;
                }
                let selected = language.get_untracked();
                let Some(sample) = action_samples
                    .iter()
                    .find(|sample| Some(&sample.id) == selected.as_ref())
                    .cloned()
                else {
                    return;
                };
                let id = run.id.get_untracked().wrapping_add(1);
                run.id.set(id);
                run.replied.set(false);
                run.body.set(String::new());
                run.result.set(None);
                run.started.set(gui::clock::current_nanos());
                run.busy.set(true);
                run.waiting_timer.set(Some(after(run.scope, 300, move || {
                    if run.current(id) {
                        run.waiting.set(Some(gui::clock::current_nanos()));
                    }
                })));
                if let Some(on_run) = &p.on_run {
                    on_run.call(sample.clone());
                }
                if !run.current(id) {
                    return;
                }
                if let Some(request) = &p.request {
                    request(sample, id, answer);
                } else {
                    let response = response.clone();
                    run.timer
                        .set(Some(after(run.scope, delay, move || run.reply(id, response.clone()))));
                }
            })
        };
        let h = p.height;
        let tabs = shadcn::tabs(
            Bind::value(move || language.get().unwrap_or_default()).on_change(move |id| language.set(id)),
            move |tabs| {
                let mut parts = vec![tabs.list(|list| {
                    samples
                        .iter()
                        .map(|sample| list.trigger(sample.id.clone(), sample.label.clone()))
                        .collect()
                })];
                parts.extend(samples.iter().map(|sample| {
                    tabs.content(sample.id.clone())
                        .child(
                            column(0.0)
                                .height(h)
                                .overflow_y(Overflow::Scroll)
                                .child(crate::content::code_block(
                                    crate::content::CodeBlockProps::default()
                                        .code(sample.code.clone())
                                        .language(sample.language.clone())
                                        .collapse_after(None),
                                )),
                        )
                        .finish()
                }));
                parts
            },
        );
        let blank = p.empty_text;
        let c = crate::use_chatcn();
        let response = frame()
            .min_height(h)
            .aria_busy(move || run.busy.get())
            .child(text(p.endpoint))
            .child(button(
                "api-snippet-run",
                move || if run.busy.get() { "Stop" } else { "Run" }.to_owned(),
                toggle.clone(),
            ))
            .child(
                column(0.0)
                    .named("api-snippet-body")
                    .height(h)
                    .overflow_y(Overflow::Scroll)
                    .child(
                        text_bound(move || {
                            if run.waiting.get().is_some() {
                                "Waiting for response…".to_owned()
                            } else if run.busy.get()
                                || run.result.with(Option::is_some)
                                || run.body.with(|body| !body.is_empty())
                            {
                                run.body.get()
                            } else {
                                blank.clone()
                            }
                        })
                        .font_family(move || c.mono()),
                    ),
            )
            .child(live(move || {
                run.result.with(|result| {
                    result.as_ref().map_or_else(String::new, |reply| {
                        let state = if (200..300).contains(&reply.status) {
                            "✓ OK"
                        } else {
                            "⚠ Error"
                        };
                        format!(
                            "Response {} {state}, {} milliseconds, {} bytes",
                            reply.status,
                            reply.latency_ms.unwrap_or(0),
                            reply.body.len()
                        )
                    })
                })
            }))
            .child(text_bound(move || {
                run.result.with(|result| {
                    result
                        .as_ref()
                        .filter(|reply| !(200..300).contains(&reply.status))
                        .map_or_else(String::new, |reply| reply.hint.clone())
                })
            }));
        let width = Signal::new(0.0);
        let stage = frame()
            .named("api-snippet")
            .on_measured(move |gui::Placed { bounds, .. }| width.set(bounds.width))
            .flex_direction(move || {
                if width.get() >= 840.0 {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                }
            })
            .on_key_down(move |event| {
                if event.is(gui::NamedKey::Enter) && event.modifiers.primary() {
                    toggle();
                    true
                } else {
                    false
                }
            })
            .child(column(0.0).flex_grow(1.4).min_width(0.0).child(tabs))
            .child(response.flex_grow(1.0).min_width(0.0));
        section(&p.title, &p.description, None, stage, false, false, false)
    })
    .into_element()
}
