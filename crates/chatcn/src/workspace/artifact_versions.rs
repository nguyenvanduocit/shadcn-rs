//! Artifact versions: step through an artifact's versions or pick one from a list, with when each was edited and
//! the lines it added and removed over the one before ([`diff_lines`], or the counts the caller gives).
//!
//! The switcher is Previous, the trigger (`v4 of 4`, a menu button) and Next; the list is a menu of radio items, so
//! the version shown is heard as checked. Uncontrolled, it shows the newest and follows a new version when the
//! reader was on the newest; controlled, the owner decides. A value naming no version shows the newest. The diff
//! reads as "17 lines added, 1 line removed"; the edit time refreshes every 30 seconds without visible ticking.
//!
//! The compact variant is the inline card's: `‹ 2 / 3 ›`, one tab stop whose Left and Right step.

use std::time::{Duration, SystemTime};

use gui::component::once::{self, UseModel};
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Icon, KeyEvent, Model, NamedKey, Role, Scope, Signal, div, icon};
use gui::{clock, text, text_bound};
use shadcn::dropdown_menu_radio_group;

use crate::primitives::menu::{menu, menu_content, menu_radio_item, menu_trigger};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::workspace::parts::group_digits;

/// Past this many line pairs a diff counts lines instead of aligning them.
const DIFF_CELLS: usize = 1 << 22;
/// How often the edit time is worked out again.
pub const REFRESH: Duration = Duration::from_secs(30);

/// What one version changed over the one before.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct LineDiff {
    /// Lines added.
    pub added: usize,
    /// Lines removed.
    pub removed: usize,
    /// For each line of the newer version, whether it is new.
    pub new_lines: Vec<bool>,
}

/// The lines `next` added over `previous` and the lines it removed. The lines both start and end with are kept;
/// what lies between is aligned by a longest common run of lines, or, past about four million line pairs, counted
/// copy by copy (a line `next` holds three times and `previous` twice is one added; the first copies are kept).
/// Either way `added - removed` is the change in length and `new_lines` marks exactly `added` lines.
#[must_use]
pub fn diff_lines(previous: &str, next: &str) -> LineDiff {
    let a: Vec<&str> = previous.lines().collect();
    let b: Vec<&str> = next.lines().collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a
        .iter()
        .skip(head)
        .rev()
        .zip(b.iter().skip(head).rev())
        .take_while(|(x, y)| x == y)
        .count();
    let mid_a = a.get(head..a.len().saturating_sub(tail)).unwrap_or(&[]);
    let mid_b = b.get(head..b.len().saturating_sub(tail)).unwrap_or(&[]);
    let mid = if mid_a.len().saturating_mul(mid_b.len()) > DIFF_CELLS {
        count_copies(mid_a, mid_b)
    } else {
        align(mid_a, mid_b)
    };
    let mut new_lines = vec![false; b.len()];
    if let Some(slot) = new_lines.get_mut(head..head.saturating_add(mid.len())) {
        slot.copy_from_slice(&mid);
    }
    let added = new_lines.iter().filter(|n| **n).count();
    LineDiff {
        added,
        removed: a.len().saturating_add(added).saturating_sub(b.len()),
        new_lines,
    }
}

/// For each line of `b`, whether it is new, counting copies: the first as many copies of a line as `a` holds are
/// kept, the rest are new. Linear; used where aligning would not fit.
fn count_copies(a: &[&str], b: &[&str]) -> Vec<bool> {
    let mut left: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for l in a {
        let n = left.entry(l).or_insert(0);
        *n = n.saturating_add(1);
    }
    b.iter()
        .map(|l| match left.get_mut(l) {
            Some(n) if *n > 0 => {
                *n = n.saturating_sub(1);
                false
            }
            _ => true,
        })
        .collect()
}

/// For each line of `b`, whether it is new, by a longest common subsequence with `a`.
fn align(a: &[&str], b: &[&str]) -> Vec<bool> {
    // The longest common subsequence table, from the ends.
    let w = b.len().saturating_add(1);
    let mut t = vec![0_usize; a.len().saturating_add(1).saturating_mul(w)];
    let at = |i: usize, j: usize| i.saturating_mul(w).saturating_add(j);
    let cell = |t: &[usize], i: usize, j: usize| t.get(at(i, j)).copied().unwrap_or(0);
    for i in (0..a.len()).rev() {
        let i1 = i.saturating_add(1);
        for j in (0..b.len()).rev() {
            let j1 = j.saturating_add(1);
            let v = if a.get(i) == b.get(j) {
                cell(&t, i1, j1).saturating_add(1)
            } else {
                cell(&t, i1, j).max(cell(&t, i, j1))
            };
            if let Some(c) = t.get_mut(at(i, j)) {
                *c = v;
            }
        }
    }
    let mut new_lines = vec![true; b.len()];
    let (mut i, mut j) = (0_usize, 0_usize);
    while i < a.len() && j < b.len() {
        let (i1, j1) = (i.saturating_add(1), j.saturating_add(1));
        if a.get(i) == b.get(j) {
            if let Some(n) = new_lines.get_mut(j) {
                *n = false;
            }
            (i, j) = (i1, j1);
        } else if cell(&t, i1, j) >= cell(&t, i, j1) {
            i = i1;
        } else {
            j = j1;
        }
    }
    new_lines
}

/// `time` as a reader says it at `now`: "just now", "2 min ago", "3 h ago", "yesterday", "4 days ago", then
/// "5 weeks ago". A time after `now` (a clock skew) is "just now".
#[must_use]
pub fn format_relative(time: SystemTime, now: SystemTime) -> String {
    let secs = now.duration_since(time).map_or(0, |d| d.as_secs());
    match secs {
        0..45 => "just now".to_owned(),
        45..3_600 => format!("{} min ago", secs.div_ceil(60).clamp(1, 59)),
        3_600..86_400 => format!("{} h ago", secs / 3_600),
        86_400..172_800 => "yesterday".to_owned(),
        172_800..1_209_600 => format!("{} days ago", secs / 86_400),
        _ => format!("{} weeks ago", secs / 604_800),
    }
}

/// One version of an artifact.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ArtifactVersion {
    /// Its id.
    pub id: String,
    /// What the list calls it; `v{n}` by default.
    pub label: Option<String>,
    /// When it was written.
    pub created_at: Option<SystemTime>,
    /// What it changed, in a few words.
    pub summary: Option<String>,
    /// Its source: the diff counts come from it.
    pub content: Option<String>,
    /// Lines added, when the caller knows them.
    pub additions: Option<usize>,
    /// Lines removed, when the caller knows them.
    pub deletions: Option<usize>,
}

impl ArtifactVersion {
    /// The version `id`.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            ..Self::default()
        }
    }

    setters!(
        label: Option<String>,
        created_at: Option<SystemTime>,
        summary: Option<String>,
        content: Option<String>,
        additions: Option<usize>,
        deletions: Option<usize>,
    );
}

/// The changes of version `k` of `all` over the one before: the counts given, else a line diff; none for the first.
pub(crate) fn changes_at(all: &[ArtifactVersion], k: usize) -> Option<(usize, usize)> {
    let v = all.get(k)?;
    if let (Some(a), Some(d)) = (v.additions, v.deletions) {
        return Some((a, d));
    }
    let before = all.get(k.checked_sub(1)?)?;
    let d = diff_lines(
        before.content.as_deref().unwrap_or(""),
        v.content.as_deref().unwrap_or(""),
    );
    Some((v.additions.unwrap_or(d.added), v.deletions.unwrap_or(d.removed)))
}

/// How the switcher looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ArtifactVersionsVariant {
    /// Previous, the `v4 of 4` menu button, Next, and the meta before them.
    #[default]
    Menu,
    /// `‹ 2 / 3 ›`: one tab stop, Left and Right step.
    Compact,
}

/// Every string the switcher says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ArtifactVersionsLabels {
    /// "Previous version".
    pub previous: String,
    /// "Next version".
    pub next: String,
    /// "Version {n} of {total}": the compact switcher's name.
    pub version: String,
    /// "{label} of {total}, choose a version": the menu button's name.
    pub choose: String,
    /// "of {total}".
    pub of: String,
    /// "Edited {time}".
    pub edited: String,
    /// "{added} added, {removed} removed", each count with its unit ("1 line", "12 lines").
    pub changes: String,
    /// "line".
    pub line: String,
    /// "lines".
    pub lines: String,
}

impl Default for ArtifactVersionsLabels {
    fn default() -> Self {
        Self {
            previous: "Previous version".to_owned(),
            next: "Next version".to_owned(),
            version: "Version {n} of {total}".to_owned(),
            choose: "{label} of {total}, choose a version".to_owned(),
            of: "of {total}".to_owned(),
            edited: "Edited {time}".to_owned(),
            changes: "{added} added, {removed} removed".to_owned(),
            line: "line".to_owned(),
            lines: "lines".to_owned(),
        }
    }
}

impl ArtifactVersionsLabels {
    setters!(
        previous: String,
        next: String,
        version: String,
        choose: String,
        of: String,
        edited: String,
        changes: String,
        line: String,
        lines: String,
    );

    /// `n` with its unit: "1 line", "12,480 lines".
    fn count(&self, n: usize) -> String {
        let unit = if n == 1 { &self.line } else { &self.lines };
        format!("{} {unit}", group_digits(n))
    }

    pub(crate) fn changes_words(&self, added: usize, removed: usize) -> String {
        self.changes
            .replace("{added}", &self.count(added))
            .replace("{removed}", &self.count(removed))
    }
}

/// An artifact version switcher being built.
#[must_use = "a version switcher does nothing until it is placed"]
pub struct ArtifactVersions {
    versions: Value<Vec<ArtifactVersion>>,
    value: Bind<String>,
    show_meta: Value<bool>,
    disabled: Value<bool>,
    variant: ArtifactVersionsVariant,
    dense: Value<bool>,
    labels: ArtifactVersionsLabels,
}

/// A switcher over `versions`, oldest first.
pub fn artifact_versions<M>(versions: impl IntoValue<Vec<ArtifactVersion>, M>) -> ArtifactVersions {
    ArtifactVersions {
        versions: versions.into_value(),
        value: Bind::default_value(String::new()),
        show_meta: Value::Fixed(false),
        disabled: Value::Fixed(false),
        variant: ArtifactVersionsVariant::Menu,
        dense: Value::Fixed(false),
        labels: ArtifactVersionsLabels::default(),
    }
}

impl ArtifactVersions {
    /// The version shown, by id, is the caller's both ways.
    pub fn value(mut self, id: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(id);
        self
    }

    /// The version shown, by id, is the caller's: a pick only calls [`Self::on_value_change`].
    pub fn value_of<M>(mut self, id: impl IntoValue<String, M>) -> Self {
        self.value = self.value.with_value(id);
        self
    }

    /// The version shown first, kept by the switcher (the newest by default).
    pub fn default_value(mut self, id: impl Into<String>) -> Self {
        self.value = self.value.with_default(id.into());
        self
    }

    /// Hears every pick, with the version's id.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// Shows the edit time and the diff beside the switcher.
    pub fn show_meta<M>(mut self, on: impl IntoValue<bool, M>) -> Self {
        self.show_meta = on.into_value();
        self
    }

    /// Whether it is off (the panel turns it off while the artifact is written).
    pub fn disabled<M>(mut self, off: impl IntoValue<bool, M>) -> Self {
        self.disabled = off.into_value();
        self
    }

    /// How it looks.
    pub fn variant(mut self, variant: ArtifactVersionsVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Leaves out `of 4` and the meta, for a narrow header.
    pub fn dense<M>(mut self, dense: impl IntoValue<bool, M>) -> Self {
        self.dense = dense.into_value();
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: ArtifactVersionsLabels) -> Self {
        self.labels = labels;
        self
    }

    /// The version shown as a whole bind (the panel passes its own on).
    pub(crate) fn bind(mut self, value: Bind<String>) -> Self {
        self.value = value;
        self
    }
}

/// The names the compact switcher's nodes take.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StepperNames {
    pub(crate) root: &'static str,
    pub(crate) previous: &'static str,
    pub(crate) next: &'static str,
}

/// The compact switcher: `‹ n / total ›`, one tab stop (Left and Right call `step_by`), the arrows for the pointer.
/// `shown` is 0 based.
pub(crate) fn stepper(
    c: ChatcnHandle,
    names: StepperNames,
    shown: Computed<usize>,
    total: Computed<usize>,
    off: Computed<bool>,
    step_by: impl Fn(isize) + Clone + 'static,
    labels: &ArtifactVersionsLabels,
) -> Div {
    let sw = Interaction::new();
    let arrow = |name: &'static str, glyph: Icon, by: isize, words: String| {
        let a = Interaction::new();
        let can = move || {
            let at = shown.get();
            if by < 0 {
                at > 0
            } else {
                at.saturating_add(1) < total.get()
            }
        };
        let go = step_by.clone();
        div()
            .named(name)
            .interaction(a)
            .role(Role::Button)
            .aria_label(words)
            .unavailable(move || !can() || off.get())
            .size(20.0)
            .hit_slop(6.0)
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .radius(move || c.get().radius.xs)
            .icon_size(14.0)
            .cursor(move || can().then_some(Cursor::Pointer))
            .opacity(move || if can() { 1.0 } else { 0.4 })
            .text_color(move || if a.hovered() { c.get().fg } else { c.get().fg_subtle })
            .on_click(move |_| go(by))
            .child(icon(glyph))
    };
    let words = labels.version.clone();
    let keys = step_by.clone();
    div()
        .named(names.root)
        .interaction(sw)
        .role(Role::Group)
        .focusable()
        .aria_label(move || {
            Some(
                words
                    .replace("{n}", &shown.get().saturating_add(1).to_string())
                    .replace("{total}", &total.get().to_string()),
            )
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .padding_x(2.0)
        .flex_shrink(0.0)
        .radius(move || c.get().radius.sm)
        .text_size(12.0)
        .tabular_nums(true)
        .text_color(move || c.get().fg_muted)
        .ring(move || sw.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_key_down(move |ev: &KeyEvent| {
            if ev.is(NamedKey::ArrowLeft) {
                keys(-1);
                true
            } else if ev.is(NamedKey::ArrowRight) {
                keys(1);
                true
            } else {
                false
            }
        })
        .child(arrow(names.previous, Icon::ChevronLeft, -1, labels.previous.clone()))
        .child(
            text_bound(move || format!("{} / {}", shown.get().saturating_add(1), total.get()))
                .aria_hidden(true)
                .padding_x(4.0),
        )
        .child(arrow(names.next, Icon::ChevronRight, 1, labels.next.clone()))
}

/// The wall time, refreshed every `period` while the calling setup's scope lives.
pub(crate) fn use_wall_time(period: Duration) -> Signal<SystemTime> {
    let scope = Scope::new();
    let now = scope.run(|| Signal::new(clock::wall_time()));
    arm(scope, now, period);
    now
}

fn arm(scope: Scope, now: Signal<SystemTime>, period: Duration) {
    let _t = scope.run(|| {
        clock::after(period, move || {
            if !scope.is_alive() || !now.is_alive() {
                return;
            }
            now.set(clock::wall_time());
            arm(scope, now, period);
        })
    });
}

/// A version's label: its own, or `v{n}`.
fn label_of(v: &ArtifactVersion, k: usize) -> String {
    v.label.clone().unwrap_or_else(|| format!("v{}", k.saturating_add(1)))
}

/// The `+12 −3` of a version, tabular, heard in words: mono and quiet, or with `coloured` green and red.
pub(crate) fn diff_stat(
    c: ChatcnHandle,
    name: &'static str,
    coloured: bool,
    counts: impl Fn() -> (usize, usize) + Clone + 'static,
    labels: &ArtifactVersionsLabels,
) -> Div {
    let l = labels.clone();
    let (heard, added, removed) = (counts.clone(), counts.clone(), counts);
    let el = div()
        .named(name)
        .display(Display::Flex)
        .gap(if coloured { 4.0 } else { 6.0 })
        .flex_shrink(0.0)
        .tabular_nums(true)
        .role(Role::Group)
        .aria_label(move || {
            let (a, r) = heard();
            Some(l.changes_words(a, r))
        })
        .child(
            text_bound(move || format!("+{}", group_digits(added().0)))
                .aria_hidden(true)
                .text_color(move || {
                    let t = c.get();
                    if coloured { t.status.green.fg } else { t.fg_muted }
                }),
        )
        .child(
            text_bound(move || format!("\u{2212}{}", group_digits(removed().1)))
                .aria_hidden(true)
                .text_color(move || {
                    let t = c.get();
                    if coloured { t.status.red.fg } else { t.fg_subtle }
                }),
        );
    if coloured { el } else { el.font_family(move || c.mono()) }
}

impl IntoElement for ArtifactVersions {
    fn into_element(self) -> Element {
        let Self {
            versions,
            value,
            show_meta,
            disabled,
            variant,
            dense,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let picked: UseModel<String> = once::use_model(value.clone());
            let v = versions.clone();
            let all = Computed::new(move || crate::read(&v));
            let total = Computed::new(move || all.with(Vec::len));
            // The version shown: the one picked, or the newest when the pick names none.
            let shown = Computed::new(move || {
                let want = picked.get().unwrap_or_default();
                all.with(|a| {
                    a.iter()
                        .position(|v| v.id == want)
                        .unwrap_or_else(|| a.len().saturating_sub(1))
                })
            });
            let newest = Computed::new(move || all.with(|a| a.last().map(|v| v.id.clone())));
            // Uncontrolled: a new version takes the reader along when they were on the newest.
            let _arrived = gui::watch(
                move || newest.get(),
                move |now, before| {
                    if picked.is_controlled() {
                        return;
                    }
                    let (Some(now), Some(before)) = (now, before) else {
                        return;
                    };
                    let on = picked.get_untracked().unwrap_or_default();
                    let known = all.with_untracked(|a| a.iter().any(|v| v.id == on));
                    if on == *before || !known {
                        picked.set(now.clone());
                    }
                },
            );
            let d = disabled.clone();
            let off = Computed::new(move || crate::read(&d));
            let pick = move |k: usize| {
                if off.get_untracked() {
                    return;
                }
                if let Some(id) = all.with_untracked(|a| a.get(k).map(|v| v.id.clone())) {
                    picked.set(id);
                }
            };
            let step_by = move |by: isize| {
                let n = total.get_untracked();
                let at = shown.get_untracked();
                let to = at.saturating_add_signed(by).min(n.saturating_sub(1));
                if to != at {
                    pick(to);
                }
            };
            if variant == ArtifactVersionsVariant::Compact {
                let names = StepperNames {
                    root: "artifact-versions",
                    previous: "artifact-versions-previous",
                    next: "artifact-versions-next",
                };
                return show(
                    move || total.get() > 1,
                    move || stepper(c, names, shown, total, off, step_by, &labels),
                )
                .into_element();
            }
            let now = use_wall_time(REFRESH);
            let sm = show_meta.clone();
            let dn = dense.clone();
            let is_dense = Computed::new(move || crate::read(&dn));
            let meta_on = Computed::new(move || crate::read(&sm) && !is_dense.get());
            let changes = Computed::new(move || {
                let k = shown.get();
                all.with(|a| changes_at(a, k))
            });
            let edited = Computed::new(move || {
                let k = shown.get();
                all.with(|a| a.get(k).and_then(|v| v.created_at))
            });
            let label_now = Computed::new(move || {
                let k = shown.get();
                all.with(|a| a.get(k).map(|v| label_of(v, k)).unwrap_or_default())
            });
            let edited_words = labels.edited.clone();
            let meta_labels = labels.clone();
            let meta = show(
                move || meta_on.get(),
                move || {
                    let words = edited_words.clone();
                    div()
                        .named("artifact-versions-meta")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .min_width(0.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                        .child(show(
                            move || edited.get().is_some(),
                            move || {
                                let words = words.clone();
                                text_bound(move || {
                                    let at = edited.get().unwrap_or(SystemTime::UNIX_EPOCH);
                                    words.replace("{time}", &format_relative(at, now.get()))
                                })
                                .named("artifact-versions-edited")
                                .nowrap(true)
                                .truncate(true)
                                .min_width(0.0)
                            },
                        ))
                        .child(show(move || changes.get().is_some_and(|(a, r)| a > 0 || r > 0), {
                            let l = meta_labels.clone();
                            move || {
                                diff_stat(
                                    c,
                                    "artifact-versions-diff",
                                    false,
                                    move || changes.get().unwrap_or((0, 0)),
                                    &l,
                                )
                            }
                        }))
                },
            );
            let arrow = |name: &'static str, glyph: Icon, by: isize, words: String| {
                let a = Interaction::new();
                let can = move || {
                    let at = shown.get();
                    if by < 0 {
                        at > 0
                    } else {
                        at.saturating_add(1) < total.get()
                    }
                };
                let el = div()
                    .named(name)
                    .interaction(a)
                    .role(Role::Button)
                    .focusable()
                    .aria_label(words)
                    .unavailable(move || !can() || off.get())
                    .size(24.0)
                    .hit_slop(10.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .radius(move || c.get().radius.sm)
                    .icon_size(14.0)
                    .cursor(move || (can() && !off.get()).then_some(Cursor::Pointer))
                    .opacity(move || if can() && !off.get() { 1.0 } else { 0.5 })
                    .text_color(move || if a.hovered() { c.get().fg } else { c.get().fg_muted })
                    .background(move || (a.hovered() && can()).then(|| c.get().fill_hover))
                    .ring(move || a.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| step_by(by))
                    .child(icon(glyph));
                crate::motion::pressable(el, a, 0.95)
            };
            let of_words = labels.of.clone();
            let choose = labels.choose.clone();
            // The list: rebuilt as versions come or are renamed (shadcn's menu rows are fixed once built).
            let rows = Computed::new(move || {
                all.with(|a| {
                    a.iter()
                        .enumerate()
                        .map(|(k, v)| (v.id.clone(), label_of(v, k), v.summary.clone(), v.created_at))
                        .collect::<Vec<_>>()
                })
            });
            let chosen = Signal::new(String::new());
            let _sync = gui::watch(
                move || all.with(|a| a.get(shown.get()).map(|v| v.id.clone()).unwrap_or_default()),
                move |id, _| chosen.set(id.clone()),
            );
            chosen.set(gui::untrack(|| {
                all.with(|a| a.get(shown.get()).map(|v| v.id.clone()).unwrap_or_default())
            }));
            let list = dynamic_view(
                move || rows.get(),
                move |rows: &Vec<(String, String, Option<String>, Option<SystemTime>)>| {
                    let ti = Interaction::new();
                    let of = of_words.clone();
                    let name = choose.clone();
                    let trigger = div()
                        .named("artifact-versions-trigger")
                        .interaction(ti)
                        .role(Role::Button)
                        .focusable()
                        .unavailable(move || off.get())
                        .aria_label(move || {
                            Some(
                                name.replace("{label}", &label_now.get())
                                    .replace("{total}", &total.get().to_string()),
                            )
                        })
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .height(24.0)
                        .padding_x(6.0)
                        .radius(move || c.get().radius.sm)
                        .text_size(12.0)
                        .font_weight(500)
                        .nowrap(true)
                        .tabular_nums(true)
                        .icon_size(12.0)
                        .cursor(move || (!off.get()).then_some(Cursor::Pointer))
                        .text_color(move || c.get().fg)
                        .background(move || ti.hovered().then(|| c.get().fill_hover))
                        .ring(move || ti.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .child(text_bound(move || label_now.get()))
                        .child(show(
                            move || !is_dense.get(),
                            move || {
                                let of = of.clone();
                                text_bound(move || of.replace("{total}", &total.get().to_string()))
                                    .font_weight(400)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        ))
                        .child(
                            div()
                                .text_color(move || c.get().fg_subtle)
                                .child(icon(Icon::ChevronsUpDown)),
                        );
                    let items: Vec<_> = rows
                        .iter()
                        .map(|(id, label, summary, at)| {
                            let at = *at;
                            let summary = summary.clone();
                            menu_radio_item(label, id, false)
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .min_width(0.0)
                                        .child(text(label.clone()).font_weight(500))
                                        .child(show(
                                            {
                                                let s = summary.clone();
                                                move || s.is_some()
                                            },
                                            move || {
                                                text(summary.clone().unwrap_or_default())
                                                    .text_size(12.0)
                                                    .text_color(move || c.get().fg_muted)
                                                    .truncate(true)
                                            },
                                        )),
                                )
                                .child(show(
                                    move || at.is_some(),
                                    move || {
                                        text_bound(move || {
                                            format_relative(at.unwrap_or(SystemTime::UNIX_EPOCH), now.get())
                                        })
                                        .margin_left(Length::Auto)
                                        .text_size(12.0)
                                        .nowrap(true)
                                        .text_color(move || c.get().fg_subtle)
                                    },
                                ))
                        })
                        .collect();
                    menu()
                        .child(menu_trigger(trigger))
                        .child(
                            menu_content().min_width(240.0).child(
                                dropdown_menu_radio_group()
                                    .model(chosen)
                                    .on_change(move |id: String| {
                                        if let Some(k) = all.with_untracked(|a| a.iter().position(|v| v.id == id)) {
                                            pick(k);
                                        }
                                    })
                                    .children(items),
                            ),
                        )
                        .into_element()
                },
            );
            let l = labels;
            div()
                .named("artifact-versions")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .min_width(0.0)
                .child(meta)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .flex_shrink(0.0)
                        .child(arrow(
                            "artifact-versions-previous",
                            Icon::ChevronLeft,
                            -1,
                            l.previous.clone(),
                        ))
                        .child(list)
                        .child(arrow("artifact-versions-next", Icon::ChevronRight, 1, l.next)),
                )
                .into_element()
        })
        .into_element()
    }
}
