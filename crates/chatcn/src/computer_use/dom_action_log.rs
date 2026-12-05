//! A readable log of what an agent clicked and typed, grouped by page, each element drawn like itself, with
//! selectors on demand and the whole run copied as plain numbered steps.

use gui::component::{
    each,
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{AriaCurrent, Bind, Callback, Computed, Element, Icon, Role, ScrollHandle, div, icon, text, text_bound};

use super::parts::{ActionKind, address, clock_text, col, glyph, host_of, row, site_letter};
use crate::hooks::use_copy;
use crate::research::research_progress::follow;
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// What kind of element an action touched: it is drawn like itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DomRole {
    /// A button, drawn as a small button.
    #[default]
    Button,
    /// A text field, drawn as a field.
    Field,
    /// A link, underlined.
    Link,
    /// A select, drawn with its chevron.
    Select,
    /// A key, drawn as a key cap.
    Key,
    /// Anything else, as text.
    Text,
}

/// The element an action touched.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct DomTarget {
    /// Its accessible name.
    pub label: String,
    /// What kind of element.
    pub role: DomRole,
}

impl DomTarget {
    /// A target `label` of `role`.
    #[must_use]
    pub fn new(label: impl Into<String>, role: DomRole) -> Self {
        Self {
            label: label.into(),
            role,
        }
    }
}

/// Where an action stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DomStatus {
    /// Done.
    #[default]
    Done,
    /// Under way.
    Running,
    /// It failed.
    Failed,
    /// Passed over.
    Skipped,
}

/// One action in the log.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct DomAction {
    /// Stable id.
    pub id: String,
    /// What kind of action.
    pub kind: ActionKind,
    /// The element it touched.
    pub target: Option<DomTarget>,
    /// What it typed or picked.
    pub value: Option<String>,
    /// The address (a navigation's destination starts a page group).
    pub url: Option<String>,
    /// The selector it used.
    pub selector: Option<String>,
    /// When, milliseconds from the run's start.
    pub at_ms: Option<u64>,
    /// Where it stands.
    pub status: DomStatus,
    /// What went wrong.
    pub error: Option<String>,
    /// The filmstrip frame it matches.
    pub frame: Option<usize>,
}

impl DomAction {
    /// An action `id` of `kind` on `target`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: ActionKind, target: Option<DomTarget>) -> Self {
        Self {
            id: id.into(),
            kind,
            target,
            ..Self::default()
        }
    }

    /// A navigation `id` to `url`.
    #[must_use]
    pub fn navigate(id: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind: ActionKind::Navigate,
            url: Some(url.into()),
            ..Self::default()
        }
    }

    /// The step as plain words (`Type "trail runner" in Search`).
    #[must_use]
    pub fn sentence(&self) -> String {
        let mut s = self.kind.verb().to_owned();
        if self.kind == ActionKind::Navigate {
            if let Some(url) = &self.url {
                s.push(' ');
                s.push_str(url);
            }
            return s;
        }
        if let Some(v) = &self.value {
            s.push_str(&format!(" \"{v}\""));
        }
        if let Some(t) = &self.target {
            if self.value.is_some() {
                s.push_str(" in");
            }
            s.push(' ');
            s.push_str(&t.label);
        }
        match self.status {
            DomStatus::Skipped => s.push_str(" (skipped)"),
            DomStatus::Failed => match &self.error {
                Some(e) => s.push_str(&format!(" (failed: {e})")),
                None => s.push_str(" (failed)"),
            },
            DomStatus::Done | DomStatus::Running => {}
        }
        s
    }
}

/// The run as plain numbered steps, one per line.
#[must_use]
pub fn steps_text(actions: &[DomAction]) -> String {
    actions
        .iter()
        .enumerate()
        .map(|(i, a)| format!("{}. {}", i.saturating_add(1), a.sentence()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A line of the log: a page group's head or an action.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Line {
    Page {
        key: String,
        url: String,
        at_ms: Option<u64>,
    },
    Action {
        action: DomAction,
        start: Option<u64>,
    },
}

impl Line {
    fn key(&self) -> String {
        match self {
            Self::Page { key, .. } => key.clone(),
            Self::Action { action, .. } => action.id.clone(),
        }
    }
}

/// Group the actions: each navigation, and the first action on a new host, starts a page.
fn lines(actions: &[DomAction]) -> Vec<Line> {
    let mut out = Vec::new();
    let mut host: Option<String> = None;
    let mut start: Option<u64> = None;
    for a in actions {
        let new_page = match (&a.url, a.kind) {
            (Some(url), ActionKind::Navigate) => Some(url.clone()),
            (Some(url), _) if host.as_deref() != Some(host_of(url).as_str()) => Some(url.clone()),
            _ => None,
        };
        if let Some(url) = new_page {
            host = Some(host_of(&url));
            start = a.at_ms;
            out.push(Line::Page {
                key: format!("page:{}", a.id),
                url,
                at_ms: a.at_ms,
            });
            // A navigation is its page's header; one that failed also gets its row, to say why.
            if a.kind == ActionKind::Navigate && a.status != DomStatus::Failed {
                continue;
            }
        }
        out.push(Line::Action {
            action: a.clone(),
            start,
        });
    }
    out
}

/// The log's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DomActionLogProps {
    /// The actions, in order.
    pub actions: Vec<DomAction>,
    /// The highlighted action.
    pub active_id: Option<String>,
    /// Scroll beyond this height, sticking to the newest while at the bottom.
    pub max_height: Option<f32>,
    /// Waiting for the first action.
    pub loading: bool,
    /// The heading.
    pub title: String,
    /// Shows frame links: hears the frame and the action's id.
    pub on_open_frame: Option<Callback<(usize, String)>>,
}

impl Default for DomActionLogProps {
    fn default() -> Self {
        Self {
            actions: Vec::new(),
            active_id: None,
            max_height: None,
            loading: false,
            title: "Actions".to_owned(),
            on_open_frame: None,
        }
    }
}

impl DomActionLogProps {
    setters!(
        actions: Vec<DomAction>,
        active_id: Option<String>,
        max_height: Option<f32>,
        loading: bool,
        title: String
    );

    /// Show frame links and hear them.
    #[must_use]
    pub fn on_open_frame(mut self, f: impl Fn(usize, String) + 'static) -> Self {
        self.on_open_frame = Some(Callback::new(move |(frame, id)| f(frame, id)));
        self
    }
}

/// A builder for the log.
#[must_use]
pub struct DomActionLog {
    props: Value<DomActionLogProps>,
    show_selectors: Bind<bool>,
}

/// The action log.
pub fn dom_action_log<M>(props: impl IntoValue<DomActionLogProps, M>) -> DomActionLog {
    DomActionLog {
        props: props.into_value(),
        show_selectors: Bind::default().with_default(false),
    }
}

impl DomActionLog {
    bind_setters!(
        show_selectors: bool,
        show_selectors_model,
        show_selectors,
        default_show_selectors,
        on_show_selectors_change
    );
}

impl IntoElement for DomActionLog {
    fn into_element(self) -> Element {
        let Self { props, show_selectors } = self;
        component(move || {
            let c = use_chatcn();
            let live = props.clone();
            let data = Computed::new(move || read(&props));
            let selectors = use_model(show_selectors);
            let copier = use_copy();
            let scroll = ScrollHandle::new();
            // Keep the log on its newest line while the reader sits at the bottom.
            follow(scroll);
            let rows = Computed::new(move || data.with(|p| lines(&p.actions)));
            let failed = move || data.with(|p| p.actions.iter().filter(|a| a.status == DomStatus::Failed).count());
            col(0.0)
                .named("dom-action-log")
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || Some(c.get().border))
                .background(move || Some(c.get().card))
                .text_color(move || c.get().fg)
                .text_size(13.0)
                .overflow(Overflow::Hidden)
                .child(
                    row(10.0)
                        .padding_x(16.0)
                        .height(48.0)
                        .border_bottom(1.0)
                        .border_color(move || Some(c.get().border))
                        .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                        .child(
                            row(0.0)
                                .flex_grow(1.0)
                                .child(
                                    text_bound(move || data.with(|p| p.actions.len().to_string()))
                                        .text_color(move || c.get().fg_subtle),
                                )
                                .child(
                                    text_bound(move || match failed() {
                                        0 => String::new(),
                                        n => format!(" · {n} failed"),
                                    })
                                    .named("dom-action-log-failed")
                                    .text_color(move || c.get().status.red.fg),
                                ),
                        )
                        .child(
                            shadcn::switch()
                                .checked(move || selectors.get().unwrap_or(false))
                                .on_change(Callback::new(move |on: bool| selectors.set(on)))
                                .class(|d| d.named("dom-action-log-selectors").aria_label("Selectors")),
                        )
                        .child(text("Selectors").text_color(move || c.get().fg_muted))
                        .child(
                            div()
                                .named("dom-action-log-copy")
                                .role(Role::Button)
                                .focusable()
                                .aria_label(move || if copier.copied() { "Copied steps" } else { "Copy steps" })
                                .unavailable(move || data.with(|p| p.actions.is_empty()))
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center)
                                .size(26.0)
                                .radius(move || c.get().radius.md)
                                .icon_size(14.0)
                                .text_color(move || c.get().fg_muted)
                                .hit_slop(Edges::all(9.0))
                                .on_click(move |_| {
                                    let words = gui::untrack(|| data.with(|p| steps_text(&p.actions)));
                                    if !words.is_empty() {
                                        copier.copy(words);
                                    }
                                })
                                .child(gui::component::dynamic_view(
                                    move || copier.copied(),
                                    |done| icon(if *done { Icon::Check } else { Icon::Copy }),
                                )),
                        ),
                )
                .child(show(
                    move || data.with(|p| p.actions.is_empty()),
                    move || {
                        row(8.0)
                            .named("dom-action-log-empty")
                            .role(Role::Status)
                            .padding(16.0)
                            .text_color(move || c.get().fg_muted)
                            .child(show(
                                move || data.with(|p| p.loading),
                                || glyph(Icon::LoaderCircle, 14.0),
                            ))
                            .child(text_bound(move || {
                                if data.with(|p| p.loading) {
                                    "Waiting for the first action…".to_owned()
                                } else {
                                    "No actions yet. Each click, keystroke and page load is listed here as it happens."
                                        .to_owned()
                                }
                            }))
                    },
                ))
                .child(
                    col(0.0)
                        .named("dom-action-log-list")
                        .role(Role::List)
                        .aria_label(move || data.with(|p| p.title.clone()))
                        .track_scroll(&scroll)
                        .max_height(move || data.with(|p| p.max_height).map_or(Length::Auto, Length::Px))
                        .overflow_y(move || {
                            if data.with(|p| p.max_height.is_some()) {
                                Overflow::Scroll
                            } else {
                                Overflow::Visible
                            }
                        })
                        .child(each(
                            move || rows.get(),
                            Line::key,
                            move |item| {
                                let live = live.clone();
                                gui::component::dynamic_view(
                                    move || item.with_item(|l| matches!(l, Line::Page { .. })),
                                    move |page| {
                                        if *page {
                                            page_head(c, item)
                                        } else {
                                            action_row(c, data, item, selectors, live.clone())
                                        }
                                    },
                                )
                            },
                        )),
                )
        })
        .into_element()
    }
}

fn page_head(c: ChatcnHandle, item: gui::component::Row<Line, String>) -> gui::Div {
    let url = move || {
        item.with_item(|l| match l {
            Line::Page { url, .. } => url.clone(),
            Line::Action { .. } => String::new(),
        })
    };
    row(8.0)
        .named("dom-action-log-page")
        .role(Role::Heading)
        .aria_level(3_usize)
        .padding_x(16.0)
        .height(38.0)
        .margin_top(move || Length::Px(if item.index() == 0 { 0.0 } else { 6.0 }))
        .border_top(move || if item.index() == 0 { 0.0 } else { 1.0 })
        .border_color(move || Some(c.get().border))
        .background(move || Some(c.get().bg_subtle))
        .child(site_letter(c, move || host_of(&url())))
        .child(div().flex_grow(1.0).min_width(0.0).child(address(c, url)))
        .child(
            text("0:00")
                .text_size(12.0)
                .tabular_nums(true)
                .text_color(move || c.get().fg_subtle),
        )
}

/// The touched element, drawn like itself.
fn target_chip(c: ChatcnHandle, t: &DomTarget) -> gui::Div {
    let label = t.label.clone();
    let base = row(4.0).text_size(11.0).font_weight(500).nowrap(true);
    match t.role {
        DomRole::Button => base
            .padding_x(5.0)
            .height(18.0)
            .radius(4.0)
            .border(1.0)
            .border_color(move || Some(c.get().border_strong))
            .child(text(label)),
        DomRole::Field => base
            .padding_x(5.0)
            .height(18.0)
            .radius(3.0)
            .border(1.0)
            .border_color(move || Some(c.get().border))
            .text_color(move || c.get().fg_muted)
            .child(text(label)),
        DomRole::Select => base
            .padding_x(5.0)
            .height(18.0)
            .radius(4.0)
            .border(1.0)
            .border_color(move || Some(c.get().border_strong))
            .icon_size(10.0)
            .child(text(label))
            .child(icon(Icon::ChevronDown)),
        DomRole::Key => base
            .padding_x(5.0)
            .height(18.0)
            .radius(4.0)
            .background(move || Some(c.get().fill))
            .font_family(move || c.mono())
            .child(text(label)),
        DomRole::Link => base.child(text(label).underline(true)),
        DomRole::Text => base.child(text(label)),
    }
}

fn action_row(
    c: ChatcnHandle,
    data: Computed<DomActionLogProps>,
    item: gui::component::Row<Line, String>,
    selectors: gui::component::once::UseModel<bool>,
    live: Value<DomActionLogProps>,
) -> gui::Div {
    let action = Computed::new(move || {
        item.with_item(|l| match l {
            Line::Action { action, start } => Some((action.clone(), *start)),
            Line::Page { .. } => None,
        })
    });
    let a = move || action.with(|a| a.as_ref().map(|(a, _)| a.clone())).unwrap_or_default();
    let status = move || action.with(|x| x.as_ref().map(|(a, _)| a.status)).unwrap_or_default();
    let id = item.key();
    let active = move || data.with(|p| p.active_id.as_deref() == Some(id.as_str()));
    let active_bg = active.clone();
    let active_cur = active;
    let selector = move || action.with(|x| x.as_ref().and_then(|(a, _)| a.selector.clone()));
    let frame = move || action.with(|x| x.as_ref().and_then(|(a, _)| a.frame));
    let copier = use_copy();
    col(4.0)
        .named("dom-action-log-action")
        .role(Role::ListItem)
        .aria_current(move || active_cur().then_some(AriaCurrent::Step))
        .aria_label(move || {
            let x = a();
            match x.status {
                DomStatus::Running => format!("Running: {}", x.sentence()),
                DomStatus::Failed => format!("Failed: {}", x.sentence()),
                _ => x.sentence(),
            }
        })
        .padding_x(16.0)
        .padding_y(8.0)
        .background(move || active_bg().then(|| c.get().fill))
        .transition(Properties::BACKGROUND)
        .duration_ms(motion::FAST * 1000.0)
        .animation(motion::fade_in(motion::FAST))
        .child(
            row(8.0)
                .child(
                    div()
                        .text_color(move || match status() {
                            DomStatus::Failed => c.get().status.red.fg,
                            _ => c.get().fg_subtle,
                        })
                        .child(gui::component::dynamic_view(
                            move || (status(), a().kind),
                            |(st, kind)| match st {
                                DomStatus::Failed => glyph(Icon::CircleX, 13.0).aria_hidden(false).aria_label("Failed"),
                                DomStatus::Running => {
                                    glyph(Icon::LoaderCircle, 13.0).aria_hidden(false).aria_label("Running")
                                }
                                _ => glyph(kind.glyph(), 13.0),
                            },
                        )),
                )
                .child(
                    row(5.0)
                        .flex_grow(1.0)
                        .flex_wrap(true)
                        .child(text_bound(move || a().kind.verb().to_owned()).text_color(move || c.get().fg_muted))
                        .child(show(
                            move || a().value.is_some(),
                            move || {
                                row(5.0)
                                    .child(
                                        text_bound(move || format!("\"{}\"", a().value.unwrap_or_default()))
                                            .font_family(move || c.mono()),
                                    )
                                    .child(show(
                                        move || a().target.is_some(),
                                        move || text("in").text_color(move || c.get().fg_muted),
                                    ))
                            },
                        ))
                        .child(gui::component::dynamic_view(
                            move || a().target,
                            move |t| match t {
                                Some(t) => target_chip(c, t),
                                None => div(),
                            },
                        ))
                        .child(show(
                            move || status() == DomStatus::Skipped,
                            move || text("Skipped").text_size(11.0).text_color(move || c.get().fg_subtle),
                        )),
                )
                .child(show(
                    move || frame().is_some() && data.with(|p| p.on_open_frame.is_some()),
                    move || {
                        let live = live.clone();
                        text_bound(move || format!("Frame {}", frame().map_or(0, |f| f.saturating_add(1))))
                            .named("dom-action-log-frame")
                            .role(Role::Link)
                            .focusable()
                            .text_size(11.0)
                            .underline(true)
                            .text_color(move || c.get().fg_muted)
                            .on_click(move |_| {
                                let f = gui::untrack(|| read(&live).on_open_frame);
                                let target = gui::untrack(|| {
                                    frame().zip(action.with(|x| x.as_ref().map(|(a, _)| a.id.clone())))
                                });
                                if let (Some(f), Some((frame, id))) = (f, target) {
                                    f.call((frame, id));
                                }
                            })
                    },
                ))
                .child(
                    text_bound(move || {
                        action
                            .with(|x| {
                                x.as_ref()
                                    .and_then(|(a, start)| a.at_ms.map(|at| at.saturating_sub(start.unwrap_or(0))))
                            })
                            .map(clock_text)
                            .unwrap_or_default()
                    })
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(show(
            move || status() == DomStatus::Failed && a().error.is_some(),
            move || {
                text_bound(move || a().error.unwrap_or_default())
                    .named("dom-action-log-error")
                    .padding_left(21.0)
                    .text_size(12.0)
                    .text_color(move || c.get().status.red.fg)
            },
        ))
        .child(show(
            move || selectors.get().unwrap_or(false) && selector().is_some(),
            move || {
                row(6.0)
                    .named("dom-action-log-selector")
                    .padding_left(21.0)
                    .child(
                        text_bound(move || selector().unwrap_or_default())
                            .font_family(move || c.mono())
                            .text_size(11.0)
                            .truncate(true)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        div()
                            .named("dom-action-log-selector-copy")
                            .role(Role::Button)
                            .focusable()
                            .aria_label(move || {
                                if copier.copied() {
                                    "Copied selector"
                                } else {
                                    "Copy selector"
                                }
                            })
                            .icon_size(12.0)
                            .hit_slop(Edges::all(10.0))
                            .text_color(move || c.get().fg_subtle)
                            .on_click(move |_| {
                                if let Some(s) = gui::untrack(selector) {
                                    copier.copy(s);
                                }
                            })
                            .child(gui::component::dynamic_view(
                                move || copier.copied(),
                                |done| icon(if *done { Icon::Check } else { Icon::Copy }),
                            )),
                    )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_start_a_page_at_each_navigation_and_new_host() {
        let actions = vec![
            DomAction::navigate("n1", "https://shop.example/"),
            DomAction::new("a1", ActionKind::Click, Some(DomTarget::new("Search", DomRole::Field))),
            DomAction {
                url: Some("https://ledger.example/login".to_owned()),
                ..DomAction::new("a2", ActionKind::Type, Some(DomTarget::new("Email", DomRole::Field)))
            },
        ];
        let keys: Vec<String> = lines(&actions).iter().map(Line::key).collect();
        assert_eq!(keys, ["page:n1", "a1", "page:a2", "a2"]);
    }

    #[test]
    fn a_failed_navigation_keeps_a_row_for_its_error() {
        let actions = vec![DomAction {
            status: DomStatus::Failed,
            error: Some("The page did not load.".to_owned()),
            ..DomAction::navigate("n1", "https://shop.example/")
        }];
        let keys: Vec<String> = lines(&actions).iter().map(Line::key).collect();
        assert_eq!(keys, ["page:n1", "n1"]);
    }

    #[test]
    fn steps_text_numbers_every_step_in_plain_words() {
        let actions = vec![
            DomAction::navigate("n1", "https://shop.example/"),
            DomAction {
                value: Some("trail".to_owned()),
                ..DomAction::new("a1", ActionKind::Type, Some(DomTarget::new("Search", DomRole::Field)))
            },
            DomAction {
                status: DomStatus::Skipped,
                ..DomAction::new(
                    "a2",
                    ActionKind::Click,
                    Some(DomTarget::new("Password", DomRole::Field)),
                )
            },
        ];
        assert_eq!(
            steps_text(&actions),
            "1. Go to https://shop.example/\n2. Type \"trail\" in Search\n3. Click Password (skipped)"
        );
    }
}
