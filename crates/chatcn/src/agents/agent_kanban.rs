//! Agent kanban: issues on a board, each card with its key and title, the agent working it (its state in a word
//! beside its glyph and what it does now), its owner and its pull request. Cards drag between columns with the
//! pointer; the same move is a menu on each card, named for the issue ("Move ENG-142"), so keyboard and touch never
//! need the drag. Each column is a region named with its count. Without `on_move` the board is read only.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Bounds, Callback, ComponentElement, Computed, DragPhase, Element, Icon, Role, Signal, div, icon, text, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, MenuItem, button};

use crate::agents::glyphs;
use crate::agents::parts::Latest;
use crate::agents::session_state_badge::{SessionState, state_glyph};
use crate::conversation::initials;
use crate::primitives::menu::{menu, menu_content, menu_item, menu_trigger};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A column of the board.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct KanbanColumn {
    /// Its id, sent to `on_move`.
    pub id: String,
    /// Its title: "In review".
    pub title: String,
}

impl KanbanColumn {
    /// Column `id` titled `title`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
        }
    }
}

/// The agent working an issue.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct KanbanAgent {
    /// Its name: "Checkout fix".
    pub name: String,
    /// Its state.
    pub state: SessionState,
    /// What it does now: "Profiling createIntent".
    pub activity: Option<String>,
}

impl KanbanAgent {
    /// Agent `name` in `state`.
    #[must_use]
    pub fn new(name: impl Into<String>, state: SessionState) -> Self {
        Self {
            name: name.into(),
            state,
            activity: None,
        }
    }

    setters!(activity: Option<String>);
}

/// An issue on the board.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct KanbanIssue {
    /// Its id, sent to `on_move`.
    pub id: String,
    /// Its key: "ENG-142".
    pub key: String,
    /// Its title.
    pub title: String,
    /// The id of its column.
    pub column: String,
    /// Who owns it.
    pub owner: String,
    /// The agent working it.
    pub agent: Option<KanbanAgent>,
    /// Its pull request: "#431".
    pub pr: Option<String>,
}

impl KanbanIssue {
    /// Issue `id` keyed `key`, titled `title`, in `column`, owned by `owner`.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        key: impl Into<String>,
        title: impl Into<String>,
        column: impl Into<String>,
        owner: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            key: key.into(),
            title: title.into(),
            column: column.into(),
            owner: owner.into(),
            agent: None,
            pr: None,
        }
    }

    setters!(column: String, agent: Option<KanbanAgent>, pr: Option<String>);
}

/// What an agent kanban shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentKanbanProps {
    /// The columns, left to right.
    pub columns: Vec<KanbanColumn>,
    /// The issues.
    pub issues: Vec<KanbanIssue>,
    /// Hears a move: `(issue id, column id)`. Without it the board is read only.
    pub on_move: Option<Callback<(String, String)>>,
}

impl AgentKanbanProps {
    /// A board of `columns` holding `issues`.
    #[must_use]
    pub fn new(columns: Vec<KanbanColumn>, issues: Vec<KanbanIssue>) -> Self {
        Self {
            columns,
            issues,
            on_move: None,
        }
    }

    /// Set [`on_move`](Self::on_move): `f(issue id, column id)`.
    #[must_use]
    pub fn on_move(mut self, f: impl Fn(String, String) + 'static) -> Self {
        self.on_move = Some(Callback::new(move |(i, c): (String, String)| f(i, c)));
        self
    }
}

/// A card being dragged: its id, where the pointer started, how far it moved, and the column under it.
#[derive(Clone, Debug, PartialEq)]
struct Drag {
    id: String,
    from: (f32, f32),
    by: (f32, f32),
    over: Option<String>,
}

/// A column's width.
const COLUMN: f32 = 288.0;

/// An agent kanban showing `props` (a value, or a closure).
#[must_use]
pub fn agent_kanban<M>(props: impl IntoValue<AgentKanbanProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let drag: Signal<Option<Drag>> = Signal::new(None);
        // Where each column sits, for the drop: its id and its box.
        let boxes: Signal<Vec<(String, Bounds)>> = Signal::new(Vec::new());
        let board = Board {
            c,
            latest,
            data,
            drag,
            boxes,
        };
        div()
            .named("agent-kanban")
            .display(Display::Flex)
            .align_items(Align::Start)
            .gap(12.0)
            .overflow_x(Overflow::Scroll)
            .child(each(
                move || data.with(|p| p.columns.clone()),
                |col: &KanbanColumn| col.id.clone(),
                move |col| column(board, col),
            ))
    })
}

/// What every column and card of one board shares.
#[derive(Clone, Copy)]
struct Board {
    c: ChatcnHandle,
    latest: Latest<AgentKanbanProps>,
    data: Computed<AgentKanbanProps>,
    drag: Signal<Option<Drag>>,
    boxes: Signal<Vec<(String, Bounds)>>,
}

impl Board {
    fn read_only(self) -> bool {
        self.data.with(|p| p.on_move.is_none())
    }

    fn move_to(self, issue: String, column: String) {
        if let Some(f) = self.latest.now(|p| p.on_move.clone()) {
            let _ = f.call((issue, column));
        }
    }

    /// Whether a column with `id` is in the data now.
    fn has_column(self, id: &str) -> bool {
        gui::untrack(|| self.data.with(|p| p.columns.iter().any(|c| c.id == id)))
    }

    /// The column in the data now whose box holds `(x, y)`.
    fn column_at(self, x: f32, y: f32) -> Option<String> {
        self.boxes.with_untracked(|b| {
            b.iter()
                .filter(|(id, _)| self.has_column(id))
                .find(|(_, r)| x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height)
                .map(|(id, _)| id.clone())
        })
    }

    /// Record a column's box, dropping the boxes of columns that left the data.
    fn measured(self, id: String, r: Bounds) {
        let gone = self
            .boxes
            .with_untracked(|v| v.iter().any(|(k, _)| !self.has_column(k)));
        let changed = self
            .boxes
            .with_untracked(|v| v.iter().find(|(k, _)| *k == id).is_none_or(|(_, old)| *old != r));
        if gone || changed {
            self.boxes.update(|v| {
                v.retain(|(k, _)| self.has_column(k));
                match v.iter_mut().find(|(k, _)| *k == id) {
                    Some(slot) => slot.1 = r,
                    None => v.push((id, r)),
                }
            });
        }
    }
}

fn column(b: Board, col: gui::component::Row<KanbanColumn, String>) -> gui::Div {
    let Board { c, data, drag, .. } = b;
    let issues = move || {
        let id = col.key();
        data.with(|p| p.issues.iter().filter(|i| i.column == id).cloned().collect::<Vec<_>>())
    };
    let count = move || {
        let id = col.key();
        data.with(|p| p.issues.iter().filter(|i| i.column == id).count())
    };
    let title = move || col.with_item(|k| k.title.clone());
    let target = move || drag.with(|d| d.as_ref().and_then(|d| d.over.clone())) == Some(col.key());
    div()
        .named("agent-kanban-column")
        .role(Role::Region)
        .aria_label(move || {
            Some(match count() {
                1 => format!("{}, 1 issue", title()),
                n => format!("{}, {n} issues", title()),
            })
        })
        .width(COLUMN)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(8.0)
        .padding_bottom(12.0)
        .min_height(120.0)
        .radius(move || c.get().radius.xl)
        .background(move || c.get().bg_subtle)
        .ring(move || target().then(|| gui::Ring::new(2.0, c.get().accent)))
        .on_measured(move |gui::Placed { bounds: r, .. }| b.measured(col.key(), *r))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Between)
                .padding_x(6.0)
                .padding_y(4.0)
                .child(
                    text_bound(title)
                        .text_size(13.0)
                        .font_weight(600)
                        .text_color(move || c.get().fg),
                )
                .child(
                    text_bound(move || count().to_string())
                        .named("agent-kanban-count")
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(show(
            move || count() == 0,
            move || {
                div()
                    .named("agent-kanban-empty")
                    .display(Display::Flex)
                    .justify_content(Justify::Center)
                    .padding_y(24.0)
                    .radius(move || c.get().radius.lg)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
                    .child(text("Nothing here"))
            },
        ))
        .child(each(issues, |i: &KanbanIssue| i.id.clone(), move |row| card(b, row)))
}

/// A card: the node the pointer drags stays put (its events stay in window pixels) while its face follows.
fn card(b: Board, row: gui::component::Row<KanbanIssue, String>) -> gui::Div {
    let drag = b.drag;
    div()
        .named("agent-kanban-card")
        .role(Role::Group)
        .aria_label(move || Some(row.with_item(|i| format!("{}: {}", i.key, i.title))))
        .cursor(move || if b.read_only() { Cursor::Default } else { Cursor::Grab })
        .on_drag(move |ev| {
            if b.read_only() {
                return;
            }
            match ev.phase {
                DragPhase::Start => drag.set(Some(Drag {
                    id: row.key(),
                    from: (ev.x, ev.y),
                    by: (0.0, 0.0),
                    over: None,
                })),
                DragPhase::Move => {
                    let over = b.column_at(ev.x, ev.y);
                    drag.update(|d| {
                        if let Some(d) = d.as_mut().filter(|d| d.id == row.key()) {
                            d.by = (ev.x - d.from.0, ev.y - d.from.1);
                            d.over = over;
                        }
                    });
                }
                DragPhase::End => {
                    let over = b.column_at(ev.x, ev.y);
                    drag.set(None);
                    let here = row.item_untracked().column;
                    if let Some(to) = over.filter(|to| *to != here) {
                        b.move_to(row.key(), to);
                    }
                }
                _ => drag.set(None),
            }
        })
        .child(face(b, row))
}

/// What a card shows, moved by the drag.
fn face(b: Board, row: gui::component::Row<KanbanIssue, String>) -> gui::Div {
    let Board { c, drag, .. } = b;
    let dragging = move || drag.with(|d| d.as_ref().is_some_and(|d| d.id == row.key()));
    let by = move || drag.with(|d| d.as_ref().filter(|d| d.id == row.key()).map_or((0.0, 0.0), |d| d.by));
    let key = move || row.with_item(|i| i.key.clone());
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding(12.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || if dragging() { c.get().accent } else { c.get().border })
        .background(move || c.get().card)
        .translate_x(move || Calc::px(by().0))
        .translate_y(move || Calc::px(by().1))
        .opacity(move || if dragging() { 0.9 } else { 1.0 })
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(8.0)
                .child(
                    div()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .child(
                            text_bound(key)
                                .named("agent-kanban-key")
                                .text_size(12.0)
                                .font_family(move || c.mono())
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(
                            text_bound(move || row.with_item(|i| i.title.clone()))
                                .named("agent-kanban-title")
                                .text_size(14.0)
                                .font_weight(600)
                                .text_color(move || c.get().fg),
                        ),
                )
                // The move menu's entries are structure: keyed on the columns, the card's own and read only.
                .child(dynamic_view(
                    move || {
                        let cols = b.data.with(|p| {
                            p.columns
                                .iter()
                                .map(|k| (k.id.clone(), k.title.clone()))
                                .collect::<Vec<_>>()
                        });
                        (cols, row.with_item(|i| i.column.clone()), b.read_only())
                    },
                    move |(cols, here, read_only): &(Vec<(String, String)>, String, bool)| {
                        move_menu(b, row, cols, here, *read_only)
                    },
                )),
        )
        .child(show(
            move || row.with_item(|i| i.agent.is_some()),
            move || agent_panel(c, row),
        ))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    text_bound(move || row.with_item(|i| initials(&i.owner)))
                        .aria_hidden(true)
                        .text_size(10.0)
                        .font_weight(700)
                        .text_color(move || c.get().fg),
                )
                .child(
                    text_bound(move || row.with_item(|i| i.owner.clone()))
                        .named("agent-kanban-owner")
                        .flex_grow(1.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(show(
                    move || row.with_item(|i| i.pr.is_some()),
                    move || {
                        div()
                            .named("agent-kanban-pr")
                            .aria_label(move || {
                                Some(format!(
                                    "Pull request {}",
                                    row.with_item(|i| i.pr.clone().unwrap_or_default())
                                ))
                            })
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .icon_size(13.0)
                            .text_size(12.0)
                            .font_family(move || c.mono())
                            .text_color(move || c.get().fg_muted)
                            .child(icon(glyphs::git_pull_request()))
                            .child(text_bound(move || row.with_item(|i| i.pr.clone().unwrap_or_default())))
                    },
                )),
        )
}

/// The card's move menu: one entry per other column. Nothing when read only.
fn move_menu(
    b: Board,
    row: gui::component::Row<KanbanIssue, String>,
    cols: &[(String, String)],
    here: &str,
    read_only: bool,
) -> Element {
    if read_only {
        return div().into_element();
    }
    let c = b.c;
    let mut content = menu_content();
    for (id, title) in cols.iter().filter(|(id, _)| id != here) {
        let to = id.clone();
        content = content.child(
            menu_item(id, MenuItem::default())
                .on_select(move |_| b.move_to(row.key(), to.clone()))
                .child(text(format!("Move to {title}"))),
        );
    }
    menu()
        .child(menu_trigger(
            button(ButtonVariant::Ghost, ButtonSize::IconSm)
                .named("agent-kanban-move")
                .into_div()
                .aria_label(move || Some(format!("Move {}", row.with_item(|i| i.key.clone()))))
                .text_color(move || c.get().fg_subtle)
                .child(icon(Icon::ArrowRight)),
        ))
        .child(content)
        .into_element()
}

/// The agent working the card: its name, its state and what it does now.
fn agent_panel(c: ChatcnHandle, row: gui::component::Row<KanbanIssue, String>) -> gui::Div {
    let agent = move || row.with_item(|i| i.agent.clone());
    let state = move || agent().map_or(SessionState::Pending, |a| a.state);
    div()
        .named("agent-kanban-agent")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .padding_x(10.0)
        .padding_y(8.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .child(
                    div()
                        .aria_hidden(true)
                        .icon_size(13.0)
                        .text_color(move || c.get().fg_subtle)
                        .child(icon(Icon::Bot)),
                )
                .child(
                    text_bound(move || agent().map(|a| a.name).unwrap_or_default())
                        .flex_grow(1.0)
                        .text_size(12.0)
                        .font_weight(600)
                        .text_color(move || c.get().fg),
                )
                .child(state_glyph(c, "agent-kanban-glyph", state, 13.0))
                .child(
                    text_bound(move || state().label().to_owned())
                        .named("agent-kanban-state")
                        .text_size(12.0)
                        .font_weight(600)
                        .text_color(move || c.get().fg),
                ),
        )
        .child(show(
            move || agent().is_some_and(|a| a.activity.is_some()),
            move || {
                text_bound(move || agent().and_then(|a| a.activity).unwrap_or_default())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
}
