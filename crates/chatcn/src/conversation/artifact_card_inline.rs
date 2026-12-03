//! Artifact card inline: a compact card for an artifact inside a message that keeps every version. The card shows the
//! newest version unless the reader steps back with the switcher; a new version arriving takes the card to it. The
//! minimap draws the version's lines and marks in the diff green the lines it added over the version before, and
//! the meta line says `+6 −4` (read as "6 lines added, 4 lines removed"). While the newest version is written the
//! card says Writing with a live line count; finishing is announced once (Artifact ready). A stopped version says
//! so in red, with Retry in place of Open.
//!
//! The free Artifact card it shares geometry with (Workspace, a later batch) is not built yet, so the card, its
//! minimap and [`changes_of`] live here.
//!
//! Keyboard: Tab reaches the switcher (one stop; Left and Right step the version), then Open, a toggle button
//! pressed while the panel shows the card. A click anywhere on the card opens it too. The minimap and the status
//! glyph swap in 150 ms when the version changes (a fade under reduced motion).

use gui::component::once::{self, UseModel};
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Icon, ImageSource, KeyEvent, Model, NamedKey, Role, Signal, SvgIcon,
    Toggled, div, icon, text_bound,
};

use crate::conversation::conversation_divider::group_digits;
use crate::conversation::parts::{announcer, call};
use crate::conversation::paste_chip::wide;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

static CODE: SvgIcon = SvgIcon::new(
    "lucide/code",
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="16 18 22 12 16 6"/><polyline points="8 6 2 12 8 18"/></svg>"#,
);
static PANEL: SvgIcon = SvgIcon::new(
    "lucide/panel-right",
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M15 3v18"/></svg>"#,
);

/// Rows in the minimap.
const MAP_ROWS: usize = 12;
/// The minimap's inner width, px.
const MAP_WIDTH: f32 = 28.0;
/// Past this many line pairs a diff counts lines instead of aligning them.
const DIFF_CELLS: usize = 1 << 22;
/// Narrower than this, Open shows its glyph alone.
const COMPACT: f32 = 400.0;

/// What the artifact is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ArtifactKind {
    /// Source code.
    #[default]
    Code,
    /// A document.
    Document,
    /// A web page.
    Html,
    /// A picture.
    Image,
}

impl ArtifactKind {
    fn glyph(self) -> Icon {
        match self {
            Self::Code => Icon::Svg(&CODE),
            Self::Document => Icon::FileText,
            Self::Html => Icon::Globe,
            Self::Image => Icon::Image,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Code => "Code",
            Self::Document => "Document",
            Self::Html => "HTML",
            Self::Image => "Image",
        }
    }
}

/// One version of the artifact.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct InlineArtifactVersion {
    /// Its id.
    pub id: String,
    /// Its source, so far while it is written.
    pub content: Option<String>,
    /// Its picture, for an image.
    pub image: Option<ImageSource>,
}

// The picture compares by identity (the same decoded pixels), which is an equivalence.
impl Eq for InlineArtifactVersion {}

impl InlineArtifactVersion {
    /// The version `id` holding `content`.
    pub fn new(id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            content: Some(content.into()),
            image: None,
        }
    }

    setters!(image: Option<ImageSource>);

    fn lines(&self) -> usize {
        self.content.as_deref().map_or(0, |c| c.lines().count())
    }
}

/// Where the newest version is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ArtifactStatus {
    /// Being written.
    Streaming,
    /// Finished.
    #[default]
    Done,
    /// Stopped before it finished.
    Error,
}

/// What one version changed over the one before.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ArtifactChanges {
    /// Lines added.
    pub added: usize,
    /// Lines removed.
    pub removed: usize,
    /// For each line of the newer version, whether it is new.
    pub new_lines: Vec<bool>,
}

/// The lines `after` added over `before` and the lines it removed, by a longest common run of lines. Past about four
/// million line pairs it counts lines in and out instead (every line not in the other text is new).
#[must_use]
pub fn changes_of(before: &str, after: &str) -> ArtifactChanges {
    let a: Vec<&str> = before.lines().collect();
    let b: Vec<&str> = after.lines().collect();
    if a.len().saturating_mul(b.len()) > DIFF_CELLS {
        let new_lines: Vec<bool> = b.iter().map(|l| !a.contains(l)).collect();
        let added = new_lines.iter().filter(|n| **n).count();
        let removed = a.iter().filter(|l| !b.contains(l)).count();
        return ArtifactChanges {
            added,
            removed,
            new_lines,
        };
    }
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
    let kept = new_lines.iter().filter(|n| !**n).count();
    ArtifactChanges {
        added: b.len().saturating_sub(kept),
        removed: a.len().saturating_sub(kept),
        new_lines,
    }
}

/// Every string the card says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ArtifactCardInlineLabels {
    /// "Open".
    pub open: String,
    /// "Retry".
    pub retry: String,
    /// "Writing…".
    pub writing: String,
    /// "Stopped before it finished".
    pub stopped: String,
    /// "Artifact ready".
    pub ready: String,
    /// "Version {n} of {total}".
    pub version: String,
    /// "Previous version".
    pub previous: String,
    /// "Next version".
    pub next: String,
    /// "line".
    pub line: String,
    /// "lines".
    pub lines: String,
    /// "{added} lines added, {removed} lines removed".
    pub changes: String,
}

impl Default for ArtifactCardInlineLabels {
    fn default() -> Self {
        Self {
            open: "Open".to_owned(),
            retry: "Retry".to_owned(),
            writing: "Writing\u{2026}".to_owned(),
            stopped: "Stopped before it finished".to_owned(),
            ready: "Artifact ready".to_owned(),
            version: "Version {n} of {total}".to_owned(),
            previous: "Previous version".to_owned(),
            next: "Next version".to_owned(),
            line: "line".to_owned(),
            lines: "lines".to_owned(),
            changes: "{added} lines added, {removed} lines removed".to_owned(),
        }
    }
}

impl ArtifactCardInlineLabels {
    setters!(
        open: String,
        retry: String,
        writing: String,
        stopped: String,
        ready: String,
        version: String,
        previous: String,
        next: String,
        line: String,
        lines: String,
        changes: String,
    );

    fn count(&self, n: usize) -> String {
        let unit = if n == 1 { &self.line } else { &self.lines };
        format!("{} {unit}", group_digits(wide(n)))
    }
}

/// An inline artifact card being built.
#[must_use = "an artifact card does nothing until it is placed"]
pub struct ArtifactCardInline {
    title: Value<String>,
    kind: ArtifactKind,
    label: Option<Value<String>>,
    versions: Value<Vec<InlineArtifactVersion>>,
    version: Bind<usize>,
    status: Value<ArtifactStatus>,
    open: Value<bool>,
    on_open: Option<Callback<usize>>,
    error_text: Value<String>,
    on_retry: Option<Callback<()>>,
    disabled: Value<bool>,
    labels: ArtifactCardInlineLabels,
}

/// A card for the artifact `title` with its `versions`, oldest first.
pub fn artifact_card_inline<M, N>(
    title: impl IntoValue<String, M>,
    versions: impl IntoValue<Vec<InlineArtifactVersion>, N>,
) -> ArtifactCardInline {
    ArtifactCardInline {
        title: title.into_value(),
        kind: ArtifactKind::Code,
        label: None,
        versions: versions.into_value(),
        version: Bind::default_value(usize::MAX),
        status: Value::Fixed(ArtifactStatus::Done),
        open: Value::Fixed(false),
        on_open: None,
        error_text: Value::Fixed(String::new()),
        on_retry: None,
        disabled: Value::Fixed(false),
        labels: ArtifactCardInlineLabels::default(),
    }
}

impl ArtifactCardInline {
    /// What it is (code by default).
    pub fn kind(mut self, kind: ArtifactKind) -> Self {
        self.kind = kind;
        self
    }

    /// The type label; the kind's name by default.
    pub fn label<M>(mut self, label: impl IntoValue<String, M>) -> Self {
        self.label = Some(label.into_value());
        self
    }

    /// The version shown (0 based) is the caller's, both ways.
    pub fn version(mut self, version: impl Into<Model<usize>>) -> Self {
        self.version = self.version.with_model(version);
        self
    }

    /// The version shown first, kept by the card (the newest by default).
    pub fn default_version(mut self, version: usize) -> Self {
        self.version = self.version.with_default(version);
        self
    }

    /// Hears every version change.
    pub fn on_version_change(mut self, f: impl Into<Callback<usize>>) -> Self {
        self.version = self.version.on_change(f);
        self
    }

    /// Where the newest version is.
    pub fn status<M>(mut self, status: impl IntoValue<ArtifactStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Whether the panel shows it (Open is pressed).
    pub fn open<M>(mut self, open: impl IntoValue<bool, M>) -> Self {
        self.open = open.into_value();
        self
    }

    /// Open, or a click on the card, with the version shown.
    pub fn on_open(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }

    /// Why it stopped; Stopped before it finished when empty.
    pub fn error_text<M>(mut self, text: impl IntoValue<String, M>) -> Self {
        self.error_text = text.into_value();
        self
    }

    /// Shows Retry when it stopped.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Whether it is off.
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: ArtifactCardInlineLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// A minimap row: its start and width in px and whether its lines are new, or `None` when it is empty.
fn map_row(content: &str, new_lines: &[bool], r: usize) -> Option<(f32, f32, bool)> {
    let lines: Vec<&str> = content.lines().collect();
    let n = lines.len();
    if n == 0 {
        return None;
    }
    // A row covers its share of the lines when there are more lines than rows.
    let (from, to) = if n <= MAP_ROWS {
        (r, r.saturating_add(1))
    } else {
        (
            r.saturating_mul(n) / MAP_ROWS,
            r.saturating_add(1).saturating_mul(n) / MAP_ROWS,
        )
    };
    let line = lines.get(from..to.min(n))?;
    let first = line.iter().find(|l| !l.trim().is_empty())?;
    let indent: usize = first
        .chars()
        .take_while(|c| c.is_whitespace())
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum();
    let len = first.trim().chars().count();
    let px = |n: usize| u16::try_from(n).map_or(f32::from(u16::MAX), f32::from);
    let start = (px(indent.min(16)) / 16.0) * 10.0;
    let width = (px(len.min(36)) / 36.0).max(0.2) * (MAP_WIDTH - start);
    let added = (from..to.min(n)).any(|i| new_lines.get(i).copied().unwrap_or(false));
    Some((start, width, added))
}

/// The minimap rows of the version shown.
type MapRows = Computed<Vec<Option<(f32, f32, bool)>>>;

/// The minimap: the version's lines, the new ones in green, each row bound (a version being written grows in place).
fn minimap(c: ChatcnHandle, map: MapRows) -> Div {
    let mut rows = div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(1.5)
        .padding_x(6.0)
        .padding_y(6.0);
    for r in 0..MAP_ROWS {
        let row = move || map.with(|m| m.get(r).copied().flatten());
        rows = rows.child(
            div()
                .flex_shrink(0.0)
                .height(1.5)
                .radius(9999.0)
                .margin_left(move || row().map_or(0.0, |s| s.0))
                .width(move || row().map_or(0.0, |s| s.1))
                .opacity(move || if row().is_some() { 1.0 } else { 0.0 })
                .background(move || {
                    let t = c.get();
                    if row().is_some_and(|s| s.2) {
                        t.status.green.fg
                    } else {
                        t.fg_faint
                    }
                }),
        );
    }
    rows.named("artifact-card-inline-minimap")
        .aria_hidden(true)
        .animation(motion::swap_in(0.96))
}

impl IntoElement for ArtifactCardInline {
    fn into_element(self) -> Element {
        let Self {
            title,
            kind,
            label,
            versions,
            version,
            status,
            open,
            on_open,
            error_text,
            on_retry,
            disabled,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let picked: UseModel<usize> = once::use_model(version.clone());
            let v = versions.clone();
            let all = Computed::new(move || crate::read(&v));
            let total = Computed::new(move || all.with(Vec::len));
            // The version shown: the pick, kept inside the list.
            let shown = Computed::new(move || {
                let n = total.get();
                picked.get().unwrap_or(usize::MAX).min(n.saturating_sub(1))
            });
            let st = status.clone();
            let state = Computed::new(move || crate::read(&st));
            let newest = Computed::new(move || shown.get().saturating_add(1) >= total.get());
            // The shown version's own state: only the newest is being written or stopped.
            let writing = Computed::new(move || newest.get() && state.get() == ArtifactStatus::Streaming);
            let stopped = Computed::new(move || newest.get() && state.get() == ArtifactStatus::Error);
            let d = disabled.clone();
            let off = Computed::new(move || crate::read(&d));
            let o = open.clone();
            let is_open = Computed::new(move || crate::read(&o));
            let content = Computed::new(move || {
                let k = shown.get();
                all.with(|a| a.get(k).and_then(|v| v.content.clone()).unwrap_or_default())
            });
            let changes = Computed::new(move || {
                let k = shown.get();
                if k == 0 {
                    return None;
                }
                all.with(|a| {
                    let before = a
                        .get(k.saturating_sub(1))
                        .and_then(|v| v.content.as_deref())
                        .unwrap_or("");
                    let after = a.get(k).and_then(|v| v.content.as_deref()).unwrap_or("");
                    Some(changes_of(before, after))
                })
            });
            let lines = Computed::new(move || {
                let k = shown.get();
                all.with(|a| a.get(k).map_or(0, InlineArtifactVersion::lines))
            });
            // A new version arriving takes the card along.
            let _arrived = gui::watch(
                move || total.get(),
                move |now, before| {
                    if *now > *before && *now > 0 {
                        picked.set(now.saturating_sub(1));
                    }
                },
            );
            let step_by = move |by: isize| {
                if off.get_untracked() {
                    return;
                }
                let n = total.get_untracked();
                let at = shown.get_untracked();
                let to = at.saturating_add_signed(by).min(n.saturating_sub(1));
                if to != at {
                    picked.set(to);
                }
            };
            let open_it = {
                let f = on_open.clone();
                move || {
                    if !off.get_untracked() {
                        call(f.as_ref(), shown.get_untracked());
                    }
                }
            };
            let width = Signal::new(f32::MAX);
            let compact = Computed::new(move || width.get() < COMPACT);
            let l = labels.clone();
            let kind_label = move || match &label {
                Some(v) => crate::read(v),
                None => kind.label().to_owned(),
            };
            // The minimap, swapped as the version changes.
            let rows: MapRows = Computed::new(move || {
                let new = changes.with(|ch| ch.as_ref().map(|ch| ch.new_lines.clone()).unwrap_or_default());
                content.with(|text| (0..MAP_ROWS).map(|r| map_row(text, &new, r)).collect())
            });
            let map = div()
                .width(42.0)
                .height(48.0)
                .flex_shrink(0.0)
                .radius(move || c.get().radius.md)
                .overflow(Overflow::Hidden)
                .background(move || c.get().bg_subtle)
                .border(1.0)
                .border_color(move || c.get().border)
                .child(dynamic_view(move || shown.get(), move |_| minimap(c, rows)));
            let meta_l = l.clone();
            let count_l = l.clone();
            let changes_l = l.clone();
            let status_glyph = dynamic_view(
                move || (writing.get(), stopped.get()),
                move |&(w, s)| {
                    let el = if w {
                        div().child(shadcn::spinner().size(12.0).named("artifact-card-inline-writing"))
                    } else if s {
                        div().child(icon(Icon::CircleX).text_color(move || c.get().status.red.fg))
                    } else {
                        div().child(icon(kind.glyph()))
                    };
                    el.display(Display::Flex)
                        .aria_hidden(true)
                        .animation(motion::swap_in(0.9))
                },
            );
            let stopped_words = error_text.clone();
            let meta = div()
                .named("artifact-card-inline-meta")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .min_width(0.0)
                .text_size(12.0)
                .icon_size(12.0)
                .tabular_nums(true)
                .text_color(move || {
                    let t = c.get();
                    if stopped.get() { t.status.red.fg } else { t.fg_subtle }
                })
                .child(status_glyph)
                .child(
                    text_bound(move || {
                        if writing.get() {
                            meta_l.writing.clone()
                        } else if stopped.get() {
                            let e = crate::read(&stopped_words);
                            if e.is_empty() { meta_l.stopped.clone() } else { e }
                        } else {
                            kind_label()
                        }
                    })
                    .nowrap(true)
                    .truncate(true)
                    .flex_shrink(1.0)
                    .min_width(0.0),
                )
                .child(show(
                    move || !stopped.get(),
                    move || {
                        let l = count_l.clone();
                        div()
                            .display(Display::Flex)
                            .gap(6.0)
                            .flex_shrink(0.0)
                            .child(gui::text("\u{b7}").aria_hidden(true))
                            .child(text_bound(move || l.count(lines.get())).named("artifact-card-inline-lines"))
                    },
                ))
                .child(show(
                    move || {
                        !stopped.get()
                            && changes.with(|ch| ch.as_ref().is_some_and(|ch| ch.added > 0 || ch.removed > 0))
                    },
                    move || {
                        let l = changes_l.clone();
                        let counts = move || changes.get().map_or((0, 0), |ch| (ch.added, ch.removed));
                        div()
                            .named("artifact-card-inline-changes")
                            .display(Display::Flex)
                            .gap(4.0)
                            .flex_shrink(0.0)
                            .aria_label(move || {
                                let (a, r) = counts();
                                Some(
                                    l.changes
                                        .replace("{added}", &group_digits(wide(a)))
                                        .replace("{removed}", &group_digits(wide(r))),
                                )
                            })
                            .child(gui::text("\u{b7}").aria_hidden(true))
                            .child(
                                text_bound(move || format!("+{}", counts().0))
                                    .aria_hidden(true)
                                    .text_color(move || c.get().status.green.fg),
                            )
                            .child(
                                text_bound(move || format!("\u{2212}{}", counts().1))
                                    .aria_hidden(true)
                                    .text_color(move || c.get().status.red.fg),
                            )
                    },
                ));
            let words = div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || crate::read(&title))
                        .named("artifact-card-inline-title")
                        .text_size(13.0)
                        .font_weight(500)
                        .text_color(move || c.get().fg)
                        .nowrap(true)
                        .truncate(true),
                )
                .child(meta);
            // The switcher: one tab stop, Left and Right step; the arrows are for the pointer.
            let sw = Interaction::new();
            let arrow = move |name: &'static str, glyph: Icon, by: isize, words: String| {
                let a = Interaction::new();
                let can = move || {
                    let at = shown.get();
                    if by < 0 {
                        at > 0
                    } else {
                        at.saturating_add(1) < total.get()
                    }
                };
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
                    .on_click(move |_| step_by(by))
                    .child(icon(glyph))
            };
            let version_words = l.version.clone();
            let switcher = show(
                move || total.get() > 1,
                move || {
                    let words = version_words.clone();
                    div()
                        .named("artifact-card-inline-switcher")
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
                                step_by(-1);
                                true
                            } else if ev.is(NamedKey::ArrowRight) {
                                step_by(1);
                                true
                            } else {
                                false
                            }
                        })
                        .child(arrow(
                            "artifact-card-inline-previous",
                            Icon::ChevronLeft,
                            -1,
                            l.previous.clone(),
                        ))
                        .child(
                            text_bound(move || format!("{} / {}", shown.get().saturating_add(1), total.get()))
                                .aria_hidden(true)
                                .padding_x(4.0),
                        )
                        .child(arrow(
                            "artifact-card-inline-next",
                            Icon::ChevronRight,
                            1,
                            l.next.clone(),
                        ))
                },
            );
            let action = |name: &'static str, glyph: Icon, words: String| {
                let a = Interaction::new();
                let shown_words = words.clone();
                div()
                    .named(name)
                    .interaction(a)
                    .role(Role::Button)
                    .focusable()
                    .aria_label(words)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .height(28.0)
                    .padding_x(8.0)
                    .flex_shrink(0.0)
                    .radius(move || c.get().radius.sm)
                    .icon_size(14.0)
                    .text_size(13.0)
                    .font_weight(500)
                    .cursor(Cursor::Pointer)
                    .background(move || a.hovered().then(|| c.get().fill_hover))
                    .ring(move || a.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .child(icon(glyph).aria_hidden(true))
                    .child(
                        gui::text(shown_words)
                            .aria_hidden(true)
                            .display(move || if compact.get() { Display::None } else { Display::Block }),
                    )
            };
            let open_button = {
                let go = open_it.clone();
                action("artifact-card-inline-open", Icon::Svg(&PANEL), l.open.clone())
                    .aria_pressed(move || Some(if is_open.get() { Toggled::True } else { Toggled::False }))
                    .unavailable(move || off.get())
                    .text_color(move || {
                        let t = c.get();
                        if is_open.get() { t.fg } else { t.fg_muted }
                    })
                    .on_click(move |_| go())
            };
            let retry_button = {
                let f = on_retry.clone();
                action("artifact-card-inline-retry", Icon::RotateCcw, l.retry.clone())
                    .unavailable(move || off.get())
                    .text_color(move || c.get().fg_muted)
                    .on_click(move |_| {
                        if !off.get_untracked() {
                            call(f.as_ref(), ());
                        }
                    })
            };
            let has_retry = on_retry.is_some();
            let ready = l.ready;
            let announced = Signal::new(false);
            let _finish = gui::watch(
                move || state.get(),
                move |now, before| {
                    if *before == ArtifactStatus::Streaming && *now == ArtifactStatus::Done {
                        announced.set(true);
                    }
                },
            );
            let card = Interaction::new();
            let go = open_it;
            div()
                .named("artifact-card-inline")
                .interaction(card)
                .width(pct(100.0))
                .max_width(450.0)
                .min_width(0.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .padding(6.0)
                .padding_right(8.0)
                .radius(move || c.get().radius.lg)
                .border(1.0)
                .border_color(move || {
                    if is_open.get() {
                        c.get().border_strong
                    } else {
                        c.get().border
                    }
                })
                .background(move || {
                    let t = c.get();
                    if card.hovered() && !off.get() {
                        t.bg_subtle
                    } else {
                        t.card
                    }
                })
                .opacity(move || if off.get() { 0.5 } else { 1.0 })
                .cursor(move || (!off.get()).then_some(Cursor::Pointer))
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .on_measured(move |b| {
                    if (width.get_untracked() - b.width).abs() > 0.5 {
                        width.set(b.width);
                    }
                })
                .on_click(move |_| go())
                .child(map)
                .child(words)
                .child(switcher)
                .child(show(move || !(stopped.get() && has_retry), move || open_button.clone()))
                .child(show(move || stopped.get() && has_retry, move || retry_button.clone()))
                .child(announcer("artifact-card-inline-status", move || {
                    if announced.get() && !writing.get() {
                        ready.clone()
                    } else {
                        String::new()
                    }
                }))
        })
        .into_element()
    }
}
