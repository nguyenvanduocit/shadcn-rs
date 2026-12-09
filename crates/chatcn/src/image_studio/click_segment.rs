//! Add and subtract segmentation points with keyboard and pointer history.

use super::mask_overlay::{MaskMode, MaskOverlayProps, MaskSource, mask_overlay};
use super::studio_parts::{History, StudioRaster, action, arrow, card, character, checked, col, finite, row, undo_key};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Key, NamedKey, Role, Signal, text_bound};

/// Point polarity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SegmentMode {
    /// Include this subject.
    #[default]
    Add,
    /// Exclude this subject.
    Subtract,
}
/// A normalized point in the source image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentPoint {
    /// Horizontal position in 0–1.
    pub x: f32,
    /// Vertical position in 0–1.
    pub y: f32,
    /// Point polarity.
    pub label: SegmentMode,
}
impl SegmentPoint {
    fn bits(self) -> (u32, u32, SegmentMode) {
        (self.x.to_bits(), self.y.to_bits(), self.label)
    }
}
/// One completed selection.
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentResult {
    /// Coverage plane.
    pub mask: MaskSource,
    /// Subject names.
    pub label: String,
}
/// Host segmenter input.
#[derive(Clone, Debug)]
pub struct SegmentRequest {
    /// Request points in their edit order.
    pub points: Vec<SegmentPoint>,
    answer: Callback<Result<Option<SegmentResult>, String>>,
}
impl SegmentRequest {
    /// Deliver a reply on the UI thread. Superseded replies do nothing.
    pub fn finish(&self, answer: Result<Option<SegmentResult>, String>) {
        self.answer.call(answer);
    }
}
#[derive(Clone, Default, PartialEq)]
struct SegmentAnswer {
    result: Option<SegmentResult>,
    error: Option<String>,
}
fn add_set(model: gui::UseModel<Vec<SegmentPoint>>, history: History<Vec<SegmentPoint>>) -> impl Fn() + Clone {
    move || {
        history.push(model.get_untracked().unwrap_or_default(), &Vec::new());
        model.set(Vec::new());
    }
}
/// Provide normal handling for segment answer.
pub(super) fn normal(x: f32, y: f32, b: gui::Bounds) -> (f32, f32) {
    (
        finite((x - b.x) / b.width.max(1.0), 0.0, 1.0, 0.5),
        finite((y - b.y) / b.height.max(1.0), 0.0, 1.0, 0.5),
    )
}
fn marker(
    at: impl Fn() -> (f32, f32) + Clone + 'static,
    glyph: &'static str,
    color: impl Fn() -> gui::Color + 'static,
) -> gui::Div {
    gui::div()
        .position(Position::Absolute)
        .pass_through()
        .left({
            let at = at.clone();
            move || pct(100.0 * at().0)
        })
        .top(move || pct(100.0 * at().1))
        .size(14.0)
        .radius(7.0)
        .background(color)
        .child(gui::text(glyph).text_size(10.0))
}
/// Configuration for click segment.
#[non_exhaustive]
#[derive(Clone)]
pub struct ClickSegmentProps {
    /// Source pixels.
    pub src: Value<Option<StudioRaster>>,
    /// Image description.
    pub alt: Value<String>,
    /// Placeholder width.
    pub width: Value<u32>,
    /// Placeholder height.
    pub height: Value<u32>,
    /// Placeholder ratio.
    pub aspect_ratio: Value<f32>,
    /// Selection points.
    pub points: Bind<Vec<SegmentPoint>>,
    /// Ask a host segmenter for a new mask.
    pub on_segment: Option<Callback<SegmentRequest>>,
    /// External mask.
    pub mask: Value<Option<MaskSource>>,
    /// External mask label.
    pub mask_label: Value<String>,
    /// External request pending.
    pub pending: Value<bool>,
    /// External failure.
    pub error: Value<Option<String>>,
    /// Retry external failure.
    pub on_retry: Option<Callback<()>>,
    /// Candidate mask under the cursor.
    pub hover_mask: Value<Option<MaskSource>>,
    /// Report the current cursor point.
    pub on_hover_change: Option<Callback<Option<SegmentPoint>>>,
    /// Point polarity.
    pub mode: Bind<SegmentMode>,
    /// Mask presentation.
    pub display: Bind<MaskMode>,
    /// Mask tint.
    pub color: Value<Option<gui::Color>>,
    /// Lock the editor.
    pub disabled: Value<bool>,
    /// Show editing controls.
    pub toolbar: Value<bool>,
    /// Empty state instructions.
    pub hint: Value<String>,
    /// Extra actions.
    pub actions: Option<Element>,
}

impl Default for ClickSegmentProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed(None),
            alt: Value::Fixed(String::new()),
            width: Value::Fixed(0),
            height: Value::Fixed(0),
            aspect_ratio: Value::Fixed(1.6),
            points: Bind::default_value(Vec::new()),
            on_segment: None,
            mask: Value::Fixed(None),
            mask_label: Value::Fixed("Selection".into()),
            pending: Value::Fixed(false),
            error: Value::Fixed(None),
            on_retry: None,
            hover_mask: Value::Fixed(None),
            on_hover_change: None,
            mode: Bind::default_value(SegmentMode::Add),
            display: Bind::default_value(MaskMode::Tint),
            color: Value::Fixed(None),
            disabled: Value::Fixed(false),
            toolbar: Value::Fixed(true),
            hint: Value::Fixed("Click the subject or move the crosshair and press Enter".into()),
            actions: None,
        }
    }
}

impl ClickSegmentProps {
    setters!(actions: Option<Element>);
    reactive!(src: Option<StudioRaster>, alt: String, width: u32, height: u32, aspect_ratio: f32, mask: Option<MaskSource>, mask_label: String, pending: bool, error: Option<String>, hover_mask: Option<MaskSource>, color: Option<gui::Color>, disabled: bool, toolbar: bool, hint: String);
    handler!(on_segment: SegmentRequest, on_retry: (), on_hover_change: Option<SegmentPoint>);
    binding!(
        points,
        Vec<SegmentPoint>,
        points_model,
        default_points,
        on_points_change
    );
    binding!(mode, SegmentMode, mode_model, default_mode, on_mode_change);
    binding!(display, MaskMode, display_model, default_display, on_display_change);
}

/// Add and subtract segmentation points with keyboard and pointer history.
pub fn click_segment(props: ClickSegmentProps) -> Element {
    component(move || {
        let points = use_model(props.points);
        let mode = use_model(props.mode);
        let display = use_model(props.display);
        let history = History::new();
        let cursor = Signal::new((0.5_f32, 0.5_f32));
        let local = Signal::new(SegmentAnswer::default());
        let epoch = Signal::new(0_u64);
        let running = Signal::new(false);
        let segment = props.on_segment;
        let image_props = props.src.clone();
        let request_image = image_props.clone();
        let ask = Callback::new(move |value: Vec<SegmentPoint>| {
            let id = epoch.get_untracked().saturating_add(1);
            epoch.set(id);
            running.set(false);
            if value.is_empty() {
                local.set(SegmentAnswer::default());
                return;
            }
            if let Some(segment) = &segment {
                running.set(true);
                let expected = value.clone();
                let source = read(&request_image);
                let current_image = request_image.clone();
                segment.call(SegmentRequest {
                    points: value,
                    answer: Callback::new(move |answer| {
                        if epoch.is_alive()
                            && epoch.get_untracked() == id
                            && running.get_untracked()
                            && points.get_untracked().as_ref() == Some(&expected)
                            && read(&current_image) == source
                        {
                            running.set(false);
                            local.set(match answer {
                                Ok(result) => SegmentAnswer { result, error: None },
                                Err(error) => SegmentAnswer {
                                    result: None,
                                    error: Some(error),
                                },
                            });
                        }
                    }),
                });
            }
        });
        let changed = ask.clone();
        let initial = ask.clone();
        let _points = gui::watch(
            move || (read(&image_props), points.get().unwrap_or_default()),
            move |(_, p), _| {
                changed.call(p.clone());
            },
        );
        gui::on_mounted(move || {
            initial.call(points.get_untracked().unwrap_or_default());
        });
        let disabled = props.disabled;
        let locked = disabled.clone();
        let edit_locked = disabled.clone();
        let set = Callback::new(move |next: Vec<SegmentPoint>| {
            if !read(&edit_locked) {
                history.push(points.get_untracked().unwrap_or_default(), &next);
                points.set(next);
            }
        });
        let add = move |(x, y): (f32, f32), subtract: bool| {
            let mut next = points.get_untracked().unwrap_or_default();
            next.push(SegmentPoint {
                x,
                y,
                label: if subtract {
                    SegmentMode::Subtract
                } else {
                    mode.get_untracked().unwrap_or_default()
                },
            });
            set.call(next);
        };
        let click = add.clone();
        let clear = add_set(points, history);
        let undo = move |redo| {
            if let Some(next) = history.travel(points.get_untracked().unwrap_or_default(), redo) {
                points.set(next);
            }
        };
        let keys = props.on_hover_change;
        let pointer = keys.clone();
        let leave = keys.clone();
        let alt = props.alt;
        let source = props.src;
        let mask = props.mask;
        let hover = props.hover_mask;
        let external_label = props.mask_label;
        let pending = props.pending;
        let error = props.error;
        let retry = props.on_retry;
        let c = crate::use_chatcn();
        card()
            .named("click-segment")
            .child(show(
                move || read(&props.toolbar),
                move || {
                    let disabled = disabled.clone();
                    let clear = clear.clone();
                    row(4.0)
                        .disabled(move || read(&disabled))
                        .child(
                            action("click-segment-add", "Add", move || mode.set(SegmentMode::Add))
                                .aria_pressed(move || checked(mode.get() == Some(SegmentMode::Add))),
                        )
                        .child(
                            action("click-segment-subtract", "Subtract", move || {
                                mode.set(SegmentMode::Subtract)
                            })
                            .aria_pressed(move || checked(mode.get() == Some(SegmentMode::Subtract))),
                        )
                        .child(
                            action("click-segment-undo", "Undo", move || undo(false))
                                .disabled(move || !history.can(false)),
                        )
                        .child(
                            action("click-segment-redo", "Redo", move || undo(true))
                                .disabled(move || !history.can(true)),
                        )
                        .child(action("click-segment-clear", "Clear", clear))
                        .children(
                            [
                                (MaskMode::Tint, "Tint"),
                                (MaskMode::Ants, "Ants"),
                                (MaskMode::Isolate, "Isolate"),
                                (MaskMode::Outline, "Outline"),
                            ]
                            .map(|(choice, label)| {
                                action("click-segment-display", label, move || display.set(choice))
                                    .aria_pressed(move || checked(display.get() == Some(choice)))
                            }),
                        )
                },
            ))
            .child(
                col(0.0)
                    .named("click-segment-surface")
                    .position(Position::Relative)
                    .focusable()
                    .role(Role::Group)
                    .aria_label({
                        let alt = alt.clone();
                        move || Some(format!("Select in {}", read(&alt)))
                    })
                    .disabled(move || read(&locked))
                    .on_click(move |e| click(normal(e.x, e.y, e.bounds), e.modifiers.shift))
                    .on_hover(move |inside| {
                        if !inside {
                            if let Some(f) = &leave {
                                f.call(None);
                            }
                        }
                    })
                    .on_pointer_move(move |e| {
                        if let Some(f) = &pointer {
                            let (x, y) = normal(e.x, e.y, e.bounds);
                            f.call(Some(SegmentPoint {
                                x,
                                y,
                                label: mode.get_untracked().unwrap_or_default(),
                            }));
                        }
                    })
                    .on_key_down(move |e| {
                        if let Some(redo) = undo_key(e) {
                            undo(redo);
                            return true;
                        }
                        if let Some((dx, dy)) = arrow(e) {
                            let (x, y) = cursor.get_untracked();
                            let step = if e.modifiers.shift { 0.1 } else { 0.02 };
                            let next = ((x + dx * step).clamp(0.0, 1.0), (y + dy * step).clamp(0.0, 1.0));
                            cursor.set(next);
                            if let Some(f) = &keys {
                                f.call(Some(SegmentPoint {
                                    x: next.0,
                                    y: next.1,
                                    label: mode.get_untracked().unwrap_or_default(),
                                }));
                            }
                            return true;
                        }
                        if character(e, "a") {
                            mode.set(SegmentMode::Add);
                            return true;
                        }
                        if character(e, "s") {
                            mode.set(SegmentMode::Subtract);
                            return true;
                        }
                        match e.key {
                            Key::Named(NamedKey::Enter) if !e.repeat => {
                                add(cursor.get_untracked(), e.modifiers.shift);
                                true
                            }
                            Key::Named(NamedKey::Escape | NamedKey::Delete) => {
                                add_set(points, history)();
                                true
                            }
                            _ => false,
                        }
                    })
                    .child(mask_overlay(
                        MaskOverlayProps {
                            src: source,
                            alt,
                            width: props.width,
                            height: props.height,
                            aspect_ratio: props.aspect_ratio,
                            color: props.color,
                            ..MaskOverlayProps::default()
                        }
                        .mask(move || {
                                read(&hover)
                                    .or_else(|| read(&mask))
                                    .or_else(|| local.with(|a| a.result.as_ref().map(|r| r.mask.clone())))
                            })
                            .mask_label(move || {
                                local
                                    .with(|a| a.result.as_ref().map(|r| r.label.clone()))
                                    .unwrap_or_else(|| read(&external_label))
                            })
                            .mode(move || display.get().unwrap_or_default())
                            .controls(false)
                            .pending(move || read(&pending) || running.get())
                            .pending_label("Segmenting…".to_owned())
                            .error(move || read(&error).or_else(|| local.with(|a| a.error.clone())))
                            .on_retry(move |_| {
                                if let Some(f) = &retry {
                                    f.call(());
                                } else {
                                    ask.call(points.get_untracked().unwrap_or_default());
                                }
                            }),
                    ))
                    .child(marker(move || cursor.get(), "+", move || c.get().accent))
                    .child(each(
                        move || {
                            points
                                .get()
                                .unwrap_or_default()
                                .into_iter()
                                .enumerate()
                                .map(|(i, p)| (i, p.bits()))
                                .collect()
                        },
                        |(i, _)| *i,
                        move |p| {
                            let add = move || p.with_item(|(_, p)| p.2 == SegmentMode::Add);
                            marker(
                                move || p.with_item(|(_, p)| (f32::from_bits(p.0), f32::from_bits(p.1))),
                                "•",
                                move || {
                                    if add() {
                                        c.get().status.green.fg
                                    } else {
                                        c.get().status.red.fg
                                    }
                                },
                            )
                        },
                    )),
            )
            .child(
                text_bound(move || {
                    let n = points.with(Vec::len).unwrap_or_default();
                    if n == 0 {
                        read(&props.hint)
                    } else {
                        format!("{n} selection points")
                    }
                })
                .role(Role::Status),
            )
            .children(props.actions)
    })
    .into_element()
}
