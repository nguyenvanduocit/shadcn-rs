//! Artifact: the card that stands for an artifact in a message. While it is written it says Writing with a live
//! line count; done, it says its type (and `v2` from the second version on); stopped, it says why in red beside the
//! glyph, so colour is never the only sign. The minimap draws the first lines of `content`, so the reader sees the
//! shape of the code before opening it; an image shows its thumbnail.
//!
//! The card is one button whose expanded state is whether the panel shows it; its name is the title and the
//! summary line. Enter and Space open or close it. Finishing is announced once in a polite live region, never per
//! line. The status glyph swaps in 150 ms; Open and Close share one footprint and crossfade; a press scales the card
//! to 0.99 and hover changes only its shadow.
//!
//! The minimap, the kind's glyph and label, and the status glyph are shared with the inline artifact card
//! (`chatcn::conversation::artifact_card_inline`).

use gui::component::once::{self, UseModel};
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Icon, ImageSource, Model, Role, Signal, SvgIcon, div, icon, text_bound,
};

use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::workspace::parts::{announcer, group_digits};

pub(crate) static CODE: SvgIcon = SvgIcon::new(
    "lucide/code",
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="16 18 22 12 16 6"/><polyline points="8 6 2 12 8 18"/></svg>"#,
);
pub(crate) static PANEL: SvgIcon = SvgIcon::new(
    "lucide/panel-right",
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M15 3v18"/></svg>"#,
);

/// Rows in the minimap.
pub(crate) const MAP_ROWS: usize = 12;
/// The minimap's inner width, px.
const MAP_WIDTH: f32 = 28.0;

/// What an artifact is.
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
    /// Its glyph.
    #[must_use]
    pub fn glyph(self) -> Icon {
        match self {
            Self::Code => Icon::Svg(&CODE),
            Self::Document => Icon::FileText,
            Self::Html => Icon::Globe,
            Self::Image => Icon::Image,
        }
    }

    /// Its label when the caller gives none.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Code => "Code",
            Self::Document => "Document",
            Self::Html => "HTML",
            Self::Image => "Image",
        }
    }
}

/// Where an artifact's writing is.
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

/// How a minimap row is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowTone {
    /// A line.
    Plain,
    /// A line the version added (green).
    New,
    /// The line being written (ink).
    Live,
}

/// A minimap row: its start and width in px and its tone, or `None` when it is empty.
pub(crate) type MapRow = Option<(f32, f32, RowTone)>;

/// The minimap rows of `content`: the first lines one per row, or with `spread` every line, a row covering its share.
/// A line marked in `new_lines` is green; with `live`, the last line written is ink.
pub(crate) fn map_rows(content: &str, new_lines: &[bool], spread: bool, live: bool) -> Vec<MapRow> {
    let lines: Vec<&str> = content.lines().collect();
    let n = lines.len();
    (0..MAP_ROWS)
        .map(|r| {
            if n == 0 {
                return None;
            }
            let (from, to) = if !spread || n <= MAP_ROWS {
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
            let tone = if live && to >= n {
                RowTone::Live
            } else if (from..to.min(n)).any(|i| new_lines.get(i).copied().unwrap_or(false)) {
                RowTone::New
            } else {
                RowTone::Plain
            };
            Some((start, width, tone))
        })
        .collect()
}

/// The minimap's rows, each bound (an artifact being written grows in place). `name` names it.
pub(crate) fn minimap(c: ChatcnHandle, name: &'static str, map: Computed<Vec<MapRow>>) -> Div {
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
                    match row().map(|s| s.2) {
                        Some(RowTone::New) => t.status.green.fg,
                        Some(RowTone::Live) => t.fg,
                        _ => t.fg_faint,
                    }
                }),
        );
    }
    rows.named(name).aria_hidden(true).animation(motion::swap_in(0.96))
}

/// The box the minimap sits in.
pub(crate) fn map_box(c: ChatcnHandle) -> Div {
    div()
        .width(42.0)
        .height(48.0)
        .flex_shrink(0.0)
        .radius(move || c.get().radius.md)
        .overflow(Overflow::Hidden)
        .background(move || c.get().bg_subtle)
        .border(1.0)
        .border_color(move || c.get().border)
}

/// The status glyph: a spinner while `writing`, a red cross when `stopped`, else the kind's glyph; it swaps in
/// 150 ms. `name` names the spinner.
pub(crate) fn status_glyph(
    c: ChatcnHandle,
    writing_name: &'static str,
    state: impl Fn() -> (bool, bool, ArtifactKind) + 'static,
) -> Element {
    dynamic_view(state, move |&(w, s, kind)| {
        let el = if w {
            div().child(shadcn::spinner().size(12.0).named(writing_name))
        } else if s {
            div().child(icon(Icon::CircleX).text_color(move || c.get().status.red.fg))
        } else {
            div().child(icon(kind.glyph()))
        };
        el.display(Display::Flex)
            .aria_hidden(true)
            .animation(motion::swap_in(0.9))
    })
    .into_element()
}

/// Every string the card says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ArtifactLabels {
    /// "Open".
    pub open: String,
    /// "Close".
    pub close: String,
    /// "Writing…".
    pub writing: String,
    /// "Stopped before it finished": the error line when the caller gives none.
    pub stopped: String,
    /// "{title} is ready".
    pub ready: String,
    /// "line".
    pub line: String,
    /// "lines".
    pub lines: String,
}

impl Default for ArtifactLabels {
    fn default() -> Self {
        Self {
            open: "Open".to_owned(),
            close: "Close".to_owned(),
            writing: "Writing\u{2026}".to_owned(),
            stopped: "Stopped before it finished".to_owned(),
            ready: "{title} is ready".to_owned(),
            line: "line".to_owned(),
            lines: "lines".to_owned(),
        }
    }
}

impl ArtifactLabels {
    setters!(
        open: String,
        close: String,
        writing: String,
        stopped: String,
        ready: String,
        line: String,
        lines: String,
    );

    /// "12 lines".
    pub(crate) fn count(&self, n: usize) -> String {
        let unit = if n == 1 { &self.line } else { &self.lines };
        format!("{} {unit}", group_digits(n))
    }
}

/// An artifact card being built.
#[must_use = "an artifact card does nothing until it is placed"]
pub struct Artifact {
    title: Value<String>,
    kind: Value<ArtifactKind>,
    label: Option<Value<String>>,
    version: Value<Option<u32>>,
    status: Value<ArtifactStatus>,
    content: Value<String>,
    line_count: Value<Option<usize>>,
    image: Value<Option<ImageSource>>,
    error_text: Value<String>,
    open: Bind<bool>,
    labels: ArtifactLabels,
}

/// A card for the artifact `title`.
pub fn artifact<M>(title: impl IntoValue<String, M>) -> Artifact {
    Artifact {
        title: title.into_value(),
        kind: Value::Fixed(ArtifactKind::Code),
        label: None,
        version: Value::Fixed(None),
        status: Value::Fixed(ArtifactStatus::Done),
        content: Value::Fixed(String::new()),
        line_count: Value::Fixed(None),
        image: Value::Fixed(None),
        error_text: Value::Fixed(String::new()),
        open: Bind::default_value(false),
        labels: ArtifactLabels::default(),
    }
}

impl Artifact {
    /// What it is: picks the glyph and the default label (code by default).
    pub fn kind<M>(mut self, kind: impl IntoValue<ArtifactKind, M>) -> Self {
        self.kind = kind.into_value();
        self
    }

    /// The type label, "React component"; the kind's name by default.
    pub fn label<M>(mut self, label: impl IntoValue<String, M>) -> Self {
        self.label = Some(label.into_value());
        self
    }

    /// Its version number: shown as `v2` from the second on.
    pub fn version<M>(mut self, version: impl IntoValue<Option<u32>, M>) -> Self {
        self.version = version.into_value();
        self
    }

    /// Where its writing is.
    pub fn status<M>(mut self, status: impl IntoValue<ArtifactStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Its source so far: the line count and the minimap come from it.
    pub fn content<M>(mut self, content: impl IntoValue<String, M>) -> Self {
        self.content = content.into_value();
        self
    }

    /// The line count to show instead of counting `content`.
    pub fn line_count<M>(mut self, n: impl IntoValue<Option<usize>, M>) -> Self {
        self.line_count = n.into_value();
        self
    }

    /// The thumbnail of an image artifact.
    pub fn image<M>(mut self, image: impl IntoValue<Option<ImageSource>, M>) -> Self {
        self.image = image.into_value();
        self
    }

    /// Why it stopped, shown when the status is [`ArtifactStatus::Error`].
    pub fn error_text<M>(mut self, text: impl IntoValue<String, M>) -> Self {
        self.error_text = text.into_value();
        self
    }

    /// Whether the panel shows it is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// Whether the panel shows it is the caller's: a press only calls [`Self::on_open_change`].
    pub fn open_of<M>(mut self, open: impl IntoValue<bool, M>) -> Self {
        self.open = self.open.with_value(open);
        self
    }

    /// Whether it starts open, kept by the card.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every open and close.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: ArtifactLabels) -> Self {
        self.labels = labels;
        self
    }
}

impl IntoElement for Artifact {
    fn into_element(self) -> Element {
        let Self {
            title,
            kind,
            label,
            version,
            status,
            content,
            line_count,
            image,
            error_text,
            open,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let is_open: UseModel<bool> = once::use_model(open.clone());
            let opened = Computed::new(move || is_open.get().unwrap_or(false));
            let k = kind.clone();
            let kind = Computed::new(move || crate::read(&k));
            let st = status.clone();
            let state = Computed::new(move || crate::read(&st));
            let writing = Computed::new(move || state.get() == ArtifactStatus::Streaming);
            let stopped = Computed::new(move || state.get() == ArtifactStatus::Error);
            let ct = content.clone();
            let text = Computed::new(move || crate::read(&ct));
            let lc = line_count.clone();
            let lines = Computed::new(move || crate::read(&lc).unwrap_or_else(|| text.with(|t| t.lines().count())));
            let ver = version.clone();
            let shown_version = Computed::new(move || crate::read(&ver).filter(|v| *v >= 2));
            let im = image.clone();
            let picture = Computed::new(move || crate::read(&im));
            let lb = label.clone();
            let type_label = Computed::new(move || match &lb {
                Some(v) => crate::read(v),
                None => kind.get().label().to_owned(),
            });
            let rows = Computed::new(move || text.with(|t| map_rows(t, &[], false, writing.get())));
            let l = labels.clone();
            let et = error_text.clone();
            // The line under the title, as shown and as heard.
            let summary = Computed::new(move || {
                if stopped.get() {
                    let e = crate::read(&et);
                    return if e.is_empty() { l.stopped.clone() } else { e };
                }
                let mut parts = vec![if writing.get() {
                    l.writing.clone()
                } else {
                    type_label.get()
                }];
                if let Some(v) = shown_version.get().filter(|_| !writing.get()) {
                    parts.push(format!("v{v}"));
                }
                let n = lines.get();
                if n > 0 {
                    parts.push(l.count(n));
                }
                parts.join(" \u{b7} ")
            });
            let ready_words = labels.ready.clone();
            let t2 = title.clone();
            let announced = Signal::new(false);
            let _finish = gui::watch(
                move || state.get(),
                move |now, before| {
                    if *before == ArtifactStatus::Streaming && *now == ArtifactStatus::Done {
                        announced.set(true);
                    }
                },
            );
            let map = map_box(c).child(dynamic_view(
                move || picture.get().is_some() || kind.get() == ArtifactKind::Image,
                move |is_picture| {
                    if *is_picture {
                        div()
                            .size(pct(100.0))
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .icon_size(16.0)
                            .text_color(move || c.get().fg_subtle)
                            .child(show(
                                move || picture.get().is_some(),
                                move || {
                                    div().position(Position::Absolute).inset(0.0).child(dynamic_view(
                                        // Keyed on the picture itself (pictures compare by identity).
                                        move || crate::workspace::parts::Picture(picture.get()),
                                        move |p| match &p.0 {
                                            Some(p) => gui::image(p.clone()).size(pct(100.0)).into_element(),
                                            None => div().into_element(),
                                        },
                                    ))
                                },
                            ))
                            .child(show(move || picture.get().is_none(), || icon(Icon::Image)))
                            .named("artifact-thumbnail")
                    } else {
                        minimap(c, "artifact-minimap", rows)
                    }
                },
            ));
            let meta = div()
                .named("artifact-meta")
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
                .child(status_glyph(c, "artifact-writing", move || {
                    (writing.get(), stopped.get(), kind.get())
                }))
                .child(
                    text_bound(move || summary.get())
                        .named("artifact-summary")
                        .aria_hidden(true)
                        .nowrap(true)
                        .truncate(true)
                        .min_width(0.0),
                );
            let words = div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || crate::read(&title))
                        .named("artifact-title")
                        .aria_hidden(true)
                        .text_size(13.0)
                        .font_weight(500)
                        .text_color(move || c.get().fg)
                        .nowrap(true)
                        .truncate(true),
                )
                .child(meta);
            // Open and Close in one footprint: both laid out, one shown.
            let face = |name: &'static str, glyph: Icon, word: String, on: bool| {
                div()
                    .named(name)
                    .grid_row_start(1)
                    .grid_column_start(1)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::End)
                    .gap(6.0)
                    .opacity(move || if opened.get() == on { 1.0 } else { 0.0 })
                    .transition(Properties::OPACITY)
                    .duration_ms(motion::FAST * 1000.0)
                    .child(icon(glyph))
                    .child(gui::text(word))
            };
            let action = div()
                .display(Display::Grid)
                .flex_shrink(0.0)
                .padding_x(8.0)
                .height(28.0)
                .align_items(Align::Center)
                .aria_hidden(true)
                .icon_size(14.0)
                .text_size(13.0)
                .font_weight(500)
                .text_color(move || if opened.get() { c.get().fg } else { c.get().fg_muted })
                .child(face("artifact-open", Icon::Svg(&PANEL), labels.open.clone(), false))
                .child(face("artifact-close", Icon::X, labels.close, true));
            let card = Interaction::new();
            let name_title = t2.clone();
            let toggle = move || is_open.set(!opened.get_untracked());
            let status = announcer("artifact-status", move || {
                if announced.get() && !writing.get() {
                    ready_words.replace("{title}", &crate::read(&t2))
                } else {
                    String::new()
                }
            });
            // The map and the action at their size, the words in what is left; the status takes no space.
            let el = gui::row(|r| {
                r.hug(map);
                r.fill(1.0, words);
                r.hug(action);
                r.overlay(gui::layout::engine::typed::Anchor::FILL, status);
            })
            .named("artifact")
            .interaction(card)
            .role(Role::Button)
            .focusable()
            .aria_expanded(move || Some(opened.get()))
            .aria_label(move || Some(format!("{}, {}", crate::read(&name_title), summary.get())))
            .width(pct(100.0))
            .max_width(420.0)
            .min_width(0.0)
            .align_items(Align::Center)
            .gap(10.0)
            .padding(6.0)
            .padding_right(8.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || {
                if opened.get() {
                    c.get().border_strong
                } else {
                    c.get().border
                }
            })
            .background(move || c.get().card)
            .shadow(move || {
                if card.hovered() {
                    c.shadcn().shadow(shadcn::theme::ShadowStep::Sm)
                } else {
                    gui::Shadows::new()
                }
            })
            .cursor(Cursor::Pointer)
            .ring(move || card.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| toggle());
            motion::pressable(el, card, 0.99)
        })
        .into_element()
    }
}
