//! True-size viewports, shared frame controls, and the flat phone screen.

use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, show};
use gui::list::{ListState, virtual_each};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, NamedKey, Role, Signal, TextField, clock, div, text, text_bound};
use std::{cell::Cell, collections::HashMap, rc::Rc, time::Duration};

/// Logical size of a frame before scaling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameSize {
    /// Width in logical pixels.
    pub width: f32,
    /// Height in logical pixels.
    pub height: f32,
}
impl FrameSize {
    /// Create a logical size.
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}
impl Default for FrameSize {
    fn default() -> Self {
        Self::new(393.0, 852.0)
    }
}

/// Material around a viewport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameBezel {
    /// Bare content.
    None,
    /// One-pixel outline.
    Hairline,
    /// The thin device rim.
    #[default]
    Thin,
}
impl FrameBezel {
    fn px(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Hairline => 1.0,
            Self::Thin => 4.0,
        }
    }
}
/// Width policy for a framed viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrameWidth {
    /// Fit the container up to the native design width.
    Fit,
    /// Requested rendered width, capped at the containing box.
    Pixels(f32),
    /// Fraction of the available width, capped at native scale.
    Fraction(f32),
}
impl Default for FrameWidth {
    fn default() -> Self {
        Self::Fit
    }
}

/// A live GUI subtree passed through a reactive frame prop.
#[derive(Clone)]
pub struct FrameSlot(Rc<Element>);
impl FrameSlot {
    /// Keep this description stable while it is displayed.
    pub fn new(content: impl IntoElement) -> Self {
        Self(Rc::new(content.into_element()))
    }
    /// Build the interactive gallery example.
    pub(super) fn render(&self) -> Element {
        self.0.as_ref().clone()
    }
}
impl PartialEq for FrameSlot {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for FrameSlot {}

impl std::fmt::Debug for FrameSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameSlot").finish_non_exhaustive()
    }
}

/// Options shared by desktop and handheld frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameOptions {
    /// Logical viewport.
    pub viewport: FrameSize,
    /// Drawn width.
    pub width: FrameWidth,
    /// Viewport corner radius in logical pixels.
    pub radius: f32,
    /// Rim treatment.
    pub bezel: FrameBezel,
    /// Safe areas in logical pixels.
    pub safe: Edges<f32>,
}
impl FrameOptions {
    /// Frame options for a desktop application.
    pub fn desktop(width: f32, height: f32) -> Self {
        Self {
            viewport: FrameSize::new(width, height),
            width: FrameWidth::Fit,
            radius: 12.0,
            bezel: FrameBezel::Hairline,
            safe: Edges::all(0.0),
        }
    }
}
impl Default for FrameOptions {
    fn default() -> Self {
        Self {
            viewport: FrameSize::default(),
            width: FrameWidth::Fit,
            radius: 48.0,
            bezel: FrameBezel::Thin,
            safe: Edges {
                top: 59.0,
                right: 0.0,
                bottom: 34.0,
                left: 0.0,
            },
        }
    }
}

/// Safe areas provided to descendants of a frame.
#[derive(Clone, Copy)]
pub struct FrameInsets(Computed<FrameOptions>);
impl FrameInsets {
    /// Read the current insets in a binding.
    pub fn get(self) -> Edges<f32> {
        self.0.with(|p| p.safe)
    }
}

/// Provide inset handling for frame insets.
pub(super) fn inset() -> impl Fn() -> Edges<f32> + Copy {
    let within = gui::use_context::<FrameInsets>();
    move || within.map_or_else(|| Edges::all(0.0), FrameInsets::get)
}

/// Provide positive handling for frame insets.
pub(super) fn positive(value: f32) -> f32 {
    if value.is_finite() { value.max(0.0) } else { 0.0 }
}
/// Provide unit handling for frame insets.
pub(super) fn unit(value: f32) -> f32 {
    positive(value).min(1.0)
}

/// Provide row handling for frame insets.
pub(super) fn row(gap: f32) -> Div {
    div().display(Display::Flex).align_items(Align::Center).gap(gap)
}
/// Provide col handling for frame insets.
pub(super) fn col(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
}
/// Provide panel handling for frame insets.
pub(super) fn panel(gap: f32) -> Div {
    let c = use_chatcn();
    col(gap)
        .padding(12.0)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().card)
        .text_color(move || c.get().fg)
        .border(1.0)
        .border_color(move || c.get().border)
}
/// Provide muted handling for frame insets.
pub(super) fn muted(f: impl Fn() -> String + 'static) -> gui::Text {
    let c = use_chatcn();
    text_bound(f).text_size(12.0).text_color(move || c.get().fg_muted)
}
/// Provide button handling for frame insets.
pub(super) fn button(
    name: &'static str,
    label: impl Fn() -> String + 'static,
    disabled: impl Fn() -> bool + 'static,
    click: impl Fn() + 'static,
) -> Element {
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .disabled(disabled)
        .on_click(move |_| click())
        .child(text_bound(label))
        .into_element()
}
/// Provide slot handling for frame insets.
pub(super) fn slot(f: impl Fn() -> Option<FrameSlot> + 'static) -> impl IntoElement {
    dynamic_view(f, |part| part.as_ref().map(FrameSlot::render))
}

/// Drawn, editable or absent composer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameComposer {
    /// Decorative placeholder.
    #[default]
    Static,
    /// Editable draft.
    Live,
    /// No composer.
    None,
}
/// Provide composer handling for frame composer.
pub(super) fn composer(
    name: &'static str,
    mode: impl Fn() -> FrameComposer + 'static,
    placeholder: impl Fn() -> String + Copy + 'static,
    handler: impl Fn() -> Option<Callback<String>> + Copy + 'static,
    command_enter: bool,
) -> impl IntoElement {
    dynamic_view(mode, move |mode| match mode {
        FrameComposer::None => Element::Empty,
        FrameComposer::Static => panel(0.0).aria_hidden(true).child(muted(placeholder)).into_element(),
        FrameComposer::Live => {
            let field = TextField::new("");
            let guard = crate::evals::scores_parts::OnePress::new(|| ());
            let send = move || {
                if field.edit.with_untracked(|e| e.preedit().is_some()) {
                    return;
                }
                let value = field.text();
                if value.trim().is_empty() {
                    return;
                }
                guard.run(|| {
                    if let Some(cb) = handler()
                        && cb.call(value.clone()).is_some()
                        && field.is_alive()
                        && field.text() == value
                    {
                        field.set_text("");
                    }
                });
            };
            row(6.0)
                .child(
                    shadcn::textarea()
                        .field(field)
                        .placeholder(placeholder)
                        .named(name)
                        .map(move |input| {
                            input
                                .flex_grow(1.0)
                                .aria_label(move || Some(placeholder()))
                                .on_key_down(move |ev| {
                                    if ev.is(NamedKey::Enter)
                                        && !ev.modifiers.shift
                                        && !ev.modifiers.alt
                                        && ev.modifiers.primary() == command_enter
                                        && !field.edit.with_untracked(|e| e.preedit().is_some())
                                    {
                                        send();
                                        true
                                    } else {
                                        false
                                    }
                                })
                        }),
                )
                .child(button(
                    "frame-composer-send",
                    move || if command_enter { "Comment" } else { "Send" }.into(),
                    move || field.with_value(|s| s.trim().is_empty()),
                    send,
                ))
                .into_element()
        }
    })
}

/// Display of the address bar in desktop frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameChrome {
    /// Show the browser controls.
    #[default]
    Browser,
    /// Start with the content.
    None,
}
/// Provide chrome handling for frame chrome.
pub(super) fn chrome(
    mode: impl Fn() -> FrameChrome + 'static,
    address: impl Fn() -> String + Copy + 'static,
) -> impl IntoElement {
    let c = use_chatcn();
    show(
        move || mode() == FrameChrome::Browser,
        move || {
            row(8.0)
                .padding_x(12.0)
                .height(38.0)
                .flex_shrink(0.0)
                .role(Role::Group)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().surface)
                .child(text("●  ●  ●").aria_hidden(true).text_color(move || c.get().fg_subtle))
                .child(
                    row(0.0)
                        .flex_grow(1.0)
                        .justify_content(Justify::Center)
                        .height(25.0)
                        .radius(move || c.get().radius.sm)
                        .background(move || c.get().inset)
                        .child(muted(address).truncate(true)),
                )
        },
    )
}

/// Provide windowed handling for frame chrome.
pub(super) fn windowed<T: Clone + Default + PartialEq + 'static>(
    list: ListState,
    data: Computed<Vec<T>>,
    key: impl Fn(&T) -> &str + Copy + 'static,
    render: impl Fn(Computed<T>) -> Div + 'static,
) -> Div {
    let indices = Computed::new(move || {
        data.with(|rows| {
            rows.iter()
                .enumerate()
                .map(|(i, row)| (key(row).to_owned(), i))
                .collect::<HashMap<_, _>>()
        })
    });
    virtual_each(
        &list,
        move || data.with(|rows| u64::try_from(rows.len()).unwrap_or(u64::MAX)),
        move |i| {
            data.with(|rows| {
                usize::try_from(i)
                    .ok()
                    .and_then(|i| rows.get(i))
                    .map_or(0, |row| gui::key_of(key(row)))
            })
        },
        move |row| {
            let id = data
                .with_untracked(|rows| {
                    usize::try_from(row.index_untracked())
                        .ok()
                        .and_then(|i| rows.get(i))
                        .map(|v| key(v).to_owned())
                })
                .unwrap_or_default();
            render(Computed::new(move || {
                let i = indices.with(|indices| indices.get(&id).copied());
                data.with(|rows| i.and_then(|i| rows.get(i)).cloned().unwrap_or_default())
            }))
        },
    )
}

/// A viewport that lays out children at full logical size before scaling their presentation.
pub fn frame_viewport<M>(options: impl IntoValue<FrameOptions, M>, children: impl IntoElement) -> Element {
    let options = options.into_value();
    let children = children.into_element();
    component(move || {
        let data = Computed::new(move || read(&options));
        let available = Signal::new(None::<f32>);
        let c = use_chatcn();
        gui::provide(FrameInsets(data));
        let native = move || {
            data.with(|p| {
                FrameSize::new(
                    positive(p.viewport.width).max(1.0),
                    positive(p.viewport.height).max(1.0),
                )
            })
        };
        let requested = move || {
            data.with(|p| match p.width {
                FrameWidth::Fit => Length::Fraction(1.0),
                FrameWidth::Pixels(width) => Length::Px(positive(width)),
                FrameWidth::Fraction(width) => Length::Fraction(unit(width)),
            })
        };
        let max_width = move || {
            data.with(|p| match p.width {
                FrameWidth::Pixels(_) => Length::Fraction(1.0),
                _ => Length::Px(native().width),
            })
        };
        let scale = move || {
            available.get().unwrap_or_else(|| match requested() {
                Length::Px(width) => width,
                Length::Fraction(fraction) => native().width * fraction,
                _ => native().width,
            }) / native().width
        };
        let radius = move || data.with(|p| positive(p.radius) * scale());
        col(0.0)
            .align_items(Align::Center)
            .width(pct(100.0))
            .min_width(0.0)
            .child(
                div()
                    .named("frame-viewport")
                    .position(Position::Relative)
                    .width(requested)
                    .max_width(max_width)
                    .aspect_ratio(move || native().width / native().height)
                    .on_measured(move |gui::Placed { bounds: b, .. }| available.set(Some(b.width)))
                    .radius(radius)
                    .background(move || c.get().bg)
                    .overflow(Overflow::Hidden)
                    .border(move || data.with(|p| p.bezel.px()))
                    .border_color(move || c.get().border_strong)
                    .child(
                        div()
                            .named("frame-logical-screen")
                            .position(Position::Absolute)
                            .top(0.0)
                            .left(0.0)
                            .width(move || native().width)
                            .height(move || native().height)
                            .origin(Origin::At([Calc::px(0.0), Calc::px(0.0)]))
                            .scale(scale)
                            .child(children),
                    ),
            )
    })
    .into_element()
}

/// Status bar content override.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FrameStatusBar {
    /// Time and system glyphs.
    #[default]
    System,
    /// No top bar.
    Hidden,
    /// Caller-supplied content.
    Custom(FrameSlot),
}

/// Configuration for PlainScreen.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PlainScreenProps {
    /// The frame.
    pub frame: FrameOptions,
    /// The status bar.
    pub status_bar: FrameStatusBar,
    /// The screen name.
    pub screen_name: Option<&'static str>,
}
impl Default for PlainScreenProps {
    fn default() -> Self {
        Self {
            frame: Default::default(),
            status_bar: Default::default(),
            screen_name: Default::default(),
        }
    }
}
impl PlainScreenProps {
    setters!(frame: FrameOptions, status_bar: FrameStatusBar, screen_name: Option<&'static str>);
}

/// Draw a flat phone screen with a status bar and home indicator.
pub fn plain_screen<M>(props: impl IntoValue<PlainScreenProps, M>, children: impl IntoElement) -> Element {
    let props = props.into_value();
    let children = children.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let name = gui::untrack(|| data.with(|p| p.screen_name)).unwrap_or("plain-screen");
        frame_viewport(
            move || data.with(|p| p.frame),
            div()
                .named(name)
                .position(Position::Relative)
                .size(pct(100.0))
                .child(children)
                .child(
                    div()
                        .position(Position::Absolute)
                        .top(10.0)
                        .left(28.0)
                        .right(24.0)
                        .aria_hidden(true)
                        .pass_through()
                        .child(dynamic_view(
                            move || data.with(|p| p.status_bar.clone()),
                            move |which| match which {
                                FrameStatusBar::System => row(10.0)
                                    .justify_content(Justify::Between)
                                    .text_color(move || c.get().fg)
                                    .font_weight(600)
                                    .child(text("9:41"))
                                    .child(text("▰  ◔  ▬"))
                                    .into_element(),
                                FrameStatusBar::Hidden => Element::Empty,
                                FrameStatusBar::Custom(custom) => custom.render(),
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| p.frame.safe.bottom > 0.0),
                    move || {
                        div()
                            .named("plain-screen-home")
                            .position(Position::Absolute)
                            .bottom(8.0)
                            .left(Length::Fraction(0.5))
                            .translate_x(Calc::fraction(-0.5))
                            .width(132.0)
                            .height(5.0)
                            .radius(3.0)
                            .pass_through()
                            .aria_hidden(true)
                            .background(move || c.get().fg)
                    },
                )),
        )
    })
    .into_element()
}

/// A timed state transformation for a frame story.
#[derive(Clone)]
pub struct FrameStep<T: 'static> {
    /// Time from the previous step.
    pub wait: Duration,
    /// Applies the next change.
    pub set: gui::Derive<T, T>,
}

/// Playback settings for a frame story.
#[derive(Clone, Copy, Debug)]
pub struct FrameScriptOptions {
    /// Start again after the last step.
    pub repeat: bool,
    /// Delay between repetitions.
    pub loop_gap: Duration,
}
impl Default for FrameScriptOptions {
    fn default() -> Self {
        Self {
            repeat: false,
            loop_gap: Duration::from_millis(800),
        }
    }
}

/// The state of a running frame story and an explicit restart action.
#[derive(Clone)]
pub struct FrameScript<T: 'static> {
    /// Current story state.
    pub state: Signal<T>,
    restart: Callback<()>,
}
impl<T: 'static> FrameScript<T> {
    /// Reset to the opening frame and restart the first wait.
    pub fn restart(&self) {
        self.restart.call(());
    }
}
/// Play a deterministic story in the current owner. A pause retains the remaining wait.
pub fn use_frame_script<T: Clone + PartialEq + 'static>(
    initial: T,
    steps: Vec<FrameStep<T>>,
    options: FrameScriptOptions,
    paused: impl Fn() -> bool + 'static,
) -> Signal<T> {
    frame_script(initial, steps, options, paused).state
}

/// Run a frame story with restart control.
pub fn frame_script<T: Clone + PartialEq + 'static>(
    initial: T,
    steps: Vec<FrameStep<T>>,
    options: FrameScriptOptions,
    paused: impl Fn() -> bool + 'static,
) -> FrameScript<T> {
    let state = Signal::new(initial.clone());
    let reset = Signal::new(0_u64);
    let cursor = Signal::new(0_usize);
    let remain = Rc::new(Cell::new(None::<Duration>));
    let deadline = Rc::new(Cell::new(None::<Duration>));
    let timer = Rc::new(Cell::new(None));
    let cleanup = timer.clone();
    gui::on_unmounted(move || {
        if let Some(timer) = cleanup.take() {
            clock::cancel(timer);
        }
    });
    let reset_timer = timer.clone();
    let reset_remain = remain.clone();
    let reset_deadline = deadline.clone();
    let first = initial.clone();
    let restart = Callback::new(move |()| {
        if let Some(id) = reset_timer.take() {
            clock::cancel(id);
        }
        reset_remain.set(None);
        reset_deadline.set(None);
        state.set(first.clone());
        cursor.set(0);
        reset.set(reset.get_untracked().wrapping_add(1));
    });
    let steps = Rc::new(steps);
    let _play = gui::Effect::new(move || {
        let index = cursor.get();
        let _ = reset.get();
        let paused = paused();
        if let Some(timer) = timer.take() {
            clock::cancel(timer);
            if let Some(deadline) = deadline.take() {
                remain.set(Some(deadline.saturating_sub(clock::current_time())));
            }
        }
        if steps.is_empty() || paused || index >= steps.len() && !options.repeat {
            return;
        }
        let wait = remain
            .take()
            .unwrap_or_else(|| steps.get(index).map_or(options.loop_gap, |step| step.wait));
        let wait = if wait.is_zero() && index >= steps.len() {
            Duration::from_millis(1)
        } else {
            wait
        };
        deadline.set(Some(clock::current_time().saturating_add(wait)));
        let committed = timer.clone();
        let steps = steps.clone();
        let initial = initial.clone();
        timer.set(Some(clock::after(wait, move || {
            committed.set(None);
            if let Some(step) = steps.get(index) {
                state.set(step.set.call(state.get_untracked()));
                cursor.set(index.saturating_add(1));
            } else {
                state.set(initial.clone());
                cursor.set(0);
            }
        })));
    });
    FrameScript { state, restart }
}

/// Byte boundary for a paced word reveal. Layout can still use the full text.
pub(super) fn reveal_words(source: impl Fn() -> (String, bool) + 'static, interval: Duration) -> Signal<usize> {
    let visible = Signal::new(0_usize);
    let tick = Signal::new(0_u64);
    let pending = Rc::new(Cell::new(None));
    let cleanup = pending.clone();
    gui::on_unmounted(move || {
        if let Some(id) = cleanup.take() {
            clock::cancel(id);
        }
    });
    let previous = Signal::new(None::<String>);
    let _clock = gui::Effect::new(move || {
        let (target, streaming) = source();
        let _ = tick.get();
        if let Some(id) = pending.take() {
            clock::cancel(id);
        }
        let old = previous.get_untracked();
        let was = visible.get_untracked();
        let from = if old.as_ref().is_some_and(|old| {
            let prefix = old.get(..was).unwrap_or_default();
            target.starts_with(prefix)
        }) {
            was.min(target.len())
        } else {
            0
        };
        if crate::motion::reduced() || (!streaming && old.as_ref().is_none_or(|old| was >= old.len())) {
            visible.set(target.len());
            previous.set(Some(target));
            return;
        }
        let remainder = target.get(from..).unwrap_or_default();
        let prefix = remainder.trim_start_matches(char::is_whitespace);
        let lead = remainder.len().saturating_sub(prefix.len());
        let word = prefix.find(char::is_whitespace).unwrap_or(prefix.len());
        let boundary = from.saturating_add(lead).saturating_add(word).min(target.len());
        visible.set(boundary);
        let continuing = boundary < target.len();
        previous.set(Some(target));
        if continuing {
            pending.set(Some(clock::after(interval, move || {
                tick.set(tick.get_untracked().wrapping_add(1))
            })));
        }
    });
    visible
}

/// Provide reveal spans handling for frame script.
pub(super) fn reveal_spans(body: &str, shown: usize, clear: gui::Color) -> Vec<gui::Span> {
    match (body.get(..shown), body.get(shown..)) {
        (Some(visible), Some(hidden)) => vec![gui::span(visible), gui::span(hidden).text_color(clear.opacity(0.0))],
        _ => vec![gui::span(body)],
    }
}
