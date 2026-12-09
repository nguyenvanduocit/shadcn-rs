//! Outline to slides, drafted one by one, with themes, per slide layouts, regenerate and export.
//!
//! Feed `slides` as the model writes them, keyed by outline id; partial slides are fine and the caret follows the
//! last field that arrived. The line being drafted carries a still accent bar in the outline, the stage follows it
//! until someone picks a slide, and each slot in the filmstrip fills as its slide lands (a 200 ms fade). Slides are
//! typeset in container units: [`deck_slide_view`] scales every size by its width, so the stage, the filmstrip and
//! an app's own previews render the same slide at any size.
//!
//! Tab reaches the outline, the theme, the layout picker, then the filmstrip, a listbox whose options are named by
//! number and title: Left and Right step, Home and End jump. The status line under the title is a polite live
//! region. Export runs through a [`DeckExportJob`] the app answers with progress, the file, or what went wrong; a
//! job the deck no longer waits for is ignored. An image slide draws its image slot as a captioned panel: gui has
//! no remote image loading for chatcn (filed).

use std::collections::BTreeMap;

use gui::component::{dynamic_view, each, once, show};
use gui::list::{ListRow, ListState, virtual_each};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Element, FocusHandle, Live, NamedKey, Role, Signal, Toggled, div, text, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use super::parts::{Latest, Win, at, col, glyph, plural, row, rows};
use crate::evals::scores_parts::OnePress;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How a slide is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DeckLayout {
    /// The deck's title slide.
    Title,
    /// One sentence, large.
    Statement,
    /// A heading and points.
    #[default]
    Bullets,
    /// A heading and figures.
    Stats,
    /// A section divider.
    Section,
    /// A quotation.
    Quote,
    /// Text beside an image.
    Split,
    /// A full image with a caption.
    Image,
}

impl DeckLayout {
    /// Every layout, in picker order.
    pub const ALL: [Self; 8] = [
        Self::Title,
        Self::Statement,
        Self::Bullets,
        Self::Stats,
        Self::Section,
        Self::Quote,
        Self::Split,
        Self::Image,
    ];

    /// Its name, as the picker reads it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Statement => "Statement",
            Self::Bullets => "Bullets",
            Self::Stats => "Stats",
            Self::Section => "Section",
            Self::Quote => "Quote",
            Self::Split => "Split",
            Self::Image => "Image",
        }
    }
}

/// A figure on a stats slide.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DeckStat {
    /// The figure (`£148k`).
    pub value: String,
    /// What it counts.
    pub label: String,
}

impl DeckStat {
    /// Figure `value` counting `label`.
    #[must_use]
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// A drafted slide; any field may still be on its way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DeckSlide {
    /// How it is laid out.
    pub layout: DeckLayout,
    /// Its heading (the statement or quotation on those layouts).
    pub title: Option<String>,
    /// The line under the heading (a source, a subtitle, an attribution).
    pub body: Option<String>,
    /// Its points.
    pub bullets: Vec<String>,
    /// Its figures.
    pub stats: Vec<DeckStat>,
    /// What the image shows (split and image layouts).
    pub image: Option<String>,
}

impl DeckSlide {
    /// A slide laid out as `layout`.
    #[must_use]
    pub fn new(layout: DeckLayout) -> Self {
        Self {
            layout,
            ..Self::default()
        }
    }

    /// Its heading.
    #[must_use]
    pub fn title(mut self, t: impl Into<String>) -> Self {
        self.title = Some(t.into());
        self
    }

    /// The line under the heading.
    #[must_use]
    pub fn body(mut self, t: impl Into<String>) -> Self {
        self.body = Some(t.into());
        self
    }

    /// What the image shows.
    #[must_use]
    pub fn image(mut self, t: impl Into<String>) -> Self {
        self.image = Some(t.into());
        self
    }

    setters!(layout: DeckLayout, bullets: Vec<String>, stats: Vec<DeckStat>);

    /// Which field arrived last, where the caret sits while it is drafted.
    fn last_field(&self) -> Field {
        if self.image.is_some() && matches!(self.layout, DeckLayout::Image) {
            Field::Body
        } else if !self.stats.is_empty() {
            Field::Stat(self.stats.len().saturating_sub(1))
        } else if !self.bullets.is_empty() {
            Field::Bullet(self.bullets.len().saturating_sub(1))
        } else if self.body.is_some() {
            Field::Body
        } else {
            Field::Title
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Title,
    Body,
    Bullet(usize),
    Stat(usize),
}

/// A line of the outline.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DeckOutlineItem {
    /// Unique id: slides, errors and the selection are keyed by it.
    pub id: String,
    /// What the slide is about.
    pub title: String,
}

impl DeckOutlineItem {
    /// Outline line `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
        }
    }
}

/// A deck theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DeckTheme {
    /// The card and ink of the page.
    #[default]
    Paper,
    /// Inverted: ink on a light page in dark mode, and the reverse.
    Contrast,
    /// Serif headings, italic quotations.
    Serif,
    /// Figures and rules in the accent blue.
    Signal,
}

impl DeckTheme {
    /// Every theme, in picker order.
    pub const ALL: [Self; 4] = [Self::Paper, Self::Contrast, Self::Serif, Self::Signal];

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Paper => "Paper",
            Self::Contrast => "Contrast",
            Self::Serif => "Serif",
            Self::Signal => "Signal",
        }
    }
}

/// Where the deck is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeckStatus {
    /// The outline, before drafting.
    Outline,
    /// Slides are being drafted.
    Generating,
    /// Drafted.
    #[default]
    Done,
    /// Drafting stopped; failed slides say how to fix them.
    Error,
}

/// A format the deck exports to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DeckExportFormat {
    /// A PDF.
    #[default]
    Pdf,
    /// A PowerPoint file.
    PowerPoint,
}

impl DeckExportFormat {
    const fn name(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::PowerPoint => "PowerPoint",
        }
    }
}

/// An exported file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DeckExportFile {
    /// Its name.
    pub name: String,
    /// Its size, as words (`2.4 MB`).
    pub size: Option<String>,
    /// Where to get it.
    pub href: Option<String>,
}

impl DeckExportFile {
    /// A file named `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            size: None,
            href: None,
        }
    }

    setters!(size: Option<String>, href: Option<String>);
}

#[derive(Clone, Debug, PartialEq)]
enum ExportState {
    Idle,
    /// Running; how far stays unknown until the app reports it.
    Running(DeckExportFormat, Option<f32>),
    Done(DeckExportFormat, DeckExportFile),
    Failed(DeckExportFormat, String),
}

/// Which part of the export line shows; its words are read where they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ExportPhase {
    Idle,
    Running(DeckExportFormat),
    Done(DeckExportFormat),
    Failed(DeckExportFormat),
}

impl ExportState {
    const fn phase(&self) -> ExportPhase {
        match self {
            Self::Idle => ExportPhase::Idle,
            Self::Running(f, _) => ExportPhase::Running(*f),
            Self::Done(f, _) => ExportPhase::Done(*f),
            Self::Failed(f, _) => ExportPhase::Failed(*f),
        }
    }
}

/// An export the app is making: report progress, then resolve it with the file or fail it with how to fix it. A
/// job the deck no longer waits for (a newer export, the deck gone) ignores its answers.
#[derive(Clone, Copy, Debug)]
pub struct DeckExportJob {
    id: u64,
    format: DeckExportFormat,
    current: Signal<u64>,
    state: Signal<ExportState>,
}

impl DeckExportJob {
    fn live(self) -> bool {
        self.current.is_alive()
            && self.state.is_alive()
            && self.current.get_untracked() == self.id
            && matches!(self.state.get_untracked(), ExportState::Running(..))
    }

    /// The format asked for.
    #[must_use]
    pub const fn format(self) -> DeckExportFormat {
        self.format
    }

    /// How far it is, 0 to 1; a value that is not a number leaves it unknown.
    pub fn progress(self, done: f32) {
        if self.live() {
            let f = done.is_finite().then(|| done.clamp(0.0, 1.0));
            self.state.set(ExportState::Running(self.format, f));
        }
    }

    /// The file is ready.
    pub fn resolve(self, file: DeckExportFile) {
        if self.live() {
            self.state.set(ExportState::Done(self.format, file));
        }
    }

    /// It failed: what went wrong and how to fix it.
    pub fn fail(self, why: impl Into<String>) {
        if self.live() {
            self.state.set(ExportState::Failed(self.format, why.into()));
        }
    }
}

/// What a deck generator shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct DeckGeneratorProps {
    /// The deck's title, also in each slide's footer.
    pub title: String,
    /// One line per slide, in order.
    pub outline: Vec<DeckOutlineItem>,
    /// Drafted slides by outline id; partial is fine.
    pub slides: BTreeMap<String, DeckSlide>,
    /// The slide being written now.
    pub drafting_id: Option<String>,
    /// Slides being redrafted.
    pub regenerating_ids: Vec<String>,
    /// Slides that failed, with how to fix them.
    pub errors: BTreeMap<String, String>,
    /// Where the deck is.
    pub status: DeckStatus,
    /// Shows the layout picker: `f(id, layout)`.
    pub on_layout_change: Option<Callback<(String, DeckLayout)>>,
    /// Shows Regenerate slide: `f(id)`.
    pub on_regenerate: Option<Callback<String>>,
    /// Shows Export: `f(job)`.
    pub on_export: Option<Callback<DeckExportJob>>,
    /// Generate slides, while the status is the outline.
    pub on_generate: Option<Callback<()>>,
}

impl DeckGeneratorProps {
    /// A deck titled `title` from `outline`.
    #[must_use]
    pub fn new(title: impl Into<String>, outline: Vec<DeckOutlineItem>) -> Self {
        Self {
            title: title.into(),
            outline,
            ..Self::default()
        }
    }

    setters!(
        title: String,
        outline: Vec<DeckOutlineItem>,
        slides: BTreeMap<String, DeckSlide>,
        drafting_id: Option<String>,
        regenerating_ids: Vec<String>,
        errors: BTreeMap<String, String>,
        status: DeckStatus,
    );

    /// The layout picker: `f(id, layout)`.
    #[must_use]
    pub fn on_layout_change(mut self, f: impl Fn(String, DeckLayout) + 'static) -> Self {
        self.on_layout_change = Some(Callback::new(move |(id, l)| f(id, l)));
        self
    }

    /// Regenerate slide: `f(id)`.
    #[must_use]
    pub fn on_regenerate(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_regenerate = Some(Callback::new(f));
        self
    }

    /// Export: `f(job)`.
    #[must_use]
    pub fn on_export(mut self, f: impl Fn(DeckExportJob) + 'static) -> Self {
        self.on_export = Some(Callback::new(f));
        self
    }

    /// Generate slides: `f()`.
    #[must_use]
    pub fn on_generate(mut self, f: impl Fn() + 'static) -> Self {
        self.on_generate = Some(Callback::new(move |()| f()));
        self
    }

    fn index_of(&self, id: &str) -> Option<usize> {
        self.outline.iter().position(|o| o.id == id)
    }

    /// The status line: `Outline, 10 slides`, `Drafting slide 4 of 10`.
    #[must_use]
    pub fn status_line(&self) -> String {
        let n = self.outline.len();
        let drafted = self.outline.iter().filter(|o| self.slides.contains_key(&o.id)).count();
        match self.status {
            DeckStatus::Outline => format!("Outline, {}", plural(n, "slide", "slides")),
            DeckStatus::Generating => match self.drafting_id.as_deref().and_then(|d| self.index_of(d)) {
                Some(i) => format!("Drafting slide {} of {n}", i.saturating_add(1)),
                None => format!("Drafting, {drafted} of {n} ready"),
            },
            DeckStatus::Done => plural(n, "slide", "slides"),
            DeckStatus::Error => format!(
                "{drafted} of {n} drafted, {}",
                plural(self.errors.len(), "slide failed", "slides failed")
            ),
        }
    }
}

/// A deck generator being built; see [`deck_generator`].
#[must_use]
pub struct DeckGenerator {
    props: Value<DeckGeneratorProps>,
    theme: Bind<DeckTheme>,
    selected: Bind<Option<String>>,
}

/// Outline to slides (`props` a value or a closure). The stage follows the slide being drafted until a slide is
/// picked (`selected`, `default_selected`).
pub fn deck_generator<M>(props: impl IntoValue<DeckGeneratorProps, M>) -> DeckGenerator {
    DeckGenerator {
        props: props.into_value(),
        theme: Bind::default_value(DeckTheme::Paper),
        selected: Bind::default_value(None),
    }
}

impl DeckGenerator {
    bind_setters!(theme: DeckTheme, theme_model, theme, default_theme, on_theme_change);
    bind_setters!(selected: Option<String>, selected_model, selected, default_selected, on_selected_change);
}

/// The width every slide size is given at: a view `w` px wide scales them by `w / 960`.
pub const SLIDE_WIDTH: f32 = 960.0;

/// What a slide view draws.
#[derive(Clone, Debug, PartialEq)]
struct SlideSpec {
    slide: DeckSlide,
    theme: DeckTheme,
    deck: String,
    number: usize,
    total: usize,
    caret: bool,
}

impl SlideSpec {
    /// Nothing to draw (a slide that left the deck while its view fades out).
    fn blank() -> Self {
        Self {
            slide: DeckSlide::default(),
            theme: DeckTheme::Paper,
            deck: String::new(),
            number: 0,
            total: 0,
            caret: false,
        }
    }
}

/// A slide drawn at any size: every size scales with the view's width (container units). `caret` puts the
/// streaming caret after the last field that arrived.
pub fn deck_slide_view<M>(
    slide: impl IntoValue<DeckSlide, M>,
    theme: DeckTheme,
    deck_title: impl Into<String>,
    number: usize,
    total: usize,
) -> Element {
    let slide = slide.into_value();
    let deck = deck_title.into();
    slide_view(move || SlideSpec {
        slide: crate::read(&slide),
        theme,
        deck: deck.clone(),
        number,
        total,
        caret: false,
    })
}

/// A slide drawn from `spec` (tracked).
fn slide_view(spec: impl Fn() -> SlideSpec + Clone + 'static) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let spec = Computed::new(spec);
        let width = Signal::new(SLIDE_WIDTH);
        let k = move || width.get() / SLIDE_WIDTH;
        let theme = move || spec.with(|s| s.theme);
        let (bg, fg) = (
            move || {
                if theme() == DeckTheme::Contrast {
                    c.get().fg
                } else {
                    c.get().card
                }
            },
            move || {
                if theme() == DeckTheme::Contrast {
                    c.get().bg
                } else {
                    c.get().fg
                }
            },
        );
        let quiet = move || {
            if theme() == DeckTheme::Contrast {
                c.get().gray.get(500)
            } else {
                c.get().fg_muted
            }
        };
        let rule = move || {
            if theme() == DeckTheme::Signal {
                c.get().status.blue.fg
            } else {
                c.get().border
            }
        };
        div()
            .named("deck-slide")
            .aria_hidden(true)
            .position(Position::Relative)
            .width(pct(100.0))
            .aspect_ratio(16.0 / 9.0)
            .overflow(Overflow::Hidden)
            .background(bg)
            .text_color(fg)
            .on_measured(move |gui::Placed { bounds: b, .. }| {
                if (width.get_untracked() - b.width).abs() > 0.5 && b.width > 0.0 {
                    width.set(b.width);
                }
            })
            .child(dynamic_view(
                move || spec.with(|s| s.slide.layout),
                move |layout: &DeckLayout| slide_body(*layout, c, spec, k, fg, quiet, rule).into_element(),
            ))
            .child(
                row(0.0)
                    .position(Position::Absolute)
                    .left(move || 36.0 * k())
                    .right(move || 36.0 * k())
                    .bottom(move || 22.0 * k())
                    .justify_content(Justify::Between)
                    .text_size(move || 10.0 * k())
                    .text_color(quiet)
                    .child(text_bound(move || {
                        spec.with(|s| {
                            if s.slide.layout == DeckLayout::Title {
                                String::new()
                            } else {
                                s.deck.clone()
                            }
                        })
                    }))
                    .child(text_bound(move || spec.with(|s| format!("{} / {}", s.number, s.total))).tabular_nums(true)),
            )
            .into_element()
    })
    .into_element()
}

/// The layout's own part of a slide.
fn slide_body(
    layout: DeckLayout,
    c: ChatcnHandle,
    spec: Computed<SlideSpec>,
    k: impl Fn() -> f32 + Copy + 'static,
    fg: impl Fn() -> gui::Color + Copy + 'static,
    quiet: impl Fn() -> gui::Color + Copy + 'static,
    rule: impl Fn() -> gui::Color + Copy + 'static,
) -> gui::Div {
    let serif = move || spec.with(|s| s.theme == DeckTheme::Serif);
    let family = move || {
        if serif() {
            gui::FontFamily::new(&[], gui::GenericFamily::Serif)
        } else {
            gui::FontFamily::INTER
        }
    };
    let accent = move || {
        if spec.with(|s| s.theme == DeckTheme::Signal) {
            c.get().status.blue.fg
        } else {
            fg()
        }
    };
    let caret_at = move |f: Field| spec.with(|s| s.caret && s.slide.last_field() == f);
    let caret = move |f: Field| {
        show(
            move || caret_at(f),
            move || {
                div()
                    .named("deck-slide-caret")
                    .inline(true)
                    .width(move || 0.5 * 14.0 * k())
                    .height(move || 0.55 * 22.0 * k())
                    .margin_left(move || 3.0 * k())
                    .background(fg)
            },
        )
    };
    let title = move |size: f32, weight: u16| {
        row(0.0)
            .align_items(Align::End)
            .flex_wrap(true)
            .child(
                text_bound(move || spec.with(|s| s.slide.title.clone().unwrap_or_default()))
                    .named("deck-slide-title")
                    .text_size(move || size * k())
                    .line_height(move || LineHeight::Px(size * 1.2 * k()))
                    .font_weight(weight)
                    .font_family(family)
                    .italic(move || serif() && layout == DeckLayout::Quote),
            )
            .child(caret(Field::Title))
    };
    let body = move |size: f32| {
        show(
            move || spec.with(|s| s.slide.body.is_some()),
            move || {
                row(0.0)
                    .align_items(Align::End)
                    .child(
                        text_bound(move || spec.with(|s| s.slide.body.clone().unwrap_or_default()))
                            .named("deck-slide-body")
                            .text_size(move || size * k())
                            .text_color(quiet),
                    )
                    .child(caret(Field::Body))
            },
        )
    };
    let frame = col(0.0)
        .position(Position::Absolute)
        .top(move || 48.0 * k())
        .left(move || 48.0 * k())
        .right(move || 48.0 * k())
        .bottom(move || 56.0 * k())
        .gap(move || 14.0 * k());
    match layout {
        DeckLayout::Title => frame
            .justify_content(Justify::End)
            .padding_bottom(move || 40.0 * k())
            .child(
                div()
                    .width(move || 50.0 * k())
                    .height(move || 2.0 * k())
                    .background(accent),
            )
            .child(title(46.0, 600))
            .child(body(14.0)),
        DeckLayout::Statement | DeckLayout::Quote => frame
            .justify_content(Justify::Center)
            .padding_x(move || 12.0 * k())
            .child(title(34.0, if layout == DeckLayout::Quote { 400 } else { 600 }))
            .child(body(12.0)),
        DeckLayout::Section => frame
            .justify_content(Justify::Center)
            .child(title(40.0, 600))
            .child(div().height(move || 1.0 * k()).background(rule))
            .child(body(13.0)),
        DeckLayout::Bullets => frame.child(title(28.0, 600)).child(div().flex_grow(1.0)).child(
            div()
                .display(Display::Grid)
                .grid_columns(vec![gui::style::Track::Fr(1.0); 2])
                .column_gap(move || 28.0 * k())
                .row_gap(move || 14.0 * k())
                .child(each(
                    move || spec.with(|s| s.slide.bullets.clone()),
                    |b: &String| b.clone(),
                    move |r| {
                        row(0.0)
                            .named("deck-slide-bullet")
                            .align_items(Align::End)
                            .padding_top(move || 12.0 * k())
                            .border_top(move || 1.0 * k())
                            .border_color(rule)
                            .child(
                                text_bound(move || r.with_item(Clone::clone))
                                    .text_size(move || 15.0 * k())
                                    .line_height(move || LineHeight::Px(22.0 * k())),
                            )
                            .child(caret(Field::Bullet(r.index())))
                    },
                )),
        ),
        DeckLayout::Stats => frame.child(title(28.0, 600)).child(div().flex_grow(1.0)).child(
            row(0.0).gap(move || 28.0 * k()).align_items(Align::Start).child(each(
                move || spec.with(|s| s.slide.stats.clone()),
                |st: &DeckStat| st.value.clone(),
                move |r| {
                    col(0.0)
                        .named("deck-slide-stat")
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .gap(move || 6.0 * k())
                        .padding_top(move || 12.0 * k())
                        .border_top(move || 1.0 * k())
                        .border_color(rule)
                        .child(
                            text_bound(move || r.with_item(|s| s.value.clone()))
                                .text_size(move || 44.0 * k())
                                .font_weight(600)
                                .text_color(accent),
                        )
                        .child(
                            row(0.0)
                                .align_items(Align::End)
                                .child(
                                    text_bound(move || r.with_item(|s| s.label.clone()))
                                        .text_size(move || 11.0 * k())
                                        .text_color(quiet),
                                )
                                .child(caret(Field::Stat(r.index()))),
                        )
                },
            )),
        ),
        DeckLayout::Split | DeckLayout::Image => {
            let split = layout == DeckLayout::Split;
            div()
                .position(Position::Absolute)
                .inset(0.0)
                .display(Display::Flex)
                .child(show(
                    move || split,
                    move || {
                        col(0.0)
                            .flex_grow(1.0)
                            .flex_basis(0.0)
                            .padding(move || 48.0 * k())
                            .padding_bottom(move || 56.0 * k())
                            .gap(move || 12.0 * k())
                            .child(title(26.0, 600))
                            .child(body(11.0))
                            .child(div().flex_grow(1.0))
                            .child(col(0.0).gap(move || 8.0 * k()).child(each(
                                move || spec.with(|s| s.slide.bullets.clone()),
                                |b: &String| b.clone(),
                                move |r| {
                                    row(0.0)
                                        .gap(move || 8.0 * k())
                                        .text_size(move || 10.0 * k())
                                        .child(text("—").text_color(quiet))
                                        .child(text_bound(move || r.with_item(Clone::clone)))
                                        .child(caret(Field::Bullet(r.index())))
                                },
                            )))
                    },
                ))
                .child(
                    col(0.0)
                        .named("deck-slide-image")
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .justify_content(Justify::End)
                        .padding(move || 24.0 * k())
                        .background(move || c.get().inset)
                        .child(
                            text_bound(move || {
                                spec.with(|s| {
                                    if split {
                                        s.slide.image.clone().unwrap_or_default()
                                    } else {
                                        s.slide.title.clone().unwrap_or_default()
                                    }
                                })
                            })
                            .text_size(move || if split { 10.0 } else { 22.0 } * k())
                            .font_weight(if split { 400 } else { 600 })
                            .text_color(move || if split { quiet() } else { fg() }),
                        ),
                )
        }
    }
}

/// A slide not drafted yet: gray bars where its parts will go.
fn sketch(c: ChatcnHandle, wide: bool) -> gui::Div {
    let bar = move |w: f32, h: f32| {
        div()
            .width(pct(w))
            .height(h)
            .radius(2.0)
            .background(move || c.get().fill)
    };
    col(if wide { 14.0 } else { 3.0 })
        .named("deck-slide-sketch")
        .aria_hidden(true)
        .width(pct(100.0))
        .aspect_ratio(16.0 / 9.0)
        .justify_content(Justify::Center)
        .padding_x(if wide { 48.0 } else { 8.0 })
        .background(move || c.get().card)
        .child(bar(52.0, if wide { 32.0 } else { 4.0 }))
        .child(bar(40.0, if wide { 32.0 } else { 4.0 }))
        .child(bar(44.0, if wide { 10.0 } else { 2.0 }))
}

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<DeckGeneratorProps>,
    theme: Computed<DeckTheme>,
    current: Computed<Option<String>>,
    selected: once::UseModel<Option<String>>,
    /// Whether the last pick came from a key, so focus follows it.
    by_key: Signal<bool>,
    /// The outline's window.
    outline_list: ListState,
}

impl Cx {
    fn go(self, id: String, key: bool) {
        self.by_key.set(key);
        // A pick pins the stage, even on the slide it was following.
        if self.selected.get_untracked().flatten().as_deref() != Some(id.as_str()) {
            self.selected.set(Some(id));
        }
    }

    fn spec(self, id: &str, caret: bool) -> Option<SlideSpec> {
        self.data.with(|p| {
            let slide = p.slides.get(id)?.clone();
            Some(SlideSpec {
                slide,
                theme: self.theme.get(),
                deck: p.title.clone(),
                number: p.index_of(id).map_or(0, |i| i.saturating_add(1)),
                total: p.outline.len(),
                caret: caret && p.drafting_id.as_deref() == Some(id) && p.status == DeckStatus::Generating,
            })
        })
    }
}

/// A slot's state, for the outline and the filmstrip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Pending,
    Drafting,
    Redrafting,
    Ready,
    Failed,
}

fn slot_of(p: &DeckGeneratorProps, id: &str) -> Slot {
    if p.errors.contains_key(id) {
        Slot::Failed
    } else if p.regenerating_ids.iter().any(|r| r == id) {
        Slot::Redrafting
    } else if p.drafting_id.as_deref() == Some(id) && p.status == DeckStatus::Generating {
        Slot::Drafting
    } else if p.slides.contains_key(id) {
        Slot::Ready
    } else {
        Slot::Pending
    }
}

fn outline(cx: Cx) -> gui::Div {
    let Cx { c, data, current, .. } = cx;
    col(2.0)
        .named("deck-generator-outline")
        .role(Role::Navigation)
        .aria_label(Some("Outline".to_owned()))
        .width(232.0)
        .flex_shrink(0.0)
        .padding(8.0)
        .border_right(1.0)
        .border_color(move || c.get().border)
        // Windowed: a long outline mounts the lines near the viewport.
        .child(virtual_each(
            &cx.outline_list,
            move || rows(data.with(|p| p.outline.len())),
            move |n| data.with(|p| p.outline.get(at(n)).map_or(n, |o| gui::key_of(&o.id))),
            move |lr: ListRow| {
                let r = Win::new(move || data.with(|p| p.outline.get(at(lr.index())).cloned().unwrap_or_default()));
                let i = Interaction::new();
                let id = r.item_untracked().id;
                let id2 = id.clone();
                let go_id = id.clone();
                let slot = Computed::new(move || data.with(|p| slot_of(p, &id)));
                let on = Computed::new(move || current.with(|cur| cur.as_deref() == Some(id2.as_str())));
                row(10.0)
                    .named("deck-generator-outline-item")
                    .role(Role::Button)
                    .interaction(i)
                    .focusable()
                    .position(Position::Relative)
                    .aria_current(move || on.get().then_some(gui::AriaCurrent::True))
                    .aria_label(move || {
                        let t = r.with_item(|o| o.title.clone());
                        Some(match slot.get() {
                            Slot::Drafting => format!("{t}, drafting"),
                            Slot::Redrafting => format!("{t}, redrafting"),
                            Slot::Failed => format!("{t}, failed"),
                            _ => t,
                        })
                    })
                    .padding_x(10.0)
                    .padding_y(8.0)
                    .radius(move || c.get().radius.md)
                    .cursor(Cursor::Pointer)
                    .background(move || (on.get() || i.hovered()).then(|| c.get().fill))
                    .text_size(13.0)
                    .text_color(move || match slot.get() {
                        Slot::Failed => c.get().status.red.fg,
                        Slot::Pending => c.get().fg_muted,
                        _ if on.get() => c.get().fg,
                        _ => c.get().fg_muted,
                    })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| cx.go(go_id.clone(), false))
                    .child(show(
                        move || slot.get() == Slot::Drafting,
                        move || {
                            // A still accent bar, never a pulse.
                            div()
                                .named("deck-generator-drafting-bar")
                                .aria_hidden(true)
                                .position(Position::Absolute)
                                .left(0.0)
                                .top(8.0)
                                .bottom(8.0)
                                .width(2.0)
                                .background(move || c.get().accent)
                        },
                    ))
                    .child(dynamic_view(
                        move || slot.get(),
                        move |s: &Slot| match s {
                            Slot::Drafting | Slot::Redrafting => {
                                shadcn::spinner().size(12.0).aria_hidden(true).into_element()
                            }
                            Slot::Failed => glyph(gui::Icon::CircleAlert, 12.0).into_element(),
                            _ => text_bound(move || lr.index().saturating_add(1).to_string())
                                .aria_hidden(true)
                                .width(16.0)
                                .font_family(move || c.mono())
                                .text_size(11.0)
                                .into_element(),
                        },
                    ))
                    .child(
                        text_bound(move || r.with_item(|o| o.title.clone()))
                            .aria_hidden(true)
                            .truncate(true),
                    )
            },
        ))
}

/// The tallest the outline's window grows before it scrolls.
const OUTLINE_HEIGHT: f32 = 520.0;

/// Slots built either side of the current one before the strip is first laid out.
const BEFORE_LAYOUT: usize = 8;

fn filmstrip(cx: Cx) -> gui::Div {
    let Cx { c, data, current, .. } = cx;
    // Every slot is a light box; its slide is built only while the slot lies within a viewport of the strip's view,
    // so a deck of hundreds of slides builds a few dozen. gui's list window has no horizontal axis (issue 576), so
    // the strip reads its own scroll layout, as the action filmstrip does.
    let scroll = gui::ScrollHandle::new();
    let at_now = move || {
        let cur = current.get();
        data.with(|p| cur.and_then(|c| p.index_of(&c)).unwrap_or(0))
    };
    // Two ranges: the slots near the strip's view, and those around the current slot (which is scrolled to).
    let near = Computed::new(move || {
        let cur = at_now();
        let around = (cur.saturating_sub(BEFORE_LAYOUT), cur.saturating_add(BEFORE_LAYOUT));
        let Some(l) = scroll.layout() else {
            return (around, around);
        };
        let view = l.bounds.width.max(1.0);
        let (from, to) = (l.offset.0 - view, l.offset.0 + view * 2.0);
        let inside = |b: &gui::Bounds| b.x + b.width >= from && b.x <= to;
        match (
            l.children.iter().position(|ch| inside(&ch.bounds)),
            l.children.iter().rposition(|ch| inside(&ch.bounds)),
        ) {
            (Some(a), Some(b)) => ((a, b), around),
            _ => (around, around),
        }
    });
    let in_view = move |i: usize| near.with(|((a, b), (c, d))| (*a..=*b).contains(&i) || (*c..=*d).contains(&i));
    // The current slot is scrolled into view when it changes (not when you scroll the strip yourself).
    let reveal = Signal::new(true);
    gui::watch(move || current.get(), move |_, _| reveal.set(true));
    scroll.on_layout(move |l| {
        if !reveal.get_untracked() {
            return false;
        }
        reveal.set(false);
        let i = data.with_untracked(|p| current.get_untracked().and_then(|c| p.index_of(&c)).unwrap_or(0));
        let Some(b) = l.children.get(i).map(|ch| ch.bounds) else {
            return false;
        };
        let (view, off) = (l.bounds.width, l.offset.0);
        let to = if b.x < off {
            b.x
        } else if b.x + b.width > off + view {
            b.x + b.width - view
        } else {
            return false;
        };
        scroll.scroll_to((to.max(0.0), l.offset.1));
        true
    });
    let keys = move |e: &gui::KeyEvent| {
        let ids: Vec<String> = data.with_untracked(|p| p.outline.iter().map(|o| o.id.clone()).collect());
        let at = current
            .get_untracked()
            .and_then(|cur| ids.iter().position(|x| *x == cur))
            .unwrap_or(0);
        let to = if e.is(NamedKey::ArrowLeft) {
            at.saturating_sub(1)
        } else if e.is(NamedKey::ArrowRight) {
            at.saturating_add(1).min(ids.len().saturating_sub(1))
        } else if e.is(NamedKey::Home) {
            0
        } else if e.is(NamedKey::End) {
            ids.len().saturating_sub(1)
        } else {
            return false;
        };
        if let Some(id) = ids.get(to) {
            cx.go(id.clone(), true);
        }
        true
    };
    row(10.0)
        .named("deck-generator-filmstrip")
        .role(Role::ListBox)
        .aria_label(Some("Slides".to_owned()))
        .aria_orientation(gui::style::Axis::Horizontal)
        .align_items(Align::Start)
        .overflow_x(Overflow::Scroll)
        .track_scroll(&scroll)
        .scrollbar_hidden(true)
        .padding_y(2.0)
        .child(each(
            move || data.with(|p| p.outline.clone()),
            |o: &DeckOutlineItem| o.id.clone(),
            move |r| {
                let focus = FocusHandle::new();
                let i = Interaction::new();
                let id = r.key();
                let (id2, id3) = (id.clone(), id.clone());
                let on = Computed::new(move || current.with(|cur| cur.as_deref() == Some(id.as_str())));
                let ready = Computed::new(move || data.with(|p| p.slides.contains_key(&id2)) && in_view(r.index()));
                let slot = Computed::new(move || data.with(|p| slot_of(p, &id3)));
                // A key pick moves focus with it; a click or the drafting stage never steals it.
                gui::watch(
                    move || on.get(),
                    move |now, _| {
                        if *now && cx.by_key.get_untracked() {
                            focus.focus();
                        }
                    },
                );
                let spec_id = r.key();
                col(4.0)
                    .named("deck-generator-thumb")
                    .role(Role::ListBoxOption)
                    .track_focus(focus)
                    .interaction(i)
                    .focusable()
                    .tab_stop(move || on.get())
                    .aria_selected(move || Some(on.get()))
                    .aria_label(move || {
                        let mut name = format!(
                            "Slide {}: {}",
                            r.index().saturating_add(1),
                            r.with_item(|o| o.title.clone())
                        );
                        match slot.get() {
                            Slot::Failed => name.push_str(", failed"),
                            Slot::Drafting => name.push_str(", drafting"),
                            Slot::Redrafting => name.push_str(", redrafting"),
                            Slot::Pending => name.push_str(", not drafted"),
                            Slot::Ready => {}
                        }
                        Some(name)
                    })
                    .width(116.0)
                    .flex_shrink(0.0)
                    .cursor(Cursor::Pointer)
                    .on_click(move |_| cx.go(r.key(), false))
                    .on_key_down(move |e| keys(e))
                    .child(
                        div()
                            .radius(move || c.get().radius.md)
                            .overflow(Overflow::Hidden)
                            .border(move || if on.get() { 2.0 } else { 1.0 })
                            .border_color(move || match slot.get() {
                                Slot::Failed => c.get().status.red.border,
                                _ if on.get() => c.get().fg,
                                _ => c.get().border,
                            })
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .child(dynamic_view(
                                move || ready.get(),
                                move |ready: &bool| {
                                    if *ready {
                                        let spec_id = spec_id.clone();
                                        div()
                                            .animation(motion::fade_in(motion::DISCLOSE))
                                            .child(slide_view(move || {
                                                cx.spec(&spec_id, false).unwrap_or_else(SlideSpec::blank)
                                            }))
                                            .into_element()
                                    } else {
                                        sketch(c, false).into_element()
                                    }
                                },
                            )),
                    )
                    .child(
                        text_bound(move || r.index().saturating_add(1).to_string())
                            .aria_hidden(true)
                            .font_family(move || c.mono())
                            .text_size(11.0)
                            .font_weight(move || if on.get() { 600 } else { 400 })
                            .text_color(move || if on.get() { c.get().fg } else { c.get().fg_subtle }),
                    )
            },
        ))
}

/// A row of choices read as a radio group: one tab stop on the chosen one, arrows and Home/End choose and move
/// focus, a click chooses.
fn choices<T: Copy + PartialEq + 'static>(
    c: ChatcnHandle,
    name: &'static str,
    label: &'static str,
    items: &[(T, &'static str)],
    chosen: impl Fn() -> Option<T> + Copy + 'static,
    disabled: impl Fn() -> bool + Copy + 'static,
    choose: impl Fn(T) + Copy + 'static,
) -> gui::Div {
    let items: Vec<(T, &'static str)> = items.to_vec();
    let handles: Vec<FocusHandle> = items.iter().map(|_| FocusHandle::new()).collect();
    let n = items.len();
    let mut group = row(2.0)
        .named(name)
        .role(Role::RadioGroup)
        .aria_label(Some(label.to_owned()))
        .flex_wrap(true)
        .padding(2.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().fill);
    let last = n.saturating_sub(1);
    for (at, ((value, words), focus)) in items.iter().copied().zip(handles.iter().copied()).enumerate() {
        let on = move || chosen() == Some(value);
        // With nothing chosen the first choice keeps the tab stop.
        let first_free = at == 0;
        let stop = move || on() || (first_free && chosen().is_none());
        let i = Interaction::new();
        let (keys_items, keys_handles) = (items.clone(), handles.clone());
        group = group.child(
            div()
                .named("deck-generator-choice")
                .role(Role::RadioButton)
                .aria_label(Some(words.to_owned()))
                .track_focus(focus)
                .interaction(i)
                .focusable()
                .tab_stop(stop)
                .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
                .disabled(disabled)
                .padding_x(10.0)
                .padding_y(4.0)
                .radius(move || c.get().radius.sm)
                .text_size(12.0)
                .cursor(move || if disabled() { Cursor::Default } else { Cursor::Pointer })
                .background(move || on().then(|| c.get().card))
                .text_color(move || {
                    if disabled() {
                        c.get().fg_subtle
                    } else if on() || i.hovered() {
                        c.get().fg
                    } else {
                        c.get().fg_muted
                    }
                })
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    if !disabled() && !on() {
                        choose(value);
                    }
                })
                .on_key_down(move |e| {
                    // Arrows wrap round the group.
                    let to = if e.is(NamedKey::ArrowLeft) || e.is(NamedKey::ArrowUp) {
                        at.checked_sub(1).unwrap_or(last)
                    } else if e.is(NamedKey::ArrowRight) || e.is(NamedKey::ArrowDown) {
                        if at >= last { 0 } else { at.saturating_add(1) }
                    } else if e.is(NamedKey::Home) {
                        0
                    } else if e.is(NamedKey::End) {
                        last
                    } else {
                        return false;
                    };
                    if !disabled() {
                        if let Some((v, _)) = keys_items.get(to)
                            && chosen() != Some(*v)
                        {
                            choose(*v);
                        }
                        if let Some(h) = keys_handles.get(to) {
                            h.focus();
                        }
                    }
                    true
                })
                .child(text(words)),
        );
    }
    group
}

/// What the stage slide says to a screen reader: its number, layout and words.
fn slide_words(p: &DeckGeneratorProps, id: &str) -> String {
    let n = p.index_of(id).map_or(0, |i| i.saturating_add(1));
    let total = p.outline.len();
    let Some(s) = p.slides.get(id) else {
        let title = p
            .outline
            .iter()
            .find(|o| o.id == id)
            .map(|o| o.title.clone())
            .unwrap_or_default();
        return format!("Slide {n} of {total}: {title}, not drafted");
    };
    let mut words = format!("Slide {n} of {total}, {}", s.layout.name());
    if let Some(t) = &s.title {
        words.push_str(": ");
        words.push_str(t);
    }
    for part in s.body.iter().chain(&s.bullets).chain(&s.image) {
        words.push_str(". ");
        words.push_str(part);
    }
    for st in &s.stats {
        words.push_str(&format!(". {} {}", st.value, st.label));
    }
    words
}

impl IntoElement for DeckGenerator {
    fn into_element(self) -> Element {
        let Self { props, theme, selected } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let theme = once::use_model(theme);
            let selected = once::use_model(selected);
            let theme_now = Computed::new(move || theme.get().unwrap_or_default());
            // The picked slide while it is in the deck, else the one being drafted, else the first.
            let current = Computed::new(move || {
                let asked = selected.get().flatten();
                data.with(|p| {
                    asked
                        .filter(|a| p.index_of(a).is_some())
                        .or_else(|| p.drafting_id.clone().filter(|d| p.index_of(d).is_some()))
                        .or_else(|| p.outline.first().map(|o| o.id.clone()))
                })
            });
            let cx = Cx {
                c,
                data,
                theme: theme_now,
                current,
                selected,
                by_key: Signal::new(false),
                outline_list: {
                    let l = ListState::new(36.0);
                    l.fit_rows(Some(OUTLINE_HEIGHT));
                    l
                },
            };
            let current_slot = Computed::new(move || {
                let id = current.get();
                data.with(|p| id.map(|id| slot_of(p, &id)))
            });
            // Actions the app answers: each holds only while the app's callback runs (`OnePress::run`), so an app
            // that answers with the same state still hears the next press.
            let redrafts = OnePress::new(|| ());
            let relayouts = OnePress::new(|| ());
            let generates = OnePress::new(|| ());
            let regenerate = move |id: String| {
                redrafts.run(|| {
                    if let Some(f) = latest.now(|p| p.on_regenerate.clone()) {
                        f.call(id);
                    }
                });
            };
            let busy = move || matches!(current_slot.get(), Some(Slot::Drafting | Slot::Redrafting));

            // Export: one job at a time; a newer job or the deck going away retires the old one.
            let ticket = Signal::new(0_u64);
            let export = Signal::new(ExportState::Idle);
            let start_export = move |format: DeckExportFormat| {
                if matches!(export.get_untracked(), ExportState::Running(..)) {
                    return;
                }
                let Some(f) = latest.now(|p| p.on_export.clone()) else {
                    return;
                };
                ticket.update(|t| *t = t.wrapping_add(1));
                export.set(ExportState::Running(format, None));
                f.call(DeckExportJob {
                    id: ticket.get_untracked(),
                    format,
                    current: ticket,
                    state: export,
                });
            };
            gui::on_cleanup(move || {
                if ticket.is_alive() {
                    ticket.update(|t| *t = t.wrapping_add(1));
                }
            });
            let can_export = move || {
                data.with(|p| p.status == DeckStatus::Done && !p.outline.is_empty())
                    && !matches!(export.get(), ExportState::Running(..))
            };
            let export_button = move |format: DeckExportFormat| {
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .disabled(move || !can_export())
                    .child(text(format!("Export {}", format.name())))
                    .into_div()
                    .named("deck-generator-export")
                    .on_click(move |_| {
                        if can_export() {
                            start_export(format);
                        }
                    })
            };

            let header = row(12.0)
                .named("deck-generator-header")
                .align_items(Align::Center)
                .flex_wrap(true)
                .padding_x(16.0)
                .padding_y(12.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    col(2.0)
                        .flex_grow(1.0)
                        .flex_shrink(1.0)
                        .min_width(0.0)
                        .child(
                            text_bound(move || data.with(|p| p.title.clone()))
                                .named("deck-generator-title")
                                .role(Role::Heading)
                                .aria_level(2_usize)
                                .text_size(15.0)
                                .font_weight(600)
                                .truncate(true),
                        )
                        .child(
                            text_bound(move || data.with(DeckGeneratorProps::status_line))
                                .named("deck-generator-status")
                                .role(Role::Status)
                                .aria_live(Live::Polite)
                                .text_size(12.0)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                        ),
                )
                .child(choices(
                    c,
                    "deck-generator-themes",
                    "Theme",
                    &DeckTheme::ALL.map(|t| (t, t.name())),
                    move || Some(theme_now.get()),
                    || false,
                    move |t| theme.set(t),
                ))
                .child(show(
                    move || data.with(|p| p.status == DeckStatus::Outline && p.on_generate.is_some()),
                    move || {
                        button(ButtonVariant::Default, ButtonSize::Sm)
                            .disabled(move || generates.held() || data.with(|p| p.outline.is_empty()))
                            .child(text("Generate slides"))
                            .into_div()
                            .named("deck-generator-generate")
                            .on_click(move |_| {
                                if data.with_untracked(|p| p.outline.is_empty()) {
                                    return;
                                }
                                generates.run(|| {
                                    if let Some(f) = latest.now(|p| p.on_generate.clone()) {
                                        f.call(());
                                    }
                                });
                            })
                    },
                ))
                .child(show(
                    move || data.with(|p| p.on_export.is_some()),
                    move || {
                        row(6.0)
                            .child(export_button(DeckExportFormat::Pdf))
                            .child(export_button(DeckExportFormat::PowerPoint))
                    },
                ));

            let export_line = show(
                move || export.with(|e| e.phase() != ExportPhase::Idle),
                move || {
                    row(10.0)
                        .named("deck-generator-export-line")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .align_items(Align::Center)
                        .padding_x(16.0)
                        .padding_y(8.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .text_size(12.0)
                        .child(dynamic_view(
                            move || export.with(ExportState::phase),
                            move |phase: &ExportPhase| match *phase {
                                ExportPhase::Idle => div().into_element(),
                                ExportPhase::Running(f) => {
                                    // How far stays unknown until the app says; the bar shimmers meanwhile.
                                    let done = move || {
                                        export.with(|e| match e {
                                            ExportState::Running(_, d) => *d,
                                            _ => None,
                                        })
                                    };
                                    row(10.0)
                                        .flex_grow(1.0)
                                        .align_items(Align::Center)
                                        .child(shadcn::spinner().size(12.0).aria_hidden(true))
                                        .child(
                                            text_bound(move || match done() {
                                                Some(d) => format!("Exporting {}, {:.0}%", f.name(), d * 100.0),
                                                None => format!("Exporting {}", f.name()),
                                            })
                                            .tabular_nums(true),
                                        )
                                        .child(
                                            div()
                                                .named("deck-generator-export-progress")
                                                .role(Role::ProgressIndicator)
                                                .aria_label(Some(format!("Exporting {}", f.name())))
                                                .aria_value_range(move || {
                                                    gui::ValueRange::default()
                                                        .now(done().map(|d| f64::from(d) * 100.0))
                                                        .min(0.0)
                                                        .max(100.0)
                                                })
                                                .flex_grow(1.0)
                                                .max_width(200.0)
                                                .height(4.0)
                                                .radius(2.0)
                                                .overflow(Overflow::Hidden)
                                                .background(move || c.get().fill)
                                                .child(show(
                                                    move || done().is_none(),
                                                    move || {
                                                        div().width(pct(100.0)).height(4.0).shimmer(motion::shimmer())
                                                    },
                                                ))
                                                .child(show(
                                                    move || done().is_some(),
                                                    move || {
                                                        div()
                                                            .height(4.0)
                                                            .width(move || pct(done().unwrap_or(0.0) * 100.0))
                                                            .background(move || c.get().fg)
                                                    },
                                                )),
                                        )
                                        .child(
                                            // An app that drops the job never answers: Cancel retires it.
                                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                                .child(text("Cancel"))
                                                .into_div()
                                                .named("deck-generator-export-cancel")
                                                .on_click(move |_| {
                                                    ticket.update(|t| *t = t.wrapping_add(1));
                                                    export.set(ExportState::Idle);
                                                }),
                                        )
                                        .into_element()
                                }
                                ExportPhase::Done(f) => {
                                    let file = export.with_untracked(|e| match e {
                                        ExportState::Done(_, file) => file.clone(),
                                        _ => DeckExportFile::default(),
                                    });
                                    let words = match &file.size {
                                        Some(size) => format!("{} ready: {}, {size}", f.name(), file.name),
                                        None => format!("{} ready: {}", f.name(), file.name),
                                    };
                                    row(8.0)
                                        .flex_grow(1.0)
                                        .align_items(Align::Center)
                                        .child(
                                            glyph(gui::Icon::Check, 12.0).text_color(move || c.get().status.green.fg),
                                        )
                                        .child(text(words).flex_grow(1.0).truncate(true))
                                        .child(
                                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                                .child(text("Dismiss"))
                                                .into_div()
                                                .named("deck-generator-export-dismiss")
                                                .on_click(move |_| export.set(ExportState::Idle)),
                                        )
                                        .into_element()
                                }
                                ExportPhase::Failed(f) => row(8.0)
                                    .flex_grow(1.0)
                                    .align_items(Align::Center)
                                    .role(Role::Alert)
                                    .text_color(move || c.get().status.red.fg)
                                    .child(glyph(gui::Icon::CircleAlert, 12.0))
                                    .child(
                                        text_bound(move || {
                                            let why = export.with(|e| match e {
                                                ExportState::Failed(_, why) => why.clone(),
                                                _ => String::new(),
                                            });
                                            format!("{} export failed: {why}", f.name())
                                        })
                                        .flex_grow(1.0),
                                    )
                                    .child(
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .disabled(move || !can_export())
                                            .child(text("Try again"))
                                            .into_div()
                                            .named("deck-generator-export-retry")
                                            .on_click(move |_| {
                                                if can_export() {
                                                    start_export(f);
                                                }
                                            }),
                                    )
                                    .into_element(),
                            },
                        ))
                },
            );

            let stage_slide = div()
                .named("deck-generator-stage")
                .role(Role::Image)
                .aria_label(move || {
                    let id = current.get()?;
                    Some(data.with(|p| slide_words(p, &id)))
                })
                .radius(move || c.get().radius.lg)
                .overflow(Overflow::Hidden)
                .border(1.0)
                .border_color(move || c.get().border)
                .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Sm))
                // Keyed on whether the slide is drafted, so stepping between drafted slides rebinds one view.
                .child(dynamic_view(
                    move || {
                        let id = current.get();
                        id.is_some_and(|i| data.with(|p| p.slides.contains_key(&i)))
                    },
                    move |ready: &bool| {
                        if *ready {
                            slide_view(move || {
                                let id = cx.current.get().unwrap_or_default();
                                cx.spec(&id, true).unwrap_or_else(SlideSpec::blank)
                            })
                            .into_element()
                        } else {
                            sketch(c, true).into_element()
                        }
                    },
                ));

            let slide_error = show(
                move || {
                    let id = current.get();
                    id.is_some_and(|id| data.with(|p| p.errors.contains_key(&id)))
                },
                move || {
                    row(10.0)
                        .named("deck-generator-slide-error")
                        .role(Role::Alert)
                        .align_items(Align::Start)
                        .padding(12.0)
                        .radius(move || c.get().radius.lg)
                        .border(1.0)
                        .border_color(move || c.get().status.red.border)
                        .background(move || c.get().status.red.bg)
                        .child(
                            glyph(gui::Icon::CircleAlert, 14.0)
                                .margin_top(3.0)
                                .text_color(move || c.get().status.red.fg),
                        )
                        .child(
                            text_bound(move || {
                                let id = current.get().unwrap_or_default();
                                data.with(|p| p.errors.get(&id).cloned().unwrap_or_default())
                            })
                            .flex_grow(1.0)
                            .flex_shrink(1.0)
                            .min_width(0.0)
                            .text_size(13.0),
                        )
                        .child(show(
                            move || data.with(|p| p.on_regenerate.is_some()),
                            move || {
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .disabled(move || redrafts.held())
                                    .child(text("Try again"))
                                    .into_div()
                                    .named("deck-generator-slide-retry")
                                    .on_click(move |_| {
                                        if let Some(id) = current.get_untracked() {
                                            regenerate(id);
                                        }
                                    })
                            },
                        ))
                },
            );

            let tools = show(
                move || {
                    let id = current.get();
                    id.is_some_and(|id| data.with(|p| p.slides.contains_key(&id)))
                },
                move || {
                    row(10.0)
                        .named("deck-generator-tools")
                        .align_items(Align::Center)
                        .flex_wrap(true)
                        .child(show(
                            move || data.with(|p| p.on_layout_change.is_some()),
                            move || {
                                choices(
                                    c,
                                    "deck-generator-layouts",
                                    "Layout",
                                    &DeckLayout::ALL.map(|l| (l, l.name())),
                                    move || {
                                        let id = current.get()?;
                                        data.with(|p| p.slides.get(&id).map(|s| s.layout))
                                    },
                                    move || busy() || relayouts.held(),
                                    move |l| {
                                        let Some(id) = current.get_untracked() else {
                                            return;
                                        };
                                        relayouts.run(|| {
                                            if let Some(f) = latest.now(|p| p.on_layout_change.clone()) {
                                                f.call((id, l));
                                            }
                                        });
                                    },
                                )
                            },
                        ))
                        .child(div().flex_grow(1.0))
                        .child(show(
                            move || data.with(|p| p.on_regenerate.is_some()),
                            move || {
                                button(ButtonVariant::Ghost, ButtonSize::Sm)
                                    .disabled(move || busy() || redrafts.held())
                                    .child(glyph(gui::Icon::RefreshCw, 14.0))
                                    .child(text("Regenerate slide"))
                                    .into_div()
                                    .named("deck-generator-regenerate")
                                    .on_click(move |_| {
                                        if busy() {
                                            return;
                                        }
                                        if let Some(id) = current.get_untracked() {
                                            regenerate(id);
                                        }
                                    })
                            },
                        ))
                },
            );

            let empty = show(
                move || data.with(|p| p.outline.is_empty()),
                move || {
                    text("No outline yet: the slides appear here once the outline is written.")
                        .named("deck-generator-empty")
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted)
                },
            );

            col(0.0)
                .named("deck-generator")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| format!("Deck: {}", p.title))))
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().bg)
                .text_color(move || c.get().fg)
                .overflow(Overflow::Hidden)
                .child(header)
                .child(export_line)
                .child(
                    row(0.0)
                        .align_items(Align::Stretch)
                        .min_height(0.0)
                        .child(show(move || data.with(|p| !p.outline.is_empty()), move || outline(cx)))
                        .child(
                            col(14.0)
                                .flex_grow(1.0)
                                .flex_shrink(1.0)
                                .min_width(0.0)
                                .padding(20.0)
                                .child(empty)
                                .child(
                                    col(14.0)
                                        .display(move || {
                                            if data.with(|p| p.outline.is_empty()) {
                                                Display::None
                                            } else {
                                                Display::Flex
                                            }
                                        })
                                        .child(stage_slide)
                                        .child(slide_error)
                                        .child(tools)
                                        .child(filmstrip(cx)),
                                ),
                        ),
                )
                .into_element()
        })
        .into_element()
    }
}
