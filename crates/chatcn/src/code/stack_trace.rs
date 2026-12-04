//! Stack trace: an error stack that leads with your code. App frames stand out by weight and contrast;
//! dependency and runtime frames that follow one another fold into one row that names their packages (open by
//! themselves when every frame is a dependency); the first app frame is marked as where the error was thrown;
//! file and line open in your editor through [`StackTrace::on_frame_click`] or a link.
//!
//! V8 (`at fn (file:line:col)`) and Firefox or Safari (`fn@file:line:col`) stacks are read by
//! [`parse_stack_trace`]. Frames are an ordered list; a folded group is a button with its expanded state; the
//! origin frame is heard as "Where the error was thrown". Nothing animates: a stack is read, not watched.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Role, Signal, div, text_bound};

use crate::code::parts::{card, chevron, copy_button};
use crate::hooks::use_copy;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One frame of a stack.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct StackFrame {
    /// The function, when named.
    pub function: Option<String>,
    /// The file, the app root stripped.
    pub file: String,
    /// Its line.
    pub line: Option<u32>,
    /// Its column.
    pub column: Option<u32>,
    /// The npm package it sits in (`node_modules/<pkg>`), or `node` for the runtime.
    pub package: Option<String>,
    /// Yours, not a dependency's or the runtime's.
    pub app: bool,
    /// The line as written.
    pub raw: String,
}

impl StackFrame {
    /// `file:line:col`.
    #[must_use]
    pub fn location(&self) -> String {
        let mut s = self.file.clone();
        if let Some(l) = self.line {
            s.push_str(&format!(":{l}"));
            if let Some(c) = self.column {
                s.push_str(&format!(":{c}"));
            }
        }
        s
    }
}

/// A parsed stack: what the first line says and the frames.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ParsedStack {
    /// The error's name (`TypeError`).
    pub name: String,
    /// Its message.
    pub message: String,
    /// The frames, innermost first.
    pub frames: Vec<StackFrame>,
}

/// `file:line:col` split from the end (a Windows drive or a URL keeps its colons).
fn split_location(s: &str) -> (String, Option<u32>, Option<u32>) {
    let mut parts: Vec<&str> = s.rsplitn(3, ':').collect();
    parts.reverse();
    match parts.as_slice() {
        [file, line, col] if line.parse::<u32>().is_ok() && col.parse::<u32>().is_ok() => {
            ((*file).to_owned(), line.parse().ok(), col.parse().ok())
        }
        [a, b, line] if line.parse::<u32>().is_ok() => (format!("{a}:{b}"), line.parse().ok(), None),
        _ => (s.to_owned(), None, None),
    }
}

/// The package of a path: the name after the last `node_modules/` (with its scope), or `node` for `node:`.
fn package_of(file: &str) -> Option<String> {
    if file.starts_with("node:") || file.starts_with("internal/") {
        return Some("node".to_owned());
    }
    let rest = file
        .rsplit("node_modules/")
        .next()
        .filter(|_| file.contains("node_modules/"))?;
    let mut parts = rest.split('/');
    let first = parts.next()?;
    Some(if first.starts_with('@') {
        format!("{first}/{}", parts.next().unwrap_or_default())
    } else {
        first.to_owned()
    })
}

/// Read a raw `error.stack`: V8, Firefox and Safari frames; `app_root` stripped from paths.
#[must_use]
pub fn parse_stack_trace(trace: &str, app_root: Option<&str>) -> ParsedStack {
    let mut out = ParsedStack::default();
    let mut head: Vec<&str> = Vec::new();
    for raw in trace.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let frame = if let Some(rest) = line.strip_prefix("at ") {
            // V8: `at fn (loc)`, `at loc`, `at async fn (loc)`.
            let rest = rest.strip_prefix("async ").unwrap_or(rest);
            match (rest.rfind(" ("), rest.ends_with(')')) {
                (Some(open), true) => {
                    let f = rest.get(..open).unwrap_or_default();
                    let loc = rest
                        .get(open.saturating_add(2)..rest.len().saturating_sub(1))
                        .unwrap_or_default();
                    Some((Some(f.to_owned()), loc.to_owned()))
                }
                _ => Some((None, rest.to_owned())),
            }
        } else if let Some(at) = line.find('@')
            && line.get(at.saturating_add(1)..).is_some_and(|l| l.contains(':'))
        {
            let f = line.get(..at).unwrap_or_default();
            Some((
                (!f.is_empty()).then(|| f.to_owned()),
                line.get(at.saturating_add(1)..).unwrap_or_default().to_owned(),
            ))
        } else {
            None
        };
        match frame {
            Some((function, loc)) => {
                let loc = loc.strip_prefix("file://").unwrap_or(&loc).to_owned();
                let (mut file, line, column) = split_location(&loc);
                if let Some(root) = app_root
                    && let Some(r) = file.strip_prefix(root)
                {
                    file = r.trim_start_matches('/').to_owned();
                }
                let package = package_of(&file);
                out.frames.push(StackFrame {
                    function,
                    app: package.is_none() && !file.starts_with('<') && file != "native",
                    package,
                    file,
                    line,
                    column,
                    raw: raw.to_owned(),
                });
            }
            None if out.frames.is_empty() => head.push(line),
            None => {}
        }
    }
    let first = head.join(" ");
    match first.split_once(": ") {
        Some((name, msg)) if !name.contains(' ') => {
            out.name = name.to_owned();
            out.message = msg.to_owned();
        }
        _ => {
            out.name = "Error".to_owned();
            out.message = first;
        }
    }
    out
}

/// A run of frames: one app frame, or dependency frames folded together.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Run {
    App(usize),
    Folded(Vec<usize>),
}

fn runs(frames: &[StackFrame]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for (i, f) in frames.iter().enumerate() {
        if f.app {
            out.push(Run::App(i));
        } else if let Some(Run::Folded(v)) = out.last_mut() {
            v.push(i);
        } else {
            out.push(Run::Folded(vec![i]));
        }
    }
    out
}

/// The surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum StackTraceVariant {
    /// A card with the error on top.
    #[default]
    Card,
    /// No surface, for test results or a tool call.
    Compact,
}

/// What a stack trace shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct StackTraceProps {
    /// The raw `error.stack`.
    pub trace: String,
    /// Overrides the error's name.
    pub name: Option<String>,
    /// Overrides its message.
    pub message: Option<String>,
    /// Stripped from paths.
    pub app_root: Option<String>,
    /// Every folded group open.
    pub default_expanded: bool,
    /// Card or compact.
    pub variant: StackTraceVariant,
}

impl StackTraceProps {
    setters!(
        trace: String,
        name: Option<String>,
        message: Option<String>,
        app_root: Option<String>,
        default_expanded: bool,
        variant: StackTraceVariant,
    );

    /// A trace of `trace`.
    #[must_use]
    pub fn new(trace: impl Into<String>) -> Self {
        Self {
            trace: trace.into(),
            ..Self::default()
        }
    }
}

type FrameTest = Rc<dyn Fn(&StackFrame) -> bool>;
type FrameHref = Rc<dyn Fn(&StackFrame) -> Option<String>>;

/// A stack trace being built.
#[must_use]
pub struct StackTrace {
    props: Value<StackTraceProps>,
    is_app_frame: Option<FrameTest>,
    get_frame_href: Option<FrameHref>,
    on_frame_click: Option<Callback<StackFrame>>,
    on_open_link: Option<Callback<String>>,
}

/// A stack trace showing `props`.
pub fn stack_trace<M>(props: impl IntoValue<StackTraceProps, M>) -> StackTrace {
    StackTrace {
        props: props.into_value(),
        is_app_frame: None,
        get_frame_href: None,
        on_frame_click: None,
        on_open_link: None,
    }
}

impl StackTrace {
    /// Decide which frames are yours.
    pub fn is_app_frame(mut self, f: impl Fn(&StackFrame) -> bool + 'static) -> Self {
        self.is_app_frame = Some(Rc::new(f));
        self
    }

    /// A link for a frame's location; pressed, it goes to [`Self::on_open_link`].
    pub fn get_frame_href(mut self, f: impl Fn(&StackFrame) -> Option<String> + 'static) -> Self {
        self.get_frame_href = Some(Rc::new(f));
        self
    }

    /// Hears a frame's location pressed: open an editor panel.
    pub fn on_frame_click(mut self, f: impl Fn(StackFrame) + 'static) -> Self {
        self.on_frame_click = Some(Callback::new(f));
        self
    }

    /// Hears a frame link pressed, with its href.
    pub fn on_open_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_link = Some(Callback::new(f));
        self
    }
}

impl IntoElement for StackTrace {
    fn into_element(self) -> Element {
        let Self {
            props,
            is_app_frame,
            get_frame_href,
            on_frame_click,
            on_open_link,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let test = is_app_frame.clone();
            let parsed = Computed::new(move || {
                data.with(|p| {
                    let mut s = parse_stack_trace(&p.trace, p.app_root.as_deref());
                    if let Some(t) = &test {
                        for f in &mut s.frames {
                            f.app = t(f);
                        }
                    }
                    if let Some(n) = &p.name {
                        s.name = n.clone();
                    }
                    if let Some(m) = &p.message {
                        s.message = m.clone();
                    }
                    s
                })
            });
            let groups = Computed::new(move || parsed.with(|s| runs(&s.frames)));
            let origin = Computed::new(move || parsed.with(|s| s.frames.iter().position(|f| f.app)));
            let all_deps = move || parsed.with(|s| !s.frames.is_empty() && s.frames.iter().all(|f| !f.app));
            let card_like = move || data.with(|p| p.variant) == StackTraceVariant::Card;
            let copier = use_copy();
            let links = Links {
                href: Signal::new(get_frame_href.clone()),
                click: Signal::new(on_frame_click.clone()),
                open: Signal::new(on_open_link.clone()),
            };
            card(c, "stack-trace")
                .border(move || if card_like() { 1.0 } else { 0.0 })
                .background(move || card_like().then(|| c.get().card))
                .padding(move || if card_like() { 12.0 } else { 0.0 })
                .gap(8.0)
                .child(
                    div()
                        .named("stack-trace-header")
                        .display(Display::Flex)
                        .align_items(Align::Start)
                        .gap(8.0)
                        .child(
                            div()
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .text_size(13.0)
                                .line_height(LineHeight::Px(20.0))
                                .child(
                                    gui::text_spans(move || {
                                        let t = c.get();
                                        parsed.with(|s| {
                                            vec![
                                                gui::span(format!("{}: ", s.name))
                                                    .font_weight(600)
                                                    .text_color(t.status.red.fg),
                                                gui::span(s.message.clone()).text_color(t.fg),
                                            ]
                                        })
                                    })
                                    .named("stack-trace-message"),
                                ),
                        )
                        .child(copy_button(
                            c,
                            "stack-trace-copy",
                            copier,
                            || "Copy stack trace".to_owned(),
                            move || data.with_untracked(|p| p.trace.clone()),
                        )),
                )
                .child(
                    div()
                        .named("stack-trace-frames")
                        .role(Role::List)
                        .aria_label("Stack frames")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .font_family(move || c.mono())
                        .text_size(12.0)
                        .child(each(
                            move || (0..groups.with(Vec::len)).collect::<Vec<usize>>(),
                            |i| *i,
                            move |row| {
                                let at = row.key();
                                let run = Computed::new(move || groups.with(|g| g.get(at).cloned()));
                                let start_open = data.with_untracked(|p| p.default_expanded) || gui::untrack(all_deps);
                                once::component(move || run_view(c, parsed, origin, run, links, start_open))
                                    .into_element()
                            },
                        )),
                )
        })
        .into_element()
    }
}

/// The frame actions a trace was given.
#[derive(Clone, Copy)]
struct Links {
    href: Signal<Option<FrameHref>>,
    click: Signal<Option<Callback<StackFrame>>>,
    open: Signal<Option<Callback<String>>>,
}

impl Links {
    fn live(self) -> bool {
        self.click.with_untracked(Option::is_some) || self.href.with_untracked(Option::is_some)
    }

    fn press(self, f: &StackFrame) {
        if let Some(cb) = self.click.get_untracked() {
            let _ = cb.call(f.clone());
        }
        let href = self.href.with_untracked(|h| h.as_ref().and_then(|h| h(f)));
        if let (Some(h), Some(cb)) = (href, self.open.get_untracked()) {
            let _ = cb.call(h);
        }
    }
}

fn run_view(
    c: ChatcnHandle,
    parsed: Computed<ParsedStack>,
    origin: Computed<Option<usize>>,
    run: Computed<Option<Run>>,
    links: Links,
    start_open: bool,
) -> Div {
    let open = Signal::new(start_open);
    let frames = move || match run.get() {
        Some(Run::App(i)) => vec![i],
        Some(Run::Folded(v)) => v,
        None => Vec::new(),
    };
    let folded = move || matches!(run.get(), Some(Run::Folded(_)));
    let frame_at = move |i: usize| Computed::new(move || parsed.with(|s| s.frames.get(i).cloned().unwrap_or_default()));
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(show(folded, move || {
            let i = Interaction::new();
            div()
                .named("stack-trace-group")
                .role(Role::Button)
                .interaction(i)
                .focusable()
                .aria_expanded(move || Some(open.get()))
                .aria_label(move || {
                    let n = frames().len();
                    Some(format!(
                        "{n} {} in {}",
                        if n == 1 { "frame" } else { "frames" },
                        packages(parsed, &frames())
                    ))
                })
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .height(26.0)
                .padding_x(6.0)
                .radius(move || c.get().radius.sm)
                .cursor(Cursor::Pointer)
                .text_color(move || c.get().fg_subtle)
                .background(move || i.hovered().then(|| c.get().fill))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| open.set(!open.get_untracked()))
                .on_key_down(move |ev| {
                    if ev.is(gui::NamedKey::Enter) || ev.is(gui::NamedKey::Space) {
                        open.set(!open.get_untracked());
                        return true;
                    }
                    false
                })
                .child(chevron(c, move || open.get()).duration_ms(0.0))
                .child(text_bound(move || {
                    let n = frames().len();
                    format!(
                        "{n} {} in {}",
                        if n == 1 { "frame" } else { "frames" },
                        packages(parsed, &frames())
                    )
                }))
        }))
        .child(show(
            move || !folded() || open.get(),
            move || {
                each(
                    frames,
                    |i| *i,
                    move |row| {
                        let at = row.key();
                        frame_row(c, frame_at(at), move || origin.get() == Some(at), links)
                    },
                )
            },
        ))
}

/// The packages of `frames`, named once each in order.
fn packages(parsed: Computed<ParsedStack>, frames: &[usize]) -> String {
    let mut names: Vec<String> = Vec::new();
    parsed.with(|s| {
        for i in frames {
            let n = s
                .frames
                .get(*i)
                .and_then(|f| f.package.clone())
                .unwrap_or_else(|| "dependencies".to_owned());
            if !names.contains(&n) {
                names.push(n);
            }
        }
    });
    names.join(", ")
}

fn frame_row(
    c: ChatcnHandle,
    f: Computed<StackFrame>,
    is_origin: impl Fn() -> bool + Copy + 'static,
    links: Links,
) -> Div {
    let app = move || f.with(|f| f.app);
    let i = Interaction::new();
    div()
        .named("stack-trace-frame")
        .role(Role::ListItem)
        .aria_label(move || {
            f.with(|fr| {
                let mut s = format!(
                    "{} at {}",
                    fr.function.clone().unwrap_or_else(|| "anonymous".to_owned()),
                    fr.location()
                );
                if is_origin() {
                    s = format!("Where the error was thrown: {s}");
                }
                Some(s)
            })
        })
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_wrap(true)
        .column_gap(8.0)
        .padding_y(3.0)
        .padding_left(14.0)
        .padding_right(6.0)
        .child(show(is_origin, move || {
            div()
                .named("stack-trace-origin")
                .aria_hidden(true)
                .position(Position::Absolute)
                .left(4.0)
                .top(4.0)
                .bottom(4.0)
                .width(2.0)
                .radius(1.0)
                .background(move || c.get().status.red.fg)
        }))
        .child(
            text_bound(move || f.with(|f| f.function.clone().unwrap_or_else(|| "<anonymous>".to_owned())))
                .named("stack-trace-function")
                .aria_hidden(true)
                .font_weight(move || if app() { 600 } else { 400 })
                .text_color(move || if app() { c.get().fg } else { c.get().fg_subtle }),
        )
        .child(
            text_bound(move || f.with(StackFrame::location))
                .named("stack-trace-location")
                .interaction(i)
                .focusable()
                .tab_stop(move || links.live())
                .role(Role::Link)
                .aria_label(move || Some(format!("Open {}", f.with(StackFrame::location))))
                .min_width(0.0)
                .underline(move || links.live() && i.hovered())
                .cursor(Cursor::Pointer)
                .text_color(move || if app() { c.get().fg_muted } else { c.get().fg_subtle })
                .on_click(move |_| f.with_untracked(|fr| links.press(fr)))
                .on_key_down(move |ev| {
                    if ev.is(gui::NamedKey::Enter) {
                        f.with_untracked(|fr| links.press(fr));
                        return true;
                    }
                    false
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    const V8: &str = "TypeError: Cannot read properties of undefined (reading 'id')
    at getInvoice (/Users/mira/code/checkout/src/lib/invoices.ts:42:18)
    at async handler (/Users/mira/code/checkout/src/app/api/route.ts:12:5)
    at Layer.handle (/Users/mira/code/checkout/node_modules/express/lib/router/layer.js:95:5)
    at next (/Users/mira/code/checkout/node_modules/@sentry/node/build/index.js:10:3)
    at process.processTicksAndRejections (node:internal/process/task_queues:95:5)";

    #[test]
    fn a_v8_stack_reads_its_frames_packages_and_app_frames() {
        let s = parse_stack_trace(V8, Some("/Users/mira/code/checkout"));
        assert_eq!(s.name, "TypeError");
        assert_eq!(s.frames.len(), 5);
        let f = s.frames.first().cloned().unwrap_or_default();
        assert_eq!(
            (f.function.as_deref(), f.file.as_str(), f.line, f.column, f.app),
            (Some("getInvoice"), "src/lib/invoices.ts", Some(42), Some(18), true)
        );
        let pk: Vec<Option<String>> = s.frames.iter().map(|f| f.package.clone()).collect();
        assert_eq!(
            pk,
            [
                None,
                None,
                Some("express".to_owned()),
                Some("@sentry/node".to_owned()),
                Some("node".to_owned())
            ]
        );
        assert_eq!(runs(&s.frames), [Run::App(0), Run::App(1), Run::Folded(vec![2, 3, 4])]);
    }

    #[test]
    fn a_firefox_stack_reads_too() {
        let s = parse_stack_trace(
            "Error: boom\nrender@https://app.example.dev/assets/index.js:10:4\n@https://app.example.dev/assets/index.js:20:1\n",
            None,
        );
        assert_eq!(s.frames.len(), 2);
        assert_eq!(
            s.frames.first().and_then(|f| f.function.clone()).as_deref(),
            Some("render")
        );
        assert_eq!(
            s.frames.get(1).map(|f| (f.file.as_str(), f.line)),
            Some(("https://app.example.dev/assets/index.js", Some(20)))
        );
    }
}
