//! File edit tool: a file edit as a tool call. The path and `+5 -3` in the header, and a unified mini diff that
//! reads without colour: added lines sit on a fill in full ink and medium weight, removed lines are struck through
//! in gray, the plus and minus signs carry the meaning, and a reader hears Added and Removed before each line.
//! While the edit waits for approval, the diff is what the user approves.
//!
//! The diff is computed line by line from `old_text` and `new_text` (a longest common subsequence over what differs
//! between their common head and tail), read from a unified `diff`, or given as `lines`.

use gui::component::{each, show};
use gui::prelude::*;
use gui::{Callback, Computed, Element, Icon, Role, Signal, div, icon, span, text_bound, text_spans};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::agents::parts::Latest;
use crate::agents::renderers::{ToolKind, ToolRenderers, int_field, text_field, tool_builder, tool_setters};
use crate::agents::tool_call::ToolCallProps;
use crate::contract::ToolDisplayState;
use crate::theme::{ChatcnHandle, Radii};

/// The tool names the file edit renderer draws.
pub const TOOL_FILE_EDIT_NAMES: &[&str] = &[
    "edit_file",
    "file_edit",
    "edit",
    "str_replace",
    "str_replace_editor",
    "replace_in_file",
    "apply_patch",
    "patch",
    "multi_edit",
];

/// Rows of a diff shown before Show all.
const DIFF_ROWS: usize = 60;

/// What a diff line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DiffKind {
    /// Unchanged.
    #[default]
    Context,
    /// Added.
    Added,
    /// Removed.
    Removed,
}

/// One line of a diff.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct DiffLine {
    /// Added, removed or unchanged.
    pub kind: DiffKind,
    /// The line's text, without its sign.
    pub text: String,
    /// Its number in the old file (removed and unchanged lines).
    pub old_line: Option<usize>,
    /// Its number in the new file (added and unchanged lines).
    pub new_line: Option<usize>,
}

impl DiffLine {
    /// A line of `kind`.
    #[must_use]
    pub fn new(kind: DiffKind, text: impl Into<String>, old_line: Option<usize>, new_line: Option<usize>) -> Self {
        Self {
            kind,
            text: text.into(),
            old_line,
            new_line,
        }
    }

    /// The number the gutter shows: the new file's, or the old file's for a removed line.
    #[must_use]
    pub fn number(&self) -> Option<usize> {
        match self.kind {
            DiffKind::Removed => self.old_line,
            _ => self.new_line,
        }
    }
}

/// Lines whose product past this are not matched line by line: what differs shows as removed, then added.
const LCS_CELLS: usize = 1_000_000;

/// The line diff of `old` and `new`, numbered from `start_line`.
#[must_use]
pub fn diff_lines(old: &str, new: &str, start_line: usize) -> Vec<DiffLine> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a
        .iter()
        .skip(head)
        .rev()
        .zip(b.iter().skip(head).rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (am, bm) = (
        a.get(head..a.len().saturating_sub(tail)).unwrap_or_default(),
        b.get(head..b.len().saturating_sub(tail)).unwrap_or_default(),
    );
    let mut ops: Vec<(DiffKind, &str)> = a.iter().take(head).map(|l| (DiffKind::Context, *l)).collect();
    ops.extend(middle(am, bm));
    ops.extend(
        a.iter()
            .skip(a.len().saturating_sub(tail))
            .map(|l| (DiffKind::Context, *l)),
    );
    let (mut o, mut n) = (start_line, start_line);
    ops.into_iter()
        .map(|(kind, text)| {
            let line = match kind {
                DiffKind::Context => DiffLine::new(kind, text, Some(o), Some(n)),
                DiffKind::Removed => DiffLine::new(kind, text, Some(o), None),
                DiffKind::Added => DiffLine::new(kind, text, None, Some(n)),
            };
            if kind != DiffKind::Added {
                o = o.saturating_add(1);
            }
            if kind != DiffKind::Removed {
                n = n.saturating_add(1);
            }
            line
        })
        .collect()
}

/// What differs between the common head and tail, as removed, added and unchanged lines.
fn middle<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<(DiffKind, &'a str)> {
    if a.len().saturating_mul(b.len()) > LCS_CELLS || a.is_empty() || b.is_empty() {
        let mut out: Vec<(DiffKind, &str)> = a.iter().map(|l| (DiffKind::Removed, *l)).collect();
        out.extend(b.iter().map(|l| (DiffKind::Added, *l)));
        return out;
    }
    // lcs[i][j]: the longest common subsequence of a[i..] and b[j..].
    let w = b.len().saturating_add(1);
    let mut lcs = vec![0_u32; a.len().saturating_add(1).saturating_mul(w)];
    let at = |i: usize, j: usize| i.saturating_mul(w).saturating_add(j);
    let next = |n: usize| n.saturating_add(1);
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            let v = if a.get(i) == b.get(j) {
                lcs.get(at(next(i), next(j))).copied().unwrap_or(0).saturating_add(1)
            } else {
                let down = lcs.get(at(next(i), j)).copied().unwrap_or(0);
                let right = lcs.get(at(i, next(j))).copied().unwrap_or(0);
                down.max(right)
            };
            if let Some(cell) = lcs.get_mut(at(i, j)) {
                *cell = v;
            }
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < a.len() && j < b.len() {
        if a.get(i) == b.get(j) {
            out.push((DiffKind::Context, a.get(i).copied().unwrap_or_default()));
            i = next(i);
            j = next(j);
        } else if lcs.get(at(next(i), j)).copied().unwrap_or(0) >= lcs.get(at(i, next(j))).copied().unwrap_or(0) {
            out.push((DiffKind::Removed, a.get(i).copied().unwrap_or_default()));
            i = next(i);
        } else {
            out.push((DiffKind::Added, b.get(j).copied().unwrap_or_default()));
            j = next(j);
        }
    }
    out.extend(a.iter().skip(i).map(|l| (DiffKind::Removed, *l)));
    out.extend(b.iter().skip(j).map(|l| (DiffKind::Added, *l)));
    out
}

/// One side of a hunk header (`-a,b` or `+c,d`): its first line and its count (1 when the count is left out).
fn hunk_side(w: &str) -> Option<(usize, usize)> {
    let mut parts = w.split(',');
    let start = parts.next()?.parse::<usize>().ok()?;
    let count = parts.next().map_or(Some(1), |c| c.parse::<usize>().ok())?;
    Some((start, count))
}

/// The lines of a unified diff: `@@ -a,b +c,d @@` numbers what follows. Inside a hunk (until its `b` old and `d`
/// new lines are read) the first character decides, so a removed `--x` or an added `++x` is a change; outside one,
/// `---`/`+++` file headers and `diff`/`index` lines are skipped (GNU diff's rule: a header only starts a file
/// section once the hunk's counts run out).
#[must_use]
pub fn parse_unified_diff(diff: &str) -> Vec<DiffLine> {
    let (mut o, mut n) = (1_usize, 1_usize);
    // Old and new lines the current hunk still holds; none when outside a hunk.
    let (mut old_left, mut new_left) = (0_usize, 0_usize);
    let mut out = Vec::new();
    for line in diff.lines() {
        let in_hunk = old_left > 0 || new_left > 0;
        if !in_hunk {
            if line.starts_with("+++")
                || line.starts_with("---")
                || line.starts_with("diff ")
                || line.starts_with("index ")
            {
                continue;
            }
            if let Some(hunk) = line.strip_prefix("@@") {
                let mut sides = hunk.split_whitespace().take_while(|w| *w != "@@");
                let old = sides.next().and_then(|w| w.strip_prefix('-')).and_then(hunk_side);
                let new = sides.next().and_then(|w| w.strip_prefix('+')).and_then(hunk_side);
                if let Some((start, count)) = old {
                    (o, old_left) = (start, count);
                }
                if let Some((start, count)) = new {
                    (n, new_left) = (start, count);
                }
                continue;
            }
        }
        if line.starts_with('\\') {
            continue;
        }
        let (kind, text) = match line.chars().next() {
            Some('+') => (DiffKind::Added, line.get(1..).unwrap_or_default()),
            Some('-') => (DiffKind::Removed, line.get(1..).unwrap_or_default()),
            Some(' ') => (DiffKind::Context, line.get(1..).unwrap_or_default()),
            _ => (DiffKind::Context, line),
        };
        out.push(match kind {
            DiffKind::Added => DiffLine::new(kind, text, None, Some(n)),
            DiffKind::Removed => DiffLine::new(kind, text, Some(o), None),
            DiffKind::Context => DiffLine::new(kind, text, Some(o), Some(n)),
        });
        if kind != DiffKind::Added {
            o = o.saturating_add(1);
            old_left = old_left.saturating_sub(1);
        }
        if kind != DiffKind::Removed {
            n = n.saturating_add(1);
            new_left = new_left.saturating_sub(1);
        }
    }
    out
}

/// What a file edit shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToolFileEditProps {
    /// The file's path.
    pub path: String,
    /// The text before; diffed line by line with `new_text`.
    pub old_text: Option<String>,
    /// The text after.
    pub new_text: Option<String>,
    /// A unified diff instead.
    pub diff: Option<String>,
    /// Lines computed elsewhere; they win over both.
    pub lines: Option<Vec<DiffLine>>,
    /// The line where the snippet starts. 1 by default.
    pub start_line: usize,
    /// Overrides the added count.
    pub additions: Option<usize>,
    /// Overrides the removed count.
    pub deletions: Option<usize>,
    /// Shows Open diff under the preview.
    pub on_open_diff: Option<Callback<()>>,
    /// The lifecycle it shares with a tool call: state, approval, decision, error, timing, variant, handlers.
    pub call: ToolCallProps,
}

impl Default for ToolFileEditProps {
    fn default() -> Self {
        Self {
            path: String::new(),
            old_text: None,
            new_text: None,
            diff: None,
            lines: None,
            start_line: 1,
            additions: None,
            deletions: None,
            on_open_diff: None,
            call: ToolCallProps::new("edit_file", ToolDisplayState::OutputAvailable),
        }
    }
}

impl ToolFileEditProps {
    setters!(
        path: String,
        old_text: Option<String>,
        new_text: Option<String>,
        diff: Option<String>,
        lines: Option<Vec<DiffLine>>,
        start_line: usize,
        additions: Option<usize>,
        deletions: Option<usize>,
    );
    tool_setters!();

    /// An edit of `path` in `state`.
    #[must_use]
    pub fn new(path: impl Into<String>, state: ToolDisplayState) -> Self {
        Self {
            path: path.into(),
            call: ToolCallProps::new("edit_file", state),
            ..Self::default()
        }
    }

    /// Set [`on_open_diff`](Self::on_open_diff).
    #[must_use]
    pub fn on_open_diff(mut self, f: impl Fn() + 'static) -> Self {
        self.on_open_diff = Some(Callback::new(move |()| f()));
        self
    }

    /// An edit from its tool call props: `path`, `old_string`/`new_string` (or `old_str`, `old_text`, …), `diff`
    /// or `patch`, and `start_line` from the input.
    #[must_use]
    pub fn from_call(call: &ToolCallProps) -> Self {
        let input = call.input_so_far();
        let i = input.as_ref();
        Self {
            path: text_field(i, &["path", "file_path", "filePath", "filename", "file"]).unwrap_or_default(),
            old_text: text_field(i, &["old_string", "old_str", "old_text", "oldText", "search"]),
            new_text: text_field(
                i,
                &["new_string", "new_str", "new_text", "newText", "replace", "content"],
            ),
            diff: text_field(i, &["diff", "patch"]),
            start_line: int_field(i, &["start_line", "startLine", "line"])
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(1),
            call: call.clone(),
            ..Self::default()
        }
    }

    /// The lines shown: [`Self::lines`], else the unified diff read, else the old and new text diffed.
    #[must_use]
    pub fn shown_lines(&self) -> Vec<DiffLine> {
        if let Some(l) = &self.lines {
            return l.clone();
        }
        if let Some(d) = &self.diff {
            return parse_unified_diff(d);
        }
        match (&self.old_text, &self.new_text) {
            (None, None) => Vec::new(),
            (old, new) => diff_lines(
                old.as_deref().unwrap_or_default(),
                new.as_deref().unwrap_or_default(),
                self.start_line,
            ),
        }
    }

    /// Lines added and removed: the overrides, else counted.
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        let lines = if self.additions.is_some() && self.deletions.is_some() {
            Vec::new()
        } else {
            self.shown_lines()
        };
        let count = |k| lines.iter().filter(|l| l.kind == k).count();
        (
            self.additions.unwrap_or_else(|| count(DiffKind::Added)),
            self.deletions.unwrap_or_else(|| count(DiffKind::Removed)),
        )
    }
}

impl ToolKind for ToolFileEditProps {
    fn call(&self) -> ToolCallProps {
        let mut p = self.call.clone();
        if p.name.is_empty() {
            p.name = "edit_file".to_owned();
        }
        p.title = Some(
            match p.state {
                ToolDisplayState::OutputAvailable => "Edited",
                ToolDisplayState::InputAvailable => "Editing",
                ToolDisplayState::ApprovalResponded if p.decision.as_ref().is_none_or(|d| d.approved) => "Editing",
                _ => "Edit",
            }
            .to_owned(),
        );
        p.detail = Some(self.path.clone());
        p.icon = Some(Icon::Pencil);
        p
    }

    fn meta(c: ChatcnHandle, data: Computed<Self>) -> Option<Element> {
        let counts = Computed::new(move || data.with(ToolFileEditProps::counts));
        Some(
            text_spans(move || {
                let t = c.get();
                let (add, del) = counts.get();
                if add == 0 && del == 0 {
                    return vec![span("")];
                }
                vec![
                    span(format!("+{add}")).text_color(t.status.green.fg).font_weight(500),
                    span(" "),
                    span(format!("-{del}")).text_color(t.status.red.fg).font_weight(500),
                ]
            })
            .named("tool-file-edit-counts")
            .aria_label(move || {
                let (add, del) = counts.get();
                Some(format!("{add} added, {del} removed"))
            })
            .into_element(),
        )
    }

    fn view(c: ChatcnHandle, data: Computed<Self>, latest: Latest<Self>) -> Element {
        let lines = Computed::new(move || data.with(ToolFileEditProps::shown_lines));
        let all = Signal::new(false);
        let shown = move || {
            let n = lines.with(Vec::len);
            if all.get() { n } else { n.min(DIFF_ROWS) }
        };
        let open_diff = move || {
            if let Some(f) = latest.now(|p| p.on_open_diff.clone()) {
                let _ = f.call(());
            }
        };
        div()
            .named("tool-file-edit")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(6.0)
            .child(
                div()
                    .named("tool-file-edit-diff")
                    .role(Role::List)
                    .aria_label("Changes".to_owned())
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .padding_y(4.0)
                    .radius(move || Radii::concentric(c.get().radius.lg, 4.0))
                    .background(move || c.get().inset)
                    .overflow(Overflow::Hidden)
                    .font_family(move || c.mono())
                    .text_size(12.0)
                    .line_height(LineHeight::Px(20.0))
                    .child(each(
                        move || (0..shown()).collect::<Vec<usize>>(),
                        |i| *i,
                        move |row| {
                            let at = row.key();
                            let line = Computed::new(move || lines.with(|l| l.get(at).cloned().unwrap_or_default()));
                            diff_row(c, line)
                        },
                    )),
            )
            .child(show(
                move || !all.get() && lines.with(Vec::len) > DIFF_ROWS,
                move || {
                    div().child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("tool-file-edit-all")
                            .child(text_bound(move || {
                                format!("Show {} more lines", lines.with(Vec::len).saturating_sub(DIFF_ROWS))
                            }))
                            .on_click(move |_| all.set(true)),
                    )
                },
            ))
            .child(show(
                move || data.with(|p| p.on_open_diff.is_some()),
                move || {
                    div().child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("tool-file-edit-open-diff")
                            .icon_start(icon(Icon::ExternalLink))
                            .child("Open diff")
                            .on_click(move |_| open_diff()),
                    )
                },
            ))
            .into_element()
    }
}

/// One diff row: number, sign, text; added on a fill in full ink, removed struck through in gray.
fn diff_row(c: ChatcnHandle, line: Computed<DiffLine>) -> gui::Div {
    let kind = move || line.with(|l| l.kind);
    div()
        .named("tool-file-edit-line")
        .role(Role::ListItem)
        .aria_label(move || {
            line.with(|l| {
                Some(match l.kind {
                    DiffKind::Added => format!("Added: {}", l.text),
                    DiffKind::Removed => format!("Removed: {}", l.text),
                    DiffKind::Context => l.text.clone(),
                })
            })
        })
        .display(Display::Flex)
        .padding_right(12.0)
        .background(move || match kind() {
            DiffKind::Added => Some(c.get().status.green.bg),
            DiffKind::Removed => Some(c.get().status.red.bg),
            DiffKind::Context => None,
        })
        .child(
            text_bound(move || line.with(|l| l.number().map(|n| n.to_string()).unwrap_or_default()))
                .width(40.0)
                .padding_right(12.0)
                .flex_shrink(0.0)
                .text_align(TextAlign::Right)
                .tabular_nums(true)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            text_bound(move || {
                match kind() {
                    DiffKind::Added => "+",
                    DiffKind::Removed => "-",
                    DiffKind::Context => " ",
                }
                .to_owned()
            })
            .width(14.0)
            .flex_shrink(0.0)
            .text_color(move || match kind() {
                DiffKind::Added => c.get().status.green.fg,
                DiffKind::Removed => c.get().status.red.fg,
                DiffKind::Context => c.get().fg_subtle,
            }),
        )
        .child(
            text_bound(move || line.with(|l| l.text.clone()))
                .named("tool-file-edit-text")
                .nowrap(true)
                .min_width(0.0)
                .font_weight(move || if kind() == DiffKind::Added { 500 } else { 400 })
                .line_through(move || kind() == DiffKind::Removed)
                .text_color(move || match kind() {
                    DiffKind::Added => c.get().fg,
                    DiffKind::Removed => c.get().fg_subtle,
                    DiffKind::Context => c.get().fg_muted,
                }),
        )
}

tool_builder!(
    ToolFileEdit,
    ToolFileEditProps,
    tool_file_edit,
    tool_file_edit_part,
    "file edit call"
);

/// The file edit renderer under every name in [`TOOL_FILE_EDIT_NAMES`].
#[must_use]
pub fn tool_file_edit_renderers() -> ToolRenderers {
    ToolRenderers::new().with_names(TOOL_FILE_EDIT_NAMES, |s| tool_file_edit_part(move || s.get()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashes_inside_a_hunk_are_changes_and_a_header_after_it_starts_the_next_file() {
        let d = "--- a/a\n+++ b/a\n@@ -1,2 +1,2 @@\n---old\n+++new\n same\n--- a/b\n+++ b/b\n@@ -9 +9 @@\n-x\n+y\n";
        let l = parse_unified_diff(d);
        let shown: Vec<(DiffKind, &str)> = l.iter().map(|l| (l.kind, l.text.as_str())).collect();
        assert_eq!(
            shown,
            [
                (DiffKind::Removed, "--old"),
                (DiffKind::Added, "++new"),
                (DiffKind::Context, "same"),
                (DiffKind::Removed, "x"),
                (DiffKind::Added, "y"),
            ]
        );
        assert_eq!(l.get(3).and_then(DiffLine::number), Some(9));
    }

    #[test]
    fn an_edit_diffs_line_by_line_and_numbers_both_sides() {
        let l = diff_lines("a\nb\nc\nd", "a\nB\nc\nd\ne", 4);
        let kinds: Vec<DiffKind> = l.iter().map(|l| l.kind).collect();
        assert_eq!(
            kinds,
            [
                DiffKind::Context,
                DiffKind::Removed,
                DiffKind::Added,
                DiffKind::Context,
                DiffKind::Context,
                DiffKind::Added
            ]
        );
        assert_eq!(l.get(1).and_then(DiffLine::number), Some(5));
        assert_eq!(l.get(2).and_then(DiffLine::number), Some(5));
        assert_eq!(l.get(5).and_then(DiffLine::number), Some(8));
    }

    #[test]
    fn a_unified_diff_reads_its_hunks() {
        let l = parse_unified_diff("--- a/x\n+++ b/x\n@@ -4,2 +4,3 @@\n keep\n-old\n+new\n+more\n");
        assert_eq!(l.len(), 4);
        assert_eq!(
            l.get(1).map(|l| (l.kind, l.old_line)),
            Some((DiffKind::Removed, Some(5)))
        );
        assert_eq!(l.get(3).map(|l| (l.kind, l.new_line)), Some((DiffKind::Added, Some(6))));
    }

    #[test]
    fn a_huge_edit_is_not_matched_cell_by_cell() {
        let old: String = (0..2_000).map(|i| format!("a{i}\n")).collect();
        let new: String = (0..2_000).map(|i| format!("b{i}\n")).collect();
        let l = diff_lines(&old, &new, 1);
        assert_eq!(l.len(), 4_000);
        assert!(l.first().is_some_and(|l| l.kind == DiffKind::Removed));
    }
}
