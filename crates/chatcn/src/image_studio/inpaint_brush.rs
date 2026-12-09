//! Paint an undoable selection and export its alpha plane.

use super::background_remover::{CutoutTool, MaskStroke, cutout};
use super::click_segment::normal;
use super::mask_overlay::{MaskMode, MaskOverlayProps, MaskSource, mask_overlay};
use super::relight_sphere::range;
use super::studio_parts::{History, StudioRaster, action, card, character, checked, col, finite, row, undo_key};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, DragPhase, Key, NamedKey, Role, Signal, text_bound};

/// Painting polarity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InpaintTool {
    /// Add coverage.
    #[default]
    Brush,
    /// Subtract coverage.
    Erase,
}
/// Exportable normalized selection.
#[derive(Clone, Debug, PartialEq)]
pub struct InpaintMask {
    /// Output width.
    pub width: u32,
    /// Output height.
    pub height: u32,
    /// Strokes in edit order.
    pub strokes: Vec<MaskStroke>,
    /// Invert after applying strokes.
    pub inverted: bool,
}
impl InpaintMask {
    /// Rasterize this coverage plane. Reject dimensions outside the editor's export budget.
    pub fn raster(&self) -> Option<MaskSource> {
        let w = u16::try_from(self.width).ok()?;
        let h = u16::try_from(self.height).ok()?;
        let len = usize::from(w).checked_mul(usize::from(h))?;
        if len == 0 || len > 16_777_216 {
            return None;
        }
        let mut rgba = vec![255; len.checked_mul(4)?];
        if self.strokes.is_empty() {
            return MaskSource::new(self.width, self.height, vec![if self.inverted { 255 } else { 0 }; len]);
        }
        let source = StudioRaster::new(self.width, self.height, std::mem::take(&mut rgba))?;
        let base = MaskSource::new(self.width, self.height, vec![0; len])?;
        let cutout = cutout(&source, Some(&base), &self.strokes)?;
        let alpha = cutout
            .rgba()
            .chunks_exact(4)
            .filter_map(|p| match p {
                [_, _, _, a] => Some(if self.inverted { 255_u8.saturating_sub(*a) } else { *a }),
                _ => None,
            })
            .collect::<Vec<_>>();
        MaskSource::new(self.width, self.height, alpha)
    }
    /// Encode an opaque grayscale PNG containing the mask.
    pub fn png(&self) -> Option<Vec<u8>> {
        let mask = self.raster()?;
        let pixels = mask.alpha().iter().flat_map(|&a| [a, a, a, 255]).collect::<Vec<_>>();
        StudioRaster::new(self.width, self.height, pixels)?.png()
    }
}
/// Configuration for inpaint brush.
#[non_exhaustive]
#[derive(Clone)]
pub struct InpaintBrushProps {
    /// Original pixels.
    pub src: Value<Option<StudioRaster>>,
    /// Image description.
    pub alt: Value<String>,
    /// Placeholder width.
    pub width: Value<u32>,
    /// Placeholder height.
    pub height: Value<u32>,
    /// Surface aspect.
    pub aspect_ratio: Value<f32>,
    /// Brush or eraser.
    pub tool: Bind<InpaintTool>,
    /// Brush diameter in logical pixels.
    pub size: Bind<f32>,
    /// Feather width.
    pub feather: Bind<f32>,
    /// Invert the result.
    pub invert: Bind<bool>,
    /// Initial strokes.
    pub default_strokes: Vec<MaskStroke>,
    /// Report the mask and its strokes.
    pub on_mask_change: Option<Callback<InpaintMask>>,
    /// Tint override.
    pub overlay_color: Value<Option<gui::Color>>,
    /// Tint intensity.
    pub overlay_opacity: Value<f32>,
    /// Lock during processing.
    pub submitting: Value<bool>,
    /// Submission label.
    pub submitting_label: Value<String>,
    /// Lock shell controls.
    pub disabled: Value<bool>,
    /// Show the toolbar.
    pub toolbar: Value<bool>,
    /// Blank hint.
    pub hint: Value<String>,
    /// Brush diameter bounds.
    pub size_range: Value<(f32, f32)>,
    /// Extra content.
    pub footer: Option<Element>,
}

impl Default for InpaintBrushProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed(None),
            alt: Value::Fixed(String::new()),
            width: Value::Fixed(512),
            height: Value::Fixed(512),
            aspect_ratio: Value::Fixed(1.0),
            tool: Bind::default_value(InpaintTool::Brush),
            size: Bind::default_value(40.0),
            feather: Bind::default_value(8.0),
            invert: Bind::default_value(false),
            default_strokes: Vec::new(),
            on_mask_change: None,
            overlay_color: Value::Fixed(None),
            overlay_opacity: Value::Fixed(0.45),
            submitting: Value::Fixed(false),
            submitting_label: Value::Fixed("Applying edit".into()),
            disabled: Value::Fixed(false),
            toolbar: Value::Fixed(true),
            hint: Value::Fixed("Paint the area to edit".into()),
            size_range: Value::Fixed((4.0, 160.0)),
            footer: None,
        }
    }
}

impl InpaintBrushProps {
    setters!(default_strokes: Vec<MaskStroke>, footer: Option<Element>);
    reactive!(src: Option<StudioRaster>, alt: String, width: u32, height: u32, aspect_ratio: f32, overlay_color: Option<gui::Color>, overlay_opacity: f32, submitting: bool, submitting_label: String, disabled: bool, toolbar: bool, hint: String, size_range: (f32,f32));
    handler!(on_mask_change: InpaintMask);
    binding!(tool, InpaintTool, tool_model, default_tool, on_tool_change);
    binding!(size, f32, size_model, default_size, on_size_change);
    binding!(feather, f32, feather_model, default_feather, on_feather_change);
    binding!(invert, bool, invert_model, default_invert, on_invert_change);
}

/// Paint an undoable selection and export its alpha plane.
pub fn inpaint_brush(props: InpaintBrushProps) -> Element {
    component(move || {
        let strokes = Signal::new(props.default_strokes);
        let tool = use_model(props.tool);
        let size = use_model(props.size);
        let feather = use_model(props.feather);
        let invert = use_model(props.invert);
        let draft = Signal::new(None::<MaskStroke>);
        let history = History::new();
        let submitting = Computed::new(move || read(&props.submitting));
        let disabled = Computed::new(move || read(&props.disabled) || submitting.get());
        let source = Computed::new(move || read(&props.src));
        let dims = Computed::new(move || {
            source
                .with(|s| s.as_ref().map(StudioRaster::size))
                .unwrap_or_else(|| (read(&props.width), read(&props.height)))
        });
        let output = Computed::new(move || {
            let (width, height) = dims.get();
            InpaintMask {
                width,
                height,
                strokes: strokes.get(),
                inverted: invert.get().unwrap_or_default(),
            }
        });
        let preview = Computed::new(move || {
            let mut current = output.get();
            current.strokes.extend(draft.get());
            if let Some(src) = source.get() {
                (current.width, current.height) = src.size();
            }
            current.raster()
        });
        let report = props.on_mask_change;
        let _report = gui::watch(
            move || output.get(),
            move |value, _| {
                if let Some(f) = &report {
                    f.call(value.clone());
                }
            },
        );
        let clear = move || {
            history.push(strokes.get_untracked(), &Vec::new());
            strokes.set(Vec::new());
        };
        let restore = move |redo| {
            if let Some(value) = history.travel(strokes.get_untracked(), redo) {
                strokes.set(value);
            }
        };
        let bounds = Computed::new(move || read(&props.size_range));
        let diameter = move || {
            let (min, max) = bounds.get();
            let min = finite(min, 1.0, 200.0, 4.0);
            finite(size.get().unwrap_or(40.0), min, finite(max, min, 256.0, 160.0), min)
        };
        let alt = Computed::new(move || read(&props.alt));
        card()
            .named("inpaint-brush")
            .child(show(
                move || read(&props.toolbar),
                move || {
                    col(5.0)
                        .disabled(move || disabled.get())
                        .child(
                            row(4.0)
                                .role(Role::Group)
                                .aria_label("Brush tools")
                                .child(
                                    action("inpaint-brush-paint", "Brush", move || tool.set(InpaintTool::Brush))
                                        .aria_pressed(move || checked(tool.get() == Some(InpaintTool::Brush))),
                                )
                                .child(
                                    action("inpaint-brush-erase", "Erase", move || tool.set(InpaintTool::Erase))
                                        .aria_pressed(move || checked(tool.get() == Some(InpaintTool::Erase))),
                                )
                                .child(
                                    action("inpaint-brush-invert", "Invert mask", move || {
                                        invert.set(!invert.get_untracked().unwrap_or_default())
                                    })
                                    .aria_pressed(move || checked(invert.get().unwrap_or_default())),
                                )
                                .child(
                                    action("inpaint-brush-undo", "Undo", move || restore(false))
                                        .disabled(move || !history.can(false)),
                                )
                                .child(
                                    action("inpaint-brush-redo", "Redo", move || restore(true))
                                        .disabled(move || !history.can(true)),
                                )
                                .child(action("inpaint-brush-clear", "Clear", clear)),
                        )
                        .child(range(
                            "inpaint-brush-size",
                            "Brush diameter",
                            4.0,
                            160.0,
                            4.0,
                            diameter,
                            move |value| size.set(value),
                        ))
                        .child(range(
                            "inpaint-brush-feather",
                            "Feather",
                            0.0,
                            48.0,
                            1.0,
                            move || feather.get().unwrap_or(8.0),
                            move |v| feather.set(v),
                        ))
                },
            ))
            .child(
                col(0.0)
                    .named("inpaint-brush-surface")
                    .focusable()
                    .role(Role::Group)
                    .aria_label(move || Some(format!("Mask over {}", alt.get())))
                    .disabled(move || disabled.get())
                    .position(Position::Relative)
                    .on_key_down(move |e| {
                        if let Some(redo) = undo_key(e) {
                            restore(redo);
                            return true;
                        }
                        if character(e, "b") {
                            tool.set(InpaintTool::Brush);
                            return true;
                        }
                        if character(e, "e") {
                            tool.set(InpaintTool::Erase);
                            return true;
                        }
                        if character(e, "i") {
                            invert.set(!invert.get_untracked().unwrap_or_default());
                            return true;
                        }
                        if character(e, "[") || character(e, "]") {
                            let step = if e.modifiers.shift { 16.0 } else { 4.0 };
                            let (min, max) = bounds.get();
                            let min = finite(min, 1.0, 200.0, 4.0);
                            size.set(finite(
                                diameter() + if character(e, "]") { step } else { -step },
                                min,
                                finite(max, min, 256.0, 160.0),
                                40.0,
                            ));
                            return true;
                        }
                        if e.key == Key::Named(NamedKey::Delete) {
                            clear();
                            return true;
                        }
                        false
                    })
                    .on_drag(move |e| {
                        let point = normal(e.x, e.y, e.bounds);
                        match e.phase {
                            DragPhase::Start => draft.set(Some(MaskStroke {
                                points: vec![point],
                                tool: if tool.get_untracked() == Some(InpaintTool::Erase) {
                                    CutoutTool::Remove
                                } else {
                                    CutoutTool::Keep
                                },
                                diameter: diameter() / e.bounds.width.max(1.0),
                                softness: finite(feather.get_untracked().unwrap_or(8.0), 0.0, 48.0, 8.0)
                                    / e.bounds.width.max(1.0),
                            })),
                            DragPhase::Move => draft.update(|d| {
                                if let Some(d) = d {
                                    d.points.push(point);
                                }
                            }),
                            DragPhase::End => {
                                if let Some(mut d) = draft.get_untracked() {
                                    d.points.push(point);
                                    let before = strokes.get_untracked();
                                    let mut next = before.clone();
                                    next.push(d);
                                    history.push(before, &next);
                                    strokes.set(next);
                                }
                                draft.set(None);
                            }
                            DragPhase::Cancel => draft.set(None),
                        }
                    })
                    .child(mask_overlay(
                        MaskOverlayProps {
                            aspect_ratio: props.aspect_ratio,
                            color: props.overlay_color,
                            opacity: props.overlay_opacity,
                            ..MaskOverlayProps::default()
                        }
                        .src(move || source.get())
                        .alt(move || alt.get())
                        .width(move || dims.get().0)
                        .height(move || dims.get().1)
                        .mask(move || preview.get())
                        .mode(MaskMode::Tint)
                        .controls(false),
                    )),
            )
            .child(
                text_bound(move || {
                    if submitting.get() {
                        read(&props.submitting_label)
                    } else if strokes.with(Vec::is_empty) && !invert.get().unwrap_or_default() {
                        read(&props.hint)
                    } else {
                        format!(
                            "{:.0}% selected",
                            preview.with(|m| m.as_ref().map_or(0.0, MaskSource::coverage)) * 100.0
                        )
                    }
                })
                .role(Role::Status),
            )
            .children(props.footer)
    })
    .into_element()
}
