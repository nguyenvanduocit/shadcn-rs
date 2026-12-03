//! Checkpoint: a restore point in the thread, a divider with "Rewind to here" at its end. Rewinding asks first and
//! lists what will be lost: the messages after this point and every file change, with its lines added and removed.
//!
//! The confirmation is chatcn's popover (a title and a description, focus back on the trigger when it closes,
//! Escape closes it, Tab moves between Cancel and Rewind); it scales from 0.96 over 180 ms and leaves in 140 ms.
//! Line counts are read as words ("18 lines added, 64 lines removed"). While `restoring` holds, the trigger shows
//! progress; `disabled` (while a reply streams) keeps it from opening.

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, ComponentElement, Div, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::conversation::glyphs;
use crate::conversation::parts::call;
use crate::primitives::popover::{popover, popover_title};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A file changed after the checkpoint.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct CheckpointFile {
    /// Its path.
    pub path: String,
    /// Lines added.
    pub additions: Option<u32>,
    /// Lines removed.
    pub deletions: Option<u32>,
}

impl CheckpointFile {
    setters!(additions: Option<u32>, deletions: Option<u32>);

    /// A change to `path`.
    #[must_use]
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            additions: None,
            deletions: None,
        }
    }

    /// Its line counts in words: "18 lines added, 64 lines removed".
    #[must_use]
    pub fn spoken(&self) -> String {
        let lines = |n: u32| {
            if n == 1 {
                "1 line".to_owned()
            } else {
                format!("{n} lines")
            }
        };
        let mut parts = Vec::new();
        parts.extend(self.additions.map(|n| format!("{} added", lines(n))));
        parts.extend(self.deletions.map(|n| format!("{} removed", lines(n))));
        if parts.is_empty() {
            self.path.clone()
        } else {
            format!("{}: {}", self.path, parts.join(", "))
        }
    }
}

/// What a checkpoint shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct CheckpointProps {
    /// Its name; "Checkpoint" by default.
    pub label: String,
    /// When it was taken (a value or a closure); left out when empty.
    pub time: Value<String>,
    /// Messages after this point (a value or a closure).
    pub messages: Value<usize>,
    /// File changes after this point (a value or a closure).
    pub files: Value<Vec<CheckpointFile>>,
    /// Rewinding is under way: the trigger shows progress (a value or a closure).
    pub restoring: Value<bool>,
    /// It cannot be rewound to now (a value or a closure).
    pub disabled: Value<bool>,
    /// Called once the rewind is confirmed.
    pub on_restore: Option<Callback<()>>,
}

impl Default for CheckpointProps {
    fn default() -> Self {
        Self {
            label: "Checkpoint".to_owned(),
            time: Value::Fixed(String::new()),
            messages: Value::Fixed(0),
            files: Value::Fixed(Vec::new()),
            restoring: Value::Fixed(false),
            disabled: Value::Fixed(false),
            on_restore: None,
        }
    }
}

impl CheckpointProps {
    setters!(label: String);

    /// Set [`time`](Self::time): a value or a closure.
    #[must_use]
    pub fn time<M>(mut self, time: impl IntoValue<String, M>) -> Self {
        self.time = time.into_value();
        self
    }

    /// Set [`messages`](Self::messages): a value or a closure.
    #[must_use]
    pub fn messages<M>(mut self, messages: impl IntoValue<usize, M>) -> Self {
        self.messages = messages.into_value();
        self
    }

    /// Set [`files`](Self::files): a value or a closure.
    #[must_use]
    pub fn files<M>(mut self, files: impl IntoValue<Vec<CheckpointFile>, M>) -> Self {
        self.files = files.into_value();
        self
    }

    /// Set [`restoring`](Self::restoring): a value or a closure.
    #[must_use]
    pub fn restoring<M>(mut self, restoring: impl IntoValue<bool, M>) -> Self {
        self.restoring = restoring.into_value();
        self
    }

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Set [`on_restore`](Self::on_restore).
    #[must_use]
    pub fn on_restore(mut self, f: impl Fn() + 'static) -> Self {
        self.on_restore = Some(Callback::new(move |()| f()));
        self
    }
}

/// What rewinding removes, in a sentence.
#[must_use]
pub fn rewind_summary(messages: usize, files: usize) -> String {
    let count = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {many}")
        }
    };
    match (messages, files) {
        (0, 0) => "Nothing after this point changes.".to_owned(),
        (m, 0) => format!("This removes the {} after it.", count(m, "message", "messages")),
        (0, f) => format!("This undoes the changes to {}.", count(f, "file", "files")),
        (m, f) => format!(
            "This removes the {} after it and undoes the changes to {}.",
            count(m, "message", "messages"),
            count(f, "file", "files")
        ),
    }
}

fn hairline(c: ChatcnHandle, grow: bool) -> Div {
    let d = div().aria_hidden(true).height(1.0).background(move || c.get().border);
    if grow {
        d.min_width(24.0).flex_grow(1.0).flex_basis(0.0)
    } else {
        d.width(16.0).flex_shrink(0.0)
    }
}

/// A checkpoint: an instance that keeps its confirmation open or closed.
#[must_use]
pub fn checkpoint(props: CheckpointProps) -> ComponentElement {
    once::component(move || {
        let c = use_chatcn();
        let CheckpointProps {
            label,
            time,
            messages,
            files,
            restoring,
            disabled,
            on_restore,
        } = props;
        let open = Signal::labeled("checkpoint open", false);
        let has_time = time.clone();
        let busy = restoring.clone();
        let off = disabled.clone();
        let off_open = disabled.clone();
        let trigger = button(ButtonVariant::Ghost, ButtonSize::Xs)
            .named("checkpoint-rewind")
            .text_color(move || c.get().fg_muted)
            .child(show(
                move || crate::read(&busy),
                || shadcn::spinner().size(12.0).named("checkpoint-restoring"),
            ))
            .child("Rewind to here")
            .into_div()
            .unavailable(move || crate::read(&off) || crate::read(&restoring))
            .opacity(move || if crate::read(&disabled) { 0.5 } else { 1.0 });
        let confirm = popover(trigger, move |p| {
            let (messages, files) = (messages.clone(), files.clone());
            let listed = files.clone();
            let on_restore = on_restore.clone();
            p.align(gui::SideAlign::End).padding(12.0).width(300.0).child(
                div()
                    .named("checkpoint-confirm")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(10.0)
                    .child(popover_title("Rewind to this checkpoint?"))
                    .child(
                        text_bound(move || rewind_summary(crate::read(&messages), crate::read(&files).len()))
                            .named("checkpoint-summary")
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        div()
                            .named("checkpoint-files")
                            .role(Role::List)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(4.0)
                            .child(each(
                                move || crate::read(&listed),
                                |f: &CheckpointFile| f.path.clone(),
                                move |row| file_row(c, row),
                            )),
                    )
                    .child(
                        div()
                            .display(Display::Flex)
                            .justify_content(Justify::End)
                            .gap(8.0)
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::Sm)
                                    .named("checkpoint-cancel")
                                    .child("Cancel")
                                    .on_click(move |_| open.set(false)),
                            )
                            .child(
                                button(ButtonVariant::Destructive, ButtonSize::Sm)
                                    .named("checkpoint-confirm-rewind")
                                    .child("Rewind")
                                    .on_click(move |_| {
                                        open.set(false);
                                        call(on_restore.as_ref(), ());
                                    }),
                            ),
                    ),
            )
        })
        .open(open)
        .on_open_change(move |o: bool| {
            if o && gui::untrack(|| crate::read(&off_open)) {
                open.set(false);
            }
        });
        div()
            .named("checkpoint")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(12.0)
            .width(pct(100.0))
            .min_width(0.0)
            .text_size(12.0)
            .text_color(move || c.get().fg_subtle)
            .child(hairline(c, false))
            .child(
                div()
                    .named("checkpoint-label")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .min_width(0.0)
                    .icon_size(14.0)
                    .child(icon(glyphs::history()).flex_shrink(0.0))
                    .child(text(label).truncate(true))
                    .child(show(
                        move || !crate::read(&has_time).is_empty(),
                        move || {
                            let time = time.clone();
                            div()
                                .display(Display::Flex)
                                .gap(6.0)
                                .child(text("·").aria_hidden(true))
                                .child(text_bound(move || crate::read(&time)).tabular_nums(true))
                        },
                    )),
            )
            .child(hairline(c, true))
            .child(confirm)
    })
}

/// A file row: its path, then +added and −removed, read as words.
///
/// Keyed by path; the counts are read through the row in bindings, so new counts for the same file show.
fn file_row(c: ChatcnHandle, row: Row<CheckpointFile, String>) -> Div {
    let added = move || row.with_item(|f| f.additions);
    let removed = move || row.with_item(|f| f.deletions);
    div()
        .named("checkpoint-file")
        .role(Role::ListItem)
        .aria_label(move || Some(row.with_item(CheckpointFile::spoken)))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .text_size(12.0)
        .child(
            text(row.key())
                .font_family(move || c.mono())
                .truncate(true)
                .min_width(0.0)
                .flex_shrink(1.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(div().flex_grow(1.0))
        .child(show(
            move || added().is_some(),
            move || {
                text_bound(move || format!("+{}", added().unwrap_or(0)))
                    .aria_hidden(true)
                    .tabular_nums(true)
                    .text_color(move || c.get().status.green.fg)
            },
        ))
        .child(show(
            move || removed().is_some(),
            move || {
                text_bound(move || format!("−{}", removed().unwrap_or(0)))
                    .aria_hidden(true)
                    .tabular_nums(true)
                    .text_color(move || c.get().status.red.fg)
            },
        ))
}
