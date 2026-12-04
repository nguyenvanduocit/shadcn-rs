//! Next edit ghost: the model's next edit shown in a code editor. A `Complete` suggestion continues at the
//! cursor across lines as ghost text; an `Edit` replaces a line range anywhere. A one line edit shows its words
//! removed and added in place; a longer one shows the old lines struck with the new ones under them. A far edit
//! takes two Tabs: the first jumps to it, the second accepts. Esc dismisses. When the edit is below the view, a
//! pill at the edge jumps to it.
//!
//! The status bar is a polite live region saying what Tab will do and where the edit is. Ghost text is italic
//! and muted; removed words are struck and read removed, added words read suggested; nothing rests on colour
//! alone. No motion: Tab is pressed constantly, so jumps scroll at once and edits land without animation.

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Computed, Div, Element, FocusHandle, Icon, NamedKey, Role, ScrollHandle, Signal, div, icon, text,
    text_bound,
};

use crate::code::parts::announcer;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The editor's height of one line.
const LINE: f32 = 20.0;

/// A place in the code: a line from 1 and a column from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct Caret {
    /// The line, from 1.
    pub line: usize,
    /// The column, from 0, in characters.
    pub column: usize,
}

impl Caret {
    /// Line `line`, column `column`.
    #[must_use]
    pub fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// The model's next edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NextEdit {
    /// Text that continues at the cursor, across lines.
    Complete {
        /// The text.
        text: String,
    },
    /// Lines `start_line..=end_line` replaced by `text`.
    Edit {
        /// The first line replaced, from 1.
        start_line: usize,
        /// The last line replaced.
        end_line: usize,
        /// What replaces them.
        text: String,
    },
}

/// Where a far edit stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EditStage {
    /// Shown where it is; Tab jumps to it.
    #[default]
    Suggest,
    /// The cursor is on it; Tab accepts it.
    Jumped,
}

/// What a next edit ghost shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct NextEditGhostProps {
    /// The code.
    pub code: String,
    /// Its file.
    pub path: String,
    /// The cursor.
    pub cursor: Caret,
    /// The next edit.
    pub suggestion: Option<NextEdit>,
    /// The next suggestion is on its way.
    pub pending: bool,
    /// Suggestions are off.
    pub disabled: bool,
    /// A fixed height that scrolls.
    pub height: Option<f32>,
}

impl NextEditGhostProps {
    /// `code` of `path` with the cursor at `cursor`.
    #[must_use]
    pub fn new(path: impl Into<String>, code: impl Into<String>, cursor: Caret) -> Self {
        Self {
            path: path.into(),
            code: code.into(),
            cursor,
            ..Self::default()
        }
    }

    setters!(
        code: String,
        path: String,
        cursor: Caret,
        suggestion: Option<NextEdit>,
        pending: bool,
        disabled: bool,
        height: Option<f32>,
    );
}

/// The code after `edit`, and where the cursor lands: after what it inserted.
#[must_use]
pub fn apply_next_edit(code: &str, cursor: Caret, edit: &NextEdit) -> (String, Caret) {
    let mut lines: Vec<String> = code.split('\n').map(str::to_owned).collect();
    match edit {
        NextEdit::Complete { text } => {
            let i = cursor.line.saturating_sub(1).min(lines.len().saturating_sub(1));
            let line = lines.get(i).cloned().unwrap_or_default();
            let at = line.char_indices().nth(cursor.column).map_or(line.len(), |(b, _)| b);
            let (head, tail) = line.split_at(at);
            let joined = format!("{head}{text}{tail}");
            let added: Vec<&str> = text.split('\n').collect();
            let last = added.last().map_or(0, |l| l.chars().count());
            let column = if added.len() > 1 {
                last
            } else {
                cursor.column.saturating_add(last)
            };
            let line = cursor.line.saturating_add(added.len().saturating_sub(1));
            let new: Vec<String> = joined.split('\n').map(str::to_owned).collect();
            if i < lines.len() {
                lines.splice(i..=i, new);
            }
            (lines.join("\n"), Caret::new(line, column))
        }
        NextEdit::Edit {
            start_line,
            end_line,
            text,
        } => {
            let from = start_line.saturating_sub(1).min(lines.len());
            let to = (*end_line).max(*start_line).min(lines.len());
            let new: Vec<String> = text.split('\n').map(str::to_owned).collect();
            let last = new.last().map_or(0, |l| l.chars().count());
            let line = start_line.saturating_add(new.len().saturating_sub(1));
            lines.splice(from..to, new);
            (lines.join("\n"), Caret::new(line, last))
        }
    }
}

/// `edit`, made against `from`, carried to the code `to`: an `Edit` whose lines are still there, untouched, moves
/// with them (`crate::composer::rebase`, which refuses a range an ambiguous change could touch). A completion keeps
/// only while the code is unchanged, since it continues at a place the change may have moved. `None` when the
/// target is gone or cannot be told apart: the suggestion is dropped, never applied to other lines.
#[must_use]
pub fn rebase_next_edit(from: &str, edit: &NextEdit, to: &str) -> Option<NextEdit> {
    if from == to {
        return Some(edit.clone());
    }
    let NextEdit::Edit {
        start_line,
        end_line,
        text,
    } = edit
    else {
        return None;
    };
    let (first, last) = (*start_line, (*end_line).max(*start_line));
    let mut starts = vec![0_usize];
    starts.extend(from.match_indices('\n').map(|(i, _)| i.saturating_add(1)));
    let s = *starts.get(first.checked_sub(1)?)?;
    let e = starts.get(last).map_or(from.len(), |next| next.saturating_sub(1));
    let (ns, ne) = crate::composer::rebase(from, to, (s, e))?;
    // The block still starts and ends a line.
    let at_start = ns == 0 || to.as_bytes().get(ns.checked_sub(1)?) == Some(&b'\n');
    let at_end = ne == to.len() || to.as_bytes().get(ne) == Some(&b'\n');
    if !at_start || !at_end {
        return None;
    }
    let line = to.get(..ns)?.matches('\n').count().saturating_add(1);
    Some(NextEdit::Edit {
        start_line: line,
        end_line: line.saturating_add(last.saturating_sub(first)),
        text: text.clone(),
    })
}

/// How a run of a line looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SegLook {
    /// The code.
    Plain,
    /// Ghost text: suggested, not yet there.
    Ghost,
    /// Words the edit removes.
    Removed,
    /// Words the edit adds.
    Added,
    /// The caret.
    Caret,
}

/// How a row of the editor shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowLook {
    /// A line.
    Plain,
    /// The cursor's line.
    Cursor,
    /// A ghost line under the cursor's.
    Ghost,
    /// A line with words removed and added in place.
    Words,
    /// A replaced line, struck.
    Struck,
    /// A replacing line.
    Added,
}

/// One row of the editor.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EditorRow {
    /// Its key: look, line and place under the line.
    pub key: (u8, usize, usize),
    /// Its line number (none for a suggested line).
    pub number: Option<usize>,
    /// How it shows.
    pub look: RowLook,
    /// Its runs.
    pub segs: Vec<(SegLook, String)>,
    /// The far edit's marker.
    pub marker: bool,
    /// What Tab does here (`to accept`).
    pub hint: Option<&'static str>,
    /// What a reader hears.
    pub label: String,
}

/// A line split into words (letters, digits and `_`) and single other characters.
fn tokens(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut word = String::new();
    for ch in s.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            word.push(ch);
        } else {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            out.push(ch.to_string());
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// `old` turned into `new` word by word: the common start, what is removed, what is added, the common end.
#[must_use]
pub fn word_diff(old: &str, new: &str) -> Vec<(SegLook, String)> {
    let (a, b) = (tokens(old), tokens(new));
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let room = a.len().min(b.len()).saturating_sub(pre);
    let post = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take(room)
        .take_while(|(x, y)| x == y)
        .count();
    let join = |v: &[String]| v.concat();
    let mut out = Vec::new();
    let mut push = |look, t: String| {
        if !t.is_empty() {
            out.push((look, t));
        }
    };
    push(SegLook::Plain, join(a.get(..pre).unwrap_or_default()));
    push(
        SegLook::Removed,
        join(a.get(pre..a.len().saturating_sub(post)).unwrap_or_default()),
    );
    push(
        SegLook::Added,
        join(b.get(pre..b.len().saturating_sub(post)).unwrap_or_default()),
    );
    push(
        SegLook::Plain,
        join(a.get(a.len().saturating_sub(post)..).unwrap_or_default()),
    );
    out
}

fn split_at_char(s: &str, n: usize) -> (String, String) {
    let at = s.char_indices().nth(n).map_or(s.len(), |(b, _)| b);
    let (a, b) = s.split_at(at);
    (a.to_owned(), b.to_owned())
}

fn indent(s: &str) -> usize {
    s.chars().take_while(|c| c.is_whitespace()).count()
}

/// Where the cursor is: on a jumped edit, at the indent of its first line.
#[must_use]
pub fn shown_cursor(p: &NextEditGhostProps, jumped: bool) -> Caret {
    match (&p.suggestion, jumped) {
        (Some(NextEdit::Edit { start_line, .. }), true) => {
            let line = p.code.split('\n').nth(start_line.saturating_sub(1)).unwrap_or_default();
            Caret::new(*start_line, indent(line))
        }
        _ => p.cursor,
    }
}

/// Whether the shown edit is away from the cursor and waits for the jump.
#[must_use]
pub fn is_far(p: &NextEditGhostProps, jumped: bool) -> bool {
    match &p.suggestion {
        Some(NextEdit::Edit {
            start_line, end_line, ..
        }) => !jumped && !(*start_line..=(*end_line).max(*start_line)).contains(&p.cursor.line),
        _ => false,
    }
}

/// The editor's rows for `p`: the code, the suggestion (when `shown`) laid into it.
#[must_use]
pub fn editor_rows(p: &NextEditGhostProps, jumped: bool, shown: bool) -> Vec<EditorRow> {
    let suggestion = if shown && !p.disabled {
        p.suggestion.as_ref()
    } else {
        None
    };
    let cursor = shown_cursor(p, jumped);
    let far = shown && is_far(p, jumped);
    let hint = if far { "to jump here" } else { "to accept" };
    let mut rows = Vec::new();
    let plain = |n: usize, line: &str, caret: Option<usize>| {
        let segs = match caret {
            Some(col) => {
                let (a, b) = split_at_char(line, col);
                vec![
                    (SegLook::Plain, a),
                    (SegLook::Caret, String::new()),
                    (SegLook::Plain, b),
                ]
            }
            None => vec![(SegLook::Plain, line.to_owned())],
        };
        EditorRow {
            key: (0, n, 0),
            number: Some(n),
            look: if caret.is_some() {
                RowLook::Cursor
            } else {
                RowLook::Plain
            },
            segs,
            marker: false,
            hint: None,
            label: format!("Line {n}: {line}"),
        }
    };
    for (i, line) in p.code.split('\n').enumerate() {
        let n = i.saturating_add(1);
        let caret = (n == cursor.line).then_some(cursor.column);
        match suggestion {
            Some(NextEdit::Complete { text }) if n == cursor.line => {
                let (a, b) = split_at_char(line, cursor.column);
                let mut ghost = text.split('\n');
                let first = ghost.next().unwrap_or_default().to_owned();
                let rest: Vec<String> = ghost.map(str::to_owned).collect();
                rows.push(EditorRow {
                    key: (0, n, 0),
                    number: Some(n),
                    look: RowLook::Cursor,
                    segs: vec![
                        (SegLook::Plain, a.clone()),
                        (SegLook::Caret, String::new()),
                        (SegLook::Ghost, first.clone()),
                        (SegLook::Plain, b.clone()),
                    ],
                    marker: false,
                    hint: rest.is_empty().then_some(hint),
                    label: format!("Line {n}: {a}{b}, suggested: {first}"),
                });
                let last = rest.len();
                for (k, g) in rest.into_iter().enumerate() {
                    rows.push(EditorRow {
                        key: (1, n, k),
                        number: None,
                        look: RowLook::Ghost,
                        label: format!("Suggested: {g}"),
                        segs: vec![(SegLook::Ghost, g)],
                        marker: false,
                        hint: (k.saturating_add(1) == last).then_some(hint),
                    });
                }
            }
            Some(NextEdit::Edit {
                start_line,
                end_line,
                text,
            }) if (*start_line..=(*end_line).max(*start_line)).contains(&n) => {
                let single = start_line == end_line && !text.contains('\n');
                if single {
                    let segs = word_diff(line, text);
                    let said: Vec<String> = segs
                        .iter()
                        .map(|(look, t)| match look {
                            SegLook::Removed => format!(" removed {t} "),
                            SegLook::Added => format!(" suggested {t} "),
                            _ => t.clone(),
                        })
                        .collect();
                    rows.push(EditorRow {
                        key: (2, n, 0),
                        number: Some(n),
                        look: RowLook::Words,
                        segs,
                        marker: far,
                        hint: Some(hint),
                        label: format!("Line {n}: {}", said.concat()),
                    });
                    continue;
                }
                rows.push(EditorRow {
                    key: (3, n, 0),
                    number: Some(n),
                    look: RowLook::Struck,
                    segs: vec![(SegLook::Removed, line.to_owned())],
                    marker: far && n == *start_line,
                    hint: None,
                    label: format!("Removed line {n}: {line}"),
                });
                if n == (*end_line).max(*start_line) {
                    let new: Vec<&str> = text.split('\n').collect();
                    let last = new.len();
                    for (k, t) in new.into_iter().enumerate() {
                        rows.push(EditorRow {
                            key: (4, n, k),
                            number: None,
                            look: RowLook::Added,
                            segs: vec![(SegLook::Plain, t.to_owned())],
                            marker: false,
                            hint: (k.saturating_add(1) == last).then_some(hint),
                            label: format!("Suggested: {t}"),
                        });
                    }
                }
            }
            _ => rows.push(plain(n, line, caret)),
        }
    }
    rows
}

/// What the status bar says.
#[must_use]
pub fn status_words(p: &NextEditGhostProps, jumped: bool, shown: bool) -> String {
    if p.disabled {
        return "Suggestions are off".to_owned();
    }
    if p.pending {
        return "Thinking".to_owned();
    }
    match (&p.suggestion, shown) {
        (Some(NextEdit::Edit { start_line, .. }), true) if is_far(p, jumped) => {
            format!("Next edit at line {start_line}. Tab to jump, Esc to dismiss.")
        }
        (Some(_), true) => "Tab to accept, Esc to dismiss.".to_owned(),
        _ => String::new(),
    }
}

/// A next edit ghost being built.
#[must_use]
pub struct NextEditGhost {
    props: Value<NextEditGhostProps>,
    accept: Option<Callback<(String, Caret)>>,
    dismiss: Option<Callback<()>>,
    stage: Option<Callback<EditStage>>,
}

/// A next edit ghost of `props`.
pub fn next_edit_ghost<M>(props: impl IntoValue<NextEditGhostProps, M>) -> NextEditGhost {
    NextEditGhost {
        props: props.into_value(),
        accept: None,
        dismiss: None,
        stage: None,
    }
}

impl NextEditGhost {
    /// Hears an edit accepted: the code after it and where the cursor lands.
    pub fn on_accept(mut self, f: impl Fn(String, Caret) + 'static) -> Self {
        self.accept = Some(Callback::new(move |(code, cursor)| f(code, cursor)));
        self
    }

    /// Hears Esc.
    pub fn on_dismiss(mut self, f: impl Fn() + 'static) -> Self {
        self.dismiss = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears a far edit's stage change.
    pub fn on_stage_change(mut self, f: impl Fn(EditStage) + 'static) -> Self {
        self.stage = Some(Callback::new(f));
        self
    }
}

/// The editor's state. `data` is the props with the suggestion carried to the current code (`rebase_next_edit`
/// from the code it arrived with). Whether the suggestion was jumped to, and whether it was dismissed or accepted,
/// belong to that offer: both reset each time the suggestion given changes, so the same edit offered again after
/// it went away is a new offer, and an edit that moved with the code is still the one jumped to.
#[derive(Clone, Copy)]
struct Ghost {
    data: Computed<NextEditGhostProps>,
    jumped: Signal<bool>,
    hidden: Signal<bool>,
    scroll: ScrollHandle,
}

impl Ghost {
    fn jumped(self) -> bool {
        self.data.with(|p| p.suggestion.is_some()) && self.jumped.get()
    }

    fn shown(self) -> bool {
        self.data.with(|p| p.suggestion.is_some()) && !self.hidden.get()
    }

    fn jump(self, stage: Option<&Callback<EditStage>>) {
        let (s, h) = self.data.with_untracked(|p| (p.suggestion.clone(), p.height));
        if let Some(NextEdit::Edit { start_line, .. }) = &s {
            let y = f32::from(u16::try_from(start_line.saturating_sub(1)).unwrap_or(u16::MAX)) * LINE;
            self.scroll.scroll_to((0.0, (y - h.unwrap_or(0.0) / 3.0).max(0.0)));
        }
        self.jumped.set(true);
        if let Some(f) = stage {
            let _ = f.call(EditStage::Jumped);
        }
    }

    /// Tab: jump to a far edit, else accept. False when there is nothing to do, so Tab moves focus on.
    fn tab(self, accept: Option<&Callback<(String, Caret)>>, stage: Option<&Callback<EditStage>>) -> bool {
        if !gui::untrack(|| self.shown()) || self.data.with_untracked(|p| p.disabled) {
            return false;
        }
        let jumped = gui::untrack(|| self.jumped());
        if self.data.with_untracked(|p| is_far(p, jumped)) {
            self.jump(stage);
            return true;
        }
        let done = self
            .data
            .with_untracked(|p| p.suggestion.as_ref().map(|e| apply_next_edit(&p.code, p.cursor, e)));
        self.hidden.set(true);
        if let (Some(f), Some(done)) = (accept, done) {
            let _ = f.call(done);
        }
        true
    }

    fn escape(self, dismiss: Option<&Callback<()>>) -> bool {
        if !gui::untrack(|| self.shown()) {
            return false;
        }
        self.hidden.set(true);
        if let Some(f) = dismiss {
            let _ = f.call(());
        }
        true
    }
}

impl IntoElement for NextEditGhost {
    fn into_element(self) -> Element {
        let Self {
            props,
            accept,
            dismiss,
            stage,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let given = Computed::new(move || crate::read(&props));
            // The suggestion as given and the code it was made against; a new offer starts unjumped and shown.
            let base = Signal::new(given.with_untracked(|p| (p.suggestion.clone(), p.code.clone())));
            let jumped = Signal::new(false);
            let hidden = Signal::new(false);
            let _offer = gui::watch(
                move || given.with(|p| p.suggestion.clone()),
                move |s: &Option<NextEdit>, _| {
                    let code = given.with_untracked(|p| p.code.clone());
                    gui::batch(|| {
                        base.set((s.clone(), code));
                        jumped.set(false);
                        hidden.set(false);
                    });
                },
            );
            let data = Computed::new(move || {
                let mut p = given.get();
                p.suggestion = base.with(|(s, from)| s.as_ref().and_then(|e| rebase_next_edit(from, e, &p.code)));
                p
            });
            let g = Ghost {
                data,
                jumped,
                hidden,
                scroll: ScrollHandle::new(),
            };
            let focus = FocusHandle::new();
            let rows = move || {
                let (j, s) = (g.jumped(), g.shown());
                data.with(|p| editor_rows(p, j, s))
            };
            let status = move || {
                let (j, s) = (g.jumped(), g.shown());
                data.with(|p| status_words(p, j, s))
            };
            let cursor = move || {
                let j = g.jumped();
                data.with(|p| shown_cursor(p, j))
            };
            // The far edit sits below the view: the pill at the edge jumps to it.
            let below = move || {
                let far = g.shown() && !data.with(|p| p.disabled) && data.with(|p| is_far(p, g.jumped()));
                far && data.with(|p| match (&p.suggestion, p.height) {
                    (Some(NextEdit::Edit { start_line, .. }), Some(h)) => {
                        f32::from(u16::try_from(*start_line).unwrap_or(u16::MAX)) * LINE > h - 16.0
                    }
                    _ => false,
                })
            };
            let (tab_accept, tab_stage, esc) = (accept.clone(), stage.clone(), dismiss.clone());
            let pill_stage = stage;
            let (dir, file) = data.with_untracked(|p| {
                let (d, f) = crate::code::parts::split_path(&p.path);
                (d.to_owned(), f.to_owned())
            });
            let editor = div()
                .named("next-edit-editor")
                .role(Role::TextInput)
                .aria_label(move || Some(data.with(|p| format!("Code, {}", p.path))))
                .aria_description(status)
                .focusable()
                .track_focus(focus)
                .track_scroll(&g.scroll)
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Tab) && !ev.modifiers.shift {
                        return g.tab(tab_accept.as_ref(), tab_stage.as_ref());
                    }
                    if ev.is(NamedKey::Escape) {
                        return g.escape(esc.as_ref());
                    }
                    false
                })
                .when_some(data.with_untracked(|p| p.height), |d, h| {
                    d.height(h).overflow_y(Overflow::Scroll)
                })
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .padding_y(8.0)
                .font_family(move || c.mono())
                .text_size(12.5)
                .line_height(LINE)
                .child(each(rows, |r: &EditorRow| r.key, move |row| editor_row(c, row)));
            let pill = show(below, move || {
                let s = pill_stage.clone();
                div()
                    .position(Position::Absolute)
                    .bottom(8.0)
                    .left(0.0)
                    .right(0.0)
                    .display(Display::Flex)
                    .justify_content(Justify::Center)
                    .pass_through()
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Xs)
                            .named("next-edit-jump")
                            .into_div()
                            .radius(999.0)
                            .gap(6.0)
                            .on_click(move |_| {
                                g.jump(s.as_ref());
                                focus.focus();
                            })
                            .child(icon(Icon::ArrowDown).size(12.0))
                            .child(text_bound(move || {
                                data.with(|p| match &p.suggestion {
                                    Some(NextEdit::Edit { start_line, .. }) => format!("Jump to line {start_line}"),
                                    _ => String::new(),
                                })
                            }))
                            .child(text("Tab").aria_hidden(true).text_color(move || c.get().fg_subtle)),
                    )
            });
            crate::code::parts::card(c, "next-edit-ghost")
                .child(announcer("next-edit-said", status))
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .height(40.0)
                        .padding_x(16.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .font_family(move || c.mono())
                        .text_size(12.5)
                        .child(text(dir).text_color(move || c.get().fg_muted))
                        .child(text(file).font_weight(600)),
                )
                .child(div().position(Position::Relative).child(editor).child(pill))
                .child(
                    div()
                        .named("next-edit-status")
                        .aria_hidden(true)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(16.0)
                        .height(36.0)
                        .padding_x(16.0)
                        .border_top(1.0)
                        .border_color(move || c.get().border)
                        .text_size(11.5)
                        .text_color(move || c.get().fg_muted)
                        .child(
                            text_bound(status)
                                .flex_grow(1.0)
                                .font_weight(move || if data.with(|p| p.pending) { 600 } else { 400 }),
                        )
                        .child(text_bound(move || {
                            let at = cursor();
                            format!("Ln {}, Col {}", at.line, at.column.saturating_add(1))
                        }))
                        .child(show(
                            move || !focus.is_focused() && !data.with(|p| p.disabled),
                            || text("Click the editor to use Tab"),
                        )),
                )
                .into_element()
        })
        .into_element()
    }
}

fn editor_row(c: ChatcnHandle, row: Row<EditorRow, (u8, usize, usize)>) -> Div {
    let look = move || row.with_item(|r| r.look);
    div()
        .named("next-edit-row")
        .role(Role::Row)
        .aria_label(move || Some(row.with_item(|r| r.label.clone())))
        .display(Display::Flex)
        .align_items(Align::Start)
        .min_height(LINE)
        .padding_right(16.0)
        .background(move || {
            let t = c.get();
            match look() {
                RowLook::Cursor => Some(t.fill),
                RowLook::Words if row.with_item(|r| r.marker) => Some(t.fill),
                RowLook::Struck => Some(t.status.red.bg),
                RowLook::Added => Some(t.status.green.bg),
                _ => None,
            }
        })
        .child(
            text_bound(move || if row.with_item(|r| r.marker) { "\u{2192}" } else { "" }.to_owned())
                .aria_hidden(true)
                .width(16.0)
                .flex_shrink(0.0)
                .text_align(TextAlign::Right)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            text_bound(move || {
                row.with_item(|r| match (r.number, r.look) {
                    (Some(n), _) => n.to_string(),
                    (None, RowLook::Added) => "+".to_owned(),
                    (None, _) => String::new(),
                })
            })
            .aria_hidden(true)
            .width(32.0)
            .flex_shrink(0.0)
            .padding_right(16.0)
            .text_align(TextAlign::Right)
            .tabular_nums(true)
            .text_color(move || {
                if look() == RowLook::Added {
                    c.get().status.green.fg
                } else {
                    c.get().fg_subtle
                }
            }),
        )
        .child(
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::Center)
                .min_width(0.0)
                .child(each(
                    move || row.with_item(|r| r.segs.iter().cloned().enumerate().collect::<Vec<_>>()),
                    |s: &(usize, (SegLook, String))| (s.0, s.1.0),
                    move |seg| seg_view(c, look, seg),
                ))
                .child(show(
                    move || row.with_item(|r| r.hint.is_some()),
                    move || {
                        div()
                            .named("next-edit-hint")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .margin_left(10.0)
                            .padding_x(6.0)
                            .height(18.0)
                            .radius(move || c.get().radius.sm)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .background(move || c.get().card)
                            .font_family(move || c.shadcn().font(shadcn::design::FontRole::Sans))
                            .text_size(11.0)
                            .child(text("Tab").font_weight(600))
                            .child(
                                text_bound(move || row.with_item(|r| r.hint.unwrap_or_default().to_owned()))
                                    .text_color(move || c.get().fg_muted),
                            )
                    },
                )),
        )
}

fn seg_view(
    c: ChatcnHandle,
    look: impl Fn() -> RowLook + Copy + 'static,
    seg: Row<(usize, (SegLook, String)), (usize, SegLook)>,
) -> Element {
    let kind = move || seg.with_item(|s| s.1.0);
    gui::component::dynamic_view(kind, move |k| {
        if *k == SegLook::Caret {
            return div()
                .named("next-edit-caret")
                .width(1.5)
                .height(16.0)
                .background(move || c.get().fg)
                .into_element();
        }
        let k = *k;
        text_bound(move || seg.with_item(|s| s.1.1.clone()))
            .italic(k == SegLook::Ghost)
            .line_through(move || k == SegLook::Removed || look() == RowLook::Struck)
            .background(move || match k {
                SegLook::Removed => Some(c.get().status.red.bg),
                SegLook::Added => Some(c.get().status.green.bg),
                _ => None,
            })
            .text_color(move || {
                let t = c.get();
                match (k, look()) {
                    (SegLook::Ghost, _) => t.fg_subtle,
                    (SegLook::Removed, _) | (_, RowLook::Struck) => t.status.red.fg,
                    (SegLook::Added, _) => t.status.green.fg,
                    _ => t.fg,
                }
            })
            .into_element()
    })
    .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_diff_keeps_the_common_words_and_swaps_the_middle() {
        assert_eq!(
            word_diff("log.info(\"x\", { userId })", "log.info(\"x\", { accountId })"),
            [
                (SegLook::Plain, "log.info(\"x\", { ".to_owned()),
                (SegLook::Removed, "userId".to_owned()),
                (SegLook::Added, "accountId".to_owned()),
                (SegLook::Plain, " })".to_owned()),
            ]
        );
    }

    #[test]
    fn apply_inserts_a_completion_and_replaces_a_range() {
        let code = "a\n  b\nc";
        let (got, at) = apply_next_edit(
            code,
            Caret::new(2, 2),
            &NextEdit::Complete {
                text: "x\ny".to_owned(),
            },
        );
        assert_eq!(got, "a\n  x\nyb\nc");
        assert_eq!(at, Caret::new(3, 1));
        let (got, at) = apply_next_edit(
            code,
            Caret::new(1, 0),
            &NextEdit::Edit {
                start_line: 2,
                end_line: 3,
                text: "B\nC\nD".to_owned(),
            },
        );
        assert_eq!(got, "a\nB\nC\nD");
        assert_eq!(at, Caret::new(4, 1));
    }
}
