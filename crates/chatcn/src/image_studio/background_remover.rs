//! Refine a model cutout with keep and remove strokes.

use super::click_segment::normal;
use super::mask_overlay::{MaskSource, unit_to_byte};
use super::relight_sphere::range;
use super::sketch_pad::distance_segment;
use super::studio_parts::{
    History, StudioRaster, action, button, card, character, checked, col, delay, finite, picture_height, row, undo_key,
};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, DragPhase, Key, NamedKey, Role, Signal, text_bound};

/// Brush polarity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CutoutTool {
    /// Restore original pixels.
    Keep,
    /// Remove pixels.
    #[default]
    Remove,
}
/// A correction stroke.
#[derive(Clone, Debug, PartialEq)]
pub struct MaskStroke {
    /// Normalized path.
    pub points: Vec<(f32, f32)>,
    /// Polarity.
    pub tool: CutoutTool,
    /// Diameter relative to width.
    pub diameter: f32,
    /// Soft edge relative to width.
    pub softness: f32,
}
/// A preview backdrop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutoutBackground {
    /// Stable id.
    pub id: String,
    /// Description.
    pub label: String,
    /// RGB or transparent.
    pub rgb: Option<[u8; 3]>,
}
impl CutoutBackground {
    fn standard() -> Vec<Self> {
        [
            ("transparent", "Transparent", None),
            ("white", "White", Some([255; 3])),
            ("black", "Black", Some([0; 3])),
        ]
        .map(|(id, label, rgb)| Self {
            id: id.into(),
            label: label.into(),
            rgb,
        })
        .to_vec()
    }
}
/// Cutout export data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutoutExport {
    /// Suggested filename.
    pub filename: String,
    /// Straight-alpha output.
    pub image: StudioRaster,
}
/// Apply a matte and edge corrections to the original pixels.
pub fn cutout(image: &StudioRaster, mask: Option<&MaskSource>, strokes: &[MaskStroke]) -> Option<StudioRaster> {
    let (w, h) = image.size();
    let mask = mask.filter(|m| m.size() == (w, h))?;
    let w16 = u16::try_from(w).ok()?;
    let h16 = u16::try_from(h).ok()?;
    let stride = usize::from(w16);
    let mut rgba = image.rgba().to_vec();
    for (at, (px, a)) in rgba.chunks_exact_mut(4).zip(mask.alpha()).enumerate() {
        let [_, _, _, original] = px else {
            continue;
        };
        let x = f32::from(u16::try_from(at % stride).ok()?) / f32::from(w16);
        let y = f32::from(u16::try_from(at / stride).ok()?) / f32::from(h16);
        let ratio = f32::from(h16) / f32::from(w16);
        let mut alpha = f32::from(*a) / 255.0;
        for stroke in strokes {
            let Some(first) = stroke.points.first() else {
                continue;
            };
            let start = (first.0, first.1 * ratio);
            let p = (x, y * ratio);
            let distance = stroke
                .points
                .windows(2)
                .fold(distance_segment(p, start, start), |best, pair| {
                    let [a, b] = pair else {
                        return best;
                    };
                    best.min(distance_segment(p, (a.0, a.1 * ratio), (b.0, b.1 * ratio)))
                });
            let edge = stroke.softness.max(0.00001);
            let layer = finite((stroke.diameter * 0.5 - distance) / edge, 0.0, 1.0, 0.0);
            alpha = match stroke.tool {
                CutoutTool::Keep => alpha + (1.0 - alpha) * layer,
                CutoutTool::Remove => alpha * (1.0 - layer),
            };
        }
        *original = unit_to_byte(alpha * f32::from(*original) / 255.0);
    }
    StudioRaster::new(w, h, rgba)
}
/// Configuration for background remover.
#[non_exhaustive]
#[derive(Clone)]
pub struct BackgroundRemoverProps {
    /// Original pixels.
    pub src: Value<Option<StudioRaster>>,
    /// Image description.
    pub alt: Value<String>,
    /// Placeholder width.
    pub width: Value<u32>,
    /// Placeholder height.
    pub height: Value<u32>,
    /// Placeholder ratio.
    pub aspect_ratio: Value<f32>,
    /// Model matte.
    pub mask: Value<Option<MaskSource>>,
    /// Waiting for removal.
    pub processing: Value<bool>,
    /// Known completion fraction.
    pub progress: Value<Option<f32>>,
    /// Processing failure.
    pub error: Value<Option<String>>,
    /// Retry background removal.
    pub on_retry: Option<Callback<()>>,
    /// Brush polarity.
    pub tool: Bind<CutoutTool>,
    /// Brush diameter.
    pub size: Bind<f32>,
    /// Edge softness.
    pub softness: Bind<f32>,
    /// Preview backdrop id.
    pub background: Bind<String>,
    /// Available backdrops.
    pub backgrounds: Value<Vec<CutoutBackground>>,
    /// Initial corrections.
    pub default_strokes: Vec<MaskStroke>,
    /// Report committed corrections.
    pub on_strokes_change: Option<Callback<Vec<MaskStroke>>>,
    /// Receive the final transparent raster.
    pub on_export: Option<Callback<CutoutExport>>,
    /// Export filename.
    pub filename: Value<String>,
    /// Lock editing.
    pub disabled: Value<bool>,
    /// Show correction controls.
    pub toolbar: Value<bool>,
    /// Content below the canvas.
    pub footer: Option<Element>,
}

impl Default for BackgroundRemoverProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed(None),
            alt: Value::Fixed(String::new()),
            width: Value::Fixed(0),
            height: Value::Fixed(0),
            aspect_ratio: Value::Fixed(1.6),
            mask: Value::Fixed(None),
            processing: Value::Fixed(false),
            progress: Value::Fixed(None),
            error: Value::Fixed(None),
            on_retry: None,
            tool: Bind::default_value(CutoutTool::Remove),
            size: Bind::default_value(36.0),
            softness: Bind::default_value(1.0),
            background: Bind::default_value("transparent".into()),
            backgrounds: Value::Fixed(CutoutBackground::standard()),
            default_strokes: Vec::new(),
            on_strokes_change: None,
            on_export: None,
            filename: Value::Fixed("cutout.png".into()),
            disabled: Value::Fixed(false),
            toolbar: Value::Fixed(true),
            footer: None,
        }
    }
}

impl BackgroundRemoverProps {
    setters!(default_strokes: Vec<MaskStroke>, footer: Option<Element>);
    reactive!(src: Option<StudioRaster>, alt: String, width: u32, height: u32, aspect_ratio: f32, mask: Option<MaskSource>, processing: bool, progress: Option<f32>, error: Option<String>, backgrounds: Vec<CutoutBackground>, filename: String, disabled: bool, toolbar: bool);
    handler!(on_retry: (), on_strokes_change: Vec<MaskStroke>, on_export: CutoutExport);
    binding!(tool, CutoutTool, tool_model, default_tool, on_tool_change);
    binding!(size, f32, size_model, default_size, on_size_change);
    binding!(softness, f32, softness_model, default_softness, on_softness_change);
    binding!(
        background,
        String,
        background_model,
        default_background,
        on_background_change
    );
}

/// Refine a model cutout with keep and remove strokes.
pub fn background_remover(props: BackgroundRemoverProps) -> Element {
    component(move || {
        let tool = use_model(props.tool);
        let size = use_model(props.size);
        let soft = use_model(props.softness);
        let back = use_model(props.background);
        let strokes = Signal::new(props.default_strokes);
        let history = History::new();
        let draft = Signal::new(None::<MaskStroke>);
        let original = Signal::new(false);
        let disabled = props.disabled;
        let processing = props.processing;
        let waiting = processing.clone();
        let pending = delay(move || read(&processing), std::time::Duration::from_millis(300));
        let lock = move || read(&disabled) || read(&waiting);
        let dimensions = props.src.clone();
        let source = props.src;
        let current = source.clone();
        let input = Computed::new(move || read(&source).and_then(|r| r.image()));
        let mask = props.mask;
        let ready = mask.clone();
        let raster = Computed::new(move || cutout(&read(&current)?, read(&mask).as_ref(), &strokes.get()));
        let preview = Computed::new(move || {
            if original.get() {
                input.get()
            } else {
                raster.with(|r| r.as_ref().and_then(StudioRaster::image))
            }
        });
        let report = props.on_strokes_change;
        let apply = Callback::new(move |marks: Vec<MaskStroke>| {
            strokes.set(marks.clone());
            if let Some(f) = &report {
                f.call(marks);
            }
        });
        let clear = apply.clone();
        let rewind = apply.clone();
        let drag = apply.clone();
        let travel = move |redo| {
            if let Some(next) = history.travel(strokes.get_untracked(), redo) {
                rewind.call(next);
            }
        };
        let undo = travel.clone();
        let reset = move || {
            history.push(strokes.get_untracked(), &Vec::new());
            clear.call(Vec::new());
        };
        let reset_key = reset.clone();
        let diameter = move || finite(size.get().unwrap_or(36.0), 6.0, 120.0, 36.0);
        let backdrops = props.backgrounds;
        let choices = backdrops.clone();
        let c = crate::use_chatcn();
        let surface_lock = lock.clone();
        let execute = props.on_export;
        let file = props.filename;
        let caption = props.alt;
        let height = move || {
            let (w, h) = read(&dimensions).map_or_else(|| (read(&props.width), read(&props.height)), |r| r.size());
            let aspect = if w > 0 && h > 0 {
                crate::observability::parts::narrow(f64::from(w) / f64::from(h))
            } else {
                read(&props.aspect_ratio)
            };
            finite(340.0 / finite(aspect, 0.4, 4.0, 1.6), 120.0, 330.0, 224.0)
        };
        let error = props.error;
        let failed = error.clone();
        card()
            .named("background-remover")
            .child(show(
                move || read(&props.toolbar),
                move || {
                    let backgrounds = choices.clone();
                    let reset = reset.clone();
                    let undo = undo.clone();
                    let redo = undo.clone();
                    col(5.0)
                        .disabled(lock.clone())
                        .child(
                            row(4.0)
                                .child(
                                    action("background-remover-keep", "Keep", move || tool.set(CutoutTool::Keep))
                                        .aria_pressed(move || checked(tool.get() == Some(CutoutTool::Keep))),
                                )
                                .child(
                                    action("background-remover-remove", "Remove", move || {
                                        tool.set(CutoutTool::Remove)
                                    })
                                    .aria_pressed(move || checked(tool.get() == Some(CutoutTool::Remove))),
                                )
                                .child(
                                    action("background-remover-undo", "Undo", move || undo(false))
                                        .disabled(move || !history.can(false)),
                                )
                                .child(
                                    action("background-remover-redo", "Redo", move || redo(true))
                                        .disabled(move || !history.can(true)),
                                )
                                .child(action("background-remover-reset", "Reset edges", reset)),
                        )
                        .child(range(
                            "background-remover-size",
                            "Brush size",
                            6.0,
                            120.0,
                            4.0,
                            diameter,
                            move |v| size.set(v),
                        ))
                        .child(range(
                            "background-remover-softness",
                            "Edge softness",
                            0.0,
                            16.0,
                            1.0,
                            move || soft.get().unwrap_or(1.0),
                            move |v| soft.set(v),
                        ))
                        .child(row(4.0).aria_label("Backdrop").child(each(
                            move || read(&backgrounds),
                            |b| b.id.clone(),
                            move |item| {
                                button("background-remover-background", move || {
                                    item.with_item(|b| b.label.clone())
                                })
                                .aria_pressed(move || {
                                    checked(back.with(|id| item.with_item(|b| &b.id == id)).unwrap_or_default())
                                })
                                .on_click(move |_| back.set(item.key()))
                            },
                        )))
                },
            ))
            .child(
                col(0.0)
                    .named("background-remover-surface")
                    .focusable()
                    .disabled(surface_lock)
                    .aria_label({
                        let alt = caption.clone();
                        move || Some(format!("Cutout of {}", read(&alt)))
                    })
                    .background(move || {
                        read(&backdrops)
                            .into_iter()
                            .find(|b| b.id == back.get().unwrap_or_default())
                            .and_then(|b| b.rgb)
                            .map(|[r, g, b]| gui::Color::hex((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)))
                            .or_else(|| Some(c.get().inset))
                    })
                    .on_key_down(move |e| {
                        if let Some(redo) = undo_key(e) {
                            travel(redo);
                            return true;
                        }
                        if character(e, "k") || character(e, "b") {
                            tool.set(CutoutTool::Keep);
                            return true;
                        }
                        if character(e, "r") || character(e, "e") {
                            tool.set(CutoutTool::Remove);
                            return true;
                        }
                        if character(e, "\\") {
                            original.set(true);
                            return true;
                        }
                        if e.key == Key::Named(NamedKey::Delete) {
                            reset_key();
                            return true;
                        }
                        if character(e, "[") || character(e, "]") {
                            let step = if e.modifiers.shift { 16.0 } else { 4.0 };
                            size.set(finite(
                                gui::untrack(diameter) + if character(e, "]") { step } else { -step },
                                6.0,
                                120.0,
                                36.0,
                            ));
                            return true;
                        }
                        false
                    })
                    .on_key_up(move |e| {
                        if character(e, "\\") {
                            original.set(false);
                            true
                        } else {
                            false
                        }
                    })
                    .on_drag(move |e| {
                        if read(&ready).is_none() {
                            return;
                        }
                        let point = normal(e.x, e.y, e.bounds);
                        match e.phase {
                            DragPhase::Start => draft.set(Some(MaskStroke {
                                points: vec![point],
                                tool: tool.get_untracked().unwrap_or_default(),
                                diameter: gui::untrack(diameter) / e.bounds.width.max(1.0),
                                softness: soft.get_untracked().unwrap_or(1.0) / e.bounds.width.max(1.0),
                            })),
                            DragPhase::Move => draft.update(|s| {
                                if let Some(s) = s {
                                    s.points.push(point);
                                }
                            }),
                            DragPhase::End => {
                                if let Some(mut s) = draft.get_untracked() {
                                    s.points.push(point);
                                    let before = strokes.get_untracked();
                                    let mut next = before.clone();
                                    next.push(s);
                                    history.push(before, &next);
                                    drag.call(next);
                                }
                                draft.set(None);
                            }
                            DragPhase::Cancel => draft.set(None),
                        }
                    })
                    .child(picture_height(move || preview.get(), move || read(&caption), height)),
            )
            .child(show(
                move || pending.get(),
                move || {
                    let progress = props.progress.clone();
                    text_bound(move || {
                        read(&progress).map_or_else(
                            || "Removing background…".into(),
                            |p| format!("Removing background · {:.0}%", 100.0 * finite(p, 0.0, 1.0, 0.0)),
                        )
                    })
                    .role(Role::Status)
                },
            ))
            .child(show(
                move || read(&error).is_some(),
                move || {
                    let error = failed.clone();
                    col(4.0)
                        .role(Role::Alert)
                        .child(text_bound(move || read(&error).unwrap_or_default()))
                        .children(props.on_retry.clone().into_iter().map(|f| {
                            action("background-remover-retry", "Retry", move || {
                                f.call(());
                            })
                        }))
                },
            ))
            .children(execute.into_iter().map(|f| {
                let file = file.clone();
                action("background-remover-export", "Export cutout", move || {
                    if let Some(image) = raster.get_untracked() {
                        f.call(CutoutExport {
                            filename: read(&file),
                            image,
                        });
                    }
                })
                .disabled(move || raster.with(Option::is_none))
            }))
            .child(crate::conversation::parts::announcer(
                "background-remover-live",
                move || format!("{} edge corrections", strokes.with(Vec::len)),
            ))
            .children(props.footer)
    })
    .into_element()
}
