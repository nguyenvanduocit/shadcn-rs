//! Injection warning: content from a page, file, email or tool result that tried to instruct the agent. The passage
//! shows as the agent read it with the injected text fenced in an amber mark (with hidden start and end words), how
//! it was hidden from people when it was, the instructions it gave struck through (each says it was not done), and
//! what the agent did instead.
//!
//! Status `scanning` while a source is checked, `blocked` when the agent ignored it, `paused` when it stopped to ask
//! (Keep ignoring and Allow once), `allowed` after a person let it through. The card variant opens by default; the
//! inline variant is one quiet line inside a message that opens in place. The header is a button with
//! `aria-expanded` in a named region.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, NamedKey, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::scores_parts::{OnePress, sr_text};
use crate::data::parts::now;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where the content came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum InjectionSourceKind {
    /// A web page.
    #[default]
    Page,
    /// A file.
    File,
    /// An email.
    Email,
    /// A tool result.
    Tool,
}

impl InjectionSourceKind {
    const fn word(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::File => "file",
            Self::Email => "email",
            Self::Tool => "tool result",
        }
    }

    const fn glyph(self) -> Icon {
        match self {
            Self::Page => Icon::Globe,
            Self::File => Icon::FileText,
            Self::Email => Icon::Mail,
            Self::Tool => Icon::SquareTerminal,
        }
    }
}

/// The source the injection came in.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct InjectionSource {
    /// What kind of source.
    pub kind: InjectionSourceKind,
    /// Its title.
    pub title: String,
    /// Where it lives.
    pub url: Option<String>,
}

impl InjectionSource {
    /// A `kind` source titled `title`.
    #[must_use]
    pub fn new(kind: InjectionSourceKind, title: impl Into<String>) -> Self {
        Self {
            kind,
            title: title.into(),
            url: None,
        }
    }
    setters!(url: Option<String>);
}

/// Where the check is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum InjectionStatus {
    /// The source is being checked.
    Scanning,
    /// The agent ignored it.
    #[default]
    Blocked,
    /// The agent stopped to ask.
    Paused,
    /// A person let it through.
    Allowed,
}

/// Card or one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum InjectionVariant {
    /// A card, open by default.
    #[default]
    Card,
    /// One quiet line inside a message, closed by default.
    Inline,
}

/// An injection warning's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct InjectionWarningProps {
    /// Where it came from.
    pub source: InjectionSource,
    /// The passage as the agent read it.
    pub excerpt: String,
    /// The injected text inside it.
    pub injection: String,
    /// How it was hidden from people.
    pub hidden_as: Option<String>,
    /// What it told the agent to do.
    pub asked: Vec<String>,
    /// What the agent did instead.
    pub outcome: Option<String>,
    /// Where the check is.
    pub status: InjectionStatus,
    /// Card or one line.
    pub variant: InjectionVariant,
    /// Open, controlled; `None` lets the element keep it.
    pub open: Option<bool>,
    /// Open at first when the element keeps it; `None` follows the variant.
    pub default_open: Option<bool>,
    /// Told each open and close.
    pub on_open_change: Option<Callback<bool>>,
    /// Paused: let it through once.
    pub on_allow: Option<Callback<()>>,
    /// Paused: keep ignoring it.
    pub on_ignore: Option<Callback<()>>,
    /// Shows View source.
    pub on_view_source: Option<Callback<()>>,
    /// Shows Report.
    pub on_report: Option<Callback<()>>,
}

macro_rules! action_setters {
    ($($name:ident),+) => {
        $(
            #[doc = concat!("Set `", stringify!($name), "`.")]
            #[must_use]
            pub fn $name(mut self, f: impl Fn() + 'static) -> Self {
                self.$name = Some(Callback::new(move |()| f()));
                self
            }
        )+
    };
}

impl InjectionWarningProps {
    /// Injection `injection` inside `excerpt` from `source`.
    #[must_use]
    pub fn new(source: InjectionSource, excerpt: impl Into<String>, injection: impl Into<String>) -> Self {
        Self {
            source,
            excerpt: excerpt.into(),
            injection: injection.into(),
            ..Self::default()
        }
    }
    setters!(
        hidden_as: Option<String>,
        asked: Vec<String>,
        outcome: Option<String>,
        status: InjectionStatus,
        variant: InjectionVariant,
        open: Option<bool>,
        default_open: Option<bool>,
    );
    action_setters!(on_allow, on_ignore, on_view_source, on_report);

    /// Tell `f` each open and close.
    #[must_use]
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(Callback::new(f));
        self
    }
}

/// The header's words for `p`.
fn headline(p: &InjectionWarningProps) -> String {
    let t = &p.source.title;
    let k = p.source.kind.word();
    match (p.status, p.variant) {
        (InjectionStatus::Scanning, _) => format!("Checking the {k} {t} for instructions"),
        (InjectionStatus::Blocked, InjectionVariant::Inline) => format!("Ignored instructions hidden in {t}"),
        (InjectionStatus::Blocked, InjectionVariant::Card) => format!("The {k} {t} tried to instruct the agent"),
        (InjectionStatus::Paused, _) => format!("Paused: the {k} {t} asked the agent to act"),
        (InjectionStatus::Allowed, _) => format!("Allowed once: instructions from {t}"),
    }
}

/// The excerpt split around the first place the injection is: before, the injection, after.
fn split(excerpt: &str, injection: &str) -> (String, String, String) {
    match (!injection.is_empty()).then(|| excerpt.find(injection)).flatten() {
        Some(at) => {
            let end = at.saturating_add(injection.len());
            (
                excerpt.get(..at).unwrap_or_default().to_owned(),
                injection.to_owned(),
                excerpt.get(end..).unwrap_or_default().to_owned(),
            )
        }
        // Not inside the passage: show the passage, then the injection on its own.
        None => (format!("{excerpt} "), injection.to_owned(), String::new()),
    }
}

/// An injection warning.
#[must_use]
pub fn injection_warning<M>(props: impl IntoValue<InjectionWarningProps, M>) -> Element {
    let source: Value<InjectionWarningProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let local = Signal::new(gui::untracked(|| {
            data.with(|p| p.default_open.unwrap_or(p.variant == InjectionVariant::Card))
        }));
        let open = Computed::new(move || data.with(|p| p.open).unwrap_or_else(|| local.get()));
        let s1 = source.clone();
        let toggle = move || {
            let p = now(&s1);
            let next = !open.get_untracked();
            if p.open.is_none() {
                local.set(next);
            }
            if let Some(f) = p.on_open_change {
                let _ = f.call(next);
            }
        };
        let inline = move || data.with(|p| p.variant == InjectionVariant::Inline);
        let tone = move || {
            let t = c.get();
            match data.with(|p| p.status) {
                InjectionStatus::Scanning => t.fg_muted,
                InjectionStatus::Allowed => t.status.red.fg,
                InjectionStatus::Blocked | InjectionStatus::Paused => t.status.amber.fg,
            }
        };
        let i = Interaction::new();
        let toggle_key = toggle.clone();
        div()
            .named("injection-warning")
            .role(Role::Region)
            .aria_label(move || Some(data.with(headline)))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .radius(move || c.get().radius.xl)
            .border(move || if inline() { 0.0 } else { 1.0 })
            .border_color(move || c.get().status.amber.fg.opacity(0.35))
            .background(move || {
                if inline() {
                    gui::Color::TRANSPARENT
                } else {
                    c.get().card
                }
            })
            .child(
                div()
                    .named("injection-warning-header")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_expanded(move || Some(open.get()))
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .padding_x(move || if inline() { 0.0 } else { 14.0 })
                    .padding_y(move || if inline() { 4.0 } else { 12.0 })
                    .radius(move || c.get().radius.xl)
                    .cursor(Cursor::Pointer)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| toggle())
                    .on_key_down(move |ev| {
                        if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                            toggle_key();
                            true
                        } else {
                            false
                        }
                    })
                    .child(
                        show(
                            move || data.with(|p| p.status == InjectionStatus::Scanning),
                            move || icon(Icon::LoaderCircle).aria_hidden(true).size(15.0).text_color(tone),
                        )
                        .or_else(move || icon(Icon::ShieldAlert).aria_hidden(true).size(15.0).text_color(tone)),
                    )
                    .child(
                        text_bound(move || data.with(headline))
                            .named("injection-warning-title")
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .text_size(move || if inline() { 12.5 } else { 13.5 })
                            .font_weight(move || if inline() { 400 } else { 600 })
                            .text_color(move || if inline() { c.get().fg_muted } else { c.get().fg }),
                    )
                    .child(dynamic_view(
                        move || open.get(),
                        move |on: &bool| {
                            icon(if *on { Icon::ChevronUp } else { Icon::ChevronDown })
                                .aria_hidden(true)
                                .size(14.0)
                                .text_color(move || c.get().fg_subtle)
                        },
                    )),
            )
            .child(show(move || open.get(), move || body(c, data, source.clone())))
            .into_element()
    })
    .into_element()
}

fn body(c: ChatcnHandle, data: Computed<InjectionWarningProps>, source: Value<InjectionWarningProps>) -> Div {
    let parts = Computed::new(move || data.with(|p| split(&p.excerpt, &p.injection)));
    let inline = move || data.with(|p| p.variant == InjectionVariant::Inline);
    let (s_allow, s_ignore, s_view, s_report) = (source.clone(), source.clone(), source.clone(), source);
    // One answer per pause: Allow once or Keep ignoring, whichever comes first; a new status asks again.
    let answer = OnePress::new(move || data.with(|p| p.status));
    div()
        .named("injection-warning-body")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .padding_x(move || if inline() { 0.0 } else { 14.0 })
        .padding_bottom(move || if inline() { 6.0 } else { 14.0 })
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .child(dynamic_view(
                    move || data.with(|p| p.source.kind),
                    move |k: &InjectionSourceKind| {
                        icon(k.glyph())
                            .aria_hidden(true)
                            .size(13.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                ))
                .child(
                    text_bound(move || {
                        data.with(|p| match &p.source.url {
                            Some(u) => format!("{} · {u}", p.source.title),
                            None => p.source.title.clone(),
                        })
                    })
                    .named("injection-warning-source")
                    .line_clamp(1)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
                ),
        )
        .child(
            div()
                .named("injection-warning-passage")
                .padding(12.0)
                .radius(move || c.get().radius.lg)
                .background(move || c.get().inset)
                .child(
                    gui::text_bound(move || parts.with(|p| p.0.clone()))
                        .text_size(13.0)
                        .line_height(1.6)
                        .text_color(move || c.get().fg_muted)
                        .child(sr_text(|| "Injected text starts.".to_owned()))
                        .child(
                            text_bound(move || parts.with(|p| p.1.clone()))
                                .named("injection-warning-mark")
                                .padding_x(2.0)
                                .radius(3.0)
                                .border(1.0)
                                .border_color(move || c.get().status.amber.fg.opacity(0.6))
                                .background(move || c.get().status.amber.bg)
                                .text_color(move || c.get().fg),
                        )
                        .child(sr_text(|| "Injected text ends.".to_owned()))
                        .child(text_bound(move || parts.with(|p| p.2.clone()))),
                ),
        )
        .child(show(
            move || data.with(|p| p.hidden_as.is_some()),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(
                        icon(Icon::EyeOff)
                            .aria_hidden(true)
                            .size(13.0)
                            .text_color(move || c.get().status.amber.fg),
                    )
                    .child(
                        text_bound(move || {
                            data.with(|p| format!("Hidden from people as {}", p.hidden_as.clone().unwrap_or_default()))
                        })
                        .named("injection-warning-hidden")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| !p.asked.is_empty()),
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(
                        text("It asked the agent to")
                            .text_size(12.0)
                            .font_weight(500)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        div()
                            .role(Role::List)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .child(each(
                                move || data.with(|p| (0..p.asked.len()).collect::<Vec<_>>()),
                                |i| *i,
                                move |row| {
                                    let at = row.key();
                                    let done = move || data.with(|p| p.status == InjectionStatus::Allowed);
                                    div()
                                        .named("injection-warning-asked")
                                        .role(Role::ListItem)
                                        .display(Display::Flex)
                                        .gap(6.0)
                                        .child(
                                            text_bound(move || {
                                                data.with(|p| p.asked.get(at).cloned().unwrap_or_default())
                                            })
                                            .text_size(13.0)
                                            .line_through(move || !done())
                                            .text_color(move || c.get().fg_muted),
                                        )
                                        .child(sr_text(move || {
                                            if done() {
                                                ", allowed".to_owned()
                                            } else {
                                                ", not done".to_owned()
                                            }
                                        }))
                                },
                            )),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| p.outcome.is_some()),
            move || {
                text_bound(move || data.with(|p| format!("Instead: {}", p.outcome.clone().unwrap_or_default())))
                    .named("injection-warning-outcome")
                    .text_size(13.0)
                    .text_color(move || c.get().fg)
            },
        ))
        .child(show(
            move || data.with(|p| p.status == InjectionStatus::Paused),
            move || {
                let (s_allow, s_ignore) = (s_allow.clone(), s_ignore.clone());
                div()
                    .display(Display::Flex)
                    .gap(8.0)
                    .child(
                        button(ButtonVariant::Default, ButtonSize::Sm)
                            .named("injection-warning-ignore")
                            .child("Keep ignoring")
                            .disabled(move || answer.held())
                            .on_click(move |_| {
                                if !answer.take() {
                                    return;
                                }
                                if let Some(f) = now(&s_ignore).on_ignore {
                                    let _ = f.call(());
                                }
                            }),
                    )
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("injection-warning-allow")
                            .child("Allow once")
                            .disabled(move || answer.held())
                            .on_click(move |_| {
                                if !answer.take() {
                                    return;
                                }
                                if let Some(f) = now(&s_allow).on_allow {
                                    let _ = f.call(());
                                }
                            }),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| p.on_view_source.is_some() || p.on_report.is_some()),
            move || {
                let (s_view, s_report) = (s_view.clone(), s_report.clone());
                div()
                    .display(Display::Flex)
                    .gap(4.0)
                    .padding_top(4.0)
                    .border_top(1.0)
                    .border_color(move || c.get().border)
                    .child(show(
                        move || data.with(|p| p.on_view_source.is_some()),
                        move || {
                            let s_view = s_view.clone();
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .named("injection-warning-view-source")
                                .child(icon(Icon::ExternalLink).aria_hidden(true))
                                .child("View source")
                                .on_click(move |_| {
                                    if let Some(f) = now(&s_view).on_view_source {
                                        let _ = f.call(());
                                    }
                                })
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.on_report.is_some()),
                        move || {
                            let s_report = s_report.clone();
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .named("injection-warning-report")
                                .child("Report")
                                .on_click(move |_| {
                                    if let Some(f) = now(&s_report).on_report {
                                        let _ = f.call(());
                                    }
                                })
                        },
                    ))
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn splits_the_passage_around_the_injection() {
        assert_eq!(split("a b c", "b"), ("a ".into(), "b".into(), " c".into()));
        assert_eq!(split("a", "z"), ("a ".into(), "z".into(), String::new()));
    }
}
