//! Todo list: the agent's checklist. A header with a live "3 of 7" count, a hairline rail with one segment per todo
//! in its status's shade, and the todos as rows that share [`task_status_glyph`] with every Planning element: a
//! todo that finishes while you watch swaps in its disc and draws its check.
//!
//! Folded ([`TodoListProps::collapsible`]), the header says what is happening now: the todo in progress, with its
//! spinner, and the count. Each row starts with its status in words for a reader ("Done: Read the runs layout"),
//! and one polite live region speaks one sentence per change ("Done: Add the skeleton. 3 of 7 done."). The rail is
//! decorative; the numbers carry the meaning.
//!
//! Feed it from Claude Code's TodoWrite with [`TodoItem::from_todo_write`].

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Icon, Live, Model, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, CollapsibleOptions, ShimmerExt, button, collapsible};

use crate::Json;
use crate::motion;
use crate::planning::Latest;
use crate::planning::task::{TaskStatus, task_status_glyph};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// One todo.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TodoItem {
    /// Its identity across updates.
    pub id: String,
    /// What to do, imperative.
    pub title: String,
    /// The present-continuous form shown while it runs.
    pub active_title: Option<String>,
    /// Where it is.
    pub status: TaskStatus,
    /// A line under it: why it is blocked, why it failed.
    pub detail: Option<String>,
}

impl TodoItem {
    setters!(
        id: String,
        title: String,
        active_title: Option<String>,
        status: TaskStatus,
        detail: Option<String>,
    );

    /// A todo `id` titled `title` in `status`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, status: TaskStatus) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            status,
            ..Self::default()
        }
    }

    /// The title shown: the active title while in progress.
    #[must_use]
    pub fn shown_title(&self) -> String {
        match (&self.active_title, self.status) {
            (Some(a), TaskStatus::InProgress) => a.clone(),
            _ => self.title.clone(),
        }
    }

    /// The todos of a TodoWrite call's input, `{ "todos": [{ "content", "activeForm", "status", "id"? }] }`; a
    /// todo without an id is named by its place. What does not parse is left out.
    #[must_use]
    pub fn from_todo_write(input: &Json) -> Vec<Self> {
        let Some(todos) = input.get("todos").and_then(Json::as_array) else {
            return Vec::new();
        };
        todos
            .iter()
            .enumerate()
            .filter_map(|(at, t)| {
                let title = t.get("content").or_else(|| t.get("title")).and_then(Json::as_str)?;
                let status = t
                    .get("status")
                    .and_then(Json::as_str)
                    .and_then(TaskStatus::from_name)
                    .unwrap_or_default();
                let id = t
                    .get("id")
                    .and_then(Json::as_str)
                    .map_or_else(|| format!("todo-{}", at.saturating_add(1)), str::to_owned);
                let active = t
                    .get("activeForm")
                    .or_else(|| t.get("activeTitle"))
                    .and_then(Json::as_str)
                    .map(str::to_owned);
                Some(Self::new(id, title, status).active_title(active))
            })
            .collect()
    }
}

/// Card or compact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TodoListVariant {
    /// A raised card.
    #[default]
    Card,
    /// No surface, for a trace or a side rail.
    Compact,
}

/// What a todo list shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct TodoListProps {
    /// The todos, in order.
    pub items: Vec<TodoItem>,
    /// The title; "Todos" when `None`, "All done" once everything settled.
    pub title: Option<String>,
    /// Card or compact.
    pub variant: TodoListVariant,
    /// The agent is still writing the list.
    pub loading: bool,
    /// Folds to one line: the todo in progress and the count.
    pub collapsible: bool,
    /// What shows with no todos.
    pub empty: Option<String>,
    /// Shows Retry on failed todos: called with the todo's id.
    pub on_retry: Option<Callback<String>>,
}

impl TodoListProps {
    setters!(
        items: Vec<TodoItem>,
        title: Option<String>,
        variant: TodoListVariant,
        loading: bool,
        collapsible: bool,
        empty: Option<String>,
    );

    /// A list of `items`.
    #[must_use]
    pub fn new(items: Vec<TodoItem>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(f));
        self
    }

    /// How many are done, of how many.
    #[must_use]
    pub fn count(&self) -> (usize, usize) {
        let done = self.items.iter().filter(|i| i.status == TaskStatus::Done).count();
        (done, self.items.len())
    }

    /// The title shown: [`Self::title`], "All done" once every todo settled, else "Todos".
    #[must_use]
    pub fn shown_title(&self) -> String {
        if !self.items.is_empty() && !self.loading && self.items.iter().all(|i| i.status.is_settled()) {
            return "All done".to_owned();
        }
        self.title.clone().unwrap_or_else(|| "Todos".to_owned())
    }

    /// The todo in progress, if one is.
    #[must_use]
    pub fn current(&self) -> Option<&TodoItem> {
        self.items.iter().find(|i| i.status == TaskStatus::InProgress)
    }
}

/// A todo list being built; folded or not is the caller's (`open`) or its own.
#[must_use]
pub struct TodoList {
    props: Value<TodoListProps>,
    open: Bind<bool>,
}

/// A todo list showing `props` (a value, or a closure that reads a run).
pub fn todo_list<M>(props: impl IntoValue<TodoListProps, M>) -> TodoList {
    TodoList {
        props: props.into_value(),
        open: Bind::default_value(true),
    }
}

impl TodoList {
    /// Whether a collapsible list is unfolded is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// A collapsible list starts unfolded (or not), kept by the list.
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

/// The rail segment's shade for a status.
fn segment(t: &ChatcnTokens, s: TaskStatus) -> gui::Color {
    match s {
        TaskStatus::Done => t.accent,
        TaskStatus::InProgress => t.fg_faint,
        TaskStatus::Skipped | TaskStatus::Cancelled => t.border_strong,
        TaskStatus::Failed => t.status.red.fg,
        TaskStatus::Pending | TaskStatus::Blocked => t.fill_active,
    }
}

/// The sentence a change speaks: the first todo whose status changed, and the count.
fn announcement(before: &[TodoItem], now: &TodoListProps) -> Option<String> {
    let changed = now.items.iter().find(|i| {
        before
            .iter()
            .find(|b| b.id == i.id)
            .is_none_or(|b| b.status != i.status)
    })?;
    let (done, all) = now.count();
    Some(format!(
        "{}: {}. {done} of {all} done.",
        changed.status.label(),
        changed.shown_title()
    ))
}

impl IntoElement for TodoList {
    fn into_element(self) -> Element {
        let Self { props, open } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let open = once::use_model(open);
            let is_open = move || open.get().unwrap_or(true);
            let heard = Signal::new(String::new());
            let _speak = gui::watch(
                move || data.with(|p| p.items.clone()),
                move |items: &Vec<TodoItem>, before: &Vec<TodoItem>| {
                    let now = TodoListProps::new(items.clone());
                    if let Some(s) = announcement(before, &now) {
                        heard.set(s);
                    }
                },
            );
            let compact = move || data.with(|p| p.variant) == TodoListVariant::Compact;
            div()
                .named("todo-list")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .min_width(0.0)
                .text_size(14.0)
                .text_color(move || c.get().fg)
                .radius(move || c.get().radius.lg)
                .background(move || (!compact()).then(|| c.get().card))
                .border(move || if compact() { 0.0 } else { 1.0 })
                .border_color(move || c.get().border)
                .overflow(Overflow::Hidden)
                .child(
                    div()
                        .named("todo-list-announce")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || Some(heard.get()))
                        .position(Position::Absolute)
                        .size(0.0),
                )
                .child(dynamic_view(
                    move || data.with(|p| p.collapsible),
                    move |folds| {
                        let head = head(c, data, *folds, is_open);
                        let body = body(c, data, latest);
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

/// The header: the list glyph (the spinner while folded on a todo in progress), the title (the todo in progress
/// while folded), the count, the chevron when it folds, and the rail.
fn head(
    c: ChatcnHandle,
    data: Computed<TodoListProps>,
    folds: bool,
    is_open: impl Fn() -> bool + Copy + 'static,
) -> Div {
    let i = Interaction::new();
    let compact = move || data.with(|p| p.variant) == TodoListVariant::Compact;
    let folded_on = move || {
        (folds && !is_open())
            .then(|| data.with(|p| p.current().map(TodoItem::shown_title)))
            .flatten()
    };
    let count = move || {
        let (done, all) = data.with(TodoListProps::count);
        (all > 0).then(|| format!("{done} of {all}"))
    };
    let row = div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .height(move || if compact() { 32.0 } else { 40.0 })
        .padding_x(move || if compact() { 0.0 } else { 16.0 })
        .child(
            div()
                .size(16.0)
                .flex_shrink(0.0)
                .icon_size(16.0)
                .text_color(move || c.get().fg_subtle)
                .child(
                    show(
                        move || folded_on().is_some(),
                        move || task_status_glyph(TaskStatus::InProgress),
                    )
                    .or_else(move || icon(Icon::ListChecks)),
                ),
        )
        .child(
            text_bound(move || folded_on().unwrap_or_else(|| data.with(TodoListProps::shown_title)))
                .named("todo-list-title")
                .font_weight(500)
                .truncate(true)
                .min_width(0.0)
                .flex_grow(1.0),
        )
        .child(show(
            move || count().is_some(),
            move || {
                text_bound(move || count().unwrap_or_default())
                    .named("todo-list-count")
                    .aria_label(move || count().map(|n| format!("{n} done")))
                    .text_size(12.0)
                    .tabular_nums(true)
                    .flex_shrink(0.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .when(folds, |d| {
            d.child(
                icon(Icon::ChevronDown)
                    .named("todo-list-chevron")
                    .size(14.0)
                    .text_color(move || c.get().fg_subtle)
                    .rotate(move || if is_open() { 180.0 } else { 0.0 })
                    .transition(Properties::TRANSFORM)
                    .duration_ms(motion::DISCLOSE * 1000.0)
                    .ease(motion::EASE_OUT),
            )
        });
    let rail = div()
        .named("todo-list-rail")
        .aria_hidden(true)
        .display(Display::Flex)
        .gap(2.0)
        .height(2.0)
        .child(each(
            move || data.with(|p| p.items.iter().map(|t| (t.id.clone(), t.status)).collect::<Vec<_>>()),
            |(id, _)| id.clone(),
            move |row| {
                div()
                    .flex_grow(1.0)
                    .flex_basis(0.0)
                    .height(2.0)
                    .radius(1.0)
                    .background(move || segment(&c.get(), row.with_item(|(_, s)| *s)))
                    .transition(Properties::COLORS)
                    .duration_ms(motion::FAST * 1000.0)
            },
        ));
    div()
        .named("todo-list-header")
        .interaction(i)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .when(folds, |d| {
            d.cursor(Cursor::Pointer)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .radius(move || c.get().radius.lg)
        })
        .child(row)
        .child(show(
            move || data.with(|p| !p.items.is_empty()),
            move || {
                div()
                    .padding_x(move || if compact() { 0.0 } else { 16.0 })
                    .padding_bottom(8.0)
                    .child(rail.clone())
            },
        ))
}

/// The todos, then the loading line or the empty text.
fn body(c: ChatcnHandle, data: Computed<TodoListProps>, latest: Latest<TodoListProps>) -> Div {
    let compact = move || data.with(|p| p.variant) == TodoListVariant::Compact;
    // Todos present at mount appear at once; later ones fade in.
    let at_mount: Vec<String> = gui::untrack(|| data.with(|p| p.items.iter().map(|i| i.id.clone()).collect()));
    div()
        .named("todo-list-body")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .padding_x(move || if compact() { 0.0 } else { 12.0 })
        .padding_bottom(move || if compact() { 0.0 } else { 10.0 })
        .child(
            div()
                .named("todo-list-items")
                .role(Role::List)
                .aria_label(move || Some(data.with(TodoListProps::shown_title)))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(each(
                    move || data.with(|p| p.items.clone()),
                    |t| t.id.clone(),
                    move |row| item(c, data, latest, row, !at_mount.contains(&row.key())),
                )),
        )
        .child(show(
            move || data.with(|p| p.loading),
            move || {
                text("Writing todos")
                    .shimmer(motion::shimmer())
                    .named("todo-list-loading")
                    .text_size(13.0)
                    .text_color(move || c.get().fg_subtle)
                    .padding_left(move || if data.with(|p| p.items.is_empty()) { 4.0 } else { 30.0 })
                    .padding_y(6.0)
            },
        ))
        .child(show(
            move || data.with(|p| p.items.is_empty() && !p.loading),
            move || {
                text_bound(move || {
                    data.with(|p| p.empty.clone())
                        .unwrap_or_else(|| "The agent's checklist shows up here once it plans the work.".to_owned())
                })
                .named("todo-list-empty")
                .text_size(13.0)
                .text_color(move || c.get().fg_muted)
                .padding_x(4.0)
                .padding_y(8.0)
            },
        ))
}

/// One todo row.
fn item(
    c: ChatcnHandle,
    data: Computed<TodoListProps>,
    latest: Latest<TodoListProps>,
    row: gui::component::Row<TodoItem, String>,
    fresh: bool,
) -> Div {
    let status = move || row.with_item(|t| t.status);
    let struck = move || matches!(status(), TaskStatus::Done | TaskStatus::Skipped);
    div()
        .named("todo-item")
        .role(Role::ListItem)
        .aria_label(move || row.with_item(|t| Some(format!("{}: {}", t.status.label(), t.shown_title()))))
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(10.0)
        .padding_x(4.0)
        .padding_y(6.0)
        .min_width(0.0)
        .when(fresh, |d| d.animation(motion::fade_in(motion::DISCLOSE)))
        .child(
            div()
                .height(20.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .child(task_status_glyph(status)),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || row.with_item(TodoItem::shown_title))
                        .named("todo-title")
                        .line_height(LineHeight::Px(20.0))
                        .line_through(struck)
                        .font_weight(move || if status() == TaskStatus::InProgress { 500 } else { 400 })
                        .text_color(move || {
                            let t = c.get();
                            match status() {
                                TaskStatus::Done | TaskStatus::Skipped | TaskStatus::Cancelled => t.fg_subtle,
                                TaskStatus::Pending => t.fg_muted,
                                _ => t.fg,
                            }
                        })
                        .transition(Properties::COLORS)
                        .duration_ms(motion::FAST * 1000.0),
                )
                .child(show(
                    move || row.with_item(|t| t.detail.is_some()),
                    move || {
                        text_bound(move || row.with_item(|t| t.detail.clone().unwrap_or_default()))
                            .named("todo-detail")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        )
        .child(show(
            move || status() == TaskStatus::Failed && data.with(|p| p.on_retry.is_some()),
            move || {
                button(ButtonVariant::Ghost, ButtonSize::Xs)
                    .named("todo-retry")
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn todo_write_input_becomes_todos() {
        let todos = TodoItem::from_todo_write(&json!({ "todos": [
            { "content": "Read the layout", "activeForm": "Reading the layout", "status": "completed" },
            { "content": "Add the skeleton", "activeForm": "Adding the skeleton", "status": "in_progress" },
            { "content": "Run the tests", "status": "pending", "id": "t" },
            { "status": "pending" },
        ]}));
        assert_eq!(todos.len(), 3, "a todo without content is left out");
        assert_eq!(todos.first().map(|t| t.status), Some(TaskStatus::Done));
        assert_eq!(
            todos.get(1).map(TodoItem::shown_title).as_deref(),
            Some("Adding the skeleton")
        );
        assert_eq!(todos.get(2).map(|t| t.id.as_str()), Some("t"));
    }

    #[test]
    fn a_change_speaks_one_sentence() {
        let before = vec![
            TodoItem::new("a", "Read", TaskStatus::Done),
            TodoItem::new("b", "Edit", TaskStatus::InProgress),
        ];
        let now = TodoListProps::new(vec![
            TodoItem::new("a", "Read", TaskStatus::Done),
            TodoItem::new("b", "Edit", TaskStatus::Done),
        ]);
        assert_eq!(announcement(&before, &now).as_deref(), Some("Done: Edit. 2 of 2 done."));
        assert_eq!(now.shown_title(), "All done");
    }
}
