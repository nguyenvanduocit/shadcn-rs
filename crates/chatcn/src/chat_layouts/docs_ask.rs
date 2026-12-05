//! Docs ask: a panel beside a docs page that answers from this page, or from all the docs. A scope switch (a radio
//! group) picks which; `[n]` in an answer is a numbered citation chip on the text's baseline that points at the
//! answer's n-th source, and the sources are listed under it. A source whose url starts with `#` is a heading on
//! this page: following it moves focus to that heading (a [`docs_heading`]) and marks it for
//! [`DOCS_ASK_MARK`]. A passage the reader quotes shows above the input and is sent with the question. When the docs
//! do not cover a question (a `data-docs-not-found` part) the answer says so in words with an icon, cites nothing,
//! and offers to search all the docs.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use gui::clock::TimerId;
use gui::component::once::{self, UseModel};
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Element, FocusHandle, Icon, Model, NamedKey, Role, Scope, Signal, TextField, Toggled,
    div, icon, span, text, text_bound,
};

use super::core::{
    Chat, ComposerParts, Sender, ThreadParts, call, chat_setters, composer, quiet_button, starters, thread,
};
use super::glyphs;
use crate::agents::{CitationProps, CitationSource, citation};
use crate::composer::PromptInputVariant;
use crate::contract::{ChatcnMessage, ChatcnPart, Role as From};
use crate::theme::use_chatcn;

/// How long a heading a citation led to stays marked.
pub const DOCS_ASK_MARK: Duration = Duration::from_millis(1600);

/// Where answers come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DocsScope {
    /// The page being read.
    #[default]
    Page,
    /// All the docs.
    All,
}

/// A passage the reader quotes.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct DocsQuote {
    /// The passage.
    pub text: String,
    /// The heading it sits under: its id.
    pub section_id: Option<String>,
    /// The heading it sits under: its words.
    pub section_title: Option<String>,
}

impl DocsQuote {
    /// A quote of `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// The heading it sits under.
    pub fn section(mut self, id: impl Into<String>, title: impl Into<String>) -> Self {
        self.section_id = Some(id.into());
        self.section_title = Some(title.into());
        self
    }
}

/// What a send carries besides the text.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DocsAskSend {
    /// Where the answer should come from.
    pub scope: DocsScope,
    /// The quoted passage, when there is one.
    pub quote: Option<DocsQuote>,
}

/// Every string docs ask says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DocsAskLabels {
    /// The panel's title and the thread's name.
    pub title: String,
    /// The scope switch's name.
    pub scope: String,
    /// This page.
    pub page: String,
    /// All docs.
    pub all: String,
    /// The input's placeholder: `{page}` is replaced.
    pub placeholder: String,
    /// The starters' heading.
    pub suggestions: String,
    /// The follow ups' heading.
    pub follow_ups: String,
    /// A citation's name: `{n}` is replaced.
    pub source: String,
    /// Not covered, while the scope is this page.
    pub not_on_page: String,
    /// Not covered, while the scope is all docs.
    pub not_in_docs: String,
    /// Search all docs.
    pub search_all: String,
    /// Remove the quote.
    pub remove_quote: String,
    /// Try again.
    pub try_again: String,
}

impl Default for DocsAskLabels {
    fn default() -> Self {
        Self {
            title: "Ask the docs".to_owned(),
            scope: "Answer from".to_owned(),
            page: "This page".to_owned(),
            all: "All docs".to_owned(),
            placeholder: "Ask about {page}\u{2026}".to_owned(),
            suggestions: "Try asking".to_owned(),
            follow_ups: "Ask next".to_owned(),
            source: "Source {n}".to_owned(),
            not_on_page: "This page does not cover that.".to_owned(),
            not_in_docs: "The docs do not cover that.".to_owned(),
            search_all: "Search all docs".to_owned(),
            remove_quote: "Remove quote".to_owned(),
            try_again: "Try again".to_owned(),
        }
    }
}

/// One run of an answer's text: words, or a citation of the n-th source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cited {
    /// Words.
    Text(String),
    /// `[n]`: the n-th source, from 1.
    Source(usize),
}

/// `text` split into words and `[n]` citations (n from 1; `[0]`, `[x]` and an unclosed `[` stay words).
#[must_use]
pub fn cited_runs(text: &str) -> Vec<Cited> {
    let mut out = Vec::new();
    let mut words = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let (before, from) = rest.split_at(open);
        words.push_str(before);
        let tail = from.get(1..).unwrap_or_default();
        let n = tail
            .find(']')
            .and_then(|close| tail.get(..close))
            .filter(|d| !d.is_empty() && d.len() <= 3 && d.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|d| d.parse::<usize>().ok().map(|n| (n, d.len())))
            .filter(|(n, _)| *n > 0);
        match n {
            Some((n, len)) => {
                if !words.is_empty() {
                    out.push(Cited::Text(std::mem::take(&mut words)));
                }
                out.push(Cited::Source(n));
                rest = tail.get(len.saturating_add(1)..).unwrap_or_default();
            }
            None => {
                words.push('[');
                rest = tail;
            }
        }
    }
    words.push_str(rest);
    if !words.is_empty() {
        out.push(Cited::Text(words));
    }
    out
}

/// The headings of a docs page that citations lead to. Make one, give it to [`docs_ask`] and wrap each heading in
/// [`docs_heading`].
#[derive(Clone, Copy)]
pub struct DocsHeadings {
    focus: Signal<BTreeMap<String, FocusHandle>>,
    marked: Signal<Option<String>>,
}

impl DocsHeadings {
    /// No headings yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            focus: Signal::new(BTreeMap::new()),
            marked: Signal::new(None),
        }
    }

    /// The heading marked now (tracked).
    #[must_use]
    pub fn marked(self) -> Option<String> {
        self.marked.get()
    }
}

impl Default for DocsHeadings {
    fn default() -> Self {
        Self::new()
    }
}

/// A heading with id `id` that citations of `#id` lead to: focusable, and marked for a moment when one does.
pub fn docs_heading(headings: DocsHeadings, id: impl Into<String>, child: impl IntoElement) -> Element {
    let id = id.into();
    let child = child.into_element();
    once::component(move || {
        let c = use_chatcn();
        let focus = FocusHandle::new();
        let mine = id.clone();
        let add = id.clone();
        gui::component::on_mounted(move || {
            headings.focus.update(|f| {
                f.insert(add, focus);
            });
        });
        gui::component::on_unmounted(move || {
            headings.focus.update(|f| {
                if f.get(&mine) == Some(&focus) {
                    f.remove(&mine);
                }
            });
        });
        let me = id.clone();
        let on = move || headings.marked.get().as_deref() == Some(me.as_str());
        div()
            .named("docs-heading")
            .track_focus(focus)
            .focusable()
            .radius(move || c.get().radius.sm)
            .background(move || on().then(|| c.get().status.amber.bg))
            .transition(Properties::COLORS)
            .duration_ms(if crate::motion::reduced() { 0.0 } else { 300.0 })
            .child(child)
    })
    .into_element()
}

/// A docs ask being built.
#[must_use]
pub struct DocsAsk {
    chat: Chat,
    on_send: Option<Callback<(String, DocsAskSend)>>,
    page: Value<String>,
    scope: Bind<DocsScope>,
    quote: Bind<Option<DocsQuote>>,
    follow_ups: Value<Vec<String>>,
    on_navigate: Option<Callback<String>>,
    headings: Option<DocsHeadings>,
    not_found_actions: Option<Rc<dyn Fn() -> Element>>,
    labels: DocsAskLabels,
}

/// A docs ask panel.
pub fn docs_ask() -> DocsAsk {
    DocsAsk {
        chat: Chat::default(),
        on_send: None,
        page: Value::Fixed(String::new()),
        scope: Bind::default().with_default(DocsScope::Page),
        quote: Bind::default().with_default(None),
        follow_ups: Value::Fixed(Vec::new()),
        on_navigate: None,
        headings: None,
        not_found_actions: None,
        labels: DocsAskLabels::default(),
    }
}

impl DocsAsk {
    chat_setters!();

    /// Starter questions while the thread is empty (a value or a closure).
    pub fn suggestions<M>(mut self, items: impl IntoValue<Vec<String>, M>) -> Self {
        self.chat.suggestions = items.into_value();
        self
    }

    /// Questions under the latest answer (a value or a closure).
    pub fn follow_ups<M>(mut self, items: impl IntoValue<Vec<String>, M>) -> Self {
        self.follow_ups = items.into_value();
        self
    }

    /// Hears what is sent, with the scope and the quote.
    pub fn on_send(mut self, f: impl Fn(String, DocsAskSend) + 'static) -> Self {
        self.on_send = Some(Callback::new(move |(t, s)| f(t, s)));
        self
    }

    /// The page being read (a value or a closure).
    pub fn page<M>(mut self, page: impl IntoValue<String, M>) -> Self {
        self.page = page.into_value();
        self
    }

    /// The scope is the caller's, both ways.
    pub fn scope(mut self, scope: impl Into<Model<DocsScope>>) -> Self {
        self.scope = self.scope.with_model(scope);
        self
    }

    /// The scope at first, kept by the panel.
    pub fn default_scope(mut self, scope: DocsScope) -> Self {
        self.scope = self.scope.with_default(scope);
        self
    }

    /// Hears every switch of scope.
    pub fn on_scope_change(mut self, f: impl Fn(DocsScope) + 'static) -> Self {
        self.scope = self.scope.on_change(Callback::new(f));
        self
    }

    /// The quote is the caller's, both ways.
    pub fn quote(mut self, quote: impl Into<Model<Option<DocsQuote>>>) -> Self {
        self.quote = self.quote.with_model(quote);
        self
    }

    /// The quote at first, kept by the panel.
    pub fn default_quote(mut self, quote: Option<DocsQuote>) -> Self {
        self.quote = self.quote.with_default(quote);
        self
    }

    /// Hears the quote change (removed, or sent).
    pub fn on_quote_change(mut self, f: impl Fn(Option<DocsQuote>) + 'static) -> Self {
        self.quote = self.quote.on_change(Callback::new(f));
        self
    }

    /// Hears a followed source instead of the default (a `#` heading focused and marked).
    pub fn on_navigate(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_navigate = Some(Callback::new(f));
        self
    }

    /// The page's headings, for citations of `#id`.
    pub fn headings(mut self, headings: DocsHeadings) -> Self {
        self.headings = Some(headings);
        self
    }

    /// More ways out when the docs do not cover a question (a forum, support).
    pub fn not_found_actions<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.not_found_actions = Some(Rc::new(move || f().into_element()));
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: DocsAskLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The url of the n-th (from 1) source of `m`.
fn source_of(m: &ChatcnMessage, n: usize) -> Option<(String, Option<String>)> {
    m.parts
        .iter()
        .filter_map(|p| match p {
            ChatcnPart::SourceUrl { url, title, .. } => Some((url.clone(), title.clone())),
            _ => None,
        })
        .nth(n.checked_sub(1)?)
}

/// An answer's text with its citations as chips: plain while it streams, chips once it is done.
fn cited_text(
    m: Computed<ChatcnMessage>,
    words: Computed<String>,
    streaming: Computed<bool>,
    go: Rc<dyn Fn(String)>,
    labels: Rc<DocsAskLabels>,
) -> Element {
    dynamic_view(
        move || (!streaming.get()).then(|| words.get()),
        move |done| {
            let Some(done) = done else {
                return text_bound(move || {
                    cited_runs(&words.get())
                        .into_iter()
                        .filter_map(|r| match r {
                            Cited::Text(t) => Some(t),
                            Cited::Source(_) => None,
                        })
                        .collect::<String>()
                })
                .text_size(14.0)
                .into_element();
            };
            let mut t = text("").named("docs-ask-answer").text_size(14.0);
            for run in cited_runs(done) {
                match run {
                    Cited::Text(w) => t = t.span(span(w)),
                    Cited::Source(n) => {
                        let Some((url, title)) = gui::untrack(|| m.with(|x| source_of(x, n))) else {
                            t = t.span(span(format!("[{n}]")));
                            continue;
                        };
                        let go = go.clone();
                        let source = CitationSource::new(url)
                            .title(title.or_else(|| Some(labels.source.replace("{n}", &n.to_string()))));
                        t = t.child(citation(CitationProps::new(n, source).on_open(move |u| go(u))));
                    }
                }
            }
            t.into_element()
        },
    )
    .into_element()
}

impl IntoElement for DocsAsk {
    fn into_element(self) -> Element {
        let Self {
            chat,
            on_send,
            page,
            scope,
            quote,
            follow_ups,
            on_navigate,
            headings,
            not_found_actions,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let scope: UseModel<DocsScope> = once::use_model(scope);
            let quote: UseModel<Option<DocsQuote>> = once::use_model(quote);
            let scope_now = move || scope.get().unwrap_or_default();
            let labels = Rc::new(labels);
            let field = TextField::new("");

            // Following a source: the caller's, or a `#` heading focused and marked for a moment.
            let mark_scope = Scope::new();
            let timer: Signal<Option<TimerId>> = Signal::new(None);
            let go: Rc<dyn Fn(String)> = Rc::new(move |href: String| {
                if let Some(f) = &on_navigate {
                    let _ = f.call(href);
                    return;
                }
                let (Some(h), Some(id)) = (headings, href.strip_prefix('#')) else {
                    return;
                };
                let Some(focus) = h.focus.with_untracked(|f| f.get(id).copied()) else {
                    return;
                };
                focus.focus();
                if let Some(t) = timer.get_untracked() {
                    gui::clock::cancel(t);
                }
                h.marked.set(Some(id.to_owned()));
                let t = mark_scope.run(|| gui::clock::after(DOCS_ASK_MARK, move || h.marked.set(None)));
                timer.set(Some(t));
            });

            let send = on_send.clone();
            let sender = Sender::new(&chat, move |t| {
                let q = gui::untrack(|| quote.get()).flatten();
                let carried = DocsAskSend {
                    scope: gui::untrack(scope_now),
                    quote: q.clone(),
                };
                call(send.as_ref(), (t, carried));
                if q.is_some() {
                    quote.set(None);
                }
            });

            // A scope radio: Left and Right switch between them.
            let radio = |v: DocsScope, words: String, name: &'static str| {
                let i = Interaction::new();
                let on = move || scope_now() == v;
                div()
                    .named(name)
                    .interaction(i)
                    .role(Role::RadioButton)
                    .aria_label(Some(words.clone()))
                    .focusable()
                    .tab_stop(on)
                    .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
                    .padding_x(10.0)
                    .height(24.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .radius(move || c.get().radius.sm)
                    .text_size(12.0)
                    .font_weight(500)
                    .cursor(Cursor::Pointer)
                    .background(move || on().then(|| c.get().bg))
                    .shadow(move || {
                        if on() {
                            c.shadcn().shadow(shadcn::theme::ShadowStep::Xs)
                        } else {
                            gui::Shadows::new()
                        }
                    })
                    .text_color(move || if on() { c.get().fg } else { c.get().fg_muted })
                    .transition(Properties::COLORS)
                    .duration_ms(if crate::motion::reduced() { 0.0 } else { 150.0 })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| scope.set(v))
                    .on_key_down(move |e| {
                        let to = if e.is(NamedKey::ArrowLeft) || e.is(NamedKey::ArrowUp) {
                            DocsScope::Page
                        } else if e.is(NamedKey::ArrowRight) || e.is(NamedKey::ArrowDown) {
                            DocsScope::All
                        } else {
                            return false;
                        };
                        scope.set(to);
                        true
                    })
                    .child(text(words))
            };
            let switch = div()
                .named("docs-ask-scope")
                .role(Role::RadioGroup)
                .aria_label(Some(labels.scope.clone()))
                .display(Display::Flex)
                .gap(2.0)
                .padding(2.0)
                .radius(move || c.get().radius.md)
                .background(move || c.get().fill)
                .child(radio(DocsScope::Page, labels.page.clone(), "docs-ask-page"))
                .child(radio(DocsScope::All, labels.all.clone(), "docs-ask-all"));
            let header = div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .padding_x(12.0)
                .height(48.0)
                .flex_shrink(0.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(icon(Icon::BookOpen).aria_hidden(true).size(16.0))
                .child(
                    text(labels.title.clone())
                        .flex_grow(1.0)
                        .text_size(14.0)
                        .font_weight(600),
                )
                .child(switch);

            // Not covered: in words with an icon, and a way to widen the search.
            let not_found = {
                let labels = labels.clone();
                let sender = sender.clone();
                let messages = chat.messages.clone();
                move |_: Computed<crate::Json>| {
                    let labels = labels.clone();
                    let sender = sender.clone();
                    let messages = messages.clone();
                    let extra = not_found_actions.clone();
                    let words = labels.clone();
                    div()
                        .named("docs-ask-not-found")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::Start)
                        .gap(8.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .text_size(14.0)
                                .child(
                                    icon(glyphs::search_x())
                                        .aria_hidden(true)
                                        .size(16.0)
                                        .text_color(move || c.get().fg_muted),
                                )
                                .child(text_bound(move || {
                                    if scope_now() == DocsScope::Page {
                                        words.not_on_page.clone()
                                    } else {
                                        words.not_in_docs.clone()
                                    }
                                })),
                        )
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(8.0)
                                .child(show(
                                    move || scope_now() == DocsScope::Page,
                                    move || {
                                        let sender = sender.clone();
                                        let messages = messages.clone();
                                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Xs)
                                            .named("docs-ask-search-all")
                                            .child(icon(Icon::Search).size(12.0))
                                            .child(labels.search_all.clone())
                                            .on_click(move |_| {
                                                scope.set(DocsScope::All);
                                                let last = gui::untrack(|| crate::read(&messages))
                                                    .iter()
                                                    .rev()
                                                    .find(|m| m.role == From::User)
                                                    .map(ChatcnMessage::text);
                                                if let Some(q) = last {
                                                    let _ = sender.send(q);
                                                }
                                            })
                                    },
                                ))
                                .children(extra.as_ref().map(|f| f())),
                        )
                        .into_element()
                }
            };
            let parts = {
                let labels = labels.clone();
                let go = go.clone();
                move |m: Computed<ChatcnMessage>, p: crate::conversation::MessagePartsProps| {
                    let labels = labels.clone();
                    let go = go.clone();
                    let open = go.clone();
                    p.render_text(move |words, streaming| cited_text(m, words, streaming, go.clone(), labels.clone()))
                        .data("docs-not-found", not_found.clone())
                        .on_open_url(move |u| open(u))
                }
            };

            let busy = chat.busy();
            let empty = chat.empty();
            let more = {
                let f = follow_ups.clone();
                move || !busy() && !empty() && !crate::read(&f).is_empty()
            };
            let pick = sender.clone();
            let next = sender.clone();
            let (sugg, heading) = (chat.suggestions.clone(), labels.suggestions.clone());
            let placeholder = {
                let labels = labels.clone();
                move || labels.placeholder.replace("{page}", &crate::read(&page))
            };
            let quote_row = {
                let labels = labels.clone();
                move || {
                    let words = move || quote.get().flatten().map(|q| q.text).unwrap_or_default();
                    let under = move || quote.get().flatten().and_then(|q| q.section_title).unwrap_or_default();
                    div()
                        .named("docs-ask-quote")
                        .display(Display::Flex)
                        .gap(8.0)
                        .padding_left(10.0)
                        .border_left(2.0)
                        .border_color(move || c.get().border_strong)
                        .child(
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .child(text_bound(under).text_size(11.0).text_color(move || c.get().fg_subtle))
                                .child(
                                    text_bound(words)
                                        .text_size(12.0)
                                        .line_clamp(2)
                                        .text_color(move || c.get().fg_muted),
                                ),
                        )
                        .child(quiet_button(
                            c,
                            "docs-ask-quote-remove",
                            labels.remove_quote.clone(),
                            Icon::X,
                            move || {
                                quote.set(None);
                            },
                        ))
                }
            };
            div()
                .named("docs-ask")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .height(pct(100.0))
                .background(move || Some(c.get().bg))
                .text_color(move || c.get().fg)
                .child(header)
                .child(thread(
                    c,
                    &chat,
                    ThreadParts::new(
                        ["docs-ask-thread", "docs-ask-error", "docs-ask-retry"],
                        labels.title.clone(),
                        labels.try_again.clone(),
                    )
                    .measure(720.0, 16.0)
                    .empty(move || starters(sugg.clone(), heading.clone(), &pick))
                    .parts(parts),
                ))
                .child(show(more, {
                    let f = follow_ups.clone();
                    let h = labels.follow_ups.clone();
                    move || {
                        div()
                            .named("docs-ask-follow-ups")
                            .padding_x(12.0)
                            .child(starters(f.clone(), h.clone(), &next))
                    }
                }))
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .padding(12.0)
                        .flex_shrink(0.0)
                        .child(show(move || quote.get().flatten().is_some(), quote_row))
                        .child(composer(
                            &chat,
                            ComposerParts {
                                label: labels.title.clone(),
                                placeholder: Value::Bound(Rc::new(placeholder)),
                                variant: PromptInputVariant::Default,
                                field,
                            },
                            &sender,
                        )),
                )
        })
        .into_element()
    }
}
