//! The diff model the diff viewer, changed files and review elements read: files of hunks of numbered lines,
//! from two texts ([`diff_text`]) or a unified diff ([`parse_patch`], streaming or whole), word segments for a
//! changed pair ([`diff_words`]), split rows ([`split_rows`]), the folded gaps between hunks ([`diff_gaps`]),
//! the file after review ([`apply_hunks`]) and back to text ([`format_patch`]).
//!
//! Lines are the agents' [`DiffLine`]s, so a tool call's mini diff and this viewer read one shape. The line
//! diff is the agents' [`diff_lines`] (head and tail trimmed, then a longest common subsequence, with a size
//! guard that falls back to removed-then-added).

use std::collections::BTreeMap;

use crate::agents::{DiffKind, DiffLine, diff_lines};
use crate::code::parts::{ChangedFile, FileStatus};

/// A reviewer's answer for one hunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HunkDecision {
    /// Take the new lines.
    Accepted,
    /// Keep the old lines.
    Rejected,
}

impl HunkDecision {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
        }
    }
}

/// Decisions by hunk id; a hunk not here is pending.
pub type HunkDecisions = BTreeMap<String, HunkDecision>;

/// One hunk: where it sits in both files and its lines.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct DiffHunk {
    /// What decisions key on: the file's path, the hunk's place and a hash of its lines ([`DiffFile::rekey`]).
    /// Two files never share one, and a hunk whose content changes is a new hunk. Settled once the hunk is
    /// complete (only a complete hunk takes a decision).
    pub id: String,
    /// First old line (1-based; 0 for an empty side).
    pub old_start: usize,
    /// Old lines it spans.
    pub old_count: usize,
    /// First new line.
    pub new_start: usize,
    /// New lines it spans.
    pub new_count: usize,
    /// The text after the second `@@`, a function name for git.
    pub section: String,
    /// Its lines, context included.
    pub lines: Vec<DiffLine>,
    /// Every line its header promised has arrived.
    pub complete: bool,
    /// It holds the old file's last line, and no newline follows it (`\ No newline at end of file`).
    pub old_no_newline: bool,
    /// It holds the new file's last line, and no newline follows it.
    pub new_no_newline: bool,
}

impl DiffHunk {
    /// Lines added and removed.
    #[must_use]
    pub fn stats(&self) -> (usize, usize) {
        let n = |k| self.lines.iter().filter(|l| l.kind == k).count();
        (n(DiffKind::Added), n(DiffKind::Removed))
    }

    /// The last new line it reaches.
    #[must_use]
    pub fn new_end(&self) -> usize {
        self.new_start.saturating_add(self.new_count).saturating_sub(1)
    }

    /// "Lines 14 to 46" (of the new file; of the old one when nothing is left).
    #[must_use]
    pub fn label(&self) -> String {
        let (start, count) = if self.new_count == 0 {
            (self.old_start, self.old_count)
        } else {
            (self.new_start, self.new_count)
        };
        if count <= 1 {
            format!("Line {start}")
        } else {
            format!("Lines {start} to {}", start.saturating_add(count).saturating_sub(1))
        }
    }
}

/// A file's diff.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct DiffFile {
    /// The path now (the old one for a deleted file).
    pub path: String,
    /// The path before, for a rename.
    pub old_path: Option<String>,
    /// What happened to it.
    pub status: FileStatus,
    /// A binary file: no lines to show.
    pub binary: bool,
    /// The hunks, in order.
    pub hunks: Vec<DiffHunk>,
    /// The new text in full, when known: unchanged lines between hunks can then unfold.
    pub new_text: Option<String>,
    /// The old text in full, when known.
    pub old_text: Option<String>,
}

impl DiffFile {
    setters!(
        path: String,
        old_path: Option<String>,
        status: FileStatus,
        binary: bool,
        hunks: Vec<DiffHunk>,
        new_text: Option<String>,
        old_text: Option<String>,
    );

    /// Lines added and removed in all its hunks.
    #[must_use]
    pub fn stats(&self) -> (usize, usize) {
        self.hunks.iter().fold((0, 0), |(a, d), h| {
            let (ha, hd) = h.stats();
            (a.saturating_add(ha), d.saturating_add(hd))
        })
    }

    /// As a changed-files row.
    #[must_use]
    pub fn changed(&self) -> ChangedFile {
        let (add, del) = self.stats();
        ChangedFile::new(self.path.clone(), self.status, add, del).old_path(self.old_path.clone())
    }

    /// Whether every hunk has a decision in `d`.
    #[must_use]
    pub fn reviewed(&self, d: &HunkDecisions) -> bool {
        !self.hunks.is_empty() && self.hunks.iter().all(|h| d.contains_key(&h.id))
    }

    /// Give each hunk its id from the file's path, the hunk's place and its content. [`diff_text`] and
    /// [`parse_patch`] do this; call it again after changing the path.
    pub fn rekey(&mut self) {
        for h in &mut self.hunks {
            h.id = hunk_id(&self.path, h);
        }
    }
}

/// Lines added and removed over `files`.
#[must_use]
pub fn diff_stats(files: &[DiffFile]) -> (usize, usize) {
    files.iter().fold((0, 0), |(a, d), f| {
        let (fa, fd) = f.stats();
        (a.saturating_add(fa), d.saturating_add(fd))
    })
}

/// `path@old:new#hash`, the hash (FNV-1a, 64 bits) over the hunk's lines, their kinds and its end-of-file marks.
fn hunk_id(path: &str, h: &DiffHunk) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for b in bytes {
            hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for l in &h.lines {
        eat(match l.kind {
            DiffKind::Added => b"+",
            DiffKind::Removed => b"-",
            DiffKind::Context => b" ",
        });
        eat(l.text.as_bytes());
        eat(b"\n");
    }
    eat(&[u8::from(h.old_no_newline), u8::from(h.new_no_newline)]);
    format!("{path}@{}:{}#{hash:016x}", h.old_start, h.new_start)
}

/// Whether `text` ends its last line with a newline (an empty text has no line to end).
fn ends_line(text: &str) -> bool {
    text.is_empty() || text.ends_with('\n')
}

/// Two texts as a file: their line diff in hunks with `context` unchanged lines around each change; both texts
/// are kept so the gaps unfold. A last line that only gains or loses its newline is a change, as in git.
#[must_use]
pub fn diff_text(old: &str, new: &str, path: impl Into<String>, context: usize) -> DiffFile {
    let (old_ends, new_ends) = (ends_line(old), ends_line(new));
    let (old_last, new_last) = (old.lines().count(), new.lines().count());
    // A last line with no newline after it equals only a last line with none: paired with any other line, the
    // two differ (one ends, one does not), so the pair is a removed and an added line.
    let lines: Vec<DiffLine> = diff_lines(old, new, 1)
        .into_iter()
        .flat_map(|l| {
            let open_old = !old_ends && l.old_line == Some(old_last);
            let open_new = !new_ends && l.new_line == Some(new_last);
            if l.kind == DiffKind::Context && open_old != open_new {
                vec![
                    DiffLine::new(DiffKind::Removed, l.text.clone(), l.old_line, None),
                    DiffLine::new(DiffKind::Added, l.text, None, l.new_line),
                ]
            } else {
                vec![l]
            }
        })
        .collect();
    let status = match (old.is_empty(), new.is_empty()) {
        (true, false) => FileStatus::Added,
        (false, true) => FileStatus::Deleted,
        _ => FileStatus::Modified,
    };
    let mut hunks = hunks_of(&lines, context);
    for h in &mut hunks {
        h.old_no_newline = !old_ends
            && h.lines
                .iter()
                .any(|l| l.kind != DiffKind::Added && l.old_line == Some(old_last));
        h.new_no_newline = !new_ends
            && h.lines
                .iter()
                .any(|l| l.kind != DiffKind::Removed && l.new_line == Some(new_last));
    }
    let mut file = DiffFile {
        path: path.into(),
        status,
        hunks,
        new_text: Some(new.to_owned()),
        old_text: Some(old.to_owned()),
        ..DiffFile::default()
    };
    file.rekey();
    file
}

/// Group a whole-file line diff into hunks with `context` lines around each change.
fn hunks_of(lines: &[DiffLine], context: usize) -> Vec<DiffHunk> {
    let changed: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.kind != DiffKind::Context)
        .map(|(i, _)| i)
        .collect();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for i in changed {
        let lo = i.saturating_sub(context);
        let hi = i.saturating_add(context).min(lines.len().saturating_sub(1));
        match ranges.last_mut() {
            // Joined when the context of the two would touch.
            Some(last) if lo <= last.1.saturating_add(1) => last.1 = last.1.max(hi),
            _ => ranges.push((lo, hi)),
        }
    }
    ranges
        .into_iter()
        .filter_map(|(lo, hi)| {
            let body: Vec<DiffLine> = lines.get(lo..=hi)?.to_vec();
            let old_start = body.iter().find_map(|l| l.old_line).unwrap_or_else(|| {
                // Nothing of the old file: the hunk starts after the old line before it.
                lines
                    .get(..lo)
                    .and_then(|b| b.iter().rev().find_map(|l| l.old_line))
                    .unwrap_or(0)
            });
            let new_start = body.iter().find_map(|l| l.new_line).unwrap_or_else(|| {
                lines
                    .get(..lo)
                    .and_then(|b| b.iter().rev().find_map(|l| l.new_line))
                    .unwrap_or(0)
            });
            let old_count = body.iter().filter(|l| l.kind != DiffKind::Added).count();
            let new_count = body.iter().filter(|l| l.kind != DiffKind::Removed).count();
            Some(DiffHunk {
                id: String::new(),
                old_start,
                old_count,
                new_start,
                new_count,
                section: String::new(),
                lines: body,
                complete: true,
                old_no_newline: false,
                new_no_newline: false,
            })
        })
        .collect()
}

/// One side of a hunk header (`-a,b` or `+c,d`): its first line and its count (1 when the count is left out).
fn hunk_side(w: &str) -> Option<(usize, usize)> {
    let mut parts = w.split(',');
    let start = parts.next()?.parse::<usize>().ok()?;
    let count = parts.next().map_or(Some(1), |c| c.parse::<usize>().ok())?;
    Some((start, count))
}

/// A path from a `---`/`+++` line: `a/` and `b/` dropped, `/dev/null` as none, a tab and timestamp cut.
fn header_path(rest: &str) -> Option<String> {
    let p = rest.split('\t').next().unwrap_or_default().trim();
    if p == "/dev/null" || p.is_empty() {
        return None;
    }
    Some(
        p.strip_prefix("a/")
            .or_else(|| p.strip_prefix("b/"))
            .unwrap_or(p)
            .to_owned(),
    )
}

/// A unified diff as files: git headers (`diff --git`, renames, new and deleted modes, binary) and plain
/// `---`/`+++` pairs. While `streaming`, the last hunk may stop short: it is kept as far as it arrived and marked
/// incomplete; a finished patch marks every hunk complete. Inside a hunk the first character decides (a
/// removed `--x` is a change); outside one, header lines start the next file.
#[must_use]
pub fn parse_patch(text: &str, streaming: bool) -> Vec<DiffFile> {
    let mut files: Vec<DiffFile> = Vec::new();
    // Old and new lines the current hunk still holds; none when outside a hunk.
    let (mut old_left, mut new_left) = (0_usize, 0_usize);
    let (mut o, mut n) = (1_usize, 1_usize);
    // A `---` read, waiting for its `+++`.
    let mut minus: Option<Option<String>> = None;
    // A `diff --git` line opened a file its `---`/`+++` pair belongs to.
    let mut git_open = false;
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len().saturating_sub(1);
    for (at, raw) in lines.iter().enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        // The text after the last newline is a line still being written: kept only when streaming.
        if at == last && line.is_empty() {
            break;
        }
        // `\ No newline at end of file`: the line before it ends its side (both, for an unchanged line). It
        // follows a hunk's last line too, once the hunk has all it promised.
        if line.starts_with('\\') {
            if let Some(h) = files.last_mut().and_then(|f| f.hunks.last_mut())
                && let Some(l) = h.lines.last()
            {
                let kind = l.kind;
                h.old_no_newline |= kind != DiffKind::Added;
                h.new_no_newline |= kind != DiffKind::Removed;
            }
            continue;
        }
        let in_hunk = old_left > 0 || new_left > 0;
        if !in_hunk {
            if let Some(rest) = line.strip_prefix("diff --git ") {
                let b = rest.rsplit(" b/").next().unwrap_or(rest);
                files.push(DiffFile {
                    path: b.to_owned(),
                    ..DiffFile::default()
                });
                minus = None;
                git_open = true;
                continue;
            }
            if let Some(rest) = line.strip_prefix("--- ") {
                minus = Some(header_path(rest));
                continue;
            }
            if let Some(rest) = line.strip_prefix("+++ ") {
                let new = header_path(rest);
                let old = minus.take().flatten();
                // A `---`/`+++` pair opens a file unless a `diff --git` line just did.
                if !git_open {
                    files.push(DiffFile::default());
                }
                git_open = false;
                if let Some(f) = files.last_mut() {
                    match (&old, &new) {
                        (None, Some(p)) => {
                            f.path = p.clone();
                            f.status = FileStatus::Added;
                        }
                        (Some(p), None) => {
                            f.path = p.clone();
                            f.status = FileStatus::Deleted;
                        }
                        (Some(a), Some(b)) => {
                            f.path = b.clone();
                            if a != b {
                                f.old_path = Some(a.clone());
                                f.status = FileStatus::Renamed;
                            }
                        }
                        (None, None) => {}
                    }
                }
                continue;
            }
            if let Some(f) = files.last_mut() {
                if line.starts_with("new file mode") {
                    f.status = FileStatus::Added;
                    continue;
                }
                if line.starts_with("deleted file mode") {
                    f.status = FileStatus::Deleted;
                    continue;
                }
                if let Some(p) = line.strip_prefix("rename from ") {
                    f.old_path = Some(p.to_owned());
                    f.status = FileStatus::Renamed;
                    continue;
                }
                if let Some(p) = line.strip_prefix("rename to ") {
                    f.path = p.to_owned();
                    f.status = FileStatus::Renamed;
                    continue;
                }
                if line.starts_with("Binary files") || line.starts_with("GIT binary patch") {
                    f.binary = true;
                    continue;
                }
            }
            if line.starts_with("index ")
                || line.starts_with("similarity index")
                || line.starts_with("old mode")
                || line.starts_with("new mode")
            {
                continue;
            }
            if let Some(hunk) = line.strip_prefix("@@") {
                let mut parts = hunk.splitn(2, "@@");
                let mut sides = parts.next().unwrap_or_default().split_whitespace();
                let section = parts.next().unwrap_or_default().trim().to_owned();
                let (os, oc) = sides
                    .next()
                    .and_then(|w| w.strip_prefix('-'))
                    .and_then(hunk_side)
                    .unwrap_or((0, 0));
                let (ns, nc) = sides
                    .next()
                    .and_then(|w| w.strip_prefix('+'))
                    .and_then(hunk_side)
                    .unwrap_or((0, 0));
                (o, n, old_left, new_left) = (os, ns, oc, nc);
                if files.is_empty() {
                    files.push(DiffFile::default());
                }
                if let Some(f) = files.last_mut() {
                    f.hunks.push(DiffHunk {
                        id: String::new(),
                        old_start: os,
                        old_count: oc,
                        new_start: ns,
                        new_count: nc,
                        section,
                        lines: Vec::new(),
                        complete: oc == 0 && nc == 0,
                        old_no_newline: false,
                        new_no_newline: false,
                    });
                }
                continue;
            }
            continue;
        }
        let (kind, body) = match line.chars().next() {
            Some('+') => (DiffKind::Added, line.get(1..).unwrap_or_default()),
            Some('-') => (DiffKind::Removed, line.get(1..).unwrap_or_default()),
            Some(' ') => (DiffKind::Context, line.get(1..).unwrap_or_default()),
            // A blank context line some tools write without its space.
            _ => (DiffKind::Context, line),
        };
        let entry = match kind {
            DiffKind::Added => DiffLine::new(kind, body, None, Some(n)),
            DiffKind::Removed => DiffLine::new(kind, body, Some(o), None),
            DiffKind::Context => DiffLine::new(kind, body, Some(o), Some(n)),
        };
        if kind != DiffKind::Added {
            o = o.saturating_add(1);
            old_left = old_left.saturating_sub(1);
        }
        if kind != DiffKind::Removed {
            n = n.saturating_add(1);
            new_left = new_left.saturating_sub(1);
        }
        if let Some(h) = files.last_mut().and_then(|f| f.hunks.last_mut()) {
            h.lines.push(entry);
            h.complete = old_left == 0 && new_left == 0;
        }
    }
    if !streaming {
        for h in files.iter_mut().flat_map(|f| f.hunks.iter_mut()) {
            h.complete = true;
        }
    }
    for f in &mut files {
        f.rekey();
    }
    files
}

/// A line without its ending (`\n` or `\r\n`).
fn bare_line(piece: &str) -> &str {
    let piece = piece.strip_suffix('\n').unwrap_or(piece);
    piece.strip_suffix('\r').unwrap_or(piece)
}

/// The file after review: accepted hunks take their new lines; rejected and pending ones keep the old. With
/// the old text in full (`old_text`, else the file's own) the lines outside hunks come from it; without it,
/// only the hunks' own lines are joined.
///
/// Every line keeps its own ending: a line copied from the old text, or taken from the new text the hunk was
/// cut from, comes back byte for byte (`\r\n` stays `\r\n`). Only a line neither text holds gets the old
/// text's ending (that of its first line).
#[must_use]
pub fn apply_hunks(file: &DiffFile, decisions: &HunkDecisions, old_text: Option<&str>) -> String {
    let take = |h: &DiffHunk| decisions.get(&h.id) == Some(&HunkDecision::Accepted);
    let Some(old) = old_text.or(file.old_text.as_deref()) else {
        let side = |h: &DiffHunk| -> Vec<String> {
            let keep = if take(h) { DiffKind::Removed } else { DiffKind::Added };
            h.lines
                .iter()
                .filter(|l| l.kind != keep)
                .map(|l| l.text.clone())
                .collect()
        };
        return file.hunks.iter().flat_map(side).collect::<Vec<_>>().join("\n");
    };
    // Each line with its own ending, so unchanged lines are copied as they were.
    let old_lines: Vec<&str> = old.split_inclusive('\n').collect();
    let new_lines: Vec<&str> = file
        .new_text
        .as_deref()
        .map(|t| t.split_inclusive('\n').collect())
        .unwrap_or_default();
    let eol = if old_lines.first().is_some_and(|l| l.ends_with("\r\n")) {
        "\r\n"
    } else {
        "\n"
    };
    // The line of a side as it was written there, when that side holds the same text at that number.
    let verbatim = |lines: &[&str], at: Option<usize>, text: &str| -> String {
        at.and_then(|n| lines.get(n.checked_sub(1)?))
            .filter(|p| bare_line(p) == text)
            .map_or_else(|| format!("{text}{eol}"), |p| (*p).to_owned())
    };
    let side = |h: &DiffHunk| -> Vec<String> {
        let accepted = take(h);
        let keep = if accepted { DiffKind::Removed } else { DiffKind::Added };
        h.lines
            .iter()
            .filter(|l| l.kind != keep)
            .map(|l| {
                if accepted && l.kind != DiffKind::Removed {
                    verbatim(&new_lines, l.new_line, &l.text)
                } else {
                    verbatim(&old_lines, l.old_line, &l.text)
                }
            })
            .collect()
    };
    let mut out: Vec<String> = Vec::new();
    // The next old line (1-based) not yet copied.
    let mut next = 1_usize;
    // Whether the text ends with a newline: the old file's, unless a hunk reaches the end; then the side it
    // takes says.
    let mut newline_at_end = old.ends_with('\n');
    for h in &file.hunks {
        // An empty old side sits after `old_start`; otherwise the hunk begins at it.
        let begin = if h.old_count == 0 {
            h.old_start.saturating_add(1)
        } else {
            h.old_start
        };
        while next < begin {
            if let Some(l) = old_lines.get(next.saturating_sub(1)) {
                out.push((*l).to_owned());
            }
            next = next.saturating_add(1);
        }
        out.extend(side(h));
        next = begin.saturating_add(h.old_count);
        if next > old_lines.len() {
            newline_at_end = if take(h) { !h.new_no_newline } else { !h.old_no_newline };
        }
    }
    let rest: Vec<String> = old_lines
        .iter()
        .skip(next.saturating_sub(1))
        .map(|l| (*l).to_owned())
        .collect();
    if !rest.is_empty() {
        newline_at_end = old.ends_with('\n');
    }
    out.extend(rest);
    let mut s = out.concat();
    // Lines were written (a lone empty line too): the last one ends as its side does.
    if newline_at_end {
        if !out.is_empty() && !s.ends_with('\n') {
            s.push_str(eol);
        }
    } else if let Some(cut) = s.strip_suffix('\n') {
        let cut = cut.strip_suffix('\r').unwrap_or(cut);
        s.truncate(cut.len());
    }
    s
}

/// The file as unified diff text.
#[must_use]
pub fn format_patch(file: &DiffFile) -> String {
    let old = match file.status {
        FileStatus::Added => "/dev/null".to_owned(),
        _ => format!("a/{}", file.old_path.as_deref().unwrap_or(&file.path)),
    };
    let new = match file.status {
        FileStatus::Deleted => "/dev/null".to_owned(),
        _ => format!("b/{}", file.path),
    };
    let mut s = format!("--- {old}\n+++ {new}\n");
    for h in &file.hunks {
        s.push_str(&format!(
            "@@ -{},{} +{},{} @@",
            h.old_start, h.old_count, h.new_start, h.new_count
        ));
        if !h.section.is_empty() {
            s.push(' ');
            s.push_str(&h.section);
        }
        s.push('\n');
        // The last line of each side, for its `\ No newline at end of file`.
        let last_old = h.lines.iter().rposition(|l| l.kind != DiffKind::Added);
        let last_new = h.lines.iter().rposition(|l| l.kind != DiffKind::Removed);
        for (i, l) in h.lines.iter().enumerate() {
            s.push(match l.kind {
                DiffKind::Added => '+',
                DiffKind::Removed => '-',
                DiffKind::Context => ' ',
            });
            s.push_str(&l.text);
            s.push('\n');
            if (h.old_no_newline && last_old == Some(i)) || (h.new_no_newline && last_new == Some(i)) {
                s.push_str("\\ No newline at end of file\n");
            }
        }
    }
    s
}

/// A unified diff of two texts.
#[must_use]
pub fn create_patch(old: &str, new: &str, path: &str) -> String {
    format_patch(&diff_text(old, new, path, 3))
}

/// A run of a line's text, changed or not.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct WordSegment {
    /// The text.
    pub text: String,
    /// It differs from the other side.
    pub changed: bool,
}

/// The tokens a word diff compares: runs of word characters, runs of spaces, and single other characters.
fn tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0_usize;
    let class = |ch: char| {
        if ch.is_alphanumeric() || ch == '_' {
            0
        } else if ch.is_whitespace() {
            1
        } else {
            2
        }
    };
    let mut prev: Option<u8> = None;
    for (i, ch) in s.char_indices() {
        let k = class(ch);
        if let Some(p) = prev
            && (p != k || k == 2)
            && let Some(t) = s.get(start..i)
        {
            out.push(t);
            start = i;
        }
        prev = Some(k);
    }
    if let Some(t) = s.get(start..)
        && !t.is_empty()
    {
        out.push(t);
    }
    out
}

/// Tokens whose product past this are not compared word by word.
const WORD_CELLS: usize = 40_000;

/// The word segments of a removed line `old` and the added line `new` that replaced it: what differs is marked
/// on each side. Too long a pair, or one with nothing in common, comes back unmarked.
#[must_use]
pub fn diff_words(old: &str, new: &str) -> (Vec<WordSegment>, Vec<WordSegment>) {
    let whole = |s: &str| {
        vec![WordSegment {
            text: s.to_owned(),
            changed: false,
        }]
    };
    let (a, b) = (tokens(old), tokens(new));
    if a.len().saturating_mul(b.len()) > WORD_CELLS || a.is_empty() || b.is_empty() {
        return (whole(old), whole(new));
    }
    let w = b.len().saturating_add(1);
    let at = |i: usize, j: usize| i.saturating_mul(w).saturating_add(j);
    let mut lcs = vec![0_u32; a.len().saturating_add(1).saturating_mul(w)];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            let v = if a.get(i) == b.get(j) {
                lcs.get(at(i.saturating_add(1), j.saturating_add(1)))
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(1)
            } else {
                let down = lcs.get(at(i.saturating_add(1), j)).copied().unwrap_or(0);
                let right = lcs.get(at(i, j.saturating_add(1))).copied().unwrap_or(0);
                down.max(right)
            };
            if let Some(cell) = lcs.get_mut(at(i, j)) {
                *cell = v;
            }
        }
    }
    // Nothing but spaces in common: the lines were rewritten, not edited.
    let common = lcs.first().copied().unwrap_or(0);
    if common == 0 {
        return (whole(old), whole(new));
    }
    let push = |v: &mut Vec<WordSegment>, t: &str, changed: bool| match v.last_mut() {
        Some(last) if last.changed == changed => last.text.push_str(t),
        _ => v.push(WordSegment {
            text: t.to_owned(),
            changed,
        }),
    };
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a.get(i) == b.get(j) {
            push(&mut left, a.get(i).copied().unwrap_or_default(), false);
            push(&mut right, b.get(j).copied().unwrap_or_default(), false);
            i = i.saturating_add(1);
            j = j.saturating_add(1);
        } else if lcs.get(at(i.saturating_add(1), j)).copied().unwrap_or(0)
            >= lcs.get(at(i, j.saturating_add(1))).copied().unwrap_or(0)
        {
            push(&mut left, a.get(i).copied().unwrap_or_default(), true);
            i = i.saturating_add(1);
        } else {
            push(&mut right, b.get(j).copied().unwrap_or_default(), true);
            j = j.saturating_add(1);
        }
    }
    for t in a.iter().skip(i) {
        push(&mut left, t, true);
    }
    for t in b.iter().skip(j) {
        push(&mut right, t, true);
    }
    (left, right)
}

/// For each line of `lines`, the line it pairs with for word highlights: within a run of removed lines
/// followed by a run of added ones, the n-th removed pairs with the n-th added.
#[must_use]
pub fn pairs(lines: &[DiffLine]) -> Vec<Option<usize>> {
    let mut out = vec![None; lines.len()];
    let mut i = 0_usize;
    while i < lines.len() {
        let removed = lines.iter().skip(i).take_while(|l| l.kind == DiffKind::Removed).count();
        let a_start = i.saturating_add(removed);
        let added = lines
            .iter()
            .skip(a_start)
            .take_while(|l| l.kind == DiffKind::Added)
            .count();
        if removed > 0 && added > 0 {
            for k in 0..removed.min(added) {
                let (r, a) = (i.saturating_add(k), a_start.saturating_add(k));
                if let Some(slot) = out.get_mut(r) {
                    *slot = Some(a);
                }
                if let Some(slot) = out.get_mut(a) {
                    *slot = Some(r);
                }
            }
        }
        i = a_start.saturating_add(added).max(i.saturating_add(1));
    }
    out
}

/// One row of the split view: the old side and the new side (indices into the hunk's lines).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SplitRow {
    /// The removed or unchanged line on the left.
    pub left: Option<usize>,
    /// The added or unchanged line on the right.
    pub right: Option<usize>,
}

/// A hunk's lines as split rows: unchanged lines on both sides; a run of removed lines beside the run of added
/// lines after it, paired row by row.
#[must_use]
pub fn split_rows(lines: &[DiffLine]) -> Vec<SplitRow> {
    let mut out = Vec::new();
    let mut i = 0_usize;
    while i < lines.len() {
        if lines.get(i).is_some_and(|l| l.kind == DiffKind::Context) {
            out.push(SplitRow {
                left: Some(i),
                right: Some(i),
            });
            i = i.saturating_add(1);
            continue;
        }
        let removed = lines.iter().skip(i).take_while(|l| l.kind == DiffKind::Removed).count();
        let a_start = i.saturating_add(removed);
        let added = lines
            .iter()
            .skip(a_start)
            .take_while(|l| l.kind == DiffKind::Added)
            .count();
        for k in 0..removed.max(added) {
            out.push(SplitRow {
                left: (k < removed).then(|| i.saturating_add(k)),
                right: (k < added).then(|| a_start.saturating_add(k)),
            });
        }
        i = a_start.saturating_add(added).max(i.saturating_add(1));
    }
    out
}

/// A run of unchanged lines folded between hunks (or before the first, or after the last).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DiffGap {
    /// The hunk it sits before; the hunk count for the gap after the last.
    pub before: usize,
    /// Its first new line.
    pub new_start: usize,
    /// Its first old line.
    pub old_start: usize,
    /// How many lines.
    pub count: usize,
}

/// The folded runs of `file`: before each hunk, and after the last when the new text is known.
#[must_use]
pub fn diff_gaps(file: &DiffFile) -> Vec<DiffGap> {
    let mut out = Vec::new();
    let (mut new_next, mut old_next) = (1_usize, 1_usize);
    for (i, h) in file.hunks.iter().enumerate() {
        let new_begin = if h.new_count == 0 {
            h.new_start.saturating_add(1)
        } else {
            h.new_start
        };
        let count = new_begin.saturating_sub(new_next);
        if count > 0 {
            out.push(DiffGap {
                before: i,
                new_start: new_next,
                old_start: old_next,
                count,
            });
        }
        new_next = new_begin.saturating_add(h.new_count);
        let old_begin = if h.old_count == 0 {
            h.old_start.saturating_add(1)
        } else {
            h.old_start
        };
        old_next = old_begin.saturating_add(h.old_count);
    }
    if let Some(new) = &file.new_text {
        let total = new.lines().count();
        if !file.hunks.is_empty() && total >= new_next {
            out.push(DiffGap {
                before: file.hunks.len(),
                new_start: new_next,
                old_start: old_next,
                count: total.saturating_add(1).saturating_sub(new_next),
            });
        }
    }
    out
}

/// The lines of `gap`, as unchanged lines, when the file's new text is known.
#[must_use]
pub fn gap_lines(file: &DiffFile, gap: &DiffGap) -> Vec<DiffLine> {
    let Some(new) = &file.new_text else {
        return Vec::new();
    };
    new.lines()
        .skip(gap.new_start.saturating_sub(1))
        .take(gap.count)
        .enumerate()
        .map(|(k, t)| {
            DiffLine::new(
                DiffKind::Context,
                t,
                Some(gap.old_start.saturating_add(k)),
                Some(gap.new_start.saturating_add(k)),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATCH: &str = "diff --git a/src/a.ts b/src/a.ts\nindex 1..2 100644\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -1,3 +1,3 @@ fn top\n keep\n-old line\n+new line\n tail\n@@ -10,2 +10,3 @@\n ten\n+eleven\n twelve\ndiff --git a/old.ts b/new.ts\nsimilarity index 90%\nrename from old.ts\nrename to new.ts\ndiff --git a/gone.ts b/gone.ts\ndeleted file mode 100644\n--- a/gone.ts\n+++ /dev/null\n@@ -1 +0,0 @@\n-bye\ndiff --git a/logo.png b/logo.png\nBinary files a/logo.png and b/logo.png differ\n";

    #[test]
    fn a_git_patch_reads_its_files_renames_deletions_and_binaries() {
        let files = parse_patch(PATCH, false);
        let shown: Vec<(&str, FileStatus, bool, usize)> = files
            .iter()
            .map(|f| (f.path.as_str(), f.status, f.binary, f.hunks.len()))
            .collect();
        assert_eq!(
            shown,
            [
                ("src/a.ts", FileStatus::Modified, false, 2),
                ("new.ts", FileStatus::Renamed, false, 0),
                ("gone.ts", FileStatus::Deleted, false, 1),
                ("logo.png", FileStatus::Modified, true, 0),
            ]
        );
        assert_eq!(files.first().map(DiffFile::stats), Some((2, 1)));
        assert_eq!(files.get(1).and_then(|f| f.old_path.as_deref()), Some("old.ts"));
        assert_eq!(
            files.first().and_then(|f| f.hunks.first()).map(|h| h.section.as_str()),
            Some("fn top")
        );
    }

    #[test]
    fn a_stream_cut_mid_hunk_keeps_what_arrived_and_marks_it_incomplete() {
        let cut = "--- a/x\n+++ b/x\n@@ -1,3 +1,3 @@\n keep\n-old\n+ne";
        let files = parse_patch(cut, true);
        let h = files.first().and_then(|f| f.hunks.first()).cloned().unwrap_or_default();
        assert_eq!(h.lines.len(), 3, "the partial last line is kept");
        assert!(!h.complete);
        let whole = parse_patch(&format!("{cut}w\n tail\n"), true);
        let h = whole.first().and_then(|f| f.hunks.first()).cloned().unwrap_or_default();
        assert!(h.complete);
        let done = parse_patch(&format!("{cut}w\n tail\n"), false);
        assert_eq!(
            done.first().and_then(|f| f.hunks.first()).map(|d| d.id.clone()),
            Some(h.id),
            "a complete hunk's id is settled: the finished patch gives the same"
        );
    }

    #[test]
    fn two_texts_make_hunks_with_context_and_gaps_that_unfold() {
        let old: String = (1..=30).map(|i| format!("l{i}\n")).collect();
        let new = old.replace("l5\n", "L5\n").replace("l25\n", "L25\n");
        let f = diff_text(&old, &new, "f.txt", 3);
        assert_eq!(f.hunks.len(), 2);
        assert_eq!(f.stats(), (2, 2));
        let gaps = diff_gaps(&f);
        assert_eq!(gaps.len(), 3, "before, between and after");
        let mid = gaps.get(1).copied().unwrap_or(DiffGap {
            before: 0,
            new_start: 0,
            old_start: 0,
            count: 0,
        });
        assert_eq!((mid.new_start, mid.count), (9, 13));
        assert_eq!(gap_lines(&f, &mid).first().map(|l| l.text.as_str()), Some("l9"));
    }

    #[test]
    fn review_applies_accepted_hunks_and_keeps_the_rest() {
        let old = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\n";
        let new = "a\nB\nc\nd\ne\nf\ng\nh\nI\nj\n";
        let f = diff_text(old, new, "x", 1);
        assert_eq!(f.hunks.len(), 2);
        let mut d = HunkDecisions::new();
        if let Some(h) = f.hunks.first() {
            d.insert(h.id.clone(), HunkDecision::Accepted);
        }
        if let Some(h) = f.hunks.get(1) {
            d.insert(h.id.clone(), HunkDecision::Rejected);
        }
        assert_eq!(apply_hunks(&f, &d, None), "a\nB\nc\nd\ne\nf\ng\nh\ni\nj\n");
        let all: HunkDecisions = f.hunks.iter().map(|h| (h.id.clone(), HunkDecision::Accepted)).collect();
        assert_eq!(apply_hunks(&f, &all, None), new);
        assert!(f.reviewed(&all));
    }

    #[test]
    fn a_patch_formats_back_to_what_it_was_read_from() {
        let f = diff_text("a\nb\n", "a\nc\n", "x", 3);
        let again = parse_patch(&format_patch(&f), false);
        assert_eq!(again.first().map(|g| g.hunks.clone()), Some(f.hunks));
    }

    #[test]
    fn word_diff_marks_only_the_words_that_differ() {
        let (l, r) = diff_words("import { a, eq } from x", "import { a, eq, lt } from x");
        assert!(l.iter().all(|s| !s.changed));
        // Which of two equal-length alignments marks the separator is a tie; what is kept is the old line, and
        // only the four inserted characters are marked.
        let changed: String = r.iter().filter(|s| s.changed).map(|s| s.text.as_str()).collect();
        let kept: String = r.iter().filter(|s| !s.changed).map(|s| s.text.as_str()).collect();
        assert_eq!(kept, "import { a, eq } from x");
        assert_eq!(changed.chars().count(), 4);
        assert!(changed.contains("lt"));
        let (l, _) = diff_words("abc", "xyz");
        assert!(
            l.iter().all(|s| !s.changed),
            "a full rewrite is not marked word by word"
        );
    }

    #[test]
    fn split_rows_pair_removed_beside_added() {
        let lines = diff_lines("a\nb\nc\nd", "a\nB\nC\nX\nd", 1);
        let rows = split_rows(&lines);
        assert_eq!(rows.len(), 5);
        assert_eq!(rows.get(1).map(|r| (r.left, r.right)), Some((Some(1), Some(3))));
        assert_eq!(rows.get(3).map(|r| (r.left, r.right)), Some((None, Some(5))));
        assert_eq!(pairs(&lines).get(1).copied().flatten(), Some(3));
    }
}
