//! An inspector for the selected element that applies live and writes back to code with no tokens spent: layout with
//! an alignment matrix, a box model of numbers you scrub or type, size, type, the app's palette, border and opacity,
//! with a dot on every property that differs from the code.

use std::collections::BTreeMap;

use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Interaction, NamedKey, Role, Toggled, div, text, text_bound};

use super::glyphs;
use super::parts::{Latest, NumberField, col, color_value, format_number, glyph, handles, row, swatch, text_button};
use crate::observability::parts::segmented;
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// A property the panel edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StyleKey {
    /// `display`: block, flex or grid.
    Display,
    /// `flex-direction`: row or column.
    Direction,
    /// `justify-content`: start, center or end.
    Justify,
    /// `align-items`: start, center or end.
    Align,
    /// `gap`, px.
    Gap,
    /// `margin-top`, px.
    MarginTop,
    /// `margin-right`, px.
    MarginRight,
    /// `margin-bottom`, px.
    MarginBottom,
    /// `margin-left`, px.
    MarginLeft,
    /// `padding-top`, px.
    PaddingTop,
    /// `padding-right`, px.
    PaddingRight,
    /// `padding-bottom`, px.
    PaddingBottom,
    /// `padding-left`, px.
    PaddingLeft,
    /// `width`, px (none is auto).
    Width,
    /// `height`, px (none is auto).
    Height,
    /// `font-family`: one of the app's fonts.
    Font,
    /// `font-weight`, 100 to 900.
    FontWeight,
    /// `font-size`, px.
    FontSize,
    /// `line-height`, a multiple.
    LineHeight,
    /// `color`: a palette colour.
    TextColor,
    /// `background-color`: a palette colour.
    Fill,
    /// `border-width`, px.
    BorderWidth,
    /// `border-color`: a palette colour.
    BorderColor,
    /// `border-radius`, px.
    Radius,
    /// `opacity`, percent.
    Opacity,
}

/// The panel's sections, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Section {
    Layout,
    Spacing,
    Size,
    Typography,
    Color,
    Border,
    Appearance,
}

impl Section {
    const ALL: [Self; 7] = [
        Self::Layout,
        Self::Spacing,
        Self::Size,
        Self::Typography,
        Self::Color,
        Self::Border,
        Self::Appearance,
    ];

    const fn title(self) -> &'static str {
        match self {
            Self::Layout => "Layout",
            Self::Spacing => "Spacing",
            Self::Size => "Size",
            Self::Typography => "Typography",
            Self::Color => "Color",
            Self::Border => "Border",
            Self::Appearance => "Appearance",
        }
    }
}

impl StyleKey {
    /// Every key, in panel order.
    pub const ALL: [Self; 25] = [
        Self::Display,
        Self::Direction,
        Self::Justify,
        Self::Align,
        Self::Gap,
        Self::MarginTop,
        Self::MarginRight,
        Self::MarginBottom,
        Self::MarginLeft,
        Self::PaddingTop,
        Self::PaddingRight,
        Self::PaddingBottom,
        Self::PaddingLeft,
        Self::Width,
        Self::Height,
        Self::Font,
        Self::FontWeight,
        Self::FontSize,
        Self::LineHeight,
        Self::TextColor,
        Self::Fill,
        Self::BorderWidth,
        Self::BorderColor,
        Self::Radius,
        Self::Opacity,
    ];

    /// Its CSS property.
    #[must_use]
    pub const fn css(self) -> &'static str {
        match self {
            Self::Display => "display",
            Self::Direction => "flex-direction",
            Self::Justify => "justify-content",
            Self::Align => "align-items",
            Self::Gap => "gap",
            Self::MarginTop => "margin-top",
            Self::MarginRight => "margin-right",
            Self::MarginBottom => "margin-bottom",
            Self::MarginLeft => "margin-left",
            Self::PaddingTop => "padding-top",
            Self::PaddingRight => "padding-right",
            Self::PaddingBottom => "padding-bottom",
            Self::PaddingLeft => "padding-left",
            Self::Width => "width",
            Self::Height => "height",
            Self::Font => "font-family",
            Self::FontWeight => "font-weight",
            Self::FontSize => "font-size",
            Self::LineHeight => "line-height",
            Self::TextColor => "color",
            Self::Fill => "background-color",
            Self::BorderWidth => "border-width",
            Self::BorderColor => "border-color",
            Self::Radius => "border-radius",
            Self::Opacity => "opacity",
        }
    }

    /// Its label in the panel.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Display => "Display",
            Self::Direction => "Direction",
            Self::Justify => "Justify",
            Self::Align => "Align",
            Self::Gap => "Gap",
            Self::MarginTop => "Margin top",
            Self::MarginRight => "Margin right",
            Self::MarginBottom => "Margin bottom",
            Self::MarginLeft => "Margin left",
            Self::PaddingTop => "Padding top",
            Self::PaddingRight => "Padding right",
            Self::PaddingBottom => "Padding bottom",
            Self::PaddingLeft => "Padding left",
            Self::Width => "Width",
            Self::Height => "Height",
            Self::Font => "Font",
            Self::FontWeight => "Weight",
            Self::FontSize => "Size",
            Self::LineHeight => "Line height",
            Self::TextColor => "Text",
            Self::Fill => "Fill",
            Self::BorderWidth => "Width",
            Self::BorderColor => "Color",
            Self::Radius => "Radius",
            Self::Opacity => "Opacity",
        }
    }

    /// The unit its number is in.
    #[must_use]
    pub const fn unit(self) -> &'static str {
        match self {
            Self::Opacity => "%",
            Self::LineHeight | Self::FontWeight => "",
            _ => "px",
        }
    }

    const fn section(self) -> Section {
        match self {
            Self::Display | Self::Direction | Self::Justify | Self::Align | Self::Gap => Section::Layout,
            Self::MarginTop
            | Self::MarginRight
            | Self::MarginBottom
            | Self::MarginLeft
            | Self::PaddingTop
            | Self::PaddingRight
            | Self::PaddingBottom
            | Self::PaddingLeft => Section::Spacing,
            Self::Width | Self::Height => Section::Size,
            Self::Font | Self::FontWeight | Self::FontSize | Self::LineHeight => Section::Typography,
            Self::TextColor | Self::Fill => Section::Color,
            Self::BorderWidth | Self::BorderColor | Self::Radius => Section::Border,
            Self::Opacity => Section::Appearance,
        }
    }

    /// Its bounds, for a number.
    const fn range(self) -> (f64, f64) {
        match self {
            Self::Opacity => (0.0, 100.0),
            Self::FontWeight => (100.0, 900.0),
            Self::LineHeight => (0.5, 4.0),
            Self::MarginTop | Self::MarginRight | Self::MarginBottom | Self::MarginLeft => (-999.0, 999.0),
            _ => (0.0, 9999.0),
        }
    }
}

/// A property's value: a number in its unit, a word (`flex`, `center`, a palette colour's name), or auto.
#[derive(Clone, Debug, PartialEq)]
pub enum StyleValue {
    /// A number in the key's unit.
    Number(f64),
    /// A word.
    Word(String),
    /// `auto`.
    Auto,
}

impl StyleValue {
    /// A word.
    #[must_use]
    pub fn word(w: impl Into<String>) -> Self {
        Self::Word(w.into())
    }

    /// As text, with `unit` after a number.
    #[must_use]
    pub fn text(&self, unit: &str) -> String {
        match self {
            Self::Number(n) if unit.is_empty() => format_number(*n),
            Self::Number(n) => format!("{} {unit}", format_number(*n)),
            Self::Word(w) => w.clone(),
            Self::Auto => "auto".to_owned(),
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    fn as_word(&self) -> Option<&str> {
        match self {
            Self::Word(w) => Some(w),
            _ => None,
        }
    }
}

/// An element's style, property by property.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VisualStyle(pub BTreeMap<StyleKey, StyleValue>);

impl VisualStyle {
    /// `key` set to `value`.
    #[must_use]
    pub fn with(mut self, key: StyleKey, value: StyleValue) -> Self {
        self.0.insert(key, value);
        self
    }

    /// `key` set to the number `n`.
    #[must_use]
    pub fn px(self, key: StyleKey, n: f64) -> Self {
        self.with(key, StyleValue::Number(n))
    }

    /// The value of `key`.
    #[must_use]
    pub fn get(&self, key: StyleKey) -> Option<&StyleValue> {
        self.0.get(&key)
    }
}

/// The keys whose value in `value` differs from `base`, a key only one side has included.
#[must_use]
pub fn changed_keys(base: &VisualStyle, value: &VisualStyle) -> Vec<StyleKey> {
    StyleKey::ALL
        .into_iter()
        .filter(|k| value.get(*k).is_some() && value.get(*k) != base.get(*k))
        .collect()
}

/// The style as CSS declarations, one per property (`gap: 8px; opacity: 0.5;`). Palette colours are written as
/// their values from `colors` when given, else by name as a custom property (`var(--primary)`).
#[must_use]
pub fn visual_style_to_css(style: &VisualStyle, colors: &[PaletteColor]) -> String {
    style
        .0
        .iter()
        .map(|(k, v)| {
            let value = match (k, v) {
                (StyleKey::Opacity, StyleValue::Number(n)) => format_number(n / 100.0),
                (StyleKey::FontWeight | StyleKey::LineHeight, StyleValue::Number(n)) => format_number(*n),
                (_, StyleValue::Number(n)) => format!("{}px", format_number(*n)),
                (StyleKey::TextColor | StyleKey::Fill | StyleKey::BorderColor, StyleValue::Word(w)) => colors
                    .iter()
                    .find(|c| c.name == *w)
                    .map_or_else(|| format!("var(--{w})"), |c| c.value.clone()),
                (_, StyleValue::Word(w)) => w.clone(),
                (_, StyleValue::Auto) => "auto".to_owned(),
            };
            format!("{}: {value};", k.css())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The element being styled.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StyleTarget {
    /// Its tag.
    pub tag: String,
    /// Its friendly name.
    pub name: Option<String>,
    /// Where it is in the code (`app/page.tsx:56`).
    pub source: Option<String>,
}

impl StyleTarget {
    /// The element `tag`.
    #[must_use]
    pub fn new(tag: impl Into<String>) -> Self {
        Self {
            tag: tag.into(),
            ..Self::default()
        }
    }

    /// Name it.
    #[must_use]
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Say where it is in the code.
    #[must_use]
    pub fn source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }
}

/// A colour of the app's palette.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaletteColor {
    /// Its name (`primary`).
    pub name: String,
    /// Its CSS value (`#a8471f`, `oklch(0.52 0.135 42)`).
    pub value: String,
}

impl PaletteColor {
    /// The colour `name` of `value`.
    #[must_use]
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// A font choice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontChoice {
    /// What it is called.
    pub label: String,
    /// Its value (`sans`, `serif`, `mono`).
    pub value: String,
}

impl FontChoice {
    /// The font `label` of `value`.
    #[must_use]
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// The panel's props.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct VisualStylePanelProps {
    /// The element being styled; without it the panel explains how to pick.
    pub element: Option<StyleTarget>,
    /// The values in the code: a property that differs gets a dot that resets it.
    pub base: VisualStyle,
    /// The app's palette for text, fill and border.
    pub colors: Vec<PaletteColor>,
    /// Font choices, each shown in its own face.
    pub fonts: Vec<FontChoice>,
    /// Nothing can be changed.
    pub disabled: bool,
    /// Why.
    pub disabled_reason: Option<String>,
    /// Hears every change with the key that changed, live while dragging.
    pub on_edit: Option<Callback<(VisualStyle, StyleKey)>>,
}

impl VisualStylePanelProps {
    setters!(
        element: Option<StyleTarget>,
        base: VisualStyle,
        colors: Vec<PaletteColor>,
        fonts: Vec<FontChoice>,
        disabled: bool,
        disabled_reason: Option<String>
    );

    /// Hear every change with the key that changed.
    #[must_use]
    pub fn on_edit(mut self, f: impl Fn(VisualStyle, StyleKey) + 'static) -> Self {
        self.on_edit = Some(Callback::new(move |(s, k)| f(s, k)));
        self
    }
}

/// A builder for the panel.
#[must_use]
pub struct VisualStylePanel {
    props: Value<VisualStylePanelProps>,
    value: Bind<VisualStyle>,
}

/// The visual style panel.
pub fn visual_style_panel<M>(props: impl IntoValue<VisualStylePanelProps, M>) -> VisualStylePanel {
    VisualStylePanel {
        props: props.into_value(),
        value: Bind::default().with_default(VisualStyle::default()),
    }
}

impl VisualStylePanel {
    bind_setters!(value: VisualStyle, value_model, value, default_value, on_value_change);
}

/// What the panel reads and writes, `Copy` for its controls.
#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<VisualStylePanelProps>,
    value: gui::component::once::UseModel<VisualStyle>,
    latest: Latest<VisualStylePanelProps>,
}

impl Cx {
    /// What `key` shows: the edited value, else the code's.
    fn shown(self, key: StyleKey) -> Option<StyleValue> {
        self.value
            .with(|v| v.get(key).cloned())
            .flatten()
            .or_else(|| self.data.with(|p| p.base.get(key).cloned()))
    }

    fn number(self, key: StyleKey) -> Option<f64> {
        self.shown(key).and_then(|v| v.number())
    }

    fn word(self, key: StyleKey) -> Option<String> {
        self.shown(key).and_then(|v| v.as_word().map(str::to_owned))
    }

    fn changed(self, key: StyleKey) -> bool {
        let base = self.data.with(|p| p.base.get(key).cloned());
        self.shown(key) != base
    }

    fn disabled(self) -> bool {
        self.data.with(|p| p.disabled || p.element.is_none())
    }

    /// Write `key`, and tell the edit with its key.
    fn set(self, key: StyleKey, v: StyleValue) {
        if gui::untrack(|| self.disabled()) {
            return;
        }
        let Some(mut next) = self.value.get_untracked() else {
            return;
        };
        if next.get(key) == Some(&v) {
            return;
        }
        next.0.insert(key, v);
        self.value.set(next.clone());
        if let Some(cb) = self.latest.now(|p| p.on_edit.clone()) {
            cb.call((next, key));
        }
    }

    /// Put `key` back to the code's value.
    fn reset(self, key: StyleKey) {
        if gui::untrack(|| self.disabled()) {
            return;
        }
        let Some(mut next) = self.value.get_untracked() else {
            return;
        };
        match self.latest.now(|p| p.base.get(key).cloned()) {
            Some(b) => next.0.insert(key, b),
            None => next.0.remove(&key),
        };
        self.value.set(next.clone());
        if let Some(cb) = self.latest.now(|p| p.on_edit.clone()) {
            cb.call((next, key));
        }
    }

    /// Whether the panel shows `section`: some key of it is in the code or the edit.
    fn has(self, section: Section) -> bool {
        let present = |s: &VisualStyle| s.0.keys().any(|k| k.section() == section);
        self.data.with(|p| present(&p.base)) || self.value.with(present).unwrap_or(false)
    }
}

impl IntoElement for VisualStylePanel {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || read(&props));
            let value = use_model(value);
            let cx = Cx { c, data, value, latest };
            let changed = Computed::new(move || StyleKey::ALL.into_iter().filter(|k| cx.changed(*k)).count());
            col(0.0)
                .named("visual-style-panel")
                .role(Role::Form)
                .aria_label(move || {
                    Some(match data.with(|p| p.element.clone()) {
                        Some(e) => format!("Style of {} {}", e.tag, e.name.unwrap_or_default())
                            .trim_end()
                            .to_owned(),
                        None => "Style".to_owned(),
                    })
                })
                .width(Length::Px(300.0))
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .text_size(12.0)
                .overflow(Overflow::Hidden)
                .child(show(
                    move || data.with(|p| p.element.is_none()),
                    move || {
                        col(8.0)
                            .named("visual-style-panel-empty")
                            .align_items(Align::Center)
                            .padding(24.0)
                            .text_color(move || c.get().fg_muted)
                            .child(glyph(glyphs::pointer(), 16.0))
                            .child(text("Pick an element in the preview to style it."))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.element.is_some()),
                    move || header(cx, changed),
                ))
                .child(show(
                    move || data.with(|p| p.disabled && p.element.is_some()),
                    move || {
                        row(6.0)
                            .named("visual-style-panel-disabled")
                            .padding_x(14.0)
                            .padding_y(8.0)
                            .border_bottom(1.0)
                            .border_color(move || c.get().border)
                            .text_color(move || c.get().fg_muted)
                            .child(glyph(glyphs::lock(), 12.0))
                            .child(text_bound(move || {
                                data.with(|p| p.disabled_reason.clone())
                                    .unwrap_or_else(|| "Editing is off.".to_owned())
                            }))
                    },
                ))
                .child(
                    col(0.0)
                        .inert(move || cx.disabled())
                        .opacity(move || if data.with(|p| p.disabled) { 0.5 } else { 1.0 })
                        .children(Section::ALL.map(move |sec| {
                            show(
                                move || data.with(|p| p.element.is_some()) && cx.has(sec),
                                move || section(cx, sec),
                            )
                        })),
                )
        })
        .into_element()
    }
}

fn header(cx: Cx, changed: Computed<usize>) -> Div {
    let Cx { c, data, .. } = cx;
    row(8.0)
        .padding_x(14.0)
        .padding_y(10.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            col(2.0)
                .flex_grow(1.0)
                .child(
                    row(6.0)
                        .child(
                            text_bound(move || {
                                data.with(|p| p.element.as_ref().map(|e| e.tag.clone()))
                                    .unwrap_or_default()
                            })
                            .font_family(move || c.mono())
                            .text_color(move || c.get().fg_subtle),
                        )
                        .child(
                            text_bound(move || {
                                data.with(|p| p.element.as_ref().and_then(|e| e.name.clone()))
                                    .unwrap_or_default()
                            })
                            .font_weight(600),
                        ),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| p.element.as_ref().and_then(|e| e.source.clone()))
                            .unwrap_or_default()
                    })
                    .font_family(move || c.mono())
                    .text_size(11.0)
                    .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(show(
            move || changed.get() > 0,
            move || {
                text_button(
                    c,
                    "visual-style-panel-reset-all",
                    move || format!("Reset {}", changed.get()),
                    Some(gui::Icon::RotateCcw),
                    false,
                    move || {
                        for k in StyleKey::ALL {
                            if gui::untrack(|| cx.changed(k)) {
                                cx.reset(k);
                            }
                        }
                    },
                )
                .aria_label(move || Some(format!("Reset all {} changes", changed.get())))
            },
        ))
}

fn section(cx: Cx, sec: Section) -> Div {
    let c = cx.c;
    let has = move |k: StyleKey| cx.shown(k).is_some();
    let body = match sec {
        Section::Layout => col(10.0)
            .child(prop_row(cx, StyleKey::Display, move || {
                segmented(
                    c,
                    "visual-style-panel-display",
                    "Display",
                    vec![("Block", 0_u8), ("Flex", 1), ("Grid", 2)],
                    move || match cx.word(StyleKey::Display).as_deref() {
                        Some("flex") => 1,
                        Some("grid") => 2,
                        _ => 0,
                    },
                    move |i| {
                        let w = ["block", "flex", "grid"]
                            .get(usize::from(i))
                            .copied()
                            .unwrap_or("block");
                        cx.set(StyleKey::Display, StyleValue::word(w));
                    },
                )
            }))
            .child(show(
                move || matches!(cx.word(StyleKey::Display).as_deref(), Some("flex" | "grid")),
                move || {
                    prop_row(cx, StyleKey::Align, move || {
                        row(8.0).child(align_matrix(cx)).child(segmented(
                            c,
                            "visual-style-panel-direction",
                            "Direction",
                            vec![("→", false), ("↓", true)],
                            move || cx.word(StyleKey::Direction).as_deref() == Some("column"),
                            move |down| {
                                cx.set(
                                    StyleKey::Direction,
                                    StyleValue::word(if down { "column" } else { "row" }),
                                );
                            },
                        ))
                    })
                },
            ))
            .child(number_row(cx, StyleKey::Gap, has)),
        Section::Spacing => box_model(cx),
        Section::Size => {
            col(10.0)
                .child(number_row(cx, StyleKey::Width, has))
                .child(number_row(cx, StyleKey::Height, has))
        }
        Section::Typography => col(10.0)
            .child(show(
                move || cx.data.with(|p| !p.fonts.is_empty()) && has(StyleKey::Font),
                move || prop_row(cx, StyleKey::Font, move || font_choices(cx)),
            ))
            .child(show(
                move || has(StyleKey::FontWeight),
                move || {
                    prop_row(cx, StyleKey::FontWeight, move || {
                        segmented(
                            c,
                            "visual-style-panel-weight",
                            "Weight",
                            vec![("Regular", 400_u16), ("Medium", 500), ("Semibold", 600), ("Bold", 700)],
                            move || {
                                // The nearest of the four, so 650 shows as Semibold.
                                cx.number(StyleKey::FontWeight).map_or(400, |w| {
                                    [400_u16, 500, 600, 700]
                                        .into_iter()
                                        .min_by(|a, b| (f64::from(*a) - w).abs().total_cmp(&(f64::from(*b) - w).abs()))
                                        .unwrap_or(400)
                                })
                            },
                            move |w| cx.set(StyleKey::FontWeight, StyleValue::Number(f64::from(w))),
                        )
                    })
                },
            ))
            .child(number_row(cx, StyleKey::FontSize, has))
            .child(number_row(cx, StyleKey::LineHeight, has)),
        Section::Color => col(10.0)
            .child(color_row(cx, StyleKey::TextColor, has))
            .child(color_row(cx, StyleKey::Fill, has)),
        Section::Border => col(10.0)
            .child(number_row(cx, StyleKey::BorderWidth, has))
            .child(color_row(cx, StyleKey::BorderColor, has))
            .child(number_row(cx, StyleKey::Radius, has)),
        Section::Appearance => col(10.0).child(number_row(cx, StyleKey::Opacity, has)),
    };
    col(10.0)
        .named("visual-style-panel-section")
        .role(Role::Group)
        .aria_label(sec.title())
        .padding_x(14.0)
        .padding_y(12.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(text(sec.title()).font_weight(600))
        .child(body)
}

/// A property's row: its label, the dot when it differs from the code, and its control.
fn prop_row(cx: Cx, key: StyleKey, control: impl Fn() -> Div + 'static) -> Div {
    let c = cx.c;
    row(8.0)
        .child(
            row(4.0)
                .width(78.0)
                .flex_shrink(0.0)
                .child(text(key.label()).text_color(move || {
                    if cx.changed(key) {
                        c.get().accent
                    } else {
                        c.get().fg_muted
                    }
                }))
                .child(show(move || cx.changed(key), move || reset_dot(cx, key))),
        )
        .child(div().flex_grow(1.0).min_width(0.0).child(control()))
}

/// The dot on a changed property: a button named Reset that says the code's value.
fn reset_dot(cx: Cx, key: StyleKey) -> Div {
    let c = cx.c;
    let i = Interaction::new();
    let was = move || {
        cx.data
            .with(|p| p.base.get(key).map(|v| v.text(key.unit())))
            .unwrap_or_else(|| "unset".to_owned())
    };
    div()
        .named("visual-style-panel-reset")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(move || Some(format!("Reset {}", key.label().to_lowercase())))
        .aria_description(move || format!("In code: {}", was()))
        .size(6.0)
        .radius(3.0)
        .hit_slop(Edges::all(9.0))
        .cursor(Cursor::Pointer)
        .background(move || Some(c.get().accent))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .animation(motion::fade_in(motion::FAST))
        .on_click(move |_| cx.reset(key))
        .child(show(
            move || i.hovered() || i.focus_visible(),
            move || {
                div()
                    .position(Position::Absolute)
                    .left(10.0)
                    .top(-6.0)
                    .padding_x(6.0)
                    .height(18.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .radius(4.0)
                    .aria_hidden(true)
                    .pass_through()
                    .background(move || Some(c.get().fg))
                    .text_color(move || c.get().bg)
                    .text_size(11.0)
                    .child(text_bound(move || format!("Reset to {}", was())).nowrap(true))
            },
        ))
}

fn number_row(cx: Cx, key: StyleKey, has: impl Fn(StyleKey) -> bool + Copy + 'static) -> gui::component::Show {
    show(
        move || has(key),
        move || {
            prop_row(cx, key, move || {
                let (min, max) = key.range();
                let mut f = NumberField::new("visual-style-panel-number", key.label(), key.unit())
                    .range(min, max)
                    .lead("↔")
                    .width(140.0);
                if matches!(key, StyleKey::Width | StyleKey::Height) {
                    f = f.auto();
                }
                f.build(
                    cx.c,
                    move || cx.number(key),
                    move |v| cx.set(key, v.map_or(StyleValue::Auto, StyleValue::Number)),
                    move || cx.disabled(),
                )
            })
        },
    )
}

fn color_row(cx: Cx, key: StyleKey, has: impl Fn(StyleKey) -> bool + Copy + 'static) -> gui::component::Show {
    show(
        move || has(key) && cx.data.with(|p| !p.colors.is_empty()),
        move || prop_row(cx, key, move || swatches(cx, key)),
    )
}

/// The palette as a radio group of swatches, each named with its colour.
fn swatches(cx: Cx, key: StyleKey) -> Div {
    let c = cx.c;
    row(4.0)
        .named("visual-style-panel-swatches")
        .role(Role::RadioGroup)
        .aria_label(key.label())
        .flex_wrap(true)
        .child(each(
            move || cx.data.with(|p| p.colors.clone()),
            |pc| pc.name.clone(),
            move |item| {
                let i = Interaction::new();
                let name = move || item.with_item(|pc| pc.name.clone());
                let on = move || cx.word(key).as_deref() == Some(name().as_str());
                div()
                    .named("visual-style-panel-swatch")
                    .interaction(i)
                    .role(Role::RadioButton)
                    .focusable()
                    .aria_label(move || Some(item.with_item(|pc| format!("{} {}", pc.name, pc.value))))
                    .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
                    .padding(2.0)
                    .radius(move || c.get().radius.sm)
                    .border(1.0)
                    .border_color(move || if on() { c.get().fg } else { gui::Color::TRANSPARENT })
                    .cursor(Cursor::Pointer)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| cx.set(key, StyleValue::Word(name())))
                    .child(swatch(c, move || item.with_item(|pc| color_value(&pc.value)), 16.0))
            },
        ))
}

fn font_choices(cx: Cx) -> Div {
    let c = cx.c;
    row(2.0)
        .named("visual-style-panel-fonts")
        .role(Role::RadioGroup)
        .aria_label("Font")
        .padding(2.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .child(each(
            move || cx.data.with(|p| p.fonts.clone()),
            |f| f.value.clone(),
            move |item| {
                let i = Interaction::new();
                let v = move || item.with_item(|f| f.value.clone());
                let on = move || cx.word(StyleKey::Font).as_deref() == Some(v().as_str());
                div()
                    .named("visual-style-panel-font")
                    .interaction(i)
                    .role(Role::RadioButton)
                    .focusable()
                    .aria_label(move || Some(item.with_item(|f| f.label.clone())))
                    .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
                    .height(24.0)
                    .padding_x(9.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .radius(move || c.get().radius.sm)
                    .cursor(Cursor::Pointer)
                    .font_family(move || match v().as_str() {
                        "mono" => c.mono(),
                        "serif" => gui::FontFamily::new(&[], gui::GenericFamily::Serif),
                        _ => gui::FontFamily::INTER,
                    })
                    .background(move || on().then(|| c.get().card))
                    .text_color(move || if on() { c.get().fg } else { c.get().fg_muted })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| cx.set(StyleKey::Font, StyleValue::Word(v())))
                    .child(text_bound(move || item.with_item(|f| f.label.clone())))
            },
        ))
}

const CELLS: [&str; 3] = ["start", "center", "end"];

/// The alignment matrix: a radio group of nine cells (top start … bottom end), moved by the arrow keys.
fn align_matrix(cx: Cx) -> Div {
    let c = cx.c;
    let hs = handles(9);
    let column = move || cx.word(StyleKey::Direction).as_deref() == Some("column");
    let index = |w: Option<String>| CELLS.iter().position(|x| Some(*x) == w.as_deref()).unwrap_or(0);
    // The cell now: its row (vertical place) and column (horizontal place).
    let at = move || {
        let j = index(cx.word(StyleKey::Justify));
        let a = index(cx.word(StyleKey::Align));
        if column() { (j, a) } else { (a, j) }
    };
    let put = move |r: usize, k: usize| {
        let (j, a) = if gui::untrack(column) { (r, k) } else { (k, r) };
        cx.set(
            StyleKey::Justify,
            StyleValue::word(CELLS.get(j).copied().unwrap_or("start")),
        );
        cx.set(
            StyleKey::Align,
            StyleValue::word(CELLS.get(a).copied().unwrap_or("start")),
        );
    };
    let mut grid = div()
        .named("visual-style-panel-align")
        .role(Role::RadioGroup)
        .aria_label("Alignment")
        .display(Display::Grid)
        .grid_columns(gui::Tracks::repeat(3, gui::Track::Px(18.0)))
        .gap(2.0)
        .padding(4.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset);
    for r in 0..3_usize {
        for k in 0..3_usize {
            let i = Interaction::new();
            let hs = hs.clone();
            let me = r.saturating_mul(3).saturating_add(k);
            let on = move || at() == (r, k);
            let words = format!(
                "{} {}",
                ["top", "middle", "bottom"].get(r).copied().unwrap_or_default(),
                CELLS.get(k).copied().unwrap_or_default()
            );
            grid = grid.child(
                div()
                    .named("visual-style-panel-cell")
                    .interaction(i)
                    .role(Role::RadioButton)
                    .aria_label(words)
                    .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
                    .track_focus(hs.get(me).copied().unwrap_or_default())
                    .tab_stop(on)
                    .size(18.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .radius(3.0)
                    .cursor(Cursor::Pointer)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| put(r, k))
                    .on_key_down(move |ev| {
                        let (dr, dk): (isize, isize) = if ev.is(NamedKey::ArrowUp) {
                            (-1, 0)
                        } else if ev.is(NamedKey::ArrowDown) {
                            (1, 0)
                        } else if ev.is(NamedKey::ArrowLeft) {
                            (0, -1)
                        } else if ev.is(NamedKey::ArrowRight) {
                            (0, 1)
                        } else {
                            return false;
                        };
                        let nr = r.saturating_add_signed(dr).min(2);
                        let nk = k.saturating_add_signed(dk).min(2);
                        put(nr, nk);
                        if let Some(h) = hs.get(nr.saturating_mul(3).saturating_add(nk)) {
                            h.focus();
                        }
                        true
                    })
                    .child(
                        div()
                            .size(move || if on() { 8.0 } else { 3.0 })
                            .radius(2.0)
                            .background(move || Some(if on() { c.get().fg } else { c.get().fg_faint })),
                    ),
            );
        }
    }
    grid
}

/// Margin around padding around the size, each side a number you scrub or type.
fn box_model(cx: Cx) -> Div {
    let c = cx.c;
    let side = move |key: StyleKey| {
        let (min, max) = key.range();
        div().flex_shrink(0.0).child(
            NumberField::new("visual-style-panel-side", key.label(), "")
                .range(min, max)
                .width(44.0)
                .build(
                    c,
                    move || cx.number(key).or(Some(0.0)),
                    move |v| cx.set(key, StyleValue::Number(v.unwrap_or(0.0))),
                    move || cx.disabled(),
                ),
        )
    };
    let ring_of = move |title: &'static str, keys: [StyleKey; 4], inner: Div| {
        let [t, r, b, l] = keys;
        col(4.0)
            .align_items(Align::Center)
            .padding(6.0)
            .radius(move || c.get().radius.md)
            .border(1.0)
            .border_color(move || c.get().border_strong)
            .child(
                row(0.0)
                    .width(pct(100.0))
                    .child(
                        text(title)
                            .text_size(10.0)
                            .text_color(move || c.get().fg_subtle)
                            .flex_grow(1.0),
                    )
                    .child(row(0.0).child(side(t)))
                    .child(div().flex_grow(1.0)),
            )
            .child(row(4.0).child(side(l)).child(inner).child(side(r)))
            .child(side(b))
    };
    let size = row(0.0)
        .named("visual-style-panel-size")
        .justify_content(Justify::Center)
        .height(28.0)
        .padding_x(8.0)
        .radius(move || c.get().radius.sm)
        .border(1.0)
        .border_color(move || c.get().border)
        .font_family(move || c.mono())
        .text_color(move || c.get().fg_muted)
        .child(text_bound(move || {
            let w = cx
                .number(StyleKey::Width)
                .map_or_else(|| "auto".to_owned(), format_number);
            let h = cx
                .number(StyleKey::Height)
                .map_or_else(|| "auto".to_owned(), format_number);
            format!("{w} × {h}")
        }));
    let padding = ring_of(
        "Padding",
        [
            StyleKey::PaddingTop,
            StyleKey::PaddingRight,
            StyleKey::PaddingBottom,
            StyleKey::PaddingLeft,
        ],
        size,
    );
    ring_of(
        "Margin",
        [
            StyleKey::MarginTop,
            StyleKey::MarginRight,
            StyleKey::MarginBottom,
            StyleKey::MarginLeft,
        ],
        padding,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_keys_compare_the_edit_with_the_code() {
        let base = VisualStyle::default().px(StyleKey::Gap, 8.0).px(StyleKey::Radius, 10.0);
        let value = base.clone().px(StyleKey::Radius, 999.0).px(StyleKey::Opacity, 50.0);
        assert_eq!(changed_keys(&base, &value), [StyleKey::Radius, StyleKey::Opacity]);
        assert!(changed_keys(&base, &base).is_empty());
    }

    #[test]
    fn the_style_writes_as_css() {
        let s = VisualStyle::default()
            .with(StyleKey::Display, StyleValue::word("flex"))
            .px(StyleKey::Gap, 8.0)
            .px(StyleKey::Opacity, 50.0)
            .px(StyleKey::FontWeight, 600.0)
            .with(StyleKey::Fill, StyleValue::word("primary"))
            .with(StyleKey::Width, StyleValue::Auto);
        let colors = [PaletteColor::new("primary", "#a8471f")];
        assert_eq!(
            visual_style_to_css(&s, &colors),
            "display: flex; gap: 8px; width: auto; font-weight: 600; background-color: #a8471f; opacity: 0.5;"
        );
        assert!(visual_style_to_css(&s, &[]).contains("background-color: var(--primary);"));
    }
}
