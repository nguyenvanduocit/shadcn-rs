//! A task board with keyed moves and cancellable keyboard grabs.
use super::b31_parts::{AppWidgetStatus, list, shell, unit_action};
use super::widget_skeletons::{action, column, heading, line, row, status};
use gui::prelude::*;
use gui::{Computed, Element, FocusHandle, NamedKey, Signal, TextField};

/// A workflow column.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KanbanColumn {
    /// Stable column ID.
    pub id: String,
    /// Column label.
    pub title: String,
    /// Work in progress limit.
    pub limit: Option<usize>,
}
/// A task with stable board identity.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KanbanTask {
    /// Task ID.
    pub id: String,
    /// Accessible title.
    pub title: String,
    /// Current column ID.
    pub column: String,
    /// Assigned person.
    pub assignee: String,
    /// Due date text.
    pub due: String,
    /// Meaning of the due date.
    pub due_tone: String,
    /// Highlight a newly added task.
    pub is_new: bool,
}
/// Origin and destination of a board move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KanbanMove {
    /// Task ID.
    pub id: String,
    /// Previous column.
    pub from: String,
    /// Destination column.
    pub to: String,
    /// Destination position in its column.
    pub position: usize,
}
/// Workflow, task model and add behavior.
#[derive(Clone)]
#[non_exhaustive]
pub struct KanbanWidgetProps {
    /// Title.
    pub title: String,
    /// Columns.
    pub columns: gui::value::Value<Vec<KanbanColumn>>,
    /// Tasks.
    pub tasks: gui::Bind<Vec<KanbanTask>>,
    /// On move.
    pub on_move: Option<gui::Callback<KanbanMove>>,
    /// On add.
    pub on_add: Option<gui::Callback<(String, String), Option<KanbanTask>>>,
    /// Status.
    pub status: gui::value::Value<AppWidgetStatus>,
    /// Disabled.
    pub disabled: gui::value::Value<bool>,
    /// On retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// On expand.
    pub on_expand: Option<gui::Callback<()>>,
    /// Error.
    pub error: String,
}
impl Default for KanbanWidgetProps {
    fn default() -> Self {
        Self {
            title: "Board".to_owned(),
            columns: gui::value::Value::Fixed(Vec::new()),
            tasks: Default::default(),
            on_move: None,
            on_add: Default::default(),
            status: gui::value::Value::Fixed(AppWidgetStatus::Ready),
            disabled: gui::value::Value::Fixed(false),
            on_retry: None,
            on_expand: None,
            error: "The board did not load.".to_owned(),
        }
    }
}
impl KanbanWidgetProps {
    setters!(title: String, on_add: Option<gui::Callback<(String,String),Option<KanbanTask>>>, error: String);
    /// Set the columns.
    pub fn columns<M>(mut self, v: impl gui::value::IntoValue<Vec<KanbanColumn>, M>) -> Self {
        self.columns = v.into_value();
        self
    }
    /// Set the controlled or default tasks.
    pub fn tasks(mut self, v: impl Into<gui::Bind<Vec<KanbanTask>>>) -> Self {
        self.tasks = v.into();
        self
    }
    /// Set the on move callback.
    pub fn on_move(mut self, f: impl Fn(KanbanMove) + 'static) -> Self {
        self.on_move = Some(gui::Callback::new(f));
        self
    }
    /// Set the status.
    pub fn status<M>(mut self, v: impl gui::value::IntoValue<AppWidgetStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }
    /// Set the disabled.
    pub fn disabled<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.disabled = v.into_value();
        self
    }
    /// Set the on retry callback.
    pub fn on_retry(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(f));
        self
    }
    /// Set the on expand callback.
    pub fn on_expand(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_expand = Some(gui::Callback::new(f));
        self
    }
}

fn moved(tasks: &[KanbanTask], id: &str, to: &str, position: usize) -> Option<(Vec<KanbanTask>, KanbanMove)> {
    let mut result = tasks.to_vec();
    let at = result.iter().position(|t| t.id == id)?;
    let mut task = result.remove(at);
    let from = task.column.clone();
    task.column = to.to_owned();
    let position = position.min(result.iter().filter(|t| t.column == to).count());
    let insert = result
        .iter()
        .enumerate()
        .filter(|(_, t)| t.column == to)
        .nth(position)
        .map_or_else(|| result.len(), |(index, _)| index);
    result.insert(insert, task);
    Some((
        result,
        KanbanMove {
            id: id.to_owned(),
            from,
            to: to.to_owned(),
            position,
        },
    ))
}
/// Mount the board.
pub fn kanban_widget(props: KanbanWidgetProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let columns = Computed::new(move || crate::read(&p.columns));
        let tasks = gui::use_model(p.tasks);
        let load = Computed::new(move || crate::read(&p.status));
        let disabled = Computed::new(move || crate::read(&p.disabled));
        let editable = move || !disabled.get() && load.get() == AppWidgetStatus::Ready;
        let move_cb = p.on_move;
        let move_task = std::rc::Rc::new(move |id: &str, to: &str, at: usize| {
            if !editable() {
                return false;
            }
            let Some(all) = tasks.get_untracked() else {
                return false;
            };
            if let Some((next, change)) = moved(&all, id, to, at) {
                if next == all {
                    return false;
                }
                tasks.set(next);
                if let Some(callback) = &move_cb {
                    callback.call(change);
                }
                return true;
            }
            false
        });
        let locations = Signal::new(std::collections::BTreeMap::<String, gui::Bounds>::new());
        let grabbed = Signal::new(None::<(String, String, usize)>);
        let active = Signal::new(None::<String>);
        let notice = Signal::new(None::<String>);
        let members = gui::Members::<(String, FocusHandle)>::new();
        let reset_focus = Signal::new(false);
        members.on_laid_out(move |items| {
            if reset_focus.get_untracked()
                && let Some(id) = active.get_untracked()
                && let Some((_, focus)) = items.iter().find(|(item, _)| item == &id)
            {
                reset_focus.set(false);
                focus.focus();
            }
        });
        let direction = primitives::use_direction(None);
        let create = p.on_add;
        let board = gui::component::each(
            move || columns.get(),
            |column| column.id.clone(),
            move |lane| {
                let id = lane.key();
                let measured = id.clone();
                let view_id = id.clone();
                let visible = Computed::new(move || {
                    tasks
                        .with(|tasks| tasks.iter().filter(|task| task.column == view_id).cloned().collect())
                        .unwrap_or_default()
                });
                let add = create.clone();
                let members = members.clone();
                let move_task = move_task.clone();
                let cards = list(
                    visible,
                    |task| task.id.clone(),
                    58.0,
                    345.0,
                    move |task| {
                        let focus = FocusHandle::new();
                        let drag = Signal::new(None::<(f32, f32)>);
                        let dragging = Signal::new(false);
                        let dropper = move_task.clone();
                        let key_move = move_task.clone();
                        let advance = move_task.clone();
                        let nav_members = members.clone();
                        let nav = move |event: &gui::KeyEvent| {
                            let Some(task) = task.get_untracked() else {
                                return false;
                            };
                            let all = tasks.get_untracked().unwrap_or_default();
                            let current = all
                                .iter()
                                .filter(|row| row.column == task.column)
                                .position(|row| row.id == task.id)
                                .unwrap_or(0);
                            if event.is(NamedKey::Escape)
                                && let Some((id, from, position)) = grabbed.get_untracked()
                            {
                                grabbed.set(None);
                                key_move(&id, &from, position);
                                notice.set(Some("Move cancelled".to_owned()));
                                return true;
                            }
                            if (event.is(NamedKey::Enter) || event.is(NamedKey::Space)) && editable() {
                                if grabbed.get_untracked().is_some() {
                                    grabbed.set(None);
                                    notice.set(Some(format!("Dropped {}", task.title)));
                                } else {
                                    grabbed.set(Some((task.id.clone(), task.column.clone(), current)));
                                    notice.set(Some(format!("Picked up {}", task.title)));
                                }
                                return true;
                            }
                            let left = event.is(NamedKey::ArrowLeft);
                            let right = event.is(NamedKey::ArrowRight);
                            let up = event.is(NamedKey::ArrowUp);
                            let down = event.is(NamedKey::ArrowDown);
                            if !(left || right || up || down) {
                                return false;
                            }
                            let lane = columns.get();
                            let destination = if left || right {
                                let Some(index) = lane.iter().position(|lane| lane.id == task.column) else {
                                    return true;
                                };
                                let earlier = left != (direction.get() == Direction::Rtl);
                                let from = if earlier {
                                    index.saturating_sub(1)
                                } else {
                                    index.saturating_add(1)
                                };
                                lane.get(from)
                                    .map_or_else(|| task.column.clone(), |lane| lane.id.clone())
                            } else {
                                task.column.clone()
                            };
                            let pos = if up {
                                current.saturating_sub(1)
                            } else if down {
                                current.saturating_add(1)
                            } else {
                                current
                            };
                            if grabbed.with(|g| g.as_ref().is_some_and(|(id, _, _)| id == &task.id)) {
                                active.set(Some(task.id.clone()));
                                if key_move(&task.id, &destination, pos) {
                                    reset_focus.set(true);
                                    let title = lane
                                        .iter()
                                        .find(|lane| lane.id == destination)
                                        .map_or(destination.as_str(), |lane| lane.title.as_str());
                                    notice.set(Some(format!("Moved to {title}, position {}", pos.saturating_add(1))));
                                }
                            } else if let Some(target) = all.iter().filter(|task| task.column == destination).nth(pos) {
                                active.set(Some(target.id.clone()));
                                if let Some(handle) = nav_members.with(|items| {
                                    items.iter().find(|(id, _)| id == &target.id).map(|(_, focus)| *focus)
                                }) {
                                    handle.focus();
                                }
                            }
                            true
                        };
                        let identify =
                            move || task.with(|task| task.as_ref().map_or_else(String::new, |task| task.id.clone()));
                        let c = crate::use_chatcn();
                        row()
                            .named("kanban-task")
                            .role(gui::Role::ListItem)
                            .focusable()
                            .track_focus(focus)
                            .member(&members, move || (identify(), focus))
                            .tab_stop(move || {
                                active
                                    .get()
                                    .or_else(|| tasks.with(|all| all.first().map(|task| task.id.clone())).flatten())
                                    .as_ref()
                                    == Some(&identify())
                            })
                            .on_key_down(nav)
                            .aria_description("Space to pick up or drop. Arrow keys move. Escape cancels.")
                            .aria_label(move || {
                                task.with(|task| {
                                    task.as_ref().map(|t| {
                                        format!(
                                            "{} {} {} {}",
                                            t.title,
                                            t.assignee,
                                            t.due,
                                            if t.is_new { "New" } else { "" }
                                        )
                                    })
                                })
                            })
                            .padding(8.0)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .radius(move || c.get().radius.md)
                            .background(move || if dragging.get() { c.get().inset } else { c.get().card })
                            .on_click(move |_| active.set(Some(identify())))
                            .on_drag(move |event| {
                                if !editable() || event.on_control {
                                    return;
                                }
                                match event.phase {
                                    gui::DragPhase::Start => {
                                        drag.set(Some((event.x, event.y)));
                                        dragging.set(false);
                                    }
                                    gui::DragPhase::Move => {
                                        if drag.get_untracked().is_some_and(|(x, y)| {
                                            (event.x - x).hypot(event.y - y) > primitives::carousel::CLICK_SLOP
                                        }) {
                                            gui::interact::claim_press();
                                            dragging.set(true);
                                        }
                                    }
                                    gui::DragPhase::End => {
                                        if dragging.get_untracked()
                                            && let Some(task) = task.get_untracked()
                                        {
                                            let target = locations.with_untracked(|locations| {
                                                locations
                                                    .iter()
                                                    .find(|(_, b)| {
                                                        event.x >= b.x
                                                            && event.x <= b.x + b.width
                                                            && event.y >= b.y
                                                            && event.y <= b.y + b.height
                                                    })
                                                    .map(|(id, _)| id.clone())
                                            });
                                            if let Some(id) = target {
                                                dropper(&task.id, &id, usize::MAX);
                                            }
                                        }
                                        drag.set(None);
                                        dragging.set(false);
                                    }
                                    gui::DragPhase::Cancel => {
                                        drag.set(None);
                                        dragging.set(false);
                                    }
                                }
                            })
                            .child(
                                column()
                                    .flex_grow(1.0)
                                    .child(line(move || {
                                        task.with(|task| task.as_ref().map_or_else(String::new, |t| t.title.clone()))
                                    }))
                                    .child(line(move || {
                                        task.with(|task| {
                                            task.as_ref().map_or_else(String::new, |t| {
                                                format!("{} · {} {}", t.assignee, t.due, t.due_tone)
                                            })
                                        })
                                    })),
                            )
                            .child(
                                action(
                                    "kanban-advance",
                                    || "→".to_owned(),
                                    move || {
                                        if let Some(task) = task.get_untracked()
                                            && let Some(next) = columns.with(|columns| {
                                                columns.iter().skip_while(|lane| lane.id != task.column).nth(1).cloned()
                                            })
                                        {
                                            advance(&task.id, &next.id, usize::MAX);
                                        }
                                    },
                                )
                                .aria_label(move || {
                                    task.with(|task| task.as_ref().map(|task| format!("Advance {}", task.title)))
                                })
                                .disabled(move || {
                                    !editable()
                                        || task.with(|task| {
                                            task.as_ref().is_none_or(|task| {
                                                columns.with(|columns| {
                                                    columns.last().is_none_or(|lane| lane.id == task.column)
                                                })
                                            })
                                        })
                                }),
                            )
                    },
                );
                let mut view = column()
                    .min_width(160.0)
                    .role(gui::Role::Region)
                    .aria_label(move || Some(lane.with_item(|lane| lane.title.clone())))
                    .on_measured(move |gui::Placed { bounds, .. }| {
                        if locations.with_untracked(|all| all.get(&measured) != Some(bounds)) {
                            locations.update(|all| {
                                all.insert(measured.clone(), *bounds);
                            });
                        }
                    })
                    .child(heading(move || lane.with_item(|lane| lane.title.clone())))
                    .child(line(move || {
                        lane.with_item(|lane| {
                            lane.limit.map_or_else(
                                || format!("{} tasks", visible.with(Vec::len)),
                                |limit| format!("{} of {limit} tasks", visible.with(Vec::len)),
                            )
                        })
                    }))
                    .child(gui::component::show(
                        move || visible.with(Vec::is_empty),
                        || line(|| "No tasks".to_owned()),
                    ))
                    .child(cards);
                if let Some(add) = add {
                    let field = TextField::new("");
                    view = view
                        .child(
                            shadcn::input()
                                .field(field)
                                .placeholder("Task title")
                                .read_only(move || !editable()),
                        )
                        .child(
                            action(
                                "kanban-add",
                                || "Add task".to_owned(),
                                move || {
                                    if !editable() {
                                        return;
                                    }
                                    let title = field.text();
                                    if title.trim().is_empty() {
                                        return;
                                    }
                                    if let Some(mut task) = add.call((id.clone(), title)).flatten() {
                                        if task.id.is_empty()
                                            || tasks
                                                .with(|all| all.iter().any(|old| old.id == task.id))
                                                .unwrap_or(true)
                                        {
                                            return;
                                        }
                                        task.column.clone_from(&id);
                                        tasks.update(|all| all.push(task));
                                        field.set_text("");
                                    }
                                },
                            )
                            .disabled(move || !editable() || field.with_value(|title| title.trim().is_empty())),
                        );
                }
                view
            },
        );
        let mut view = column()
            .child(heading(move || p.title.clone()))
            .child(line(move || {
                let last = columns.with(|cols| cols.last().map(|col| col.id.clone()));
                tasks
                    .with(|tasks| {
                        format!(
                            "{} tasks · {} done",
                            tasks.len(),
                            tasks.iter().filter(|task| last.as_ref() == Some(&task.column)).count()
                        )
                    })
                    .unwrap_or_default()
            }))
            .child(row().flex_wrap(false).overflow_x(Overflow::Scroll).child(board))
            .child(status("kanban-status", move || notice.get()));
        if p.on_expand.is_some() {
            view = view.child(unit_action("kanban-expand", "Expand", p.on_expand));
        }
        shell(
            "kanban-widget",
            move || load.get(),
            move || p.error.clone(),
            p.on_retry,
            view,
        )
    })
    .into_element()
}
