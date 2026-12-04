//! Artifact panel: the side panel an artifact opens in. Its header holds the title and type, Copy, Download, full
//! screen and Close, the Code and Preview tabs with the writing status beside them, and the version switcher
//! ([`crate::workspace::artifact_versions`], off while the artifact is written).
//!
//! While `streaming` the panel shows the code, follows its end and turns Download off; when writing finishes it
//! switches to the preview by itself, unless the reader picked a view (or the caller controls it). The code view is
//! a plain monochrome view with line numbers in a focusable scroll region; `render_code` replaces it (with
//! `chatcn::content::code_block` to highlight). The preview is the caller's (`preview`): `gui` has no web engine, so
//! an HTML or JSX artifact previews through what the caller renders from the content (a
//! [`crate::workspace::jsx_preview`], a view of its own); a document previews as markdown, an image as the picture
//! given. While an HTML artifact streams, the preview keeps the last complete content instead of re-rendering on
//! every token. A runtime error shows in a bar under the preview with Fix error.
//!
//! The panel is a labelled region; Code and Preview are tabs controlling the body, switched by Left and Right
//! without animation (a click slides the pill over 200 ms). The writing status is a polite live region next to them.
//! Escape leaves full screen first, then closes the panel.
//!
//! [`artifact_layout`] puts the panel beside the conversation on a [`crate::workspace::resizable_group`], 45 % by
//! default with a 360 px minimum and the conversation kept at 320 px or more; below 768 px (or `layout` sheet) it
//! is a bottom sheet (shadcn's drawer: modal, focus trapped and restored, dragged down to dismiss) sliding up over
//! 500 ms on the drawer curve. The panel enters from 16 px to the side with opacity over 280 ms and leaves in 200 ms;
//! reduced motion keeps the fades only.

use std::rc::Rc;

use gui::component::once::{self, UseModel};
use gui::component::{each, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Animation, Bind, Callback, Computed, Div, Element, Icon, ImageSource, KeyEvent, Model, NamedKey, Role,
    ScrollHandle, Signal, Toggled, div, icon, text, text_bound,
};

use crate::hooks::{Copier, use_copy};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::workspace::glyphs;
use crate::workspace::parts::{call, icon_button};
use crate::workspace::resizable::{Size, resizable_group, resizable_handle, resizable_panel};
use crate::workspace::{ArtifactKind, ArtifactVersion, artifact_versions};

/// What the panel's body shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ArtifactView {
    /// The source.
    #[default]
    Code,
    /// What it renders as.
    Preview,
}

/// What a custom preview or code view is given: the content and whether it is still written, both read in
/// bindings, and the settled content (the last complete one while it streams).
#[derive(Clone)]
#[non_exhaustive]
pub struct ArtifactSource {
    /// The content so far.
    pub content: Value<String>,
    /// The content as of the last time writing finished: what an HTML preview shows while it streams.
    pub settled: Value<String>,
    /// Whether more may arrive.
    pub streaming: Value<bool>,
    /// The language, for a code view.
    pub language: Value<String>,
}

type Render = Rc<dyn Fn(ArtifactSource) -> Element>;

/// Every string the panel says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ArtifactPanelLabels {
    /// "Code".
    pub code: String,
    /// "Preview".
    pub preview: String,
    /// "Writing…".
    pub writing: String,
    /// "Copy".
    pub copy: String,
    /// "Copied".
    pub copied: String,
    /// "Download".
    pub download: String,
    /// "Full screen".
    pub fullscreen: String,
    /// "Exit full screen".
    pub exit_fullscreen: String,
    /// "Close".
    pub close: String,
    /// "Fix error".
    pub fix_error: String,
    /// "Nothing to preview".
    pub no_preview: String,
    /// "{language} code": the code region's name.
    pub code_region: String,
}

impl Default for ArtifactPanelLabels {
    fn default() -> Self {
        Self {
            code: "Code".to_owned(),
            preview: "Preview".to_owned(),
            writing: "Writing\u{2026}".to_owned(),
            copy: "Copy".to_owned(),
            copied: "Copied".to_owned(),
            download: "Download".to_owned(),
            fullscreen: "Full screen".to_owned(),
            exit_fullscreen: "Exit full screen".to_owned(),
            close: "Close".to_owned(),
            fix_error: "Fix error".to_owned(),
            no_preview: "Nothing to preview".to_owned(),
            code_region: "{language} code".to_owned(),
        }
    }
}

impl ArtifactPanelLabels {
    setters!(
        code: String,
        preview: String,
        writing: String,
        copy: String,
        copied: String,
        download: String,
        fullscreen: String,
        exit_fullscreen: String,
        close: String,
        fix_error: String,
        no_preview: String,
        code_region: String,
    );
}

/// An artifact panel being built.
#[must_use = "an artifact panel does nothing until it is placed"]
pub struct ArtifactPanel {
    title: Value<String>,
    label: Value<Option<String>>,
    kind: Value<ArtifactKind>,
    content: Value<String>,
    language: Value<String>,
    filename: Value<Option<String>>,
    streaming: Value<bool>,
    versions: Value<Vec<ArtifactVersion>>,
    version: Bind<String>,
    view: Bind<ArtifactView>,
    /// Whether the panel picks the view itself (code while written, then the preview): only when the caller gave
    /// neither a view nor a first one.
    auto_view: bool,
    preview: Option<Render>,
    image: Value<Option<ImageSource>>,
    preview_error: Value<Option<String>>,
    on_fix_error: Option<Callback<String>>,
    render_code: Option<Render>,
    actions: Option<Rc<dyn Fn() -> Element>>,
    on_close: Option<Callback<()>>,
    on_download: Option<Callback<(String, String)>>,
    fullscreen: Bind<bool>,
    labels: ArtifactPanelLabels,
}

/// A panel for the artifact `title` holding `content`.
pub fn artifact_panel<M, N>(title: impl IntoValue<String, M>, content: impl IntoValue<String, N>) -> ArtifactPanel {
    ArtifactPanel {
        title: title.into_value(),
        label: Value::Fixed(None),
        kind: Value::Fixed(ArtifactKind::Code),
        content: content.into_value(),
        language: Value::Fixed(String::new()),
        filename: Value::Fixed(None),
        streaming: Value::Fixed(false),
        versions: Value::Fixed(Vec::new()),
        version: Bind::default_value(String::new()),
        view: Bind::default_value(ArtifactView::Preview),
        auto_view: true,
        preview: None,
        image: Value::Fixed(None),
        preview_error: Value::Fixed(None),
        on_fix_error: None,
        render_code: None,
        actions: None,
        on_close: None,
        on_download: None,
        fullscreen: Bind::default_value(false),
        labels: ArtifactPanelLabels::default(),
    }
}

impl ArtifactPanel {
    /// The type label beside the title ("React component").
    pub fn label<M>(mut self, label: impl IntoValue<Option<String>, M>) -> Self {
        self.label = label.into_value();
        self
    }

    /// What it is: a document previews as markdown, an image as [`Self::image`].
    pub fn kind<M>(mut self, kind: impl IntoValue<ArtifactKind, M>) -> Self {
        self.kind = kind.into_value();
        self
    }

    /// Its language (`tsx`): the code region's name and the download's extension.
    pub fn language<M>(mut self, language: impl IntoValue<String, M>) -> Self {
        self.language = language.into_value();
        self
    }

    /// The download's file name.
    pub fn filename<M>(mut self, name: impl IntoValue<Option<String>, M>) -> Self {
        self.filename = name.into_value();
        self
    }

    /// Whether it is still written: caret, follow mode, Writing, no Download.
    pub fn streaming<M>(mut self, on: impl IntoValue<bool, M>) -> Self {
        self.streaming = on.into_value();
        self
    }

    /// Its versions, oldest first: the header gets a version switcher.
    pub fn versions<M>(mut self, versions: impl IntoValue<Vec<ArtifactVersion>, M>) -> Self {
        self.versions = versions.into_value();
        self
    }

    /// The version shown, by id, is the caller's both ways.
    pub fn version(mut self, id: impl Into<Model<String>>) -> Self {
        self.version = self.version.with_model(id);
        self
    }

    /// Hears the reader pick a version.
    pub fn on_version_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.version = self.version.on_change(f);
        self
    }

    /// The view is the caller's, both ways: no switch happens by itself.
    pub fn view(mut self, view: impl Into<Model<ArtifactView>>) -> Self {
        self.view = self.view.with_model(view);
        self.auto_view = false;
        self
    }

    /// The view first shown, kept by the panel: it holds until the reader picks another (no switch by itself).
    /// Without it the panel shows the code while it is written and the preview after.
    pub fn default_view(mut self, view: ArtifactView) -> Self {
        self.view = self.view.with_default(view);
        self.auto_view = false;
        self
    }

    /// Hears every view change.
    pub fn on_view_change(mut self, f: impl Into<Callback<ArtifactView>>) -> Self {
        self.view = self.view.on_change(f);
        self
    }

    /// What the preview shows, built from the content (a JSX preview, a view the app renders).
    pub fn preview<E: IntoElement>(mut self, f: impl Fn(ArtifactSource) -> E + 'static) -> Self {
        self.preview = Some(Rc::new(move |ctx| f(ctx).into_element()));
        self
    }

    /// The picture an image artifact previews as.
    pub fn image<M>(mut self, image: impl IntoValue<Option<ImageSource>, M>) -> Self {
        self.image = image.into_value();
        self
    }

    /// A runtime error of the preview, shown in a bar under it.
    pub fn preview_error<M>(mut self, error: impl IntoValue<Option<String>, M>) -> Self {
        self.preview_error = error.into_value();
        self
    }

    /// Shows Fix error on the error bar; hears the error.
    pub fn on_fix_error(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_fix_error = Some(Callback::new(f));
        self
    }

    /// Replaces the code view.
    pub fn render_code<E: IntoElement>(mut self, f: impl Fn(ArtifactSource) -> E + 'static) -> Self {
        self.render_code = Some(Rc::new(move |ctx| f(ctx).into_element()));
        self
    }

    /// Extra header actions, before Copy (use [`artifact_panel_action`]).
    pub fn actions<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || f().into_element()));
        self
    }

    /// Shows Close; Escape calls it too once out of full screen.
    pub fn on_close(mut self, f: impl Fn() + 'static) -> Self {
        self.on_close = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows Download; hears the file name and the content (`gui` writes no files: the app saves them).
    pub fn on_download(mut self, f: impl Fn((String, String)) + 'static) -> Self {
        self.on_download = Some(Callback::new(f));
        self
    }

    /// Full screen is the caller's, both ways.
    pub fn fullscreen(mut self, on: impl Into<Model<bool>>) -> Self {
        self.fullscreen = self.fullscreen.with_model(on);
        self
    }

    /// Starts in full screen, kept by the panel.
    pub fn default_fullscreen(mut self, on: bool) -> Self {
        self.fullscreen = self.fullscreen.with_default(on);
        self
    }

    /// Hears full screen turn on and off.
    pub fn on_fullscreen_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.fullscreen = self.fullscreen.on_change(f);
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: ArtifactPanelLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// A header action for [`ArtifactPanel::actions`]: a quiet 28 px icon button named `label`.
pub fn artifact_panel_action(label: impl Into<String>, glyph: Icon, on_press: impl Fn() + 'static) -> Div {
    let c = use_chatcn();
    let label = label.into();
    icon_button(c, "artifact-panel-action", 28.0, move || label.clone())
        .on_click(move |_| on_press())
        .child(icon(glyph))
}

/// The file name a download gets: the caller's, else the title made safe with the language's extension.
#[must_use]
pub fn download_name(title: &str, filename: Option<&str>, language: &str) -> String {
    if let Some(f) = filename.filter(|f| !f.is_empty()) {
        return f.to_owned();
    }
    let stem: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let stem = if stem.is_empty() { "artifact".to_owned() } else { stem };
    let ext = match language.to_lowercase().as_str() {
        "" | "text" | "plain" => "txt".to_owned(),
        "markdown" => "md".to_owned(),
        "typescript" => "ts".to_owned(),
        "javascript" => "js".to_owned(),
        "python" => "py".to_owned(),
        "rust" => "rs".to_owned(),
        other => other.to_owned(),
    };
    format!("{stem}.{ext}")
}

/// The plain code view: line numbers and the lines, mono and monochrome, in a focusable scroll region that follows
/// the end while `streaming`.
fn plain_code(c: ChatcnHandle, ctx: &ArtifactSource, labels: &ArtifactPanelLabels) -> Element {
    let content = ctx.content.clone();
    let lines = Computed::new(move || {
        crate::read(&content)
            .split('\n')
            .map(str::to_owned)
            .collect::<Vec<String>>()
    });
    let count = Computed::new(move || lines.with(Vec::len));
    let st = ctx.streaming.clone();
    let streaming = Computed::new(move || crate::read(&st));
    let scroll = ScrollHandle::new();
    follow(scroll, move || streaming.get());
    let lang = ctx.language.clone();
    let region = labels.code_region.clone();
    let gutter = Computed::new(move || count.get().to_string().len().max(2));
    div()
        .named("artifact-panel-code")
        .role(Role::ScrollView)
        .aria_label(move || {
            let l = crate::content::language_name(&crate::read(&lang));
            Some(region.replace("{language}", &l))
        })
        .focusable()
        .track_scroll(&scroll)
        .flex_grow(1.0)
        .min_height(0.0)
        .overflow(Overflow::Scroll)
        .padding_y(12.0)
        .font_family(move || c.mono())
        .text_size(12.5)
        .line_height(LineHeight::Px(20.0))
        .direction(Direction::Ltr)
        .text_color(move || c.get().fg)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(each(
                    move || (0..count.get()).collect::<Vec<usize>>(),
                    |i| *i,
                    move |row| {
                        let i = row.key();
                        let last = move || i.saturating_add(1) == count.get();
                        div()
                            .display(Display::Flex)
                            .padding_x(16.0)
                            .child(
                                text(format!("{}", i.saturating_add(1)))
                                    .aria_hidden(true)
                                    .tabular_nums(true)
                                    .flex_shrink(0.0)
                                    .min_width(move || {
                                        gui::px(f32::from(u16::try_from(gutter.get()).unwrap_or(4)) * 8.0)
                                    })
                                    .margin_right(16.0)
                                    .text_align(TextAlign::End)
                                    .text_color(move || c.get().fg_faint),
                            )
                            .child(
                                text_bound(move || lines.with(|l| l.get(i).cloned().unwrap_or_default()))
                                    .nowrap(true)
                                    .min_width(0.0),
                            )
                            .child(show(
                                move || last() && streaming.get(),
                                move || {
                                    div()
                                        .named("artifact-panel-caret")
                                        .aria_hidden(true)
                                        .width(7.0)
                                        .height(15.0)
                                        .margin_top(2.5)
                                        .margin_left(1.0)
                                        .background(move || c.get().fg_muted)
                                        .animation(motion::blink())
                                },
                            ))
                    },
                )),
        )
        .into_element()
}

/// Keep `scroll` at its end while `streaming` and the reader has not scrolled up.
fn follow(scroll: ScrollHandle, streaming: impl Fn() -> bool + 'static) {
    let following = Signal::new(true);
    let last_max = Signal::new(0.0_f32);
    scroll.on_layout(move |l| {
        let max = l.max.1;
        let at_bottom = l.offset.1 >= max - 2.0;
        let grew = max > last_max.get_untracked() + 0.5;
        last_max.set(max);
        if !grew {
            following.set(at_bottom);
            return false;
        }
        if following.get_untracked() && gui::untrack(&streaming) && !at_bottom {
            scroll.scroll_to((0.0, f32::MAX));
            return true;
        }
        false
    });
}

/// The Code and Preview tabs: a pill that slides 200 ms under a click and jumps under a key.
fn view_tabs(
    c: ChatcnHandle,
    shown: Computed<ArtifactView>,
    has_preview: Computed<bool>,
    pick: impl Fn(ArtifactView, bool) + Clone + 'static,
    labels: &ArtifactPanelLabels,
) -> Div {
    let slide = Signal::new(false);
    let widths: Signal<(f32, f32)> = Signal::new((0.0, 0.0));
    let keys = pick.clone();
    let go_tab = pick;
    let tab = move |view: ArtifactView, name: &'static str, word: String| {
        let i = Interaction::new();
        let go = go_tab.clone();
        div()
            .named(name)
            .interaction(i)
            .role(Role::Tab)
            .focusable()
            .aria_selected(move || Some(shown.get() == view))
            .aria_label(word.clone())
            .position(Position::Relative)
            .display(Display::Flex)
            .align_items(Align::Center)
            .height(26.0)
            .padding_x(12.0)
            .radius(move || c.get().radius.sm)
            .text_size(12.0)
            .font_weight(500)
            .cursor(Cursor::Pointer)
            .text_color(move || {
                let t = c.get();
                if shown.get() == view || i.hovered() {
                    t.fg
                } else {
                    t.fg_muted
                }
            })
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_measured(move |b| {
                let w = b.width;
                widths.update(|ws| match view {
                    ArtifactView::Code if (ws.0 - w).abs() > 0.5 => ws.0 = w,
                    ArtifactView::Preview if (ws.1 - w).abs() > 0.5 => ws.1 = w,
                    _ => {}
                });
            })
            .on_click(move |_| {
                slide.set(true);
                go(view, true);
            })
            .child(text(word).aria_hidden(true))
    };
    let pill = div()
        .named("artifact-panel-pill")
        .position(Position::Absolute)
        .pass_through()
        .top(2.0)
        .height(26.0)
        .left(move || {
            let (code, _) = widths.get();
            2.0 + if shown.get() == ArtifactView::Preview {
                code
            } else {
                0.0
            }
        })
        .width(move || {
            let (code, preview) = widths.get();
            if shown.get() == ArtifactView::Preview {
                preview
            } else {
                code
            }
        })
        .radius(move || c.get().radius.sm)
        .background(move || c.get().card)
        .border(1.0)
        .border_color(move || c.get().border)
        .transition(Properties::INSET | Properties::WIDTH)
        .duration_ms(move || {
            if slide.get() && !motion::reduced() {
                motion::DISCLOSE * 1000.0
            } else {
                0.0
            }
        })
        .ease(motion::EASE_IN_OUT);
    div()
        .named("artifact-panel-tabs")
        .role(Role::TabList)
        .position(Position::Relative)
        .display(Display::Flex)
        .padding(2.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .on_key_down(move |ev: &KeyEvent| {
            let to = if ev.is(NamedKey::ArrowLeft) {
                ArtifactView::Code
            } else if ev.is(NamedKey::ArrowRight) {
                ArtifactView::Preview
            } else {
                return false;
            };
            if to == ArtifactView::Preview && !has_preview.get_untracked() {
                return true;
            }
            slide.set(false);
            keys(to, true);
            true
        })
        .child(pill)
        .child(tab(ArtifactView::Code, "artifact-panel-tab-code", labels.code.clone()))
        .child(show(move || has_preview.get(), {
            let word = labels.preview.clone();
            let tab = tab.clone();
            move || tab(ArtifactView::Preview, "artifact-panel-tab-preview", word.clone())
        }))
}

impl IntoElement for ArtifactPanel {
    #[expect(
        clippy::too_many_lines,
        reason = "one panel's setup: its state, header and body in order"
    )]
    fn into_element(self) -> Element {
        let Self {
            title,
            label,
            kind,
            content,
            language,
            filename,
            streaming,
            versions,
            version,
            view,
            auto_view,
            preview,
            image,
            preview_error,
            on_fix_error,
            render_code,
            actions,
            on_close,
            on_download,
            fullscreen,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let k = kind.clone();
            let kind = Computed::new(move || crate::read(&k));
            let st = streaming.clone();
            let writing = Computed::new(move || crate::read(&st));
            let ct = content.clone();
            let text_now = Computed::new(move || crate::read(&ct));
            let im = image.clone();
            let picture = Computed::new(move || crate::read(&im));
            // Whether there is a picture, written only when that flips: the body's key reads it, and a new picture
            // must reach the image without the key's sources changing under an equal key (that stalls the branch,
            // the engine issue CHATCN-B12 filed).
            let pictured = Signal::new(gui::untrack(|| picture.with(Option::is_some)));
            let _pictured = gui::watch(
                move || picture.with(Option::is_some),
                move |now, _| {
                    if pictured.get_untracked() != *now {
                        pictured.set(*now);
                    }
                },
            );
            let custom = preview.is_some();
            let has_preview = Computed::new(move || match kind.get() {
                ArtifactKind::Document => true,
                ArtifactKind::Image => custom || pictured.get(),
                ArtifactKind::Code | ArtifactKind::Html => custom,
            });
            // The content as of the last time writing finished.
            let settled = Signal::new(gui::untrack(
                || if writing.get() { String::new() } else { text_now.get() },
            ));
            let _settle = gui::watch(
                move || (writing.get(), (!writing.get()).then(|| text_now.get())),
                move |(w, t), _| {
                    if !*w && let Some(t) = t {
                        settled.set(t.clone());
                    }
                },
            );
            // The view: the caller's, or the panel's own with its automatic switches.
            let first = if gui::untrack(|| writing.get()) {
                ArtifactView::Code
            } else {
                ArtifactView::Preview
            };
            let view = if auto_view {
                view.clone().with_default(first)
            } else {
                view.clone()
            };
            let chosen: UseModel<ArtifactView> = once::use_model(view);
            let picked_by_reader = Signal::new(false);
            let shown = Computed::new(move || {
                let v = chosen.get().unwrap_or_default();
                if v == ArtifactView::Preview && !has_preview.get() {
                    ArtifactView::Code
                } else {
                    v
                }
            });
            let _auto = gui::watch(
                move || writing.get(),
                move |now, before| {
                    if !auto_view || picked_by_reader.get_untracked() || now == before {
                        return;
                    }
                    // With nothing to preview the view stays the code: no write that changes nothing shown
                    // (such a write also stalls the body's branch, an engine issue filed by CHATCN-B12).
                    if !*now && !has_preview.get_untracked() {
                        return;
                    }
                    chosen.set(if *now {
                        ArtifactView::Code
                    } else {
                        ArtifactView::Preview
                    });
                },
            );
            let pick = move |v: ArtifactView, by_reader: bool| {
                if by_reader {
                    picked_by_reader.set(true);
                }
                chosen.set(v);
            };
            let full: UseModel<bool> = once::use_model(fullscreen.clone());
            let is_full = Computed::new(move || full.get().unwrap_or(false));
            let copier: Copier = use_copy();
            let l = labels.clone();
            let lang = language.clone();
            let ctx = ArtifactSource {
                content: Value::Bound(Rc::new(move || text_now.get())),
                settled: Value::Bound(Rc::new(move || {
                    if kind.get() == ArtifactKind::Html && writing.get() {
                        settled.get()
                    } else {
                        text_now.get()
                    }
                })),
                streaming: Value::Bound(Rc::new(move || writing.get())),
                language: lang,
            };
            // The header's first row.
            let lb = label.clone();
            let ttl = title.clone();
            let has_download = on_download.is_some();
            let has_close = on_close.is_some();
            let has_versions = {
                let v = versions.clone();
                Computed::new(move || crate::read(&v).len() > 1)
            };
            let copy_l = l.clone();
            let copy_button = icon_button(c, "artifact-panel-copy", 28.0, move || {
                if copier.copied() {
                    copy_l.copied.clone()
                } else {
                    copy_l.copy.clone()
                }
            })
            .on_click(move |_| copier.copy(text_now.get_untracked()))
            .child(gui::component::dynamic_view(
                move || copier.copied(),
                |done| {
                    div()
                        .display(Display::Flex)
                        .animation(motion::swap_in(0.9))
                        .child(icon(if *done { Icon::Check } else { Icon::Copy }))
                },
            ));
            let download = {
                let f = on_download.clone();
                let title_d = title.clone();
                let file_d = filename.clone();
                let lang_d = language.clone();
                let words = l.download.clone();
                show(
                    move || has_download,
                    move || {
                        let f = f.clone();
                        let (title_d, file_d, lang_d) = (title_d.clone(), file_d.clone(), lang_d.clone());
                        let words = words.clone();
                        icon_button(c, "artifact-panel-download", 28.0, move || words.clone())
                            .unavailable(move || writing.get())
                            .opacity(move || if writing.get() { 0.5 } else { 1.0 })
                            .on_click(move |_| {
                                if writing.get_untracked() {
                                    return;
                                }
                                let name = download_name(
                                    &crate::read(&title_d),
                                    crate::read(&file_d).as_deref(),
                                    &crate::read(&lang_d),
                                );
                                call(f.as_ref(), (name, text_now.get_untracked()));
                            })
                            .child(icon(Icon::Download))
                    },
                )
            };
            let full_l = l.clone();
            let full_button = icon_button(c, "artifact-panel-fullscreen", 28.0, move || {
                if is_full.get() {
                    full_l.exit_fullscreen.clone()
                } else {
                    full_l.fullscreen.clone()
                }
            })
            .aria_pressed(move || Some(if is_full.get() { Toggled::True } else { Toggled::False }))
            .on_click(move |_| full.set(!is_full.get_untracked()))
            .child(gui::component::dynamic_view(
                move || is_full.get(),
                |on| {
                    div()
                        .display(Display::Flex)
                        .child(icon(if *on { glyphs::minimize() } else { glyphs::maximize() }))
                },
            ));
            let close = {
                let f = on_close.clone();
                let words = l.close.clone();
                show(
                    move || has_close,
                    move || {
                        let f = f.clone();
                        let words = words.clone();
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .width(1.0)
                                    .height(16.0)
                                    .margin_x(4.0)
                                    .background(move || c.get().border),
                            )
                            .child(
                                icon_button(c, "artifact-panel-close", 28.0, move || words.clone())
                                    .on_click(move |_| call(f.as_ref(), ()))
                                    .child(icon(Icon::X)),
                            )
                    },
                )
            };
            let extra = actions.clone();
            let row1 = div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .min_width(0.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(
                            text_bound(move || crate::read(&ttl))
                                .named("artifact-panel-title")
                                .role(Role::Heading)
                                .text_size(14.0)
                                .font_weight(500)
                                .text_color(move || c.get().fg)
                                .nowrap(true)
                                .truncate(true)
                                .min_width(0.0),
                        )
                        .child(
                            text_bound(move || crate::read(&lb).unwrap_or_else(|| kind.get().label().to_owned()))
                                .named("artifact-panel-label")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle)
                                .nowrap(true)
                                .truncate(true)
                                .min_width(0.0),
                        ),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(2.0)
                        .flex_shrink(0.0)
                        .child(show(
                            {
                                let has = extra.is_some();
                                move || has
                            },
                            move || extra.as_ref().map_or_else(|| div().into_element(), |f| f()),
                        ))
                        .child(copy_button)
                        .child(download)
                        .child(full_button)
                        .child(close),
                );
            let writing_words = l.writing.clone();
            let vs = versions.clone();
            let vb = version.clone();
            let row2 = div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .min_width(0.0)
                .child(view_tabs(c, shown, has_preview, pick, &l))
                .child(
                    text_bound(move || {
                        if writing.get() {
                            writing_words.clone()
                        } else {
                            String::new()
                        }
                    })
                    .named("artifact-panel-writing")
                    .role(Role::Status)
                    .aria_live(gui::Live::Polite)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
                    .flex_grow(1.0)
                    .min_width(0.0),
                )
                .child(show(
                    move || has_versions.get(),
                    move || {
                        let vs = vs.clone();
                        artifact_versions(move || crate::read(&vs))
                            .dense(true)
                            .disabled(move || writing.get())
                            .bind(vb.clone())
                    },
                ));
            let header = div()
                .named("artifact-panel-header")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .padding_x(16.0)
                .padding_top(10.0)
                .padding_bottom(8.0)
                .flex_shrink(0.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(row1)
                .child(row2);
            // The body: the code, or the preview.
            let code_ctx = ctx.clone();
            let code_l = l.clone();
            let code_view = move || match &render_code {
                Some(f) => f(code_ctx.clone()),
                None => plain_code(c, &code_ctx, &code_l),
            };
            let no_preview = l.no_preview.clone();
            let preview_ctx = ctx;
            // The preview the panel builds itself depends on the kind, so the body's key carries it; a caller's
            // preview builds from the content alone, and a code view needs no rebuild when the kind changes.
            let custom_preview = preview.is_some();
            let preview_view = move |of: ArtifactKind| -> Element {
                match (&preview, of) {
                    (Some(f), _) => f(preview_ctx.clone()),
                    (None, ArtifactKind::Document) => crate::content::markdown(
                        crate::content::MarkdownProps::default()
                            .text(move || text_now.get())
                            .streaming(move || writing.get()),
                    ),
                    (None, ArtifactKind::Image) => gui::component::dynamic_view(
                        // Keyed on the picture itself (pictures compare by identity): a swapped image shows.
                        move || crate::workspace::parts::Picture(picture.get()),
                        move |p| match &p.0 {
                            Some(p) => gui::image(p.clone())
                                .named("artifact-panel-image")
                                .max_width(pct(100.0))
                                .into_element(),
                            None => div().into_element(),
                        },
                    )
                    .into_element(),
                    _ => text(no_preview.clone())
                        .text_size(13.0)
                        .text_color(move || c.get().fg_subtle)
                        .into_element(),
                }
            };
            let pe = preview_error.clone();
            let error_now = Computed::new(move || crate::read(&pe));
            let fix_l = l.fix_error;
            let fix = on_fix_error.clone();
            let error_bar = show(
                move || shown.get() == ArtifactView::Preview && error_now.with(Option::is_some),
                move || {
                    let fix = fix.clone();
                    let words = fix_l.clone();
                    let has_fix = fix.is_some();
                    div()
                        .named("artifact-panel-error")
                        .role(Role::Alert)
                        .display(Display::Flex)
                        .align_items(Align::Start)
                        .gap(8.0)
                        .margin(12.0)
                        .padding(10.0)
                        .radius(move || c.get().radius.md)
                        .border(1.0)
                        .border_color(move || c.get().status.red.border)
                        .background(move || c.get().status.red.bg)
                        .text_size(12.5)
                        .icon_size(14.0)
                        .text_color(move || c.get().status.red.fg)
                        .child(icon(Icon::CircleAlert).flex_shrink(0.0))
                        .child(
                            text_bound(move || error_now.get().unwrap_or_default())
                                .font_family(move || c.mono())
                                .flex_grow(1.0)
                                .min_width(0.0),
                        )
                        .child(show(
                            move || has_fix,
                            move || {
                                let fix = fix.clone();
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("artifact-panel-fix")
                                    .child(words.clone())
                                    .on_click(move |_| {
                                        if let Some(e) = error_now.get_untracked() {
                                            call(fix.as_ref(), e);
                                        }
                                    })
                            },
                        ))
                },
            );
            let body = div()
                .named("artifact-panel-body")
                .role(Role::TabPanel)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .min_height(0.0)
                .position(Position::Relative)
                .background(move || c.get().bg_subtle)
                .child(gui::component::dynamic_view(
                    move || {
                        let v = shown.get();
                        let of = (v == ArtifactView::Preview && !custom_preview).then(|| kind.get());
                        (v, of)
                    },
                    move |(v, of)| match (v, of) {
                        (ArtifactView::Code, _) => code_view(),
                        (ArtifactView::Preview, of) => div()
                            .named("artifact-panel-preview")
                            .flex_grow(1.0)
                            .min_height(0.0)
                            .overflow(Overflow::Scroll)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .padding(16.0)
                            // No kind in the key: the caller's preview, which reads none.
                            .child(preview_view(of.unwrap_or(ArtifactKind::Code)))
                            .into_element(),
                    },
                ))
                .child(error_bar);
            let close_f = on_close.clone();
            let name_title = title.clone();
            div()
                .named("artifact-panel")
                .role(Role::Region)
                .aria_label(move || Some(crate::read(&name_title)))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .size(pct(100.0))
                .min_width(0.0)
                .min_height(0.0)
                .overflow(Overflow::Hidden)
                .background(move || c.get().bg)
                .position(move || {
                    if is_full.get() {
                        Position::Absolute
                    } else {
                        Position::Relative
                    }
                })
                .inset(0.0)
                .on_key_down(move |ev: &KeyEvent| {
                    if !ev.is(NamedKey::Escape) {
                        return false;
                    }
                    if is_full.get_untracked() {
                        full.set(false);
                        return true;
                    }
                    if close_f.is_some() {
                        call(close_f.as_ref(), ());
                        return true;
                    }
                    false
                })
                .child(header)
                .child(body)
                .into_element()
        })
        .into_element()
    }
}

/// The panel's way in: 16 px from the side and transparent (the fade alone under reduced motion), 280 ms.
fn panel_enter() -> Animation {
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.translate_x(Some(gui::Calc::px(16.0)))
    };
    Animation::new(vec![Keyframe::new(0.0, from)], motion::PANEL, motion::EASE_OUT)
}

/// The panel's way out: to 16 px aside and transparent, 200 ms.
fn panel_exit() -> Animation {
    let to = Pose::default().opacity(Some(0.0));
    let to = if motion::reduced() {
        to
    } else {
        to.translate_x(Some(gui::Calc::px(16.0)))
    };
    Animation::new(vec![Keyframe::new(1.0, to)], motion::DISCLOSE, motion::EASE_OUT)
}

/// Where the panel goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ArtifactLayoutMode {
    /// Beside the conversation, a bottom sheet below 768 px.
    #[default]
    Auto,
    /// Always beside it.
    Side,
    /// Always a bottom sheet.
    Sheet,
}

/// Narrower than this, [`ArtifactLayoutMode::Auto`] is a sheet.
pub const SHEET_BELOW: f32 = 768.0;

/// An artifact layout being built.
#[must_use = "an artifact layout does nothing until it is placed"]
pub struct ArtifactLayout {
    open: Bind<bool>,
    panel: Rc<dyn Fn() -> Element>,
    body: Rc<dyn Fn() -> Element>,
    layout: Value<ArtifactLayoutMode>,
    default_size: Size,
    min_size: Size,
    max_size: Size,
    min_content_size: Size,
    save: Option<(String, Rc<dyn crate::workspace::ResizableStorage>)>,
    sheet_title: String,
}

/// The conversation `body` with the artifact `panel` beside it (or in a sheet).
pub fn artifact_layout<P: IntoElement, B: IntoElement>(
    panel: impl Fn() -> P + 'static,
    body: impl Fn() -> B + 'static,
) -> ArtifactLayout {
    ArtifactLayout {
        open: Bind::default_value(false),
        panel: Rc::new(move || panel().into_element()),
        body: Rc::new(move || body().into_element()),
        layout: Value::Fixed(ArtifactLayoutMode::Auto),
        default_size: Size::Percent(45.0),
        min_size: Size::Px(360.0),
        max_size: Size::Percent(75.0),
        min_content_size: Size::Px(320.0),
        save: None,
        sheet_title: "Artifact".to_owned(),
    }
}

impl ArtifactLayout {
    /// Whether the panel shows is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// Whether it starts open, kept by the layout.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears it open and close.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    /// Beside, sheet, or by width (the default).
    pub fn layout<M>(mut self, mode: impl IntoValue<ArtifactLayoutMode, M>) -> Self {
        self.layout = mode.into_value();
        self
    }

    /// The panel's size when it opens (45 %).
    pub fn default_size(mut self, size: Size) -> Self {
        self.default_size = size;
        self
    }

    /// The panel's smallest size (360 px).
    pub fn min_size(mut self, size: Size) -> Self {
        self.min_size = size;
        self
    }

    /// The panel's largest size (75 %).
    pub fn max_size(mut self, size: Size) -> Self {
        self.max_size = size;
        self
    }

    /// The conversation's smallest size (320 px).
    pub fn min_content_size(mut self, size: Size) -> Self {
        self.min_content_size = size;
        self
    }

    /// Saves the split under `id` in `storage`.
    pub fn auto_save(mut self, id: impl Into<String>, storage: Rc<dyn crate::workspace::ResizableStorage>) -> Self {
        self.save = Some((id.into(), storage));
        self
    }

    /// The sheet's name for assistive technology ("Artifact").
    pub fn sheet_title(mut self, title: impl Into<String>) -> Self {
        self.sheet_title = title.into();
        self
    }
}

impl IntoElement for ArtifactLayout {
    fn into_element(self) -> Element {
        let Self {
            open,
            panel,
            body,
            layout,
            default_size,
            min_size,
            max_size,
            min_content_size,
            save,
            sheet_title,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let is_open: UseModel<bool> = once::use_model(open.clone());
            let opened = Computed::new(move || is_open.get().unwrap_or(false));
            // Whether the layout is narrower than SHEET_BELOW: written only when that flips, so a resize that keeps
            // the mode wakes nothing downstream (a write that leaves a branch's key equal stalls the branch, an
            // engine issue filed by CHATCN-B12).
            let narrow = Signal::new(false);
            let ly = layout.clone();
            let sheet = Computed::new(move || match crate::read(&ly) {
                ArtifactLayoutMode::Sheet => true,
                ArtifactLayoutMode::Side => false,
                ArtifactLayoutMode::Auto => narrow.get(),
            });
            let side_open = Computed::new(move || opened.get() && !sheet.get());
            let sheet_open = Signal::new(false);
            let _sheet = gui::watch(move || opened.get() && sheet.get(), move |now, _| sheet_open.set(*now));
            sheet_open.set(gui::untrack(|| opened.get() && sheet.get()));
            // The sheet closing by itself (Escape, a drag, the scrim) closes the layout.
            let _closed = gui::watch(
                move || sheet_open.get(),
                move |now, before| {
                    if *before && !*now && gui::untracked(|| sheet.get()) {
                        is_open.set(false);
                    }
                },
            );
            let side_panel = Rc::clone(&panel);
            let mut group = resizable_group()
                .panel(
                    resizable_panel({
                        let body = Rc::clone(&body);
                        move || body()
                    })
                    .id("conversation")
                    .min_size(min_content_size),
                )
                .handle(resizable_handle())
                .panel(
                    resizable_panel(move || {
                        div()
                            .named("artifact-layout-panel")
                            .size(pct(100.0))
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .animation(panel_enter())
                            .exit_animation(panel_exit())
                            .child(side_panel())
                    })
                    .id("artifact")
                    .default_size(default_size)
                    .min_size(min_size)
                    .max_size(max_size)
                    .shown(move || side_open.get()),
                );
            if let Some((id, storage)) = save.clone() {
                group = group.auto_save(id, storage);
            }
            let sheet_panel = Rc::clone(&panel);
            let drawer = shadcn::drawer(shadcn::DrawerDirection::Down, sheet_title.clone(), move |p| {
                p.hidden_header().child(
                    div()
                        .named("artifact-layout-sheet")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .height(pct(85.0))
                        .child(sheet_panel()),
                )
            })
            .open(sheet_open);
            div()
                .named("artifact-layout")
                .position(Position::Relative)
                .size(pct(100.0))
                .display(Display::Flex)
                .min_width(0.0)
                .min_height(0.0)
                .background(move || c.get().bg)
                .on_measured(move |b| {
                    let now = b.width < SHEET_BELOW;
                    if narrow.get_untracked() != now {
                        narrow.set(now);
                    }
                })
                .child(group)
                .child(drawer)
                .into_element()
        })
        .into_element()
    }
}
