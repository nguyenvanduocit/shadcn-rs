//! Executable notebook cells and their independently disclosed outputs.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Key, NamedKey, Role, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::{DataTableColumn, DataTableProps, DataTableRow, data_table};
use crate::content::{AnsiOutputProps, CodeBlockProps, ansi_output, code_block};
use crate::hooks::use_elapsed;
use crate::theme::use_chatcn;

/// Execution phase of a notebook cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotebookStatus {
    /// Ready to run.
    #[default]
    Idle,
    /// Scheduled for execution.
    Queued,
    /// The kernel is executing.
    Running,
    /// Execution finished successfully.
    Done,
    /// The kernel reported an exception.
    Error,
}

impl NotebookStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Idle => "Not run",
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Done => "Finished",
            Self::Error => "Failed",
        }
    }
}

/// A typed kernel output.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum NotebookOutput {
    /// Standard output or standard error.
    Stream {
        /// True for standard error.
        stderr: bool,
        /// The captured text.
        text: String,
    },
    /// A plain result.
    Text(String),
    /// Indexed tabular data.
    Table {
        /// Columns in display order.
        columns: Vec<DataTableColumn>,
        /// Indexed rows already prepared by the kernel client.
        rows: Rc<Vec<DataTableRow>>,
        /// Optional full row count.
        total: Option<usize>,
    },
    /// A chart or other image from the kernel.
    Image {
        /// Decoded pixels. Reserve the requested space while they are absent.
        source: Option<gui::ImageSource>,
        /// Alternative text describing the chart's subject.
        alt: String,
        /// Reserved height in pixels.
        height: u16,
    },
    /// Exception and traceback.
    Error {
        /// Exception name.
        name: String,
        /// Exception message.
        message: String,
        /// Traceback from the kernel.
        traceback: String,
    },
}

// ImageSource compares the shared pixel allocation by identity.
impl Eq for NotebookOutput {}

/// A cell's latest source, execution and output.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct NotebookCellProps {
    /// Cell source.
    pub code: String,
    /// Language recognized by the code block.
    pub language: String,
    /// Execution phase.
    pub status: NotebookStatus,
    /// Kernel execution number.
    pub execution_count: Option<u64>,
    /// Kernel output chunks.
    pub outputs: Vec<NotebookOutput>,
    /// The agent is still writing the source.
    pub streaming: bool,
    /// Kernel duration, if reported.
    pub duration_ms: Option<u64>,
    /// Start in the GUI clock domain when supplied by the kernel client.
    pub started_at_ms: Option<u64>,
    /// Maximum visible height of an individual output.
    pub max_output_height: f32,
    /// Dim output that was calculated from older data.
    pub output_stale: bool,
    /// Let the surrounding notebook draw the card border.
    pub plain: bool,
    /// Disable execution controls.
    pub disabled: bool,
}

impl Default for NotebookCellProps {
    fn default() -> Self {
        Self {
            code: String::new(),
            language: "python".into(),
            status: NotebookStatus::Idle,
            execution_count: None,
            outputs: Vec::new(),
            streaming: false,
            duration_ms: None,
            started_at_ms: None,
            max_output_height: 320.0,
            output_stale: false,
            plain: false,
            disabled: false,
        }
    }
}

impl NotebookCellProps {
    setters!(
        code: String, language: String, status: NotebookStatus, execution_count: Option<u64>,
        outputs: Vec<NotebookOutput>, streaming: bool, duration_ms: Option<u64>, started_at_ms: Option<u64>,
        max_output_height: f32, output_stale: bool, plain: bool, disabled: bool,
    );
}

/// An executable notebook cell.
#[must_use]
pub struct NotebookCell {
    props: Value<NotebookCellProps>,
    code: Bind<bool>,
    output: Bind<bool>,
    run: Option<Callback<()>>,
    interrupt: Option<Callback<()>>,
    actions: Option<Rc<dyn Fn() -> Element>>,
}

/// Build a cell controlled by the application or by its own disclosure state.
pub fn notebook_cell<M>(props: impl IntoValue<NotebookCellProps, M>) -> NotebookCell {
    NotebookCell {
        props: props.into_value(),
        code: Bind::default_value(false),
        output: Bind::default_value(false),
        run: None,
        interrupt: None,
        actions: None,
    }
}

impl NotebookCell {
    /// Build application actions next to the execution controls.
    pub fn actions<E: IntoElement>(mut self, show: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || show().into_element()));
        self
    }
    /// Bind code collapse state.
    pub fn code_collapsed(mut self, model: impl Into<gui::Model<bool>>) -> Self {
        self.code = self.code.with_model(model);
        self
    }
    /// Display an externally managed code collapse value.
    pub fn code_collapsed_value<M>(mut self, collapsed: impl IntoValue<bool, M>) -> Self {
        self.code = self.code.with_value(collapsed);
        self
    }
    /// Set the initial code collapse state.
    pub fn default_code_collapsed(mut self, collapsed: bool) -> Self {
        self.code = self.code.with_default(collapsed);
        self
    }
    /// Hear user changes to code collapse state.
    pub fn on_code_collapsed_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.code = self.code.on_change(f);
        self
    }
    /// Bind output collapse state.
    pub fn output_collapsed(mut self, model: impl Into<gui::Model<bool>>) -> Self {
        self.output = self.output.with_model(model);
        self
    }
    /// Set the initial output collapse state.
    pub fn default_output_collapsed(mut self, collapsed: bool) -> Self {
        self.output = self.output.with_default(collapsed);
        self
    }
    /// Hear user changes to output collapse state.
    pub fn on_output_collapsed_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.output = self.output.on_change(f);
        self
    }
    /// Request execution from the kernel client.
    pub fn on_run(mut self, f: impl Fn() + 'static) -> Self {
        self.run = Some(Callback::new(move |()| f()));
        self
    }
    /// Request interruption or removal from the queue.
    pub fn on_interrupt(mut self, f: impl Fn() + 'static) -> Self {
        self.interrupt = Some(Callback::new(move |()| f()));
        self
    }
}

fn merged(outputs: &[NotebookOutput]) -> Vec<NotebookOutput> {
    let mut result = Vec::new();
    for part in outputs {
        if let (
            Some(NotebookOutput::Stream {
                stderr: previous,
                text: body,
            }),
            NotebookOutput::Stream { stderr, text },
        ) = (result.last_mut(), part)
            && previous == stderr
        {
            body.push_str(text);
        } else {
            result.push(part.clone());
        }
    }
    result
}

fn disclosure(label: &'static str, name: &'static str, collapsed: once::UseModel<bool>) -> shadcn::Button {
    button(ButtonVariant::Ghost, ButtonSize::Sm)
        .named(name)
        .aria_expanded(move || Some(!collapsed.get().unwrap_or_default()))
        .child(text_bound(move || {
            let action = if collapsed.get().unwrap_or_default() {
                "Show"
            } else {
                "Hide"
            };
            format!("{action} {label}")
        }))
        .on_click(move |_| collapsed.set(!collapsed.get_untracked().unwrap_or_default()))
}

fn output(value: Computed<Option<NotebookOutput>>, height: impl Fn() -> f32 + Copy + 'static) -> impl IntoElement {
    let c = use_chatcn();
    gui::component::dynamic_view(
        move || value.with(|p| p.as_ref().map(std::mem::discriminant)),
        move |_| {
            if value.with_untracked(|p| matches!(p, Some(NotebookOutput::Image { .. }))) {
                return div()
                    .named("notebook-cell-image")
                    .height(move || {
                        value.with(|p| match p {
                            Some(NotebookOutput::Image { height, .. }) => f32::from(*height),
                            _ => 0.0,
                        })
                    })
                    .max_height(height)
                    .overflow(Overflow::Hidden)
                    .child(gui::component::dynamic_view(
                        move || value.get(),
                        |item| match item {
                            Some(NotebookOutput::Image {
                                source: Some(source),
                                alt,
                                ..
                            }) => Some(
                                gui::image(source.clone())
                                    .width(pct(100.0))
                                    .height(pct(100.0))
                                    .role(Role::Image)
                                    .aria_label(alt.clone())
                                    .into_element(),
                            ),
                            Some(NotebookOutput::Image { alt, .. }) => Some(gui::text(alt.clone()).into_element()),
                            _ => None,
                        },
                    ));
            }
            if value.with_untracked(|p| matches!(p, Some(NotebookOutput::Table { .. }))) {
                return div()
                    .child(data_table(move || {
                        value.with(|p| match p {
                            Some(NotebookOutput::Table { columns, rows, .. }) => DataTableProps::default()
                                .title(None)
                                .density_toggle(false)
                                .plain(true)
                                .max_height(height())
                                .columns(columns.clone())
                                .rows(rows.clone()),
                            _ => DataTableProps::default(),
                        })
                    }))
                    .child(text_bound(move || {
                        value.with(|p| match p {
                            Some(NotebookOutput::Table { columns, rows, total }) => {
                                format!("{} rows × {} columns", total.unwrap_or(rows.len()), columns.len())
                            }
                            _ => String::new(),
                        })
                    }));
            }
            if value.with_untracked(|p| matches!(p, Some(NotebookOutput::Stream { .. } | NotebookOutput::Error { .. })))
            {
                return div()
                    .named("notebook-cell-output")
                    .child(
                        text_bound(move || {
                            value.with(|p| match p {
                                Some(NotebookOutput::Stream { stderr: true, .. }) => "Standard error".into(),
                                Some(NotebookOutput::Error { name, message, .. }) => format!("{name}: {message}"),
                                _ => String::new(),
                            })
                        })
                        .text_color(move || {
                            value.with(|p| {
                                if matches!(p, Some(NotebookOutput::Error { .. })) {
                                    c.get().status.red.fg
                                } else {
                                    c.get().status.amber.fg
                                }
                            })
                        }),
                    )
                    .child(ansi_output(
                        AnsiOutputProps::default()
                            .hide_header(true)
                            .max_height(height)
                            .text(move || {
                                value.with(|p| match p {
                                    Some(NotebookOutput::Stream { text, .. }) => text.clone(),
                                    Some(NotebookOutput::Error { traceback, .. }) => traceback.clone(),
                                    _ => String::new(),
                                })
                            }),
                    ));
            }
            div()
                .named("notebook-cell-output")
                .focusable()
                .role(Role::Group)
                .max_height(height)
                .overflow_y(Overflow::Scroll)
                .padding(8.0)
                .child(
                    text_bound(move || {
                        value.with(|p| match p {
                            Some(NotebookOutput::Text(text)) => text.clone(),
                            _ => String::new(),
                        })
                    })
                    .text_color(move || c.get().fg),
                )
        },
    )
}

impl IntoElement for NotebookCell {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let code = once::use_model(self.code.clone());
            let collapsed = once::use_model(self.output.clone());
            let outputs = Computed::new(move || data.with(|p| merged(&p.outputs)));
            let running = move || data.with(|p| p.status == NotebookStatus::Running);
            let busy = move || data.with(|p| matches!(p.status, NotebookStatus::Running | NotebookStatus::Queued));
            let can_run = move || !busy() && data.with(|p| !p.streaming && !p.disabled);
            let elapsed = use_elapsed(running);
            let run = self.run.clone();
            let key_run = run.clone();
            let interrupt = self.interrupt;
            let has_run = run.is_some();
            let has_interrupt = interrupt.is_some();
            let c = use_chatcn();
            div()
                .named("notebook-cell")
                .role(Role::Group)
                .aria_label(move || {
                    Some(data.with(|p| {
                        format!(
                            "Cell {}, {}",
                            p.execution_count
                                .map_or_else(|| "without execution number".into(), |n| n.to_string()),
                            p.language
                        )
                    }))
                })
                .on_key_down(move |event| {
                    if event.modifiers.shift
                        && matches!(event.key, Key::Named(NamedKey::Enter))
                        && gui::untracked(can_run)
                        && let Some(run) = &key_run
                    {
                        let _called = run.call(());
                        true
                    } else {
                        false
                    }
                })
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .padding(10.0)
                .border(move || if data.with(|p| p.plain) { 0.0 } else { 1.0 })
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.md)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .child(
                            text_bound(move || {
                                data.with(|p| match p.status {
                                    NotebookStatus::Queued | NotebookStatus::Running => "[*]".into(),
                                    _ => p.execution_count.map_or_else(|| "[ ]".into(), |n| format!("[{n}]")),
                                })
                            })
                            .aria_hidden(true)
                            .width(40.0)
                            .tabular_nums(true),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.status.label().to_owned()))
                                .named("notebook-cell-status")
                                .role(Role::Status),
                        )
                        .child(text_bound(move || {
                            if running() {
                                let offset = data.with(|p| p.started_at_ms).map_or(0, |from| {
                                    (gui::clock::current_nanos() / 1_000_000).saturating_sub(from) / 1_000
                                });
                                format!("{} s", elapsed.seconds().max(offset))
                            } else {
                                data.with(|p| p.duration_ms)
                                    .map_or_else(String::new, |ms| format!("{ms} ms"))
                            }
                        }))
                        .child(show(
                            move || has_run && can_run(),
                            move || {
                                let run = run.clone();
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("notebook-cell-run")
                                    .child(text_bound(move || {
                                        data.with(|p| match p.status {
                                            NotebookStatus::Done | NotebookStatus::Error => "Re-run".into(),
                                            _ => "Run".into(),
                                        })
                                    }))
                                    .on_click(move |_| {
                                        if gui::untracked(can_run)
                                            && let Some(run) = &run
                                        {
                                            let _called = run.call(());
                                        }
                                    })
                            },
                        ))
                        .child(show(
                            move || has_interrupt && busy(),
                            move || {
                                let interrupt = interrupt.clone();
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("notebook-cell-interrupt")
                                    .disabled(move || data.with(|p| p.disabled))
                                    .child(text_bound(move || {
                                        if running() {
                                            "Interrupt".into()
                                        } else {
                                            "Remove from queue".into()
                                        }
                                    }))
                                    .on_click(move |_| {
                                        if gui::untracked(|| busy() && !data.with(|p| p.disabled))
                                            && let Some(interrupt) = &interrupt
                                        {
                                            let _called = interrupt.call(());
                                        }
                                    })
                            },
                        ))
                        .child(self.actions.map(|build| build()))
                        .child(disclosure("code", "notebook-cell-code-toggle", code)),
                )
                .child(show(
                    move || !code.get().unwrap_or_default(),
                    move || {
                        code_block(
                            CodeBlockProps::default()
                                .code(move || data.with(|p| p.code.clone()))
                                .language(move || data.with(|p| p.language.clone()))
                                .streaming(move || data.with(|p| p.streaming)),
                        )
                    },
                ))
                .child(show(
                    move || outputs.with(|p| !p.is_empty()),
                    move || div().child(disclosure("output", "notebook-cell-output-toggle", collapsed)),
                ))
                .child(show(
                    move || !collapsed.get().unwrap_or_default(),
                    move || {
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(6.0)
                            .opacity(move || if data.with(|p| p.output_stale) { 0.45 } else { 1.0 })
                            .transition(Properties::OPACITY)
                            .duration_ms(150.0)
                            .child(each(
                                move || outputs.with(|p| (0..p.len()).collect()),
                                |i: &usize| *i,
                                move |row| {
                                    let index = row.key();
                                    output(
                                        Computed::new(move || outputs.with(|p| p.get(index).cloned())),
                                        move || data.with(|p| p.max_output_height),
                                    )
                                },
                            ))
                    },
                ))
        })
        .into_element()
    }
}

/// An aligned group of notebook cells beneath a file and kernel heading.
pub fn notebook(
    title: impl Into<String>,
    kernel: impl Into<String>,
    cells: impl IntoIterator<Item = NotebookCell>,
) -> Div {
    div()
        .named("notebook")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(gui::text(title.into()).font_weight(600))
        .child(gui::text(kernel.into()))
        .children(cells)
}
