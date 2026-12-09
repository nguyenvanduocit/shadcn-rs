//! Answer tabs (Pro): one response with Answer, Sources, Images and Steps tabs. The answer stays the default view and
//! its evidence is one tab away. While the search runs, the Steps tab spins, Sources and Images count up as they
//! arrive, and the Answer tab carries the streaming mark. A `[1]` in the answer's Markdown is a citation: pressed (or
//! Enter on it), it opens the Sources tab with that source highlighted and focused. Every panel stays mounted in one
//! box, so each keeps its scroll and switching never changes the frame's height. A tab whose list was not given is
//! not there; an empty list shows its empty state.
//!
//! WAI tabs over `primitives::tabs` (one Tab stop, arrows and Home/End, mirrored right to left, panels focusable).
//! Counts are read after the tab's name ("Sources, 6 sources"); steps carry their status in words; a citation jump
//! moves focus to the source. The underline slides in 200 ms on a click and jumps for the keys; a source or image
//! that arrives after mount rises 4 px over 180 ms (only the fade under reduced motion).

use std::rc::Rc;
use std::time::Duration;

use gui::component::{each, once, show};
use gui::layout::engine::typed::{Align as Place2, Place};
use gui::prelude::*;
use gui::style::{Track, Tracks};
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, ImageSource, Model, NamedKey, Role, Signal, div, icon,
    image, text, text_bound,
};
use primitives::tabs::{Tabs, TabsOptions};
use primitives::{Availability, use_direction};
use shadcn::{ButtonSize, ButtonVariant, button, spinner};

use crate::agents::Source;
use crate::agents::format_step_duration;
use crate::content::{MarkdownProps, markdown};
use crate::conversation::parts::{call, rise};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The address scheme a citation link carries inside the answer's Markdown.
const CITE: &str = "cite:";

/// A tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AnswerTab {
    /// The answer.
    #[default]
    Answer,
    /// Where it comes from.
    Sources,
    /// Images found.
    Images,
    /// What the search did.
    Steps,
}

/// Where the response is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AnswerStatus {
    /// Searching, nothing written yet.
    Pending,
    /// The answer is being written.
    Streaming,
    /// Finished.
    #[default]
    Done,
    /// Stopped before it finished.
    Error,
}

/// An image the search found.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct AnswerImage {
    /// The decoded picture; `None` while it loads.
    pub source: Option<ImageSource>,
    /// What it shows, in words.
    pub alt: String,
    /// The page it comes from.
    pub url: Option<String>,
    /// Its site; read from `url` when `None`.
    pub domain: Option<String>,
}

impl AnswerImage {
    /// An image showing `alt`.
    pub fn new(alt: impl Into<String>) -> Self {
        Self {
            alt: alt.into(),
            ..Self::default()
        }
    }

    setters!(source: Option<ImageSource>, url: Option<String>, domain: Option<String>);

    /// The site it is shown under.
    #[must_use]
    pub fn shown_domain(&self) -> String {
        self.domain
            .clone()
            .or_else(|| self.url.as_deref().map(crate::content::domain_of))
            .unwrap_or_default()
    }
}

/// Where a step is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AnswerStepStatus {
    /// Finished.
    #[default]
    Done,
    /// Under way: the Steps tab spins.
    Running,
    /// Still to come.
    Pending,
    /// Failed.
    Failed,
}

/// A step the search took.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct AnswerStep {
    /// The caller's id.
    pub id: String,
    /// What it did.
    pub label: String,
    /// More about it.
    pub detail: Option<String>,
    /// Where it is.
    pub status: AnswerStepStatus,
    /// How long it took.
    pub duration_ms: Option<u64>,
}

impl AnswerStep {
    /// Step `id`, doing `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    setters!(detail: Option<String>, status: AnswerStepStatus, duration_ms: Option<u64>);
}

/// Every string the tabs say; `{n}` stands for a count.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AnswerTabsLabels {
    /// "Answer".
    pub answer: String,
    /// "Sources".
    pub sources: String,
    /// "Images".
    pub images: String,
    /// "Steps".
    pub steps: String,
    /// "1 source".
    pub source_one: String,
    /// "{n} sources".
    pub source_other: String,
    /// "1 image".
    pub image_one: String,
    /// "{n} images".
    pub image_other: String,
    /// "1 step".
    pub step_one: String,
    /// "{n} steps".
    pub step_other: String,
    /// The Sources tab with none.
    pub no_sources: String,
    /// The Images tab with none.
    pub no_images: String,
    /// The Steps tab with none.
    pub no_steps: String,
    /// A finished step, in words.
    pub done: String,
    /// A running step.
    pub running: String,
    /// A step still to come.
    pub up_next: String,
    /// A failed step.
    pub failed: String,
    /// What a stopped answer says when the caller gives no error.
    pub error: String,
    /// "Retry answer".
    pub retry: String,
}

impl Default for AnswerTabsLabels {
    fn default() -> Self {
        Self {
            answer: "Answer".to_owned(),
            sources: "Sources".to_owned(),
            images: "Images".to_owned(),
            steps: "Steps".to_owned(),
            source_one: "1 source".to_owned(),
            source_other: "{n} sources".to_owned(),
            image_one: "1 image".to_owned(),
            image_other: "{n} images".to_owned(),
            step_one: "1 step".to_owned(),
            step_other: "{n} steps".to_owned(),
            no_sources: "No sources for this question.".to_owned(),
            no_images: "No images came back for this question.".to_owned(),
            no_steps: "No steps yet.".to_owned(),
            done: "Done".to_owned(),
            running: "Running".to_owned(),
            up_next: "Up next".to_owned(),
            failed: "Failed".to_owned(),
            error: "The answer stopped before it finished.".to_owned(),
            retry: "Retry answer".to_owned(),
        }
    }
}

impl AnswerTabsLabels {
    setters!(
        answer: String,
        sources: String,
        images: String,
        steps: String,
        source_one: String,
        source_other: String,
        image_one: String,
        image_other: String,
        step_one: String,
        step_other: String,
        no_sources: String,
        no_images: String,
        no_steps: String,
        done: String,
        running: String,
        up_next: String,
        failed: String,
        error: String,
        retry: String,
    );

    /// `n` of a tab's things, in words.
    fn count(&self, tab: AnswerTab, n: usize) -> String {
        let (one, other) = match tab {
            AnswerTab::Answer => return String::new(),
            AnswerTab::Sources => (&self.source_one, &self.source_other),
            AnswerTab::Images => (&self.image_one, &self.image_other),
            AnswerTab::Steps => (&self.step_one, &self.step_other),
        };
        if n == 1 {
            one.clone()
        } else {
            other.replace("{n}", &n.to_string())
        }
    }

    fn name(&self, tab: AnswerTab) -> String {
        match tab {
            AnswerTab::Answer => self.answer.clone(),
            AnswerTab::Sources => self.sources.clone(),
            AnswerTab::Images => self.images.clone(),
            AnswerTab::Steps => self.steps.clone(),
        }
    }

    fn step_status(&self, s: AnswerStepStatus) -> String {
        match s {
            AnswerStepStatus::Done => self.done.clone(),
            AnswerStepStatus::Running => self.running.clone(),
            AnswerStepStatus::Pending => self.up_next.clone(),
            AnswerStepStatus::Failed => self.failed.clone(),
        }
    }
}

/// `answer` with each `[n]` (1 to `count`) made a citation link the tabs catch.
#[must_use]
pub fn cite_links(answer: &str, count: usize) -> String {
    let mut out = String::with_capacity(answer.len());
    let mut rest = answer;
    while let Some(open) = rest.find('[') {
        let (before, from) = rest.split_at(open);
        out.push_str(before);
        let after = from.get(1..).unwrap_or("");
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        let closes = after.get(digits.len()..).is_some_and(|s| s.starts_with(']'));
        let followed = after
            .get(digits.len().saturating_add(1)..)
            .is_some_and(|s| s.starts_with('('));
        match digits.parse::<usize>() {
            Ok(n) if closes && !followed && (1..=count).contains(&n) && digits.len() <= 3 => {
                out.push_str(&format!("[{n}]({CITE}{n})"));
                rest = after.get(digits.len().saturating_add(1)..).unwrap_or("");
            }
            _ => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// One response in tabs.
#[must_use = "answer tabs do nothing until they are placed"]
pub struct AnswerTabs {
    answer: Value<String>,
    status: Value<AnswerStatus>,
    sources: Option<Value<Vec<Source>>>,
    images: Option<Value<Vec<AnswerImage>>>,
    steps: Option<Value<Vec<AnswerStep>>>,
    value: Bind<AnswerTab>,
    query: Option<Value<String>>,
    max_height: Option<f32>,
    error: Option<Value<String>>,
    on_retry: Option<Callback<()>>,
    on_open: Option<Callback<String>>,
    loading: Value<bool>,
    labels: AnswerTabsLabels,
}

/// The response `answer` (Markdown; `[1]` cites the first source) in tabs.
pub fn answer_tabs<M>(answer: impl IntoValue<String, M>) -> AnswerTabs {
    AnswerTabs {
        answer: answer.into_value(),
        status: Value::Fixed(AnswerStatus::Done),
        sources: None,
        images: None,
        steps: None,
        value: Bind::default_value(AnswerTab::Answer),
        query: None,
        max_height: None,
        error: None,
        on_retry: None,
        on_open: None,
        loading: Value::Fixed(false),
        labels: AnswerTabsLabels::default(),
    }
}

impl AnswerTabs {
    /// Where the response is (a value or a closure).
    pub fn status<M>(mut self, status: impl IntoValue<AnswerStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// The Sources tab's list; without it there is no Sources tab.
    pub fn sources<M>(mut self, sources: impl IntoValue<Vec<Source>, M>) -> Self {
        self.sources = Some(sources.into_value());
        self
    }

    /// The Images tab's list; without it there is no Images tab.
    pub fn images<M>(mut self, images: impl IntoValue<Vec<AnswerImage>, M>) -> Self {
        self.images = Some(images.into_value());
        self
    }

    /// The Steps tab's list; without it there is no Steps tab.
    pub fn steps<M>(mut self, steps: impl IntoValue<Vec<AnswerStep>, M>) -> Self {
        self.steps = Some(steps.into_value());
        self
    }

    /// The open tab is the caller's, both ways.
    pub fn value(mut self, tab: impl Into<Model<AnswerTab>>) -> Self {
        self.value = self.value.with_model(tab);
        self
    }

    /// The tab open first, kept by the reader.
    pub fn default_value(mut self, tab: AnswerTab) -> Self {
        self.value = self.value.with_default(tab);
        self
    }

    /// Hears every switch.
    pub fn on_value_change(mut self, f: impl Into<Callback<AnswerTab>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// A heading above the tabs.
    pub fn query<M>(mut self, query: impl IntoValue<String, M>) -> Self {
        self.query = Some(query.into_value());
        self
    }

    /// Panels scroll inside this height.
    pub fn max_height(mut self, px: f32) -> Self {
        self.max_height = Some(px);
        self
    }

    /// What a stopped answer says (a value or a closure).
    pub fn error<M>(mut self, words: impl IntoValue<String, M>) -> Self {
        self.error = Some(words.into_value());
        self
    }

    /// Asked to answer again; shows Retry answer when stopped.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Opens a source's or an image's page (gui opens no addresses).
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }

    /// Gray placeholders while nothing is known.
    pub fn loading<M>(mut self, loading: impl IntoValue<bool, M>) -> Self {
        self.loading = loading.into_value();
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: AnswerTabsLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// What the parts share.
#[derive(Clone, Copy)]
struct State {
    c: ChatcnHandle,
    tabs: Tabs<AnswerTab>,
    status: Computed<AnswerStatus>,
    sources: Computed<Vec<Source>>,
    images: Computed<Vec<AnswerImage>>,
    steps: Computed<Vec<AnswerStep>>,
    /// The source a citation asked for, and how many jumps there were.
    jump: Signal<(u64, Option<usize>)>,
    /// The last selection came from a pointer: the underline slides.
    slide: Signal<bool>,
}

impl State {
    fn count(self, tab: AnswerTab) -> usize {
        match tab {
            AnswerTab::Answer => 0,
            AnswerTab::Sources => self.sources.with(Vec::len),
            AnswerTab::Images => self.images.with(Vec::len),
            AnswerTab::Steps => self.steps.with(Vec::len),
        }
    }

    fn running(self) -> bool {
        self.steps
            .with(|s| s.iter().any(|s| s.status == AnswerStepStatus::Running))
    }
}

impl IntoElement for AnswerTabs {
    fn into_element(self) -> Element {
        let Self {
            answer,
            status,
            sources,
            images,
            steps,
            value,
            query,
            max_height,
            error,
            on_retry,
            on_open,
            loading,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let mut shown = vec![AnswerTab::Answer];
            shown.extend(sources.is_some().then_some(AnswerTab::Sources));
            shown.extend(images.is_some().then_some(AnswerTab::Images));
            shown.extend(steps.is_some().then_some(AnswerTab::Steps));
            let s1 = status.clone();
            let (src, img, stp) = (sources.clone(), images.clone(), steps.clone());
            let tabs = Tabs::new(
                once::use_model(value.clone()),
                || TabsOptions::default().keep_mounted(true),
                use_direction(None),
            );
            let st = State {
                c,
                tabs,
                status: Computed::new(move || crate::read(&s1)),
                sources: Computed::new(move || src.as_ref().map(crate::read).unwrap_or_default()),
                images: Computed::new(move || img.as_ref().map(crate::read).unwrap_or_default()),
                steps: Computed::new(move || stp.as_ref().map(crate::read).unwrap_or_default()),
                jump: Signal::new((0, None)),
                slide: Signal::new(true),
            };
            let l1 = loading.clone();
            let is_loading = Computed::new(move || crate::read(&l1));
            let heading = query.clone().map(|q| {
                text_bound(move || crate::read(&q))
                    .named("answer-tabs-query")
                    .role(Role::Heading)
                    .aria_level(2_usize)
                    .text_size(17.0)
                    .line_height(LineHeight::Px(24.0))
                    .font_weight(600)
                    .text_color(move || c.get().fg)
            });
            let list = tab_list(st, &shown, &labels);
            let open = on_open.clone();
            let panels = gui::stack(|lay| {
                let top = Place {
                    x: Place2::Start,
                    y: Place2::Start,
                };
                let frame = move |d: Div| match max_height {
                    Some(h) => d.max_height(h).overflow_y(Overflow::Scroll),
                    None => d,
                };
                for tab in &shown {
                    let body = match tab {
                        AnswerTab::Answer => {
                            answer_panel(st, answer.clone(), error.clone(), on_retry.clone(), labels.clone())
                        }
                        AnswerTab::Sources => sources_panel(st, open.clone(), labels.clone()),
                        AnswerTab::Images => images_panel(st, open.clone(), labels.clone()),
                        AnswerTab::Steps => steps_panel(st, labels.clone()),
                    };
                    let panel = frame(
                        div()
                            .named("answer-tabs-panel")
                            .width(pct(100.0))
                            .min_width(0.0)
                            .padding_top(16.0)
                            .child(body),
                    );
                    lay.child(top, tabs.panel(panel, tab));
                }
            })
            .named("answer-tabs-panels")
            .width(pct(100.0));
            let skeleton = show(
                move || is_loading.get(),
                move || {
                    let bar = move |w: Length, h: f32| {
                        div()
                            .width(w)
                            .height(h)
                            .radius(move || c.get().radius.sm)
                            .background(move || c.get().fill)
                    };
                    div()
                        .named("answer-tabs-loading")
                        .aria_hidden(true)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(12.0)
                        .child(bar(Length::Px(328.0), 24.0))
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(20.0)
                                .padding_bottom(12.0)
                                .border_bottom(1.0)
                                .border_color(move || c.get().border)
                                .child(bar(Length::Px(64.0), 14.0))
                                .child(bar(Length::Px(80.0), 14.0))
                                .child(bar(Length::Px(64.0), 14.0)),
                        )
                        .child(bar(pct(100.0), 14.0))
                        .child(bar(pct(92.0), 14.0))
                        .child(bar(pct(96.0), 14.0))
                        .child(bar(pct(50.0), 14.0))
                },
            );
            let content = div()
                .named("answer-tabs-body")
                .display(move || if is_loading.get() { Display::None } else { Display::Flex })
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .children(heading)
                .child(list)
                .child(panels);
            div()
                .named("answer-tabs")
                .width(pct(100.0))
                .min_width(0.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(skeleton)
                .child(content)
        })
        .into_element()
    }
}

/// The glyph of a tab.
const fn glyph_of(tab: AnswerTab) -> Icon {
    match tab {
        AnswerTab::Answer => Icon::AlignLeft,
        AnswerTab::Sources => Icon::Globe,
        AnswerTab::Images => Icon::Image,
        AnswerTab::Steps => Icon::ListChecks,
    }
}

/// The row of tabs with its sliding underline.
fn tab_list(st: State, shown: &[AnswerTab], labels: &AnswerTabsLabels) -> Div {
    let c = st.c;
    let tabs = st.tabs;
    let triggers: Vec<Div> = shown
        .iter()
        .map(|&tab| {
            let focus = FocusHandle::new();
            let selected = tabs.selection(&tab);
            let (l1, l2) = (labels.clone(), labels.clone());
            let name = move || {
                let n = st.count(tab);
                let words = l1.count(tab, n);
                if tab == AnswerTab::Answer || words.is_empty() {
                    l1.name(tab)
                } else {
                    format!("{}, {words}", l1.name(tab))
                }
            };
            let i = Interaction::new();
            let d = div()
                .named("answer-tab")
                .interaction(i)
                .aria_label(move || Some(name()))
                .display(Display::Flex)
                .align_items(Align::Center)
                .column_gap(6.0)
                .height(40.0)
                .text_size(14.0)
                .icon_size(14.0)
                .font_weight(move || if selected.get() { 500 } else { 400 })
                .text_color(move || {
                    if selected.get() || i.hovered() {
                        c.get().fg
                    } else {
                        c.get().fg_muted
                    }
                })
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .cursor(Cursor::Pointer)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_mouse_down(move |_| st.slide.set(true))
                .on_key_down(move |_| {
                    st.slide.set(false);
                    false
                })
                .child(icon(glyph_of(tab)).aria_hidden(true).flex_shrink(0.0))
                .child(text(l2.name(tab)).aria_hidden(true));
            let d = match tab {
                AnswerTab::Answer => d.child(show(
                    move || st.status.get() == AnswerStatus::Streaming,
                    move || {
                        div()
                            .named("answer-tab-streaming")
                            .aria_hidden(true)
                            .size(6.0)
                            .margin_left(2.0)
                            .radius(1.5)
                            .background(move || c.get().fg)
                            .animation(motion::blink())
                    },
                )),
                _ => d
                    .child(
                        text_bound(move || {
                            let n = st.count(tab);
                            // No count for no steps, nor for nothing found yet while searching.
                            if n == 0 && (tab == AnswerTab::Steps || st.status.get() == AnswerStatus::Pending) {
                                String::new()
                            } else {
                                n.to_string()
                            }
                        })
                        .named("answer-tab-count")
                        .aria_hidden(true)
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle),
                    )
                    .child(show(
                        move || tab == AnswerTab::Steps && st.running(),
                        move || {
                            spinner()
                                .named("answer-tab-spinner")
                                .aria_hidden(true)
                                .size(12.0)
                                .text_color(move || c.get().status.blue.fg)
                        },
                    )),
            };
            tabs.trigger(d, tab, Availability::Enabled, focus)
        })
        .collect();
    let slide = st.slide;
    tabs.list(
        div()
            .named("answer-tabs-list")
            .position(Position::Relative)
            .display(Display::Flex)
            .column_gap(20.0)
            .overflow_x(Overflow::Scroll)
            .overflow_y(Overflow::Hidden)
            .border_bottom(1.0)
            .border_color(move || c.get().border),
    )
    .children(triggers)
    .child(
        tabs.indicator_part(
            div()
                .named("answer-tabs-underline")
                .aria_hidden(true)
                .bottom(-1.0)
                .height(2.0)
                .background(move || c.get().fg)
                .transition(Properties::ALL)
                .duration_ms(move || if slide.get() && !motion::reduced() { 200.0 } else { 0.0 })
                .ease(motion::EASE_OUT),
        ),
    )
}

/// The Answer panel: the Markdown with its citations, the skeleton while searching, the stop and retry.
fn answer_panel(
    st: State,
    answer: Value<String>,
    error: Option<Value<String>>,
    on_retry: Option<Callback<()>>,
    labels: AnswerTabsLabels,
) -> Div {
    let c = st.c;
    let count = st.sources;
    let text = Computed::new(move || cite_links(&crate::read(&answer), count.with(Vec::len)));
    let tabs = st.tabs;
    let jump = st.jump;
    let on_cite: Callback<String> = Callback::new(move |url: String| {
        let Some(n) = url.strip_prefix(CITE).and_then(|n| n.parse::<usize>().ok()) else {
            return;
        };
        tabs.select(AnswerTab::Sources);
        jump.update(|(gen_, at)| {
            *gen_ = gen_.wrapping_add(1);
            *at = Some(n.saturating_sub(1));
        });
    });
    let is_cite: Rc<dyn Fn(&str) -> bool> = Rc::new(|url: &str| url.starts_with(CITE));
    let retry_label = labels.retry.clone();
    let err_words = move || error.as_ref().map_or_else(|| labels.error.clone(), crate::read);
    div()
        .named("answer-tabs-answer")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .child(show(
            move || st.status.get() == AnswerStatus::Pending,
            move || {
                div()
                    .named("answer-tabs-pending")
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(10.0)
                    .children([100.0, 94.0, 60.0].map(|w| {
                        div()
                            .width(pct(w))
                            .height(12.0)
                            .radius(6.0)
                            .background(move || c.get().fill)
                    }))
            },
        ))
        .child(markdown(
            MarkdownProps::default()
                .text(move || text.get())
                .streaming(move || st.status.get() == AnswerStatus::Streaming)
                .on_link(Some(on_cite))
                .on_link_check(Some(is_cite)),
        ))
        .child(show(
            move || st.status.get() == AnswerStatus::Error,
            move || {
                let on_retry = on_retry.clone();
                let err_words = err_words.clone();
                div()
                    .named("answer-tabs-error")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .align_items(Align::Start)
                    .gap(10.0)
                    .child(
                        div()
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .column_gap(6.0)
                            .text_size(13.0)
                            .icon_size(14.0)
                            .text_color(move || c.get().status.red.fg)
                            .child(icon(Icon::CircleAlert).aria_hidden(true).flex_shrink(0.0))
                            .child(text_bound(err_words)),
                    )
                    .children(on_retry.map(|f| {
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("answer-tabs-retry")
                            .icon_start(icon(Icon::RotateCcw))
                            .child(retry_label.clone())
                            .on_click(move |_| call(Some(&f), ()))
                    }))
            },
        ))
}

/// A quiet line for an empty tab.
fn empty(c: ChatcnHandle, name: &'static str, words: String) -> Div {
    div()
        .named(name)
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
        .child(text(words))
}

/// Rows of a list whose items arrived after `first` rise in.
fn arrived(el: Div, fresh: bool) -> Div {
    if fresh { el.animation(rise(4.0, 0.18)) } else { el }
}

/// The Sources panel: a numbered list; a citation highlights and focuses its source.
fn sources_panel(st: State, on_open: Option<Callback<String>>, labels: AnswerTabsLabels) -> Div {
    let c = st.c;
    let list = st.sources;
    let first = list.with_untracked(Vec::len);
    let lit = Computed::new(move || st.jump.get().1);
    div()
        .named("answer-tabs-sources")
        .child(show(move || list.with(Vec::is_empty), {
            let w = labels.no_sources;
            move || empty(c, "answer-tabs-no-sources", w.clone())
        }))
        .child(
            div()
                .role(Role::List)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .child(each(
                    move || (0..list.with(Vec::len)).collect::<Vec<_>>(),
                    |i: &usize| *i,
                    move |row| {
                        let i = row.key();
                        let focus = FocusHandle::new();
                        let open = on_open.clone();
                        let _jump = gui::watch(
                            move || st.jump.get(),
                            move |(_, at), _| {
                                if *at == Some(i) {
                                    // Once the panel shows: a hidden node takes no focus.
                                    gui::component::after_layout(move || focus.focus());
                                }
                            },
                        );
                        let get =
                            move |f: &dyn Fn(&Source) -> String| list.with(|l| l.get(i).map(f).unwrap_or_default());
                        let name = move || {
                            format!(
                                "Source {}: {}, {}",
                                i.saturating_add(1),
                                get(&Source::shown_title),
                                get(&Source::shown_domain)
                            )
                        };
                        let it = Interaction::new();
                        let el = div()
                            .named("answer-tabs-source")
                            .role(Role::ListItem)
                            .interaction(it)
                            .track_focus(focus)
                            .focusable()
                            .aria_label(move || Some(name()))
                            .display(Display::Flex)
                            .column_gap(12.0)
                            .padding(8.0)
                            .padding_left(16.0)
                            .radius(move || c.get().radius.md)
                            .cursor(Cursor::Pointer)
                            .background(move || {
                                if lit.get() == Some(i) {
                                    Some(c.get().fill_active)
                                } else if it.hovered() {
                                    Some(c.get().fill_hover)
                                } else {
                                    None
                                }
                            })
                            .transition(Properties::COLORS)
                            .duration_ms(motion::FAST * 1000.0)
                            .ring(move || it.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click({
                                let open = open.clone();
                                move |_| {
                                    let url = list.with_untracked(|l| l.get(i).map(|s| s.url.clone()));
                                    if let Some(url) = url {
                                        call(open.as_ref(), url);
                                    }
                                }
                            })
                            .on_key_down(move |ev| {
                                if !ev.is(NamedKey::Enter) {
                                    return false;
                                }
                                let url = list.with_untracked(|l| l.get(i).map(|s| s.url.clone()));
                                if let Some(url) = url {
                                    call(open.as_ref(), url);
                                }
                                true
                            })
                            .child(
                                text(format!("{}", i.saturating_add(1)))
                                    .aria_hidden(true)
                                    .width(14.0)
                                    .flex_shrink(0.0)
                                    .text_size(12.0)
                                    .line_height(LineHeight::Px(20.0))
                                    .tabular_nums(true)
                                    .text_color(move || c.get().fg_subtle),
                            )
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .gap(2.0)
                                    .min_width(0.0)
                                    .flex_grow(1.0)
                                    .child(
                                        div()
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .column_gap(8.0)
                                            .min_height(20.0)
                                            .child(letter_tile(
                                                c,
                                                move || initial(&get(&Source::shown_domain)),
                                                move || list.with(|l| l.get(i).and_then(|s| s.favicon.clone())),
                                            ))
                                            .child(
                                                text_bound(move || get(&Source::shown_domain))
                                                    .text_size(12.0)
                                                    .truncate(true)
                                                    .text_color(move || c.get().fg_subtle),
                                            ),
                                    )
                                    .child(
                                        text_bound(move || get(&Source::shown_title))
                                            .text_size(14.0)
                                            .line_height(LineHeight::Px(20.0))
                                            .font_weight(500)
                                            .text_color(move || c.get().fg),
                                    )
                                    .child(
                                        text_bound(move || get(&|s: &Source| s.snippet.clone().unwrap_or_default()))
                                            .text_size(13.0)
                                            .line_height(LineHeight::Px(20.0))
                                            .line_clamp(2)
                                            .text_color(move || c.get().fg_muted),
                                    ),
                            );
                        arrived(el, i >= first)
                    },
                )),
        )
}

/// The Images panel: a 2 or 3 column grid.
fn images_panel(st: State, on_open: Option<Callback<String>>, labels: AnswerTabsLabels) -> Div {
    let c = st.c;
    let list = st.images;
    let first = list.with_untracked(Vec::len);
    let width = Signal::new(0.0_f32);
    div()
        .named("answer-tabs-images")
        .child(show(move || list.with(Vec::is_empty), {
            let w = labels.no_images;
            move || empty(c, "answer-tabs-no-images", w.clone())
        }))
        .child(
            div()
                .role(Role::List)
                .display(Display::Grid)
                .grid_columns(move || Tracks::repeat(if width.get() >= 480.0 { 3 } else { 2 }, Track::Fr(1.0)))
                .gap(8.0)
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    if (width.get_untracked() - b.width).abs() > 0.5 {
                        width.set(b.width);
                    }
                })
                .child(each(
                    move || (0..list.with(Vec::len)).collect::<Vec<_>>(),
                    |i: &usize| *i,
                    move |row| {
                        let i = row.key();
                        let get = move || list.with(|l| l.get(i).cloned().unwrap_or_default());
                        let open = on_open.clone();
                        let it = Interaction::new();
                        let pic = gui::component::dynamic_view(
                            move || Pic(list.with(|l| l.get(i).and_then(|p| p.source.clone()))),
                            move |p: &Pic| match &p.0 {
                                Some(src) => image(src.clone()).width(pct(100.0)).height(pct(100.0)).into_element(),
                                None => div().into_element(),
                            },
                        );
                        let el = div()
                            .named("answer-tabs-image")
                            .role(Role::ListItem)
                            .interaction(it)
                            .focusable()
                            .aria_label(move || Some(get().alt))
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(4.0)
                            .min_width(0.0)
                            .cursor(Cursor::Pointer)
                            .ring(move || it.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| {
                                if let Some(url) = list.with_untracked(|l| l.get(i).and_then(|p| p.url.clone())) {
                                    call(open.as_ref(), url);
                                }
                            })
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .width(pct(100.0))
                                    .aspect_ratio(4.0 / 3.0)
                                    .radius(move || c.get().radius.md)
                                    .overflow(Overflow::Hidden)
                                    .background(move || c.get().fill)
                                    .child(pic),
                            )
                            .child(
                                text_bound(move || get().shown_domain())
                                    .aria_hidden(true)
                                    .text_size(12.0)
                                    .truncate(true)
                                    .text_color(move || c.get().fg_subtle),
                            );
                        arrived(el, i >= first)
                    },
                )),
        )
}

/// A site's first letter, as the kit's source tiles show it.
fn initial(domain: &str) -> String {
    domain
        .trim_start_matches("www.")
        .chars()
        .find(|c| c.is_alphanumeric())
        .map_or_else(|| "·".to_owned(), |c| c.to_uppercase().collect())
}

/// A 16 px tile: the favicon, or the site's first letter on gray. Decorative.
fn letter_tile(
    c: ChatcnHandle,
    letter: impl Fn() -> String + 'static,
    favicon: impl Fn() -> Option<ImageSource> + 'static,
) -> Div {
    let letter = Rc::new(letter);
    div()
        .named("source-tile")
        .aria_hidden(true)
        .size(16.0)
        .flex_shrink(0.0)
        .radius(move || c.get().radius.xs)
        .overflow(Overflow::Hidden)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .background(move || c.get().fill_active)
        .text_color(move || c.get().fg_muted)
        .text_size(10.0)
        .font_weight(600)
        .child(gui::component::dynamic_view(
            move || Pic(favicon()),
            move |pic: &Pic| match &pic.0 {
                Some(src) => image(src.clone()).size(16.0).into_element(),
                None => {
                    let letter = Rc::clone(&letter);
                    text_bound(move || letter()).into_element()
                }
            },
        ))
}

/// A picture as a key: two are the same when equal.
#[derive(Clone, Debug, PartialEq)]
struct Pic(Option<ImageSource>);

impl Eq for Pic {}

/// The Steps panel: what the search did, each step's status in words.
fn steps_panel(st: State, labels: AnswerTabsLabels) -> Div {
    let c = st.c;
    let list = st.steps;
    div()
        .named("answer-tabs-steps")
        .child(show(move || list.with(Vec::is_empty), {
            let w = labels.no_steps.clone();
            move || empty(c, "answer-tabs-no-steps", w.clone())
        }))
        .child(
            div()
                .role(Role::List)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(each(
                    move || list.with(|l| l.iter().map(|s| s.id.clone()).collect::<Vec<_>>()),
                    String::clone,
                    move |row| {
                        let id = row.key();
                        let id2 = id.clone();
                        let step = Computed::new(move || {
                            list.with(|l| l.iter().find(|s| s.id == id2).cloned().unwrap_or_default())
                        });
                        let last = Computed::new(move || list.with(|l| l.last().is_some_and(|s| s.id == id)));
                        let words = labels.clone();
                        let status = Computed::new(move || step.with(|s| s.status));
                        div()
                            .named("answer-tabs-step")
                            .role(Role::ListItem)
                            .aria_label(move || {
                                Some(step.with(|s| format!("{}: {}", words.step_status(s.status), s.label)))
                            })
                            .display(Display::Flex)
                            .column_gap(12.0)
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .align_items(Align::Center)
                                    .flex_shrink(0.0)
                                    .width(16.0)
                                    .child(
                                        div()
                                            .size(16.0)
                                            .margin_top(2.0)
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .justify_content(Justify::Center)
                                            .icon_size(14.0)
                                            .child(gui::component::dynamic_view(
                                                move || status.get(),
                                                move |s: &AnswerStepStatus| step_glyph(c, *s),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .width(1.0)
                                            .flex_grow(1.0)
                                            .min_height(8.0)
                                            .margin_y(4.0)
                                            .background(move || c.get().border)
                                            .opacity(move || if last.get() { 0.0 } else { 1.0 }),
                                    ),
                            )
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .gap(2.0)
                                    .flex_grow(1.0)
                                    .min_width(0.0)
                                    .padding_bottom(14.0)
                                    .child(
                                        text_bound(move || step.with(|s| s.label.clone()))
                                            .aria_hidden(true)
                                            .text_size(14.0)
                                            .line_height(LineHeight::Px(20.0))
                                            .text_color(move || {
                                                if status.get() == AnswerStepStatus::Pending {
                                                    c.get().fg_subtle
                                                } else {
                                                    c.get().fg
                                                }
                                            }),
                                    )
                                    .child(show(
                                        move || step.with(|s| s.detail.is_some()),
                                        move || {
                                            text_bound(move || step.with(|s| s.detail.clone().unwrap_or_default()))
                                                .text_size(13.0)
                                                .line_height(LineHeight::Px(20.0))
                                                .text_color(move || c.get().fg_muted)
                                        },
                                    )),
                            )
                            .child(
                                text_bound(move || {
                                    step.with(|s| {
                                        s.duration_ms
                                            .map(|ms| format_step_duration(Duration::from_millis(ms), false))
                                            .unwrap_or_default()
                                    })
                                })
                                .flex_shrink(0.0)
                                .text_size(12.0)
                                .line_height(LineHeight::Px(20.0))
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_subtle),
                            )
                    },
                )),
        )
}

/// A step's status mark.
fn step_glyph(c: ChatcnHandle, s: AnswerStepStatus) -> Element {
    match s {
        AnswerStepStatus::Done => icon(Icon::Check).text_color(move || c.get().fg_muted).into_element(),
        AnswerStepStatus::Running => spinner()
            .size(14.0)
            .text_color(move || c.get().status.blue.fg)
            .into_element(),
        AnswerStepStatus::Pending => icon(Icon::CircleDashed)
            .text_color(move || c.get().fg_faint)
            .into_element(),
        AnswerStepStatus::Failed => icon(Icon::CircleX)
            .text_color(move || c.get().status.red.fg)
            .into_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citations_become_links_only_in_range() {
        assert_eq!(
            cite_links("a [1]. b [2] [9] [x]", 2),
            "a [1](cite:1). b [2](cite:2) [9] [x]"
        );
        assert_eq!(cite_links("[1](http://x) open [", 3), "[1](http://x) open [");
    }

    #[test]
    fn counts_read_in_words() {
        let l = AnswerTabsLabels::default();
        assert_eq!(l.count(AnswerTab::Sources, 1), "1 source");
        assert_eq!(l.count(AnswerTab::Sources, 6), "6 sources");
    }
}
