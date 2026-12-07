//! Tone and length for a rewrite on one pad, with a live preview of the rewritten passage, the word count change,
//! the original one press away and Replace passage.
//!
//! Tone runs left to right and length bottom to top; every stop is a dot, darker once its rewrite is ready. The pad
//! is a slider whose value text reads both axes (`Formal, shorter`): the arrows move one stop, Home goes back to the
//! centre. A pointer press or drag picks the nearest stop and glides the thumb over 180 ms (translate only); keys jump
//! it. While a point's rewrite loads, the last text stays in place a gray step back; a failed point says why and
//! offers Retry once per failure. Every input path (keys, pointer, a controlled value, stops that change) goes through
//! one clamp.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, DragPhase, Element, Live, NamedKey, Role, Signal, Toggled, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use super::parts::{Latest, col, fl, glyph, row, word_count, words};
use crate::evals::scores_parts::OnePress;
use crate::motion;
use crate::theme::use_chatcn;

/// A point on the pad: indexes into the tone and length stops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ToneValue {
    /// Index into the tones, left to right.
    pub tone: usize,
    /// Index into the lengths, shortest first.
    pub length: usize,
}

impl ToneValue {
    /// The point at `tone`, `length`.
    #[must_use]
    pub const fn new(tone: usize, length: usize) -> Self {
        Self { tone, length }
    }

    /// The point clamped to a pad of `tones` × `lengths` stops.
    #[must_use]
    pub fn clamp(self, tones: usize, lengths: usize) -> Self {
        Self {
            tone: self.tone.min(tones.saturating_sub(1)),
            length: self.length.min(lengths.saturating_sub(1)),
        }
    }

    /// The centre of a pad of `tones` × `lengths` stops.
    #[must_use]
    pub const fn center(tones: usize, lengths: usize) -> Self {
        Self {
            tone: tones.saturating_sub(1) / 2,
            length: lengths.saturating_sub(1) / 2,
        }
    }

    fn key(self) -> String {
        format!("{}:{}", self.tone, self.length)
    }
}

/// The preview at one point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToneRewrite {
    /// The rewritten passage.
    Text(String),
    /// Being written.
    Loading,
    /// It failed: why, and how to fix it.
    Error(String),
}

/// What tone controls show.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToneControlsProps {
    /// The passage being rewritten.
    pub original: String,
    /// Stops on the tone axis, left to right (three by default; five work as well).
    pub tones: Vec<String>,
    /// Stops on the length axis, shortest first.
    pub lengths: Vec<String>,
    /// The preview at each point known so far; a point not here has not been asked for yet.
    pub rewrites: Vec<(ToneValue, ToneRewrite)>,
    /// Locks the pad and Replace.
    pub disabled: bool,
    /// Replace passage: the rewrite and its point. Without it there is no Replace.
    pub on_apply: Option<Callback<(String, ToneValue)>>,
    /// Keep original. Without it there is no Keep original.
    pub on_cancel: Option<Callback<()>>,
    /// Retry a point that failed. Without it a failure offers no Retry.
    pub on_retry: Option<Callback<ToneValue>>,
}

impl Default for ToneControlsProps {
    fn default() -> Self {
        Self {
            original: String::new(),
            tones: ["Formal", "Neutral", "Casual"].map(str::to_owned).to_vec(),
            lengths: ["Shorter", "Same length", "Longer"].map(str::to_owned).to_vec(),
            rewrites: Vec::new(),
            disabled: false,
            on_apply: None,
            on_cancel: None,
            on_retry: None,
        }
    }
}

impl ToneControlsProps {
    /// Tone controls over `original`.
    #[must_use]
    pub fn new(original: impl Into<String>) -> Self {
        Self {
            original: original.into(),
            ..Self::default()
        }
    }

    setters!(
        original: String,
        tones: Vec<String>,
        lengths: Vec<String>,
        rewrites: Vec<(ToneValue, ToneRewrite)>,
        disabled: bool,
    );

    /// Replace passage: `f(text, value)`.
    #[must_use]
    pub fn on_apply(mut self, f: impl Fn(String, ToneValue) + 'static) -> Self {
        self.on_apply = Some(Callback::new(move |(t, v)| f(t, v)));
        self
    }

    /// Keep original.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::new(move |()| f()));
        self
    }

    /// Retry a failed point.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn(ToneValue) + 'static) -> Self {
        self.on_retry = Some(Callback::new(f));
        self
    }

    /// The preview at `v`, if asked for.
    #[must_use]
    pub fn rewrite(&self, v: ToneValue) -> Option<&ToneRewrite> {
        self.rewrites.iter().find(|(k, _)| *k == v).map(|(_, r)| r)
    }

    /// What the pad's value reads: `Formal, shorter`.
    #[must_use]
    pub fn value_text(&self, v: ToneValue) -> String {
        let tone = self.tones.get(v.tone).cloned().unwrap_or_default();
        let length = self.lengths.get(v.length).map(|l| l.to_lowercase()).unwrap_or_default();
        format!("{tone}, {length}")
    }

    fn clamp(&self, v: ToneValue) -> ToneValue {
        v.clamp(self.tones.len(), self.lengths.len())
    }
}

/// Tone controls being built; see [`tone_controls`].
#[must_use]
pub struct ToneControls {
    props: Value<ToneControlsProps>,
    value: Bind<ToneValue>,
    centred: bool,
}

/// Tone and length for a rewrite on one pad (`props` a value or a closure). The point starts at the centre unless
/// `default_value` or `value` says another; request missing points in `on_value_change`.
pub fn tone_controls<M>(props: impl IntoValue<ToneControlsProps, M>) -> ToneControls {
    ToneControls {
        props: props.into_value(),
        value: Bind::default_value(ToneValue::default()),
        centred: true,
    }
}

impl ToneControls {
    /// The point is the caller's, both ways.
    pub fn model(mut self, model: impl Into<gui::Model<ToneValue>>) -> Self {
        self.value = self.value.with_model(model);
        self.centred = false;
        self
    }

    /// The point is the caller's, shown as given; a change is only told.
    pub fn value<M>(mut self, value: impl IntoValue<ToneValue, M>) -> Self {
        self.value = self.value.with_value(value);
        self.centred = false;
        self
    }

    /// The point starts at `value`, kept by the element.
    pub fn default_value(mut self, value: ToneValue) -> Self {
        self.value = self.value.with_default(value);
        self.centred = false;
        self
    }

    /// Hears every change of the point.
    pub fn on_value_change(mut self, f: impl Fn(ToneValue) + 'static) -> Self {
        self.value = self.value.on_change(Callback::new(f));
        self
    }
}

/// The thumb's side.
const THUMB: f32 = 16.0;
/// The pad's inner margin, where the outer stops sit.
const INSET: f32 = 20.0;

/// The fraction of an axis of `n` stops that stop `i` sits at.
fn at(i: usize, n: usize) -> f32 {
    if n < 2 { 0.5 } else { fl(i) / fl(n.saturating_sub(1)) }
}

/// The stop of an axis of `n` stops nearest to fraction `f`.
fn nearest(f: f32, n: usize) -> usize {
    if n < 2 {
        return 0;
    }
    let k = f.clamp(0.0, 1.0) * fl(n.saturating_sub(1));
    (0..n)
        .min_by(|&a, &b| (fl(a) - k).abs().total_cmp(&(fl(b) - k).abs()))
        .unwrap_or(0)
}

impl IntoElement for ToneControls {
    fn into_element(self) -> Element {
        let Self { props, value, centred } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let dims = Computed::new(move || data.with(|p| (p.tones.len(), p.lengths.len())));
            // An uncontrolled pad starts at the centre of the stops it is given.
            let value = if centred {
                let (t, l) = dims.get_untracked();
                value.with_default(ToneValue::center(t, l))
            } else {
                value
            };
            let value = once::use_model(value);
            // The one clamp every path goes through.
            let current = Computed::new(move || {
                let v = value.get().unwrap_or_default();
                data.with(|p| p.clamp(v))
            });
            let disabled = Computed::new(move || data.with(|p| p.disabled));
            let by_pointer = Signal::new(false);
            let go = move |v: ToneValue, pointer: bool| {
                if disabled.get_untracked() {
                    return;
                }
                let v = data.with_untracked(|p| p.clamp(v));
                by_pointer.set(pointer);
                value.set(v);
            };
            let rewrite = Computed::new(move || {
                let v = current.get();
                data.with(|p| p.rewrite(v).cloned())
            });
            let ready = Computed::new(move || match rewrite.get() {
                Some(ToneRewrite::Text(t)) => Some(t),
                _ => None,
            });
            // While a point loads, the last text shown stays in place.
            let last = Signal::new(
                ready
                    .get_untracked()
                    .unwrap_or_else(|| data.with_untracked(|p| p.original.clone())),
            );
            let _last = gui::watch(
                move || ready.get(),
                move |t, _| {
                    if let Some(t) = t {
                        last.set(t.clone());
                    }
                },
            );
            let show_original = Signal::new(false);
            // A new passage starts over: the last rewrite was of the old one, and so was Show original.
            let _passage = gui::watch(
                move || data.with(|p| p.original.clone()),
                move |now, _| {
                    last.set(ready.get_untracked().unwrap_or_else(|| now.clone()));
                    if show_original.get_untracked() {
                        show_original.set(false);
                    }
                },
            );
            let loading = move || matches!(rewrite.get(), Some(ToneRewrite::Loading) | None);
            let failed = move || match rewrite.get() {
                Some(ToneRewrite::Error(e)) => Some(e),
                _ => None,
            };
            // Retry, Replace and Keep are answered by the app: held only while its callback runs.
            let press = OnePress::new(|| ());
            let size = Signal::new((0.0_f32, 0.0_f32));
            let pick_at = move |x: f32, y: f32, b: gui::Bounds| {
                let (t, l) = dims.get_untracked();
                let w = (b.width - INSET * 2.0).max(1.0);
                let h = (b.height - INSET * 2.0).max(1.0);
                let fx = (x - b.x - INSET) / w;
                let fy = 1.0 - (y - b.y - INSET) / h;
                go(ToneValue::new(nearest(fx, t), nearest(fy, l)), true);
            };
            let drag_from = Signal::new(None::<(f32, f32)>);
            let keys = move |e: &gui::KeyEvent| {
                let v = current.get_untracked();
                let (t, l) = dims.get_untracked();
                let to = if e.is(NamedKey::ArrowLeft) {
                    ToneValue::new(v.tone.saturating_sub(1), v.length)
                } else if e.is(NamedKey::ArrowRight) {
                    ToneValue::new(v.tone.saturating_add(1), v.length)
                } else if e.is(NamedKey::ArrowUp) {
                    ToneValue::new(v.tone, v.length.saturating_add(1))
                } else if e.is(NamedKey::ArrowDown) {
                    ToneValue::new(v.tone, v.length.saturating_sub(1))
                } else if e.is(NamedKey::Home) {
                    ToneValue::center(t, l)
                } else {
                    return false;
                };
                go(to, false);
                true
            };
            let i = Interaction::new();
            let axis_label = move |name: &'static str, f: fn(&ToneControlsProps) -> String| {
                text_bound(move || data.with(f))
                    .named(name)
                    .aria_hidden(true)
                    .text_size(11.0)
                    .text_color(move || c.get().fg_muted)
            };
            let line = move || div().position(Position::Absolute).background(move || c.get().border);
            let field = div()
                .named("tone-controls-field")
                .aria_hidden(true)
                .position(Position::Absolute)
                .inset(INSET)
                .pass_through()
                .on_measured(move |b| {
                    let (w, h) = size.get_untracked();
                    if (w - b.width).abs() > 0.5 || (h - b.height).abs() > 0.5 {
                        size.set((b.width, b.height));
                    }
                })
                // The cross through the centre.
                .child(line().left(pct(50.0)).top(0.0).bottom(0.0).width(1.0))
                .child(line().top(pct(50.0)).left(0.0).right(0.0).height(1.0))
                .child(each(
                    move || {
                        let (t, l) = dims.get();
                        (0..l)
                            .flat_map(|len| (0..t).map(move |tone| ToneValue::new(tone, len)))
                            .collect::<Vec<_>>()
                    },
                    |v: &ToneValue| *v,
                    move |row| {
                        let v = row.item_untracked();
                        let ready = move || data.with(|p| matches!(p.rewrite(v), Some(ToneRewrite::Text(_))));
                        div()
                            .named("tone-controls-stop")
                            .position(Position::Absolute)
                            .left(move || pct(at(v.tone, dims.get().0) * 100.0))
                            .top(move || pct((1.0 - at(v.length, dims.get().1)) * 100.0))
                            .margin_left(-2.0)
                            .margin_top(-2.0)
                            .size(4.0)
                            .radius(2.0)
                            .background(move || if ready() { c.get().fg_muted } else { c.get().fg_faint })
                    },
                ))
                .child(
                    div()
                        .named("tone-controls-thumb")
                        .position(Position::Absolute)
                        .left(-THUMB / 2.0)
                        .top(-THUMB / 2.0)
                        .size(THUMB)
                        .radius(THUMB / 2.0)
                        .background(move || c.get().fg)
                        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Sm))
                        .translate_x(move || {
                            let v = current.get();
                            gui::style::Calc::px(at(v.tone, dims.get().0) * size.get().0)
                        })
                        .translate_y(move || {
                            let v = current.get();
                            gui::style::Calc::px((1.0 - at(v.length, dims.get().1)) * size.get().1)
                        })
                        .transition(Properties::TRANSFORM)
                        .ease(motion::EASE_OUT)
                        .duration_ms(move || {
                            if by_pointer.get() && !motion::reduced() {
                                180.0
                            } else {
                                0.0
                            }
                        }),
                );
            let pad = col(8.0)
                .named("tone-controls-pad-area")
                .role(Role::Group)
                .align_items(Align::Center)
                .flex_shrink(0.0)
                .child(axis_label("tone-controls-longer", |p| {
                    p.lengths.last().cloned().unwrap_or_default()
                }))
                .child(
                    div()
                        .named("tone-controls-pad")
                        .role(Role::Slider)
                        .aria_label("Tone and length")
                        .aria_value_range(move || {
                            let v = current.get();
                            let (t, l) = dims.get();
                            gui::ValueRange::default()
                                .now(Some(f64::from(fl(v.length.saturating_mul(t).saturating_add(v.tone)))))
                                .min(0.0)
                                .max(f64::from(fl(t.saturating_mul(l).saturating_sub(1))))
                                .text(Some(data.with(|p| p.value_text(v))))
                        })
                        .focusable()
                        .tab_stop(move || !disabled.get())
                        .disabled(move || disabled.get())
                        .interaction(i)
                        .position(Position::Relative)
                        .size(176.0)
                        .radius(move || c.get().radius.xl)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .background(move || c.get().inset)
                        .opacity(move || if disabled.get() { 0.5 } else { 1.0 })
                        .cursor(move || {
                            if disabled.get() {
                                Cursor::Default
                            } else {
                                Cursor::Pointer
                            }
                        })
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_key_down(keys)
                        .on_click(move |e| pick_at(e.x, e.y, e.bounds))
                        .on_drag(move |e| match e.phase {
                            DragPhase::Start => drag_from.set(Some((e.x, e.y))),
                            DragPhase::Move => {
                                if let Some((x0, y0)) = drag_from.get_untracked()
                                    && (e.x - x0).hypot(e.y - y0) > ::primitives::carousel::CLICK_SLOP
                                {
                                    gui::interact::claim_press();
                                    pick_at(e.x, e.y, e.bounds);
                                }
                            }
                            DragPhase::End | DragPhase::Cancel => drag_from.set(None),
                        })
                        .child(field),
                )
                .child(
                    row(0.0)
                        .aria_hidden(true)
                        .width(176.0)
                        .justify_content(Justify::Between)
                        .child(axis_label("tone-controls-first-tone", |p| {
                            p.tones.first().cloned().unwrap_or_default()
                        }))
                        .child(axis_label("tone-controls-shorter", |p| {
                            p.lengths.first().cloned().unwrap_or_default()
                        }))
                        .child(axis_label("tone-controls-last-tone", |p| {
                            p.tones.last().cloned().unwrap_or_default()
                        })),
                );
            let header = row(10.0)
                .child(
                    text_bound(move || {
                        let v = current.get();
                        data.with(|p| p.value_text(v))
                    })
                    .named("tone-controls-value")
                    .text_size(13.0)
                    .font_weight(600),
                )
                .child(
                    text_bound(move || {
                        let before = data.with(|p| word_count(&p.original));
                        match ready.get() {
                            Some(t) if !show_original.get() => format!("{before} → {}", words(word_count(&t))),
                            _ => words(before),
                        }
                    })
                    .named("tone-controls-count")
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_subtle),
                )
                .child(div().flex_grow(1.0))
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .disabled(move || ready.get().is_none())
                        .child(gui::text("Show original"))
                        .into_div()
                        .named("tone-controls-original")
                        .aria_pressed(move || {
                            Some(if show_original.get() {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                        })
                        .on_click(move |_| show_original.update(|o| *o = !*o)),
                );
            let error = move || {
                row(10.0)
                    .named("tone-controls-error")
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
                        text_bound(move || failed().unwrap_or_default())
                            .flex_grow(1.0)
                            .flex_shrink(1.0)
                            .min_width(0.0)
                            .text_size(13.0),
                    )
                    .child(show(
                        move || data.with(|p| p.on_retry.is_some()),
                        move || {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .child(gui::text("Retry"))
                                .into_div()
                                .named("tone-controls-retry")
                                .on_click(move |_| {
                                    let v = current.get_untracked();
                                    press.run(|| {
                                        if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                            f.call(v);
                                        }
                                    });
                                })
                        },
                    ))
            };
            let preview = col(10.0)
                .named("tone-controls-preview")
                .aria_live(Live::Polite)
                .child(show(
                    move || failed().is_none(),
                    move || {
                        text_bound(move || {
                            if show_original.get() {
                                data.with(|p| p.original.clone())
                            } else {
                                ready.get().unwrap_or_else(|| last.get())
                            }
                        })
                        .named("tone-controls-text")
                        .text_size(14.0)
                        .line_height(LineHeight::Px(24.0))
                        .text_color(move || {
                            if !show_original.get() && ready.get().is_none() {
                                c.get().fg_muted
                            } else {
                                c.get().fg
                            }
                        })
                    },
                ))
                .child(show(
                    move || loading() && !show_original.get(),
                    move || {
                        text_bound(|| "Rewriting".to_owned())
                            .named("tone-controls-loading")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .shimmer(motion::shimmer())
                    },
                ))
                .child(show(move || failed().is_some(), error));
            let actions = row(8.0)
                .justify_content(Justify::End)
                .child(show(
                    move || data.with(|p| p.on_cancel.is_some()),
                    move || {
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .child(gui::text("Keep original"))
                            .into_div()
                            .named("tone-controls-keep")
                            .on_click(move |_| {
                                press.run(|| {
                                    if let Some(f) = latest.now(|p| p.on_cancel.clone()) {
                                        f.call(());
                                    }
                                });
                            })
                    },
                ))
                .child(show(
                    move || data.with(|p| p.on_apply.is_some()),
                    move || {
                        button(ButtonVariant::Default, ButtonSize::Sm)
                            .disabled(move || disabled.get() || ready.get().is_none())
                            .child(glyph(gui::Icon::Check, 14.0))
                            .child(gui::text("Replace passage"))
                            .into_div()
                            .named("tone-controls-apply")
                            .on_click(move |_| {
                                if disabled.get_untracked() {
                                    return;
                                }
                                let v = current.get_untracked();
                                let Some(t) = ready.get_untracked() else {
                                    return;
                                };
                                press.run(|| {
                                    if let Some(f) = latest.now(|p| p.on_apply.clone()) {
                                        f.call((t, v));
                                    }
                                });
                            })
                    },
                ));
            row(24.0)
                .named("tone-controls")
                .role(Role::Region)
                .aria_label("Tone and length")
                .align_items(Align::Start)
                .text_color(move || c.get().fg)
                .child(pad)
                .child(
                    col(14.0)
                        .flex_grow(1.0)
                        .flex_shrink(1.0)
                        .min_width(0.0)
                        .child(header)
                        .child(preview)
                        .child(actions),
                )
        })
        .into_element()
    }
}
