//! True-size paper preview with print margins, running matter, and overflow.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, Role, Signal, div, text_bound};
/// A physical paper stock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaperSize {
    /// 210 × 297 mm.
    #[default]
    A4,
    /// 8½ × 11 in.
    Letter,
    /// 148 × 210 mm.
    A5,
}
/// Page orientation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaperOrientation {
    /// Standing long edge.
    #[default]
    Portrait,
    /// Standing short edge.
    Landscape,
}
/// Paper surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaperTone {
    /// Use light paper and ink.
    #[default]
    White,
    /// Follow the enclosing theme.
    Auto,
}
/// Configuration for PaperFrame.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PaperFrameProps {
    /// The size.
    pub size: PaperSize,
    /// The orientation.
    pub orientation: PaperOrientation,
    /// The width.
    pub width: f32,
    /// The margins.
    pub margins: Edges<f32>,
    /// The tone.
    pub tone: PaperTone,
    /// The header.
    pub header: Option<FrameSlot>,
    /// The footer.
    pub footer: Option<FrameSlot>,
    /// The page number.
    pub page_number: Option<u32>,
    /// The page count.
    pub page_count: Option<u32>,
    /// The stack.
    pub stack: usize,
    /// The guides.
    pub guides: bool,
    /// The loading.
    pub loading: bool,
}
impl Default for PaperFrameProps {
    fn default() -> Self {
        Self {
            size: Default::default(),
            orientation: Default::default(),
            width: 420.0,
            margins: Edges::all(20.0),
            tone: Default::default(),
            header: Default::default(),
            footer: Default::default(),
            page_number: Default::default(),
            page_count: Default::default(),
            stack: Default::default(),
            guides: Default::default(),
            loading: Default::default(),
        }
    }
}
impl PaperFrameProps {
    setters!(size: PaperSize, orientation: PaperOrientation, width: f32, margins: Edges<f32>, tone: PaperTone, header: Option<FrameSlot>, footer: Option<FrameSlot>, page_number: Option<u32>, page_count: Option<u32>, stack: usize, guides: bool, loading: bool);
}

fn px(mm: f32) -> f32 {
    positive(mm) * 96.0 / 25.4
}
/// Keep page content at print scale, then scale the sheet for presentation.
pub fn paper_frame<M>(props: impl IntoValue<PaperFrameProps, M>, content: impl IntoElement) -> Element {
    let props = props.into_value();
    let content = content.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let content = shadcn::with_theme(
            move |theme| {
                if data.with(|p| p.tone == PaperTone::White) {
                    theme.scheme = shadcn::Scheme::Light;
                }
            },
            move || content,
        )
        .into_element();
        let measured = Signal::new(0.0_f32);
        let dimensions = move || {
            data.with(|p| {
                let (w, h) = match p.size {
                    PaperSize::A4 => (px(210.0), px(297.0)),
                    PaperSize::A5 => (px(148.0), px(210.0)),
                    PaperSize::Letter => (816.0, 1056.0),
                };
                if p.orientation == PaperOrientation::Landscape {
                    FrameSize::new(h, w)
                } else {
                    FrameSize::new(w, h)
                }
            })
        };
        let margins = move || data.with(|p| p.margins);
        let content_height = move || (dimensions().height - px(margins().top) - px(margins().bottom)).max(0.0);
        let overflow = move || measured.get() > content_height() + 0.5;
        let sheet = move || {
            if data.with(|p| p.tone == PaperTone::White) {
                gui::Color::WHITE
            } else {
                c.get().card
            }
        };
        let ink = move || {
            if data.with(|p| p.tone == PaperTone::White) {
                gui::Color::BLACK
            } else {
                c.get().fg
            }
        };
        let frame = move || {
            let size = dimensions();
            let mut frame = FrameOptions::desktop(size.width, size.height);
            frame.bezel = FrameBezel::None;
            frame.radius = 0.0;
            frame.width = FrameWidth::Pixels(data.with(|p| p.width));
            frame
        };
        col(0.0)
            .named("paper-frame")
            .position(Position::Relative)
            .padding(move || f32::from(u16::try_from(data.with(|p| p.stack.min(3))).unwrap_or_default()) * 4.0)
            .children((1_u16..=3).map(|index| {
                show(
                    move || data.with(|p| p.stack >= usize::from(index)),
                    move || {
                        div()
                            .position(Position::Absolute)
                            .inset(f32::from(index) * 3.0)
                            .background(sheet)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .aria_hidden(true)
                            .pass_through()
                    },
                )
            }))
            .child(frame_viewport(
                frame,
                col(0.0)
                    .named("paper-sheet")
                    .role(Role::Document)
                    .aria_busy(move || data.with(|p| p.loading))
                    .size(pct(100.0))
                    .background(sheet)
                    .text_color(ink)
                    .position(Position::Relative)
                    .padding_left(move || px(margins().left))
                    .padding_right(move || px(margins().right))
                    .child(
                        row(0.0)
                            .height(move || px(margins().top))
                            .child(slot(move || data.with(|p| p.header.clone()))),
                    )
                    .child(
                        col(0.0)
                            .height(content_height)
                            .overflow(Overflow::Hidden)
                            .child(show(
                                move || data.with(|p| p.loading),
                                || col(18.0).children((0..6).map(|_| shadcn::skeleton().height(13.0).width(pct(85.0)))),
                            ))
                            .child(show(
                                move || !data.with(|p| p.loading),
                                move || {
                                    col(0.0)
                                        .flex_shrink(0.0)
                                        .on_measured(move |gui::Placed { bounds: b, .. }| measured.set(b.height))
                                        .child(content.clone())
                                },
                            )),
                    )
                    .child(
                        row(10.0)
                            .height(move || px(margins().bottom))
                            .justify_content(Justify::Between)
                            .child(slot(move || data.with(|p| p.footer.clone())))
                            .child(
                                text_bound(move || {
                                    data.with(|p| match (p.page_number, p.page_count) {
                                        (Some(n), Some(count)) => format!("{n} of {count}"),
                                        (Some(n), None) => n.to_string(),
                                        _ => String::new(),
                                    })
                                })
                                .direction(Direction::Ltr)
                                .tabular_nums(true),
                            )
                            .child(show(overflow, || gui::text("Continues").font_weight(500))),
                    )
                    .child(show(
                        move || data.with(|p| p.guides),
                        move || {
                            div()
                                .position(Position::Absolute)
                                .top(move || px(margins().top))
                                .bottom(move || px(margins().bottom))
                                .left(move || px(margins().left))
                                .right(move || px(margins().right))
                                .border(1.0)
                                .border_color(move || c.get().accent.opacity(0.45))
                                .aria_hidden(true)
                                .pass_through()
                        },
                    )),
            ))
    })
    .into_element()
}
