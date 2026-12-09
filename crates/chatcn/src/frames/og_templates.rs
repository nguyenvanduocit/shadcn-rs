//! Still, true-size social image templates.
use super::phone_frame::{DeviceScreenTone, themed_screen};
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{dynamic_view, once::component};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Div, Element, Role, div, text, text_bound};
/// Theme forced for the image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OgTheme {
    /// Paper background.
    #[default]
    Light,
    /// Dark background.
    Dark,
}
/// Typography and signature used by all three templates.
#[derive(Clone, Default, PartialEq)]
pub struct OgStyle {
    /// Image theme.
    pub theme: OgTheme,
    /// Optional custom brand content.
    pub brand: Option<FrameSlot>,
    /// Site address.
    pub url: String,
    /// Optional provided sans family.
    pub font_family: Option<FontFamily>,
    /// Optional provided monospace family.
    pub mono_family: Option<FontFamily>,
}
/// Configuration for OgDocs.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct OgDocsProps {
    /// The style.
    pub style: OgStyle,
    /// The title.
    pub title: String,
    /// The description.
    pub description: String,
    /// The section.
    pub section: Vec<String>,
    /// The badge.
    pub badge: String,
}
impl Default for OgDocsProps {
    fn default() -> Self {
        Self {
            style: Default::default(),
            title: Default::default(),
            description: Default::default(),
            section: Default::default(),
            badge: Default::default(),
        }
    }
}
impl OgDocsProps {
    setters!(style: OgStyle, title: String, description: String, section: Vec<String>, badge: String);
}

/// One labeled model statistic.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OgModelSpec {
    /// Caption.
    pub label: String,
    /// Tabular value.
    pub value: String,
    /// Optional unit.
    pub unit: Option<String>,
}
/// Configuration for OgModel.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct OgModelProps {
    /// The style.
    pub style: OgStyle,
    /// The name.
    pub name: String,
    /// The maker.
    pub maker: String,
    /// The specs.
    pub specs: Vec<OgModelSpec>,
    /// The modalities.
    pub modalities: Vec<String>,
}
impl Default for OgModelProps {
    fn default() -> Self {
        Self {
            style: Default::default(),
            name: Default::default(),
            maker: Default::default(),
            specs: Default::default(),
            modalities: Default::default(),
        }
    }
}
impl OgModelProps {
    setters!(style: OgStyle, name: String, maker: String, specs: Vec<OgModelSpec>, modalities: Vec<String>);
}

/// Changelog marker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OgChangeKind {
    /// Newly added.
    #[default]
    Added,
    /// Improved.
    Improved,
    /// Fixed.
    Fixed,
    /// Removed.
    Removed,
}
/// One line of the changelog image.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OgChange {
    /// Category.
    pub kind: OgChangeKind,
    /// Description.
    pub text: String,
}
/// Configuration for OgChangelog.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct OgChangelogProps {
    /// The style.
    pub style: OgStyle,
    /// The version.
    pub version: String,
    /// The date.
    pub date: String,
    /// The changes.
    pub changes: Vec<OgChange>,
    /// The more.
    pub more: usize,
}
impl Default for OgChangelogProps {
    fn default() -> Self {
        Self {
            style: Default::default(),
            version: Default::default(),
            date: Default::default(),
            changes: Default::default(),
            more: Default::default(),
        }
    }
}
impl OgChangelogProps {
    setters!(style: OgStyle, version: String, date: String, changes: Vec<OgChange>, more: usize);
}

/// Configuration for OgTemplatePreview.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct OgTemplatePreviewProps {
    /// The alt.
    pub alt: String,
    /// The width.
    pub width: f32,
}
impl Default for OgTemplatePreviewProps {
    fn default() -> Self {
        Self {
            alt: Default::default(),
            width: 600.0,
        }
    }
}
impl OgTemplatePreviewProps {
    setters!(alt: String, width: f32);
}

fn og_page(
    style: impl Fn() -> OgStyle + Copy + 'static,
    body: impl FnOnce() -> Div + Clone + 'static,
    foot: impl FnOnce() -> Div + Clone + 'static,
) -> Element {
    themed_screen(
        move || {
            if style().theme == OgTheme::Dark {
                DeviceScreenTone::Dark
            } else {
                DeviceScreenTone::Light
            }
        },
        move || {
            let c = use_chatcn();
            col(17.0)
                .named("og-template")
                .width(1200.0)
                .height(630.0)
                .padding(46.0)
                .font_family(move || {
                    style()
                        .font_family
                        .unwrap_or_else(|| c.shadcn().font(shadcn::design::FontRole::Sans))
                })
                .background(move || c.get().bg)
                .text_color(move || c.get().fg)
                .child(slot(move || style().brand))
                .child(div().height(1.0).background(move || c.get().border))
                .child(body().flex_grow(1.0).justify_content(Justify::Center))
                .child(div().height(1.0).background(move || c.get().border))
                .child(
                    row(10.0)
                        .justify_content(Justify::Between)
                        .child(
                            text_bound(move || style().url)
                                .font_family(move || style().mono_family.unwrap_or_else(|| c.mono()))
                                .text_size(20.0),
                        )
                        .child(foot()),
                )
                .into_element()
        },
    )
}
/// A documentation link image.
pub fn og_docs<M>(props: impl IntoValue<OgDocsProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let data = Computed::new(move || read(&props));
        og_page(
            move || data.with(|p| p.style.clone()),
            move || {
                col(18.0)
                    .child(text_bound(move || data.with(|p| p.section.join("  /  "))).text_size(24.0))
                    .child(
                        text_bound(move || data.with(|p| p.title.clone()))
                            .text_size(66.0)
                            .font_weight(650)
                            .line_clamp(2),
                    )
                    .child(
                        text_bound(move || data.with(|p| p.description.clone()))
                            .text_size(27.0)
                            .line_clamp(3),
                    )
            },
            move || row(0.0).child(text_bound(move || data.with(|p| p.badge.clone())).text_size(20.0)),
        )
    })
    .into_element()
}
/// A model profile image with a ruled row of measurements.
pub fn og_model<M>(props: impl IntoValue<OgModelProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let data = Computed::new(move || read(&props));
        og_page(
            move || data.with(|p| p.style.clone()),
            move || {
                let c = use_chatcn();
                col(20.0)
                    .child(text_bound(move || data.with(|p| p.maker.clone())).text_size(26.0))
                    .child(
                        text_bound(move || data.with(|p| p.name.clone()))
                            .text_size(79.0)
                            .line_clamp(2)
                            .font_weight(650),
                    )
                    .child(dynamic_view(
                        move || data.with(|p| p.specs.iter().take(4).cloned().collect::<Vec<_>>()),
                        move |specs| {
                            row(0.0)
                                .border_top(1.0)
                                .border_bottom(1.0)
                                .border_color(move || c.get().border)
                                .children(specs.iter().map(|s| {
                                    col(4.0)
                                        .flex_grow(1.0)
                                        .padding(14.0)
                                        .border_right(1.0)
                                        .border_color(move || c.get().border)
                                        .child(text(s.label.clone()).text_size(18.0))
                                        .child(
                                            text(format!("{} {}", s.value, s.unit.as_deref().unwrap_or_default()))
                                                .text_size(32.0)
                                                .tabular_nums(true),
                                        )
                                }))
                        },
                    ))
            },
            move || {
                row(8.0).child(
                    text_bound(move || {
                        data.with(|p| p.modalities.iter().take(4).cloned().collect::<Vec<_>>().join("  ·  "))
                    })
                    .text_size(20.0),
                )
            },
        )
    })
    .into_element()
}
/// A release image with the first four changes and an overflow count.
pub fn og_changelog<M>(props: impl IntoValue<OgChangelogProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let data = Computed::new(move || read(&props));
        og_page(
            move || data.with(|p| p.style.clone()),
            move || {
                row(30.0)
                    .align_items(Align::Center)
                    .child(
                        col(10.0)
                            .width(385.0)
                            .child(
                                text_bound(move || data.with(|p| p.version.clone()))
                                    .text_size(76.0)
                                    .font_weight(650)
                                    .truncate(true),
                            )
                            .child(text_bound(move || data.with(|p| p.date.clone())).text_size(25.0)),
                    )
                    .child(col(14.0).flex_grow(1.0).min_width(0.0).child(dynamic_view(
                        move || data.with(|p| p.changes.iter().take(4).cloned().collect::<Vec<_>>()),
                        move |changes| {
                            let c = use_chatcn();
                            col(12.0).children(changes.iter().map(|change| {
                                let (label, ink) = match change.kind {
                                    OgChangeKind::Added => ("Added", c.get().status.green.fg),
                                    OgChangeKind::Improved => ("Improved", c.get().status.blue.fg),
                                    OgChangeKind::Fixed => ("Fixed", c.get().status.amber.fg),
                                    OgChangeKind::Removed => ("Removed", c.get().status.red.fg),
                                };
                                row(10.0)
                                    .child(text(label).text_color(ink).width(112.0).text_size(20.0))
                                    .child(text(change.text.clone()).truncate(true).text_size(22.0))
                            }))
                        },
                    )))
            },
            move || {
                row(0.0).child(
                    text_bound(move || {
                        data.with(|p| {
                            let extra = p.more.max(p.changes.len().saturating_sub(4));
                            if extra == 0 {
                                String::new()
                            } else {
                                format!("+{extra} more")
                            }
                        })
                    })
                    .text_size(20.0),
                )
            },
        )
    })
    .into_element()
}
/// Scale a template without changing its typography or exposing nested semantics.
pub fn og_template_preview<M>(props: impl IntoValue<OgTemplatePreviewProps, M>, content: impl IntoElement) -> Element {
    let props = props.into_value();
    let content = content.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        div()
            .named("og-template-preview")
            .role(Role::Image)
            .aria_label(move || Some(data.with(|p| p.alt.clone())))
            .child(frame_viewport(
                move || {
                    let mut f = FrameOptions::desktop(1200.0, 630.0);
                    f.width = FrameWidth::Pixels(data.with(|p| p.width));
                    f
                },
                div().size(pct(100.0)).inert(true).aria_hidden(true).child(content),
            ))
            .into_element()
    })
    .into_element()
}
