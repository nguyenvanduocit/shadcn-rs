//! Request inspector: one HTTP call an agent made. The method and the URL (origin quiet, path strong, query
//! muted), the status line, a timing waterfall where each phase starts where the last ended (setup in grays, the
//! wait and the download in colour), and tabs for the response, the headers and the request. JSON bodies are a
//! tree ([`json_viewer`](crate::content::json_viewer)), other text is shown as it came, anything else is named
//! by its size and type. Credentials stay masked until revealed, and Copy as cURL puts shell variables in their
//! place.
//!
//! In flight, with `started_at`, the running phase grows ten times a second on `gui::clock`. The status line is a
//! polite live region that speaks once per outcome; the waterfall is a list whose phases say their name and
//! duration; the tabs are one Tab stop with Left and Right between them. Pointing at a phase dims the others over
//! 150 ms; Copy swaps to a check over 150 ms.

use std::collections::BTreeSet;
use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::once::{self, UseModel};
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, KeyEvent, Model, NamedKey, Role, Signal, div, icon,
    span, text, text_bound, text_spans,
};

use crate::Json;
use crate::code::parts::{announcer, card, format_bytes, outline, pressed, share};
use crate::content::{JsonViewerProps, json_viewer};
use crate::hooks::use_copy;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The request as sent.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct HttpRequest {
    /// `GET`, `POST`, ...
    pub method: String,
    /// The full URL.
    pub url: String,
    /// Headers in the order sent.
    pub headers: Vec<(String, String)>,
    /// The body, when there is one.
    pub body: Option<String>,
}

impl HttpRequest {
    setters!(method: String, url: String, headers: Vec<(String, String)>, body: Option<String>);

    /// `method` to `url`.
    #[must_use]
    pub fn new(method: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            method: method.into(),
            url: url.into(),
            ..Self::default()
        }
    }
}

/// The response as received.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct HttpResponse {
    /// The status code.
    pub status: u16,
    /// The reason phrase; the standard one for the code when absent.
    pub status_text: Option<String>,
    /// Headers in the order received.
    pub headers: Vec<(String, String)>,
    /// The body, when there is one.
    pub body: Option<String>,
    /// The body's size in bytes; the body's length when absent.
    pub size: Option<u64>,
}

impl HttpResponse {
    setters!(
        status: u16,
        status_text: Option<String>,
        headers: Vec<(String, String)>,
        body: Option<String>,
        size: Option<u64>,
    );

    /// A response with `status`.
    #[must_use]
    pub fn new(status: u16) -> Self {
        Self {
            status,
            ..Self::default()
        }
    }

    /// Its media type, from `Content-Type` without parameters.
    #[must_use]
    pub fn content_type(&self) -> Option<String> {
        header(&self.headers, "content-type").map(|v| v.split(';').next().unwrap_or_default().trim().to_owned())
    }

    /// Its reason phrase.
    #[must_use]
    pub fn reason(&self) -> String {
        self.status_text
            .clone()
            .unwrap_or_else(|| reason_phrase(self.status).to_owned())
    }
}

/// How long each phase took, in milliseconds; a phase that did not happen is `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct RequestTiming {
    /// DNS lookup.
    pub dns: Option<u64>,
    /// TCP connect.
    pub connect: Option<u64>,
    /// TLS handshake.
    pub tls: Option<u64>,
    /// Waiting for the first byte.
    pub wait: Option<u64>,
    /// Download.
    pub download: Option<u64>,
}

impl RequestTiming {
    setters!(dns: Option<u64>, connect: Option<u64>, tls: Option<u64>, wait: Option<u64>, download: Option<u64>);

    fn of(self, p: RequestPhase) -> Option<u64> {
        match p {
            RequestPhase::Dns => self.dns,
            RequestPhase::Connect => self.connect,
            RequestPhase::Tls => self.tls,
            RequestPhase::Wait => self.wait,
            RequestPhase::Download => self.download,
        }
    }

    /// The sum of the phases.
    #[must_use]
    pub fn total(self) -> u64 {
        RequestPhase::ALL
            .iter()
            .filter_map(|p| self.of(*p))
            .fold(0, u64::saturating_add)
    }
}

/// A phase of the waterfall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RequestPhase {
    /// DNS lookup.
    Dns,
    /// Connect.
    Connect,
    /// TLS handshake.
    Tls,
    /// Waiting for the first byte.
    Wait,
    /// Download.
    Download,
}

impl RequestPhase {
    /// Every phase, in order.
    pub const ALL: [Self; 5] = [Self::Dns, Self::Connect, Self::Tls, Self::Wait, Self::Download];

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Dns => "DNS lookup",
            Self::Connect => "Connect",
            Self::Tls => "TLS handshake",
            Self::Wait => "Waiting for first byte",
            Self::Download => "Download",
        }
    }
}

/// One bar of the waterfall: its phase, where it starts and how long it took, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaterfallBar {
    /// The phase.
    pub phase: RequestPhase,
    /// Where it starts.
    pub start: u64,
    /// How long it took (so far, for the running phase).
    pub took: u64,
    /// It is still running.
    pub running: bool,
}

/// The waterfall of `timing`: each phase that happened, offset where the last one ended. With `running_ms`, the
/// first phase after the last one given runs, `running_ms` long so far.
#[must_use]
pub fn waterfall(timing: RequestTiming, running_ms: Option<u64>) -> Vec<WaterfallBar> {
    let mut out = Vec::new();
    let mut at = 0_u64;
    for p in RequestPhase::ALL {
        if let Some(took) = timing.of(p) {
            out.push(WaterfallBar {
                phase: p,
                start: at,
                took,
                running: false,
            });
            at = at.saturating_add(took);
        }
    }
    if let Some(ms) = running_ms {
        let last = out.last().map(|b| b.phase);
        let next = RequestPhase::ALL.into_iter().find(|p| last.is_none_or(|l| *p > l));
        if let Some(phase) = next {
            out.push(WaterfallBar {
                phase,
                start: at,
                took: ms,
                running: true,
            });
        }
    }
    out
}

/// Where a request is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RequestStatus {
    /// Sent, nothing back yet.
    Pending,
    /// A response came.
    #[default]
    Done,
    /// No response came.
    Error,
}

/// A tab of the inspector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RequestTab {
    /// The response body.
    #[default]
    Response,
    /// The response and request headers.
    Headers,
    /// The request as sent.
    Request,
}

impl RequestTab {
    const ALL: [Self; 3] = [Self::Response, Self::Headers, Self::Request];

    const fn word(self) -> &'static str {
        match self {
            Self::Response => "Response",
            Self::Headers => "Headers",
            Self::Request => "Request",
        }
    }
}

/// The header names masked by default: credentials and cookies.
pub const SECRET_HEADERS: [&str; 7] = [
    "authorization",
    "proxy-authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "api-key",
    "x-auth-token",
];

/// What a request inspector shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RequestInspectorProps {
    /// The request.
    pub request: HttpRequest,
    /// The response; `None` while pending or when none came.
    pub response: Option<HttpResponse>,
    /// The phases.
    pub timing: RequestTiming,
    /// Pending, done or error; inferred from `response` and `error` when `None`.
    pub status: Option<RequestStatus>,
    /// Why no response came, and how to fix it.
    pub error: Option<String>,
    /// The error's code (`ECONNREFUSED`).
    pub error_code: Option<String>,
    /// When it was sent, on `gui::clock` (`clock::current_time()`): the running phase grows while pending.
    pub started_at: Option<Duration>,
    /// Header names masked until revealed, compared without case. [`SECRET_HEADERS`] by default.
    pub secret_headers: Vec<String>,
    /// The tool or step that made the call.
    pub label: Option<String>,
}

impl Default for RequestInspectorProps {
    fn default() -> Self {
        Self {
            request: HttpRequest::default(),
            response: None,
            timing: RequestTiming::default(),
            status: None,
            error: None,
            error_code: None,
            started_at: None,
            secret_headers: SECRET_HEADERS.iter().map(|s| (*s).to_owned()).collect(),
            label: None,
        }
    }
}

impl RequestInspectorProps {
    setters!(
        request: HttpRequest,
        response: Option<HttpResponse>,
        timing: RequestTiming,
        status: Option<RequestStatus>,
        error: Option<String>,
        error_code: Option<String>,
        started_at: Option<Duration>,
        secret_headers: Vec<String>,
        label: Option<String>,
    );

    /// An inspector of `request`.
    #[must_use]
    pub fn new(request: HttpRequest) -> Self {
        Self {
            request,
            ..Self::default()
        }
    }

    /// The status: as given, else done with a response, error with an error, pending otherwise.
    #[must_use]
    pub fn state(&self) -> RequestStatus {
        self.status.unwrap_or(if self.response.is_some() {
            RequestStatus::Done
        } else if self.error.is_some() || self.error_code.is_some() {
            RequestStatus::Error
        } else {
            RequestStatus::Pending
        })
    }

    /// Whether `name` is masked.
    #[must_use]
    pub fn is_secret(&self, name: &str) -> bool {
        self.secret_headers.iter().any(|s| s.eq_ignore_ascii_case(name))
    }

    fn has_secrets(&self) -> bool {
        let any = |h: &[(String, String)]| h.iter().any(|(n, _)| self.is_secret(n));
        any(&self.request.headers) || self.response.as_ref().is_some_and(|r| any(&r.headers))
    }

    /// The credentials on screen, each keyed by the request (method and URL), the header and its value: a
    /// reveal is for these and no others, so a new request or a rotated credential shows masked.
    fn secrets(&self) -> BTreeSet<Credential> {
        let id = format!("{} {}", self.request.method, self.request.url);
        let of = |h: &[(String, String)]| {
            h.iter()
                .filter(|(n, _)| self.is_secret(n))
                .map(|(n, v)| (id.clone(), n.to_ascii_lowercase(), v.clone()))
                .collect::<Vec<_>>()
        };
        let mut all: BTreeSet<Credential> = of(&self.request.headers).into_iter().collect();
        if let Some(r) = &self.response {
            all.extend(of(&r.headers));
        }
        all
    }

    /// Whether header `name` holding `value` is one of `shown`.
    fn is_shown(&self, shown: &BTreeSet<Credential>, name: &str, value: &str) -> bool {
        let id = format!("{} {}", self.request.method, self.request.url);
        shown.contains(&(id, name.to_ascii_lowercase(), value.to_owned()))
    }

    /// What the live region says once per outcome.
    #[must_use]
    pub fn outcome(&self) -> String {
        match (self.state(), &self.response) {
            (RequestStatus::Pending, _) => format!("{} sent", self.request.method),
            (RequestStatus::Error, _) => match &self.error_code {
                Some(code) => format!("No response, {code}"),
                None => "No response".to_owned(),
            },
            (RequestStatus::Done, Some(r)) => {
                format!("{} {}, took {}", r.status, r.reason(), duration(self.timing.total()))
            }
            (RequestStatus::Done, None) => "Done".to_owned(),
        }
    }
}

/// The first value of header `name` (any case) in `headers`.
fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

/// The standard reason phrase of `code`, or an empty string.
#[must_use]
pub fn reason_phrase(code: u16) -> &'static str {
    match code {
        100 => "Continue",
        101 => "Switching protocols",
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No content",
        206 => "Partial content",
        301 => "Moved permanently",
        302 => "Found",
        304 => "Not modified",
        307 => "Temporary redirect",
        308 => "Permanent redirect",
        400 => "Bad request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not found",
        405 => "Method not allowed",
        409 => "Conflict",
        410 => "Gone",
        413 => "Payload too large",
        415 => "Unsupported media type",
        422 => "Unprocessable content",
        429 => "Too many requests",
        500 => "Internal server error",
        502 => "Bad gateway",
        503 => "Service unavailable",
        504 => "Gateway timeout",
        _ => "",
    }
}

/// A duration as the waterfall says it: `18 ms`, `1.49 s`, `30.4 s`.
#[must_use]
pub fn duration(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms} ms")
    } else if ms < 10_000 {
        let hundredths = ms / 10;
        format!("{}.{:02} s", hundredths / 100, hundredths % 100)
    } else {
        let tenths = ms / 100;
        format!("{}.{} s", tenths / 10, tenths % 10)
    }
}

/// `url` as its origin (`https://host`), its path and its query with the `?`.
#[must_use]
pub fn split_url(url: &str) -> (&str, &str, &str) {
    let after_scheme = url.find("://").map_or(0, |i| i.saturating_add(3));
    let rest = url.get(after_scheme..).unwrap_or_default();
    let path_at = rest
        .find(['/', '?', '#'])
        .map_or(url.len(), |i| after_scheme.saturating_add(i));
    let (origin, tail) = url.split_at(path_at);
    let (path, query) = match tail.find('?') {
        Some(q) => tail.split_at(q),
        None => (tail, ""),
    };
    (origin, path, query)
}

/// `name` as a shell variable: `X-Api-Key` is `X_API_KEY`.
fn shell_var(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// `s` in single quotes for a POSIX shell.
fn quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The request as a cURL command; each header `secret(name)` says is masked becomes a shell variable, in double
/// quotes so the shell fills it in.
#[must_use]
pub fn curl_command(request: &HttpRequest, secret: impl Fn(&str) -> bool) -> String {
    let mut out = format!("curl -X {} {}", request.method, quoted(&request.url));
    for (name, value) in &request.headers {
        if secret(name) {
            out.push_str(&format!(" \\\n  -H \"{name}: ${}\"", shell_var(name)));
        } else {
            out.push_str(&format!(" \\\n  -H {}", quoted(&format!("{name}: {value}"))));
        }
    }
    if let Some(body) = &request.body {
        out.push_str(&format!(" \\\n  --data-raw {}", quoted(body)));
    }
    out
}

/// A request inspector being built: which tab shows is the caller's (`tab`) or its own (`default_tab`).
#[must_use]
pub struct RequestInspector {
    props: Value<RequestInspectorProps>,
    tab: Bind<RequestTab>,
    on_retry: Option<Callback<()>>,
}

/// An inspector of `props` (a value, or a closure that reads the call as it runs).
pub fn request_inspector<M>(props: impl IntoValue<RequestInspectorProps, M>) -> RequestInspector {
    RequestInspector {
        props: props.into_value(),
        tab: Bind::default_value(RequestTab::Response),
        on_retry: None,
    }
}

impl RequestInspector {
    /// The tab is the caller's, both ways.
    pub fn tab(mut self, model: impl Into<Model<RequestTab>>) -> Self {
        self.tab = self.tab.with_model(model);
        self
    }

    /// The tab at first, kept by the inspector.
    pub fn default_tab(mut self, tab: RequestTab) -> Self {
        self.tab = self.tab.with_default(tab);
        self
    }

    /// Hears every change of tab.
    pub fn on_tab_change(mut self, f: impl Into<Callback<RequestTab>>) -> Self {
        self.tab = self.tab.on_change(f);
        self
    }

    /// Shows Retry when no response came.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// The inspector's state, shared by its parts. `Copy`.
#[derive(Clone, Copy)]
struct Inspector {
    c: ChatcnHandle,
    data: Computed<RequestInspectorProps>,
    tab: UseModel<RequestTab>,
    /// The credentials revealed, keyed by request, header and value; pruned to those still on screen.
    revealed: Signal<BTreeSet<Credential>>,
    /// The running phase's time so far, while pending.
    running: Computed<Option<u64>>,
    hot: Signal<Option<RequestPhase>>,
}

impl Inspector {
    fn state(self) -> RequestStatus {
        self.data.with(RequestInspectorProps::state)
    }

    fn mask(self, name: &str, value: &str) -> String {
        if self.hides(name, value) {
            "\u{2022}".repeat(8)
        } else {
            value.to_owned()
        }
    }

    /// Whether header `name` holding `value` is a credential not revealed (tracked).
    fn hides(self, name: &str, value: &str) -> bool {
        self.data
            .with(|p| p.is_secret(name) && !self.revealed.with(|r| p.is_shown(r, name, value)))
    }

    /// Whether every credential on screen is revealed (tracked): the toggle's pressed state.
    fn all_revealed(self) -> bool {
        self.data.with(|p| {
            let now = p.secrets();
            !now.is_empty() && self.revealed.with(|r| now.is_subset(r))
        })
    }

    /// Reveal every credential on screen, or hide them all.
    fn toggle(self) {
        let next = if gui::untrack(|| self.all_revealed()) {
            BTreeSet::new()
        } else {
            self.data.with_untracked(RequestInspectorProps::secrets)
        };
        self.revealed.set(next);
    }
}

/// A credential: the request (`METHOD url`), the header's name in lower case, its value.
type Credential = (String, String, String);

impl IntoElement for RequestInspector {
    fn into_element(self) -> Element {
        let Self { props, tab, on_retry } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let now = Signal::new(clock::current_time());
            let ticker = Signal::new(None::<TimerId>);
            let live = move || data.with(|p| p.state() == RequestStatus::Pending && p.started_at.is_some());
            // One timer, ten ticks a second, while the request runs with a start time; cancelled when it ends.
            let arm = move || {
                if let Some(t) = ticker.get_untracked() {
                    clock::cancel(t);
                }
                ticker.set(None);
                now.set(clock::current_time());
                tick(now, ticker);
            };
            let stop = move || {
                // At cleanup the instance's signals may already be gone.
                if !ticker.is_alive() {
                    return;
                }
                if let Some(t) = ticker.get_untracked() {
                    clock::cancel(t);
                }
                ticker.set(None);
            };
            if gui::untrack(live) {
                arm();
            }
            let _w = gui::watch(live, move |on, _| if *on { arm() } else { stop() });
            gui::on_cleanup(stop);
            let running = Computed::new(move || {
                let (pending, from, given) =
                    data.with(|p| (p.state() == RequestStatus::Pending, p.started_at, p.timing));
                let from = from.filter(|_| pending)?;
                let so_far = u64::try_from(now.get().saturating_sub(from).as_millis()).unwrap_or(u64::MAX);
                Some(so_far.saturating_sub(given.total()))
            });
            let ins = Inspector {
                c,
                data,
                tab: once::use_model(tab),
                revealed: Signal::new(BTreeSet::new()),
                running,
                hot: Signal::new(None),
            };
            // A reveal never outlives what it revealed: when the request or a credential changes, the ones no
            // longer on screen are dropped (a new request starts masked, and so does coming back to the old one).
            let revealed = ins.revealed;
            let _prune = gui::watch(
                move || data.with(RequestInspectorProps::secrets),
                move |now, _| {
                    if revealed.with_untracked(|r| !r.is_subset(now)) {
                        revealed.set(BTreeSet::new());
                    }
                },
            );
            card(c, "request-inspector")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| format!("{} {}", p.request.method, p.request.url))))
                .width(Length::Fraction(1.0))
                .child(announcer("request-inspector-status", move || {
                    data.with(RequestInspectorProps::outcome)
                }))
                .child(head(ins, on_retry))
                .child(show(
                    move || data.with(|p| p.timing != RequestTiming::default() || p.started_at.is_some()),
                    move || timing(ins),
                ))
                .child(tabs(ins))
        })
        .into_element()
    }
}

/// Set `now` to the clock in 100 ms, then again, until `now` is gone or the timer in `ticker` is cancelled.
fn tick(now: Signal<Duration>, ticker: Signal<Option<TimerId>>) {
    let t = clock::after(Duration::from_millis(100), move || {
        if !now.is_alive() || !ticker.is_alive() {
            return;
        }
        now.set(clock::current_time());
        tick(now, ticker);
    });
    ticker.set(Some(t));
}

/// The label, the method and URL, the status line and, with no response, the error.
fn head(ins: Inspector, on_retry: Option<Callback<()>>) -> Div {
    let Inspector { c, data, .. } = ins;
    div()
        .named("request-inspector-head")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding_x(16.0)
        .padding_top(14.0)
        .padding_bottom(12.0)
        .child(show(
            move || data.with(|p| p.label.is_some()),
            move || {
                text_bound(move || data.with(|p| p.label.clone().unwrap_or_default()))
                    .named("request-inspector-label")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(10.0)
                .min_width(0.0)
                .child(
                    text_bound(move || data.with(|p| p.request.method.to_uppercase()))
                        .named("request-inspector-method")
                        .font_family(move || c.mono())
                        .text_size(12.0)
                        .font_weight(600)
                        .padding_x(6.0)
                        .padding_y(2.0)
                        .margin_top(1.0)
                        .flex_shrink(0.0)
                        .radius(move || c.get().radius.xs)
                        .background(move || c.get().fill),
                )
                .child(
                    text_spans(move || {
                        let t = c.get();
                        data.with(|p| {
                            let (origin, path, query) = split_url(&p.request.url);
                            vec![
                                span(origin.to_owned()).text_color(t.fg_subtle),
                                span(path.to_owned()).text_color(t.fg).font_weight(500),
                                span(query.to_owned()).text_color(t.fg_muted),
                            ]
                        })
                    })
                    .named("request-inspector-url")
                    .role(Role::Heading)
                    .aria_level(3_usize)
                    .font_family(move || c.mono())
                    .text_size(14.0)
                    .line_height(LineHeight::Px(24.0))
                    .flex_grow(1.0)
                    .min_width(0.0),
                ),
        )
        .child(status_line(ins))
        .child(show(
            move || ins.state() == RequestStatus::Error && data.with(|p| p.error.is_some()),
            move || {
                let retry = on_retry.clone();
                let has_retry = retry.is_some();
                div()
                    .named("request-inspector-error")
                    .role(Role::Alert)
                    .display(Display::Flex)
                    .align_items(Align::Start)
                    .gap(10.0)
                    .padding(12.0)
                    .radius(move || c.get().radius.lg)
                    .border(1.0)
                    .border_color(move || c.get().status.red.border)
                    .background(move || c.get().status.red.bg)
                    .child(
                        text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                            .text_size(13.0)
                            .line_height(LineHeight::Px(20.0))
                            .flex_grow(1.0)
                            .min_width(0.0),
                    )
                    .child(show(
                        move || has_retry,
                        move || {
                            let retry = retry.clone();
                            outline("request-inspector-retry")
                                .flex_shrink(0.0)
                                .child(icon(Icon::RotateCcw).size(12.0))
                                .child("Retry")
                                .on_click(move |_| {
                                    if let Some(f) = &retry {
                                        let _ = f.call(());
                                    }
                                })
                        },
                    ))
            },
        ))
}

/// The dot, code and reason, the time, the size and the media type; or pending with the live clock; or no
/// response with its code.
fn status_line(ins: Inspector) -> Div {
    let Inspector { c, data, running, .. } = ins;
    let state = Computed::new(move || ins.state());
    let code = move || data.with(|p| p.response.as_ref().map_or(0, |r| r.status));
    let tone = move || {
        let t = c.get();
        match code() {
            200..=299 => t.status.green.fg,
            300..=399 => t.status.blue.fg,
            400..=499 => t.status.amber.fg,
            _ => t.status.red.fg,
        }
    };
    div()
        .named("request-inspector-status-line")
        .aria_hidden(true)
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .column_gap(16.0)
        .row_gap(4.0)
        .text_size(13.0)
        .tabular_nums(true)
        .child(dynamic_view(
            move || state.get(),
            move |s| match s {
                RequestStatus::Pending => div()
                    .named("request-inspector-pending")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .text_color(move || c.get().fg_muted)
                    .child(shadcn::spinner().size(12.0))
                    .child(text("Pending"))
                    .child(show(
                        move || running.get().is_some(),
                        move || {
                            text_bound(move || {
                                let given = data.with(|p| p.timing.total());
                                duration(given.saturating_add(running.get().unwrap_or(0)))
                            })
                            .named("request-inspector-clock")
                            .font_family(move || c.mono())
                        },
                    ))
                    .into_element(),
                RequestStatus::Error => div()
                    .named("request-inspector-no-response")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .child(
                        icon(Icon::CircleAlert)
                            .size(14.0)
                            .text_color(move || c.get().status.red.fg),
                    )
                    .child(
                        text("No response")
                            .font_weight(500)
                            .text_color(move || c.get().status.red.fg),
                    )
                    .child(show(
                        move || data.with(|p| p.error_code.is_some()),
                        move || {
                            text_bound(move || data.with(|p| p.error_code.clone().unwrap_or_default()))
                                .font_family(move || c.mono())
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted)
                        },
                    ))
                    .into_element(),
                RequestStatus::Done => div()
                    .named("request-inspector-code")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .font_weight(500)
                    .child(div().size(8.0).radius(999.0).background(tone))
                    .child(
                        text_bound(move || code().to_string())
                            .font_family(move || c.mono())
                            .text_color(tone),
                    )
                    .child(
                        text_bound(move || {
                            data.with(|p| p.response.as_ref().map(HttpResponse::reason).unwrap_or_default())
                        })
                        .text_color(move || if code() >= 400 { tone() } else { c.get().fg }),
                    )
                    .into_element(),
            },
        ))
        .child(show(
            move || state.get() != RequestStatus::Pending && data.with(|p| p.timing.total() > 0),
            move || {
                text_bound(move || duration(data.with(|p| p.timing.total())))
                    .named("request-inspector-took")
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(
            move || {
                data.with(|p| {
                    p.response
                        .as_ref()
                        .is_some_and(|r| r.size.is_some() || r.body.is_some())
                })
            },
            move || {
                text_bound(move || {
                    data.with(|p| p.response.as_ref().map(body_size).map(format_bytes).unwrap_or_default())
                })
                .named("request-inspector-size")
                .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(
            move || data.with(|p| p.response.as_ref().and_then(HttpResponse::content_type).is_some()),
            move || {
                text_bound(move || {
                    data.with(|p| {
                        p.response
                            .as_ref()
                            .and_then(HttpResponse::content_type)
                            .unwrap_or_default()
                    })
                })
                .named("request-inspector-type")
                .font_family(move || c.mono())
                .text_color(move || c.get().fg_subtle)
                .truncate(true)
                .nowrap(true)
                .min_width(0.0)
            },
        ))
}

fn body_size(r: &HttpResponse) -> u64 {
    r.size.unwrap_or_else(|| {
        r.body
            .as_ref()
            .map_or(0, |b| u64::try_from(b.len()).unwrap_or(u64::MAX))
    })
}

/// The waterfall and its total.
fn timing(ins: Inspector) -> Div {
    let Inspector {
        c, data, running, hot, ..
    } = ins;
    let bars = Computed::new(move || data.with(|p| waterfall(p.timing, running.get())));
    let span_ms = move || {
        bars.with(|b| b.last().map_or(0, |l| l.start.saturating_add(l.took)))
            .max(1)
    };
    div()
        .named("request-inspector-timing")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .padding_x(16.0)
        .padding_y(12.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .role(Role::List)
                .aria_label("Timing")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(each(
                    move || bars.get(),
                    |b: &WaterfallBar| b.phase,
                    move |row| {
                        let phase = row.key();
                        let i = gui::Interaction::new();
                        let _w = gui::watch(
                            move || i.hovered(),
                            move |on, _| {
                                if *on {
                                    hot.set(Some(phase));
                                } else if hot.get_untracked() == Some(phase) {
                                    hot.set(None);
                                }
                            },
                        );
                        let ink = move || phase_ink(c, phase);
                        let dim = move || {
                            if hot.get().is_some_and(|h| h != phase) {
                                0.4
                            } else {
                                1.0
                            }
                        };
                        let took = move || row.with_item(|b| b.took);
                        div()
                            .named("request-inspector-phase")
                            .role(Role::ListItem)
                            .interaction(i)
                            .aria_label(move || Some(format!("{}, {}", phase.name(), duration(took()))))
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(12.0)
                            .height(24.0)
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .width(152.0)
                                    .flex_shrink(0.0)
                                    .text_size(12.0)
                                    .text_color(move || {
                                        if hot.get() == Some(phase) {
                                            c.get().fg
                                        } else {
                                            c.get().fg_muted
                                        }
                                    })
                                    .child(div().size(8.0).radius(2.0).flex_shrink(0.0).background(ink))
                                    .child(text(phase.name()).truncate(true).nowrap(true).min_width(0.0)),
                            )
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .position(Position::Relative)
                                    .display(Display::Flex)
                                    .align_items(Align::Stretch)
                                    .flex_grow(1.0)
                                    .min_width(0.0)
                                    .height(8.0)
                                    .child(
                                        div()
                                            .position(Position::Absolute)
                                            .left(0.0)
                                            .right(0.0)
                                            .top(3.5)
                                            .height(1.0)
                                            .background(move || c.get().fill),
                                    )
                                    .child(
                                        div()
                                            .flex_basis(0.0)
                                            .flex_grow(move || share(row.with_item(|b| b.start), span_ms())),
                                    )
                                    .child(
                                        div()
                                            .named("request-inspector-bar")
                                            .flex_basis(0.0)
                                            .min_width(2.0)
                                            .flex_grow(move || share(took(), span_ms()))
                                            .radius(2.0)
                                            .background(ink)
                                            .opacity(dim)
                                            .transition(Properties::OPACITY)
                                            .duration_ms(motion::FAST * 1000.0)
                                            .ease(motion::EASE_OUT),
                                    )
                                    .child(div().flex_basis(0.0).flex_grow(move || {
                                        let end = row.with_item(|b| b.start.saturating_add(b.took));
                                        share(span_ms().saturating_sub(end), span_ms())
                                    })),
                            )
                            .child(
                                text_bound(move || duration(took()))
                                    .aria_hidden(true)
                                    .width(72.0)
                                    .flex_shrink(0.0)
                                    .text_align(TextAlign::Right)
                                    .font_family(move || c.mono())
                                    .text_size(12.0)
                                    .tabular_nums(true),
                            )
                    },
                )),
        )
        .child(
            div()
                .named("request-inspector-total")
                .display(Display::Flex)
                .justify_content(Justify::Between)
                .align_items(Align::Center)
                .padding_top(6.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .text_size(12.0)
                .child(text("Total").text_color(move || c.get().fg_muted))
                .child(
                    text_bound(move || duration(bars.with(|b| b.iter().fold(0_u64, |a, x| a.saturating_add(x.took)))))
                        .font_family(move || c.mono())
                        .font_weight(500)
                        .tabular_nums(true),
                ),
        )
}

fn phase_ink(c: ChatcnHandle, p: RequestPhase) -> gui::Color {
    let t = c.get();
    match p {
        RequestPhase::Dns => t.fg_faint,
        RequestPhase::Connect => t.fg_subtle,
        RequestPhase::Tls => t.fg_muted,
        RequestPhase::Wait => t.status.blue.fg,
        RequestPhase::Download => t.status.green.fg,
    }
}

/// The tab row (one Tab stop, Left and Right between tabs), reveal and Copy as cURL, then the panel.
fn tabs(ins: Inspector) -> Div {
    let Inspector { c, data, tab, .. } = ins;
    let revealed = move || ins.all_revealed();
    let shown = move || tab.get().unwrap_or_default();
    let focus: [FocusHandle; 3] = [FocusHandle::new(), FocusHandle::new(), FocusHandle::new()];
    let go = move |by: isize| {
        let at = RequestTab::ALL
            .iter()
            .position(|t| *t == tab.get_untracked().unwrap_or_default())
            .unwrap_or(0);
        let n = RequestTab::ALL.len();
        let to = if by < 0 {
            at.checked_sub(1).unwrap_or(n.saturating_sub(1))
        } else {
            at.saturating_add(1).checked_rem(n).unwrap_or(0)
        };
        if let (Some(t), Some(f)) = (RequestTab::ALL.get(to), focus.get(to)) {
            tab.set(*t);
            f.focus();
        }
    };
    let copier = use_copy();
    let trigger = move |t: RequestTab, i: usize| {
        let it = gui::Interaction::new();
        let f = focus.get(i).copied().unwrap_or_default();
        div()
            .named(match t {
                RequestTab::Response => "request-inspector-tab-response",
                RequestTab::Headers => "request-inspector-tab-headers",
                RequestTab::Request => "request-inspector-tab-request",
            })
            .role(Role::Tab)
            .interaction(it)
            .track_focus(f)
            .focusable()
            .tab_stop(move || shown() == t)
            .aria_selected(move || Some(shown() == t))
            .aria_label(move || {
                Some(if t == RequestTab::Headers {
                    format!(
                        "Headers, {}",
                        data.with(|p| p.response.as_ref().map_or(0, |r| r.headers.len()))
                    )
                } else {
                    t.word().to_owned()
                })
            })
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .height(28.0)
            .padding_x(10.0)
            .flex_shrink(0.0)
            .radius(move || c.get().radius.sm)
            .text_size(13.0)
            .font_weight(500)
            .cursor(Cursor::Pointer)
            .background(move || (shown() == t).then(|| c.get().fill_active))
            .text_color(move || {
                if shown() == t || it.hovered() {
                    c.get().fg
                } else {
                    c.get().fg_subtle
                }
            })
            .transition(Properties::COLORS)
            .duration_ms(motion::FAST * 1000.0)
            .ring(move || it.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| tab.set(t))
            .child(text(t.word()).aria_hidden(true))
            .child(show(
                move || {
                    t == RequestTab::Headers
                        && data.with(|p| p.response.as_ref().is_some_and(|r| !r.headers.is_empty()))
                },
                move || {
                    text_bound(move || {
                        data.with(|p| p.response.as_ref().map_or(0, |r| r.headers.len()))
                            .to_string()
                    })
                    .aria_hidden(true)
                    .font_weight(400)
                    .text_color(move || c.get().fg_subtle)
                },
            ))
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .padding_y(6.0)
                .padding_left(8.0)
                .padding_right(6.0)
                .child(
                    div()
                        .named("request-inspector-tabs")
                        .role(Role::TabList)
                        .aria_label("Request details")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(2.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .on_key_down(move |ev: &KeyEvent| {
                            if ev.is(NamedKey::ArrowLeft) {
                                go(-1);
                            } else if ev.is(NamedKey::ArrowRight) {
                                go(1);
                            } else {
                                return false;
                            }
                            true
                        })
                        .child(trigger(RequestTab::Response, 0))
                        .child(trigger(RequestTab::Headers, 1))
                        .child(trigger(RequestTab::Request, 2)),
                )
                .child(show(
                    move || data.with(RequestInspectorProps::has_secrets),
                    move || {
                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconXs)
                            .named("request-inspector-reveal")
                            .into_div()
                            .aria_pressed(move || pressed(revealed()))
                            .aria_label(move || {
                                Some(
                                    if revealed() {
                                        "Hide credentials"
                                    } else {
                                        "Show credentials"
                                    }
                                    .to_owned(),
                                )
                            })
                            .text_color(move || c.get().fg_muted)
                            .on_click(move |_| ins.toggle())
                            .child(dynamic_view(revealed, |on| {
                                icon(if *on { Icon::EyeOff } else { Icon::Eye }).size(14.0)
                            }))
                    },
                ))
                .child(
                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
                        .named("request-inspector-curl")
                        .into_div()
                        .aria_label(move || Some(if copier.copied() { "Copied" } else { "Copy as cURL" }.to_owned()))
                        .text_color(move || c.get().fg_muted)
                        .on_click(move |_| {
                            copier.copy(data.with_untracked(|p| curl_command(&p.request, |n| p.is_secret(n))));
                        })
                        .child(dynamic_view(
                            move || copier.copied(),
                            |copied| {
                                icon(if *copied { Icon::Check } else { Icon::Copy })
                                    .size(14.0)
                                    .animation(motion::swap_in(0.9))
                            },
                        ))
                        .child(text("Copy as cURL").aria_hidden(true)),
                ),
        )
        .child(
            div()
                .named("request-inspector-panel")
                .role(Role::TabPanel)
                .aria_label(move || Some(shown().word().to_owned()))
                .border_top(1.0)
                .border_color(move || c.get().border)
                .child(dynamic_view(shown, move |t| match t {
                    RequestTab::Response => response_panel(ins),
                    RequestTab::Headers => headers_panel(ins),
                    RequestTab::Request => request_panel(ins),
                })),
        )
}

/// A quiet sentence in a panel.
fn note(c: ChatcnHandle, name: &'static str, words: impl Fn() -> String + 'static) -> Element {
    text_bound(words)
        .named(name)
        .text_size(13.0)
        .line_height(LineHeight::Px(20.0))
        .padding_x(16.0)
        .padding_y(20.0)
        .text_color(move || c.get().fg_muted)
        .into_element()
}

/// How a body shows.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Body {
    None,
    Json(Json),
    Text(String),
    Binary(u64, String),
}

/// `body` of media type `kind`, `size` bytes: a tree when it parses as JSON, text when the type is textual,
/// named otherwise.
fn body_of(body: Option<&str>, kind: Option<&str>, size: Option<u64>) -> Body {
    let Some(b) = body.filter(|b| !b.is_empty()) else {
        return match (kind, size) {
            (Some(k), Some(n)) if n > 0 => Body::Binary(n, k.to_owned()),
            _ => Body::None,
        };
    };
    let kind = kind.unwrap_or_default().to_ascii_lowercase();
    let jsonish = kind.is_empty() || kind.contains("json");
    if jsonish
        && let Ok(j) = serde_json::from_str::<Json>(b)
        && (j.is_object() || j.is_array())
    {
        return Body::Json(j);
    }
    let textual = kind.is_empty()
        || kind.starts_with("text/")
        || [
            "json",
            "xml",
            "javascript",
            "html",
            "csv",
            "yaml",
            "x-www-form-urlencoded",
            "graphql",
        ]
        .iter()
        .any(|t| kind.contains(t));
    if textual {
        Body::Text(b.to_owned())
    } else {
        Body::Binary(size.unwrap_or_else(|| u64::try_from(b.len()).unwrap_or(u64::MAX)), kind)
    }
}

fn body_view(c: ChatcnHandle, name: &'static str, body: Body, empty: String) -> Element {
    match body {
        Body::None => note(c, name, move || empty.clone()),
        Body::Json(j) => div()
            .named(name)
            .padding_x(8.0)
            .padding_y(6.0)
            .child(json_viewer(
                JsonViewerProps::default()
                    .data(j)
                    .toolbar(false)
                    .default_expand_depth(3)
                    .max_height(420.0)
                    .label("Body".to_owned()),
            ))
            .into_element(),
        Body::Text(t) => text(t)
            .named(name)
            .font_family(move || c.mono())
            .text_size(12.0)
            .line_height(LineHeight::Px(20.0))
            .padding_x(16.0)
            .padding_y(12.0)
            .into_element(),
        Body::Binary(n, kind) => note(c, name, move || {
            format!("{} of {kind}, not shown here.", format_bytes(n))
        }),
    }
}

fn response_panel(ins: Inspector) -> Element {
    let Inspector { c, data, .. } = ins;
    let body = Computed::new(move || {
        data.with(|p| {
            p.response
                .as_ref()
                .map(|r| body_of(r.body.as_deref(), r.content_type().as_deref(), r.size))
        })
    });
    let state = move || ins.state();
    dynamic_view(
        move || (state(), body.get()),
        move |(s, b)| match (s, b) {
            (RequestStatus::Pending, _) => note(c, "request-inspector-waiting", || {
                "Waiting for the response.".to_owned()
            }),
            (_, None) => note(c, "request-inspector-nothing", || {
                "Nothing came back. The Request tab shows what was sent.".to_owned()
            }),
            (_, Some(b)) => {
                let code = data.with_untracked(|p| p.response.as_ref().map_or(0, |r| r.status));
                let empty = if code == 204 {
                    "No content, as 204 says.".to_owned()
                } else {
                    "No body.".to_owned()
                };
                body_view(c, "request-inspector-body", b.clone(), empty)
            }
        },
    )
    .into_element()
}

/// One header list with its heading.
fn header_list(ins: Inspector, title: &'static str, of: fn(&RequestInspectorProps) -> Vec<(String, String)>) -> Div {
    let c = ins.c;
    let data = ins.data;
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .child(
            text(title)
                .role(Role::Heading)
                .aria_level(4_usize)
                .text_size(12.0)
                .font_weight(500)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .role(Role::List)
                .aria_label(title)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(each(
                    move || data.with(|p| of(p).into_iter().enumerate().collect::<Vec<_>>()),
                    |(i, (n, _)): &(usize, (String, String))| (*i, n.clone()),
                    move |row| {
                        let name = move || row.with_item(|(_, (n, _))| n.clone());
                        let hidden = move || row.with_item(|(_, (n, v))| ins.hides(n, v));
                        div()
                            .named("request-inspector-header")
                            .role(Role::ListItem)
                            .aria_label(move || {
                                Some(row.with_item(|(_, (n, v))| {
                                    if ins.hides(n, v) {
                                        format!("{n}: Hidden value")
                                    } else {
                                        format!("{n}: {v}")
                                    }
                                }))
                            })
                            .display(Display::Flex)
                            .gap(12.0)
                            .padding_y(2.0)
                            .font_family(move || c.mono())
                            .text_size(12.0)
                            .line_height(LineHeight::Px(20.0))
                            .child(
                                text_bound(name)
                                    .aria_hidden(true)
                                    .width(180.0)
                                    .flex_shrink(0.0)
                                    .text_color(move || c.get().fg_muted),
                            )
                            .child(
                                text_bound(move || row.with_item(|(_, (n, v))| ins.mask(n, v)))
                                    .named("request-inspector-header-value")
                                    .aria_hidden(true)
                                    .flex_grow(1.0)
                                    .min_width(0.0)
                                    .text_color(move || if hidden() { c.get().fg_subtle } else { c.get().fg }),
                            )
                    },
                )),
        )
}

fn headers_panel(ins: Inspector) -> Element {
    let data = ins.data;
    div()
        .named("request-inspector-headers")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(14.0)
        .padding_x(16.0)
        .padding_y(12.0)
        .child(show(
            move || data.with(|p| p.response.as_ref().is_some_and(|r| !r.headers.is_empty())),
            move || {
                header_list(ins, "Response headers", |p| {
                    p.response.as_ref().map(|r| r.headers.clone()).unwrap_or_default()
                })
            },
        ))
        .child(show(
            move || data.with(|p| !p.request.headers.is_empty()),
            move || header_list(ins, "Request headers", |p| p.request.headers.clone()),
        ))
        .into_element()
}

fn request_panel(ins: Inspector) -> Element {
    let Inspector { c, data, .. } = ins;
    let body = Computed::new(move || {
        data.with(|p| {
            let kind = header(&p.request.headers, "content-type")
                .map(|v| v.split(';').next().unwrap_or_default().trim().to_owned());
            body_of(p.request.body.as_deref(), kind.as_deref(), None)
        })
    });
    div()
        .named("request-inspector-request")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            text_bound(move || data.with(|p| format!("{} {}", p.request.method.to_uppercase(), p.request.url)))
                .font_family(move || c.mono())
                .text_size(12.0)
                .line_height(LineHeight::Px(20.0))
                .padding_x(16.0)
                .padding_top(12.0),
        )
        .child(show(
            move || data.with(|p| !p.request.headers.is_empty()),
            move || {
                div()
                    .padding_x(16.0)
                    .padding_top(12.0)
                    .child(header_list(ins, "Headers", |p| p.request.headers.clone()))
            },
        ))
        .child(dynamic_view(
            move || body.get(),
            move |b| body_view(c, "request-inspector-request-body", b.clone(), "No body.".to_owned()),
        ))
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_waterfall_stacks_phases_and_grows_the_running_one() {
        let t = RequestTiming::default().dns(Some(18)).connect(Some(31)).wait(Some(212));
        let w = waterfall(t, None);
        assert_eq!(
            w.iter().map(|b| (b.phase, b.start, b.took)).collect::<Vec<_>>(),
            [
                (RequestPhase::Dns, 0, 18),
                (RequestPhase::Connect, 18, 31),
                (RequestPhase::Wait, 49, 212)
            ]
        );
        let live = waterfall(RequestTiming::default().dns(Some(10)).connect(Some(20)), Some(70));
        assert_eq!(
            live.last().map(|b| (b.phase, b.start, b.took, b.running)),
            Some((RequestPhase::Tls, 30, 70, true))
        );
        assert_eq!(t.total(), 261);
    }

    #[test]
    fn curl_swaps_secrets_for_shell_variables_and_quotes_the_rest() {
        let r = HttpRequest::new("POST", "https://api.dev/v2/invoices?a=1")
            .headers(vec![
                ("Authorization".to_owned(), "Bearer sk_live_123".to_owned()),
                ("Content-Type".to_owned(), "application/json".to_owned()),
            ])
            .body(Some("{\"note\":\"it's\"}".to_owned()));
        let p = RequestInspectorProps::new(r.clone());
        let cmd = curl_command(&r, |n| p.is_secret(n));
        assert_eq!(
            cmd,
            "curl -X POST 'https://api.dev/v2/invoices?a=1' \\\n  -H \"Authorization: $AUTHORIZATION\" \\\n  -H 'Content-Type: application/json' \\\n  --data-raw '{\"note\":\"it'\\''s\"}'"
        );
        assert!(!cmd.contains("sk_live"));
    }

    #[test]
    fn urls_split_and_durations_read_as_said() {
        assert_eq!(
            split_url("https://api.dev/v2/x?expand=lines"),
            ("https://api.dev", "/v2/x", "?expand=lines")
        );
        assert_eq!(split_url("http://localhost:8787"), ("http://localhost:8787", "", ""));
        assert_eq!(duration(316), "316 ms");
        assert_eq!(duration(1_490), "1.49 s");
        assert_eq!(duration(30_450), "30.4 s");
    }

    #[test]
    fn bodies_are_trees_text_or_named() {
        assert!(matches!(
            body_of(Some("{\"a\":1}"), Some("application/json"), None),
            Body::Json(_)
        ));
        assert!(matches!(
            body_of(Some("<html></html>"), Some("text/html"), None),
            Body::Text(_)
        ));
        assert_eq!(
            body_of(None, Some("application/x-protobuf"), Some(48_000)),
            Body::Binary(48_000, "application/x-protobuf".to_owned())
        );
        assert_eq!(body_of(None, None, None), Body::None);
    }
}
