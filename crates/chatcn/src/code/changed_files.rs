//! Changed files: the files an agent changed, one row each with its status letter, its path with the directory
//! dimmed, `+12 -3` and a five-cell bar (a check once the file is reviewed). Selecting a row is what opens its diff
//! beside it.
//!
//! A listbox of options with one tab stop; selection follows focus, as tabs do: Up/Down (or K/J), Home and End
//! move and select; Enter and Space select. Status letters are heard as their word, counts as "12 added, 3
//! removed"; the bar is decorative. A rename is heard with its old path. Hover and selection fills change over
//! 150 ms; moves by key are instant.

use std::rc::Rc;

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Model, NamedKey, Role, Signal, div, icon, text_bound,
};

use crate::code::parts::{ChangedFile, FileStatus, bar, card, cells, counts, is_letter, path_text, status_letter};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ChangedFilesVariant {
    /// No surface: inside a panel you already have.
    #[default]
    Plain,
    /// A bordered card.
    Card,
}

/// What a changed-files list shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChangedFilesProps {
    /// The files, in order.
    pub files: Vec<ChangedFile>,
    /// The heading; `None` hides the header. "Review changes" by default.
    pub title: Option<String>,
    /// Paths whose hunks all have a decision: a check instead of the bar.
    pub reviewed: Vec<String>,
    /// Skeleton rows in the final layout.
    pub loading: bool,
    /// Plain or a card.
    pub variant: ChangedFilesVariant,
}

impl Default for ChangedFilesProps {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            title: Some("Review changes".to_owned()),
            reviewed: Vec::new(),
            loading: false,
            variant: ChangedFilesVariant::Plain,
        }
    }
}

impl ChangedFilesProps {
    setters!(
        files: Vec<ChangedFile>,
        title: Option<String>,
        reviewed: Vec<String>,
        loading: bool,
        variant: ChangedFilesVariant,
    );

    /// A list of `files`.
    #[must_use]
    pub fn new(files: Vec<ChangedFile>) -> Self {
        Self {
            files,
            ..Self::default()
        }
    }
}

/// A changed-files list being built.
#[must_use]
pub struct ChangedFiles {
    props: Value<ChangedFilesProps>,
    value: Bind<String>,
    actions: Option<Rc<dyn Fn() -> Element>>,
}

/// A changed-files list showing `props` (a value, or a closure); its selection is its own until bound, the first
/// file at first.
pub fn changed_files<M>(props: impl IntoValue<ChangedFilesProps, M>) -> ChangedFiles {
    ChangedFiles {
        props: props.into_value(),
        value: Bind::default_value(String::new()),
        actions: None,
    }
}

impl ChangedFiles {
    /// The selected path is the caller's, both ways.
    pub fn value(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The selected path at first, kept by the list.
    pub fn default_value(mut self, path: impl Into<String>) -> Self {
        self.value = self.value.with_default(path.into());
        self
    }

    /// Hears every change of selection.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// Controls at the end of the header.
    pub fn actions<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || f().into_element()));
        self
    }
}

/// The list's state behind its rows. `Copy`.
#[derive(Clone, Copy)]
struct List {
    data: Computed<ChangedFilesProps>,
    /// The selected path: the bound one when listed, else the first.
    selected: Computed<Option<String>>,
    value: once::UseModel<String>,
    /// A row to focus: it focuses itself.
    want: Signal<Option<String>>,
}

impl List {
    fn select(self, path: &str) {
        self.value.set(path.to_owned());
    }

    fn step(self, path: &str, key: NamedKey) {
        let paths: Vec<String> = self
            .data
            .with_untracked(|p| p.files.iter().map(|f| f.path.clone()).collect());
        let Some(at) = paths.iter().position(|p| p == path) else {
            return;
        };
        let to = match key {
            NamedKey::ArrowDown => at.saturating_add(1).min(paths.len().saturating_sub(1)),
            NamedKey::ArrowUp => at.saturating_sub(1),
            NamedKey::Home => 0,
            _ => paths.len().saturating_sub(1),
        };
        if let Some(next) = paths.get(to) {
            self.select(next);
            self.want.set(Some(next.clone()));
        }
    }
}

impl IntoElement for ChangedFiles {
    fn into_element(self) -> Element {
        let Self { props, value, actions } = self;
        once::component(move || {
            let c = use_chatcn();
            let value = once::use_model(value);
            let data = Computed::new(move || crate::read(&props));
            let selected = Computed::new(move || {
                let v = value.get().unwrap_or_default();
                data.with(|p| {
                    if p.files.iter().any(|f| f.path == v) {
                        Some(v)
                    } else {
                        p.files.first().map(|f| f.path.clone())
                    }
                })
            });
            let list = List {
                data,
                selected,
                value,
                want: Signal::new(None),
            };
            let is_card = move || data.with(|p| p.variant) == ChangedFilesVariant::Card;
            let totals = move || {
                data.with(|p| {
                    p.files.iter().fold((0_usize, 0_usize), |(a, d), f| {
                        (a.saturating_add(f.additions), d.saturating_add(f.deletions))
                    })
                })
            };
            card(c, "changed-files")
                .border(move || if is_card() { 1.0 } else { 0.0 })
                .background(move || is_card().then(|| c.get().card))
                .padding(move || if is_card() { 6.0 } else { 0.0 })
                .gap(2.0)
                .child(show(
                    move || data.with(|p| p.title.is_some()),
                    move || {
                        let actions = actions.clone();
                        div()
                            .named("changed-files-header")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .height(36.0)
                            .padding_x(8.0)
                            .child(
                                text_bound(move || data.with(|p| p.title.clone().unwrap_or_default()))
                                    .named("changed-files-title")
                                    .role(Role::Heading)
                                    .text_size(13.0)
                                    .font_weight(600),
                            )
                            .child(
                                text_bound(move || {
                                    let n = data.with(|p| p.files.len());
                                    if n == 1 {
                                        "1 file".to_owned()
                                    } else {
                                        format!("{n} files")
                                    }
                                })
                                .named("changed-files-count")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle),
                            )
                            .child(div().flex_grow(1.0))
                            .child(counts(c, totals).named("changed-files-totals"))
                            .children(actions.map(|f| f()))
                    },
                ))
                .child(
                    show(move || data.with(|p| p.loading), move || skeleton(c)).or_else(move || {
                        show(move || data.with(|p| p.files.is_empty()), move || empty(c)).or_else(move || {
                            div()
                                .named("changed-files-list")
                                .role(Role::ListBox)
                                .aria_label(move || {
                                    Some(data.with(|p| p.title.clone().unwrap_or_else(|| "Changed files".to_owned())))
                                })
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(1.0)
                                .child(each(
                                    move || data.with(|p| p.files.clone()),
                                    |f: &ChangedFile| f.path.clone(),
                                    move |row| once::component(move || file_row(c, list, row)).into_element(),
                                ))
                        })
                    }),
                )
        })
        .into_element()
    }
}

/// One file: its letter, its path, its counts, and the bar or a check.
fn file_row(c: ChatcnHandle, list: List, row: Row<ChangedFile, String>) -> Div {
    let key = Signal::new(row.key());
    let file = Computed::new(move || row.with_item(Clone::clone));
    let is_selected = move || key.with_untracked(|k| list.selected.with(|s| s.as_deref() == Some(k.as_str())));
    let reviewed = move || key.with_untracked(|k| list.data.with(|p| p.reviewed.iter().any(|r| r == k)));
    let focus = FocusHandle::new();
    let wanted = move || key.with_untracked(|k| list.want.with(|w| w.as_deref() == Some(k.as_str())));
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            list.want.set(None);
        }
    });
    let i = Interaction::new();
    let deleted = move || file.with(|f| f.status == FileStatus::Deleted);
    div()
        .named("changed-files-row")
        .role(Role::ListBoxOption)
        .interaction(i)
        .track_focus(focus)
        .focusable()
        .tab_stop(is_selected)
        .aria_selected(move || Some(is_selected()))
        .aria_label(move || {
            file.with(|f| {
                let mut s = format!(
                    "{}, {}, {} added, {} removed",
                    f.path,
                    f.status.word(),
                    f.additions,
                    f.deletions
                );
                if let Some(old) = &f.old_path {
                    s.push_str(&format!(", from {old}"));
                }
                if reviewed() {
                    s.push_str(", reviewed");
                }
                Some(s)
            })
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .min_height(32.0)
        .padding_x(8.0)
        .radius(move || c.get().radius.md)
        .cursor(Cursor::Pointer)
        .text_size(13.0)
        .background(move || {
            if is_selected() {
                Some(c.get().fill_active)
            } else {
                i.hovered().then(|| c.get().fill)
            }
        })
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| key.with_untracked(|k| list.select(k)))
        .on_key_down(move |ev| {
            let k = key.get_untracked();
            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                list.select(&k);
                return true;
            }
            let step = if ev.is(NamedKey::ArrowDown) || is_letter(ev, "j") {
                NamedKey::ArrowDown
            } else if ev.is(NamedKey::ArrowUp) || is_letter(ev, "k") {
                NamedKey::ArrowUp
            } else if ev.is(NamedKey::Home) {
                NamedKey::Home
            } else if ev.is(NamedKey::End) {
                NamedKey::End
            } else {
                return false;
            };
            list.step(&k, step);
            true
        })
        .child(status_letter(c, move || file.with(|f| f.status)))
        .child(
            path_text(c, move || file.with(|f| f.path.clone()), deleted)
                .named("changed-files-path")
                .aria_hidden(true)
                .flex_grow(1.0),
        )
        .child(counts(c, move || file.with(|f| (f.additions, f.deletions))).aria_hidden(true))
        .child(
            show(reviewed, move || {
                div()
                    .named("changed-files-reviewed")
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .justify_content(Justify::End)
                    .width(48.0)
                    .icon_size(14.0)
                    .text_color(move || c.get().fg_muted)
                    .child(icon(Icon::Check))
            })
            .or_else(move || cells(c, move || file.with(|f| (f.additions, f.deletions)))),
        )
}

fn empty(c: ChatcnHandle) -> Div {
    div()
        .named("changed-files-empty")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .gap(4.0)
        .padding_y(24.0)
        .child(gui::text("No changes").text_size(13.0).font_weight(500))
        .child(
            gui::text("The agent has not changed any files yet.")
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
        )
}

fn skeleton(c: ChatcnHandle) -> Div {
    (0..4_u8).fold(
        div()
            .named("changed-files-loading")
            .role(Role::Status)
            .aria_label("Loading changed files")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column),
        move |list, n| {
            list.child(
                div()
                    .named("changed-files-skeleton")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(10.0)
                    .height(32.0)
                    .padding_x(8.0)
                    .child(
                        shadcn::skeleton()
                            .size(16.0)
                            .radius(4.0)
                            .background(move || c.get().fill),
                    )
                    .child(bar(c, if n % 2 == 0 { 180.0 } else { 140.0 }))
                    .child(div().flex_grow(1.0))
                    .child(bar(c, 48.0)),
            )
        },
    )
}
