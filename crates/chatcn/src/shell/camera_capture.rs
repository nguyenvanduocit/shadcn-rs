//! Capture a supplied camera frame, adjust the crop, and ask a question.

use super::shell_parts::{action, card, col, control, row};
use super::shell_parts::{handler, reactive};
use crate::read;
use gui::component::once::component;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Element, IntoElement};
use gui::{DragPhase, Key, NamedKey, Role, Signal, TextField, Toggled, text};

/// One supplied camera frame or still image.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraFrame {
    /// Decoded image source.
    pub image: gui::ImageSource,
    /// Image description.
    pub alt: String,
}

/// An image is equal only to itself (shared pixels), which is a full equivalence.
impl Eq for CameraFrame {}

/// A rectangle in normalized image coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraCrop {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}
impl Default for CameraCrop {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        }
    }
}
impl CameraCrop {
    fn bounded(self) -> Self {
        let w = if self.w.is_finite() {
            self.w.clamp(0.05, 1.0)
        } else {
            1.0
        };
        let h = if self.h.is_finite() {
            self.h.clamp(0.05, 1.0)
        } else {
            1.0
        };
        let x = if self.x.is_finite() {
            self.x.clamp(0.0, 1.0 - w)
        } else {
            0.0
        };
        let y = if self.y.is_finite() {
            self.y.clamp(0.0, 1.0 - h)
        } else {
            0.0
        };
        Self { x, y, w, h }
    }
}

/// Captured frame with a requested crop and question.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraCaptureResult {
    /// Frozen frame.
    pub image: CameraFrame,
    /// Requested area.
    pub crop: CameraCrop,
    /// Question about the selected area.
    pub prompt: String,
}
/// Configuration for camera capture.
#[non_exhaustive]
#[derive(Clone)]
pub struct CameraCaptureProps {
    /// Most recent frame from a platform camera.
    pub stream: Value<Option<CameraFrame>>,
    /// Still image fallback.
    pub still: Value<Option<CameraFrame>>,
    /// Detected subject in frame fractions.
    pub subject: Value<Option<CameraCrop>>,
    /// Question suggestions for a captured image.
    pub suggestions: Value<Vec<String>>,
    /// Send the selected image area and question.
    pub on_ask: Option<Callback<CameraCaptureResult>>,
    /// Dismiss the capture screen.
    pub on_close: Option<Callback<()>>,
    /// Submit label.
    pub ask_label: Value<String>,
}

impl Default for CameraCaptureProps {
    fn default() -> Self {
        Self {
            stream: Value::Fixed(None),
            still: Value::Fixed(None),
            subject: Value::Fixed(None),
            suggestions: Value::Fixed(Vec::new()),
            on_ask: None,
            on_close: None,
            ask_label: Value::Fixed("Ask".into()),
        }
    }
}

impl CameraCaptureProps {
    reactive!(stream: Option<CameraFrame>, still: Option<CameraFrame>, subject: Option<CameraCrop>, suggestions: Vec<String>, ask_label: String);
    handler!(on_ask: CameraCaptureResult, on_close: ());
}

/// Capture a supplied camera frame, adjust the crop, and ask a question.
pub fn camera_capture(props: CameraCaptureProps) -> Element {
    component(move || {
        let shot = Signal::new(None::<CameraFrame>);
        let crop = Signal::new(CameraCrop::default());
        let flash = Signal::new(false);
        let prompt = TextField::new("");
        let preview = move || read(&props.stream).or_else(|| read(&props.still));
        let frame = preview.clone();
        let subject = props.subject;
        let c = crate::use_chatcn();
        let drag = Signal::new(None::<(f32, f32, CameraCrop)>);
        let subject_outline = subject.clone();
        let possible = frame.clone();
        let submit = props.on_ask;
        let ask = move || {
            if let (Some(image), Some(f)) = (shot.get_untracked(), &submit) {
                let words = prompt.text();
                if !words.trim().is_empty() && prompt.edit.with_untracked(|e| e.preedit().is_none()) {
                    f.call(CameraCaptureResult {
                        image,
                        crop: crop.get_untracked(),
                        prompt: words,
                    });
                }
            }
        };
        let keyboard = ask.clone();
        card()
            .named("camera-capture")
            .child(
                row(6.0)
                    .children(props.on_close.into_iter().map(|f| {
                        action("camera-capture-close", "Close", move || {
                            f.call(());
                        })
                    }))
                    .child(
                        control("camera-capture-flash", move || {
                            if flash.get() {
                                "Flash on".into()
                            } else {
                                "Flash off".into()
                            }
                        })
                        .aria_pressed(move || Some(if flash.get() { Toggled::True } else { Toggled::False }))
                        .on_click(move |_| flash.set(!flash.get_untracked())),
                    ),
            )
            .child(dynamic_view(
                move || shot.get().or_else(&preview),
                move |frame| {
                    let surface = col(0.0)
                        .named("camera-capture-viewfinder")
                        .min_height(180.0)
                        .position(Position::Relative)
                        .background(move || c.get().inset);
                    let subject = subject_outline.clone();
                    let outline = move || {
                        if shot.get().is_some() {
                            Some(crop.get())
                        } else {
                            read(&subject).map(CameraCrop::bounded)
                        }
                    };
                    let surface = surface
                        .on_drag(move |e| match e.phase {
                            DragPhase::Start if shot.get_untracked().is_some() => {
                                drag.set(Some((e.x, e.y, crop.get_untracked())));
                            }
                            DragPhase::Move => {
                                if let Some((x, y, initial)) = drag.get_untracked() {
                                    crop.set(
                                        CameraCrop {
                                            x: initial.x + (e.x - x) / e.bounds.width.max(1.0),
                                            y: initial.y + (e.y - y) / e.bounds.height.max(1.0),
                                            ..initial
                                        }
                                        .bounded(),
                                    );
                                }
                            }
                            DragPhase::Cancel => {
                                if let Some((_, _, initial)) = drag.get_untracked() {
                                    crop.set(initial);
                                }
                                drag.set(None);
                            }
                            DragPhase::End => drag.set(None),
                            DragPhase::Start => {}
                        })
                        .child(show(
                            {
                                let outline = outline.clone();
                                move || outline().is_some()
                            },
                            move || {
                                let outline = outline.clone();
                                let rect = move || outline().unwrap_or_default();
                                gui::div()
                                    .named("camera-capture-outline")
                                    .position(Position::Absolute)
                                    .left({
                                        let rect = rect.clone();
                                        move || pct(100.0 * rect().x)
                                    })
                                    .top({
                                        let rect = rect.clone();
                                        move || pct(100.0 * rect().y)
                                    })
                                    .width({
                                        let rect = rect.clone();
                                        move || pct(100.0 * rect().w)
                                    })
                                    .height(move || pct(100.0 * rect().h))
                                    .border(2.0)
                                    .border_color(move || c.get().accent)
                            },
                        ));
                    if let Some(frame) = frame {
                        surface.child(gui::image(frame.image.clone()).width(pct(100.0)).height(220.0))
                    } else {
                        surface.child(text("Camera unavailable").role(Role::Status))
                    }
                },
            ))
            .child(
                control("camera-capture-shutter", || "Take photo".into())
                    .disabled(move || possible().is_none())
                    .on_click(move |_| {
                        if let Some(frame) = frame() {
                            crop.set(read(&subject).unwrap_or_default().bounded());
                            shot.set(Some(frame));
                        }
                    }),
            )
            .child(show(
                move || shot.get().is_some(),
                move || {
                    let ask = ask.clone();
                    let keyboard = keyboard.clone();
                    let suggestions = props.suggestions.clone();
                    let label = props.ask_label.clone();
                    col(6.0)
                        .child(
                            control("camera-capture-crop", move || {
                                let c = crop.get();
                                format!("Crop {:.0}% × {:.0}%", 100.0 * c.w, 100.0 * c.h)
                            })
                            .role(Role::Slider)
                            .on_key_down(move |e| {
                                let (x, y) = match e.key {
                                    Key::Named(NamedKey::ArrowLeft) => (-0.02, 0.0),
                                    Key::Named(NamedKey::ArrowRight) => (0.02, 0.0),
                                    Key::Named(NamedKey::ArrowUp) => (0.0, -0.02),
                                    Key::Named(NamedKey::ArrowDown) => (0.0, 0.02),
                                    _ => return false,
                                };
                                let mut next = crop.get_untracked();
                                if e.modifiers.shift {
                                    next.w += x;
                                    next.h += y;
                                } else {
                                    next.x += x;
                                    next.y += y;
                                }
                                crop.set(next.bounded());
                                true
                            }),
                        )
                        .child(row(4.0).child(each(
                            move || read(&suggestions),
                            |s: &String| s.clone(),
                            move |item| {
                                control("camera-capture-suggestion", move || item.item())
                                    .on_click(move |_| prompt.set_text(item.item()))
                            },
                        )))
                        .child(
                            row(4.0)
                                .on_key_down(move |e| {
                                    if e.key == Key::Named(NamedKey::Enter)
                                        && prompt.edit.with_untracked(|e| e.preedit().is_none())
                                    {
                                        keyboard();
                                        true
                                    } else {
                                        false
                                    }
                                })
                                .child(
                                    shadcn::input()
                                        .field(prompt)
                                        .placeholder("Ask about this image".to_owned())
                                        .named("camera-capture-prompt"),
                                )
                                .child(control("camera-capture-ask", move || read(&label)).on_click(move |_| ask())),
                        )
                        .child(action("camera-capture-retake", "Retake", move || {
                            shot.set(None);
                            prompt.set_text("");
                        }))
                },
            ))
    })
    .into_element()
}
