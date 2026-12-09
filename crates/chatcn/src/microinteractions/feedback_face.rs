//! Feedback face interaction.

use super::run_check::{button, column, note, row};
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Key, NamedKey, Role, Signal, div, text_bound};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
/// Copy presented once feedback has been sent.
pub struct FeedbackThanks {
    /// Confirmation heading.
    pub title: String,
    /// Follow-up message.
    pub label: String,
}
impl Default for FeedbackThanks {
    fn default() -> Self {
        Self {
            title: "Thanks for telling us".into(),
            label: "Feedback sent".into(),
        }
    }
}
fn smile(value: f32, wink: bool, ink: gui::Color, paper: gui::Color) -> Vec<gui::Figure> {
    let brow = 37.0 - 2.0 * value;
    let height = 2.0 + value * 0.48;
    let mouth = 49.0 + value * 6.0;
    let mut shapes = vec![
        gui::Path::circle(46.0, 46.0, 40.0).fill(ink.opacity(0.25)),
        gui::Path::circle(46.0, 46.0, 37.0).fill(paper),
    ];
    for x in [32.0, 60.0] {
        let h = if wink && x < 46.0 { 0.7 } else { height };
        shapes.push(gui::Path::ellipse(x, 42.0, 2.9, h).fill(ink));
        shapes.push(crate::data::parts::stroke(
            gui::Path::builder()
                .move_to(x - 5.0, brow + 1.0)
                .quad_to(x, brow - 4.0, x + 5.0, brow + 1.0),
            ink,
            1.8,
            None,
        ));
    }
    shapes.push(crate::data::parts::stroke(
        gui::Path::builder()
            .move_to(31.0, 55.0)
            .quad_to(46.0, mouth, 61.0, 55.0),
        ink,
        2.8,
        None,
    ));
    for x in [24.0, 68.0] {
        shapes.push(gui::Path::ellipse(x, 53.0, 4.0, 2.5).fill(ink.opacity((value / 6.0).max(0.0))));
    }
    shapes
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct FeedbackFaceProps {
    /// value setting.
    pub value: Option<u8>,
    /// default value setting.
    pub default_value: u8,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<u8>>,
    /// labels setting.
    pub labels: [String; 5],
    /// title setting.
    pub title: String,
    /// context setting.
    pub context: String,
    /// thanks setting.
    pub thanks: FeedbackThanks,
    /// submitted setting.
    pub submitted: Option<bool>,
    /// on submit setting.
    pub on_submit: Option<gui::Callback<u8>>,
}
impl Default for FeedbackFaceProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            default_value: 2,
            on_value_change: None,
            labels: ["Terrible", "Not great", "Okay", "Good", "Loved it"].map(str::to_owned),
            title: "How did the agent do?".into(),
            context: "".into(),
            thanks: Default::default(),
            submitted: Default::default(),
            on_submit: None,
        }
    }
}
impl FeedbackFaceProps {
    setters!(value: Option<u8>, default_value: u8, labels: [String;5], title: String, context: String, thanks: FeedbackThanks, submitted: Option<bool>);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(u8) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the on submit callback.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(u8) + 'static) -> Self {
        self.on_submit = Some(gui::Callback::new(f));
        self
    }
}

/// Build the feedback face.
pub fn feedback_face<M>(props: impl IntoValue<FeedbackFaceProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let local = Signal::new(gui::untrack(move || p.with(|p| p.default_value)));
        let sent = Signal::new(false);
        let value = move || p.with(|p| p.value).unwrap_or_else(|| local.get()).min(4);
        let submitted = move || p.with(|p| p.submitted).unwrap_or_else(|| sent.get());
        let caption = move || p.with(|p| p.labels.get(usize::from(value())).cloned().unwrap_or_default());
        let editable = move || !submitted() && p.with(|p| p.value.is_none() || p.on_value_change.is_some());
        let set = move |next: u8| {
            let next = next.min(4);
            if !editable() || next == value() {
                return;
            }
            let (controlled, change) = source.now(|p| (p.value.is_some(), p.on_value_change.clone()));
            if !controlled {
                local.set(next);
            }
            if let Some(f) = change {
                let _ = f.call(next);
            }
        };
        let guard = crate::evals::scores_parts::OnePress::new(submitted);
        let submit = move || {
            if submitted() {
                return;
            }
            let (controlled, callback) = source.now(|p| (p.submitted.is_some(), p.on_submit.clone()));
            if let Some(f) = callback
                && guard.take()
            {
                if !controlled {
                    sent.set(true);
                }
                let _ = f.call(value());
            }
        };
        let (at, tick) = super::run_check::phase(value, Duration::from_millis(260), |_, _| true);
        let (wink, wink_tick) = super::run_check::phase(submitted, Duration::from_millis(630), |_, n| *n);
        let old = Signal::new(0_u8);
        let _prev = gui::watch(value, move |_, previous| old.set(*previous));
        let amount = move || {
            let t = at.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |start| {
                crate::motion::EASE_OUT.at((tick.get().saturating_sub(start).as_secs_f32() / 0.26).clamp(0.0, 1.0))
            });
            f32::from(old.get()) * (1.0 - t) + f32::from(value()) * t
        };
        let tilt = Signal::new(None::<(f32, f32)>);
        column()
            .named("feedback-face")
            .align_items(Align::Center)
            .padding(12.0)
            .child(note(move || p.with(|p| p.context.clone())))
            .child(
                text_bound(move || {
                    p.with(|p| {
                        if submitted() {
                            p.thanks.title.clone()
                        } else {
                            p.title.clone()
                        }
                    })
                })
                .font_weight(650),
            )
            .child(
                crate::data::parts::canvas(move || {
                    let tone = c.get();
                    let a = amount();
                    let ink = if a < 1.5 {
                        tone.status.red.fg
                    } else if a < 2.5 {
                        tone.status.amber.fg
                    } else {
                        tone.status.green.fg
                    };
                    let wink = wink
                        .get()
                        .filter(|_| !crate::motion::reduced())
                        .is_some_and(|at| (0.11..0.38).contains(&wink_tick.get().saturating_sub(at).as_secs_f32()));
                    smile(a, wink, ink, tone.card)
                })
                .width(92.0)
                .height(92.0)
                .aria_hidden(true)
                .rotate(move || {
                    if crate::motion::reduced() {
                        0.0
                    } else {
                        tilt.get().map_or(0.0, |t| t.1)
                    }
                }),
            )
            .child(
                note(move || {
                    if submitted() {
                        p.with(|p| p.thanks.label.clone())
                    } else {
                        caption()
                    }
                })
                .named("feedback-face-label")
                .role(Role::Status)
                .aria_live(gui::Live::Polite),
            )
            .child(
                div()
                    .named("feedback-face-slider")
                    .focusable()
                    .role(Role::Slider)
                    .aria_label("Rating")
                    .width(pct(100.0))
                    .height(34.0)
                    .position(Position::Relative)
                    .background(move || c.get().inset)
                    .radius(move || c.get().radius.md)
                    .aria_value_range(move || {
                        gui::ValueRange::default()
                            .min(0.0)
                            .max(4.0)
                            .now(Some(f64::from(value())))
                            .text(Some(caption()))
                    })
                    .unavailable(move || !editable())
                    .tab_stop(editable)
                    .on_key_down(move |e| {
                        let target = match e.key {
                            Key::Named(NamedKey::ArrowUp | NamedKey::ArrowRight) => value().saturating_add(1),
                            Key::Named(NamedKey::ArrowDown | NamedKey::ArrowLeft) => value().saturating_sub(1),
                            Key::Named(NamedKey::Home) => 0,
                            Key::Named(NamedKey::End) => 4,
                            _ => return false,
                        };
                        set(target);
                        true
                    })
                    .on_drag(move |e| {
                        if !editable() {
                            return;
                        }
                        match e.phase {
                            DragPhase::Start | DragPhase::Move => {
                                let previous = tilt.get_untracked().map_or(e.x, |t| t.0);
                                tilt.set(Some((e.x, ((e.x - previous) * 1.1).clamp(-12.0, 12.0))));
                                let unit = ((e.x - e.bounds.x) / e.bounds.width.max(1.0)).clamp(0.0, 1.0);
                                set(
                                    u8::try_from(crate::generative_ui::parts::whole(f64::from((unit * 4.0).round())))
                                        .unwrap_or(0),
                                );
                            }
                            DragPhase::End | DragPhase::Cancel => tilt.set(None),
                        }
                    })
                    .child(
                        div()
                            .position(Position::Absolute)
                            .left(0.0)
                            .top(0.0)
                            .bottom(0.0)
                            .width(move || pct((amount() + 0.5) / 4.5 * 100.0))
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().accent)
                            .aria_hidden(true)
                            .inert(true),
                    ),
            )
            .child(
                row()
                    .width(pct(100.0))
                    .child(note(move || p.with(|p| p.labels.first().cloned().unwrap_or_default())).flex_grow(1.0))
                    .child(note(move || p.with(|p| p.labels.last().cloned().unwrap_or_default()))),
            )
            .child(
                button(
                    "feedback-face-send",
                    move || {
                        if submitted() {
                            "Sent".into()
                        } else {
                            "Send feedback".into()
                        }
                    },
                    submit,
                )
                .unavailable(move || submitted() || guard.held() || p.with(|p| p.on_submit.is_none())),
            )
            .into_element()
    })
    .into_element()
}
