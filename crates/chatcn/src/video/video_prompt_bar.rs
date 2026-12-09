//! Compose a video request with camera, reference frames and a live credit budget.
use super::camera_motion_picker::{CameraMotionPickerProps, CameraMove, camera_motion_picker, describe_camera_moves};
use super::duration_picker::{DurationPickerProps, VideoModelLimits, duration_picker, price};
use super::parts::{OnePress, action, col, controls, local, panel, picture, quiet, row, status, toggle};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Signal, TextField};
/// Prompt-bar size and surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VideoPromptVariant {
    /// The default case.
    #[default]
    Default,
    /// The floating case.
    Floating,
    /// The hero case.
    Hero,
}
/// Generation lifecycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VideoPromptStatus {
    /// The idle case.
    #[default]
    Idle,
    /// The submitting case.
    Submitting,
    /// The generating case.
    Generating,
}
/// Host image slot to fill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VideoFrameSlot {
    /// The start case.
    #[default]
    Start,
    /// The end case.
    End,
}
/// Video model parameters at submission.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VideoPromptParams {
    /// The duration for this record.
    pub duration: f64,
    /// The aspect for this record.
    pub aspect: String,
    /// The camera for this record.
    pub camera: Vec<CameraMove>,
    /// The start frame for this record.
    pub start_frame: Option<gui::ImageSource>,
    /// The end frame for this record.
    pub end_frame: Option<gui::ImageSource>,
}
impl Default for VideoPromptParams {
    fn default() -> Self {
        Self {
            duration: 5.0,
            aspect: "16:9".into(),
            camera: Default::default(),
            start_frame: Default::default(),
            end_frame: Default::default(),
        }
    }
}
impl VideoPromptParams {
    setters!(duration: f64, aspect: String, camera: Vec<CameraMove>, start_frame: Option<gui::ImageSource>, end_frame: Option<gui::ImageSource>);
}
/// A validated generation request.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct VideoGenerationRequest {
    /// The prompt for this record.
    pub prompt: String,
    /// The params for this record.
    pub params: VideoPromptParams,
    /// The cost for this record.
    pub cost: f64,
}

impl VideoGenerationRequest {
    setters!(prompt: String, params: VideoPromptParams, cost: f64);
}
/// Inputs for [`video_prompt_bar`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VideoPromptBarProps {
    /// The value for this configuration.
    pub value: Option<String>,
    /// Initial value when uncontrolled.
    pub default_value: String,
    /// Callback invoked for value change.
    pub on_value_change: Option<gui::Callback<String>>,
    /// The params for this configuration.
    pub params: Option<VideoPromptParams>,
    /// Initial params when uncontrolled.
    pub default_params: VideoPromptParams,
    /// Callback invoked for params change.
    pub on_params_change: Option<gui::Callback<VideoPromptParams>>,
    /// The limits for this configuration.
    pub limits: VideoModelLimits,
    /// The model name for this configuration.
    pub model_name: String,
    /// The durations for this configuration.
    pub durations: Vec<f64>,
    /// The aspect ratios for this configuration.
    pub aspect_ratios: Vec<String>,
    /// The get cost for this configuration.
    pub get_cost: Option<gui::Derive<VideoPromptParams, f64>>,
    /// The balance for this configuration.
    pub balance: Option<f64>,
    /// Callback invoked for generate.
    pub on_generate: Option<gui::Callback<VideoGenerationRequest>>,
    /// The status for this configuration.
    pub status: VideoPromptStatus,
    /// Callback invoked for stop.
    pub on_stop: Option<gui::Callback<()>>,
    /// The end frame for this configuration.
    pub end_frame: bool,
    /// Callback invoked for pick frame.
    pub on_pick_frame: Option<gui::Callback<VideoFrameSlot>>,
    /// The variant for this configuration.
    pub variant: VideoPromptVariant,
    /// Whether input is disabled.
    pub disabled: bool,
    /// The placeholder for this configuration.
    pub placeholder: String,
}
impl Default for VideoPromptBarProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: Default::default(),
            params: Default::default(),
            default_params: Default::default(),
            on_params_change: Default::default(),
            limits: Default::default(),
            model_name: Default::default(),
            durations: vec![5.0, 10.0],
            aspect_ratios: ["16:9", "9:16", "1:1", "4:3", "21:9"].map(str::to_owned).to_vec(),
            get_cost: Default::default(),
            balance: Default::default(),
            on_generate: Default::default(),
            status: Default::default(),
            on_stop: Default::default(),
            end_frame: true,
            on_pick_frame: Default::default(),
            variant: Default::default(),
            disabled: Default::default(),
            placeholder: "Describe the video".into(),
        }
    }
}
impl VideoPromptBarProps {
    setters!(value: Option<String>, default_value: String, params: Option<VideoPromptParams>, default_params: VideoPromptParams, limits: VideoModelLimits, model_name: String, durations: Vec<f64>, aspect_ratios: Vec<String>, get_cost: Option<gui::Derive<VideoPromptParams,f64>>, balance: Option<f64>, status: VideoPromptStatus, end_frame: bool, variant: VideoPromptVariant, disabled: bool, placeholder: String);
    /// Set the handler.
    #[must_use]
    pub fn on_value_change(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_params_change(mut self, handler: impl Fn(VideoPromptParams) + 'static) -> Self {
        self.on_params_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_generate(mut self, handler: impl Fn(VideoGenerationRequest) + 'static) -> Self {
        self.on_generate = Some(gui::Callback::new(handler));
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
    pub fn on_pick_frame(mut self, handler: impl Fn(VideoFrameSlot) + 'static) -> Self {
        self.on_pick_frame = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the video prompt bar.
pub fn video_prompt_bar<M>(props: impl IntoValue<VideoPromptBarProps, M>) -> Element {
    let props: Value<VideoPromptBarProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (prompt, set_prompt) = local(data.with_untracked(|p| p.default_value.clone()), move || {
            data.with(|p| p.value.clone())
        });
        let (params, set_params) = local(data.with_untracked(|p| p.default_params.clone()), move || {
            data.with(|p| p.params.clone())
        });
        let field = TextField::new(gui::untrack(prompt));
        let value = Signal::new(gui::untrack(prompt));
        let _sync = gui::watch(prompt, move |v, _| value.set(v.clone()));
        let change_text = move |s: String| {
            set_prompt(s, latest.now(|p| p.on_value_change.clone()));
            value.set(gui::untrack(prompt));
        };
        let active = move || data.with(|p| p.status == VideoPromptStatus::Generating);
        let blocked = move || data.with(|p| p.disabled || p.status != VideoPromptStatus::Idle);
        let editor = Signal::new(None::<Chip>);
        let notice = Signal::new(String::new());
        let actual = move || {
            data.with(|p| {
                let mut state = params();
                state.duration = p.limits.snap(state.duration);
                if !p.end_frame {
                    state.end_frame = None;
                }
                state
            })
        };
        let cost = move || {
            data.with(|p| {
                let state = actual();
                price(p.get_cost.clone(), p.limits.cost(state.duration), state)
            })
        };
        let shortage = move || {
            data.with(|p| {
                p.balance
                    .filter(|b| b.is_finite())
                    .map_or(0.0, |b| (cost() - b).max(0.0))
            })
        };
        let guard = OnePress::new(move || data.with(|p| p.status));
        let change = move |op: PromptEdit| {
            if gui::untrack(blocked) {
                return;
            }
            let mut p = gui::untrack(actual);
            match op {
                PromptEdit::Duration(v) => p.duration = latest.now(|props| props.limits.snap(v)),
                PromptEdit::Aspect(v) => {
                    if latest.now(|p| p.aspect_ratios.contains(&v)) {
                        p.aspect = v;
                    } else {
                        return;
                    }
                }
                PromptEdit::Camera(v) => p.camera = v,
                PromptEdit::Remove(VideoFrameSlot::Start) => p.start_frame = None,
                PromptEdit::Remove(VideoFrameSlot::End) => p.end_frame = None,
            }
            set_params(p, latest.now(|p| p.on_params_change.clone()));
        };
        let stop = move || {
            if gui::untrack(active)
                && !latest.now(|p| p.disabled)
                && let Some(f) = latest.now(|p| p.on_stop.clone())
                && guard.take()
            {
                f.call(());
            } else {
                editor.set(None);
            }
        };
        let submit = move || {
            if gui::untrack(blocked) || field.edit.with_untracked(|e| e.preedit().is_some()) {
                return;
            }
            if gui::untrack(shortage) > 0.0 {
                notice.set(format!("Need {} more credits", gui::untrack(shortage)));
                return;
            }
            let input = gui::untrack(prompt);
            if input.trim().is_empty() {
                return;
            }
            let settings = gui::untrack(actual);
            if !latest.now(|p| p.aspect_ratios.contains(&settings.aspect)) {
                notice.set("Choose a supported aspect ratio".into());
                return;
            }
            if let Some(f) = latest.now(|p| p.on_generate.clone()) {
                let request = VideoGenerationRequest::default()
                    .prompt(input)
                    .params(settings)
                    .cost(gui::untrack(cost));
                guard.run(|| {
                    notice.set(String::new());
                    f.call(request);
                });
            }
        };
        panel("video-prompt-bar")
            .padding(move || match data.with(|p| p.variant) {
                VideoPromptVariant::Default => 12.0,
                VideoPromptVariant::Floating => 8.0,
                VideoPromptVariant::Hero => 20.0,
            })
            .child(
                shadcn::textarea()
                    .field(field)
                    .model(value)
                    .on_change(change_text)
                    .named("video-prompt-bar-prompt")
                    .disabled(blocked)
                    .placeholder(move || data.with(|p| p.placeholder.clone()))
                    .map(move |i| {
                        i.aria_label("Video prompt")
                            .on_key_down(controls(blocked, submit, stop, field))
                    }),
            )
            .child(
                row(5.0)
                    .flex_wrap(true)
                    .children([Chip::Duration, Chip::Aspect, Chip::Camera].map(|chip| {
                        toggle(
                            action(
                                "video-prompt-bar-chip",
                                move || {
                                    let p = actual();
                                    match chip {
                                        Chip::Duration => format!("Length: {} s", p.duration),
                                        Chip::Aspect => format!("Aspect ratio: {}", p.aspect),
                                        Chip::Camera => {
                                            if p.camera.is_empty() {
                                                "Camera motion: Static".into()
                                            } else {
                                                format!("Camera motion: {}", describe_camera_moves(&p.camera))
                                            }
                                        }
                                    }
                                },
                                blocked,
                                move || editor.set((editor.get_untracked() != Some(chip)).then_some(chip)),
                            ),
                            move || editor.get() == Some(chip),
                        )
                    })),
            )
            .child(show(
                move || editor.get() == Some(Chip::Duration),
                move || {
                    duration_picker(move || {
                        data.with(|p| {
                            DurationPickerProps::default()
                                .value(Some(actual().duration))
                                .presets(p.durations.clone())
                                .limits(p.limits.clone())
                                .balance(p.balance)
                                .model_name(p.model_name.clone())
                                .disabled(blocked())
                                .on_value_change(move |v| change(PromptEdit::Duration(v)))
                        })
                    })
                },
            ))
            .child(show(
                move || editor.get() == Some(Chip::Aspect),
                move || {
                    row(5.0).flex_wrap(true).child(each(
                        move || data.with(|p| p.aspect_ratios.clone()),
                        Clone::clone,
                        move |aspect| {
                            toggle(
                                action(
                                    "video-prompt-bar-aspect",
                                    move || aspect.item(),
                                    blocked,
                                    move || change(PromptEdit::Aspect(aspect.key())),
                                ),
                                move || actual().aspect == aspect.key(),
                            )
                        },
                    ))
                },
            ))
            .child(show(
                move || editor.get() == Some(Chip::Camera),
                move || {
                    camera_motion_picker(move || {
                        CameraMotionPickerProps::default()
                            .value(Some(actual().camera))
                            .disabled(blocked())
                            .on_value_change(move |v| change(PromptEdit::Camera(v)))
                    })
                },
            ))
            .child(
                row(6.0).children([VideoFrameSlot::Start, VideoFrameSlot::End].map(|slot| {
                    let read = move || {
                        let p = actual();
                        if slot == VideoFrameSlot::Start {
                            p.start_frame
                        } else {
                            p.end_frame
                        }
                    };
                    let label = if slot == VideoFrameSlot::Start {
                        "start frame"
                    } else {
                        "end frame"
                    };
                    show(
                        move || slot == VideoFrameSlot::Start || data.with(|p| p.end_frame),
                        move || {
                            col(4.0)
                                .child(show(
                                    move || read().is_some(),
                                    move || picture(read, move || label.into(), || 48.0).width(88.0),
                                ))
                                .child(action(
                                    "video-prompt-bar-frame",
                                    move || format!("{} {label}", if read().is_some() { "Replace" } else { "Add" }),
                                    move || blocked() || data.with(|p| p.on_pick_frame.is_none()),
                                    move || {
                                        if let Some(f) = latest.now(|p| p.on_pick_frame.clone()) {
                                            f.call(slot);
                                        }
                                    },
                                ))
                                .child(show(
                                    move || read().is_some(),
                                    move || {
                                        action(
                                            "video-prompt-bar-remove",
                                            move || format!("Remove {label}"),
                                            blocked,
                                            move || change(PromptEdit::Remove(slot)),
                                        )
                                    },
                                ))
                                .child(status(move || {
                                    if read().is_some() {
                                        format!("Set {label}")
                                    } else {
                                        String::new()
                                    }
                                }))
                        },
                    )
                })),
            )
            .child(
                row(6.0)
                    .child(
                        quiet(c, move || format!("{} credits", cost()))
                            .focusable()
                            .aria_label(move || {
                                Some(format!(
                                    "{} seconds, {} credits{}",
                                    actual().duration,
                                    cost(),
                                    if shortage() > 0.0 {
                                        format!(", need {} more", shortage())
                                    } else {
                                        String::new()
                                    }
                                ))
                            }),
                    )
                    .child(action(
                        "video-prompt-bar-send",
                        move || {
                            if active() {
                                "Stop".into()
                            } else if data.with(|p| p.status) == VideoPromptStatus::Submitting {
                                "Submitting".into()
                            } else {
                                "Generate".into()
                            }
                        },
                        move || {
                            data.with(|p| p.disabled)
                                || (if active() {
                                    data.with(|p| p.on_stop.is_none())
                                } else {
                                    blocked()
                                        || shortage() > 0.0
                                        || prompt().trim().is_empty()
                                        || data.with(|p| p.on_generate.is_none())
                                })
                        },
                        move || {
                            if gui::untrack(active) {
                                stop();
                            } else {
                                submit();
                            }
                        },
                    )),
            )
            .child(status(move || {
                if shortage() > 0.0 {
                    format!("Need {} more credits", shortage())
                } else {
                    notice.get()
                }
            }))
    })
    .into_element()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chip {
    Duration,
    Aspect,
    Camera,
}
enum PromptEdit {
    Duration(f64),
    Aspect(String),
    Camera(Vec<CameraMove>),
    Remove(VideoFrameSlot),
}
