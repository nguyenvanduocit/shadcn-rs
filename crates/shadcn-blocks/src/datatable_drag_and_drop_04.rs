use std::collections::BTreeSet;

use gui::events::NamedKey;
use gui::prelude::*;
use gui::{Computed, Div, DragEvent, DragPhase, Icon, Signal, div, icon, text, text_bound};
use jiff::civil::Date;
use shadcn::theme::{ColorRole, use_theme};
use shadcn::{
    BadgeVariant, ButtonSize, ButtonVariant, MenuItem, TableRow, badge, button, dropdown_menu,
    dropdown_menu_checkbox_item, dropdown_menu_content, dropdown_menu_item, dropdown_menu_trigger, table,
    table_body_each, table_cell, table_head, table_header, table_row,
};

const ROW_HEIGHT: f32 = 52.0;
const PREVIEW_LIMIT: usize = 3;
/// The fixed columns (handle, effort, actions), as `width` on their heads;
/// the table container sizes the rest by their cells (D352).
const FIXED: [Option<f32>; 7] = [Some(48.0), None, None, None, None, Some(68.0), Some(72.0)];

/// The three groups on the release board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TaskStatus {
    ToDo,
    InProgress,
    Done,
}

impl TaskStatus {
    const ALL: [Self; 3] = [Self::ToDo, Self::InProgress, Self::Done];

    fn label(self) -> &'static str {
        match self {
            Self::ToDo => "To do",
            Self::InProgress => "In progress",
            Self::Done => "Done",
        }
    }
}

/// Task urgency, from highest to lowest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TaskPriority {
    Urgent,
    High,
    Normal,
    Low,
}

impl TaskPriority {
    const ALL: [Self; 4] = [Self::Urgent, Self::High, Self::Normal, Self::Low];

    fn code(self) -> &'static str {
        match self {
            Self::Urgent => "P0",
            Self::High => "P1",
            Self::Normal => "P2",
            Self::Low => "P3",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Urgent => "P0 · Urgent",
            Self::High => "P1 · High",
            Self::Normal => "P2 · Normal",
            Self::Low => "P3 · Low",
        }
    }

    fn accent(self) -> ColorRole {
        match self {
            Self::Urgent => ColorRole::Destructive,
            Self::High => ColorRole::Chart1,
            Self::Normal => ColorRole::Chart2,
            Self::Low => ColorRole::MutedForeground,
        }
    }
}

/// One release-board record. The caller assigns a unique, stable ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub assignee: String,
    pub priority: TaskPriority,
    pub status: TaskStatus,
    pub due: Option<Date>,
    pub effort: u32,
}

/// An editable release board. Dropping a row or choosing a move action updates
/// the caller's task signal. Reset restores the records captured at mount.
/// The caller supplies today's civil date so overdue badges can follow the app's clock.
pub fn datatable_drag_and_drop_04(tasks: Signal<Vec<Task>>, today: Signal<Date>) -> impl IntoElement {
    gui::component::once::component(move || {
        let initial = tasks.get_untracked();
        let board = Board {
            tasks,
            today,
            sort: Signal::new(Sort::Manual),
            priorities: Signal::new(BTreeSet::new()),
            assignees: Signal::new(BTreeSet::new()),
            collapsed: Signal::new(Vec::new()),
            expanded: Signal::new(Vec::new()),
            drag: Signal::new(None),
        };
        board.view(initial)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sort {
    Manual,
    Due,
    Priority,
    Effort,
}

impl Sort {
    const ALL: [Self; 4] = [Self::Manual, Self::Due, Self::Priority, Self::Effort];

    fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::Due => "Due date",
            Self::Priority => "Priority",
            Self::Effort => "Effort",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Line {
    Group(TaskStatus),
    Task(u64),
    More(TaskStatus),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Drag {
    task: u64,
    target: Option<Line>,
}

/// The names the assignee menu lists. A menu's rows are fixed when it is made, so other names are another menu.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Names(BTreeSet<String>);

impl gui::component::Choice for Names {}

#[derive(Clone, Copy)]
struct Board {
    tasks: Signal<Vec<Task>>,
    today: Signal<Date>,
    sort: Signal<Sort>,
    priorities: Signal<BTreeSet<TaskPriority>>,
    assignees: Signal<BTreeSet<String>>,
    collapsed: Signal<Vec<TaskStatus>>,
    expanded: Signal<Vec<TaskStatus>>,
    drag: Signal<Option<Drag>>,
}

impl Board {
    fn matching(self) -> Vec<Task> {
        let priorities = self.priorities.get();
        self.assignees.with(|assignees| {
            self.tasks.with(|tasks| {
                tasks
                    .iter()
                    .filter(|task| {
                        (priorities.is_empty() || priorities.contains(&task.priority))
                            && (assignees.is_empty() || assignees.contains(&task.assignee))
                    })
                    .cloned()
                    .collect()
            })
        })
    }

    fn lines(self, mut tasks: Vec<Task>) -> Vec<Line> {
        match self.sort.get() {
            Sort::Manual => {}
            Sort::Due => tasks.sort_by_key(|task| (task.due.is_none(), task.due)),
            Sort::Priority => tasks.sort_by_key(|task| task.priority),
            Sort::Effort => tasks.sort_by_key(|task| std::cmp::Reverse(task.effort)),
        }
        let collapsed = self.collapsed.get();
        let expanded = self.expanded.get();
        let mut lines = Vec::new();
        for status in TaskStatus::ALL {
            lines.push(Line::Group(status));
            if collapsed.contains(&status) {
                continue;
            }
            let group = tasks.iter().filter(|task| task.status == status);
            if expanded.contains(&status) {
                lines.extend(group.map(|task| Line::Task(task.id)));
                lines.push(Line::More(status));
            } else {
                lines.extend(group.clone().take(PREVIEW_LIMIT).map(|task| Line::Task(task.id)));
                if group.count() > PREVIEW_LIMIT {
                    lines.push(Line::More(status));
                }
            }
        }
        lines
    }

    fn move_task(self, id: u64, target: Line) {
        if target == Line::Task(id) {
            return;
        }
        self.tasks.update(|tasks| {
            let Some(from) = tasks.iter().position(|task| task.id == id) else {
                return;
            };
            let Some(source) = tasks.get(from) else { return };
            let (status, anchor) = match target {
                Line::Group(status) | Line::More(status) => (status, None),
                Line::Task(other) => {
                    let Some(index) = tasks.iter().position(|task| task.id == other) else {
                        return;
                    };
                    let Some(destination) = tasks.get(index) else { return };
                    if source.status == destination.status && self.sort.get() != Sort::Manual {
                        return;
                    }
                    let after = source.status == destination.status && from < index;
                    (destination.status, Some((other, after)))
                }
            };
            let mut task = tasks.remove(from);
            task.status = status;
            let to = match anchor {
                Some((other, after)) => tasks
                    .iter()
                    .position(|task| task.id == other)
                    .map_or(tasks.len(), |index| index.saturating_add(usize::from(after))),
                None => tasks
                    .iter()
                    .rposition(|task| task.status == status)
                    .map_or(tasks.len(), |index| index.saturating_add(1)),
            };
            tasks.insert(to, task);
        });
    }

    fn dragged(self, id: u64, lines: Computed<Vec<Line>>, event: &DragEvent) {
        if event.phase == DragPhase::Cancel {
            if self.drag.get().is_some_and(|drag| drag.task == id) {
                self.drag.set(None);
            }
            return;
        }
        if event.phase != DragPhase::Start && !self.drag.get().is_some_and(|drag| drag.task == id) {
            return;
        }
        let target = lines.with(|lines| {
            // Every line shares one height and the handle is centered in its line.
            // Use the current bounds so scrolling during a drag keeps the same geometry.
            let mut offset = event.y - (event.bounds.y + event.bounds.height * 0.5);
            let source = lines.iter().position(|line| *line == Line::Task(id))?;
            let mut index = source;
            while offset >= ROW_HEIGHT * 0.5 {
                index = index.checked_add(1)?;
                lines.get(index)?;
                offset -= ROW_HEIGHT;
            }
            while offset < -ROW_HEIGHT * 0.5 {
                index = index.checked_sub(1)?;
                offset += ROW_HEIGHT;
            }
            lines.get(index).copied()
        });
        if event.phase == DragPhase::End {
            self.drag.set(None);
            if let Some(target) = target {
                self.move_task(id, target);
            }
        } else {
            self.drag.set(Some(Drag { task: id, target }));
        }
    }

    fn view(self, initial: Vec<Task>) -> Div {
        let theme = use_theme();
        let matches = Computed::new(move || self.matching());
        let lines = Computed::new(move || self.lines(matches.get()));
        let header = table_header([table_row(false).height(40.0).children(
            ["", "Task", "Assignee", "Priority", "Due", "Effort", "Actions"]
                .into_iter()
                .zip(FIXED)
                .map(|(label, width)| table_head(label).when_some(width, |h, w| h.width(w))),
        )]);
        let body = table_body_each(
            move || lines.get(),
            |line| *line,
            move |row| {
                let line = row.key();
                let root = table_row(move || {
                    self.drag.get().and_then(|drag| drag.target) == Some(line)
                })
                .height(ROW_HEIGHT);
                match line {
                    Line::Group(status) => self.group(root, matches, status),
                    Line::More(status) => self.more(root, matches, status),
                    Line::Task(id) => self.task_row(root, id, lines),
                }
            },
        );

        div()
            .named("datatable-drag-and-drop-04")
            .width(pct(100.0))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .text_color(move || theme.color(ColorRole::Foreground))
            .child(
                toolbar()
                    .justify_content(Justify::Between)
                    .child(
                        div()
                            .child(
                                text("Release board")
                                    .role(gui::Role::Heading)
                                    .text_size(24.0)
                                    .font_weight(650),
                            )
                            .child(text("Drag tasks to reorder them or move them to another status.").text_size(13.0)),
                    )
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .on_click(move |_| {
                                self.drag.set(None);
                                self.tasks.set(initial.clone());
                                self.priorities.set(BTreeSet::new());
                                self.assignees.set(BTreeSet::new());
                                self.sort.set(Sort::Manual);
                                self.collapsed.set(Vec::new());
                                self.expanded.set(Vec::new());
                            })
                            .child("Reset board"),
                    ),
            )
            .child(self.filters())
            .child(
                // A row group takes the table's width, so the minimum is
                // the table's (its content box, 730, plus its border).
                table()
                    .border(1.0)
                    .border_color(move || theme.color(ColorRole::Border))
                    .radius(10.0)
                    .min_width(732.0)
                    .child(header)
                    .child(body),
            )
            .child(text_bound(move || {
                let today = self.today.get();
                self.tasks.with(|tasks| {
                    let done = tasks.iter().filter(|task| task.status == TaskStatus::Done).count();
                    let overdue = tasks.iter().filter(|task| is_overdue(task, today)).count();
                    format!("{done} of {} tasks done · {overdue} overdue", tasks.len())
                })
            }))
    }

    fn filters(self) -> Div {
        let sort = dropdown_menu()
            .child(dropdown_menu_trigger(
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .child(text_bound(move || format!("Sort: {}", self.sort.get().label()))),
            ))
            .child(dropdown_menu_content().children(Sort::ALL.map(|sort| {
                dropdown_menu_item(sort.label(), MenuItem::default())
                    .on_select(move |_| self.sort.set(sort))
                    .child(if sort == Sort::Manual {
                        "Manual order".to_owned()
                    } else {
                        format!("By {}", sort.label().to_lowercase())
                    })
            })));

        let assignees = gui::component::dynamic_view(
            move || {
                self.tasks
                    .with(|tasks| Names(tasks.iter().map(|task| task.assignee.clone()).collect()))
            },
            move |Names(names)| {
                let options = names.iter().cloned().map(|name| {
                    let checked_name = name.clone();
                    dropdown_menu_checkbox_item(&name, false)
                        .checked(move || self.assignees.with(|names| names.contains(&checked_name)))
                        .on_change(move |checked| {
                            self.assignees.update(|names| {
                                if checked {
                                    names.insert(name.clone());
                                } else {
                                    names.remove(&name);
                                }
                            });
                        })
                });
                dropdown_menu()
                    .child(dropdown_menu_trigger(
                        button(ButtonVariant::Outline, ButtonSize::Sm).child(text_bound(move || {
                            self.assignees.with(|names| match names.len() {
                                0 => "Everyone".to_owned(),
                                1 => names.iter().next().cloned().unwrap_or_default(),
                                count => format!("{count} assignees"),
                            })
                        })),
                    ))
                    .child(dropdown_menu_content().children(options))
            },
        );

        toolbar()
            .child(text("Priority"))
            .children(TaskPriority::ALL.map(|priority| {
                shadcn::toggle(shadcn::ToggleVariant::Outline, shadcn::ToggleSize::Sm)
                    .pressed(move || self.priorities.with(|items| items.contains(&priority)))
                    .on_change(move |pressed: bool| {
                        self.priorities.update(|items| {
                            if pressed {
                                items.insert(priority);
                            } else {
                                items.remove(&priority);
                            }
                        });
                    })
                    .child(priority.code())
            }))
            .child(text("Assignee"))
            .child(assignees)
            .child(sort)
    }

    fn group(self, root: TableRow, matches: Computed<Vec<Task>>, status: TaskStatus) -> TableRow {
        let theme = use_theme();
        let is_collapsed = move || self.collapsed.with(|items| items.contains(&status));
        root.named("release-group")
            .background(move || theme.color(ColorRole::Muted).opacity(0.4))
            .child(
                table_cell(
                    toolbar()
                        .child(
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .aria_expanded(move || Some(!is_collapsed()))
                                .aria_label(move || {
                                    Some(format!(
                                        "{} {}",
                                        if is_collapsed() { "Show" } else { "Hide" },
                                        status.label()
                                    ))
                                })
                                .on_click(move |_| toggle_status(self.collapsed, status))
                                .child(icon(Icon::ChevronRight).rotate(move || if is_collapsed() { 0.0 } else { 90.0 }))
                                .child(status.label()),
                        )
                        .child(text_bound(move || {
                            let (count, effort) = group_totals(matches, status);
                            format!("{count} tasks · {effort} pts")
                        })),
                )
                .grid_column_span(7),
            )
    }

    fn more(self, root: TableRow, matches: Computed<Vec<Task>>, status: TaskStatus) -> TableRow {
        root.child(
            table_cell(
                button(ButtonVariant::Ghost, ButtonSize::Sm)
                    .on_click(move |_| toggle_status(self.expanded, status))
                    .child(text_bound(move || {
                        if self.expanded.with(|items| items.contains(&status)) {
                            "Show fewer".to_owned()
                        } else {
                            let count = group_totals(matches, status).0.saturating_sub(PREVIEW_LIMIT);
                            format!("Show {count} more")
                        }
                    })),
            )
            .grid_column_span(7),
        )
    }

    fn task_row(self, root: TableRow, id: u64, lines: Computed<Vec<Line>>) -> TableRow {
        let theme = use_theme();
        let task = Computed::new(move || {
            self.tasks
                .with(|tasks| tasks.iter().find(|task| task.id == id).cloned())
        });
        let overdue = Computed::new(move || {
            let today = self.today.get();
            task.with(|task| task.as_ref().is_some_and(|task| is_overdue(task, today)))
        });
        let handle = button(ButtonVariant::Ghost, ButtonSize::IconSm)
            .named("release-drag-handle")
            .aria_label(move || task.with(|task| task.as_ref().map(|task| format!("Drag {}", task.title))))
            .cursor(Cursor::Grab)
            .on_drag(move |event| self.dragged(id, lines, event))
            .on_key_down(move |event| {
                let up = event.is(NamedKey::ArrowUp);
                if !up && !event.is(NamedKey::ArrowDown) {
                    return false;
                }
                let target = lines.with(|lines| {
                    let index = lines.iter().position(|line| *line == Line::Task(id))?;
                    if up {
                        lines.get(index.checked_sub(1)?).copied()
                    } else {
                        lines.get(index.checked_add(1)?).copied()
                    }
                });
                if let Some(Line::Task(other)) = target {
                    self.move_task(id, Line::Task(other));
                }
                true
            })
            .child(icon(Icon::GripVertical));
        let actions = dropdown_menu()
            .child(dropdown_menu_trigger(
                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                    .named("release-task-actions")
                    .aria_label(move || {
                        task.with(|task| task.as_ref().map(|task| format!("Actions for {}", task.title)))
                    })
                    .child(icon(Icon::Ellipsis)),
            ))
            .child(dropdown_menu_content().children(TaskStatus::ALL.map(|status| {
                dropdown_menu_item(status.label(), MenuItem::default())
                    .on_select(move |_| self.move_task(id, Line::Group(status)))
                    .child(format!("Move to {}", status.label()))
            })));
        root.named("release-task")
            .child(table_cell(handle).align_items(Align::Center))
            .child(table_cell(
                div()
                    .child(
                        text_bound(move || {
                            task.with(|task| task.as_ref().map(|task| task.title.clone()).unwrap_or_default())
                        })
                        .font_weight(550)
                        .truncate(true),
                    )
                    .child(text(format!("TSK-{id}")).text_size(11.0)),
            ))
            .child(table_cell(
                text_bound(move || {
                    task.with(|task| task.as_ref().map(|task| task.assignee.clone()).unwrap_or_default())
                })
                .truncate(true),
            ))
            .child(table_cell(
                badge(BadgeVariant::Outline)
                    .align_self(Align::Start)
                    .icon_start(icon(Icon::CircleDot).text_color(move || {
                        let role = task.with(|task| {
                            task.as_ref()
                                .map_or(ColorRole::MutedForeground, |task| task.priority.accent())
                        });
                        theme.color(role)
                    }))
                    .child(text_bound(move || {
                        task.with(|task| task.as_ref().map_or("", |task| task.priority.label()).to_owned())
                    })),
            ))
            .child(table_cell(
                text_bound(move || {
                    let date = task.with(|task| {
                        task.as_ref()
                            .and_then(|task| task.due)
                            .map_or_else(|| "—".to_owned(), |due| due.strftime("%b %-d").to_string())
                    });
                    if overdue.get() {
                        format!("{date} · Overdue")
                    } else {
                        date
                    }
                })
                .text_color(move || {
                    theme.color(if overdue.get() {
                        ColorRole::Destructive
                    } else {
                        ColorRole::Foreground
                    })
                }),
            ))
            .child(table_cell(text_bound(move || {
                task.with(|task| {
                    task.as_ref()
                        .map(|task| format!("{} pts", task.effort))
                        .unwrap_or_default()
                })
            })))
            .child(table_cell(actions))
    }
}

fn toolbar() -> Div {
    div()
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .gap(8.0)
}

fn is_overdue(task: &Task, today: Date) -> bool {
    task.status != TaskStatus::Done && task.due.is_some_and(|due| due < today)
}

fn toggle_status(signal: Signal<Vec<TaskStatus>>, status: TaskStatus) {
    signal.update(|items| {
        if items.contains(&status) {
            items.retain(|item| *item != status);
        } else {
            items.push(status);
        }
    });
}

fn group_totals(matches: Computed<Vec<Task>>, status: TaskStatus) -> (usize, u64) {
    matches.with(|tasks| {
        tasks
            .iter()
            .filter(|task| task.status == status)
            .fold((0_usize, 0_u64), |(count, effort), task| {
                (count.saturating_add(1), effort.saturating_add(u64::from(task.effort)))
            })
    })
}
