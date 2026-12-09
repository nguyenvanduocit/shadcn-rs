//! Plan: the agent's proposed plan, from the first streamed step to the last one done. Nothing runs until the user
//! approves; they can approve it, edit it first, or reject it with a note for the agent.
//!
//! `state` drives everything. While [`PlanState::Running`], a step with no explicit status takes it from
//! `current_step_id`: steps before it are done, it is in progress (highlighted, `aria-current="step"`), the rest
//! wait. The state label ("Awaiting approval", "Step 3 of 5") is a polite live region, so a reader hears the plan's
//! progress and not every token.
//!
//! Edit plan turns each step into a line you type in: Enter adds a step below, Backspace in an empty step removes
//! it, Alt+ArrowUp/ArrowDown or the arrow keys on a handle move it (each move is announced), Cmd or Ctrl+Enter saves
//! and Escape cancels. Enter is ignored while an input method composes.
//!
//! Feed a streamed plan from the data contract with [`PlanProps::from_tool`].

use gui::component::{dynamic_view, each, once, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::{IntoValue, Value};
use gui::{
    Animation, AriaCurrent, Bind, Callback, Computed, Div, Element, Icon, KeyEvent, Live, Model, NamedKey, Role,
    Signal, TextField, div, icon, text, text_bound, text_input,
};
use shadcn::{ButtonSize, ButtonVariant, CollapsibleOptions, ShimmerExt, button, collapsible};

use crate::Json;
use crate::contract::{ToolDisplayState, ToolPart};
use crate::motion;
use crate::planning::task::{TaskStatus, task_status_glyph};
use crate::planning::{Latest, glyphs};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a plan is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PlanState {
    /// The model is writing it: steps rise in, the caret on the last one.
    Drafting,
    /// Numbered steps, Reject, Edit plan and Approve plan.
    #[default]
    AwaitingApproval,
    /// A quiet confirmation while the agent starts.
    Approved,
    /// Status glyphs, the current step highlighted, "Step 2 of 5".
    Running,
    /// Every check drawn, "5 of 5 done".
    Done,
    /// The user's note; nothing ran.
    Rejected,
}

impl PlanState {
    /// Every state, in life order.
    pub const ALL: [Self; 6] = [
        Self::Drafting,
        Self::AwaitingApproval,
        Self::Approved,
        Self::Running,
        Self::Done,
        Self::Rejected,
    ];

    /// Whether steps show status glyphs rather than numbers.
    const fn shows_glyphs(self) -> bool {
        matches!(self, Self::Running | Self::Done)
    }
}

/// One step of a plan.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PlanStep {
    /// Its identity across updates and edits.
    pub id: String,
    /// What the step does.
    pub title: String,
    /// A line under it.
    pub detail: Option<String>,
    /// Its status; derived from the plan's state and current step when `None`.
    pub status: Option<TaskStatus>,
}

impl PlanStep {
    setters!(
        id: String,
        title: String,
        detail: Option<String>,
        status: Option<TaskStatus>,
    );

    /// A step `id` titled `title`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            ..Self::default()
        }
    }
}

/// What a plan shows and what its buttons call.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct PlanProps {
    /// What the plan achieves.
    pub title: String,
    /// A sentence or two above the steps.
    pub description: Option<String>,
    /// The steps, in order.
    pub steps: Vec<PlanStep>,
    /// One of the six states.
    pub state: PlanState,
    /// The step in progress while running.
    pub current_step_id: Option<String>,
    /// The user's note, shown when rejected.
    pub rejected_reason: Option<String>,
    /// Folds the steps under the header.
    pub collapsible: bool,
    /// Approve plan: the steps as the user left them.
    pub on_approve: Option<Callback<Vec<PlanStep>>>,
    /// Reject: the note typed for the agent.
    pub on_reject: Option<Callback<Option<String>>>,
    /// Enables Edit plan; called on Save plan with the edited steps.
    pub on_steps_change: Option<Callback<Vec<PlanStep>>>,
    /// Shows Retry on a failed step: called with its id.
    pub on_retry: Option<Callback<String>>,
}

impl PlanProps {
    setters!(
        title: String,
        description: Option<String>,
        steps: Vec<PlanStep>,
        state: PlanState,
        current_step_id: Option<String>,
        rejected_reason: Option<String>,
        collapsible: bool,
    );

    /// A plan titled `title` of `steps` in `state`.
    #[must_use]
    pub fn new(title: impl Into<String>, steps: Vec<PlanStep>, state: PlanState) -> Self {
        Self {
            title: title.into(),
            steps,
            state,
            ..Self::default()
        }
    }

    /// The plan a `propose_plan`-style tool call carries: its input `{ title, description?, steps: [{ id?, title,
    /// detail? }] }` as far as it has streamed, and a state from the call's (streaming is drafting, waiting is
    /// awaiting approval, an approval is approved, a denial is rejected with its reason).
    #[must_use]
    pub fn from_tool(part: &ToolPart) -> Self {
        let input = part.input_so_far().unwrap_or(Json::Null);
        let text = |k: &str| input.get(k).and_then(Json::as_str).map(str::to_owned);
        let steps = input
            .get("steps")
            .and_then(Json::as_array)
            .map(|steps| {
                steps
                    .iter()
                    .enumerate()
                    .filter_map(|(at, s)| {
                        let title = s.as_str().or_else(|| s.get("title").and_then(Json::as_str))?;
                        let id = s
                            .get("id")
                            .and_then(Json::as_str)
                            .map_or_else(|| format!("step-{}", at.saturating_add(1)), str::to_owned);
                        let detail = s.get("detail").and_then(Json::as_str).map(str::to_owned);
                        Some(PlanStep::new(id, title).detail(detail))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let denied = part.decision.as_ref().filter(|d| !d.approved);
        let state = match part.display_state() {
            ToolDisplayState::InputStreaming => PlanState::Drafting,
            ToolDisplayState::InputAvailable | ToolDisplayState::ApprovalRequested => PlanState::AwaitingApproval,
            ToolDisplayState::ApprovalResponded | ToolDisplayState::OutputAvailable if denied.is_none() => {
                PlanState::Approved
            }
            _ => PlanState::Rejected,
        };
        Self {
            title: text("title").unwrap_or_default(),
            description: text("description"),
            steps,
            state,
            rejected_reason: denied.and_then(|d| d.reason.clone()),
            ..Self::default()
        }
    }

    /// Set [`on_approve`](Self::on_approve).
    #[must_use]
    pub fn on_approve(mut self, f: impl Fn(Vec<PlanStep>) + 'static) -> Self {
        self.on_approve = Some(Callback::new(f));
        self
    }

    /// Set [`on_reject`](Self::on_reject).
    #[must_use]
    pub fn on_reject(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_reject = Some(Callback::new(f));
        self
    }

    /// Set [`on_steps_change`](Self::on_steps_change).
    #[must_use]
    pub fn on_steps_change(mut self, f: impl Fn(Vec<PlanStep>) + 'static) -> Self {
        self.on_steps_change = Some(Callback::new(f));
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(f));
        self
    }

    /// Where the current step is, if one is set and present.
    fn current(&self) -> Option<usize> {
        let id = self.current_step_id.as_deref()?;
        self.steps.iter().position(|s| s.id == id)
    }

    /// The status the step at `at` shows: its own, else one derived from the state and the current step.
    #[must_use]
    pub fn status_of(&self, at: usize) -> TaskStatus {
        if let Some(s) = self.steps.get(at).and_then(|s| s.status) {
            return s;
        }
        match self.state {
            PlanState::Done => TaskStatus::Done,
            PlanState::Running => match self.current() {
                Some(c) if at < c => TaskStatus::Done,
                Some(c) if at == c => TaskStatus::InProgress,
                _ => TaskStatus::Pending,
            },
            _ => TaskStatus::Pending,
        }
    }

    /// The state label: "Drafting", "Awaiting approval", "Step 3 of 5", "5 of 5 done", …
    #[must_use]
    pub fn state_label(&self) -> String {
        let n = self.steps.len();
        match self.state {
            PlanState::Drafting => "Drafting".to_owned(),
            PlanState::AwaitingApproval => "Awaiting approval".to_owned(),
            PlanState::Approved => "Approved".to_owned(),
            PlanState::Rejected => "Rejected".to_owned(),
            PlanState::Running | PlanState::Done => {
                let statuses: Vec<TaskStatus> = (0..n).map(|at| self.status_of(at)).collect();
                if statuses.contains(&TaskStatus::Failed) {
                    return "Stopped on a failure".to_owned();
                }
                let done = statuses.iter().filter(|s| **s == TaskStatus::Done).count();
                if self.state == PlanState::Done || done == n {
                    return format!("{done} of {n} done");
                }
                let at = statuses
                    .iter()
                    .position(|s| *s == TaskStatus::InProgress)
                    .unwrap_or(done);
                format!("Step {} of {n}", at.saturating_add(1).min(n))
            }
        }
    }
}

/// A plan being built: whether it is being edited and whether it is unfolded, the caller's or its own.
#[must_use]
pub struct Plan {
    props: Value<PlanProps>,
    editing: Bind<bool>,
    open: Bind<bool>,
}

/// A plan showing `props` (a value, or a closure that reads a run).
pub fn plan<M>(props: impl IntoValue<PlanProps, M>) -> Plan {
    Plan {
        props: props.into_value(),
        editing: Bind::default_value(false),
        open: Bind::default_value(true),
    }
}

impl Plan {
    /// Whether the plan is being edited is the caller's, both ways.
    pub fn editing(mut self, editing: impl Into<Model<bool>>) -> Self {
        self.editing = self.editing.with_model(editing);
        self
    }

    /// The plan starts in edit mode (or not), kept by the plan.
    pub fn default_editing(mut self, editing: bool) -> Self {
        self.editing = self.editing.with_default(editing);
        self
    }

    /// Hears every change of edit mode.
    pub fn on_editing_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.editing = self.editing.on_change(f);
        self
    }

    /// Whether a collapsible plan is unfolded is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// A collapsible plan starts unfolded (or not), kept by the plan.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every fold and unfold.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }
}

/// A draft's key: the editor's own, never a caller's step id, so an added step can not take one.
type Key = u64;

/// One step being edited: its field and, for a step the caller gave, its id.
#[derive(Clone, PartialEq)]
struct Draft {
    field: TextField,
    id: Option<String>,
}

/// A grip being dragged: the draft, where the pointer pressed, how far it has moved.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    key: Key,
    from_y: f32,
    dy: f32,
}

/// One edit session's state: drafts in order, each by its own key, and the drag under way. Made in the setup of the
/// editor's branch, so everything in it (the fields too) goes when the session ends; the announcement it writes is
/// the plan's.
#[derive(Clone, Copy)]
struct Editor {
    order: Signal<Vec<Key>>,
    drafts: Signal<Vec<(Key, Draft)>>,
    next: Signal<Key>,
    said: Signal<String>,
    drag: Signal<Option<Drag>>,
    /// Each row's top and height as last laid out: where a dragged row lands.
    slots: Signal<Vec<(Key, f32, f32)>>,
    /// Owns the fields made from a key or a click; the session's own, so they go with it.
    scope: gui::Scope,
}

impl Editor {
    /// A session editing `steps`. Call in the session's setup.
    fn open(steps: &[PlanStep], said: Signal<String>) -> Self {
        let scope = gui::Scope::new();
        let drafts: Vec<(Key, Draft)> = (0..)
            .zip(steps)
            .map(|(k, s)| {
                let field = scope.run(|| TextField::new(s.title.clone()));
                (
                    k,
                    Draft {
                        field,
                        id: Some(s.id.clone()),
                    },
                )
            })
            .collect();
        let next = drafts.last().map_or(0, |(k, _)| k.saturating_add(1));
        Self {
            order: Signal::new(drafts.iter().map(|(k, _)| *k).collect()),
            drafts: Signal::new(drafts),
            next: Signal::new(next),
            said,
            drag: Signal::new(None),
            slots: Signal::new(Vec::new()),
            scope,
        }
    }

    fn field(self, key: Key) -> Option<TextField> {
        self.drafts
            .with_untracked(|f| f.iter().find(|(k, _)| *k == key).map(|(_, d)| d.field))
    }

    fn index(self, key: Key) -> Option<usize> {
        self.order.with_untracked(|o| o.iter().position(|k| *k == key))
    }

    fn focus_first(self) {
        if let Some(f) = self
            .order
            .with_untracked(|o| o.first().copied())
            .and_then(|k| self.field(k))
        {
            f.focus.focus();
        }
    }

    /// A new empty step after `key` (at the end without one), focused.
    fn add_after(self, key: Option<Key>) {
        let at = key
            .and_then(|k| self.index(k))
            .map_or_else(|| self.order.with_untracked(Vec::len), |i| i.saturating_add(1));
        let new = self.next.get_untracked();
        self.next.set(new.saturating_add(1));
        let field = self.scope.run(|| TextField::new(String::new()));
        self.drafts.update(|f| f.push((new, Draft { field, id: None })));
        self.order.update(|o| o.insert(at.min(o.len()), new));
        field.focus.focus();
    }

    /// Remove `key`, moving focus to the step above (or the one that took its place).
    fn remove(self, key: Key) {
        let Some(at) = self.index(key) else { return };
        self.order.update(|o| {
            o.remove(at);
        });
        let to = self
            .order
            .with_untracked(|o| o.get(at.saturating_sub(1)).copied().or_else(|| o.first().copied()));
        if let Some(f) = to.and_then(|k| self.field(k)) {
            f.focus.focus();
        }
    }

    /// Move `key` to `to` (clamped) and say so.
    fn move_to(self, key: Key, to: usize) {
        let Some(from) = self.index(key) else { return };
        let len = self.order.with_untracked(Vec::len);
        let to = to.min(len.saturating_sub(1));
        if from == to {
            return;
        }
        self.order.update(|o| {
            let k = o.remove(from);
            o.insert(to, k);
        });
        self.said.set(format!(
            "Moved step {} to position {} of {len}",
            from.saturating_add(1),
            to.saturating_add(1)
        ));
    }

    /// Record where `key`'s row was laid out (a layout hook: written only when it changed).
    fn measured(self, key: Key, top: f32, height: f32) {
        let same = self
            .slots
            .with_untracked(|s| s.iter().any(|(k, t, h)| *k == key && *t == top && *h == height));
        if !same {
            self.slots.update(|s| {
                s.retain(|(k, _, _)| *k != key);
                s.push((key, top, height));
            });
        }
    }

    /// The grip of `key` dragged: the row follows the pointer, and on release takes the slot under its middle.
    fn dragged(self, key: Key, ev: &gui::DragEvent) {
        match ev.phase {
            gui::DragPhase::Start => self.drag.set(Some(Drag {
                key,
                from_y: ev.y,
                dy: 0.0,
            })),
            gui::DragPhase::Move => {
                if let Some(d) = self.drag.get_untracked().filter(|d| d.key == key) {
                    self.drag.set(Some(Drag {
                        dy: ev.y - d.from_y,
                        ..d
                    }));
                }
            }
            gui::DragPhase::End => {
                let d = self.drag.get_untracked().filter(|d| d.key == key);
                self.drag.set(None);
                let to = d.and_then(|d| landing(&self.slots.get_untracked(), &self.order.get_untracked(), &key, d.dy));
                if let Some(to) = to {
                    self.move_to(key, to);
                }
            }
            _ => self.drag.set(None),
        }
    }

    /// How far `key`'s row is dragged now (tracked).
    fn offset(self, key: Key) -> f32 {
        self.drag.with(|d| d.filter(|d| d.key == key).map_or(0.0, |d| d.dy))
    }

    /// The edited steps: kept ones keep their id, detail and status; added ones get an id no other step has; empty
    /// lines are dropped.
    fn steps(self, old: &[PlanStep]) -> Vec<PlanStep> {
        let drafts = self.drafts.get_untracked();
        let mut taken: Vec<String> = old.iter().map(|s| s.id.clone()).collect();
        taken.extend(drafts.iter().filter_map(|(_, d)| d.id.clone()));
        let mut n = 0u64;
        self.order.with_untracked(|o| {
            o.iter()
                .filter_map(|key| {
                    let draft = drafts.iter().find(|(k, _)| k == key).map(|(_, d)| d.clone())?;
                    let title = draft.field.text();
                    if title.trim().is_empty() {
                        return None;
                    }
                    let base = match &draft.id {
                        Some(id) => old
                            .iter()
                            .find(|s| &s.id == id)
                            .cloned()
                            .unwrap_or_else(|| PlanStep::new(id, "")),
                        None => {
                            let id = loop {
                                n = n.saturating_add(1);
                                let id = format!("step-{n}");
                                if !taken.contains(&id) {
                                    break id;
                                }
                            };
                            taken.push(id.clone());
                            PlanStep::new(id, "")
                        }
                    };
                    Some(base.title(title))
                })
                .collect()
        })
    }
}

/// Where a dragged row lands: the place among the others once its own middle has reached theirs.
///
/// Sortable-list convention: a row takes another's slot when its middle reaches that row's middle, and
/// reaching is inclusive in both directions, so a row dragged by exactly one row pitch swaps. Half a pixel
/// of slack absorbs sub-pixel layout.
pub(crate) fn landing<K: PartialEq>(slots: &[(K, f32, f32)], order: &[K], key: &K, dy: f32) -> Option<usize> {
    const SLACK: f32 = 0.5;
    let (_, top, height) = slots.iter().find(|(k, _, _)| k == key)?;
    let middle = top + height / 2.0 + dy;
    let at = order.iter().position(|k| k == key)?;
    Some(
        order
            .iter()
            .enumerate()
            .filter(|(_, k)| *k != key)
            .filter_map(|(i, k)| slots.iter().find(|(s, _, _)| s == k).map(|(_, t, h)| (i, t + h / 2.0)))
            .filter(|&(i, other)| {
                if i < at {
                    // A row above stays above until the dragged middle reaches it.
                    middle > other + SLACK
                } else {
                    // A row below goes above once the dragged middle reaches it.
                    middle >= other - SLACK
                }
            })
            .count(),
    )
}

impl IntoElement for Plan {
    fn into_element(self) -> Element {
        let Self { props, editing, open } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let editing = once::use_model(editing);
            let open = once::use_model(open);
            let said = Signal::new(String::new());
            // Edit plan asks the session it opens to focus its first step; a session the caller opens does not.
            let focus_first = Signal::new(false);
            let is_editing = move || editing.get().unwrap_or(false);
            let is_open = move || open.get().unwrap_or(true);
            let start_edit = move || {
                focus_first.set(true);
                editing.set(true);
            };
            // One session per time editing turns on, however it turns on: its drafts load from the steps as they
            // are then, and all it made goes when it ends.
            let session = move || {
                once::component(move || {
                    let editor = gui::untrack(|| data.with(|p| Editor::open(&p.steps, said)));
                    let save = move || {
                        let steps = gui::untrack(|| data.with(|p| editor.steps(&p.steps)));
                        if let Some(f) = latest.now(|p| p.on_steps_change.clone()) {
                            let _ = f.call(steps);
                        }
                        editing.set(false);
                    };
                    let cancel = move || editing.set(false);
                    gui::component::on_mounted(move || {
                        if focus_first.get_untracked() {
                            focus_first.set(false);
                            editor.focus_first();
                        }
                    });
                    edit_body(c, editor, save, cancel).on_key_down(move |ev| {
                        if ev.is(NamedKey::Enter) && (ev.modifiers.command || ev.modifiers.control) {
                            save();
                            true
                        } else if ev.is(NamedKey::Escape) {
                            cancel();
                            true
                        } else {
                            false
                        }
                    })
                })
            };
            div()
                .named("plan")
                .role(Role::Region)
                .aria_label(move || Some(format!("Plan: {}", data.with(|p| p.title.clone()))))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .min_width(0.0)
                .text_size(14.0)
                .text_color(move || c.get().fg)
                .radius(move || c.get().radius.lg)
                .background(move || c.get().card)
                .border(1.0)
                .border_color(move || c.get().border)
                .overflow(Overflow::Hidden)
                .child(
                    div()
                        .named("plan-said")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || Some(said.get()))
                        .position(Position::Absolute)
                        .size(0.0),
                )
                .child(dynamic_view(
                    move || data.with(|p| p.collapsible),
                    move |folds| {
                        let head = head(c, data, *folds, is_open, is_editing);
                        let body = div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .child(show(is_editing, session).or_else(move || view_body(c, data, latest, start_edit)));
                        if *folds {
                            let shown = Bind::value(is_open).on_change(move |v| open.set(v));
                            collapsible(shown, CollapsibleOptions::default(), move |cx| {
                                cx.column([cx.trigger(head), cx.content(body)])
                            })
                            .into_element()
                        } else {
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .child(head)
                                .child(body)
                                .into_element()
                        }
                    },
                ))
        })
        .into_element()
    }
}

/// The header: the list glyph, the title, the live state label, and the chevron when it folds.
fn head(
    c: ChatcnHandle,
    data: Computed<PlanProps>,
    folds: bool,
    is_open: impl Fn() -> bool + Copy + 'static,
    is_editing: impl Fn() -> bool + Copy + 'static,
) -> Div {
    let i = Interaction::new();
    let drafting = move || data.with(|p| p.state) == PlanState::Drafting;
    let label = move || {
        if is_editing() {
            "Editing".to_owned()
        } else {
            data.with(PlanProps::state_label)
        }
    };
    div()
        .named("plan-header")
        .interaction(i)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .height(44.0)
        .padding_x(16.0)
        .when(folds, |d| {
            d.cursor(Cursor::Pointer)
                .background(move || i.hovered().then(|| c.get().fill_hover))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        })
        .child(icon(Icon::ListChecks).size(16.0).text_color(move || c.get().fg_subtle))
        .child(
            text_bound(move || data.with(|p| p.title.clone()))
                .named("plan-title")
                .font_weight(500)
                .truncate(true)
                .min_width(0.0)
                .flex_grow(1.0),
        )
        .child(
            div()
                .named("plan-state")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .flex_shrink(0.0)
                .text_size(12.0)
                .tabular_nums(true)
                .text_color(move || {
                    let t = c.get();
                    match data.with(|p| p.state) {
                        PlanState::AwaitingApproval => t.fg,
                        _ if is_editing() => t.fg,
                        _ => t.fg_subtle,
                    }
                })
                .child(
                    show(drafting, move || text("Drafting").shimmer(motion::shimmer()))
                        .or_else(move || text_bound(label)),
                ),
        )
        .when(folds, |d| {
            d.child(
                icon(Icon::ChevronDown)
                    .named("plan-chevron")
                    .size(14.0)
                    .text_color(move || c.get().fg_subtle)
                    .rotate(move || if is_open() { 180.0 } else { 0.0 })
                    .transition(Properties::TRANSFORM)
                    .duration_ms(motion::DISCLOSE * 1000.0)
                    .ease(motion::EASE_OUT),
            )
        })
}

/// The steps as they read: description, the ordered list, then the footer the state calls for.
fn view_body(
    c: ChatcnHandle,
    data: Computed<PlanProps>,
    latest: Latest<PlanProps>,
    start_edit: impl Fn() + Copy + 'static,
) -> Div {
    let state = move || data.with(|p| p.state);
    // Steps present at mount appear at once; streamed ones rise in.
    let at_mount: Vec<String> = gui::untrack(|| data.with(|p| p.steps.iter().map(|s| s.id.clone()).collect()));
    div()
        .named("plan-body")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(show(
            move || data.with(|p| p.description.is_some()),
            move || {
                text_bound(move || data.with(|p| p.description.clone().unwrap_or_default()))
                    .named("plan-description")
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
                    .padding_x(16.0)
                    .padding_bottom(8.0)
            },
        ))
        .child(
            div()
                .named("plan-steps")
                .role(Role::List)
                .aria_label("Plan steps".to_owned())
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .padding_x(6.0)
                .padding_bottom(8.0)
                .child(each(
                    move || data.with(|p| p.steps.clone()),
                    |s| s.id.clone(),
                    move |row| step_row(c, data, latest, row, !at_mount.contains(&row.key())),
                )),
        )
        .child(show(
            move || state() == PlanState::AwaitingApproval,
            move || approval(c, data, latest, start_edit),
        ))
        .child(show(
            move || state() == PlanState::Approved,
            move || {
                footer_line(c, "plan-approved", Icon::Check, move || {
                    "Approved. The agent is starting.".to_owned()
                })
            },
        ))
        .child(show(
            move || state() == PlanState::Rejected,
            move || {
                footer_line(c, "plan-rejected", glyphs::circle_minus(), move || {
                    data.with(|p| match &p.rejected_reason {
                        Some(r) => format!("Rejected: {r}"),
                        None => "Rejected. Nothing ran.".to_owned(),
                    })
                })
            },
        ))
}

/// A quiet line across the plan's foot.
fn footer_line(c: ChatcnHandle, name: &'static str, glyph: Icon, line: impl Fn() -> String + 'static) -> Div {
    div()
        .named(name)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .padding_x(16.0)
        .padding_y(10.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .text_size(13.0)
        .icon_size(14.0)
        .text_color(move || c.get().fg_muted)
        .child(icon(glyph))
        .child(text_bound(line))
}

/// One step as it reads: its number or status glyph, its title and detail, the caret while drafting.
fn step_row(
    c: ChatcnHandle,
    data: Computed<PlanProps>,
    latest: Latest<PlanProps>,
    row: gui::component::Row<PlanStep, String>,
    fresh: bool,
) -> Div {
    let at = move || row.index();
    let status = move || data.with(|p| p.status_of(at()));
    let glyphs = move || data.with(|p| p.state.shows_glyphs());
    let current = move || data.with(|p| p.state == PlanState::Running) && status() == TaskStatus::InProgress;
    let last_drafting =
        move || data.with(|p| p.state == PlanState::Drafting && p.steps.last().is_some_and(|s| s.id == row.key()));
    let rise = Animation::new(
        vec![Keyframe::new(
            0.0,
            Pose::default()
                .opacity(Some(0.0))
                .translate_y(Some(Calc::px(if motion::reduced() { 0.0 } else { 4.0 }))),
        )],
        motion::DISCLOSE,
        motion::EASE_OUT,
    );
    div()
        .named("plan-step")
        .role(Role::ListItem)
        .aria_current(move || current().then_some(AriaCurrent::Step))
        .aria_label(move || {
            let title = row.with_item(|s| s.title.clone());
            Some(if glyphs() {
                format!("{}: {title}", status().label())
            } else {
                format!("Step {}: {title}", at().saturating_add(1))
            })
        })
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(10.0)
        .padding_x(10.0)
        .padding_y(7.0)
        .radius(move || c.get().radius.md)
        .background(move || current().then(|| c.get().fill))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .when(fresh, |d| d.animation(rise))
        .child(
            div()
                .width(16.0)
                .height(20.0)
                .flex_shrink(0.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .child(show(glyphs, move || task_status_glyph(status)).or_else(move || {
                    text_bound(move || at().saturating_add(1).to_string())
                        .named("plan-step-number")
                        .aria_hidden(true)
                        .font_family(move || c.mono())
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle)
                })),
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
                        .align_items(Align::End)
                        .flex_wrap(true)
                        .child(
                            text_bound(move || row.with_item(|s| s.title.clone()))
                                .named("plan-step-title")
                                .line_height(LineHeight::Px(20.0))
                                .line_through(move || status() == TaskStatus::Skipped)
                                .font_weight(move || if current() { 500 } else { 400 })
                                .text_color(move || {
                                    let t = c.get();
                                    match status() {
                                        TaskStatus::Done if glyphs() => t.fg_muted,
                                        TaskStatus::Skipped | TaskStatus::Cancelled => t.fg_subtle,
                                        _ => t.fg,
                                    }
                                }),
                        )
                        .child(show(last_drafting, move || {
                            div()
                                .named("plan-caret")
                                .size(7.0)
                                .margin_left(3.0)
                                .margin_bottom(5.0)
                                .radius(1.0)
                                .background(move || c.get().fg)
                                .animation(motion::blink())
                        })),
                )
                .child(show(
                    move || row.with_item(|s| s.detail.is_some()),
                    move || {
                        text_bound(move || row.with_item(|s| s.detail.clone().unwrap_or_default()))
                            .named("plan-step-detail")
                            .text_size(13.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        )
        .child(show(
            move || status() == TaskStatus::Failed && data.with(|p| p.on_retry.is_some()),
            move || {
                button(ButtonVariant::Ghost, ButtonSize::Xs)
                    .named("plan-retry")
                    .icon_start(icon(Icon::RotateCcw))
                    .child("Retry")
                    .on_click(move |_| {
                        if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                            let _ = f.call(row.key());
                        }
                    })
            },
        ))
}

/// The approval footer: Reject, Edit plan (when the caller takes edits) and Approve plan; Reject turns into a
/// note for the agent.
fn approval(
    c: ChatcnHandle,
    data: Computed<PlanProps>,
    latest: Latest<PlanProps>,
    start_edit: impl Fn() + Copy + 'static,
) -> Div {
    let noting = Signal::new(false);
    let note = TextField::new("");
    let approve = move || {
        if let Some((f, steps)) = latest.now(|p| p.on_approve.clone().map(|f| (f, p.steps.clone()))) {
            let _ = f.call(steps);
        }
    };
    let reject = move || {
        if let Some(f) = latest.now(|p| p.on_reject.clone()) {
            let text = note.text();
            let _ = f.call((!text.trim().is_empty()).then_some(text));
        }
        noting.set(false);
    };
    let foot = div()
        .named("plan-approval")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_left(16.0)
        .padding_right(6.0)
        .padding_y(6.0)
        .border_top(1.0)
        .border_color(move || c.get().border);
    foot.child(
        show(
            move || !noting.get(),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .flex_grow(1.0)
                    .child(
                        text("Nothing runs until you approve.")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                            .flex_grow(1.0)
                            .truncate(true)
                            .min_width(0.0),
                    )
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("plan-reject")
                            .child("Reject")
                            .on_click(move |_| {
                                noting.set(true);
                                note.focus.focus();
                            }),
                    )
                    .child(show(
                        move || data.with(|p| p.on_steps_change.is_some()),
                        move || {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("plan-edit")
                                .icon_start(icon(Icon::Pencil))
                                .child("Edit plan")
                                .on_click(move |_| start_edit())
                        },
                    ))
                    .child(
                        button(ButtonVariant::Default, ButtonSize::Sm)
                            .named("plan-approve")
                            .child("Approve plan")
                            .on_click(move |_| approve()),
                    )
            },
        )
        .or_else(move || {
            div()
                .named("plan-reject-note")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .flex_grow(1.0)
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Escape) {
                        noting.set(false);
                        true
                    } else if ev.is(NamedKey::Enter) && !composing(note) {
                        reject();
                        true
                    } else {
                        false
                    }
                })
                .child(
                    shadcn::input()
                        .field(note)
                        .placeholder("Tell the agent what to change")
                        .named("plan-note")
                        .flex_grow(1.0),
                )
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("plan-note-cancel")
                        .child("Cancel")
                        .on_click(move |_| noting.set(false)),
                )
                .child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("plan-reject-confirm")
                        .child("Reject plan")
                        .on_click(move |_| reject()),
                )
        }),
    )
}

/// Whether an input method is composing in `field`: Enter then belongs to it.
fn composing(field: TextField) -> bool {
    field.edit.with_untracked(|e| e.preedit().is_some())
}

/// Edit mode: a line per step with its handle, number and remove button; then Add step, Cancel and Save plan.
fn edit_body(
    c: ChatcnHandle,
    editor: Editor,
    save: impl Fn() + Copy + 'static,
    cancel: impl Fn() + Copy + 'static,
) -> Div {
    div()
        .named("plan-editor")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .role(Role::List)
                .aria_label("Plan steps".to_owned())
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .padding_x(6.0)
                .padding_bottom(8.0)
                .child(each(
                    move || editor.order.get(),
                    |k: &Key| *k,
                    move |row| edit_row(c, editor, row),
                )),
        )
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .padding_left(10.0)
                .padding_right(6.0)
                .padding_y(6.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("plan-add-step")
                        .icon_start(icon(Icon::Plus))
                        .child("Add step")
                        .on_click(move |_| editor.add_after(None)),
                )
                .child(div().flex_grow(1.0))
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("plan-cancel")
                        .child("Cancel")
                        .on_click(move |_| cancel()),
                )
                .child(
                    button(ButtonVariant::Default, ButtonSize::Sm)
                        .named("plan-save")
                        .child("Save plan")
                        .on_click(move |_| save()),
                ),
        )
}

/// One step being edited.
fn edit_row(c: ChatcnHandle, editor: Editor, row: gui::component::Row<Key, Key>) -> Div {
    let key = row.key();
    let field = editor.field(key).unwrap_or_else(|| TextField::new(""));
    let at = move || row.index();
    let len = move || editor.order.with(Vec::len);
    let on_line = move |ev: &KeyEvent| -> bool {
        if ev.is(NamedKey::Enter) && !ev.modifiers.shift && !ev.modifiers.command && !ev.modifiers.control {
            if composing(field) {
                return false;
            }
            editor.add_after(Some(key));
            true
        } else if ev.is(NamedKey::Backspace) && field.with_value(str::is_empty) {
            editor.remove(key);
            true
        } else if ev.modifiers.alt && ev.is(NamedKey::ArrowUp) {
            editor.move_to(key, editor.index(key).unwrap_or(0).saturating_sub(1));
            field.focus.focus();
            true
        } else if ev.modifiers.alt && ev.is(NamedKey::ArrowDown) {
            editor.move_to(key, editor.index(key).unwrap_or(0).saturating_add(1));
            field.focus.focus();
            true
        } else {
            false
        }
    };
    let handle = div()
        .named("plan-handle")
        .role(Role::Button)
        .focusable()
        .aria_label(move || {
            Some(format!(
                "Reorder step {}, {}",
                at().saturating_add(1),
                field.with_value(str::to_owned)
            ))
        })
        .width(20.0)
        .height(28.0)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.xs)
        .icon_size(14.0)
        .cursor(Cursor::Grab)
        .text_color(move || c.get().fg_subtle)
        .on_key_down(move |ev| {
            let Some(from) = editor.index(key) else { return false };
            let to = if ev.is(NamedKey::ArrowUp) {
                from.saturating_sub(1)
            } else if ev.is(NamedKey::ArrowDown) {
                from.saturating_add(1)
            } else if ev.is(NamedKey::Home) {
                0
            } else if ev.is(NamedKey::End) {
                usize::MAX
            } else {
                return false;
            };
            editor.move_to(key, to);
            true
        })
        .on_drag(move |ev| editor.dragged(key, ev))
        .child(icon(Icon::GripVertical));
    div()
        .named("plan-edit-step")
        .role(Role::ListItem)
        // The row follows a dragged grip; where rows sit at rest is where a dragged one lands.
        .translate_y(move || Calc::px(editor.offset(key)))
        .background(move || (editor.offset(key) != 0.0).then(|| c.get().card))
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            if gui::untrack(|| editor.offset(key)) == 0.0 {
                editor.measured(key, b.y, b.height);
            }
        })
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(4.0)
        .padding_y(4.0)
        .padding_left(2.0)
        .padding_right(4.0)
        .radius(move || c.get().radius.sm)
        .child(handle)
        .child(
            text_bound(move || at().saturating_add(1).to_string())
                .aria_hidden(true)
                .width(16.0)
                .line_height(LineHeight::Px(28.0))
                .text_align(TextAlign::Center)
                .text_size(12.0)
                .font_weight(500)
                .tabular_nums(true)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            text_input(&field)
                .named("plan-step-input")
                // The field's own handler runs before its editing, so Backspace in an empty step reaches it.
                .on_key_down(on_line)
                .aria_label(move || Some(format!("Step {} of {}", at().saturating_add(1), len())))
                .placeholder("Describe the step…")
                .placeholder_color(move || Some(c.get().fg_subtle))
                .flex_grow(1.0)
                .min_width(0.0)
                .min_height(28.0)
                .padding_x(4.0)
                .padding_y(4.0)
                .text_size(14.0)
                .text_color(move || c.get().fg),
        )
        .child(
            div()
                .named("plan-remove-step")
                .role(Role::Button)
                .focusable()
                .aria_label(move || Some(format!("Remove step {}", at().saturating_add(1))))
                .size(28.0)
                .flex_shrink(0.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(move || c.get().radius.xs)
                .icon_size(14.0)
                .cursor(Cursor::Pointer)
                .text_color(move || c.get().fg_subtle)
                .on_click(move |_| editor.remove(key))
                .child(icon(glyphs::x())),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(n: usize) -> Vec<PlanStep> {
        (1..=n)
            .map(|i| PlanStep::new(format!("s{i}"), format!("Step {i}")))
            .collect()
    }

    #[test]
    fn running_derives_statuses_from_the_current_step() {
        let p = PlanProps::new("Fix", steps(4), PlanState::Running).current_step_id(Some("s3".to_owned()));
        assert_eq!(p.status_of(1), TaskStatus::Done);
        assert_eq!(p.status_of(2), TaskStatus::InProgress);
        assert_eq!(p.status_of(3), TaskStatus::Pending);
        assert_eq!(p.state_label(), "Step 3 of 4");
        let done = PlanProps::new("Fix", steps(4), PlanState::Done);
        assert_eq!(done.state_label(), "4 of 4 done");
    }

    #[test]
    fn an_explicit_failure_stops_the_plan() {
        let mut s = steps(3);
        if let Some(step) = s.get_mut(1) {
            step.status = Some(TaskStatus::Failed);
        }
        let p = PlanProps::new("Fix", s, PlanState::Running).current_step_id(Some("s2".to_owned()));
        assert_eq!(p.state_label(), "Stopped on a failure");
    }
}
