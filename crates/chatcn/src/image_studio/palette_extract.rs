//! Extract a palette, lock colors, and request a palette shift.

use super::studio_parts::{StudioRaster, action, button, card, checked, col, heading, picture, row, step_index};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, Role, Signal, text, text_bound};

/// One color and its share in basis points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteSwatch {
    /// Original 8-bit RGB.
    pub rgb: [u8; 3],
    /// Share on a ten thousand point scale.
    pub percent: u16,
}
impl PaletteSwatch {
    /// CSS-compatible hex value for copying.
    pub fn hex(&self) -> String {
        let [r, g, b] = self.rgb;
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

fn rgb([r, g, b]: [u8; 3]) -> gui::Color {
    gui::Color::hex((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
}

/// A palette treatment to request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PaletteShift {
    /// Warmer hue.
    Warmer,
    /// Cooler hue.
    Cooler,
    /// Lower chroma.
    Muted,
    /// Higher chroma.
    Vivid,
    /// Single hue.
    Mono,
}
impl PaletteShift {
    /// Default order.
    pub const ALL: [Self; 5] = [Self::Warmer, Self::Cooler, Self::Muted, Self::Vivid, Self::Mono];
    fn label(self) -> &'static str {
        match self {
            Self::Warmer => "Warmer",
            Self::Cooler => "Cooler",
            Self::Muted => "Muted",
            Self::Vivid => "Vivid",
            Self::Mono => "Mono",
        }
    }
}

/// One shift request, including swatches that should stay exact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteRequest {
    /// Chosen treatment.
    pub shift: PaletteShift,
    /// Extracted swatches.
    pub swatches: Vec<PaletteSwatch>,
    /// Colors that must stay unchanged.
    pub locked: Vec<[u8; 3]>,
}

/// A shift's current state.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum PaletteStatus {
    /// Ready.
    #[default]
    Idle,
    /// Waiting for a shifted result.
    Shifting,
    /// The request failed.
    Error,
}

/// Bucket visible pixels by five-bit channels and average each winning bucket.
pub fn extract_palette(image: &StudioRaster, count: usize) -> Vec<PaletteSwatch> {
    let mut buckets = std::collections::BTreeMap::<[u8; 3], (u64, [u64; 3])>::new();
    let mut total = 0_u64;
    for pixel in image.rgba().chunks_exact(4) {
        let [r, g, b, a] = pixel else {
            continue;
        };
        let weight = u64::from(*a);
        if weight == 0 {
            continue;
        }
        total = total.saturating_add(weight);
        let (size, sums) = buckets.entry([r >> 3, g >> 3, b >> 3]).or_default();
        *size = size.saturating_add(weight);
        for (sum, channel) in sums.iter_mut().zip([*r, *g, *b]) {
            *sum = sum.saturating_add(u64::from(channel).saturating_mul(weight));
        }
    }
    let mut ordered: Vec<_> = buckets.into_values().collect();
    ordered.sort_by_key(|(size, _)| std::cmp::Reverse(*size));
    ordered
        .into_iter()
        .take(count)
        .map(|(size, sum)| PaletteSwatch {
            rgb: sum.map(|sum| u8::try_from(sum.checked_div(size).unwrap_or_default()).unwrap_or(u8::MAX)),
            percent: u16::try_from(size.saturating_mul(10_000).checked_div(total).unwrap_or_default())
                .unwrap_or(10_000),
        })
        .collect()
}
/// Configuration for palette extract.
#[non_exhaustive]
#[derive(Clone)]
pub struct PaletteExtractProps {
    /// Original image pixels.
    pub src: Value<Option<StudioRaster>>,
    /// Image description.
    pub alt: Value<String>,
    /// Maximum swatches.
    pub count: Value<usize>,
    /// Use caller-provided swatches instead.
    pub swatches: Value<Option<Vec<PaletteSwatch>>>,
    /// Report an extracted palette.
    pub on_extract: Option<Callback<Vec<PaletteSwatch>>>,
    /// Selected shift.
    pub shift: Bind<Option<PaletteShift>>,
    /// Available shifts.
    pub shifts: Value<Vec<PaletteShift>>,
    /// Request a shift of unlocked colors.
    pub on_apply_shift: Option<Callback<PaletteRequest>>,
    /// Progress state.
    pub status: Value<PaletteStatus>,
    /// Failure explanation.
    pub error: Value<String>,
    /// Retry failed shift.
    pub on_retry: Option<Callback<()>>,
    /// Lock editing.
    pub disabled: Value<bool>,
}

impl Default for PaletteExtractProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed(None),
            alt: Value::Fixed(String::new()),
            count: Value::Fixed(6),
            swatches: Value::Fixed(None),
            on_extract: None,
            shift: Bind::default_value(None),
            shifts: Value::Fixed(PaletteShift::ALL.to_vec()),
            on_apply_shift: None,
            status: Value::Fixed(PaletteStatus::Idle),
            error: Value::Fixed(String::new()),
            on_retry: None,
            disabled: Value::Fixed(false),
        }
    }
}

impl PaletteExtractProps {
    reactive!(src: Option<StudioRaster>, alt: String, count: usize, swatches: Option<Vec<PaletteSwatch>>, shifts: Vec<PaletteShift>, status: PaletteStatus, error: String, disabled: bool);
    handler!(on_extract: Vec<PaletteSwatch>, on_apply_shift: PaletteRequest, on_retry: ());
    binding!(shift, Option<PaletteShift>, shift_model, default_shift, on_shift_change);
}

/// Extract a palette, lock colors, and request a palette shift.
pub fn palette_extract(props: PaletteExtractProps) -> Element {
    component(move || {
        let shift = use_model(props.shift);
        let image = props.src;
        let preview = Computed::new({
            let image = image.clone();
            move || read(&image).and_then(|image| image.image())
        });
        let provided = props.swatches;
        let extracted = Computed::new(move || {
            read(&provided).unwrap_or_else(|| {
                read(&image).map_or_else(Vec::new, |image| extract_palette(&image, read(&props.count)))
            })
        });
        let locked = Signal::new(Vec::<[u8; 3]>::new());
        let notify = props.on_extract;
        let initial = notify.clone();
        let _changed = gui::watch(
            move || extracted.get(),
            move |palette, _| {
                locked.update(|locks| locks.retain(|key| palette.iter().any(|swatch| &swatch.rgb == key)));
                if let Some(f) = &notify {
                    f.call(palette.clone());
                }
            },
        );
        gui::on_mounted(move || {
            if let Some(f) = &initial {
                f.call(extracted.get_untracked());
            }
        });
        let status = Computed::new(move || read(&props.status));
        let busy = move || status.get() == PaletteStatus::Shifting;
        let errored = move || status.get() == PaletteStatus::Error;
        let disabled = Computed::new(move || read(&props.disabled));
        let enabled = move || !disabled.get() && !busy();
        let shifts = props.shifts;
        let key_shifts = shifts.clone();
        let c = crate::use_chatcn();
        let apply = props.on_apply_shift;
        let can_apply = apply.is_some();
        let sent = Signal::new(false);
        let _guard = gui::watch(
            move || (status.get(), shift.get(), extracted.get(), locked.get()),
            move |_, _| sent.set(false),
        );
        card()
            .named("palette-extract")
            .child(heading("Extracted palette"))
            .child(picture(move || preview.get(), move || read(&props.alt), 160.0))
            .child(show(
                move || extracted.with(Vec::is_empty),
                || text("No colors to extract"),
            ))
            .child(row(6.0).child(each(
                move || extracted.get(),
                |swatch| swatch.rgb,
                move |swatch| {
                    let copy = crate::hooks::use_copy();
                    let key = swatch.key();
                    col(4.0)
                        .child(
                            button("palette-extract-swatch", move || {
                                if copy.copied() {
                                    "Copied".into()
                                } else {
                                    swatch.with_item(PaletteSwatch::hex)
                                }
                            })
                            .aria_label(move || {
                                Some(swatch.with_item(|s| {
                                    format!("{}, {:.0} percent", s.hex(), 100.0 * f32::from(s.percent) / 100.0)
                                }))
                            })
                            .child(
                                gui::div()
                                    .size(26.0)
                                    .radius(move || c.get().radius.sm)
                                    .background(move || swatch.with_item(|s| rgb(s.rgb))),
                            )
                            .on_click(move |_| copy.copy(swatch.with_item(PaletteSwatch::hex))),
                        )
                        .child(show(
                            move || can_apply,
                            move || {
                                button("palette-extract-lock", move || {
                                    if locked.with(|ids| ids.contains(&key)) {
                                        "Unlock".into()
                                    } else {
                                        "Lock".into()
                                    }
                                })
                                .aria_pressed(move || checked(locked.with(|ids| ids.contains(&key))))
                                .disabled(move || !enabled())
                                .on_click(move |_| {
                                    locked.update(|ids| {
                                        if ids.contains(&key) {
                                            ids.retain(|id| id != &key);
                                        } else {
                                            ids.push(key);
                                        }
                                    })
                                })
                            },
                        ))
                },
            )))
            .child(
                row(4.0)
                    .role(Role::Group)
                    .aria_label("Palette shifts")
                    .on_key_down(move |e| {
                        if !enabled() {
                            return false;
                        }
                        let all = read(&key_shifts);
                        let selected = shift.get_untracked().flatten();
                        let index = all.iter().position(|s| Some(*s) == selected).unwrap_or(0);
                        if let Some(value) = step_index(index, all.len(), e).and_then(|i| all.get(i)) {
                            shift.set(Some(*value));
                            true
                        } else {
                            false
                        }
                    })
                    .child(each(
                        move || read(&shifts),
                        |s| *s,
                        move |item| {
                            let kind = item.key();
                            action("palette-extract-shift", kind.label(), move || {
                                shift.set((shift.get_untracked().flatten() != Some(kind)).then_some(kind));
                            })
                            .aria_pressed(move || checked(shift.get().flatten() == Some(kind)))
                            .disabled(move || !enabled())
                        },
                    )),
            )
            .child(show(
                move || can_apply,
                move || {
                    let apply = apply.clone();
                    button("palette-extract-apply", move || {
                        if busy() {
                            "Shifting…".into()
                        } else {
                            "Apply shift".into()
                        }
                    })
                    .disabled(move || {
                        !enabled() || sent.get() || shift.get().flatten().is_none() || extracted.with(Vec::is_empty)
                    })
                    .on_click(move |_| {
                        if !gui::untrack(enabled) || sent.get_untracked() {
                            return;
                        }
                        if let (Some(f), Some(kind)) = (&apply, shift.get_untracked().flatten()) {
                            sent.set(true);
                            f.call(PaletteRequest {
                                shift: kind,
                                swatches: extracted.get_untracked(),
                                locked: locked.get_untracked(),
                            });
                        }
                    })
                },
            ))
            .child(show(errored, move || {
                col(4.0)
                    .role(Role::Alert)
                    .child(text_bound({
                        let error = props.error.clone();
                        move || read(&error)
                    }))
                    .children(props.on_retry.clone().into_iter().map(|f| {
                        action("palette-extract-retry", "Retry", move || {
                            f.call(());
                        })
                    }))
            }))
    })
    .into_element()
}
