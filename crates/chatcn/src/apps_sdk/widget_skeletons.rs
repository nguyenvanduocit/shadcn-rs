//! Widget skeletons for an app response.

use crate::agents::parts::Latest;
use crate::generative_ui::parts::{Timer, block, card_of};
use crate::use_chatcn;
use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Role, Signal, div, text_bound};
use std::time::Duration;

/// Options for this widget.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct WidgetSkeletonsProps {
    /// kind setting.
    pub kind: WidgetSkeletonKind,
    /// rows setting.
    pub rows: Vec<usize>,
    /// lines setting.
    pub lines: usize,
    /// open setting.
    pub open: Option<usize>,
    /// image setting.
    pub image: bool,
    /// more setting.
    pub more: bool,
    /// quote setting.
    pub quote: usize,
    /// wide setting.
    pub wide: bool,
    /// ratio setting.
    pub ratio: f32,
    /// expand setting.
    pub expand: bool,
    /// footer setting.
    pub footer: bool,
    /// seed setting.
    pub seed: u32,
    /// pulse setting.
    pub pulse: bool,
    /// label setting.
    pub label: Option<String>,
}
impl Default for WidgetSkeletonsProps {
    fn default() -> Self {
        Self {
            kind: Default::default(),
            rows: vec![1, 2, 1],
            lines: 3,
            open: Default::default(),
            image: Default::default(),
            more: Default::default(),
            quote: Default::default(),
            wide: Default::default(),
            ratio: 16.0 / 9.0,
            expand: Default::default(),
            footer: Default::default(),
            seed: Default::default(),
            pulse: true,
            label: Some("Loading".to_owned()),
        }
    }
}
impl WidgetSkeletonsProps {
    setters!(kind: WidgetSkeletonKind, rows: Vec<usize>, lines: usize, open: Option<usize>, image: bool, more: bool, quote: usize, wide: bool, ratio: f32, expand: bool, footer: bool, seed: u32, pulse: bool, label: Option<String>);
}

fn width_offset(seed: usize) -> f32 {
    f32::from(u8::try_from(seed.wrapping_mul(47) % 92).unwrap_or_default())
}

/// The skeleton's content shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WidgetSkeletonKind {
    /// Article rows.
    #[default]
    List,
    /// Document outline and quote.
    Document,
    /// A message bubble.
    Message,
    /// A player and controls.
    Media,
}

/// Timing phase of a delayed widget handoff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetLoadingPhase {
    /// Before the placeholder delay expires.
    Wait,
    /// The placeholder is visible.
    Skeleton,
    /// The content has arrived but the minimum visibility time has not elapsed.
    Handoff,
    /// Content is visible.
    Done,
}

/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct WidgetLoadingProps {
    /// loading setting.
    pub loading: bool,
    /// delay setting.
    pub delay: Duration,
    /// min duration setting.
    pub min_duration: Duration,
    /// inspect setting.
    pub inspect: bool,
    /// on phase change setting.
    pub on_phase_change: Option<Callback<WidgetLoadingPhase, ()>>,
    /// loading label setting.
    pub loading_label: String,
    /// fit label setting.
    pub fit_label: String,
}
impl Default for WidgetLoadingProps {
    fn default() -> Self {
        Self {
            loading: Default::default(),
            delay: Duration::from_millis(300),
            min_duration: Duration::from_millis(400),
            inspect: Default::default(),
            on_phase_change: None,
            loading_label: "Loading".to_owned(),
            fit_label: "Placeholder fit".to_owned(),
        }
    }
}
impl WidgetLoadingProps {
    setters!(loading: bool, delay: Duration, min_duration: Duration, inspect: bool, loading_label: String, fit_label: String);
    /// Install the on phase change handler.
    #[must_use]
    pub fn on_phase_change(mut self, f: impl Fn(WidgetLoadingPhase) + 'static) -> Self {
        self.on_phase_change = Some(Callback::new(f));
        self
    }
}

/// Delays the placeholder and gives it a minimum visible duration.
pub fn widget_loading<M, S, E>(
    props: impl IntoValue<WidgetLoadingProps, M>,
    skeleton: impl Fn() -> S + 'static,
    content: impl Fn() -> E + 'static,
) -> Element
where
    S: IntoElement,
    E: IntoElement,
{
    let props = props.into_value();
    let skeleton = std::rc::Rc::new(skeleton);
    let content = std::rc::Rc::new(content);
    once::component(move || {
        use WidgetLoadingPhase::{Done, Handoff, Skeleton, Wait};
        let source = Latest::new(props.clone());
        let props = props.clone();
        let p = Computed::new(move || crate::read(&props));
        let phase = Signal::new(if gui::untrack(|| p.with(|p| p.loading)) {
            Wait
        } else {
            Done
        });
        let visible_at = Signal::new(Duration::ZERO);
        let timer = Timer::scoped();
        let report = move |next: WidgetLoadingPhase| {
            if phase.get_untracked() != next {
                phase.set(next);
                if let Some(handler) = source.now(|p| p.on_phase_change.clone()) {
                    handler.call(next);
                }
            }
        };
        let update = move |loading: bool, delay: Duration, minimum: Duration| {
            timer.stop();
            match (loading, phase.get_untracked()) {
                (true, Done | Wait) => {
                    report(Wait);
                    timer.start(delay, move || {
                        if source.now(|p| p.loading) {
                            visible_at.set(gui::clock::current_time());
                            report(Skeleton);
                        }
                    });
                }
                (true, Skeleton | Handoff) => report(Skeleton),
                (false, Skeleton | Handoff) => {
                    let elapsed = gui::clock::current_time().saturating_sub(visible_at.get_untracked());
                    if elapsed >= minimum {
                        report(Done);
                    } else {
                        report(Handoff);
                        timer.start(minimum.saturating_sub(elapsed), move || {
                            if !source.now(|p| p.loading) {
                                report(Done);
                            }
                        });
                    }
                }
                (false, Done | Wait) => report(Done),
            }
        };
        gui::untrack(|| p.with(|p| update(p.loading, p.delay, p.min_duration)));
        let _watch = gui::watch(
            move || p.with(|p| (p.loading, p.delay, p.min_duration)),
            move |&(loading, delay, minimum), _| update(loading, delay, minimum),
        );
        let skeleton = skeleton.clone();
        column()
            .named("widget-loading")
            .child(show(
                move || matches!(phase.get(), Skeleton | Handoff),
                move || skeleton(),
            ))
            .child(show(move || phase.get() == Done, move || content()))
            .child(show(
                move || phase.get() == Wait,
                move || {
                    crate::agents::parts::announcer("widget-loading-wait", move || {
                        Some(p.with(|p| p.loading_label.clone()))
                    })
                },
            ))
            .child(show(
                move || p.with(|p| p.inspect),
                move || line(move || p.with(|p| p.fit_label.clone())),
            ))
            .into_element()
    })
    .into_element()
}

pub(super) fn card(name: &'static str) -> Div {
    card_of(use_chatcn(), name, || false, 14.0).gap(12.0)
}

pub(super) fn column() -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
}

pub(super) fn row() -> Div {
    div().display(Display::Flex).flex_wrap(true).gap(6.0)
}

pub(super) fn heading(read: impl Fn() -> String + 'static) -> gui::Text {
    let c = use_chatcn();
    text_bound(read)
        .text_size(17.0)
        .font_weight(650)
        .text_color(move || c.get().fg)
}

pub(super) fn line(read: impl Fn() -> String + 'static) -> gui::Text {
    let c = use_chatcn();
    text_bound(read).text_size(13.0).text_color(move || c.get().fg_muted)
}

pub(super) fn action(name: &'static str, label: impl Fn() -> String + 'static, run: impl Fn() + 'static) -> Div {
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .child(gui::text_bound(label))
        .on_click(move |_| run())
        .into_div()
}

pub(super) fn toggle(
    name: &'static str,
    label: impl Fn() -> String + 'static,
    selected: impl Fn() -> bool + Copy + 'static,
    run: impl Fn() + 'static,
) -> Div {
    let c = use_chatcn();
    action(name, label, run)
        .aria_pressed(move || {
            Some(if selected() {
                gui::Toggled::True
            } else {
                gui::Toggled::False
            })
        })
        .border_color(move || if selected() { c.get().accent } else { c.get().border })
}

pub(super) fn status(name: &'static str, read: impl Fn() -> Option<String> + Copy + 'static) -> Div {
    column()
        .child(show(
            move || read().is_some(),
            move || line(move || read().unwrap_or_default()),
        ))
        .child(crate::agents::parts::announcer(name, read))
}

pub(super) fn move_index(current: usize, len: usize, previous: bool) -> usize {
    if len == 0 {
        0
    } else if previous {
        current
            .checked_sub(1)
            .unwrap_or(len.saturating_sub(1))
            .min(len.saturating_sub(1))
    } else {
        current.saturating_add(1).checked_rem(len).unwrap_or(0)
    }
}

/// Build the widget skeletons.
pub fn widget_skeletons<M>(props: impl IntoValue<WidgetSkeletonsProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));
        card("widget-skeletons")
            .role(Role::Status)
            .aria_label(move || p.with(|p| p.label.clone().unwrap_or_default()))
            .child(dynamic_view(
                move || p.get(),
                |shape| {
                    let c = use_chatcn();
                    let bars = |count: usize, offset: usize| {
                        (0..count)
                            .map(move |i| {
                                let n = i
                                    .wrapping_add(offset)
                                    .wrapping_add(usize::try_from(shape.seed).unwrap_or_default());
                                block(c, Some(100.0 + width_offset(n)), 9.0)
                            })
                            .collect::<Vec<_>>()
                    };
                    let mut layout = column().aria_hidden(true).child(block(c, Some(140.0), 16.0));
                    if shape.expand {
                        layout = layout.child(block(c, Some(28.0), 20.0));
                    }
                    match shape.kind {
                        WidgetSkeletonKind::List => {
                            layout = layout.children(shape.rows.iter().enumerate().map(|(i, lines)| {
                                let opened = shape.open == Some(i);
                                column()
                                    .children(bars(*lines, i))
                                    .children(
                                        opened.then(|| column().children(bars(shape.lines, i.saturating_add(*lines)))),
                                    )
                                    .children((opened && shape.image).then(|| block(c, None, 100.0)))
                            }));
                            if shape.more {
                                layout = layout.child(block(c, Some(72.0), 14.0));
                            }
                        }
                        WidgetSkeletonKind::Document => {
                            layout = layout
                                .children(bars(shape.rows.len(), 0))
                                .children(bars(shape.quote, 3));
                            if shape.wide {
                                layout = layout.child(block(c, None, 110.0));
                            }
                        }
                        WidgetSkeletonKind::Message => {
                            layout = layout.child(column().padding(12.0).children(bars(shape.lines, 0)));
                        }
                        WidgetSkeletonKind::Media => {
                            let ratio = if shape.ratio.is_finite() && shape.ratio > 0.0 {
                                shape.ratio
                            } else {
                                16.0 / 9.0
                            };
                            layout = layout
                                .child(block(c, None, (320.0 / ratio).min(480.0)))
                                .children(bars(shape.lines, 0));
                        }
                    }
                    if shape.footer {
                        layout = layout.child(block(c, Some(96.0), 27.0));
                    }
                    if shape.pulse && !gui::environment::reduced_motion() {
                        layout.animation(crate::motion::blink())
                    } else {
                        layout
                    }
                },
            ))
            .into_element()
    })
    .into_element()
}

impl PartialEq for WidgetSkeletonsProps {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.rows == other.rows
            && self.lines == other.lines
            && self.open == other.open
            && self.image == other.image
            && self.more == other.more
            && self.quote == other.quote
            && self.wide == other.wide
            && self.ratio.to_bits() == other.ratio.to_bits()
            && self.expand == other.expand
            && self.footer == other.footer
            && self.seed == other.seed
            && self.pulse == other.pulse
            && self.label == other.label
    }
}

impl Eq for WidgetSkeletonsProps {}
