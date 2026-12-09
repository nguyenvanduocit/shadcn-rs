//! Static social cards and an offscreen PNG export entry point.
use super::phone_frame::{DeviceScreenTone, themed_screen};
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{dynamic_view, once::component};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, Role, div, text, text_bound};
/// Content presentation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChatShareVariant {
    /// Headline plus excerpt.
    #[default]
    Answer,
    /// Conversation bubbles.
    Conversation,
}
/// Target image size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChatShareSize {
    /// 1200 by 675.
    #[default]
    X,
    /// 1200 by 627.
    Linkedin,
}
impl ChatShareSize {
    /// The native pixel size.
    pub const fn pixels(self) -> (u32, u32) {
        (
            1200,
            match self {
                Self::X => 675,
                Self::Linkedin => 627,
            },
        )
    }
}
/// Whether the share card follows the viewer's theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChatShareTheme {
    /// Ambient appearance.
    #[default]
    Auto,
    /// Force dark.
    Dark,
}
/// A transcript excerpt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatShareMessage {
    /// Role on the card.
    pub role: crate::Role,
    /// Displayed message.
    pub text: String,
}
/// Configuration for ChatShareCard.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ChatShareCardProps {
    /// The variant.
    pub variant: ChatShareVariant,
    /// The title.
    pub title: String,
    /// The excerpt.
    pub excerpt: String,
    /// The messages.
    pub messages: Vec<ChatShareMessage>,
    /// The model.
    pub model: String,
    /// The model mark.
    pub model_mark: Option<FrameSlot>,
    /// The date.
    pub date: String,
    /// The brand.
    pub brand: Option<FrameSlot>,
    /// The url.
    pub url: String,
    /// The size.
    pub size: ChatShareSize,
    /// The theme.
    pub theme: ChatShareTheme,
    /// The width.
    pub width: f32,
}
impl Default for ChatShareCardProps {
    fn default() -> Self {
        Self {
            variant: Default::default(),
            title: Default::default(),
            excerpt: Default::default(),
            messages: Default::default(),
            model: Default::default(),
            model_mark: Default::default(),
            date: Default::default(),
            brand: Default::default(),
            url: Default::default(),
            size: Default::default(),
            theme: Default::default(),
            width: 600.0,
        }
    }
}
impl ChatShareCardProps {
    setters!(variant: ChatShareVariant, title: String, excerpt: String, messages: Vec<ChatShareMessage>, model: String, model_mark: Option<FrameSlot>, date: String, brand: Option<FrameSlot>, url: String, size: ChatShareSize, theme: ChatShareTheme, width: f32);
}

fn document(data: Computed<ChatShareCardProps>) -> Element {
    themed_screen(
        move || {
            if data.with(|p| p.theme == ChatShareTheme::Dark) {
                DeviceScreenTone::Dark
            } else {
                DeviceScreenTone::Auto
            }
        },
        move || {
            let c = use_chatcn();
            col(17.0)
                .named("chat-share-sheet")
                .size(pct(100.0))
                .padding(42.0)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .child(
                    row(10.0)
                        .child(slot(move || data.with(|p| p.model_mark.clone())))
                        .child(
                            text_bound(move || data.with(|p| p.model.clone()))
                                .font_weight(600)
                                .text_size(25.0),
                        )
                        .child(text_bound(move || data.with(|p| p.date.clone())).text_size(20.0))
                        .child(div().flex_grow(1.0))
                        .child(
                            text_bound(move || data.with(|p| p.url.clone()))
                                .text_size(20.0)
                                .font_family(move || c.mono()),
                        ),
                )
                .child(div().height(1.0).background(move || c.get().border))
                .child(dynamic_view(
                    move || data.with(|p| p.variant),
                    move |which| match which {
                        ChatShareVariant::Answer => col(18.0)
                            .flex_grow(1.0)
                            .justify_content(Justify::Center)
                            .child(
                                text_bound(move || data.with(|p| p.title.clone()))
                                    .text_size(63.0)
                                    .font_weight(640)
                                    .line_clamp(2),
                            )
                            .child(
                                text_bound(move || data.with(|p| p.excerpt.clone()))
                                    .text_size(30.0)
                                    .line_clamp(5)
                                    .text_color(move || c.get().fg_muted),
                            ),
                        ChatShareVariant::Conversation => col(10.0)
                            .min_height(0.0)
                            .flex_grow(1.0)
                            .overflow(Overflow::Hidden)
                            .child(dynamic_view(
                                move || data.with(|p| p.messages.iter().rev().take(5).cloned().collect::<Vec<_>>()),
                                move |items| {
                                    col(10.0).children(items.iter().rev().enumerate().map(|(i, m)| {
                                        let user = m.role == crate::Role::User;
                                        panel(0.0)
                                            .role(Role::Article)
                                            .aria_label(if user { "User" } else { "Assistant" })
                                            .align_self(if user { Align::End } else { Align::Start })
                                            .max_width(pct(87.0))
                                            .padding(13.0)
                                            .text_size(25.0)
                                            .child(
                                                text(m.text.clone())
                                                    .line_clamp(if i.saturating_add(1) == items.len() { 4 } else { 2 }),
                                            )
                                    }))
                                },
                            )),
                    },
                ))
                .child(slot(move || data.with(|p| p.brand.clone())))
                .into_element()
        },
    )
}
/// The card remains readable as real text in the UI.
pub fn chat_share_card<M>(props: impl IntoValue<ChatShareCardProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let data = Computed::new(move || read(&props));
        frame_viewport(
            move || {
                let (w, h) = data.with(|p| p.size.pixels());
                let mut f = FrameOptions::desktop(
                    f32::from(u16::try_from(w).unwrap_or_default()),
                    f32::from(u16::try_from(h).unwrap_or_default()),
                );
                f.width = FrameWidth::Pixels(data.with(|p| p.width));
                f.bezel = FrameBezel::None;
                f.radius = 0.0;
                f
            },
            document(data),
        )
    })
    .into_element()
}
/// Export a headless card to a PNG file at native dimensions times `scale`.
/// Call from the host outside an active GUI dispatch.
pub fn export_chat_share_card(
    props: ChatShareCardProps,
    path: &std::path::Path,
    scale: f32,
) -> Result<(), gui::ScenarioError> {
    let size = props.size.pixels();
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 2.0 };
    let viewport = gui::component::once::component(move || {
        shadcn::install(shadcn::Theme::default(), shadcn::VEGA);
        crate::theme::install(crate::Preset::Ink.into());
        let data = Computed::new(move || props.clone());
        document(data)
    });
    gui::snapshot(viewport, path, size.0, size.1, scale)
}
