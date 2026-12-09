//! Continue a clip from its last frame with a visible seam and a guarded request.
use super::duration_picker::{DurationPickerProps, VideoModelLimits, duration_picker};
use super::parts::{
    OnePress, action, col, controls, local, narrow, panel, picture, positive, quiet, ratio, row, status, title, unit,
};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Role, Signal, TextField};
/// Extension workflow state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ExtendClipStatus {
    /// The idle case.
    #[default]
    Idle,
    /// The generating case.
    Generating,
    /// The done case.
    Done,
    /// The error case.
    Error,
}
/// Prompt and validated extension cost.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ExtendClipRequest {
    /// The prompt for this record.
    pub prompt: String,
    /// The seconds for this record.
    pub seconds: f64,
    /// The cost for this record.
    pub cost: f64,
}

impl ExtendClipRequest {
    setters!(prompt: String, seconds: f64, cost: f64);
}
/// Inputs for [`extend_clip`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ExtendClipProps {
    /// The duration for this configuration.
    pub duration: f64,
    /// The frames for this configuration.
    pub frames: Vec<gui::ImageSource>,
    /// The last frame for this configuration.
    pub last_frame: Option<gui::ImageSource>,
    /// The last frame alt for this configuration.
    pub last_frame_alt: String,
    /// The options for this configuration.
    pub options: Vec<f64>,
    /// The seconds for this configuration.
    pub seconds: Option<f64>,
    /// Initial seconds when uncontrolled.
    pub default_seconds: f64,
    /// Callback invoked for seconds change.
    pub on_seconds_change: Option<gui::Callback<f64>>,
    /// The value for this configuration.
    pub value: Option<String>,
    /// Initial value when uncontrolled.
    pub default_value: String,
    /// Callback invoked for value change.
    pub on_value_change: Option<gui::Callback<String>>,
    /// The limits for this configuration.
    pub limits: VideoModelLimits,
    /// The balance for this configuration.
    pub balance: Option<f64>,
    /// Callback invoked for extend.
    pub on_extend: Option<gui::Callback<ExtendClipRequest>>,
    /// The status for this configuration.
    pub status: ExtendClipStatus,
    /// Current progress, if available.
    pub progress: Option<f64>,
    /// Callback invoked for stop.
    pub on_stop: Option<gui::Callback<()>>,
    /// The result frames for this configuration.
    pub result_frames: Vec<gui::ImageSource>,
    /// Error message, if any.
    pub error: Option<String>,
    /// Callback invoked for retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// The placeholder for this configuration.
    pub placeholder: String,
    /// Whether input is disabled.
    pub disabled: bool,
    /// Locale for formatting.
    pub locale: String,
}
impl Default for ExtendClipProps {
    fn default() -> Self {
        Self {
            duration: Default::default(),
            frames: Default::default(),
            last_frame: Default::default(),
            last_frame_alt: "Last frame".into(),
            options: vec![2.0, 4.0, 6.0],
            seconds: Default::default(),
            default_seconds: 4.0,
            on_seconds_change: Default::default(),
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: Default::default(),
            limits: Default::default(),
            balance: Default::default(),
            on_extend: Default::default(),
            status: Default::default(),
            progress: Default::default(),
            on_stop: Default::default(),
            result_frames: Default::default(),
            error: Default::default(),
            on_retry: Default::default(),
            placeholder: "Describe what happens next".into(),
            disabled: Default::default(),
            locale: Default::default(),
        }
    }
}
impl ExtendClipProps {
    setters!(duration: f64, frames: Vec<gui::ImageSource>, last_frame: Option<gui::ImageSource>, last_frame_alt: String, options: Vec<f64>, seconds: Option<f64>, default_seconds: f64, value: Option<String>, default_value: String, limits: VideoModelLimits, balance: Option<f64>, status: ExtendClipStatus, progress: Option<f64>, result_frames: Vec<gui::ImageSource>, error: Option<String>, placeholder: String, disabled: bool, locale: String);
    /// Set the handler.
    #[must_use]
    pub fn on_seconds_change(mut self, handler: impl Fn(f64) + 'static) -> Self {
        self.on_seconds_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_value_change(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_extend(mut self, handler: impl Fn(ExtendClipRequest) + 'static) -> Self {
        self.on_extend = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_stop = Some(gui::Callback::new(move |()| handler()));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(move |()| handler()));
        self
    }
}
/// Build the extend clip.
pub fn extend_clip<M>(props: impl IntoValue<ExtendClipProps, M>) -> Element {
    let props: Value<ExtendClipProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (seconds, set_seconds) = local(data.with_untracked(|p| p.default_seconds), move || {
            data.with(|p| p.seconds)
        });
        let (prompt, set_prompt) = local(data.with_untracked(|p| p.default_value.clone()), move || {
            data.with(|p| p.value.clone())
        });
        let field = TextField::new(gui::untrack(prompt));
        let value = Signal::new(gui::untrack(prompt));
        let _sync = gui::watch(prompt, move |text, _| value.set(text.clone()));
        let at = move || data.with(|p| p.limits.snap(seconds()));
        let cost = move || data.with(|p| p.limits.cost(at()));
        let original = move || positive(data.with(|p| p.duration));
        let length = move || original() + at();
        let busy = move || data.with(|p| p.status == ExtendClipStatus::Generating);
        let blocked = move || data.with(|p| p.disabled) || busy();
        let insufficient = move || data.with(|p| p.balance.is_some_and(|v| v.is_finite() && v < cost()));
        let local_notice = Signal::new(String::new());
        let guard = OnePress::new(move || data.with(|p| p.status));
        let last = move || data.with(|p| p.last_frame.clone().or_else(|| p.frames.last().cloned()));
        let stop = move || {
            if gui::untrack(busy)
                && !latest.now(|p| p.disabled)
                && let Some(f) = latest.now(|p| p.on_stop.clone())
                && guard.take()
            {
                f.call(());
            }
        };
        let submit = move || {
            if gui::untrack(blocked) || field.edit.with_untracked(|e| e.preedit().is_some()) {
                return;
            }
            if gui::untrack(insufficient) {
                local_notice.set("Not enough credits to extend".into());
                return;
            }
            let prompt = gui::untrack(prompt);
            if prompt.trim().is_empty() || gui::untrack(original) == 0.0 || gui::untrack(last).is_none() {
                return;
            }
            if let Some(f) = latest.now(|p| p.on_extend.clone()) {
                let request = ExtendClipRequest::default()
                    .prompt(prompt)
                    .seconds(gui::untrack(at))
                    .cost(gui::untrack(cost));
                guard.run(|| {
                    local_notice.set(String::new());
                    f.call(request);
                });
            }
        };
        let progress = move || {
            data.with(|p| {
                if p.status == ExtendClipStatus::Done {
                    1.0
                } else {
                    p.progress.map_or(0.0, unit)
                }
            })
        };
        let summary = move || {
            format!(
                "Clip of {} seconds, extended by {} seconds to {} seconds, {:.0}% rendered",
                original(),
                at(),
                length(),
                progress() * 100.0
            )
        };
        panel("extend-clip")
            .child(title(|| "Extend clip".into()))
            .child(
                row(0.0)
                    .named("extend-clip-timeline")
                    .role(Role::Image)
                    .aria_label(move || Some(summary()))
                    .child(
                        row(1.0)
                            .width(move || pct(narrow(ratio(original(), length()) * 100.0)))
                            .height(56.0)
                            .overflow(Overflow::Hidden)
                            .child(each(
                                move || (0..data.with(|p| p.frames.len().min(32))).collect::<Vec<_>>(),
                                |i| *i,
                                move |r| {
                                    let i = r.key();
                                    picture(
                                        move || data.with(|p| p.frames.get(i).cloned()),
                                        || "Original frame".into(),
                                        || 56.0,
                                    )
                                    .aria_hidden(true)
                                    .flex_grow(1.0)
                                    .flex_basis(0.0)
                                },
                            )),
                    )
                    .child(
                        gui::div()
                            .named("extend-clip-seam")
                            .width(2.0)
                            .height(56.0)
                            .background(move || c.get().accent)
                            .aria_hidden(true),
                    )
                    .child(
                        gui::div()
                            .height(56.0)
                            .position(Position::Relative)
                            .flex_grow(1.0)
                            .background(move || c.get().inset)
                            .aria_hidden(true)
                            .child(
                                gui::div()
                                    .position(Position::Absolute)
                                    .top(0.0)
                                    .height(56.0)
                                    .width(pct(100.0))
                                    .origin(Origin::At([Calc::px(0.0), Calc::px(0.0)]))
                                    .scale_x(move || narrow(progress()))
                                    .background(move || c.get().fill_active)
                                    .transition(Properties::TRANSFORM)
                                    .duration_ms(150.0),
                            )
                            .child(show(
                                move || data.with(|p| p.status == ExtendClipStatus::Done),
                                move || {
                                    row(1.0).height(56.0).animation(crate::motion::fade_in(0.2)).child(each(
                                        move || (0..data.with(|p| p.result_frames.len().min(32))).collect::<Vec<_>>(),
                                        |i| *i,
                                        move |r| {
                                            let i = r.key();
                                            picture(
                                                move || data.with(|p| p.result_frames.get(i).cloned()),
                                                || "Extended frame".into(),
                                                || 56.0,
                                            )
                                            .flex_grow(1.0)
                                            .flex_basis(0.0)
                                        },
                                    ))
                                },
                            )),
                    ),
            )
            .child(quiet(c, summary))
            .child(duration_picker(move || {
                data.with(|p| {
                    DurationPickerProps::default()
                        .value(Some(at()))
                        .label("Extension length".into())
                        .presets(p.options.clone())
                        .allow_custom(false)
                        .limits(p.limits.clone())
                        .balance(p.balance)
                        .disabled(blocked())
                        .on_value_change(move |v| set_seconds(v, latest.now(|p| p.on_seconds_change.clone())))
                })
            }))
            .child(
                row(6.0)
                    .child(picture(last, move || data.with(|p| p.last_frame_alt.clone()), || 54.0).width(96.0))
                    .child(
                        shadcn::textarea()
                            .field(field)
                            .model(value)
                            .on_change(move |s: String| {
                                set_prompt(s, latest.now(|p| p.on_value_change.clone()));
                                value.set(gui::untrack(prompt));
                            })
                            .named("extend-clip-prompt")
                            .placeholder(move || data.with(|p| p.placeholder.clone()))
                            .disabled(blocked)
                            .map(move |el| {
                                el.aria_label("Extension prompt")
                                    .on_key_down(controls(blocked, submit, stop, field))
                            }),
                    ),
            )
            .child(action(
                "extend-clip-submit",
                move || {
                    if busy() {
                        "Stop".into()
                    } else {
                        format!("Extend · {} credits", cost())
                    }
                },
                move || {
                    data.with(|p| p.disabled)
                        || (if busy() {
                            data.with(|p| p.on_stop.is_none())
                        } else {
                            insufficient()
                                || prompt().trim().is_empty()
                                || last().is_none()
                                || original() == 0.0
                                || data.with(|p| p.on_extend.is_none())
                        })
                },
                move || {
                    if gui::untrack(busy) {
                        stop();
                    } else {
                        submit();
                    }
                },
            ))
            .child(show(
                move || data.with(|p| p.status == ExtendClipStatus::Error),
                move || {
                    col(4.0)
                        .role(Role::Alert)
                        .child(quiet(c, move || {
                            data.with(|p| {
                                format!(
                                    "{} The original clip is unchanged.",
                                    p.error.as_deref().unwrap_or("Extension failed.")
                                )
                            })
                        }))
                        .child(show(
                            move || data.with(|p| p.on_retry.is_some()),
                            move || {
                                action(
                                    "extend-clip-retry",
                                    || "Retry".into(),
                                    move || blocked() || insufficient(),
                                    move || {
                                        if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                            guard.run(|| {
                                                f.call(());
                                            });
                                        }
                                    },
                                )
                            },
                        ))
                },
            ))
            .child(status(move || match data.with(|p| p.status) {
                ExtendClipStatus::Generating => format!("Extending · {:.0}%", progress() * 100.0),
                ExtendClipStatus::Done => "Extension complete".into(),
                _ => {
                    if insufficient() {
                        "Not enough credits to extend".into()
                    } else {
                        local_notice.get()
                    }
                }
            }))
    })
    .into_element()
}
