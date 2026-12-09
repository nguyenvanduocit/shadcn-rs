//! A tabbed editor frame and a windowed code view with diagnostics.
use super::app_window::{ChromeTab, WindowControlsProps, chrome_tabs, tab_selection, window_controls};
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, ListState};
use gui::{Computed, Element, Role, div, text_bound};
use std::collections::BTreeSet;
/// Change indicator on a file tab or a gutter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorChange {
    /// New.
    Added,
    /// Modified.
    Modified,
    /// Removed.
    Deleted,
}
impl EditorChange {
    fn words(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Modified => "modified",
            Self::Deleted => "deleted",
        }
    }
}
/// One editor tab.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct EditorTab {
    /// Stable id.
    pub id: String,
    /// File path.
    pub path: String,
    /// Unsaved changes.
    pub dirty: bool,
    /// Version-control state.
    pub status: Option<EditorChange>,
    /// Live editor content.
    pub content: Option<FrameSlot>,
}
/// One-based cursor location.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditorPosition {
    /// Line number.
    pub line: usize,
    /// Column number.
    pub column: usize,
}
/// Gutter changes indexed by source line.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct EditorChanges {
    /// Added lines.
    pub added: BTreeSet<usize>,
    /// Modified lines.
    pub modified: BTreeSet<usize>,
    /// Deleted lines.
    pub deleted: BTreeSet<usize>,
}
/// Diagnostic severity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorSeverity {
    /// Error.
    #[default]
    Error,
    /// Warning.
    Warning,
}
/// A diagnostic range on one line.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct EditorDiagnostic {
    /// One-based line.
    pub line: usize,
    /// One-based starting column.
    pub start: usize,
    /// One-based ending column, exclusive.
    pub end: usize,
    /// Severity.
    pub severity: EditorSeverity,
    /// Explanation.
    pub message: String,
}
/// A ghost suggestion after a line.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct EditorSuggestion {
    /// Line preceding the suggestion.
    pub line: usize,
    /// Suggested text.
    pub text: String,
    /// Accept shortcut or other hint.
    pub hint: Option<String>,
}
/// Configuration for EditorWindow.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct EditorWindowProps {
    /// The title.
    pub title: String,
    /// The title content.
    pub title_content: Option<FrameSlot>,
    /// The tabs.
    pub tabs: Vec<EditorTab>,
    /// The active tab.
    pub active_tab: Bind<Option<String>>,
    /// The on close tab.
    pub on_close_tab: Option<Callback<String>>,
    /// The sidebar.
    pub sidebar: Option<FrameSlot>,
    /// The sidebar width.
    pub sidebar_width: f32,
    /// The sidebar title.
    pub sidebar_title: String,
    /// The breadcrumbs.
    pub breadcrumbs: bool,
    /// The status bar.
    pub status_bar: Option<FrameSlot>,
    /// The empty.
    pub empty: Option<FrameSlot>,
    /// The dark.
    pub dark: bool,
    /// The height.
    pub height: Length,
    /// The width.
    pub width: Length,
}
impl Default for EditorWindowProps {
    fn default() -> Self {
        Self {
            title: "Editor".into(),
            title_content: Default::default(),
            tabs: Default::default(),
            active_tab: Default::default(),
            on_close_tab: Default::default(),
            sidebar: Default::default(),
            sidebar_width: 232.0,
            sidebar_title: "Files".into(),
            breadcrumbs: true,
            status_bar: Default::default(),
            empty: Default::default(),
            dark: Default::default(),
            height: Length::Px(520.0),
            width: Length::Fraction(1.0),
        }
    }
}
impl EditorWindowProps {
    setters!(title: String, title_content: Option<FrameSlot>, tabs: Vec<EditorTab>, active_tab: Bind<Option<String>>, on_close_tab: Option<Callback<String>>, sidebar: Option<FrameSlot>, sidebar_width: f32, sidebar_title: String, breadcrumbs: bool, status_bar: Option<FrameSlot>, empty: Option<FrameSlot>, dark: bool, height: Length, width: Length);
}

/// Configuration for EditorCode.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct EditorCodeProps {
    /// The code.
    pub code: String,
    /// The language.
    pub language: String,
    /// The cursor.
    pub cursor: Option<EditorPosition>,
    /// The changes.
    pub changes: EditorChanges,
    /// The diagnostics.
    pub diagnostics: Vec<EditorDiagnostic>,
    /// The suggestion.
    pub suggestion: Option<EditorSuggestion>,
    /// The highlight lines.
    pub highlight_lines: BTreeSet<usize>,
    /// The loading.
    pub loading: bool,
    /// The indent guides.
    pub indent_guides: bool,
    /// The tab size.
    pub tab_size: u8,
}
impl Default for EditorCodeProps {
    fn default() -> Self {
        Self {
            code: Default::default(),
            language: Default::default(),
            cursor: Default::default(),
            changes: Default::default(),
            diagnostics: Default::default(),
            suggestion: Default::default(),
            highlight_lines: Default::default(),
            loading: Default::default(),
            indent_guides: true,
            tab_size: 2,
        }
    }
}
impl EditorCodeProps {
    setters!(code: String, language: String, cursor: Option<EditorPosition>, changes: EditorChanges, diagnostics: Vec<EditorDiagnostic>, suggestion: Option<EditorSuggestion>, highlight_lines: BTreeSet<usize>, loading: bool, indent_guides: bool, tab_size: u8);
}

/// Configuration for EditorStatusBar.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct EditorStatusBarProps {
    /// The branch.
    pub branch: String,
    /// The errors.
    pub errors: usize,
    /// The warnings.
    pub warnings: usize,
    /// The activity.
    pub activity: Option<FrameSlot>,
    /// The position.
    pub position: Option<EditorPosition>,
    /// The language.
    pub language: String,
    /// The encoding.
    pub encoding: String,
    /// The indent.
    pub indent: String,
}
impl Default for EditorStatusBarProps {
    fn default() -> Self {
        Self {
            branch: Default::default(),
            errors: Default::default(),
            warnings: Default::default(),
            activity: Default::default(),
            position: Default::default(),
            language: Default::default(),
            encoding: "UTF-8".into(),
            indent: "Spaces: 2".into(),
        }
    }
}
impl EditorStatusBarProps {
    setters!(branch: String, errors: usize, warnings: usize, activity: Option<FrameSlot>, position: Option<EditorPosition>, language: String, encoding: String, indent: String);
}

/// A desktop editor with windowed file content supplied by the active tab.
pub fn editor_window<M>(props: impl IntoValue<EditorWindowProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let selection = tab_selection(initial.active_tab);
        let tabs = Computed::new(move || {
            data.with(|p| {
                p.tabs
                    .iter()
                    .map(|t| ChromeTab {
                        id: t.id.clone(),
                        label: format!(
                            "{}{}",
                            t.path.rsplit(['/', '\\']).next().unwrap_or(&t.path),
                            if t.dirty { " •" } else { "" }
                        ),
                        spoken: format!(
                            "{}{}{}",
                            t.path,
                            t.status.map_or(String::new(), |s| format!(" · {}", s.words())),
                            if t.dirty { " · unsaved" } else { "" }
                        ),
                        icon: None,
                        running: false,
                        failed: false,
                    })
                    .collect::<Vec<_>>()
            })
        });
        let active = Computed::new(move || {
            let id = selection.get().flatten();
            data.with(|p| {
                p.tabs
                    .iter()
                    .find(|t| Some(&t.id) == id.as_ref())
                    .or_else(|| p.tabs.first())
                    .cloned()
            })
        });
        super::phone_frame::themed_screen(
            move || {
                if data.with(|p| p.dark) {
                    super::phone_frame::DeviceScreenTone::Dark
                } else {
                    super::phone_frame::DeviceScreenTone::Auto
                }
            },
            move || {
                let c = use_chatcn();
                panel(0.0)
                    .named("editor-window")
                    .height(move || data.with(|p| p.height))
                    .width(move || data.with(|p| p.width))
                    .padding(0.0)
                    .overflow(Overflow::Hidden)
                    .child(
                        row(8.0)
                            .height(36.0)
                            .padding_x(8.0)
                            .background(move || c.get().surface)
                            .child(window_controls(WindowControlsProps::default()))
                            .child(
                                row(0.0)
                                    .flex_grow(1.0)
                                    .justify_content(Justify::Center)
                                    .child(show(
                                        move || data.with(|p| p.title_content.is_none()),
                                        move || text_bound(move || data.with(|p| p.title.clone())).truncate(true),
                                    ))
                                    .child(slot(move || data.with(|p| p.title_content.clone()))),
                            ),
                    )
                    .child(
                        row(0.0)
                            .min_height(0.0)
                            .flex_grow(1.0)
                            .align_items(Align::Stretch)
                            .child(show(
                                move || data.with(|p| p.sidebar.is_some()),
                                move || {
                                    col(5.0)
                                        .width(move || data.with(|p| positive(p.sidebar_width)))
                                        .padding(8.0)
                                        .background(move || c.get().inset)
                                        .child(muted(move || data.with(|p| p.sidebar_title.clone())))
                                        .child(slot(move || data.with(|p| p.sidebar.clone())))
                                },
                            ))
                            .child(
                                col(0.0)
                                    .min_width(0.0)
                                    .min_height(0.0)
                                    .flex_grow(1.0)
                                    .child(chrome_tabs(
                                        tabs,
                                        selection,
                                        move || latest.now(|p| p.on_close_tab.clone()),
                                        || false,
                                    ))
                                    .child(show(
                                        move || data.with(|p| p.breadcrumbs) && active.with(Option::is_some),
                                        move || {
                                            row(0.0).height(25.0).padding_x(8.0).child(
                                                muted(move || {
                                                    active.with(|p| {
                                                        p.as_ref().map_or_else(String::new, |t| {
                                                            t.path.replace(['/', '\\'], " › ")
                                                        })
                                                    })
                                                })
                                                .truncate(true),
                                            )
                                        },
                                    ))
                                    .child(
                                        col(0.0)
                                            .named("editor-window-content")
                                            .role(Role::TabPanel)
                                            .flex_grow(1.0)
                                            .min_height(0.0)
                                            .child(slot(move || {
                                                active.with(|t| t.as_ref().and_then(|t| t.content.clone()))
                                            }))
                                            .child(show(
                                                move || active.with(Option::is_none),
                                                move || div().child(slot(move || data.with(|p| p.empty.clone()))),
                                            )),
                                    ),
                            ),
                    )
                    .child(slot(move || data.with(|p| p.status_bar.clone())))
                    .into_element()
            },
        )
    })
    .into_element()
}
#[derive(Clone, Default, PartialEq, Eq)]
struct CodeRow {
    id: String,
    number: usize,
    text: String,
    ghost: bool,
}
/// A keyboard-scrollable code pane with a retained line gutter and problem descriptions.
pub fn editor_code<M>(props: impl IntoValue<EditorCodeProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let lines = Computed::new(move || {
            data.with(|p| {
                let mut out = Vec::new();
                for (i, line) in p.code.split('\n').enumerate() {
                    let n = i.saturating_add(1);
                    out.push(CodeRow {
                        id: n.to_string(),
                        number: n,
                        text: line.replace('\t', &" ".repeat(usize::from(p.tab_size.max(1)))),
                        ghost: false,
                    });
                    if let Some(s) = p.suggestion.as_ref().filter(|s| s.line == n) {
                        out.extend(s.text.split('\n').enumerate().map(|(j, text)| CodeRow {
                            id: format!("ghost-{n}-{j}"),
                            number: n,
                            text: text.into(),
                            ghost: true,
                        }));
                    }
                }
                out
            })
        });
        col(0.0)
            .named("editor-code")
            .focusable()
            .role(Role::ScrollView)
            .aria_label(move || Some(format!("{} source", data.with(|p| p.language.clone()))))
            .aria_busy(move || data.with(|p| p.loading))
            .flex_grow(1.0)
            .min_height(0.0)
            .height(pct(100.0))
            .font_family(move || c.mono())
            .text_size(13.0)
            .child(show(
                move || data.with(|p| p.loading),
                || {
                    col(7.0)
                        .padding(10.0)
                        .children((0..8).map(|_| shadcn::skeleton().width(pct(68.0)).height(10.0)))
                },
            ))
            .child(show(
                move || !data.with(|p| p.loading),
                move || {
                    windowed(
                        ListState::new(20.0),
                        lines,
                        |l| &l.id,
                        move |line| {
                            let at = move || line.with(|l| l.number);
                            let marked = move || {
                                data.with(|p| {
                                    p.highlight_lines.contains(&at()) || p.cursor.is_some_and(|pos| pos.line == at())
                                })
                            };
                            let color = move || {
                                data.with(|p| {
                                    if p.changes.deleted.contains(&at()) {
                                        c.get().status.red.fg
                                    } else if p.changes.added.contains(&at()) {
                                        c.get().status.green.fg
                                    } else if p.changes.modified.contains(&at()) {
                                        c.get().status.amber.fg
                                    } else {
                                        gui::Color::TRANSPARENT
                                    }
                                })
                            };
                            row(5.0)
                                .height(20.0)
                                .background(move || marked().then(|| c.get().fill))
                                .child(div().width(2.0).height(20.0).background(color).aria_hidden(true))
                                .child(
                                    muted(move || {
                                        line.with(|l| if l.ghost { String::new() } else { l.number.to_string() })
                                    })
                                    .width(38.0)
                                    .aria_hidden(true),
                                )
                                .child(
                                    row(0.0)
                                        .position(Position::Relative)
                                        .flex_grow(1.0)
                                        .child(
                                            gui::text_spans(move || line.with(|l| line_spans(l, data, c)))
                                                .nowrap(true)
                                                .text_color(move || {
                                                    if line.with(|l| l.ghost) {
                                                        c.get().fg_muted
                                                    } else {
                                                        c.get().fg
                                                    }
                                                }),
                                        )
                                        .child(show(
                                            move || {
                                                !line.with(|l| l.ghost)
                                                    && data.with(|p| p.cursor.is_some_and(|pos| pos.line == at()))
                                            },
                                            move || {
                                                div()
                                                    .named("editor-code-caret")
                                                    .position(Position::Absolute)
                                                    .top(2.0)
                                                    .width(1.0)
                                                    .height(16.0)
                                                    .aria_hidden(true)
                                                    .pass_through()
                                                    .left(move || {
                                                        let col = data.with(|p| {
                                                            p.cursor.map_or(0, |p| p.column.saturating_sub(1))
                                                        });
                                                        f32::from(u16::try_from(col).unwrap_or(u16::MAX)) * 7.8
                                                    })
                                                    .background(move || c.get().accent)
                                                    .when(!crate::motion::reduced(), |d| {
                                                        d.animation(crate::motion::blink())
                                                    })
                                            },
                                        )),
                                )
                        },
                    )
                    .min_height(0.0)
                    .flex_grow(1.0)
                },
            ))
            .child(show(
                move || data.with(|p| !p.diagnostics.is_empty()),
                move || {
                    muted(move || {
                        data.with(|p| {
                            p.diagnostics
                                .iter()
                                .map(|d| format!("Line {}: {}", d.line, d.message))
                                .collect::<Vec<_>>()
                                .join(" · ")
                        })
                    })
                },
            ))
            .child(muted(move || {
                data.with(|p| p.suggestion.as_ref().and_then(|s| s.hint.clone()).unwrap_or_default())
            }))
    })
    .into_element()
}
fn line_spans(line: &CodeRow, data: Computed<EditorCodeProps>, c: crate::ChatcnHandle) -> Vec<gui::Span> {
    let mut spans = Vec::new();
    let diagnostics = data.with(|p| {
        p.diagnostics
            .iter()
            .filter(|d| d.line == line.number)
            .cloned()
            .collect::<Vec<_>>()
    });
    if diagnostics.is_empty() && !data.with(|p| p.indent_guides) {
        return vec![gui::span(&line.text)];
    }
    let tab = usize::from(data.with(|p| p.tab_size.max(1)));
    let guides = data.with(|p| p.indent_guides);
    let mut indentation = true;
    let mut current = (None, false);
    let mut start = 0_usize;
    let paint = |text: &str, mark: (Option<EditorSeverity>, bool)| {
        let glyph = gui::span(text);
        if let Some(severity) = mark.0 {
            glyph.underline(true).text_color(if severity == EditorSeverity::Error {
                c.get().status.red.fg
            } else {
                c.get().status.amber.fg
            })
        } else if mark.1 {
            glyph.background(c.get().fill_active.opacity(0.5))
        } else {
            glyph
        }
    };
    for (index, (offset, ch)) in line.text.char_indices().enumerate() {
        indentation &= ch == ' ';
        let col = index.saturating_add(1);
        let mark = (
            diagnostics
                .iter()
                .find(|d| col >= d.start && col < d.end)
                .map(|d| d.severity),
            guides && indentation && index % tab == 0 && index > 0,
        );
        if mark != current {
            if let Some(segment) = line.text.get(start..offset).filter(|s| !s.is_empty()) {
                spans.push(paint(segment, current));
            }
            start = offset;
            current = mark;
        }
    }
    if let Some(segment) = line.text.get(start..) {
        spans.push(paint(segment, current));
    }
    spans
}
/// Editor status with combined spoken problem counts and an optional activity item.
pub fn editor_status_bar<M>(props: impl IntoValue<EditorStatusBarProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let width = gui::Signal::new(0.0_f32);
        row(8.0)
            .named("editor-status-bar")
            .height(26.0)
            .padding_x(8.0)
            .background(move || c.get().surface)
            .on_measured(move |gui::Placed { bounds: b, .. }| width.set(b.width))
            .child(muted(move || data.with(|p| p.branch.clone())))
            .child(
                row(5.0)
                    .role(Role::Image)
                    .aria_label(move || Some(data.with(|p| format!("{} errors, {} warnings", p.errors, p.warnings))))
                    .child(
                        muted(move || data.with(|p| format!("× {}", p.errors))).text_color(move || {
                            if data.with(|p| p.errors > 0) {
                                c.get().status.red.fg
                            } else {
                                c.get().fg_muted
                            }
                        }),
                    )
                    .child(
                        muted(move || data.with(|p| format!("△ {}", p.warnings))).text_color(move || {
                            if data.with(|p| p.warnings > 0) {
                                c.get().status.amber.fg
                            } else {
                                c.get().fg_muted
                            }
                        }),
                    ),
            )
            .child(slot(move || data.with(|p| p.activity.clone())))
            .child(div().flex_grow(1.0))
            .child(
                muted(move || {
                    data.with(|p| {
                        p.position
                            .map_or_else(String::new, |p| format!("Ln {}, Col {}", p.line, p.column))
                    })
                })
                .tabular_nums(true),
            )
            .child(muted(move || data.with(|p| p.language.clone())))
            .child(show(
                move || width.get() >= 480.0,
                move || muted(move || data.with(|p| format!("{}  {}", p.encoding, p.indent))),
            ))
    })
    .into_element()
}
