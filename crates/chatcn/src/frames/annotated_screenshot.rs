//! Normalized screenshot callouts with retained selection and spotlight.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{
    dynamic_view, each,
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Computed, Element, Interaction, NamedKey, Role, Signal, Toggled, div, text_bound};
/// Bounds as normalized x, y, width and height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenshotRegion {
    /// Start x.
    pub x: f32,
    /// Start y.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}
/// One visible marker and its associated annotation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScreenshotCallout {
    /// Stable id.
    pub id: String,
    /// Marker x fraction.
    pub x: f32,
    /// Marker y fraction.
    pub y: f32,
    /// Note title.
    pub title: String,
    /// Note explanation.
    pub description: String,
    /// Region kept undimmed when selected.
    pub region: Option<ScreenshotRegion>,
}
/// Arrangement of written notes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScreenshotNotes {
    /// To the side, or below in narrow view.
    #[default]
    Side,
    /// Beneath the screenshot.
    Below,
    /// At the selected marker only.
    None,
}
/// Configuration for AnnotatedScreenshot.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct AnnotatedScreenshotProps {
    /// The callouts.
    pub callouts: Vec<ScreenshotCallout>,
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
    /// The notes.
    pub notes: ScreenshotNotes,
    /// The active.
    pub active: Bind<Option<String>>,
    /// The caption.
    pub caption: Option<FrameSlot>,
    /// The image name.
    pub image_name: Option<&'static str>,
    /// The rtl.
    pub rtl: bool,
}
impl Default for AnnotatedScreenshotProps {
    fn default() -> Self {
        Self {
            callouts: Default::default(),
            source: Default::default(),
            alt: Default::default(),
            children: Default::default(),
            viewport: FrameSize::new(1280.0, 800.0),
            aspect_ratio: Default::default(),
            notes: Default::default(),
            active: Default::default(),
            caption: Default::default(),
            image_name: Default::default(),
            rtl: Default::default(),
        }
    }
}
impl AnnotatedScreenshotProps {
    setters!(callouts: Vec<ScreenshotCallout>, source: Option<gui::ImageSource>, alt: String, children: Option<FrameSlot>, viewport: FrameSize, aspect_ratio: Option<f32>, notes: ScreenshotNotes, active: Bind<Option<String>>, caption: Option<FrameSlot>, image_name: Option<&'static str>, rtl: bool);
}

fn region(raw: ScreenshotRegion) -> ScreenshotRegion {
    let x = unit(raw.x);
    let y = unit(raw.y);
    ScreenshotRegion {
        x,
        y,
        width: (unit(raw.x + positive(raw.width)) - x).max(0.0),
        height: (unit(raw.y + positive(raw.height)) - y).max(0.0),
    }
}
/// A live or raster screenshot whose notes and pointer targets share stable ids.
pub fn annotated_screenshot<M>(props: impl IntoValue<AnnotatedScreenshotProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let init = gui::untrack(|| read(&props));
        let data = Computed::new(move || read(&props));
        let active = use_model(init.active);
        let hover = Signal::new(None::<String>);
        let width = Signal::new(0.0_f32);
        let c = use_chatcn();
        let notes = move || data.with(|p| p.notes != ScreenshotNotes::None);
        let side = move || data.with(|p| p.notes == ScreenshotNotes::Side) && width.get() >= 720.0;
        let items = Computed::new(move || data.with(|p| p.callouts.clone()));
        let ids = move || items.with(|v| v.iter().map(|c| c.id.clone()).collect::<Vec<_>>());
        let chosen = move || {
            active
                .get()
                .flatten()
                .and_then(|id| items.with(|v| v.iter().find(|c| c.id == id).cloned()))
        };
        let select = move |id: String| {
            active.set(if active.get_untracked().flatten().as_ref() == Some(&id) {
                None
            } else {
                Some(id)
            })
        };
        let lit = move |id: &str| {
            hover.with(|v| v.as_deref() == Some(id)) || active.with(|v| v.as_deref() == Some(id)).unwrap_or(false)
        };
        let note_list = move || {
            col(5.0)
                .named("annotated-screenshot-notes")
                .role(Role::List)
                .aria_label("Screenshot notes")
                .width(move || {
                    if side() {
                        Length::Px(252.0)
                    } else {
                        Length::Fraction(1.0)
                    }
                })
                .child(each(ids, Clone::clone, move |key| {
                    let id = key.key();
                    let held = id.clone();
                    let pointer = id.clone();
                    let press = id.clone();
                    let note = Computed::new(move || {
                        items.with(|v| v.iter().find(|c| c.id == id).cloned().unwrap_or_default())
                    });
                    let i = Interaction::new();
                    let focus = held.clone();
                    let _focus = gui::watch(
                        move || i.focused(),
                        move |on, _| {
                            if *on {
                                hover.set(Some(focus.clone()));
                            } else if hover.with_untracked(|p| p.as_ref() == Some(&focus)) {
                                hover.set(None);
                            }
                        },
                    );
                    panel(4.0)
                        .named("annotated-screenshot-note")
                        .role(Role::Button)
                        .focusable()
                        .interaction(i)
                        .aria_pressed(move || {
                            Some(if active.with(|v| v.as_ref() == Some(&held)).unwrap_or(false) {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                        })
                        .border_color(move || if lit(&pointer) { c.get().accent } else { c.get().border })
                        .on_click(move |_| select(press.clone()))
                        .on_hover(move |on| hover.set(on.then(|| key.key())))
                        .child(
                            text_bound(move || {
                                format!("{}. {}", key.index().saturating_add(1), note.with(|n| n.title.clone()))
                            })
                            .font_weight(600),
                        )
                        .child(muted(move || note.with(|n| n.description.clone())))
                }))
        };
        let stage = div()
            .named(init.image_name.unwrap_or("annotated-screenshot-surface"))
            .position(Position::Relative)
            .direction(Direction::Ltr)
            .flex_grow(1.0)
            // Stacked, the column aligns items to the start, so the stage takes the full width
            // (its frame sizes itself as a fraction of it); beside the notes it grows into the rest.
            .width(move || if side() { Length::Auto } else { Length::Fraction(1.0) })
            .min_width(0.0)
            .radius(12.0)
            .overflow(Overflow::Hidden)
            .child(frame_viewport(
                move || {
                    data.with(|p| {
                        let mut frame = FrameOptions::desktop(p.viewport.width, p.viewport.height);
                        if let Some(ratio) = p.aspect_ratio.filter(|r| r.is_finite() && *r > 0.0) {
                            frame.viewport.height = p.viewport.width / ratio;
                        }
                        frame.bezel = FrameBezel::None;
                        frame
                    })
                },
                div()
                    .position(Position::Relative)
                    .size(pct(100.0))
                    .child(slot(move || data.with(|p| p.children.clone())))
                    .child(dynamic_view(
                        move || data.with(|p| p.source.clone().map(|source| FrameImage(source))),
                        move |key| {
                            key.as_ref().map(|p| {
                                gui::image(p.0.clone())
                                    .size(pct(100.0))
                                    .aria_label(move || Some(data.with(|p| p.alt.clone())))
                            })
                        },
                    )),
            ))
            .child(show(
                move || chosen().is_some_and(|p| p.region.is_some()),
                move || {
                    let r = move || region(chosen().and_then(|p| p.region).unwrap_or_default());
                    let shade = move || gui::Color::BLACK.opacity(0.52);
                    let block = move || {
                        div()
                            .position(Position::Absolute)
                            .pass_through()
                            .aria_hidden(true)
                            .background(shade)
                            .animation(crate::motion::fade_in(if crate::motion::reduced() { 0.1 } else { 0.2 }))
                    };
                    div()
                        .position(Position::Absolute)
                        .inset(0.0)
                        .pass_through()
                        .child(
                            block()
                                .top(0.0)
                                .left(0.0)
                                .right(0.0)
                                .height(move || Length::Fraction(r().y)),
                        )
                        .child(
                            block()
                                .top(move || Length::Fraction(r().y + r().height))
                                .left(0.0)
                                .right(0.0)
                                .bottom(0.0),
                        )
                        .child(
                            block()
                                .top(move || Length::Fraction(r().y))
                                .height(move || Length::Fraction(r().height))
                                .left(0.0)
                                .width(move || Length::Fraction(r().x)),
                        )
                        .child(
                            block()
                                .top(move || Length::Fraction(r().y))
                                .height(move || Length::Fraction(r().height))
                                .left(move || Length::Fraction(r().x + r().width))
                                .right(0.0),
                        )
                },
            ))
            .child(each(ids, Clone::clone, move |item| {
                let id = item.key();
                let marker =
                    Computed::new(move || items.with(|v| v.iter().find(|m| m.id == id).cloned().unwrap_or_default()));
                let on = move || marker.with(|m| lit(&m.id));
                row(0.0)
                    .named("annotated-screenshot-marker")
                    .role(Role::Button)
                    .focusable()
                    .tab_stop(move || !notes())
                    .aria_hidden(notes)
                    .aria_label(move || {
                        Some(marker.with(|m| format!("{}. {}", item.index().saturating_add(1), m.title)))
                    })
                    .aria_pressed(move || {
                        Some(
                            if marker.with(|m| active.with(|id| id.as_ref() == Some(&m.id)).unwrap_or(false)) {
                                Toggled::True
                            } else {
                                Toggled::False
                            },
                        )
                    })
                    .position(Position::Absolute)
                    .left(move || Length::Fraction(unit(marker.with(|m| m.x))))
                    .top(move || Length::Fraction(unit(marker.with(|m| m.y))))
                    .translate_x(Calc::fraction(-0.5))
                    .translate_y(Calc::fraction(-0.5))
                    .size(24.0)
                    .radius(12.0)
                    .hit_slop(Edges::all(4.0))
                    .justify_content(Justify::Center)
                    .background(move || if on() { c.get().accent } else { c.get().primary })
                    .text_color(move || c.get().primary_fg)
                    .on_click(move |_| select(item.key()))
                    .on_hover(move |on| hover.set(on.then(|| item.key())))
                    .child(text_bound(move || item.index().saturating_add(1).to_string()))
            }))
            .child(show(
                move || !notes() && chosen().is_some(),
                move || {
                    panel(5.0)
                        .named("annotated-screenshot-card")
                        .position(Position::Absolute)
                        .width(190.0)
                        .left(move || Length::Fraction(chosen().map_or(0.0, |m| unit(m.x).min(0.8))))
                        .top(move || Length::Fraction(chosen().map_or(0.0, |m| unit(m.y).min(0.75))))
                        .translate_x(move || {
                            Calc::fraction(if chosen().is_some_and(|m| m.x > 0.55) {
                                -1.0
                            } else {
                                0.15
                            })
                        })
                        .margin_top(16.0)
                        .child(text_bound(move || chosen().map_or_else(String::new, |m| m.title)).font_weight(600))
                        .child(muted(move || chosen().map_or_else(String::new, |m| m.description)))
                },
            ));
        col(8.0)
            .named("annotated-screenshot")
            .role(Role::Group)
            .on_measured(move |gui::Placed { bounds: b, .. }| width.set(b.width))
            .on_key_down(move |ev| {
                if ev.is(NamedKey::Escape) {
                    active.set(None);
                    hover.set(None);
                    true
                } else {
                    false
                }
            })
            .child(
                row(10.0)
                    .align_items(Align::Start)
                    .flex_direction(move || {
                        if !side() {
                            FlexDirection::Column
                        } else if data.with(|p| p.rtl) {
                            FlexDirection::RowReverse
                        } else {
                            FlexDirection::Row
                        }
                    })
                    .child(stage)
                    .child(show(notes, note_list)),
            )
            .child(slot(move || data.with(|p| p.caption.clone())))
    })
    .into_element()
}
#[derive(Clone, Debug, PartialEq)]
struct FrameImage(gui::ImageSource);
impl Eq for FrameImage {}
