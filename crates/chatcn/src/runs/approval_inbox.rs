//! Approval inbox: every pending approval across runs in one list. Allow or deny one, or select several and act
//! on them together; filter by run or by tool (the filters build themselves from the approvals); expand a row to
//! read why the agent asks and the exact tool input, and type a note for a denial.
//!
//! Keys on a focused row: A allows, D denies, X selects, Enter expands (Space on its checkbox selects). Select all
//! reports mixed when some rows are selected. A handled row folds over 160 ms and then reports (with the keyboard
//! it leaves at once), and focus moves to the next row; remove it from `approvals` in your handler. The batch
//! actions swap in for the filters with a 150 ms fade from 0.97; details open over 200 ms.

use std::time::Duration;

use ::primitives::checkbox::CheckedState;
use gui::clock;
use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Callback, Computed, Div, Element, FocusHandle, Icon, Key, NamedKey, Role, Signal, TextField, div, icon, text,
    text_bound, text_input,
};

use crate::Json;
use crate::motion;
use crate::primitives::menu::{menu, menu_content, menu_radio_item, menu_trigger};
use crate::runs::parts::{Tone, act, key_cap};
use crate::theme::{ChatcnHandle, use_chatcn};

/// How long an approval lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ApprovalScope {
    /// This call only.
    #[default]
    Once,
    /// This tool from now on.
    Always,
}

/// One pending approval.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct PendingApproval {
    /// Its id.
    pub id: String,
    /// The run asking.
    pub run_id: String,
    /// The run's title.
    pub run_title: String,
    /// The tool: `run_command`.
    pub tool: String,
    /// What it wants to do: Run.
    pub title: String,
    /// On what, set in mono: `pnpm db:migrate --env preview`.
    pub detail: Option<String>,
    /// Why it asks.
    pub reason: Option<String>,
    /// The exact tool input.
    pub input: Option<Json>,
    /// How long ago it asked: "2 m".
    pub requested: Option<String>,
    /// Its glyph; a terminal by default.
    pub icon: Option<Icon>,
}

impl PendingApproval {
    setters!(
        detail: Option<String>,
        reason: Option<String>,
        input: Option<Json>,
        requested: Option<String>,
        icon: Option<Icon>,
    );

    /// Approval `id`: run `run_id` ("`run_title`") wants `tool` to `title`.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        run_id: impl Into<String>,
        run_title: impl Into<String>,
        tool: impl Into<String>,
        title: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            run_id: run_id.into(),
            run_title: run_title.into(),
            tool: tool.into(),
            title: title.into(),
            ..Self::default()
        }
    }
}

/// What the inbox lists.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ApprovalInboxProps {
    /// The pending approvals.
    pub approvals: Vec<PendingApproval>,
    /// The heading: Approvals.
    pub title: String,
    /// The key hints under the list.
    pub show_shortcuts: bool,
}

impl Default for ApprovalInboxProps {
    fn default() -> Self {
        Self {
            approvals: Vec::new(),
            title: "Approvals".to_owned(),
            show_shortcuts: true,
        }
    }
}

impl ApprovalInboxProps {
    setters!(approvals: Vec<PendingApproval>, title: String, show_shortcuts: bool);

    /// An inbox of `approvals`.
    #[must_use]
    pub fn new(approvals: Vec<PendingApproval>) -> Self {
        Self {
            approvals,
            ..Self::default()
        }
    }
}

/// Hears allowed ids and their scope.
type OnApprove = Callback<(Vec<String>, ApprovalScope)>;
/// Hears denied ids and the note.
type OnDeny = Callback<(Vec<String>, Option<String>)>;

/// An approval inbox being built.
#[must_use]
pub struct ApprovalInbox {
    props: gui::value::Value<ApprovalInboxProps>,
    on_approve: Option<OnApprove>,
    on_deny: Option<OnDeny>,
}

/// An inbox showing `props` (a value, or a closure that reads the approvals).
pub fn approval_inbox<M>(props: impl IntoValue<ApprovalInboxProps, M>) -> ApprovalInbox {
    ApprovalInbox {
        props: props.into_value(),
        on_approve: None,
        on_deny: None,
    }
}

impl ApprovalInbox {
    /// Hears approvals allowed: their ids and for how long.
    pub fn on_approve(mut self, f: impl Fn(Vec<String>, ApprovalScope) + 'static) -> Self {
        self.on_approve = Some(Callback::new(move |(ids, scope)| f(ids, scope)));
        self
    }

    /// Hears approvals denied: their ids and the note typed in an expanded row.
    pub fn on_deny(mut self, f: impl Fn(Vec<String>, Option<String>) + 'static) -> Self {
        self.on_deny = Some(Callback::new(move |(ids, note)| f(ids, note)));
        self
    }
}

/// How long a handled row folds.
const FOLD: Duration = Duration::from_millis(160);

/// What was done to rows.
#[derive(Clone, Debug, PartialEq)]
enum Verdict {
    Allow(ApprovalScope),
    Deny(Option<String>),
}

/// The inbox's state behind its rows. `Copy`.
#[derive(Clone, Copy)]
struct Inbox {
    data: Computed<ApprovalInboxProps>,
    shown: Computed<Vec<PendingApproval>>,
    selected: Signal<Vec<String>>,
    expanded: Signal<Vec<String>>,
    /// Ids handled here: folded, and reported (or about to be) once. An id leaves only when it leaves the
    /// approvals, so a request still pending after its report is never reported again.
    handled: Signal<Vec<String>>,
    want: Signal<Option<String>>,
    run_filter: Signal<String>,
    tool_filter: Signal<String>,
    approve: Signal<Option<OnApprove>>,
    deny: Signal<Option<OnDeny>>,
    scope: gui::Scope,
}

impl Inbox {
    /// The ids of the rows shown and not handled, in order (tracked).
    fn live(self) -> Vec<String> {
        self.handled.with(|h| {
            self.shown
                .with(|v| v.iter().filter(|a| !h.contains(&a.id)).map(|a| a.id.clone()).collect())
        })
    }

    fn ids(self) -> Vec<String> {
        gui::untrack(move || self.live())
    }

    fn toggle(self, id: &str) {
        self.selected.update(|s| {
            if let Some(at) = s.iter().position(|k| k == id) {
                s.remove(at);
            } else {
                s.push(id.to_owned());
            }
        });
    }

    fn toggle_all(self) {
        let ids = self.ids();
        let all = self.selected.with_untracked(|s| ids.iter().all(|i| s.contains(i)));
        self.selected.set(if all { Vec::new() } else { ids });
    }

    fn expand(self, id: &str) {
        self.expanded.update(|e| {
            if let Some(at) = e.iter().position(|k| k == id) {
                e.remove(at);
            } else {
                e.push(id.to_owned());
            }
        });
    }

    /// Handle `ids`: they fold (at once from the keyboard), then the handler hears them; focus goes to the row
    /// after the last.
    fn handle(self, ids: Vec<String>, verdict: Verdict, by_key: bool) {
        let ids: Vec<String> = ids
            .into_iter()
            .filter(|i| !self.handled.with_untracked(|f| f.contains(i)))
            .collect();
        if ids.is_empty() {
            return;
        }
        let order = self.ids();
        let after = order
            .iter()
            .rposition(|k| ids.contains(k))
            .and_then(|last| order.iter().skip(last).find(|k| !ids.contains(k)))
            .or_else(|| order.iter().rev().find(|k| !ids.contains(k)))
            .cloned();
        self.want.set(after);
        self.selected.update(|s| s.retain(|k| !ids.contains(k)));
        self.handled.update(|f| f.extend(ids.iter().cloned()));
        let report = move || {
            // A request withdrawn while its row folded is not answered.
            let ids: Vec<String> = self.data.with_untracked(|p| {
                ids.iter()
                    .filter(|i| p.approvals.iter().any(|a| a.id == **i))
                    .cloned()
                    .collect()
            });
            if ids.is_empty() {
                return;
            }
            match verdict.clone() {
                Verdict::Allow(scope) => {
                    if let Some(f) = self.approve.get_untracked() {
                        let _ = f.call((ids, scope));
                    }
                }
                Verdict::Deny(note) => {
                    if let Some(f) = self.deny.get_untracked() {
                        let _ = f.call((ids, note));
                    }
                }
            }
        };
        if by_key || motion::reduced() || !self.scope.is_alive() {
            report();
        } else {
            let _ = self.scope.run(|| clock::after(FOLD, report));
        }
    }
}

impl IntoElement for ApprovalInbox {
    fn into_element(self) -> Element {
        let Self {
            props,
            on_approve,
            on_deny,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let run_filter = Signal::new(String::new());
            let tool_filter = Signal::new(String::new());
            let shown = Computed::new(move || {
                let (run, tool) = (run_filter.get(), tool_filter.get());
                data.with(|p| {
                    p.approvals
                        .iter()
                        .filter(|a| (run.is_empty() || a.run_id == run) && (tool.is_empty() || a.tool == tool))
                        .cloned()
                        .collect::<Vec<_>>()
                })
            });
            let inbox = Inbox {
                data,
                shown,
                selected: Signal::new(Vec::new()),
                expanded: Signal::new(Vec::new()),
                handled: Signal::new(Vec::new()),
                want: Signal::new(None),
                run_filter,
                tool_filter,
                approve: Signal::new(on_approve),
                deny: Signal::new(on_deny),
                scope: gui::Scope::new(),
            };
            // A selection only names rows still listed.
            let _prune = gui::watch(
                move || inbox.live(),
                move |ids, _| inbox.selected.update(|s| s.retain(|k| ids.contains(k))),
            );
            // A filter naming a run (or tool) no approval names any more falls back to all.
            for runs in [true, false] {
                let value = if runs { run_filter } else { tool_filter };
                let _gone = gui::watch(
                    move || filter_options(inbox, runs),
                    move |options, _| {
                        let v = value.get_untracked();
                        if !v.is_empty() && !options.iter().any(|(k, _)| *k == v) {
                            value.set(String::new());
                        }
                    },
                );
            }
            // A handled id is forgotten only once the app removes its request.
            let _forget = gui::watch(
                move || data.with(|p| p.approvals.iter().map(|a| a.id.clone()).collect::<Vec<_>>()),
                move |ids, _| {
                    if inbox.handled.with_untracked(|h| h.iter().any(|k| !ids.contains(k))) {
                        inbox.handled.update(|h| h.retain(|k| ids.contains(k)));
                    }
                },
            );
            let empty = move || data.with(|p| p.approvals.is_empty());
            div()
                .named("approval-inbox")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| p.title.clone())))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .radius(move || c.get().radius.lg)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .overflow(Overflow::Hidden)
                .child(header(c, inbox))
                .child(show(empty, move || empty_state(c)).or_else(move || {
                    div()
                        .named("approval-inbox-list")
                        .role(Role::List)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .child(each(
                            move || shown.get().into_iter().map(Listed).collect::<Vec<_>>(),
                            |a: &Listed| a.0.id.clone(),
                            move |row| once::component(move || approval_row(c, inbox, row)).into_element(),
                        ))
                }))
                .child(show(
                    move || data.with(|p| p.show_shortcuts) && !empty(),
                    move || shortcuts(c),
                ))
        })
        .into_element()
    }
}

/// An approval as a row holds it (its input is JSON, compared as a value).
#[derive(Clone, Debug, PartialEq)]
struct Listed(PendingApproval);

impl Eq for Listed {}

/// Select all, the title and the count; the filters, or the batch actions while rows are selected.
fn header(c: ChatcnHandle, inbox: Inbox) -> Div {
    let all_state = move || {
        let ids = inbox.live();
        let n = inbox.selected.with(|s| ids.iter().filter(|i| s.contains(i)).count());
        if n == 0 || ids.is_empty() {
            CheckedState::Unchecked
        } else if n == ids.len() {
            CheckedState::Checked
        } else {
            CheckedState::Indeterminate
        }
    };
    let count = move || inbox.data.with(|p| p.approvals.len());
    let picked = move || inbox.selected.with(Vec::len);
    div()
        .named("approval-inbox-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .height(48.0)
        .padding_x(12.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            shadcn::checkbox()
                .checked(all_state)
                .on_change(move |_: bool| inbox.toggle_all())
                .class(|d| d.named("approval-inbox-select-all").aria_label("Select all")),
        )
        .child(
            text_bound(move || inbox.data.with(|p| p.title.clone()))
                .role(Role::Heading)
                .text_size(14.0)
                .font_weight(500),
        )
        .child(
            text_bound(move || format!("{} waiting", count()))
                .named("approval-inbox-count")
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle),
        )
        .child(div().flex_grow(1.0))
        .child(
            show(
                move || picked() > 0,
                move || {
                    div()
                        .named("approval-inbox-batch")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .animation(batch_in())
                        .child(
                            text_bound(move || format!("{} selected", picked()))
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                        )
                        .child(
                            act(c, "approval-inbox-deny-selected", Tone::Quiet, || false)
                                .child(text("Deny"))
                                .on_click(move |_| {
                                    inbox.handle(inbox.selected.get_untracked(), Verdict::Deny(None), false);
                                }),
                        )
                        .child(
                            act(c, "approval-inbox-allow-selected", Tone::Solid, || false)
                                .child(text("Allow"))
                                .on_click(move |_| {
                                    inbox.handle(
                                        inbox.selected.get_untracked(),
                                        Verdict::Allow(ApprovalScope::Once),
                                        false,
                                    );
                                }),
                        )
                },
            )
            .or_else(move || {
                div()
                    .named("approval-inbox-filters")
                    .display(Display::Flex)
                    .gap(4.0)
                    .animation(batch_in())
                    .child(gui::component::dynamic_view(
                        move || filter_options(inbox, true),
                        move |o: &Vec<(String, String)>| filter(c, inbox, true, o.clone()),
                    ))
                    .child(gui::component::dynamic_view(
                        move || filter_options(inbox, false),
                        move |o: &Vec<(String, String)>| filter(c, inbox, false, o.clone()),
                    ))
            }),
        )
}

/// The batch actions and the filters swap in with a 150 ms fade from 0.97.
fn batch_in() -> gui::Animation {
    use gui::motion::{Keyframe, Pose};
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.scale(Some(motion::PRESS_SCALE))
    };
    gui::Animation::new(vec![Keyframe::new(0.0, from)], motion::FAST, motion::EASE_OUT)
}

/// The runs (or the tools) the approvals name now, as (value, label), in first-seen order.
fn filter_options(inbox: Inbox, runs: bool) -> Vec<(String, String)> {
    inbox.data.with(|p| {
        let mut seen: Vec<(String, String)> = Vec::new();
        for a in &p.approvals {
            let (k, l) = if runs {
                (a.run_id.clone(), a.run_title.clone())
            } else {
                (a.tool.clone(), a.tool.clone())
            };
            if !seen.iter().any(|(s, _)| *s == k) {
                seen.push((k, l));
            }
        }
        seen
    })
}

/// A filter menu over `options`, the runs (or the tools) the approvals name.
fn filter(c: ChatcnHandle, inbox: Inbox, runs: bool, options: Vec<(String, String)>) -> Div {
    let value = if runs { inbox.run_filter } else { inbox.tool_filter };
    let all = if runs { "All runs" } else { "All tools" };
    let label_of = {
        let options = options.clone();
        move || {
            let v = value.get();
            options
                .iter()
                .find(|(k, _)| *k == v)
                .map_or_else(|| all.to_owned(), |(_, l)| l.clone())
        }
    };
    let i = Interaction::new();
    let trigger = div()
        .named(if runs {
            "approval-inbox-run-filter"
        } else {
            "approval-inbox-tool-filter"
        })
        .interaction(i)
        .focusable()
        .role(Role::Button)
        .aria_label(if runs { "Filter by run" } else { "Filter by tool" })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .height(28.0)
        .padding_x(8.0)
        .radius(move || c.get().radius.sm)
        .text_size(12.0)
        .font_weight(500)
        .icon_size(12.0)
        .cursor(Cursor::Pointer)
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .child(text_bound(label_of))
        .child(icon(Icon::ChevronDown));
    let mut rows = vec![menu_radio_item(all, "", false)];
    rows.extend(options.iter().map(|(k, l)| menu_radio_item(l, k, false)));
    div().child(
        menu().child(menu_trigger(trigger)).child(
            menu_content()
                .align(gui::SideAlign::End)
                .child(shadcn::dropdown_menu_radio_group().model(value).children(rows)),
        ),
    )
}

/// One approval: its checkbox, glyph, title and detail; run, tool and age; expand, Deny and Allow; the details.
fn approval_row(c: ChatcnHandle, inbox: Inbox, row: gui::component::Row<Listed, String>) -> Div {
    let key = Signal::new(row.key());
    let item = move || row.with_item(|a| a.0.clone());
    let selected = move || key.with_untracked(|k| inbox.selected.with(|s| s.contains(k)));
    let open = move || key.with_untracked(|k| inbox.expanded.with(|s| s.contains(k)));
    let folding = move || key.with_untracked(|k| inbox.handled.with(|s| s.contains(k)));
    let focus = FocusHandle::new();
    let wanted = move || key.with_untracked(|k| inbox.want.with(|w| w.as_deref() == Some(k.as_str())));
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            inbox.want.set(None);
        }
    });
    let note = TextField::new("");
    let note_now = move || Some(note.text()).filter(|t| !t.trim().is_empty());
    let i = Interaction::new();
    let own = move || vec![key.get_untracked()];
    let meta_sep = move || text(" \u{b7} ").text_color(move || c.get().fg_faint);
    div()
        .named("approval-inbox-row")
        .role(Role::ListItem)
        .interaction(i)
        .track_focus(focus)
        .focusable()
        .aria_label(move || {
            let a = item();
            Some(format!(
                "{} {}, {}, {}",
                a.title,
                a.detail.unwrap_or_default(),
                a.run_title,
                a.tool
            ))
        })
        .aria_expanded(move || Some(open()))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .overflow(Overflow::Hidden)
        .max_height(move || {
            if folding() && !motion::reduced() {
                Length::Px(0.0)
            } else {
                Length::Auto
            }
        })
        .opacity(move || if folding() { 0.0 } else { 1.0 })
        .inert(folding)
        .transition(Properties::OPACITY)
        .duration_ms(160.0)
        .background(move || (i.hovered() || selected()).then(|| c.get().fill.opacity(0.5)))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_key_down(move |ev| {
            if !i.focused() {
                return false;
            }
            if ev.is(NamedKey::Enter) {
                key.with_untracked(|k| inbox.expand(k));
                return true;
            }
            let Key::Character(ch) = &ev.key else { return false };
            match ch.to_ascii_lowercase().as_str() {
                "a" => inbox.handle(own(), Verdict::Allow(ApprovalScope::Once), true),
                "d" => inbox.handle(own(), Verdict::Deny(gui::untrack(note_now)), true),
                "x" => key.with_untracked(|k| inbox.toggle(k)),
                _ => return false,
            }
            true
        })
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(12.0)
                .padding_x(12.0)
                .padding_y(12.0)
                .child(
                    div().padding_top(2.0).child(
                        shadcn::checkbox()
                            .checked(move || {
                                if selected() {
                                    CheckedState::Checked
                                } else {
                                    CheckedState::Unchecked
                                }
                            })
                            .on_change(move |_: bool| key.with_untracked(|k| inbox.toggle(k)))
                            .class(move |d| {
                                d.named("approval-inbox-select")
                                    .aria_label(move || Some(format!("Select {}", item().title)))
                            }),
                    ),
                )
                .child(
                    div()
                        .aria_hidden(true)
                        .padding_top(3.0)
                        .icon_size(14.0)
                        .text_color(move || c.get().fg_muted)
                        .child(gui::component::dynamic_view(
                            move || item().icon.unwrap_or(Icon::SquareTerminal),
                            |g: &Icon| icon(*g),
                        )),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Baseline)
                                .gap(8.0)
                                .min_width(0.0)
                                .child(
                                    text_bound(move || item().title)
                                        .named("approval-inbox-title")
                                        .text_size(14.0)
                                        .font_weight(500)
                                        .nowrap(true),
                                )
                                .child(
                                    text_bound(move || item().detail.unwrap_or_default())
                                        .named("approval-inbox-detail")
                                        .text_size(12.0)
                                        .font_family(move || c.mono())
                                        .nowrap(true)
                                        .truncate(true)
                                        .min_width(0.0)
                                        .text_color(move || c.get().fg_muted),
                                ),
                        )
                        .child(
                            div()
                                .display(Display::Flex)
                                .text_size(12.0)
                                .nowrap(true)
                                .min_width(0.0)
                                .text_color(move || c.get().fg_muted)
                                .child(text_bound(move || item().run_title).truncate(true).min_width(0.0))
                                .child(meta_sep())
                                .child(
                                    text_bound(move || item().tool)
                                        .font_family(move || c.mono())
                                        .flex_shrink(0.0),
                                )
                                .child(show(
                                    move || item().requested.is_some(),
                                    move || {
                                        div()
                                            .display(Display::Flex)
                                            .flex_shrink(0.0)
                                            .child(meta_sep())
                                            .child(text_bound(move || item().requested.unwrap_or_default()))
                                    },
                                )),
                        ),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .flex_shrink(0.0)
                        .child(
                            act(c, "approval-inbox-expand", Tone::Quiet, || false)
                                .size(28.0)
                                .padding_x(0.0)
                                .aria_expanded(move || Some(open()))
                                .aria_label(move || Some(format!("Details for {}", item().title)))
                                .rotate(move || if open() { 180.0 } else { 0.0 })
                                .child(icon(Icon::ChevronDown))
                                .on_click(move |_| key.with_untracked(|k| inbox.expand(k))),
                        )
                        .child(
                            act(c, "approval-inbox-deny", Tone::Quiet, || false)
                                .aria_label(move || Some(format!("Deny {}", item().title)))
                                .child(text("Deny"))
                                .on_click(move |_| {
                                    inbox.handle(own(), Verdict::Deny(gui::untrack(note_now)), false);
                                }),
                        )
                        .child(
                            act(c, "approval-inbox-allow", Tone::Outline, || false)
                                .aria_label(move || Some(format!("Allow {}", item().title)))
                                .child(text("Allow"))
                                .on_click(move |_| inbox.handle(own(), Verdict::Allow(ApprovalScope::Once), false)),
                        ),
                ),
        )
        .child(show(open, move || details(c, inbox, key, item, note)))
}

/// The reason, the exact input, a note for a denial and Always allow.
fn details(
    c: ChatcnHandle,
    inbox: Inbox,
    key: Signal<String>,
    item: impl Fn() -> PendingApproval + Clone + 'static,
    note: TextField,
) -> Div {
    let (item1, item2, item3) = (item.clone(), item.clone(), item.clone());
    div()
        .named("approval-inbox-details")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding_left(66.0)
        .padding_right(12.0)
        .padding_bottom(12.0)
        .animation(motion::fade_in(motion::DISCLOSE))
        .child(show(
            move || item1().reason.is_some(),
            move || {
                let item = item2.clone();
                text_bound(move || item().reason.unwrap_or_default())
                    .named("approval-inbox-reason")
                    .text_size(13.0)
                    .line_height(LineHeight::Px(20.0))
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(
            move || item3().input.is_some(),
            move || {
                let item = item.clone();
                text_bound(move || {
                    item()
                        .input
                        .and_then(|j| serde_json::to_string_pretty(&j).ok())
                        .unwrap_or_default()
                })
                .named("approval-inbox-input")
                .padding(10.0)
                .radius(move || c.get().radius.sm)
                .background(move || c.get().inset)
                .font_family(move || c.mono())
                .text_size(12.0)
                .line_height(LineHeight::Px(18.0))
            },
        ))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    text_input(&note)
                        .named("approval-inbox-note")
                        .aria_label("Note for a denial")
                        .placeholder("Why deny? The agent reads this")
                        .flex_grow(1.0)
                        .height(28.0)
                        .padding_x(8.0)
                        .radius(move || c.get().radius.sm)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .background(move || c.get().bg)
                        .text_size(12.0),
                )
                .child(
                    act(c, "approval-inbox-always", Tone::Quiet, || false)
                        .child(text("Always allow"))
                        .on_click(move |_| {
                            inbox.handle(vec![key.get_untracked()], Verdict::Allow(ApprovalScope::Always), false);
                        }),
                ),
        )
}

/// Nothing waiting.
fn empty_state(c: ChatcnHandle) -> Div {
    div()
        .named("approval-inbox-empty")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_y(40.0)
        .child(
            div()
                .aria_hidden(true)
                .icon_size(16.0)
                .text_color(move || c.get().fg_muted)
                .child(icon(Icon::CircleCheck)),
        )
        .child(text("Nothing waiting").text_size(13.0).font_weight(500))
        .child(
            text("Runs that need your approval show up here.")
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
        )
}

/// The key hints: A Allow, D Deny, X Select, on the focused row.
fn shortcuts(c: ChatcnHandle) -> Div {
    let hint = move |k: &str, w: &'static str| {
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .child(key_cap(c, k))
            .child(text(w))
    };
    div()
        .named("approval-inbox-shortcuts")
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(16.0)
        .height(40.0)
        .padding_x(12.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(hint("A", "Allow"))
        .child(hint("D", "Deny"))
        .child(hint("X", "Select"))
        .child(div().flex_grow(1.0))
        .child(text("On the focused row").text_color(move || c.get().fg_subtle))
}
