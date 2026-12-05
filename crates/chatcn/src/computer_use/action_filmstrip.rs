//! A frame per step of a computer-use run, with the action and the reason: scrub, jump and step through, and
//! follow new steps while you sit on the newest.

use std::collections::HashMap;

use gui::access::NodeRef;
use gui::component::{
    dynamic_view, each,
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Computed, DragPhase, Element, Icon, NamedKey, Role, ScrollHandle, Signal, div, icon, text, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::Screen;
use super::parts::{ActionKind, clock_text, col, glyph, row, split_url};
use crate::motion;
use crate::read;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a step stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepStatus {
    /// Done.
    #[default]
    Done,
    /// Under way.
    Running,
    /// It failed.
    Failed,
    /// Not started: a place held for what comes next.
    Pending,
}

impl StepStatus {
    const fn word(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Running => "running",
            Self::Failed => "failed",
            Self::Pending => "pending",
        }
    }
}

/// One step of the run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilmstripStep {
    /// Stable id.
    pub id: String,
    /// The screen after the step.
    pub screen: Option<Screen>,
    /// What kind of action.
    pub kind: ActionKind,
    /// What it did (`Click Add to cart`).
    pub action: String,
    /// Why.
    pub reason: Option<String>,
    /// The address it was on.
    pub url: Option<String>,
    /// When, milliseconds from the run's start.
    pub at_ms: Option<u64>,
    /// The spot it acted on, fractions of the screen.
    pub point: Option<(f32, f32)>,
    /// Where it stands.
    pub status: StepStatus,
    /// What went wrong.
    pub error: Option<String>,
}

// Compared field by field; a NaN point only counts as changed on every commit (the row's bindings rerun).
impl Eq for FilmstripStep {}

impl FilmstripStep {
    /// A done step `id` doing `action` of `kind`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: ActionKind, action: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            action: action.into(),
            ..Self::default()
        }
    }
}

/// Where the current step expands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilmstripLayout {
    /// Large on a stage above the strip.
    #[default]
    Stage,
    /// Inline in the strip.
    Strip,
}

/// The filmstrip's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ActionFilmstripProps {
    /// The steps, in order.
    pub steps: Vec<FilmstripStep>,
    /// Follow new steps while the newest is current.
    pub live: bool,
    /// Where the current step expands.
    pub layout: FilmstripLayout,
    /// The screens' width over height.
    pub aspect_ratio: f32,
}

impl Default for ActionFilmstripProps {
    fn default() -> Self {
        Self {
            steps: Vec::new(),
            live: false,
            layout: FilmstripLayout::Stage,
            aspect_ratio: 1.6,
        }
    }
}

impl ActionFilmstripProps {
    setters!(steps: Vec<FilmstripStep>, live: bool, layout: FilmstripLayout, aspect_ratio: f32);
}

/// How many steps Page Up and Page Down move.
pub const PAGE_STEPS: usize = 5;
/// The newest step: the index a filmstrip starts on unless told another.
pub const NEWEST: usize = usize::MAX;

/// A builder for the filmstrip.
#[must_use]
pub struct ActionFilmstrip {
    props: Value<ActionFilmstripProps>,
    index: Bind<usize>,
}

/// The run as frames.
pub fn action_filmstrip<M>(props: impl IntoValue<ActionFilmstripProps, M>) -> ActionFilmstrip {
    ActionFilmstrip {
        props: props.into_value(),
        index: Bind::default().with_default(NEWEST),
    }
}

impl ActionFilmstrip {
    bind_setters!(index: usize, index_model, index, default_index, on_index_change);
}

fn ratio(r: f32) -> f32 {
    if r.is_finite() && r > 0.1 { r } else { 1.6 }
}

/// Before the strip's first layout, the frames this far either side of the current one build their screens.
const BEFORE_LAYOUT: usize = 8;

fn number(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

impl IntoElement for ActionFilmstrip {
    fn into_element(self) -> Element {
        let Self { props, index } = self;
        component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || read(&props));
            let index = use_model(index);
            let len = Computed::new(move || data.with(|p| p.steps.len()));
            let current = Computed::new(move || {
                let n = len.get();
                index.get().unwrap_or(NEWEST).min(n.saturating_sub(1))
            });
            // Pointer moves crossfade the stage; keyboard moves swap at once.
            let by_pointer = Signal::new(false);
            let go = move |i: usize, pointer: bool| {
                let n = len.get_untracked();
                if n == 0 {
                    return;
                }
                by_pointer.set(pointer);
                index.set(i.min(n.saturating_sub(1)));
            };
            // Only a live strip follows new steps, while the newest was current. One that is not live stays where it
            // was: [`NEWEST`] there means the newest it had, so it is pinned to that step (or, mounted empty, to the
            // newest of the first steps that come) before more come.
            let _follow = gui::watch(
                move || len.get(),
                move |now, was| {
                    if *now <= *was {
                        return;
                    }
                    let at = index.get_untracked().unwrap_or(NEWEST);
                    if data.with_untracked(|p| p.live) {
                        if at != NEWEST && at >= was.saturating_sub(1) {
                            index.set(now.saturating_sub(1));
                        }
                    } else if at == NEWEST {
                        index.set(if *was == 0 {
                            now.saturating_sub(1)
                        } else {
                            was.saturating_sub(1)
                        });
                    }
                },
            );
            let step = Computed::new(move || {
                let i = current.get();
                data.with(|p| p.steps.get(i).cloned())
            });
            let behind = move || data.with(|p| p.live) && len.get() > 0 && current.get() < len.get().saturating_sub(1);
            let dir = primitives::direction::use_direction(None);
            let keys = move |e: &gui::KeyEvent| {
                let i = current.get_untracked();
                let n = len.get_untracked();
                let rtl = dir.get() == gui::Direction::Rtl;
                let (prev, next) = if rtl {
                    (NamedKey::ArrowRight, NamedKey::ArrowLeft)
                } else {
                    (NamedKey::ArrowLeft, NamedKey::ArrowRight)
                };
                let to = if e.is(prev) {
                    i.saturating_sub(1)
                } else if e.is(next) {
                    i.saturating_add(1)
                } else if e.is(NamedKey::Home) {
                    0
                } else if e.is(NamedKey::End) {
                    n.saturating_sub(1)
                } else if e.is(NamedKey::PageUp) {
                    i.saturating_sub(PAGE_STEPS)
                } else if e.is(NamedKey::PageDown) {
                    i.saturating_add(PAGE_STEPS)
                } else {
                    return false;
                };
                go(to, false);
                true
            };
            col(0.0)
                .named("action-filmstrip")
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || Some(c.get().border))
                .background(move || Some(c.get().card))
                .text_color(move || c.get().fg)
                .text_size(13.0)
                .overflow(Overflow::Hidden)
                .child(show(
                    move || len.get() == 0,
                    move || {
                        col(6.0)
                            .named("action-filmstrip-empty")
                            .align_items(Align::Center)
                            .padding(40.0)
                            .text_color(move || c.get().fg_muted)
                            .child(glyph(Icon::GalleryVerticalEnd, 18.0))
                            .child(text("No steps yet"))
                            .child(text("Frames appear here as the agent works.").text_size(12.0))
                    },
                ))
                .child(show(
                    move || len.get() > 0 && data.with(|p| p.layout == FilmstripLayout::Stage),
                    move || stage(c, data, step, by_pointer),
                ))
                .child(show(
                    move || len.get() > 0,
                    move || caption(c, data, step, current, len),
                ))
                .child(show(
                    move || len.get() > 0,
                    move || {
                        row(4.0)
                            .padding(10.0)
                            .border_top(1.0)
                            .border_color(move || Some(c.get().border))
                            .child(chevron(
                                c,
                                Icon::ChevronLeft,
                                "action-filmstrip-prev",
                                "Previous step",
                                move || {
                                    go(current.get_untracked().saturating_sub(1), true);
                                },
                            ))
                            .child(strip(c, data, current, go, keys))
                            .child(chevron(
                                c,
                                Icon::ChevronRight,
                                "action-filmstrip-next",
                                "Next step",
                                move || {
                                    go(current.get_untracked().saturating_add(1), true);
                                },
                            ))
                    },
                ))
                .child(show(behind, move || {
                    div()
                        .display(Display::Flex)
                        .justify_content(Justify::Center)
                        .padding_bottom(10.0)
                        .child(
                            button(ButtonVariant::Secondary, ButtonSize::Sm)
                                .child(text("Back to latest"))
                                .child(glyph(Icon::ChevronRight, 14.0))
                                .into_div()
                                .named("action-filmstrip-latest")
                                .animation(motion::fade_in(motion::FAST))
                                .on_click(move |_| go(len.get_untracked().saturating_sub(1), true)),
                        )
                }))
        })
        .into_element()
    }
}

fn stage(
    c: ChatcnHandle,
    data: Computed<ActionFilmstripProps>,
    step: Computed<Option<FilmstripStep>>,
    by_pointer: Signal<bool>,
) -> gui::Div {
    div()
        .named("action-filmstrip-stage")
        .position(Position::Relative)
        .aspect_ratio(move || ratio(data.with(|p| p.aspect_ratio)))
        .overflow(Overflow::Hidden)
        .background(move || Some(c.get().inset))
        .child(dynamic_view(
            move || step.with(|s| s.as_ref().map(|s| (s.id.clone(), s.screen.clone()))),
            move |shown| {
                let fade = by_pointer.get_untracked() && !gui::environment::reduced_motion();
                let frame = div()
                    .position(Position::Absolute)
                    .inset(Edges::all(Length::Px(0.0)))
                    .when(fade, |d| d.animation(motion::fade_in(motion::DISCLOSE)));
                match shown.as_ref().and_then(|(_, s)| s.clone()) {
                    Some(screen) => frame.child(screen.render()),
                    None => frame,
                }
            },
        ))
        .child(show(
            move || step.with(|s| s.as_ref().and_then(|s| s.point).is_some()),
            move || {
                let at = move || step.with(|s| s.as_ref().and_then(|s| s.point)).unwrap_or((0.5, 0.5));
                div()
                    .named("action-filmstrip-spot")
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .left(move || pct(at().0.clamp(0.0, 1.0) * 100.0))
                    .top(move || pct(at().1.clamp(0.0, 1.0) * 100.0))
                    .margin_left(Length::Px(-14.0))
                    .margin_top(Length::Px(-14.0))
                    .size(28.0)
                    .radius(14.0)
                    .border(2.0)
                    .border_color(move || Some(c.get().fg))
                    .child(
                        div()
                            .position(Position::Absolute)
                            .inset(Edges::all(Length::Px(5.0)))
                            .radius(9.0)
                            .border(1.5)
                            .border_color(move || Some(c.get().fg)),
                    )
            },
        ))
}

fn caption(
    c: ChatcnHandle,
    data: Computed<ActionFilmstripProps>,
    step: Computed<Option<FilmstripStep>>,
    current: Computed<usize>,
    len: Computed<usize>,
) -> gui::Div {
    let field = move |f: fn(&FilmstripStep) -> Option<String>| move || step.with(|s| s.as_ref().and_then(f));
    let url = field(|s| s.url.clone());
    let url_rest = url;
    let has_url = url;
    let reason = field(|s| s.reason.clone());
    let has_reason = reason;
    let error = field(|s| s.error.clone());
    let has_error = error;
    col(6.0)
        .named("action-filmstrip-caption")
        .role(Role::Status)
        .aria_live(gui::Live::Polite)
        .padding_x(16.0)
        .padding_y(12.0)
        .border_top(move || {
            if data.with(|p| p.layout == FilmstripLayout::Stage) {
                1.0
            } else {
                0.0
            }
        })
        .border_color(move || Some(c.get().border))
        .child(
            row(10.0)
                .child(
                    text_bound(move || format!("{}/{}", current.get().saturating_add(1), len.get()))
                        .named("action-filmstrip-count")
                        .font_weight(600)
                        .tabular_nums(true),
                )
                .child(dynamic_view(
                    move || step.with(|s| s.as_ref().map(|s| s.kind)).unwrap_or_default(),
                    |kind| glyph(kind.glyph(), 13.0),
                ))
                .child(
                    text_bound(move || step.with(|s| s.as_ref().map(|s| s.action.clone())).unwrap_or_default())
                        .font_weight(600)
                        .flex_grow(1.0)
                        .truncate(true),
                )
                .child(show(
                    move || has_url().is_some(),
                    move || {
                        row(0.0)
                            .text_size(12.0)
                            .child(text_bound(move || split_url(&url().unwrap_or_default()).0))
                            .child(
                                text_bound(move || split_url(&url_rest().unwrap_or_default()).1)
                                    .truncate(true)
                                    .text_color(move || c.get().fg_subtle),
                            )
                    },
                ))
                .child(
                    text_bound(move || {
                        step.with(|s| s.as_ref().and_then(|s| s.at_ms).map(clock_text))
                            .unwrap_or_default()
                    })
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(show(
            move || has_reason().is_some(),
            move || text_bound(move || reason().unwrap_or_default()).text_color(move || c.get().fg_muted),
        ))
        .child(show(
            move || has_error().is_some(),
            move || {
                text_bound(move || error().unwrap_or_default())
                    .named("action-filmstrip-error")
                    .text_color(move || c.get().status.red.fg)
            },
        ))
}

fn chevron(c: ChatcnHandle, g: Icon, name: &'static str, label: &'static str, f: impl Fn() + 'static) -> gui::Div {
    div()
        .named(name)
        .role(Role::Button)
        .aria_label(label)
        .tab_stop(false)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .flex_shrink(0.0)
        .size(24.0)
        .radius(move || c.get().radius.md)
        .icon_size(14.0)
        .text_color(move || c.get().fg_muted)
        .on_click(move |_| f())
        .child(icon(g))
}

fn strip(
    c: ChatcnHandle,
    data: Computed<ActionFilmstripProps>,
    current: Computed<usize>,
    go: impl Fn(usize, bool) + Copy + 'static,
    keys: impl Fn(&gui::KeyEvent) -> bool + 'static,
) -> gui::Div {
    // Windowed: every frame is a light box, but a frame's screen is built only while the frame lies within a
    // viewport of the strip's view, so a run of hundreds of steps builds a few dozen screens. gui's list window has
    // no horizontal axis (issue 576), so the strip reads its own scroll layout.
    let scroll = ScrollHandle::new();
    let near = Computed::new(move || {
        let cur = current.get();
        let Some(l) = scroll.layout() else {
            return (cur.saturating_sub(BEFORE_LAYOUT), cur.saturating_add(BEFORE_LAYOUT));
        };
        let view = l.bounds.width.max(1.0);
        let (from, to) = (l.offset.0 - view, l.offset.0 + view * 2.0);
        let inside = |b: &gui::Bounds| b.x + b.width >= from && b.x <= to;
        let first = l.children.iter().position(|ch| inside(&ch.bounds));
        let last = l.children.iter().rposition(|ch| inside(&ch.bounds));
        match (first, last) {
            (Some(a), Some(b)) => (a, b),
            _ => (cur.saturating_sub(BEFORE_LAYOUT), cur.saturating_add(BEFORE_LAYOUT)),
        }
    });
    // The current frame is scrolled into view when it changes (not when you scroll the strip yourself).
    let reveal = Signal::new(true);
    let _reveal = gui::watch(move || current.get(), move |_, _| reveal.set(true));
    scroll.on_layout(move |l| {
        if !reveal.get_untracked() {
            return false;
        }
        reveal.set(false);
        let Some(b) = l.children.get(current.get_untracked()).map(|ch| ch.bounds) else {
            return false;
        };
        let view = l.bounds.width;
        let off = l.offset.0;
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
    // The strip names its current frame to the reader as its active option.
    let ids = Computed::new(move || data.with(|p| p.steps.iter().map(|s| s.id.clone()).collect::<Vec<_>>()));
    let refs = Signal::new(
        ids.get_untracked()
            .into_iter()
            .map(|id| (id, NodeRef::new()))
            .collect::<HashMap<_, _>>(),
    );
    let _refs = gui::watch(
        move || ids.get(),
        move |ids, _| {
            refs.update(|r| {
                r.retain(|id, _| ids.contains(id));
                for id in ids {
                    r.entry(id.clone()).or_insert_with(NodeRef::new);
                }
            });
        },
    );
    let scrub = move |e: &gui::DragEvent| {
        if matches!(e.phase, DragPhase::Cancel) {
            return;
        }
        let n = data.with_untracked(|p| p.steps.len());
        let w = e.bounds.width.max(1.0);
        let t = ((e.x - e.bounds.x) / w).clamp(0.0, 0.999);
        let at = (0..n)
            .find(|i| t < (number(i.saturating_add(1)) / number(n.max(1))))
            .unwrap_or(0);
        go(at, false);
    };
    row(8.0)
        .named("action-filmstrip-strip")
        .role(Role::ListBox)
        .aria_label("Steps")
        .aria_orientation(gui::style::Axis::Horizontal)
        .focusable()
        .flex_grow(1.0)
        .min_width(0.0)
        .overflow_x(Overflow::Scroll)
        .track_scroll(&scroll)
        .scrollbar_hidden(true)
        .padding_y(2.0)
        .active_descendant(move || {
            let id = ids.with(|ids| ids.get(current.get()).cloned())?;
            refs.with(|r| r.get(&id).copied())
        })
        .on_key_down(keys)
        .on_drag(scrub)
        .child(each(
            move || data.with(|p| p.steps.clone()),
            |s: &FilmstripStep| s.id.clone(),
            move |item| {
                let lit = move || current.get() == item.index();
                let in_view = move || near.with(|&(a, b)| (a..=b).contains(&item.index()));
                let ref_id = item.key();
                let wide = move || lit() && data.with(|p| p.layout == FilmstripLayout::Strip);
                let pending = move || item.with_item(|s| s.status == StepStatus::Pending);
                let failed = move || item.with_item(|s| s.status == StepStatus::Failed);
                col(6.0)
                    .named("action-filmstrip-frame")
                    .role(Role::ListBoxOption)
                    .node_ref(move || refs.with(|r| r.get(&ref_id).copied()))
                    .position(Position::Relative)
                    .aria_selected(move || Some(lit()))
                    .aria_label(move || {
                        item.with_item(|s| {
                            format!(
                                "Step {}, {}, {}",
                                item.index().saturating_add(1),
                                s.action,
                                s.status.word()
                            )
                        })
                    })
                    .flex_shrink(0.0)
                    .width(move || if wide() { 220.0 } else { 108.0 })
                    .transition(Properties::WIDTH)
                    .duration_ms(motion::DISCLOSE * 1000.0)
                    .on_click(move |_| go(item.index(), true))
                    .child(
                        div()
                            .position(Position::Relative)
                            .aspect_ratio(move || ratio(data.with(|p| p.aspect_ratio)))
                            .overflow(Overflow::Hidden)
                            .radius(move || c.get().radius.md)
                            .border(move || if lit() { 2.0 } else { 1.0 })
                            .border_color(move || {
                                Some(if lit() {
                                    c.get().fg
                                } else if failed() {
                                    c.get().status.red.border
                                } else {
                                    c.get().border
                                })
                            })
                            .background(move || Some(c.get().inset))
                            .opacity(move || if pending() { 0.5 } else { 1.0 })
                            .child(show(in_view, move || {
                                dynamic_view(
                                    move || item.with_item(|s| s.screen.clone()),
                                    |screen| match screen {
                                        Some(s) => div().size(pct(100.0)).child(s.render()),
                                        None => div().size(pct(100.0)),
                                    },
                                )
                            }))
                            .child(show(lit, || {
                                div()
                                    .named("action-filmstrip-current")
                                    .aria_hidden(true)
                                    .position(Position::Absolute)
                                    .inset(Edges::all(Length::Px(0.0)))
                            }))
                            .child(
                                text_bound(move || item.index().saturating_add(1).to_string())
                                    .position(Position::Absolute)
                                    .left(Length::Px(4.0))
                                    .top(Length::Px(3.0))
                                    .padding_x(3.0)
                                    .radius(3.0)
                                    .text_size(10.0)
                                    .font_weight(700)
                                    .background(move || Some(c.get().card)),
                            ),
                    )
                    .child(
                        row(4.0)
                            .text_size(11.0)
                            .text_color(move || {
                                if lit() {
                                    c.get().fg
                                } else if failed() {
                                    c.get().status.red.fg
                                } else {
                                    c.get().fg_muted
                                }
                            })
                            .child(dynamic_view(
                                move || item.with_item(|s| (s.kind, s.status)),
                                |(kind, status)| match status {
                                    StepStatus::Failed => glyph(Icon::CircleX, 11.0),
                                    StepStatus::Pending => glyph(Icon::CircleDashed, 11.0),
                                    StepStatus::Running => glyph(Icon::LoaderCircle, 11.0),
                                    StepStatus::Done => glyph(kind.glyph(), 11.0),
                                },
                            ))
                            .child(
                                text_bound(move || {
                                    item.with_item(|s| {
                                        if s.status == StepStatus::Pending {
                                            "Next".to_owned()
                                        } else {
                                            s.action.clone()
                                        }
                                    })
                                })
                                .truncate(true)
                                .nowrap(true),
                            ),
                    )
            },
        ))
}
