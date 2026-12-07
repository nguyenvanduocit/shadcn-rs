//! Edit a generated app's tokens and watch the preview follow as you drag: OKLCH sliders with tracks drawn in the
//! colour, lengths and fonts, presets, a WCAG contrast check that updates live, and Copy CSS.

use std::collections::BTreeMap;
use std::rc::Rc;

use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Calc, Color, Computed, Div, DragPhase, Element, Interaction, NamedKey, Role, Signal, Stop, StopColor,
    Toggled, ValueRange, div, text, text_bound,
};

use super::parts::{col, color_value, format_number, glyph, parse_oklch, row, swatch, text_button};
use crate::hooks::use_copy;
use crate::observability::parts::{fd, narrow as f32_of};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// Token values by CSS variable name (`--primary` to `oklch(0.52 0.135 42)`).
pub type ThemeValues = BTreeMap<String, String>;

/// What kind of value a token holds.
#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    /// An `oklch(L C H)` colour.
    Color,
    /// A length in `unit` between `min` and `max`, by `step`.
    Length {
        /// Least.
        min: f64,
        /// Most.
        max: f64,
        /// The step a key takes.
        step: f64,
        /// Its unit (`px`, `rem`).
        unit: String,
    },
    /// One of named fonts.
    Font {
        /// The choices.
        options: Vec<String>,
    },
}

/// A token the editor offers.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeTokenDef {
    /// Its CSS variable (`--primary`).
    pub name: String,
    /// Its label (`Primary`).
    pub label: String,
    /// What it holds.
    pub kind: TokenKind,
}

impl ThemeTokenDef {
    /// A colour token.
    #[must_use]
    pub fn color(name: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            kind: TokenKind::Color,
        }
    }

    /// A length token.
    #[must_use]
    pub fn length(
        name: impl Into<String>,
        label: impl Into<String>,
        min: f64,
        max: f64,
        step: f64,
        unit: &str,
    ) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            kind: TokenKind::Length {
                min,
                max,
                step,
                unit: unit.to_owned(),
            },
        }
    }

    /// A font token.
    #[must_use]
    pub fn font(name: impl Into<String>, label: impl Into<String>, options: &[&str]) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            kind: TokenKind::Font {
                options: options.iter().map(|s| (*s).to_owned()).collect(),
            },
        }
    }
}

/// A foreground and background pair to check against WCAG.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContrastPair {
    /// What it is (`Text on background`).
    pub label: String,
    /// The foreground token.
    pub foreground: String,
    /// The background token.
    pub background: String,
    /// Large text: AA at 3 instead of 4.5.
    pub large: bool,
}

impl ContrastPair {
    /// A pair `label`: `foreground` on `background`.
    #[must_use]
    pub fn new(label: impl Into<String>, foreground: impl Into<String>, background: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            foreground: foreground.into(),
            background: background.into(),
            large: false,
        }
    }

    /// Large text.
    #[must_use]
    pub const fn large(mut self, large: bool) -> Self {
        self.large = large;
        self
    }
}

/// Several tokens at once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThemePreset {
    /// Its name.
    pub name: String,
    /// Its values.
    pub values: ThemeValues,
}

impl ThemePreset {
    /// A preset `name` of `values`.
    #[must_use]
    pub fn new(name: impl Into<String>, values: &[(&str, &str)]) -> Self {
        Self {
            name: name.into(),
            values: values.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(),
        }
    }
}

/// `oklch(L C H)` written as the editor writes it.
#[must_use]
pub fn format_oklch(l: f64, c: f64, h: f64) -> String {
    format!(
        "oklch({} {} {})",
        format_fixed(l, 2),
        format_fixed(c, 3),
        format_fixed(h, 0)
    )
}

fn format_fixed(n: f64, places: usize) -> String {
    let s = format!("{n:.places$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

/// The `:root` block Copy CSS writes, a line per token.
#[must_use]
pub fn theme_tokens_to_css(values: &ThemeValues) -> String {
    let body: String = values.iter().map(|(k, v)| format!("  {k}: {v};\n")).collect();
    format!(":root {{\n{body}}}")
}

/// The WCAG ratio of two CSS colours, or none when either does not parse.
#[must_use]
pub fn contrast_ratio(foreground: &str, background: &str) -> Option<f32> {
    Some(color_value(foreground)?.contrast(color_value(background)?))
}

/// Whether `ratio` passes for normal or `large` text, and at which level: `Some("AAA")`, `Some("AA")` or none.
#[must_use]
pub fn wcag_level(ratio: f32, large: bool) -> Option<&'static str> {
    let (aa, aaa) = if large { (3.0, 4.5) } else { (4.5, 7.0) };
    if ratio >= aaa {
        Some("AAA")
    } else if ratio >= aa {
        Some("AA")
    } else {
        None
    }
}

/// The editor's props.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct ThemeTokenEditorProps {
    /// The tokens it offers.
    pub tokens: Vec<ThemeTokenDef>,
    /// The app's current tokens: a changed one gets a reset dot.
    pub base: ThemeValues,
    /// Pairs to check against WCAG.
    pub pairs: Vec<ContrastPair>,
    /// Presets that set several tokens at once.
    pub presets: Vec<ThemePreset>,
    /// The colour open at mount.
    pub default_open_token: Option<String>,
    /// Nothing can be changed.
    pub disabled: bool,
}

impl ThemeTokenEditorProps {
    setters!(
        tokens: Vec<ThemeTokenDef>,
        base: ThemeValues,
        pairs: Vec<ContrastPair>,
        presets: Vec<ThemePreset>,
        default_open_token: Option<String>,
        disabled: bool
    );
}

/// A builder for the editor.
#[must_use]
pub struct ThemeTokenEditor {
    props: Value<ThemeTokenEditorProps>,
    value: Bind<ThemeValues>,
}

/// The theme token editor.
pub fn theme_token_editor<M>(props: impl IntoValue<ThemeTokenEditorProps, M>) -> ThemeTokenEditor {
    ThemeTokenEditor {
        props: props.into_value(),
        value: Bind::default().with_default(ThemeValues::new()),
    }
}

impl ThemeTokenEditor {
    bind_setters!(value: ThemeValues, value_model, value, default_value, on_value_change);
}

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<ThemeTokenEditorProps>,
    value: gui::component::once::UseModel<ThemeValues>,
    open: Signal<Option<String>>,
}

impl Cx {
    /// A token's value now: the edit, else the app's.
    fn get(self, name: &str) -> Option<String> {
        self.value
            .with(|v| v.get(name).cloned())
            .flatten()
            .or_else(|| self.data.with(|p| p.base.get(name).cloned()))
    }

    fn all(self) -> ThemeValues {
        let mut out = self.data.with(|p| p.base.clone());
        out.extend(self.value.get().unwrap_or_default());
        out
    }

    fn set(self, name: &str, v: String) {
        if gui::untrack(|| self.data.with(|p| p.disabled)) {
            return;
        }
        let Some(mut next) = self.value.get_untracked() else {
            return;
        };
        if next.get(name) == Some(&v) {
            return;
        }
        next.insert(name.to_owned(), v);
        self.value.set(next);
    }

    fn reset(self, name: &str) {
        let Some(mut next) = self.value.get_untracked() else {
            return;
        };
        match gui::untrack(|| self.data.with(|p| p.base.get(name).cloned())) {
            Some(b) => next.insert(name.to_owned(), b),
            None => next.remove(name),
        };
        self.value.set(next);
    }

    fn changed(self, name: &str) -> bool {
        self.get(name) != self.data.with(|p| p.base.get(name).cloned())
    }

    fn lch(self, name: &str) -> (f64, f64, f64) {
        self.get(name)
            .and_then(|v| parse_oklch(&v))
            .map_or((0.5, 0.0, 0.0), |(l, c, h)| (f64::from(l), f64::from(c), f64::from(h)))
    }
}

impl IntoElement for ThemeTokenEditor {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || read(&props));
            let cx = Cx {
                c,
                data,
                value: use_model(value),
                open: Signal::new(gui::untrack(|| data.with(|p| p.default_open_token.clone()))),
            };
            let copier = use_copy();
            let names = move |want: fn(&TokenKind) -> bool| {
                data.with(|p| {
                    p.tokens
                        .iter()
                        .filter(|t| want(&t.kind))
                        .map(|t| t.name.clone())
                        .collect::<Vec<_>>()
                })
            };
            col(0.0)
                .named("theme-token-editor")
                .width(Length::Px(320.0))
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .text_size(12.0)
                .overflow(Overflow::Hidden)
                .child(
                    row(8.0)
                        .height(44.0)
                        .padding_x(12.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .child(text("Theme").font_weight(600).flex_grow(1.0))
                        .child(text_button(
                            c,
                            "theme-token-editor-copy",
                            move || if copier.copied() { "Copied" } else { "Copy CSS" }.to_owned(),
                            Some(gui::Icon::Copy),
                            false,
                            move || copier.copy(theme_tokens_to_css(&gui::untrack(|| cx.all()))),
                        )),
                )
                .child(
                    col(0.0)
                        .inert(move || data.with(|p| p.disabled))
                        .opacity(move || if data.with(|p| p.disabled) { 0.5 } else { 1.0 })
                        .child(show(move || data.with(|p| !p.presets.is_empty()), move || presets(cx)))
                        .child(
                            col(2.0)
                                .padding(12.0)
                                .child(text("Colors").font_weight(600).margin_bottom(4.0))
                                .child(each(
                                    move || names(|k| *k == TokenKind::Color),
                                    Clone::clone,
                                    move |item| color_token(cx, item.key()),
                                )),
                        )
                        .child(col(8.0).padding_x(12.0).padding_bottom(12.0).child(each(
                            move || names(|k| *k != TokenKind::Color),
                            Clone::clone,
                            move |item| other_token(cx, item.key()),
                        ))),
                )
                .child(show(move || data.with(|p| !p.pairs.is_empty()), move || contrast(cx)))
        })
        .into_element()
    }
}

fn presets(cx: Cx) -> Div {
    let c = cx.c;
    row(6.0)
        .named("theme-token-editor-presets")
        .role(Role::RadioGroup)
        .aria_label("Presets")
        .flex_wrap(true)
        .padding(12.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(each(
            move || {
                cx.data
                    .with(|p| p.presets.iter().map(|x| x.name.clone()).collect::<Vec<_>>())
            },
            Clone::clone,
            move |item| {
                let name = item.key();
                let preset = Computed::new(move || {
                    cx.data
                        .with(|p| p.presets.iter().find(|x| x.name == name).cloned())
                        .unwrap_or_default()
                });
                let on = move || {
                    preset.with(|p| {
                        !p.values.is_empty() && p.values.iter().all(|(k, v)| cx.get(k).as_deref() == Some(v.as_str()))
                    })
                };
                let i = Interaction::new();
                row(4.0)
                    .named("theme-token-editor-preset")
                    .interaction(i)
                    .role(Role::RadioButton)
                    .focusable()
                    .aria_label(move || Some(preset.with(|p| p.name.clone())))
                    .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
                    .height(28.0)
                    .padding_x(8.0)
                    .radius(move || c.get().radius.md)
                    .border(1.0)
                    .border_color(move || if on() { c.get().fg } else { c.get().border })
                    .cursor(Cursor::Pointer)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| {
                        let values = gui::untrack(|| preset.with(|p| p.values.clone()));
                        if gui::untrack(|| cx.data.with(|p| p.disabled)) {
                            return;
                        }
                        if let Some(mut next) = cx.value.get_untracked() {
                            next.extend(values);
                            cx.value.set(next);
                        }
                    })
                    .child(each(
                        move || {
                            preset.with(|p| {
                                p.values
                                    .values()
                                    .filter(|v| color_value(v).is_some())
                                    .take(3)
                                    .cloned()
                                    .collect::<Vec<_>>()
                            })
                        },
                        Clone::clone,
                        move |sw| swatch(c, move || color_value(&sw.key()), 10.0).radius(5.0),
                    ))
                    .child(text_bound(move || preset.with(|p| p.name.clone())).font_weight(500))
            },
        ))
}

fn label_of(cx: Cx, name: &str) -> String {
    cx.data
        .with(|p| p.tokens.iter().find(|t| t.name == name).map(|t| t.label.clone()))
        .unwrap_or_else(|| name.to_owned())
}

fn reset_dot(cx: Cx, name: String) -> gui::component::Show {
    let c = cx.c;
    let n2 = name.clone();
    show(
        move || cx.changed(&name),
        move || {
            let n3 = n2.clone();
            let n4 = n2.clone();
            div()
                .named("theme-token-editor-reset")
                .role(Role::Button)
                .focusable()
                .aria_label(move || Some(format!("Reset {}", label_of(cx, &n3))))
                .size(6.0)
                .radius(3.0)
                .hit_slop(Edges::all(9.0))
                .cursor(Cursor::Pointer)
                .background(move || Some(c.get().accent))
                .on_click(move |_| cx.reset(&n4))
        },
    )
}

fn color_token(cx: Cx, name: String) -> Div {
    let c = cx.c;
    let i = Interaction::new();
    let is_open = {
        let name = name.clone();
        Computed::new(move || cx.open.get().as_deref() == Some(name.as_str()))
    };
    let value = {
        let name = name.clone();
        Computed::new(move || cx.get(&name).unwrap_or_default())
    };
    let lch = {
        let name = name.clone();
        Computed::new(move || cx.lch(&name))
    };
    let (n_label, n_click, n_sl) = (name.clone(), name.clone(), name.clone());
    col(4.0)
        .named("theme-token-editor-color")
        .child(
            row(8.0)
                .named("theme-token-editor-color-row")
                .interaction(i)
                .role(Role::Button)
                .focusable()
                .aria_label(move || Some(format!("{}, {}", label_of(cx, &n_label), value.get())))
                .aria_expanded(move || Some(is_open.get()))
                .height(30.0)
                .padding_x(6.0)
                .radius(move || c.get().radius.sm)
                .cursor(Cursor::Pointer)
                .background(move || (is_open.get() || i.hovered()).then(|| c.get().fill_hover))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    let now = cx.open.get_untracked();
                    cx.open.set(if now.as_deref() == Some(n_click.as_str()) {
                        None
                    } else {
                        Some(n_click.clone())
                    });
                })
                .child(swatch(c, move || color_value(&value.get()), 18.0))
                .child(
                    text_bound({
                        let n = name.clone();
                        move || label_of(cx, &n)
                    })
                    .flex_grow(1.0),
                )
                .child(reset_dot(cx, name))
                .child(
                    text_bound(move || {
                        let (l, ch, h) = lch.get();
                        format!("{} {} {}", format_fixed(l, 2), format_fixed(ch, 3), format_fixed(h, 0))
                    })
                    .font_family(move || c.mono())
                    .text_size(11.0)
                    .text_color(move || c.get().fg_muted),
                )
                .child(
                    glyph(gui::Icon::ChevronDown, 12.0)
                        .text_color(move || c.get().fg_subtle)
                        .rotate(move || if is_open.get() { 180.0 } else { 0.0 })
                        .transition(Properties::TRANSFORM)
                        .duration_ms(motion::FAST * 1000.0),
                ),
        )
        .child(show(
            move || is_open.get(),
            move || {
                let n = n_sl.clone();
                let set = move |l: f64, ch: f64, h: f64| cx.set(&n, format_oklch(l, ch, h));
                let set_l = set.clone();
                let set_c = set.clone();
                col(6.0)
                    .padding_left(32.0)
                    .padding_y(4.0)
                    .child(slider(
                        c,
                        "L",
                        "Lightness",
                        (0.0, 1.0, 0.01),
                        move || lch.get().0,
                        move |v| {
                            let (_, ch, h) = gui::untrack(|| lch.get());
                            set_l(v, ch, h);
                        },
                        |v| format!("{} %", (v * 100.0).round()),
                        move || {
                            let (_, ch, h) = lch.get();
                            (0..=6)
                                .map(|k| Color::oklch(f32_of(f64::from(k) / 6.0), f32_of(ch), f32_of(h)))
                                .collect()
                        },
                    ))
                    .child(slider(
                        c,
                        "C",
                        "Chroma",
                        (0.0, 0.4, 0.001),
                        move || lch.get().1,
                        move |v| {
                            let (l, _, h) = gui::untrack(|| lch.get());
                            set_c(l, v, h);
                        },
                        |v| format_fixed(v, 3),
                        move || {
                            let (l, _, h) = lch.get();
                            (0..=6)
                                .map(|k| Color::oklch(f32_of(l), f32_of(f64::from(k) * 0.4 / 6.0), f32_of(h)))
                                .collect()
                        },
                    ))
                    .child(slider(
                        c,
                        "H",
                        "Hue",
                        (0.0, 360.0, 1.0),
                        move || lch.get().2,
                        move |v| {
                            let (l, ch, _) = gui::untrack(|| lch.get());
                            set(l, ch, v);
                        },
                        |v| format!("{}°", v.round()),
                        move || {
                            let (l, ch, _) = lch.get();
                            (0..=6)
                                .map(|k| Color::oklch(f32_of(l), f32_of(ch), f32_of(f64::from(k) * 60.0)))
                                .collect()
                        },
                    ))
                    .child(show(
                        move || {
                            let (l, ch, h) = lch.get();
                            !gui::color::Oklch::new(f32_of(l), f32_of(ch), f32_of(h)).in_srgb_gamut()
                        },
                        move || {
                            text("Outside sRGB: screens show the nearest color they can.")
                                .named("theme-token-editor-gamut")
                                .text_size(11.0)
                                .text_color(move || c.get().status.amber.fg)
                        },
                    ))
            },
        ))
}

/// A slider named `short` (L, C, H) read as `label`: arrows a step, Shift ten, PageUp and PageDown a tenth of the
/// range, Home and End the ends; a press or drag on the track sets it. Its track is drawn in `track()`'s colours.
#[expect(
    clippy::too_many_arguments,
    reason = "one slider, its parts spelled out where it is used"
)]
fn slider(
    c: ChatcnHandle,
    short: &'static str,
    label: &'static str,
    (min, max, step): (f64, f64, f64),
    value: impl Fn() -> f64 + Copy + 'static,
    set: impl Fn(f64) + Clone + 'static,
    words: fn(f64) -> String,
    track: impl Fn() -> Vec<Color> + 'static,
) -> Div {
    let i = Interaction::new();
    let clamp = move |v: f64| ((v.clamp(min, max) / step).round() * step).clamp(min, max);
    let frac = move || {
        if max > min {
            ((value() - min) / (max - min)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let set_key = set.clone();
    let set_drag = set;
    row(8.0)
        .child(
            text(short)
                .width(12.0)
                .font_family(move || c.mono())
                .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .named("theme-token-editor-slider")
                .interaction(i)
                .role(Role::Slider)
                .focusable()
                .aria_label(label)
                .aria_value_range(move || {
                    ValueRange::default()
                        .now(Some(value()))
                        .min(min)
                        .max(max)
                        .text(Some(words(value())))
                })
                .position(Position::Relative)
                .flex_grow(1.0)
                .height(10.0)
                .radius(5.0)
                .cursor(Cursor::Pointer)
                .background_image(move || {
                    let cols = track();
                    let n = cols.len().saturating_sub(1).max(1);
                    let stops: Vec<Stop> = cols
                        .into_iter()
                        .enumerate()
                        .map(|(k, col)| Stop {
                            color: StopColor::Color(col),
                            at: Calc::fraction(f32_of(fd(k) / fd(n))),
                        })
                        .collect();
                    gui::LinearGradient::new(90.0, stops.into())
                })
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_key_down(move |ev| {
                    let big = if ev.modifiers.shift { 10.0 } else { 1.0 };
                    let next = if ev.is(NamedKey::ArrowRight) || ev.is(NamedKey::ArrowUp) {
                        value() + step * big
                    } else if ev.is(NamedKey::ArrowLeft) || ev.is(NamedKey::ArrowDown) {
                        value() - step * big
                    } else if ev.is(NamedKey::PageUp) {
                        value() + (max - min) / 10.0
                    } else if ev.is(NamedKey::PageDown) {
                        value() - (max - min) / 10.0
                    } else if ev.is(NamedKey::Home) {
                        min
                    } else if ev.is(NamedKey::End) {
                        max
                    } else {
                        return false;
                    };
                    set_key(clamp(next));
                    true
                })
                .on_drag(move |e| {
                    if matches!(e.phase, DragPhase::Start | DragPhase::Move) && e.bounds.width > 0.0 {
                        let f = f64::from(((e.x - e.bounds.x) / e.bounds.width).clamp(0.0, 1.0));
                        set_drag(clamp(min + f * (max - min)));
                    }
                })
                .child(
                    div()
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .top(-3.0)
                        .left(move || pct(f32_of(frac() * 100.0)))
                        .margin_left(-8.0)
                        .size(16.0)
                        .radius(8.0)
                        .border(2.0)
                        .border_color(move || c.get().fg)
                        .background(move || Some(c.get().bg)),
                ),
        )
        .child(
            text_bound(move || words(value()))
                .width(48.0)
                .text_align(gui::TextAlign::End)
                .font_family(move || c.mono())
                .text_size(11.0)
                .text_color(move || c.get().fg_muted),
        )
}

fn other_token(cx: Cx, name: String) -> Div {
    let c = cx.c;
    let def = {
        let name = name.clone();
        Computed::new(move || cx.data.with(|p| p.tokens.iter().find(|t| t.name == name).cloned()))
    };
    let body: Div = match gui::untrack(|| def.get()).map(|d| d.kind) {
        Some(TokenKind::Length { min, max, step, unit }) => {
            let n = name.clone();
            let unit2 = unit.clone();
            let value = Computed::new(move || {
                cx.get(&n)
                    .and_then(|v| v.trim_end_matches(unit2.as_str()).trim().parse::<f64>().ok())
                    .unwrap_or(min)
            });
            let n2 = name.clone();
            let set = move |v: f64| cx.set(&n2, format!("{}{unit}", format_number(v)));
            slider(
                c,
                "",
                "Value",
                (min, max, step),
                move || value.get(),
                set,
                format_number,
                Vec::new,
            )
        }
        Some(TokenKind::Font { options }) => {
            let n = Rc::new(name.clone());
            row(2.0)
                .named("theme-token-editor-fonts")
                .role(Role::RadioGroup)
                .aria_label("Font")
                .padding(2.0)
                .radius(move || c.get().radius.md)
                .background(move || c.get().inset)
                .children(options.into_iter().map(move |o| {
                    let i = Interaction::new();
                    let (n, n2) = (n.clone(), n.clone());
                    let (o2, o3) = (o.clone(), o.clone());
                    let on = move || cx.get(&n).as_deref() == Some(o2.as_str());
                    let on2 = on.clone();
                    let on3 = on.clone();
                    div()
                        .named("theme-token-editor-font")
                        .interaction(i)
                        .role(Role::RadioButton)
                        .focusable()
                        .aria_label(o.clone())
                        .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
                        .height(24.0)
                        .padding_x(10.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .radius(move || c.get().radius.sm)
                        .cursor(Cursor::Pointer)
                        .font_family(move || match o3.to_ascii_lowercase().as_str() {
                            "mono" => c.mono(),
                            "serif" => gui::FontFamily::new(&[], gui::GenericFamily::Serif),
                            _ => gui::FontFamily::INTER,
                        })
                        .background(move || on2().then(|| c.get().card))
                        .text_color(move || if on3() { c.get().fg } else { c.get().fg_muted })
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click({
                            let o = o.clone();
                            move |_| cx.set(&n2, o.clone())
                        })
                        .child(text(o))
                }))
        }
        _ => div(),
    };
    row(8.0)
        .named("theme-token-editor-token")
        .child(
            row(4.0)
                .width(72.0)
                .child(
                    text_bound({
                        let n = name.clone();
                        move || label_of(cx, &n)
                    })
                    .text_color(move || c.get().fg_muted),
                )
                .child(reset_dot(cx, name)),
        )
        .child(div().flex_grow(1.0).child(body))
}

fn contrast(cx: Cx) -> Div {
    let c = cx.c;
    col(6.0)
        .named("theme-token-editor-contrast")
        .padding(12.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(text("Contrast").font_weight(600))
        .child(each(
            move || cx.data.with(|p| p.pairs.clone()),
            |p| p.label.clone(),
            move |item| {
                let pair = move || item.with_item(Clone::clone);
                let ratio = Computed::new(move || {
                    let p = pair();
                    contrast_ratio(
                        &cx.get(&p.foreground).unwrap_or_default(),
                        &cx.get(&p.background).unwrap_or_default(),
                    )
                });
                let level = move || ratio.get().and_then(|r| wcag_level(r, item.with_item(|p| p.large)));
                let needs = move || if item.with_item(|p| p.large) { "3" } else { "4.5" };
                row(8.0)
                    .named("theme-token-editor-pair")
                    .role(Role::Group)
                    .aria_label(move || {
                        Some(match (ratio.get(), level()) {
                            (Some(r), Some(l)) => format!(
                                "{}: {} to 1, passes {l}",
                                item.with_item(|p| p.label.clone()),
                                format_fixed(f64::from(r), 1)
                            ),
                            (Some(r), None) => format!(
                                "{}: {} to 1, fails, needs {}",
                                item.with_item(|p| p.label.clone()),
                                format_fixed(f64::from(r), 1),
                                needs()
                            ),
                            (None, _) => format!("{}: unknown", item.with_item(|p| p.label.clone())),
                        })
                    })
                    .child(
                        div()
                            .aria_hidden(true)
                            .size(24.0)
                            .radius(4.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .font_weight(600)
                            .background(move || color_value(&cx.get(&pair().background).unwrap_or_default()))
                            .text_color(move || {
                                color_value(&cx.get(&pair().foreground).unwrap_or_default()).unwrap_or(c.get().fg)
                            })
                            .child(text("Aa")),
                    )
                    .child(text_bound(move || item.with_item(|p| p.label.clone())).flex_grow(1.0))
                    .child(
                        text_bound(move || {
                            ratio
                                .get()
                                .map_or_else(|| "?".to_owned(), |r| format_fixed(f64::from(r), 1))
                        })
                        .font_family(move || c.mono())
                        .tabular_nums(true),
                    )
                    .child(
                        row(3.0)
                            .named("theme-token-editor-verdict")
                            .aria_hidden(true)
                            .text_size(11.0)
                            .text_color(move || {
                                if level().is_some() {
                                    c.get().status.green.fg
                                } else {
                                    c.get().status.red.fg
                                }
                            })
                            .child(gui::component::dynamic_view(
                                move || level().is_some(),
                                |pass: &bool| glyph(if *pass { gui::Icon::Check } else { gui::Icon::CircleX }, 11.0),
                            ))
                            .child(text_bound(move || match level() {
                                Some(l) => l.to_owned(),
                                None => format!("Needs {}", needs()),
                            })),
                    )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklch_writes_short_and_parses_back() {
        let s = format_oklch(0.52, 0.135, 42.0);
        assert_eq!(s, "oklch(0.52 0.135 42)");
        assert_eq!(parse_oklch(&s), Some((0.52, 0.135, 42.0)));
    }

    #[test]
    fn contrast_follows_wcag() {
        let r = contrast_ratio("#000", "#fff").unwrap_or(0.0);
        assert!((r - 21.0).abs() < 0.01);
        assert_eq!(wcag_level(4.6, false), Some("AA"));
        assert_eq!(wcag_level(4.0, false), None);
        assert_eq!(wcag_level(3.1, true), Some("AA"));
        assert_eq!(
            contrast_ratio("teal", "#fff"),
            None,
            "an unknown colour is unknown, not a pass"
        );
    }

    #[test]
    fn css_is_one_root_block() {
        let mut v = ThemeValues::new();
        v.insert("--radius".to_owned(), "10px".to_owned());
        v.insert("--primary".to_owned(), "oklch(0.52 0.135 42)".to_owned());
        assert_eq!(
            theme_tokens_to_css(&v),
            ":root {\n  --primary: oklch(0.52 0.135 42);\n  --radius: 10px;\n}"
        );
    }
}
