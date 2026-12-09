//! A movable normalized region and a sharp, clipped reproduction.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, NamedKey, Signal};
use gui::{Computed, Element, Role, div};
/// Region in fractions of the source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomRegion {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}
impl Default for ZoomRegion {
    fn default() -> Self {
        Self {
            x: 0.27,
            y: 0.35,
            width: 0.22,
            height: 0.28,
        }
    }
}
impl ZoomRegion {
    /// Return a finite rectangle inside the image.
    pub fn bounded(self) -> Self {
        let w = unit(self.width).max(0.015);
        let h = unit(self.height).max(0.015);
        Self {
            x: unit(self.x).min(1.0 - w),
            y: unit(self.y).min(1.0 - h),
            width: w,
            height: h,
        }
    }
}
/// Position of the inset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ZoomInsetPlacement {
    /// Opposite the selected area.
    #[default]
    Auto,
    /// Top logical start.
    TopStart,
    /// Top logical end.
    TopEnd,
    /// Bottom logical start.
    BottomStart,
    /// Bottom logical end.
    BottomEnd,
    /// Beside the source at the logical end.
    End,
}
/// Configuration for ZoomInset.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ZoomInsetProps {
    /// The source.
    pub source: Option<gui::ImageSource>,
    /// The alt.
    pub alt: String,
    /// The children.
    pub children: Option<FrameSlot>,
    /// The viewport.
    pub viewport: FrameSize,
    /// The aspect ratio.
    pub aspect_ratio: Option<f32>,
    /// The region.
    pub region: Bind<ZoomRegion>,
    /// The placement.
    pub placement: ZoomInsetPlacement,
    /// The inset size.
    pub inset_size: f32,
    /// The movable.
    pub movable: bool,
    /// The show zoom.
    pub show_zoom: bool,
    /// The label.
    pub label: String,
    /// The rtl.
    pub rtl: bool,
}
impl Default for ZoomInsetProps {
    fn default() -> Self {
        Self {
            source: Default::default(),
            alt: Default::default(),
            children: Default::default(),
            viewport: FrameSize::new(1280.0, 800.0),
            aspect_ratio: Default::default(),
            region: Default::default(),
            placement: Default::default(),
            inset_size: 0.4,
            movable: true,
            show_zoom: true,
            label: "image".into(),
            rtl: Default::default(),
        }
    }
}
impl ZoomInsetProps {
    setters!(source: Option<gui::ImageSource>, alt: String, children: Option<FrameSlot>, viewport: FrameSize, aspect_ratio: Option<f32>, region: Bind<ZoomRegion>, placement: ZoomInsetPlacement, inset_size: f32, movable: bool, show_zoom: bool, label: String, rtl: bool);
}

#[derive(Clone, Debug, PartialEq)]
struct ImageKey(gui::ImageSource);
impl Eq for ImageKey {}
/// Display a live or raster source with a synchronized magnified inset.
pub fn zoom_inset<M>(props: impl IntoValue<ZoomInsetProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let data = Computed::new(move || read(&props));
        let region = gui::once::use_model(initial.region);
        let current = move || region.get().unwrap_or_default().bounded();
        let stage = Signal::new((0.0_f32, 0.0_f32));
        let drag = Signal::new(None::<(f32, f32, ZoomRegion)>);
        let c = use_chatcn();
        let set = move |next: ZoomRegion| {
            if data.with_untracked(|p| p.movable) {
                region.set(next.bounded());
            }
        };
        let base = move || {
            data.with(|p| {
                FrameSize::new(
                    positive(p.viewport.width).max(1.0),
                    positive(p.viewport.height).max(1.0),
                )
            })
        };
        let native = move || {
            let s = base();
            let ratio = data
                .with(|p| p.aspect_ratio.filter(|v| v.is_finite() && *v > 0.0))
                .unwrap_or(s.width / s.height);
            FrameSize::new(s.width, s.width / ratio)
        };
        let width = move || {
            data.with(|p| unit(p.inset_size).max(0.12))
                .min(current().width / current().height * 0.86)
        };
        let scale = move || width() / current().width;
        let height = move || (current().height * scale()).min(1.0);
        let placement = move || {
            data.with(|p| match p.placement {
                ZoomInsetPlacement::Auto => {
                    let r = current();
                    match (r.y + r.height * 0.5 <= 0.5, (r.x + r.width * 0.5 <= 0.5) != p.rtl) {
                        (true, true) => ZoomInsetPlacement::BottomEnd,
                        (true, false) => ZoomInsetPlacement::BottomStart,
                        (false, true) => ZoomInsetPlacement::TopEnd,
                        _ => ZoomInsetPlacement::TopStart,
                    }
                }
                other => other,
            })
        };
        let left = move || {
            let rtl = data.with(|p| p.rtl);
            match placement() {
                ZoomInsetPlacement::End => {
                    if rtl {
                        -width() - 0.02
                    } else {
                        1.02
                    }
                }
                ZoomInsetPlacement::TopEnd | ZoomInsetPlacement::BottomEnd if !rtl => 1.0 - width(),
                ZoomInsetPlacement::TopStart | ZoomInsetPlacement::BottomStart if rtl => 1.0 - width(),
                _ => 0.0,
            }
        };
        let top = move || {
            if matches!(
                placement(),
                ZoomInsetPlacement::BottomEnd | ZoomInsetPlacement::BottomStart
            ) {
                1.0 - height()
            } else {
                0.0
            }
        };
        let content = move |copy| {
            div()
                .size(pct(100.0))
                .inert(copy)
                .aria_hidden(copy)
                .child(slot(move || data.with(|p| p.children.clone())))
                .child(dynamic_view(
                    move || data.with(|p| p.source.clone().map(ImageKey)),
                    move |part| {
                        part.as_ref().map(|image| {
                            gui::image(image.0.clone())
                                .size(pct(100.0))
                                .aria_label(move || Some(data.with(|p| p.alt.clone())))
                        })
                    },
                ))
        };
        let beside = move || placement() == ZoomInsetPlacement::End;
        row(0.0)
            .named("zoom-inset")
            .min_width(0.0)
            .margin_left(move || {
                if beside() && data.with(|p| p.rtl) {
                    Length::Fraction(width() / (1.0 + width()) + 0.02)
                } else {
                    Length::Px(0.0)
                }
            })
            .margin_right(move || {
                if beside() && !data.with(|p| p.rtl) {
                    Length::Fraction(width() / (1.0 + width()) + 0.02)
                } else {
                    Length::Px(0.0)
                }
            })
            .child(
                div()
                    .named("zoom-inset-source")
                    .max_width(move || native().width)
                    .position(Position::Relative)
                    .width(pct(100.0))
                    .aspect_ratio(move || native().width / native().height)
                    .on_measured(move |gui::Placed { bounds: b, .. }| stage.set((b.width, b.height)))
                    .child(frame_viewport(
                        move || FrameOptions::desktop(native().width, native().height),
                        content(false),
                    ))
                    .on_click(move |ev| {
                        if ev.bounds.width <= 0.0 || ev.bounds.height <= 0.0 {
                            return;
                        }
                        let mut r = current();
                        r.x = (ev.x - ev.bounds.x) / ev.bounds.width - r.width * 0.5;
                        r.y = (ev.y - ev.bounds.y) / ev.bounds.height - r.height * 0.5;
                        set(r);
                    })
                    .child(
                        div()
                            .named("zoom-inset-region")
                            .position(Position::Absolute)
                            .role(Role::Button)
                            .focusable()
                            .tab_stop(move || data.with(|p| p.movable))
                            .aria_hidden(move || !data.with(|p| p.movable))
                            .aria_label(move || Some(format!("Move region in {}", data.with(|p| p.label.clone()))))
                            .aria_description(move || {
                                format!("{:.1}×. Move with arrows, hold Shift for larger steps.", scale())
                            })
                            .left(move || Length::Fraction(current().x))
                            .top(move || Length::Fraction(current().y))
                            .width(move || Length::Fraction(current().width))
                            .height(move || Length::Fraction(current().height))
                            .border(2.0)
                            .border_color(move || c.get().accent)
                            .on_click(move |_| {})
                            .on_drag(move |e| match e.phase {
                                gui::DragPhase::Start => drag.set(Some((e.x, e.y, current()))),
                                gui::DragPhase::Move => {
                                    if let Some((x, y, r)) = drag.get_untracked() {
                                        let (w, h) = stage.get_untracked();
                                        if w > 0.0
                                            && h > 0.0
                                            && (e.x - x).hypot(e.y - y) > primitives::carousel::CLICK_SLOP
                                        {
                                            gui::interact::claim_press();
                                            set(ZoomRegion {
                                                x: r.x + (e.x - x) / w,
                                                y: r.y + (e.y - y) / h,
                                                ..r
                                            });
                                        }
                                    }
                                }
                                _ => drag.set(None),
                            })
                            .on_key_down(move |e| {
                                let mut r = current();
                                let step = if e.modifiers.shift { 0.1 } else { 0.01 };
                                if e.is(NamedKey::ArrowLeft) {
                                    r.x -= step;
                                } else if e.is(NamedKey::ArrowRight) {
                                    r.x += step;
                                } else if e.is(NamedKey::ArrowUp) {
                                    r.y -= step;
                                } else if e.is(NamedKey::ArrowDown) {
                                    r.y += step;
                                } else {
                                    return false;
                                }
                                set(r);
                                true
                            }),
                    )
                    .child(dynamic_view(
                        move || {
                            let (w, h) = stage.get();
                            let r = current();
                            [w, h, r.x, r.y, r.width, r.height, left(), top(), width(), height()].map(f32::to_bits)
                        },
                        move |values| {
                            let [w, h, x, y, rw, rh, left, top, iw, ih] = values.map(f32::from_bits);
                            let ink = gui::untrack(|| c.get());
                            let lines = connectors([x * w, y * h, rw * w, rh * h], [left * w, top * h, iw * w, ih * h]);
                            let figures: Vec<_> = lines
                                .into_iter()
                                .flat_map(|((x, y), (u, v))| {
                                    [
                                        gui::Path::builder().move_to(x, y).line_to(u, v).stroke(ink.bg, 3.0),
                                        gui::Path::builder()
                                            .move_to(x, y)
                                            .line_to(u, v)
                                            .stroke(ink.fg_muted, 1.0),
                                    ]
                                })
                                .collect();
                            gui::figures(figures)
                                .position(Position::Absolute)
                                .inset(0.0)
                                .width(w)
                                .height(h)
                                .pass_through()
                                .aria_hidden(true)
                        },
                    ))
                    .child(
                        div()
                            .named("zoom-inset-copy")
                            .position(Position::Absolute)
                            .overflow(Overflow::Hidden)
                            .left(move || Length::Fraction(left()))
                            .top(move || Length::Fraction(top()))
                            .width(move || Length::Fraction(width()))
                            .height(move || Length::Fraction(height()))
                            .border(2.0)
                            .border_color(move || c.get().accent)
                            .radius(8.0)
                            .inert(true)
                            .aria_hidden(true)
                            .child(
                                div()
                                    .position(Position::Absolute)
                                    .left(move || -current().x * stage.get().0 * scale())
                                    .top(move || -current().y * stage.get().1 * scale())
                                    .width(move || stage.get().0 * scale())
                                    .child(frame_viewport(
                                        move || {
                                            let mut f = FrameOptions::desktop(native().width, native().height);
                                            f.width = FrameWidth::Pixels(stage.get().0 * scale());
                                            f.bezel = FrameBezel::None;
                                            f.radius = 0.0;
                                            f
                                        },
                                        content(true),
                                    )),
                            )
                            .child(show(
                                move || data.with(|p| p.show_zoom),
                                move || {
                                    row(0.0)
                                        .position(Position::Absolute)
                                        .right(6.0)
                                        .bottom(6.0)
                                        .padding(4.0)
                                        .radius(6.0)
                                        .direction(Direction::Ltr)
                                        .background(move || c.get().surface)
                                        .child(muted(move || format!("{:.1}×", scale())))
                                },
                            )),
                    ),
            )
    })
    .into_element()
}
type Point = (f32, f32);
fn connectors(first: [f32; 4], second: [f32; 4]) -> Vec<(Point, Point)> {
    let corners = |[x, y, w, h]: [f32; 4], id: bool| [(x, y, id), (x + w, y, id), (x + w, y + h, id), (x, y + h, id)];
    let mut points = Vec::from(corners(first, false));
    points.extend(corners(second, true));
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let chain = |points: Vec<(f32, f32, bool)>| {
        let mut chain: Vec<(f32, f32, bool)> = Vec::with_capacity(8);
        for p in points {
            while let (Some(&b), Some(&a)) = (chain.last(), chain.len().checked_sub(2).and_then(|i| chain.get(i))) {
                let cross = (b.0 - a.0) * (p.1 - b.1) - (b.1 - a.1) * (p.0 - b.0);
                if cross > 0.0 {
                    break;
                }
                chain.pop();
            }
            chain.push(p);
        }
        chain.pop();
        chain
    };
    let mut hull = chain(points.clone());
    hull.extend(chain(points.into_iter().rev().collect()));
    if let Some(first) = hull.first().copied() {
        hull.push(first);
    }
    hull.windows(2)
        .filter_map(|edge| match edge {
            [(x, y, a), (u, v, b)] if a != b => Some(((*x, *y), (*u, *v))),
            _ => None,
        })
        .collect()
}
