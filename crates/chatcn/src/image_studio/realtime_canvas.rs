//! Throttle sketch frames and keep the last accepted output visible.

use super::sketch_pad::{SketchPadProps, SketchSnapshot, sketch_pad};
use super::studio_parts::{action, button, card, checked, col, finite, heading, input_field, picture, row};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, Role, Signal, text_bound};

/// Client connection state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RealtimeStatus {
    /// Opening the session.
    Connecting,
    /// Streaming.
    #[default]
    Live,
    /// Recovering a connection.
    Reconnecting,
    /// The client disconnected.
    Error,
}
impl RealtimeStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Connecting => "Connecting",
            Self::Live => "Live",
            Self::Reconnecting => "Reconnecting",
            Self::Error => "Disconnected",
        }
    }
}
/// A tagged frame request.
#[derive(Clone, Debug, PartialEq)]
pub struct RealtimeFrame {
    /// Request id.
    pub id: u64,
    /// Current prompt.
    pub prompt: String,
    /// Adherence to the sketch.
    pub strength: f32,
    /// Render on white through the snapshot's raster method.
    pub sketch: SketchSnapshot,
}
/// Reply from a renderer.
#[derive(Clone, Debug, PartialEq)]
pub struct RealtimeOutput {
    /// Associated request id.
    pub frame_id: u64,
    /// Decoded output.
    pub image: gui::ImageSource,
}
/// Configuration for realtime canvas.
#[non_exhaustive]
#[derive(Clone)]
pub struct RealtimeCanvasProps {
    /// Connection state.
    pub status: Value<RealtimeStatus>,
    /// Failure details.
    pub error: Value<String>,
    /// Reconnect the client.
    pub on_retry: Option<Callback<()>>,
    /// Send a sketch frame to the client.
    pub on_frame: Option<Callback<RealtimeFrame>>,
    /// Decoded output tagged with its input id.
    pub output: Value<Option<RealtimeOutput>>,
    /// Override measured renderer latency.
    pub latency_ms: Value<Option<u64>>,
    /// Send rate ceiling.
    pub max_fps: Value<u32>,
    /// Frame output width.
    pub frame_width: Value<u32>,
    /// Prompt.
    pub prompt: Bind<String>,
    /// Follow-sketch strength.
    pub strength: Bind<f32>,
    /// Pause sending.
    pub paused: Bind<bool>,
    /// Report the displayed image for saving.
    pub on_save_frame: Option<Callback<gui::ImageSource>>,
    /// Latency alert threshold.
    pub slow_after_ms: Value<u64>,
    /// Pane ratio.
    pub aspect_ratio: Value<f32>,
    /// Sketch controls and initial drawing.
    pub sketch_props: SketchPadProps,
    /// Disable input.
    pub disabled: Value<bool>,
}

impl Default for RealtimeCanvasProps {
    fn default() -> Self {
        Self {
            status: Value::Fixed(RealtimeStatus::Live),
            error: Value::Fixed(String::new()),
            on_retry: None,
            on_frame: None,
            output: Value::Fixed(None),
            latency_ms: Value::Fixed(None),
            max_fps: Value::Fixed(12),
            frame_width: Value::Fixed(512),
            prompt: Bind::default_value(String::new()),
            strength: Bind::default_value(0.7),
            paused: Bind::default_value(false),
            on_save_frame: None,
            slow_after_ms: Value::Fixed(400),
            aspect_ratio: Value::Fixed(1.3333334),
            sketch_props: SketchPadProps::default(),
            disabled: Value::Fixed(false),
        }
    }
}

impl RealtimeCanvasProps {
    setters!(sketch_props: SketchPadProps);
    reactive!(status: RealtimeStatus, error: String, output: Option<RealtimeOutput>, latency_ms: Option<u64>, max_fps: u32, frame_width: u32, slow_after_ms: u64, aspect_ratio: f32, disabled: bool);
    handler!(on_retry: (), on_frame: RealtimeFrame, on_save_frame: gui::ImageSource);
    binding!(prompt, String, prompt_model, default_prompt, on_prompt_change);
    binding!(strength, f32, strength_model, default_strength, on_strength_change);
    binding!(paused, bool, paused_model, default_paused, on_paused_change);
}

/// Throttle sketch frames and keep the last accepted output visible.
pub fn realtime_canvas(props: RealtimeCanvasProps) -> Element {
    component(move || {
        let prompt = use_model(props.prompt);
        let strength = use_model(props.strength);
        let paused = use_model(props.paused);
        let field = input_field(prompt);
        let sketch = Signal::new(props.sketch_props.default_items.clone());
        let status = props.status;
        let status_line = status.clone();
        let enabled = props.disabled;
        let input_locked = enabled.clone();
        let output = props.output;
        let last = Signal::new(None::<RealtimeOutput>);
        let id = Signal::new(0_u64);
        let sent_at = Signal::new(None::<std::time::Duration>);
        let latency = Signal::new(None::<u64>);
        let timer = Signal::new(None::<gui::clock::TimerId>);
        let is_live = Computed::new(move || {
            read(&status) == RealtimeStatus::Live && !paused.get().unwrap_or_default() && !read(&enabled)
        });
        let push = props.on_frame;
        let width = props.frame_width;
        let shape = props.aspect_ratio;
        let sketch_shape = shape.clone();
        let send = move || {
            timer.set(None);
            if !is_live.get_untracked() {
                return;
            }
            if let Some(push) = &push {
                let next = id.get_untracked().saturating_add(1);
                id.set(next);
                sent_at.set(Some(gui::clock::current_time()));
                push.call(RealtimeFrame {
                    id: next,
                    prompt: prompt.get_untracked().unwrap_or_default(),
                    strength: finite(strength.get_untracked().unwrap_or(0.7), 0.0, 1.0, 0.7),
                    sketch: SketchSnapshot {
                        items: sketch.get_untracked(),
                        width: read(&width),
                        aspect: read(&shape),
                    },
                });
            }
        };
        let fps = props.max_fps;
        let schedule = move || {
            if !is_live.get_untracked() {
                if let Some(id) = timer.get_untracked() {
                    gui::clock::cancel(id);
                    timer.set(None);
                }
                return;
            }
            if timer.get_untracked().is_none() {
                let send = send.clone();
                let interval = 1000_u64.checked_div(u64::from(read(&fps).clamp(1, 60))).unwrap_or(84);
                timer.set(Some(gui::clock::after(
                    std::time::Duration::from_millis(interval),
                    send,
                )));
            }
        };
        let initial = schedule.clone();
        gui::on_mounted(initial);
        let _send = gui::watch(
            move || {
                (
                    is_live.get(),
                    sketch.get(),
                    prompt.get(),
                    strength.get().map(f32::to_bits),
                )
            },
            move |_, _| schedule(),
        );
        let _result = gui::watch(
            move || read(&output),
            move |result, _| {
                if let Some(result) = result {
                    if is_live.get_untracked()
                        && result.frame_id == id.get_untracked()
                        && last.with_untracked(|past| past.as_ref().is_none_or(|past| past.frame_id < result.frame_id))
                    {
                        last.set(Some(result.clone()));
                        latency.set(sent_at.get_untracked().map(|at| {
                            u64::try_from(gui::clock::current_time().saturating_sub(at).as_millis()).unwrap_or(u64::MAX)
                        }));
                    }
                }
            },
        );
        let mut sketch_props = props.sketch_props;
        let report = sketch_props.on_change.take();
        let show_error = status_line.clone();
        let old_disabled = sketch_props.disabled.clone();
        let sketch_locked = input_locked.clone();
        sketch_props.aspect_ratio = sketch_shape;
        let pad = sketch_pad(
            sketch_props
                .disabled(move || read(&old_disabled) || read(&sketch_locked))
                .on_change(move |snap| {
                    sketch.set(snap.items.clone());
                    if let Some(f) = &report {
                        f.call(snap);
                    }
                }),
        );
        let c = crate::use_chatcn();
        let own_latency = props.latency_ms;
        let ms = move || read(&own_latency).or_else(|| latency.get());
        let slow = props.slow_after_ms;
        card()
            .named("realtime-canvas")
            .child(
                row(10.0)
                    .child(
                        text_bound(move || {
                            if paused.get().unwrap_or_default() {
                                "Paused".into()
                            } else {
                                read(&status_line).label().into()
                            }
                        })
                        .role(Role::Status),
                    )
                    .child(
                        text_bound({
                            let ms = ms.clone();
                            move || ms().map(|n| format!("{n} ms")).unwrap_or_default()
                        })
                        .text_color(move || {
                            if ms().is_some_and(|n| n > read(&slow)) {
                                c.get().status.amber.fg
                            } else {
                                c.get().fg_muted
                            }
                        }),
                    ),
            )
            .child(show(
                move || read(&show_error) == RealtimeStatus::Error,
                move || {
                    let error = props.error.clone();
                    col(4.0)
                        .role(Role::Alert)
                        .child(text_bound(move || read(&error)))
                        .children(props.on_retry.clone().into_iter().map(|f| {
                            action("realtime-canvas-retry", "Reconnect", move || {
                                f.call(());
                            })
                        }))
                },
            ))
            .child(row(12.0).child(col(0.0).flex_grow(1.0).child(pad)).child(
                col(4.0).flex_grow(1.0).child(heading("Output")).child(picture(
                    move || last.with(|o| o.as_ref().map(|o| o.image.clone())),
                    || "Finished image".into(),
                    220.0,
                )),
            ))
            .child(
                shadcn::input()
                    .field(field)
                    .named("realtime-canvas-prompt")
                    .placeholder("Describe the output".to_owned())
                    .disabled(move || read(&input_locked)),
            )
            .child(
                row(4.0)
                    .child(action("realtime-canvas-less", "Follow less", move || {
                        strength.set(finite(strength.get_untracked().unwrap_or(0.7) - 0.05, 0.0, 1.0, 0.7))
                    }))
                    .child(text_bound(move || {
                        format!("Follow sketch · {:.0}%", 100.0 * strength.get().unwrap_or(0.7))
                    }))
                    .child(action("realtime-canvas-more", "Follow more", move || {
                        strength.set(finite(strength.get_untracked().unwrap_or(0.7) + 0.05, 0.0, 1.0, 0.7))
                    }))
                    .child(
                        button("realtime-canvas-pause", move || {
                            if paused.get().unwrap_or_default() {
                                "Resume".into()
                            } else {
                                "Pause".into()
                            }
                        })
                        .aria_pressed(move || checked(paused.get().unwrap_or_default()))
                        .on_click(move |_| paused.set(!paused.get_untracked().unwrap_or_default())),
                    )
                    .children(props.on_save_frame.into_iter().map(|f| {
                        action("realtime-canvas-save", "Save frame", move || {
                            if let Some(o) = last.get_untracked() {
                                f.call(o.image);
                            }
                        })
                        .disabled(move || last.with(Option::is_none))
                    })),
            )
    })
    .into_element()
}
