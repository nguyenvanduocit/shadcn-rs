//! A depth-ordered collection of screen planes with linked names.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::Interaction;
use gui::component::{once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, Role, div};
/// Logical side of layer labels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExplodedLabels {
    /// Before the plate.
    Start,
    /// After the plate.
    #[default]
    End,
    /// Omit labels.
    None,
}
/// One content plane of an exploded screen.
#[derive(Clone, PartialEq)]
pub struct ExplodedLayer {
    /// Stable plane id.
    pub id: String,
    /// Paint depth.
    pub depth: u16,
    /// Spoken and visible plane name.
    pub label: String,
    /// Optional normalized anchor point for the label.
    pub anchor: Option<(f32, f32)>,
    /// Draw a contact shadow.
    pub shadow: bool,
    /// Draw the plane outline even at nonzero depth.
    pub plane: bool,
    /// Live layer content.
    pub content: FrameSlot,
}
/// Configuration for ExplodedScreen.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ExplodedScreenProps {
    /// The layers.
    pub layers: Vec<ExplodedLayer>,
    /// The progress.
    pub progress: f32,
    /// The hover.
    pub hover: bool,
    /// The gap.
    pub gap: f32,
    /// The aspect.
    pub aspect: f32,
    /// The viewport.
    pub viewport: f32,
    /// The labels.
    pub labels: ExplodedLabels,
    /// The radius.
    pub radius: f32,
    /// The reduced motion.
    pub reduced_motion: Option<bool>,
    /// The rtl.
    pub rtl: bool,
}
impl Default for ExplodedScreenProps {
    fn default() -> Self {
        Self {
            layers: Default::default(),
            progress: Default::default(),
            hover: Default::default(),
            gap: 104.0,
            aspect: 1.6,
            viewport: 720.0,
            labels: Default::default(),
            radius: 16.0,
            reduced_motion: Default::default(),
            rtl: Default::default(),
        }
    }
}
impl ExplodedScreenProps {
    setters!(layers: Vec<ExplodedLayer>, progress: f32, hover: bool, gap: f32, aspect: f32, viewport: f32, labels: ExplodedLabels, radius: f32, reduced_motion: Option<bool>, rtl: bool);
}

/// Explode a stack by progress or while it is hovered or focused.
pub fn exploded_screen<M>(props: impl IntoValue<ExplodedScreenProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let data = Computed::new(move || read(&props));
        let i = Interaction::new();
        let c = use_chatcn();
        let raw = move || {
            data.with(|p| {
                if p.hover {
                    if i.hovered() || i.focus_within() || i.focused() {
                        1.0
                    } else {
                        0.0
                    }
                } else {
                    unit(p.progress)
                }
            })
        };
        let progress = move || {
            if data.with(|p| p.reduced_motion).unwrap_or_else(crate::motion::reduced) {
                if raw() >= 0.5 { 1.0 } else { 0.0 }
            } else {
                raw()
            }
        };
        let viewport = move || data.with(|p| positive(p.viewport).max(1.0));
        let plane_height = move || viewport() / data.with(|p| positive(p.aspect).max(0.2));
        let gap = move || data.with(|p| positive(p.gap));
        let max = move || data.with(|p| p.layers.iter().map(|l| l.depth).max().unwrap_or_default());
        let label = move || data.with(|p| p.labels != ExplodedLabels::None);
        let left = move || data.with(|p| (p.labels == ExplodedLabels::Start) != p.rtl);
        let ids = move || {
            data.with(|p| {
                let mut ids: Vec<_> = p.layers.iter().map(|p| (p.depth, p.id.clone())).collect();
                ids.sort_by(|a, b| b.0.cmp(&a.0));
                ids.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
            })
        };
        frame_viewport(
            move || {
                device_outer_like(
                    viewport() + if label() { 156.0 } else { 0.0 },
                    plane_height() + gap() * f32::from(max()),
                )
            },
            div()
                .named("exploded-screen")
                .position(Position::Relative)
                .size(pct(100.0))
                .interaction(i)
                .focusable()
                .tab_stop(move || data.with(|p| p.hover))
                .aria_label("Screen layers")
                .child(gui::component::each(ids, Clone::clone, move |key| {
                    let id = key.key();
                    let me = Computed::new(move || data.with(|p| p.layers.iter().find(|l| l.id == id).cloned()));
                    let depth = move || me.with(|l| f32::from(l.as_ref().map_or(0, |l| l.depth)));
                    row(0.0)
                        .named("exploded-layer")
                        .position(Position::Absolute)
                        .width(move || viewport())
                        .role(Role::Group)
                        .aria_label(move || me.with(|l| l.as_ref().map(|l| l.label.clone())))
                        .left(move || if label() && left() { 156.0 } else { 0.0 })
                        .top(move || gap() * (f32::from(max()) - depth()) * progress())
                        .child(
                            div()
                                .width(move || viewport())
                                .height(move || plane_height())
                                .position(Position::Relative)
                                .radius(move || data.with(|p| p.radius))
                                .border(move || {
                                    if me.with(|l| l.as_ref().is_some_and(|l| l.plane || l.depth == 0))
                                        || progress() > 0.0
                                    {
                                        1.0
                                    } else {
                                        0.0
                                    }
                                })
                                .border_color(move || c.get().border)
                                .background(move || {
                                    me.with(|l| l.as_ref().filter(|l| l.depth == 0 || l.plane).map(|_| c.get().card))
                                })
                                .child(show(
                                    move || progress() > 0.0 && me.with(|l| l.as_ref().is_some_and(|l| l.shadow)),
                                    move || {
                                        div()
                                            .position(Position::Absolute)
                                            .left(5.0)
                                            .right(-5.0)
                                            .bottom(-5.0)
                                            .height(10.0)
                                            .radius(6.0)
                                            .background(gui::Color::BLACK.opacity(0.22))
                                            .pass_through()
                                            .aria_hidden(true)
                                    },
                                ))
                                .child(slot(move || me.with(|l| l.as_ref().map(|l| l.content.clone())))),
                        )
                        .child(show(
                            move || label() && progress() > 0.0,
                            move || {
                                row(5.0)
                                    .aria_hidden(true)
                                    .pass_through()
                                    .position(Position::Absolute)
                                    .left(move || if left() { Length::Px(-148.0) } else { Length::Auto })
                                    .right(move || if left() { Length::Auto } else { Length::Px(-148.0) })
                                    .top(move || {
                                        Length::Fraction(
                                            me.with(|l| unit(l.as_ref().and_then(|l| l.anchor).map_or(0.5, |a| a.1))),
                                        )
                                    })
                                    .width(140.0)
                                    .child(div().height(1.0).width(17.0).background(move || c.get().fg_muted))
                                    .child(
                                        muted(move || {
                                            me.with(|l| l.as_ref().map_or_else(String::new, |l| l.label.clone()))
                                        })
                                        .truncate(true),
                                    )
                            },
                        ))
                })),
        )
    })
    .into_element()
}
fn device_outer_like(w: f32, h: f32) -> FrameOptions {
    let mut f = FrameOptions::desktop(w, h);
    f.bezel = FrameBezel::None;
    f.radius = 0.0;
    f
}
