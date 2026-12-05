//! Edit suggested SQL, inspect the available tables and run a query through the caller.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Key, Model, NamedKey, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, textarea};

use super::{SqlResultError, SqlResultProps, SqlResultState, sql_result};

/// Phase of the question-to-SQL interaction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NlToSqlState {
    /// An agent is generating a query.
    Generating,
    /// The editor is ready.
    #[default]
    Ready,
    /// The database is executing.
    Running,
    /// Results are available.
    Done,
    /// The database returned a diagnostic.
    Error,
}

/// A table the editor can inspect.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct NlToSqlTable {
    /// Unique name.
    pub name: String,
    /// Optional estimated number of records.
    pub rows: Option<u64>,
    /// Column names and their types.
    pub columns: Vec<(String, String)>,
    /// What the table contains.
    pub description: String,
}

impl NlToSqlTable {
    /// Describe a named table.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }
    setters!(rows: Option<u64>, columns: Vec<(String, String)>, description: String);
}

/// Editor metadata and query outcomes.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct NlToSqlProps {
    /// The question supplied to the agent.
    pub question: String,
    /// Last generated query, available to revert.
    pub generated_sql: Option<String>,
    /// Current phase.
    pub state: NlToSqlState,
    /// Tables referenced by the query or available to the agent.
    pub tables: Vec<NlToSqlTable>,
    /// The latest completed result.
    pub result: Option<SqlResultProps>,
    /// The latest diagnostic.
    pub error: Option<SqlResultError>,
    /// Corrected query offered by the agent.
    pub fix: Option<String>,
    /// SQL dialect label.
    pub dialect: String,
    /// Short explanation for the query.
    pub explanation: String,
    /// Maximum result body height.
    pub max_height: f32,
    /// Disable editing and execution.
    pub disabled: bool,
}

impl Default for NlToSqlProps {
    fn default() -> Self {
        Self {
            question: String::new(),
            generated_sql: None,
            state: NlToSqlState::Ready,
            tables: Vec::new(),
            result: None,
            error: None,
            fix: None,
            dialect: "SQL".into(),
            explanation: String::new(),
            max_height: 360.0,
            disabled: false,
        }
    }
}

impl NlToSqlProps {
    setters!(
        question: String, generated_sql: Option<String>, state: NlToSqlState, tables: Vec<NlToSqlTable>,
        result: Option<SqlResultProps>, error: Option<SqlResultError>, fix: Option<String>, dialect: String,
        explanation: String, max_height: f32, disabled: bool,
    );
}

/// A SQL editor with application-owned query execution.
#[must_use]
pub struct NlToSql {
    props: Value<NlToSqlProps>,
    sql: Bind<String>,
    run: Option<Callback<String>>,
    cancel: Option<Callback<()>>,
    regenerate: Option<Callback<()>>,
}

/// Build the question-to-SQL editor.
pub fn nl_to_sql<M>(props: impl IntoValue<NlToSqlProps, M>) -> NlToSql {
    NlToSql {
        props: props.into_value(),
        sql: Bind::default(),
        run: None,
        cancel: None,
        regenerate: None,
    }
}

impl NlToSql {
    /// Bind the SQL to a shared model.
    pub fn sql(mut self, model: impl Into<Model<String>>) -> Self {
        self.sql = self.sql.with_model(model);
        self
    }
    /// Set initial SQL for an uncontrolled editor.
    pub fn default_sql(mut self, sql: impl Into<String>) -> Self {
        self.sql = self.sql.with_default(sql.into());
        self
    }
    /// Hear user edits and programmatic repairs.
    pub fn on_sql_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.sql = self.sql.on_change(f);
        self
    }
    /// Execute the current statement.
    pub fn on_run(mut self, f: impl Fn(String) + 'static) -> Self {
        self.run = Some(f.into());
        self
    }
    /// Interrupt the current query.
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.cancel = Some(Callback::new(move |()| f()));
        self
    }
    /// Ask the agent to generate a replacement.
    pub fn on_regenerate(mut self, f: impl Fn() + 'static) -> Self {
        self.regenerate = Some(Callback::new(move |()| f()));
        self
    }
}

impl IntoElement for NlToSql {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let sql = once::use_model(self.sql.clone());
            let editor = Signal::new(sql.get_untracked().unwrap_or_default());
            let field = gui::TextField::new(editor.get_untracked());
            let statement = move || {
                field
                    .edit
                    .with_untracked(|edit| (edit.revision(), edit.text().to_owned()))
            };
            let initial_state = data.with_untracked(|p| p.state);
            let submitted = Signal::new((initial_state == NlToSqlState::Running).then(statement));
            let diagnostic = Signal::new((initial_state == NlToSqlState::Error).then(statement));
            let _diagnostic = gui::watch(
                move || data.with(|p| (p.state, p.error.clone())),
                move |(state, _), (previous_state, _)| match state {
                    NlToSqlState::Error => {
                        diagnostic.set(Some(submitted.get_untracked().unwrap_or_else(statement)));
                    }
                    NlToSqlState::Running => {
                        diagnostic.set(None);
                        if submitted.with_untracked(Option::is_none) {
                            submitted.set(Some(statement()));
                        }
                    }
                    _ if state != previous_state => {
                        diagnostic.set(None);
                        submitted.set(None);
                    }
                    _ => {}
                },
            );
            let _sync = gui::watch(
                move || sql.get().unwrap_or_default(),
                move |value, _| editor.set(value.clone()),
            );
            let editable = move || {
                data.with(|p| !p.disabled && !matches!(p.state, NlToSqlState::Generating | NlToSqlState::Running))
            };
            let eligible = move || {
                editable() && editor.with(|v| !v.trim().is_empty()) && field.edit.with(|edit| edit.preedit().is_none())
            };
            let repair_matches = move || {
                let revision = field.revision();
                diagnostic.with(|target| target.as_ref().is_some_and(|(original, _)| *original == revision))
                    && field.edit.with(|edit| edit.preedit().is_none())
            };
            let run = self.run.clone();
            let can_run = run.is_some();
            let submit = move || {
                if gui::untracked(eligible)
                    && let Some(run) = &run
                {
                    let target = statement();
                    let query = target.1.clone();
                    submitted.set(Some(target));
                    diagnostic.set(None);
                    let _called = run.call(query);
                    return true;
                }
                false
            };
            let submit_key = submit.clone();
            let opened = Signal::new(None::<String>);
            let cancel = self.cancel.clone();
            let can_cancel = cancel.is_some();
            div()
                .named("nl-to-sql")
                .role(Role::Group)
                .aria_label(move || Some(data.with(|p| p.question.clone())))
                .on_key_down(move |event| {
                    event.modifiers.primary() && matches!(event.key, Key::Named(NamedKey::Enter)) && submit_key()
                })
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .padding(10.0)
                .child(text_bound(move || data.with(|p| p.question.clone())).font_weight(600))
                .child(text_bound(move || {
                    data.with(|p| format!("{} · {}", p.dialect, p.explanation))
                }))
                .child(div().display(Display::Flex).gap(6.0).child(each(
                    move || data.with(|p| p.tables.clone()),
                    |table| table.name.clone(),
                    move |row| {
                        let open = move || opened.with(|id| id.as_ref() == Some(&row.key()));
                        div()
                            .child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("nl-to-sql-table")
                                    .aria_expanded(move || Some(open()))
                                    .child(text_bound(move || row.with_item(|item| item.name.clone())))
                                    .on_click(move |_| {
                                        let is_open = gui::untracked(open);
                                        opened.set((!is_open).then(|| row.key()));
                                    }),
                            )
                            .child(show(open, move || {
                                text_bound(move || {
                                    row.with_item(|table| {
                                        let mut lines = vec![table.description.clone()];
                                        if let Some(rows) = table.rows {
                                            lines.push(format!("{rows} rows"));
                                        }
                                        lines.extend(
                                            table.columns.iter().map(|(name, kind)| format!("{name} · {kind}")),
                                        );
                                        lines.join("\n")
                                    })
                                })
                                .named("nl-to-sql-schema")
                            }))
                    },
                )))
                .child(
                    textarea()
                        .named("nl-to-sql-editor")
                        .field(field)
                        .map(move |input| {
                            input
                                .aria_label(move || Some(data.with(|p| p.question.clone())))
                                .on_key_down(move |event| {
                                    if matches!(event.key, Key::Named(NamedKey::Tab))
                                        && !event.modifiers.shift
                                        && !event.modifiers.primary()
                                        && gui::untracked(|| {
                                            editable() && field.edit.with(|edit| edit.preedit().is_none())
                                        })
                                    {
                                        field.edit.update(|edit| edit.insert("  "));
                                        true
                                    } else {
                                        false
                                    }
                                })
                        })
                        .height(120.0)
                        .model(Model::bind(editor).on_change(move |value| sql.set(value)))
                        .read_only(move || !editable()),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .child(can_run.then(|| {
                            button(ButtonVariant::Default, ButtonSize::Sm)
                                .named("nl-to-sql-run")
                                .disabled(move || !eligible())
                                .child(text("Run query"))
                                .on_click(move |_| {
                                    submit();
                                })
                        }))
                        .child(self.regenerate.map(|regenerate| {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("nl-to-sql-regenerate")
                                .disabled(move || !editable())
                                .child(text("Regenerate"))
                                .on_click(move |_| {
                                    if gui::untracked(editable) {
                                        let _called = regenerate.call(());
                                    }
                                })
                        }))
                        .child(show(
                            move || can_cancel && data.with(|p| p.state == NlToSqlState::Running),
                            move || {
                                let cancel = cancel.clone();
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("nl-to-sql-cancel")
                                    .child(text("Cancel"))
                                    .on_click(move |_| {
                                        if let Some(cancel) = &cancel {
                                            let _called = cancel.call(());
                                        }
                                    })
                            },
                        ))
                        .child(show(
                            move || {
                                data.with(|p| {
                                    p.generated_sql
                                        .as_ref()
                                        .is_some_and(|value| editor.with(|v| v != value))
                                })
                            },
                            move || {
                                button(ButtonVariant::Ghost, ButtonSize::Sm)
                                    .named("nl-to-sql-revert")
                                    .child(text("Revert edits"))
                                    .disabled(move || !editable())
                                    .on_click(move |_| {
                                        if gui::untracked(editable)
                                            && let Some(source) = data.with_untracked(|p| p.generated_sql.clone())
                                        {
                                            sql.set(source);
                                        }
                                    })
                            },
                        ))
                        .child(show(
                            move || data.with(|p| p.state == NlToSqlState::Error && p.fix.is_some()),
                            move || {
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("nl-to-sql-apply-fix")
                                    .child(text("Apply fix"))
                                    .disabled(move || !editable() || !repair_matches())
                                    .on_click(move |_| {
                                        if gui::untracked(|| editable() && repair_matches())
                                            && let Some(fix) = data.with_untracked(|p| p.fix.clone())
                                        {
                                            sql.set(fix);
                                        }
                                    })
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| matches!(p.state, NlToSqlState::Done | NlToSqlState::Error)),
                    move || {
                        sql_result(move || {
                            data.with(|p| {
                                if p.state == NlToSqlState::Error {
                                    SqlResultProps::default()
                                        .state(SqlResultState::Error)
                                        .error(p.error.clone())
                                        .query(diagnostic.with(|target| {
                                            target.as_ref().map_or_else(|| editor.get(), |(_, query)| query.clone())
                                        }))
                                } else {
                                    p.result.clone().unwrap_or_default().max_height(p.max_height)
                                }
                            })
                        })
                    },
                ))
        })
        .into_element()
    }
}
