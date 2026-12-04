//! Pieces the Code elements share: a file's change status and its letter badge, a path with its directory
//! dimmed, `+12 -3` counts and the five-cell bar, a polite announcer, a copy button, a ghost action, a chevron,
//! the card surface and skeleton bars.

use gui::component::dynamic_view;
use gui::prelude::*;
use gui::{Div, Icon, Live, Role, Span, Text, Toggled, div, icon, span, text_spans};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::hooks::Copier;
use crate::motion;
use crate::theme::{ChatcnHandle, ChatcnTokens, StatusTone};

/// What happened to a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FileStatus {
    /// A new file.
    Added,
    /// An edited file.
    #[default]
    Modified,
    /// A removed file.
    Deleted,
    /// A moved file (its old path beside it).
    Renamed,
}

impl FileStatus {
    /// Its letter: A, M, D or R.
    #[must_use]
    pub const fn letter(self) -> &'static str {
        match self {
            Self::Added => "A",
            Self::Modified => "M",
            Self::Deleted => "D",
            Self::Renamed => "R",
        }
    }

    /// Its word, for a screen reader.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Added => "Added",
            Self::Modified => "Modified",
            Self::Deleted => "Deleted",
            Self::Renamed => "Renamed",
        }
    }

    /// Its tint: green, amber, red or blue.
    #[must_use]
    pub fn tone(self, t: &ChatcnTokens) -> StatusTone {
        match self {
            Self::Added => t.status.green,
            Self::Modified => t.status.amber,
            Self::Deleted => t.status.red,
            Self::Renamed => t.status.blue,
        }
    }
}

/// A file in a change: its path, the old one for a rename, its status and its line counts.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ChangedFile {
    /// The path now (the old one for a deleted file).
    pub path: String,
    /// The path before a rename.
    pub old_path: Option<String>,
    /// What happened to it.
    pub status: FileStatus,
    /// Lines added.
    pub additions: usize,
    /// Lines removed.
    pub deletions: usize,
}

impl ChangedFile {
    setters!(
        path: String,
        old_path: Option<String>,
        status: FileStatus,
        additions: usize,
        deletions: usize,
    );

    /// `path` with `status` and its counts.
    #[must_use]
    pub fn new(path: impl Into<String>, status: FileStatus, additions: usize, deletions: usize) -> Self {
        Self {
            path: path.into(),
            old_path: None,
            status,
            additions,
            deletions,
        }
    }
}

/// `path` as its directory (with the trailing slash) and its name.
#[must_use]
pub(crate) fn split_path(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(at) => path.split_at(at.saturating_add(1)),
        None => ("", path),
    }
}

/// The 16 px letter badge of a status, tinted, its word heard instead of the letter.
pub(crate) fn status_letter(c: ChatcnHandle, status: impl Fn() -> FileStatus + Clone + 'static) -> Div {
    let (s1, s2, s3, s4) = (status.clone(), status.clone(), status.clone(), status);
    div()
        .named("file-status")
        .role(Role::Image)
        .aria_label(move || Some(s1().word().to_owned()))
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .flex_shrink(0.0)
        .size(16.0)
        .radius(move || c.get().radius.xs)
        .border(1.0)
        .border_color(move || s2().tone(&c.get()).border)
        .background(move || s3().tone(&c.get()).bg)
        .font_family(move || c.mono())
        .text_size(11.0)
        .font_weight(500)
        .child(text_bound_letter(c, s4))
}

fn text_bound_letter(c: ChatcnHandle, status: impl Fn() -> FileStatus + Clone + 'static) -> Text {
    let s = status.clone();
    gui::text_bound(move || status().letter().to_owned())
        .aria_hidden(true)
        .text_color(move || s().tone(&c.get()).fg)
}

/// A path: its directory in the subtle ink, its name in full ink; the whole of it struck and subtle when
/// `gone()` (a deleted file keeps its place).
pub(crate) fn path_text(
    c: ChatcnHandle,
    path: impl Fn() -> String + 'static,
    gone: impl Fn() -> bool + 'static,
) -> Text {
    text_spans(move || {
        let t = c.get();
        let p = path();
        let (dir, name) = split_path(&p);
        let gone = gone();
        let name_ink = if gone { t.fg_subtle } else { t.fg };
        let mut out: Vec<Span> = Vec::new();
        if !dir.is_empty() {
            out.push(span(dir.to_owned()).text_color(t.fg_subtle).line_through(gone));
        }
        out.push(span(name.to_owned()).text_color(name_ink).line_through(gone));
        out
    })
    .font_family(move || c.mono())
    .nowrap(true)
    .truncate(true)
    .min_width(0.0)
}

/// `+12 -3` in green and red (a zero side in the subtle ink), heard as "12 added, 3 removed".
pub(crate) fn counts(c: ChatcnHandle, f: impl Fn() -> (usize, usize) + Clone + 'static) -> Text {
    let heard = f.clone();
    text_spans(move || {
        let t = c.get();
        let (add, del) = f();
        let tone = |n: usize, on: gui::Color| if n == 0 { t.fg_subtle } else { on };
        vec![
            span(format!("+{add}")).text_color(tone(add, t.status.green.fg)),
            span(" "),
            span(format!("\u{2212}{del}")).text_color(tone(del, t.status.red.fg)),
        ]
    })
    .named("counts")
    .aria_label(move || {
        let (add, del) = heard();
        Some(format!("{add} added, {del} removed"))
    })
    .font_family(move || c.mono())
    .text_size(12.0)
    .tabular_nums(true)
    .nowrap(true)
    .flex_shrink(0.0)
}

/// How many of five cells are green for `add` and `del`: their share, rounded; none of either for a zero side.
#[must_use]
pub(crate) fn green_cells(add: usize, del: usize) -> usize {
    let total = add.saturating_add(del);
    if total == 0 {
        return 0;
    }
    // (add * 5 + total / 2) / total, in integers.
    add.saturating_mul(5)
        .saturating_add(total / 2)
        .checked_div(total)
        .unwrap_or(0)
        .min(5)
}

/// The five-cell bar: green then red cells in proportion, all fill when nothing changed. Decorative.
pub(crate) fn cells(c: ChatcnHandle, f: impl Fn() -> (usize, usize) + Clone + 'static) -> Div {
    (0..5_usize).fold(
        div()
            .named("cells")
            .aria_hidden(true)
            .display(Display::Flex)
            .gap(2.0)
            .flex_shrink(0.0),
        move |row, i| {
            let f = f.clone();
            row.child(div().size(8.0).radius(2.0).background(move || {
                let t = c.get();
                let (add, del) = f();
                let green = green_cells(add, del);
                if add.saturating_add(del) == 0 {
                    t.fill
                } else if i < green {
                    t.status.green.fg
                } else {
                    t.status.red.fg
                }
            }))
        },
    )
}

/// A polite live region out of sight, saying what `words` gives (nothing while it is empty).
pub(crate) fn announcer(name: &'static str, words: impl Fn() -> String + 'static) -> Div {
    div()
        .named(name)
        .role(Role::Status)
        .aria_live(Live::Polite)
        .aria_label(move || Some(words()).filter(|w| !w.is_empty()))
        .position(Position::Absolute)
        .size(1.0)
        .overflow(Overflow::Hidden)
        .opacity(0.0)
        .pass_through()
}

/// Whether `ev` is the letter `l` (either case) with no modifier held but Shift.
#[must_use]
pub(crate) fn is_letter(ev: &gui::KeyEvent, l: &str) -> bool {
    let m = ev.modifiers;
    !m.control && !m.alt && !m.command && matches!(&ev.key, gui::Key::Character(ch) if ch.eq_ignore_ascii_case(l))
}

/// An `aria-pressed` value.
#[must_use]
pub(crate) fn pressed(on: bool) -> Option<Toggled> {
    Some(if on { Toggled::True } else { Toggled::False })
}

/// A copy button named `name`, heard as `label` then Copied; its glyph swaps to a check over 150 ms.
pub(crate) fn copy_button(
    c: ChatcnHandle,
    name: &'static str,
    copier: Copier,
    label: impl Fn() -> String + 'static,
    value: impl Fn() -> String + 'static,
) -> Div {
    button(ButtonVariant::Ghost, ButtonSize::IconXs)
        .named(name)
        .into_div()
        .aria_label(move || Some(if copier.copied() { "Copied".to_owned() } else { label() }))
        .text_color(move || c.get().fg_subtle)
        .on_click(move |_| copier.copy(value()))
        .child(dynamic_view(
            move || copier.copied(),
            |copied| {
                icon(if *copied { Icon::Check } else { Icon::Copy })
                    .size(14.0)
                    .animation(motion::swap_in(0.9))
            },
        ))
}

/// A small ghost action named `name`: add its glyph and label.
pub(crate) fn ghost(name: &'static str) -> Div {
    button(ButtonVariant::Ghost, ButtonSize::Xs).named(name).into_div()
}

/// A small outlined action named `name`.
pub(crate) fn outline(name: &'static str) -> Div {
    button(ButtonVariant::Outline, ButtonSize::Xs).named(name).into_div()
}

/// A small filled action named `name`: the one thing to do.
pub(crate) fn solid(name: &'static str) -> Div {
    button(ButtonVariant::Default, ButtonSize::Xs).named(name).into_div()
}

/// A square icon action named `name`, heard as `label`.
pub(crate) fn icon_action(c: ChatcnHandle, name: &'static str, glyph: Icon, label: &'static str) -> Div {
    button(ButtonVariant::Ghost, ButtonSize::IconXs)
        .named(name)
        .into_div()
        .aria_label(label)
        .text_color(move || c.get().fg_subtle)
        .child(icon(glyph).size(14.0))
}

/// A chevron pointing right, turned down while `open()`; the turn takes 150 ms unless `instant()`.
pub(crate) fn chevron(c: ChatcnHandle, open: impl Fn() -> bool + 'static) -> gui::IconElement {
    icon(Icon::ChevronRight)
        .size(14.0)
        .aria_hidden(true)
        .text_color(move || c.get().fg_subtle)
        .rotate(move || if open() { 90.0 } else { 0.0 })
        .transition(Properties::TRANSFORM)
        .duration_ms(motion::FAST * 1000.0)
        .ease(motion::EASE_OUT)
}

/// The card surface: a hairline, the large radius and the card fill.
pub(crate) fn card(c: ChatcnHandle, name: &'static str) -> Div {
    div()
        .named(name)
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.xl)
        .background(move || c.get().card)
        .overflow(Overflow::Hidden)
        .text_color(move || c.get().fg)
}

/// The first seven characters of a commit sha, as git shows it.
pub(crate) fn short_sha(sha: &str) -> String {
    sha.chars().take(7).collect()
}

/// `part / whole` as a share between 0 and 1, from integers (0 when `whole` is 0).
pub(crate) fn share(part: u64, whole: u64) -> f32 {
    let per_mille = part.saturating_mul(1_000).checked_div(whole).unwrap_or(0).min(1_000);
    f32::from(u16::try_from(per_mille).unwrap_or(1_000)) / 1_000.0
}

/// A pill-shaped skeleton bar `w` wide.
pub(crate) fn bar(c: ChatcnHandle, w: f32) -> Div {
    shadcn::skeleton()
        .width(w)
        .height(10.0)
        .radius(999.0)
        .background(move || c.get().fill)
}

/// A duration in milliseconds as people read it: `4ms`, `1.2s`, `2m 05s`.
#[must_use]
pub fn format_ms(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        let tenths = ms / 100;
        format!("{}.{}s", tenths / 10, tenths % 10)
    } else {
        let s = ms / 1_000;
        format!("{}m {:02}s", s / 60, s % 60)
    }
}

/// A byte count: `512 B`, `12.4 kB`, `1.2 GB`.
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    let mut unit = 0_usize;
    // Tenths of the current unit, in integers.
    let mut tenths = bytes.saturating_mul(10);
    while tenths >= 10_000 && unit < UNITS.len().saturating_sub(1) {
        tenths /= 1_000;
        unit = unit.saturating_add(1);
    }
    let name = UNITS.get(unit).copied().unwrap_or("B");
    if unit == 0 {
        format!("{bytes} {name}")
    } else {
        format!("{}.{} {name}", tenths / 10, tenths % 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_splits_five_cells_by_share() {
        assert_eq!(green_cells(24, 9), 4);
        assert_eq!(green_cells(4, 2), 3);
        assert_eq!(green_cells(36, 0), 5);
        assert_eq!(green_cells(0, 12), 0);
        assert_eq!(green_cells(0, 0), 0);
    }

    #[test]
    fn durations_and_sizes_read_as_people_say_them() {
        assert_eq!(format_ms(4), "4ms");
        assert_eq!(format_ms(2_310), "2.3s");
        assert_eq!(format_ms(125_000), "2m 05s");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(12_400), "12.4 kB");
        assert_eq!(format_bytes(2_100_000_000), "2.1 GB");
    }

    #[test]
    fn a_path_splits_at_its_last_slash() {
        assert_eq!(split_path("src/lib/runs.ts"), ("src/lib/", "runs.ts"));
        assert_eq!(split_path("README.md"), ("", "README.md"));
    }
}
