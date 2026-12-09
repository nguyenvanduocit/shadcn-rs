//! Extend image framing with edge handles and undoable presets.

use super::studio_parts::{
    History, action, arrow, button, card, character, checked, col, finite, picture_height, row, undo_key,
};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{DragPhase, Key, NamedKey, Role, Signal, text_bound};

/// Frame in original image coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OutpaintFrame {
    /// Left edge, normally negative.
    pub x: f32,
    /// Top edge, normally negative.
    pub y: f32,
    /// Output width.
    pub width: f32,
    /// Output height.
    pub height: f32,
}
impl OutpaintFrame {
    fn extend(self, x: f32, y: f32, d: f32) -> Self {
        Self {
            x: self.x - if x < 0.0 { d } else { 0.0 },
            y: self.y - if y < 0.0 { d } else { 0.0 },
            width: self.width + if x != 0.0 { d } else { 0.0 },
            height: self.height + if y != 0.0 { d } else { 0.0 },
        }
    }
    fn fit(self, base: Self, aspect: OutpaintAspect) -> Self {
        let x = finite(self.x, -32768.0, 0.0, 0.0);
        let y = finite(self.y, -32768.0, 0.0, 0.0);
        let w = finite(self.width, base.width, 65536.0, base.width).max(base.width - x);
        let h = finite(self.height, base.height, 65536.0, base.height).max(base.height - y);
        if let Some(r) = aspect.ratio() {
            Self {
                x,
                y,
                width: w.max(h * r),
                height: h.max(w / r),
            }
        } else {
            Self {
                x,
                y,
                width: w,
                height: h,
            }
        }
    }
}
/// Output frame lock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OutpaintAspect {
    /// No ratio constraint.
    #[default]
    Free,
    /// Square.
    Square,
    /// 4:3.
    Classic,
    /// 3:2.
    Photo,
    /// 16:9.
    Wide,
    /// 9:16.
    Tall,
}
impl OutpaintAspect {
    const ALL: [Self; 6] = [
        Self::Free,
        Self::Square,
        Self::Classic,
        Self::Photo,
        Self::Wide,
        Self::Tall,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::Square => "1:1",
            Self::Classic => "4:3",
            Self::Photo => "3:2",
            Self::Wide => "16:9",
            Self::Tall => "9:16",
        }
    }
    fn ratio(self) -> Option<f32> {
        match self {
            Self::Free => None,
            Self::Square => Some(1.0),
            Self::Classic => Some(4.0 / 3.0),
            Self::Photo => Some(1.5),
            Self::Wide => Some(16.0 / 9.0),
            Self::Tall => Some(9.0 / 16.0),
        }
    }
}
/// Configuration for outpaint canvas.
#[non_exhaustive]
#[derive(Clone)]
pub struct OutpaintCanvasProps {
    /// Original image.
    pub src: Value<Option<gui::ImageSource>>,
    /// Image description.
    pub alt: Value<String>,
    /// Source width.
    pub width: Value<f32>,
    /// Source height.
    pub height: Value<f32>,
    /// Frame relative to the original.
    pub frame: Bind<Option<OutpaintFrame>>,
    /// Aspect lock.
    pub aspect: Bind<OutpaintAspect>,
    /// Offered aspect locks.
    pub aspects: Value<Vec<OutpaintAspect>>,
    /// Generate into the frame.
    pub on_generate: Option<Callback<OutpaintFrame>>,
    /// Generate action label.
    pub generate_label: Value<String>,
    /// Rendering the frame.
    pub generating: Value<bool>,
    /// Known rendering progress.
    pub progress: Value<Option<f32>>,
    /// Expected job duration.
    pub expected_ms: Value<u64>,
    /// Cancel an active job.
    pub on_cancel: Option<Callback<()>>,
    /// Generated frame.
    pub result: Value<Option<gui::ImageSource>>,
    /// Generation failure.
    pub error: Value<Option<String>>,
    /// Retry the last generation.
    pub on_retry: Option<Callback<()>>,
    /// Maximum output edge.
    pub max_size: Value<f32>,
    /// Frame snap step.
    pub step: Value<f32>,
    /// Lock framing.
    pub disabled: Value<bool>,
    /// Show presets and history controls.
    pub toolbar: Value<bool>,
    /// Stage height.
    pub stage_height: Value<f32>,
}

impl Default for OutpaintCanvasProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed(None),
            alt: Value::Fixed(String::new()),
            width: Value::Fixed(512.0),
            height: Value::Fixed(384.0),
            frame: Bind::default_value(None),
            aspect: Bind::default_value(OutpaintAspect::Free),
            aspects: Value::Fixed(OutpaintAspect::ALL.to_vec()),
            on_generate: None,
            generate_label: Value::Fixed("Extend image".into()),
            generating: Value::Fixed(false),
            progress: Value::Fixed(None),
            expected_ms: Value::Fixed(12000),
            on_cancel: None,
            result: Value::Fixed(None),
            error: Value::Fixed(None),
            on_retry: None,
            max_size: Value::Fixed(4096.0),
            step: Value::Fixed(8.0),
            disabled: Value::Fixed(false),
            toolbar: Value::Fixed(true),
            stage_height: Value::Fixed(440.0),
        }
    }
}

impl OutpaintCanvasProps {
    reactive!(src: Option<gui::ImageSource>, alt: String, width: f32, height: f32, aspects: Vec<OutpaintAspect>, generate_label: String, generating: bool, progress: Option<f32>, expected_ms: u64, result: Option<gui::ImageSource>, error: Option<String>, max_size: f32, step: f32, disabled: bool, toolbar: bool, stage_height: f32);
    handler!(on_generate: OutpaintFrame, on_cancel: (), on_retry: ());
    binding!(
        frame,
        Option<OutpaintFrame>,
        frame_model,
        default_frame,
        on_frame_change
    );
    binding!(aspect, OutpaintAspect, aspect_model, default_aspect, on_aspect_change);
}

/// Extend image framing with edge handles and undoable presets.
pub fn outpaint_canvas(props: OutpaintCanvasProps) -> Element {
    component(move || {
        let frame = use_model(props.frame);
        let aspect = use_model(props.aspect);
        let base = move || OutpaintFrame {
            x: 0.0,
            y: 0.0,
            width: finite(read(&props.width), 1.0, 32768.0, 512.0),
            height: finite(read(&props.height), 1.0, 32768.0, 384.0),
        };
        let base = std::rc::Rc::new(base);
        let base_read = base.clone();
        let current = move || {
            frame
                .get()
                .flatten()
                .unwrap_or_else(|| base_read())
                .fit(base_read(), aspect.get().unwrap_or_default())
        };
        let current = std::rc::Rc::new(current);
        let preview = Signal::new(None::<OutpaintFrame>);
        let history = History::new();
        let before = Signal::new(None::<(f32, f32, OutpaintFrame)>);
        let zoom = Signal::new(1.0_f32);
        let busy = props.generating.clone();
        let active = busy.clone();
        let error = props.error;
        let failed = error.clone();
        let shown_error = failed.clone();
        let lock = move || read(&props.disabled) || read(&busy);
        let lock = std::rc::Rc::new(lock);
        let sent = Signal::new(false);
        let _status = gui::watch(move || (read(&active), read(&error)), move |_, _| sent.set(false));
        let save = Callback::new({
            let current = current.clone();
            let base = base.clone();
            move |next: OutpaintFrame| {
                let next = next.fit(base(), aspect.get_untracked().unwrap_or_default());
                history.push(gui::untrack(|| current()), &next);
                frame.set(Some(next));
            }
        });
        let travel = {
            let current = current.clone();
            move |redo| {
                if let Some(next) = history.travel(gui::untrack(|| current()), redo) {
                    frame.set(Some(next));
                }
            }
        };
        let view = {
            let current = current.clone();
            move || preview.get().unwrap_or_else(|| current())
        };
        let preview_box = view.clone();
        let preview_drag = view.clone();
        let limit = props.max_size;
        let eligible = {
            let current = current.clone();
            let lock = lock.clone();
            move || {
                let f = current();
                !lock() && !sent.get() && f.width.max(f.height) <= read(&limit)
            }
        };
        let generate = props.on_generate;
        let run = {
            let current = current.clone();
            let eligible = eligible.clone();
            move || {
                if gui::untrack(&eligible) {
                    if let Some(f) = &generate {
                        sent.set(true);
                        f.call(gui::untrack(|| current()));
                    }
                }
            }
        };
        let retry = run.clone();
        let stage = props.stage_height;
        let note = props.step;
        let c = crate::use_chatcn();
        let options = props.aspects;
        let toolbar = props.toolbar;
        let original = props.src;
        let preview_base = base.clone();
        let preview_position = view.clone();
        let source_alt = props.alt.clone();
        let result = props.result;
        let showing_result = result.clone();
        card()
            .named("outpaint-canvas")
            .child(show(move || read(&toolbar), {
                let travel = travel.clone();
                let lock = lock.clone();
                move || {
                    let opts = options.clone();
                    let redo = travel.clone();
                    let undo = travel.clone();
                    let lock = lock.clone();
                    row(5.0)
                        .disabled(move || lock())
                        .child(each(
                            move || read(&opts),
                            |a| *a,
                            move |item| {
                                let a = item.key();
                                action("outpaint-canvas-aspect", a.label(), move || aspect.set(a))
                                    .aria_pressed(move || checked(aspect.get() == Some(a)))
                            },
                        ))
                        .child(
                            action("outpaint-canvas-undo", "Undo", move || undo(false))
                                .disabled(move || !history.can(false)),
                        )
                        .child(
                            action("outpaint-canvas-redo", "Redo", move || redo(true))
                                .disabled(move || !history.can(true)),
                        )
                }
            }))
            .child(
                col(6.0)
                    .named("outpaint-canvas-stage")
                    .height(move || finite(read(&stage), 160.0, 640.0, 440.0))
                    .background(move || c.get().inset)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .focusable()
                    .aria_label("Outpaint canvas")
                    .on_key_down(move |e| {
                        if let Some(redo) = undo_key(e) {
                            travel(redo);
                            return true;
                        }
                        if character(e, "+") {
                            zoom.update(|z| *z = (*z + 0.1).min(2.0));
                            true
                        } else if character(e, "-") {
                            zoom.update(|z| *z = (*z - 0.1).max(0.25));
                            true
                        } else if character(e, "0") {
                            zoom.set(1.0);
                            true
                        } else {
                            false
                        }
                    })
                    .child(
                        col(0.0)
                            .position(Position::Relative)
                            .border(1.0)
                            .border_color(move || c.get().accent)
                            .width({
                                let view = preview_box.clone();
                                move || finite(view().width / view().height, 0.35, 3.0, 1.0) * 120.0 * zoom.get()
                            })
                            .height(move || 120.0 * zoom.get())
                            .child(show(move || read(&showing_result).is_some(), {
                                let result = result.clone();
                                let alt = source_alt.clone();
                                move || {
                                    let result = result.clone();
                                    let alt = alt.clone();
                                    picture_height(
                                        move || read(&result),
                                        move || read(&alt),
                                        move || 120.0 * zoom.get(),
                                    )
                                }
                            }))
                            .child(show(
                                move || read(&result).is_none(),
                                move || {
                                    let at = preview_position.clone();
                                    let y = at.clone();
                                    let w = at.clone();
                                    let h = at.clone();
                                    let base = preview_base.clone();
                                    let source = original.clone();
                                    let alt = source_alt.clone();
                                    col(0.0)
                                        .position(Position::Absolute)
                                        .left(move || pct(-100.0 * at().x / at().width.max(1.0)))
                                        .top(move || pct(-100.0 * y().y / y().height.max(1.0)))
                                        .width({
                                            let base = base.clone();
                                            move || pct(100.0 * base().width / w().width.max(1.0))
                                        })
                                        .child(picture_height(
                                            move || read(&source),
                                            move || read(&alt),
                                            move || 120.0 * zoom.get() * base().height / h().height.max(1.0),
                                        ))
                                },
                            )),
                    )
                    .child(
                        row(4.0).children(
                            [
                                ("Left", -1.0, 0.0),
                                ("Top", 0.0, -1.0),
                                ("Right", 1.0, 0.0),
                                ("Bottom", 0.0, 1.0),
                            ]
                            .map(|(label, x, y)| {
                                let base = base.clone();
                                let current = current.clone();
                                let note = note.clone();
                                let saving = save.clone();
                                let modal = lock.clone();
                                let key_save = save.clone();
                                let drag_save = save.clone();
                                let key_current = current.clone();
                                let key_base = base.clone();
                                let click_note = note.clone();
                                button("outpaint-canvas-handle", move || label.to_owned())
                                    .role(Role::Slider)
                                    .aria_label(format!("{label} extension"))
                                    .disabled(move || modal())
                                    .on_click(move |_| {
                                        let n = finite(read(&click_note), 1.0, 256.0, 8.0);
                                        saving.call(gui::untrack(|| current()).extend(x, y, n));
                                    })
                                    .on_key_down(move |e| {
                                        if e.key == Key::Named(NamedKey::Home) {
                                            let f = gui::untrack(|| key_current());
                                            let source = key_base();
                                            let delta = if x < 0.0 {
                                                f.x
                                            } else if y < 0.0 {
                                                f.y
                                            } else if x > 0.0 {
                                                source.width - f.x - f.width
                                            } else {
                                                source.height - f.y - f.height
                                            };
                                            key_save.call(f.extend(x, y, delta));
                                            return true;
                                        }
                                        let b = gui::untrack(|| key_current());
                                        let delta = match e.key {
                                            Key::Named(NamedKey::PageUp) => 64.0,
                                            Key::Named(NamedKey::PageDown) => -64.0,
                                            _ => {
                                                let Some((dx, dy)) = arrow(e) else {
                                                    return false;
                                                };
                                                (dx * x + dy * y)
                                                    * if e.modifiers.shift {
                                                        64.0
                                                    } else {
                                                        finite(read(&note), 1.0, 256.0, 8.0)
                                                    }
                                            }
                                        };
                                        key_save.call(b.extend(x, y, delta));
                                        true
                                    })
                                    .on_drag({
                                        let current = preview_drag.clone();
                                        move |e| match e.phase {
                                            DragPhase::Start => {
                                                before.set(Some((e.x, e.y, gui::untrack(|| current()))))
                                            }
                                            DragPhase::Move | DragPhase::End => {
                                                if let Some((sx, sy, initial)) = before.get_untracked() {
                                                    let change = ((e.x - sx) * x + (e.y - sy) * y) * 4.0;
                                                    let next = initial
                                                        .extend(x, y, change)
                                                        .fit(base(), aspect.get_untracked().unwrap_or_default());
                                                    if e.phase == DragPhase::End {
                                                        drag_save.call(next);
                                                        before.set(None);
                                                        preview.set(None);
                                                    } else {
                                                        preview.set(Some(next));
                                                    }
                                                }
                                            }
                                            DragPhase::Cancel => {
                                                before.set(None);
                                                preview.set(None);
                                            }
                                        }
                                    })
                            }),
                        ),
                    ),
            )
            .child(
                text_bound(move || {
                    let frame = view();
                    format!("{:.0} × {:.0} px", frame.width, frame.height)
                })
                .role(Role::Status),
            )
            .child(show(
                move || read(&props.generating),
                move || {
                    let progress = props.progress.clone();
                    col(4.0)
                        .child(
                            text_bound(move || {
                                read(&progress).map_or_else(
                                    || "Extending image…".into(),
                                    |p| format!("Extending image · {:.0}%", 100.0 * finite(p, 0.0, 1.0, 0.0)),
                                )
                            })
                            .role(Role::Status),
                        )
                        .children(props.on_cancel.clone().into_iter().map(|f| {
                            action("outpaint-canvas-cancel", "Cancel", move || {
                                f.call(());
                            })
                        }))
                },
            ))
            .child(show(
                move || read(&failed).is_some(),
                move || {
                    let error = shown_error.clone();
                    let retry = retry.clone();
                    let supplied = props.on_retry.clone();
                    col(4.0)
                        .role(Role::Alert)
                        .child(text_bound(move || read(&error).unwrap_or_default()))
                        .child(action("outpaint-canvas-retry", "Retry", move || {
                            if let Some(f) = &supplied {
                                f.call(());
                            } else {
                                retry();
                            }
                        }))
                },
            ))
            .child(
                button("outpaint-canvas-generate", move || read(&props.generate_label))
                    .disabled(move || !eligible())
                    .on_click(move |_| run()),
            )
    })
    .into_element()
}
