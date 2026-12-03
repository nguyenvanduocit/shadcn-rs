//! Export menu: export or share a conversation from the chat header. Copy as Markdown, download Markdown or JSON,
//! print or save as PDF, and copy a share link, with an Include reasoning toggle. The content comes from
//! [`to_markdown`], [`to_json`] and [`to_print_html`].
//!
//! Copies confirm inside the menu (Copied, Link copied) and close 900 ms later. Creating a link shows a spinner in
//! its item until the caller's [`ExportLinkJob`] resolves; a failure stays open and says Link failed, try again.
//! Downloads and print close at once. gui has no file save or print dialog, so downloads go to `on_download` (the
//! file name, the content and its media type) and print to `on_print` (the HTML); `on_export` hears every export.
//!
//! It is chatcn's menu (shadcn's dropdown menu: roving focus, typeahead, Escape back to the trigger). Results and
//! failures are said through a polite live region; success is a check and new words, failure an alert icon and new
//! words, so colour is never the only signal.

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Icon, Model, Signal, div, icon};
use shadcn::{ButtonSize, ButtonVariant, MenuItem, button};

use crate::contract::{ChatcnMessage, ChatcnPart};
use crate::conversation::export::{ExportOptions, export_filename, to_json, to_markdown, to_print_html};
use crate::conversation::parts::{announcer, call};
use crate::hooks::copy::use_copy;
use crate::motion;
use crate::primitives::menu::{menu, menu_checkbox_item, menu_content, menu_item, menu_separator, menu_trigger};
use crate::theme::use_chatcn;

/// How long a copy's confirmation shows before the menu closes.
pub const EXPORT_CLOSE_AFTER: Duration = Duration::from_millis(900);

/// One export action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExportFormat {
    /// Copy as Markdown.
    CopyMarkdown,
    /// Download Markdown.
    Markdown,
    /// Download JSON.
    Json,
    /// Print or save as PDF.
    Print,
    /// Copy a share link.
    Link,
}

impl ExportFormat {
    /// All five, in the menu's order.
    pub const ALL: [Self; 5] = [Self::CopyMarkdown, Self::Markdown, Self::Json, Self::Print, Self::Link];

    fn id(self) -> &'static str {
        match self {
            Self::CopyMarkdown => "copy-markdown",
            Self::Markdown => "download-markdown",
            Self::Json => "download-json",
            Self::Print => "print",
            Self::Link => "share-link",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::CopyMarkdown => "Copy as Markdown",
            Self::Markdown => "Download Markdown",
            Self::Json => "Download JSON",
            Self::Print => "Print or save as PDF",
            Self::Link => "Copy share link",
        }
    }

    fn glyph(self) -> Icon {
        match self {
            Self::CopyMarkdown => Icon::Copy,
            Self::Markdown => Icon::FileText,
            Self::Json => Icon::Braces,
            Self::Print => super::glyphs::printer(),
            Self::Link => Icon::Link2,
        }
    }
}

/// Where an action is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Phase {
    Idle,
    Working,
    Done,
    Failed,
}

/// A share link being made: resolve it with the URL or fail it. A job the menu no longer waits for ignores its
/// answer.
#[derive(Clone, Copy, Debug)]
pub struct ExportLinkJob {
    id: u64,
    current: Signal<u64>,
    answer: Signal<Option<Result<String, ()>>>,
}

impl ExportLinkJob {
    fn live(self) -> bool {
        self.current.is_alive() && self.current.get_untracked() == self.id
    }

    /// The link is ready.
    pub fn resolve(self, url: impl Into<String>) {
        if self.live() {
            self.answer.set(Some(Ok(url.into())));
        }
    }

    /// The link could not be made.
    pub fn fail(self) {
        if self.live() {
            self.answer.set(Some(Err(())));
        }
    }
}

/// A menu being built: Include reasoning is the caller's (`include_reasoning`) or its own.
#[must_use]
pub struct ExportMenu {
    messages: Value<Vec<ChatcnMessage>>,
    options: ExportOptions,
    formats: Vec<ExportFormat>,
    link: Value<Option<String>>,
    on_create_link: Option<Callback<ExportLinkJob>>,
    include_reasoning: Bind<bool>,
    reasoning_toggle: Option<bool>,
    on_print: Option<Callback<String>>,
    on_download: Option<Callback<(String, String, String)>>,
    on_export: Option<Callback<(ExportFormat, String)>>,
    trigger: Option<Div>,
    disabled: Value<bool>,
}

/// The export menu for `messages` (a value, or a closure read only when exporting and to know it is empty).
pub fn export_menu<M>(messages: impl IntoValue<Vec<ChatcnMessage>, M>) -> ExportMenu {
    ExportMenu {
        messages: messages.into_value(),
        options: ExportOptions::default(),
        formats: ExportFormat::ALL.to_vec(),
        link: Value::Fixed(None),
        on_create_link: None,
        include_reasoning: Bind::default_value(false),
        reasoning_toggle: None,
        on_print: None,
        on_download: None,
        on_export: None,
        trigger: None,
        disabled: Value::Fixed(false),
    }
}

impl ExportMenu {
    /// The heading, print title and file names.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.options.title = Some(title.into());
        self
    }

    /// Tools, system messages and author names (the reasoning flag comes from the toggle).
    pub fn options(mut self, options: ExportOptions) -> Self {
        self.options = options;
        self
    }

    /// Which actions, in order.
    pub fn formats(mut self, formats: Vec<ExportFormat>) -> Self {
        self.formats = formats;
        self
    }

    /// A ready share link (a value or a closure).
    pub fn link<M>(mut self, link: impl IntoValue<Option<String>, M>) -> Self {
        self.link = link.into_value();
        self
    }

    /// Make a link on demand: `f` gets a job to resolve.
    pub fn on_create_link(mut self, f: impl Fn(ExportLinkJob) + 'static) -> Self {
        self.on_create_link = Some(Callback::new(f));
        self
    }

    /// Include reasoning is the caller's, both ways.
    pub fn include_reasoning(mut self, v: impl Into<Model<bool>>) -> Self {
        self.include_reasoning = self.include_reasoning.with_model(v);
        self
    }

    /// Include reasoning starts at `v`, kept by the menu.
    pub fn default_include_reasoning(mut self, v: bool) -> Self {
        self.include_reasoning = self.include_reasoning.with_default(v);
        self
    }

    /// Hears every change of Include reasoning.
    pub fn on_include_reasoning_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.include_reasoning = self.include_reasoning.on_change(f);
        self
    }

    /// Show Include reasoning or not; by default it shows when any message has reasoning.
    pub fn reasoning_toggle(mut self, show: bool) -> Self {
        self.reasoning_toggle = Some(show);
        self
    }

    /// Print `html` instead of the default (gui has none: without this, print only calls `on_export`).
    pub fn on_print(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_print = Some(Callback::new(f));
        self
    }

    /// Save a download: the file name, the content and its media type.
    pub fn on_download(mut self, f: impl Fn(String, String, String) + 'static) -> Self {
        self.on_download = Some(Callback::new(move |(n, c, m)| f(n, c, m)));
        self
    }

    /// Hears every export with what it produced.
    pub fn on_export(mut self, f: impl Fn(ExportFormat, String) + 'static) -> Self {
        self.on_export = Some(Callback::new(move |(k, s)| f(k, s)));
        self
    }

    /// Your own trigger, such as an icon button.
    pub fn trigger(mut self, trigger: impl Into<Div>) -> Self {
        self.trigger = Some(trigger.into());
        self
    }

    /// Disable it (a value or a closure); it is also disabled while there are no messages.
    pub fn disabled<M>(mut self, v: impl IntoValue<bool, M>) -> Self {
        self.disabled = v.into_value();
        self
    }
}

impl IntoElement for ExportMenu {
    fn into_element(self) -> Element {
        let Self {
            messages,
            options,
            formats,
            link,
            on_create_link,
            include_reasoning,
            reasoning_toggle,
            on_print,
            on_download,
            on_export,
            trigger,
            disabled,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let open = Signal::new(false);
            let reasoning = once::use_model(include_reasoning.clone());
            let msgs = messages.clone();
            let empty = Computed::new(move || crate::read(&msgs).is_empty());
            let dis = disabled.clone();
            let off = move || crate::read(&dis) || empty.get();
            let has_reasoning_v = messages.clone();
            // Offered while the messages hold reasoning (tracked: reasoning that streams in later gets its box),
            // unless the caller said.
            let toggle = Computed::new(move || match reasoning_toggle {
                Some(v) => v,
                None => crate::read(&has_reasoning_v)
                    .iter()
                    .any(|m| m.parts.iter().any(|p| matches!(p, ChatcnPart::Reasoning { .. }))),
            });
            let phases: Vec<(ExportFormat, Signal<Phase>)> =
                formats.iter().map(|f| (*f, Signal::new(Phase::Idle))).collect();
            let said = Signal::new(String::new());
            let closer: Signal<Option<TimerId>> = Signal::new(None);
            let ticket = Signal::new(0_u64);
            let answer: Signal<Option<Result<String, ()>>> = Signal::new(None);
            let copier = use_copy();
            let close_soon = move || {
                if let Some(t) = closer.get_untracked() {
                    clock::cancel(t);
                }
                closer.set(Some(clock::after(EXPORT_CLOSE_AFTER, move || {
                    if open.is_alive() {
                        open.set(false);
                    }
                })));
            };
            // Closing drops a link still being made (its late answer is ignored); every action starts fresh when the
            // menu opens.
            let reset_phases = phases.clone();
            let _opened = gui::watch(
                move || open.get(),
                move |now, _| {
                    ticket.update(|t| *t = t.wrapping_add(1));
                    // A confirmation's close belongs to the session that confirmed: closing ends it, so it never
                    // closes the menu opened after.
                    if let Some(t) = closer.get_untracked() {
                        clock::cancel(t);
                        closer.set(None);
                    }
                    if *now {
                        said.set(String::new());
                        for (_, p) in &reset_phases {
                            p.set(Phase::Idle);
                        }
                    }
                },
            );
            let link_phase = phases.iter().find(|(f, _)| *f == ExportFormat::Link).map(|(_, p)| *p);
            let heard = on_export.clone();
            let _answered = gui::watch(
                move || answer.get(),
                move |a, _| {
                    let Some(p) = link_phase else { return };
                    match a {
                        Some(Ok(url)) => {
                            copier.copy(url.clone());
                            p.set(Phase::Done);
                            said.set("Link copied".to_owned());
                            call(heard.as_ref(), (ExportFormat::Link, url.clone()));
                            close_soon();
                        }
                        Some(Err(())) => {
                            p.set(Phase::Failed);
                            said.set("Link failed, try again".to_owned());
                        }
                        None => {}
                    }
                },
            );
            let options_now = options.clone();
            let produce = move |f: ExportFormat| -> String {
                let all = gui::untrack(|| crate::read(&messages));
                let o = options_now
                    .clone()
                    .include_reasoning(reasoning.get_untracked().unwrap_or(false));
                match f {
                    ExportFormat::CopyMarkdown | ExportFormat::Markdown => to_markdown(&all, &o),
                    ExportFormat::Json => to_json(&all),
                    ExportFormat::Print => to_print_html(&all, &o),
                    ExportFormat::Link => String::new(),
                }
            };
            let title = options.title.clone().unwrap_or_default();
            let rows = phases.iter().map(|(f, phase)| {
                let (f, phase) = (*f, *phase);
                let produce = produce.clone();
                let (on_export, on_download, on_print, on_create_link) = (
                    on_export.clone(),
                    on_download.clone(),
                    on_print.clone(),
                    on_create_link.clone(),
                );
                let (link, title) = (link.clone(), title.clone());
                let words = move || match (f, phase.get()) {
                    (ExportFormat::CopyMarkdown, Phase::Done) => "Copied".to_owned(),
                    (ExportFormat::Link, Phase::Done) => "Link copied".to_owned(),
                    (ExportFormat::Link, Phase::Working) => "Creating link".to_owned(),
                    (ExportFormat::Link, Phase::Failed) => "Link failed, try again".to_owned(),
                    _ => f.label().to_owned(),
                };
                menu_item(f.id(), MenuItem::default())
                    .on_select(move |ev: shadcn::SelectEvent| {
                        let content = produce(f);
                        match f {
                            ExportFormat::CopyMarkdown => {
                                ev.keep_open();
                                copier.copy(content.clone());
                                phase.set(Phase::Done);
                                said.set("Copied".to_owned());
                                call(on_export.as_ref(), (f, content));
                                close_soon();
                            }
                            ExportFormat::Markdown | ExportFormat::Json => {
                                let (ext, mime) = if f == ExportFormat::Json {
                                    ("json", "application/json")
                                } else {
                                    ("md", "text/markdown")
                                };
                                call(
                                    on_download.as_ref(),
                                    (export_filename(&title, ext), content.clone(), mime.to_owned()),
                                );
                                call(on_export.as_ref(), (f, content));
                            }
                            ExportFormat::Print => {
                                call(on_print.as_ref(), content.clone());
                                call(on_export.as_ref(), (f, content));
                            }
                            ExportFormat::Link => {
                                ev.keep_open();
                                if phase.get_untracked() == Phase::Working {
                                    return;
                                }
                                if let Some(url) = gui::untrack(|| crate::read(&link)) {
                                    copier.copy(url.clone());
                                    phase.set(Phase::Done);
                                    said.set("Link copied".to_owned());
                                    call(on_export.as_ref(), (f, url));
                                    close_soon();
                                } else if let Some(make) = &on_create_link {
                                    phase.set(Phase::Working);
                                    answer.set(None);
                                    ticket.update(|t| *t = t.wrapping_add(1));
                                    let job = ExportLinkJob {
                                        id: ticket.get_untracked(),
                                        current: ticket,
                                        answer,
                                    };
                                    let _ = make.call(job);
                                }
                            }
                        }
                    })
                    .child(
                        div()
                            .named("export-menu-icon")
                            .display(Display::Flex)
                            .icon_size(16.0)
                            .text_color(move || match phase.get() {
                                Phase::Done => c.get().status.green.fg,
                                Phase::Failed => c.get().status.red.fg,
                                _ => c.get().fg_muted,
                            })
                            .child(dynamic_view(
                                move || phase.get(),
                                move |p| {
                                    let g = match p {
                                        Phase::Idle => icon(f.glyph()),
                                        Phase::Working => icon(Icon::LoaderCircle),
                                        Phase::Done => icon(Icon::Check),
                                        Phase::Failed => icon(Icon::CircleAlert),
                                    };
                                    if *p == Phase::Idle {
                                        g
                                    } else {
                                        g.animation(motion::swap_in(0.9))
                                    }
                                },
                            )),
                    )
                    .child(gui::text_bound(words).named("export-menu-label"))
            });
            let content = rows.fold(menu_content().align(gui::SideAlign::End).min_width(224.0), |m, r| {
                m.child(r)
            });
            // A checkbox row is built inside its menu, so it cannot sit under a `show`: it is always there, and out of
            // layout, the reader's tree and the key order while there is no reasoning.
            let content = content.child(show(move || toggle.get(), menu_separator)).child(
                menu_checkbox_item("Include reasoning", false)
                    .checked(move || reasoning.get().unwrap_or(false))
                    .on_change(Callback::new(move |v: bool| reasoning.set(v)))
                    .display(move || if toggle.get() { Display::Flex } else { Display::None })
                    .child("Include reasoning"),
            );
            let trigger = trigger.clone().unwrap_or_else(|| {
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("export-menu-trigger")
                    .icon_start(icon(Icon::Download))
                    .child("Export")
                    .icon_end(icon(Icon::ChevronDown))
                    .into()
            });
            div()
                .named("export-menu")
                .unavailable(off)
                .inert(move || crate::read(&disabled) || empty.get())
                .child(menu().open(open).child(menu_trigger(trigger)).child(content))
                .child(announcer("export-menu-said", move || said.get()))
        })
        .into_element()
    }
}
