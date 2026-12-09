//! Responsive sizes for a live preview: device presets, rotate, a typed width and height, and handles that resize
//! from the centre over a breakpoint ruler showing which breakpoint is active.
//!
//! The page is built at the real width and scaled down to fit, so it reflows as the app would; the percentage says
//! how far it is scaled. A scaled page is shown, not used: it takes no input (gui scales paint only).

use gui::component::once::{component, use_model};
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::style::Origin;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Calc, Callback, Computed, Div, DragPhase, Element, Interaction, NamedKey, Role, Signal, Toggled, ValueRange,
    div, text, text_bound,
};

use super::glyphs;
use super::parts::{Latest, NumberField, announcer, col, glyph, icon_button, row};
use crate::computer_use::Screen;
use crate::observability::parts::narrow;
use crate::read;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The ruler's height above the frame.
const RULER: f32 = 34.0;
/// Room kept around the frame in the stage, each side.
const PAD: f32 = 28.0;
/// The bezel's width around a handheld frame.
const BEZEL: f32 = 6.0;
/// Widths under this get a handheld bezel.
const HANDHELD: f32 = 1024.0;

/// A size in CSS pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DeviceSize {
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
}

impl DeviceSize {
    /// `width` by `height`.
    #[must_use]
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// What a preset is, for its glyph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    /// A desktop screen.
    #[default]
    Desktop,
    /// A laptop.
    Laptop,
    /// A tablet.
    Tablet,
    /// A phone.
    Phone,
}

/// A device size to pick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DevicePreset {
    /// Its id (`tablet`).
    pub id: String,
    /// Its label (`Tablet`).
    pub label: String,
    /// Its glyph.
    pub kind: DeviceKind,
    /// Its size upright.
    pub size: DeviceSize,
}

impl DevicePreset {
    /// A preset `id` labelled `label`, `width` by `height`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, kind: DeviceKind, width: f32, height: f32) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind,
            size: DeviceSize::new(width, height),
        }
    }

    /// The default presets: desktop 1440, laptop 1280, tablet 820 and phone 390.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::new("desktop", "Desktop", DeviceKind::Desktop, 1440.0, 900.0),
            Self::new("laptop", "Laptop", DeviceKind::Laptop, 1280.0, 800.0),
            Self::new("tablet", "Tablet", DeviceKind::Tablet, 820.0, 1180.0),
            Self::new("phone", "Phone", DeviceKind::Phone, 390.0, 844.0),
        ]
    }
}

/// A breakpoint on the ruler.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Breakpoint {
    /// Its name (`md`).
    pub name: String,
    /// The least width it applies at.
    pub width: f32,
}

impl Breakpoint {
    /// A breakpoint `name` from `width`.
    #[must_use]
    pub fn new(name: impl Into<String>, width: f32) -> Self {
        Self {
            name: name.into(),
            width,
        }
    }

    /// The Tailwind defaults: sm 640, md 768, lg 1024, xl 1280, 2xl 1536.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::new("sm", 640.0),
            Self::new("md", 768.0),
            Self::new("lg", 1024.0),
            Self::new("xl", 1280.0),
            Self::new("2xl", 1536.0),
        ]
    }
}

/// The widest breakpoint `width` reaches, if any.
#[must_use]
pub fn active_breakpoint(breakpoints: &[Breakpoint], width: f32) -> Option<&Breakpoint> {
    breakpoints
        .iter()
        .filter(|b| b.width <= width)
        .max_by(|a, b| a.width.total_cmp(&b.width))
}

/// The preset `size` is, upright or turned.
#[must_use]
pub fn matching_preset(presets: &[DevicePreset], size: DeviceSize) -> Option<&DevicePreset> {
    presets.iter().find(|p| {
        (p.size.width == size.width && p.size.height == size.height)
            || (p.size.width == size.height && p.size.height == size.width)
    })
}

/// The scale a `size` page is drawn at in a stage of `stage` (its width unknown when zero): at most 1, floored to a
/// percent.
#[must_use]
pub fn fit_scale(size: DeviceSize, stage: (f32, f32)) -> f32 {
    let by_h = (stage.1 - RULER - 2.0 * PAD) / size.height.max(1.0);
    let s = if stage.0 > 0.0 {
        by_h.min((stage.0 - 2.0 * PAD - 2.0 * BEZEL) / size.width.max(1.0))
    } else {
        by_h
    };
    ((s.min(1.0) * 100.0).floor() / 100.0).max(0.05)
}

/// The switcher's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DeviceSwitcherProps {
    /// The page.
    pub screen: Option<Screen>,
    /// The sizes to pick from.
    pub presets: Vec<DevicePreset>,
    /// The ruler's breakpoints.
    pub breakpoints: Vec<Breakpoint>,
    /// The least width. Default 320.
    pub min_width: f32,
    /// The most width. Default 1920.
    pub max_width: f32,
    /// The stage's height. Default 560.
    pub height: f32,
    /// Nothing can be changed (while the agent builds).
    pub disabled: bool,
    /// What the stage says with no page.
    pub empty_state: String,
    /// Hears a size the user sets, with the preset it matches.
    pub on_size_change: Option<Callback<(DeviceSize, Option<String>)>>,
}

impl Default for DeviceSwitcherProps {
    fn default() -> Self {
        Self {
            screen: None,
            presets: DevicePreset::defaults(),
            breakpoints: Breakpoint::defaults(),
            min_width: 320.0,
            max_width: 1920.0,
            height: 560.0,
            disabled: false,
            empty_state: "Nothing to preview yet. The first build shows here.".to_owned(),
            on_size_change: None,
        }
    }
}

impl DeviceSwitcherProps {
    setters!(
        presets: Vec<DevicePreset>,
        breakpoints: Vec<Breakpoint>,
        min_width: f32,
        max_width: f32,
        height: f32,
        disabled: bool,
        empty_state: String
    );

    /// Draw the page with `f`.
    #[must_use]
    pub fn screen(mut self, f: impl Fn() -> Element + 'static) -> Self {
        self.screen = Some(Screen::new(f));
        self
    }

    /// Draw the page with `screen` (keep one `Screen` across props changes to keep it mounted).
    #[must_use]
    pub fn screen_slot(mut self, screen: Screen) -> Self {
        self.screen = Some(screen);
        self
    }

    /// Hear a size the user sets, with the id of the preset it matches.
    #[must_use]
    pub fn on_size_change(mut self, f: impl Fn(DeviceSize, Option<String>) + 'static) -> Self {
        self.on_size_change = Some(Callback::new(move |(s, p)| f(s, p)));
        self
    }
}

/// A builder for the switcher.
#[must_use]
pub struct DeviceSwitcher {
    props: Value<DeviceSwitcherProps>,
    size: Bind<DeviceSize>,
}

/// The device switcher.
pub fn device_switcher<M>(props: impl IntoValue<DeviceSwitcherProps, M>) -> DeviceSwitcher {
    DeviceSwitcher {
        props: props.into_value(),
        size: Bind::default().with_default(DeviceSize::new(1440.0, 900.0)),
    }
}

impl DeviceSwitcher {
    bind_setters!(size: DeviceSize, size_model, size, default_size, on_size_value);
}

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<DeviceSwitcherProps>,
    latest: Latest<DeviceSwitcherProps>,
    size: gui::component::once::UseModel<DeviceSize>,
    scale: Computed<f32>,
    /// The stage's width as layout last measured it; none before the first layout.
    seen: Signal<Option<f32>>,
    /// A handle drag: where it started, the width then, the scale then, and whether it has claimed the press.
    drag: Signal<Option<(f32, f32, f32, bool)>>,
    said: Signal<Option<String>>,
}

impl Cx {
    fn now(self) -> DeviceSize {
        self.size.get().unwrap_or_default()
    }

    fn breakpoint_words(self, width: f32) -> String {
        self.data
            .with(|p| active_breakpoint(&p.breakpoints, width).map(|b| b.name.clone()))
            .unwrap_or_default()
    }

    /// Set a size the user chose: clamped, whole pixels, told to the app once with its preset.
    fn set(self, next: DeviceSize) {
        let (disabled, min, max) = self.latest.now(|p| (p.disabled, p.min_width, p.max_width));
        if disabled {
            return;
        }
        let next = DeviceSize::new(next.width.clamp(min, max).round(), next.height.max(1.0).round());
        if self.size.get_untracked() == Some(next) {
            return;
        }
        self.size.set(next);
        let preset = self
            .latest
            .now(|p| matching_preset(&p.presets, next).map(|x| x.id.clone()));
        if let Some(cb) = self.latest.now(|p| p.on_size_change.clone()) {
            cb.call((next, preset));
        }
    }

    fn set_width(self, width: f32) {
        let h = gui::untrack(|| self.now()).height;
        self.set(DeviceSize::new(width, h));
    }

    fn announce(self) {
        let s = gui::untrack(|| self.now());
        let bp = gui::untrack(|| self.breakpoint_words(s.width));
        let mut words = format!("{} by {}", s.width, s.height);
        if !bp.is_empty() {
            words.push_str(&format!(", {bp}"));
        }
        self.said.set(Some(words));
    }

    fn disabled(self) -> bool {
        self.data.with(|p| p.disabled)
    }
}

impl IntoElement for DeviceSwitcher {
    fn into_element(self) -> Element {
        let Self { props, size } = self;
        component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || read(&props));
            let size = use_model(size);
            let seen: Signal<Option<f32>> = Signal::new(None);
            let drag = Signal::new(None);
            let scale = Computed::new(move || {
                let s = size.get().unwrap_or_default();
                let h = data.with(|p| p.height);
                let w = seen.get().unwrap_or(0.0);
                // A drag keeps the scale it started at, so the handle stays under the pointer.
                drag.get()
                    .map_or_else(|| fit_scale(s, (w, h)), |d: (f32, f32, f32, bool)| d.2)
            });
            let cx = Cx {
                c,
                data,
                latest,
                size,
                scale,
                seen,
                drag,
                said: Signal::new(None),
            };
            col(0.0)
                .named("device-switcher")
                .min_width(0.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .text_size(13.0)
                .overflow(Overflow::Hidden)
                .child(toolbar(cx))
                .child(stage(cx))
                .child(announcer("device-switcher-live", move || cx.said.get()))
        })
        .into_element()
    }
}

fn kind_glyph(kind: DeviceKind) -> gui::Icon {
    match kind {
        DeviceKind::Desktop => glyphs::monitor(),
        DeviceKind::Laptop => glyphs::laptop(),
        DeviceKind::Tablet => glyphs::tablet(),
        DeviceKind::Phone => glyphs::smartphone(),
    }
}

fn toolbar(cx: Cx) -> Div {
    let c = cx.c;
    let off = move || cx.disabled();
    let (min, max) = gui::untrack(|| cx.data.with(|p| (f64::from(p.min_width), f64::from(p.max_width))));
    row(8.0)
        .named("device-switcher-toolbar")
        .height(50.0)
        .padding_x(10.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            row(2.0)
                .named("device-switcher-presets")
                .role(Role::RadioGroup)
                .aria_label("Device")
                .inert(off)
                .opacity(move || if off() { 0.5 } else { 1.0 })
                .child(each(
                    move || {
                        cx.data
                            .with(|p| p.presets.iter().map(|x| x.id.clone()).collect::<Vec<_>>())
                    },
                    Clone::clone,
                    move |item| preset_button(cx, item.key()),
                )),
        )
        .child(
            NumberField::new("device-switcher-width", "Width", "px")
                .lead("W")
                .range(min, max)
                .width(84.0)
                .build(
                    c,
                    move || Some(f64::from(cx.now().width)),
                    move |v| {
                        if let Some(v) = v {
                            cx.set_width(narrow(v));
                            cx.announce();
                        }
                    },
                    off,
                ),
        )
        .child(
            NumberField::new("device-switcher-height", "Height", "px")
                .lead("H")
                .range(1.0, 9999.0)
                .width(84.0)
                .build(
                    c,
                    move || Some(f64::from(cx.now().height)),
                    move |v| {
                        if let Some(v) = v {
                            let w = gui::untrack(|| cx.now()).width;
                            cx.set(DeviceSize::new(w, narrow(v)));
                            cx.announce();
                        }
                    },
                    off,
                ),
        )
        .child(
            icon_button(
                c,
                "device-switcher-rotate",
                || "Rotate".to_owned(),
                gui::Icon::RotateCw,
                move || {
                    let s = gui::untrack(|| cx.now());
                    cx.set(DeviceSize::new(s.height, s.width));
                    cx.announce();
                },
            )
            .unavailable(off),
        )
        .child(div().flex_grow(1.0))
        .child(
            text_bound(move || cx.breakpoint_words(cx.now().width))
                .named("device-switcher-breakpoint")
                .font_family(move || c.mono())
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            text_bound(move || format!("{} %", (cx.scale.get() * 100.0).round()))
                .named("device-switcher-scale")
                .aria_label(move || Some(format!("Shown at {}%", (cx.scale.get() * 100.0).round())))
                .text_size(12.0)
                .tabular_nums(true)
                .text_color(move || c.get().fg_muted),
        )
}

fn preset_button(cx: Cx, id: String) -> Div {
    let c = cx.c;
    let i = Interaction::new();
    let me = {
        let id = id.clone();
        Computed::new(move || {
            cx.data
                .with(|p| p.presets.iter().find(|x| x.id == id).cloned())
                .unwrap_or_default()
        })
    };
    let on = {
        Computed::new(move || {
            let s = cx.now();
            cx.data
                .with(|p| matching_preset(&p.presets, s).is_some_and(|x| x.id == id))
        })
    };
    row(6.0)
        .named("device-switcher-preset")
        .interaction(i)
        .role(Role::RadioButton)
        .focusable()
        .aria_label(move || me.with(|p| Some(format!("{}, {} by {}", p.label, p.size.width, p.size.height))))
        .aria_checked(move || Some(if on.get() { Toggled::True } else { Toggled::False }))
        .height(30.0)
        .padding_x(8.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || {
            if on.get() {
                c.get().border
            } else {
                gui::Color::TRANSPARENT
            }
        })
        .background(move || on.get().then(|| c.get().bg))
        .text_color(move || if on.get() { c.get().fg } else { c.get().fg_muted })
        .cursor(Cursor::Pointer)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            let p = gui::untrack(|| me.get());
            let now = gui::untrack(|| cx.now());
            // A turned device stays turned when another is picked.
            let turned = now.width > now.height && p.size.width < p.size.height;
            cx.set(if turned {
                DeviceSize::new(p.size.height, p.size.width)
            } else {
                p.size
            });
            cx.announce();
        })
        .child(dynamic_view(
            move || me.with(|p| p.kind),
            |k: &DeviceKind| glyph(kind_glyph(*k), 14.0),
        ))
        .child(text_bound(move || me.with(|p| p.label.clone())).font_weight(500))
}

fn stage(cx: Cx) -> Div {
    let c = cx.c;
    let s = move || cx.scale.get();
    let fw = move || cx.now().width * s();
    let fh = move || cx.now().height * s();
    let dragging = move || cx.drag.with(|d| d.is_some_and(|d| d.3));
    let bezel = move || !dragging() && cx.now().width < HANDHELD;
    col(0.0)
        .named("device-switcher-stage")
        .position(Position::Relative)
        .height(move || cx.data.with(|p| p.height))
        .align_items(Align::Center)
        .overflow(Overflow::Hidden)
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            if cx.seen.get_untracked() != Some(b.width) {
                cx.seen.set(Some(b.width));
            }
        })
        .child(ruler(cx))
        .child(
            row(0.0)
                .align_items(Align::Center)
                .child(handle(cx, -1.0))
                .child(
                    div()
                        .named("device-switcher-frame")
                        .position(Position::Relative)
                        .padding(move || if bezel() { BEZEL } else { 0.0 })
                        .radius(move || if bezel() { 28.0 } else { 6.0 })
                        .border(1.0)
                        .border_color(move || c.get().border_strong)
                        .background(move || Some(c.get().bg))
                        .overflow(Overflow::Hidden)
                        .child(dynamic_view(
                            move || cx.data.with(|p| p.screen.clone()),
                            move |sc: &Option<Screen>| match sc {
                                Some(sc) => page(cx, sc, fw, fh, s).into_element(),
                                None => div()
                                    .named("device-switcher-empty")
                                    .width(fw)
                                    .height(fh)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .justify_content(Justify::Center)
                                    .padding(16.0)
                                    .text_color(move || c.get().fg_muted)
                                    .child(
                                        text_bound(move || cx.data.with(|p| p.empty_state.clone()))
                                            .text_align(gui::TextAlign::Center),
                                    )
                                    .into_element(),
                            },
                        ))
                        .child(show(dragging, move || {
                            text_bound(move || {
                                let w = cx.now().width;
                                let bp = cx.breakpoint_words(w);
                                if bp.is_empty() {
                                    format!("{w} px")
                                } else {
                                    format!("{w} px · {bp}")
                                }
                            })
                            .named("device-switcher-chip")
                            .aria_hidden(true)
                            .position(Position::Absolute)
                            .top(10.0)
                            .left(Length::Fraction(0.5))
                            .translate_x(Calc::fraction(-0.5))
                            .padding_x(8.0)
                            .padding_y(3.0)
                            .radius(move || c.get().radius.sm)
                            .background(move || Some(c.get().fg))
                            .text_color(move || c.get().bg)
                            .text_size(12.0)
                            .font_family(move || c.mono())
                        })),
                )
                .child(handle(cx, 1.0)),
        )
}

fn page(
    cx: Cx,
    screen: &Screen,
    fw: impl Fn() -> f32 + Copy + 'static,
    fh: impl Fn() -> f32 + Copy + 'static,
    s: impl Fn() -> f32 + Copy + 'static,
) -> Div {
    div()
        .named("device-switcher-page")
        .pointer_focus_scope()
        .inert(move || cx.disabled())
        .position(Position::Relative)
        .width(fw)
        .height(fh)
        .overflow(Overflow::Hidden)
        .child(
            div()
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .width(move || cx.now().width)
                .height(move || cx.now().height)
                .origin(Origin::At([Calc::px(0.0), Calc::px(0.0)]))
                .scale(s)
                .child(screen.render()),
        )
}

/// A handle on the `side` (-1 left, 1 right): a separator whose value is the width, resizing from the centre.
fn handle(cx: Cx, side: f32) -> Div {
    let c = cx.c;
    let i = Interaction::new();
    let step = |shift: bool| if shift { 100.0 } else { 10.0 };
    div()
        .named("device-switcher-handle")
        .interaction(i)
        .role(Role::Splitter)
        .focusable()
        .aria_label(if side < 0.0 {
            "Width, left handle"
        } else {
            "Width, right handle"
        })
        .aria_value_range(move || {
            let w = cx.now().width;
            let (min, max) = cx.data.with(|p| (p.min_width, p.max_width));
            ValueRange::default()
                .now(Some(f64::from(w)))
                .min(f64::from(min))
                .max(f64::from(max))
                .text(Some(format!("{w} px")))
        })
        .inert(move || cx.disabled())
        .width(6.0)
        .height(40.0)
        .margin_x(10.0)
        .radius(3.0)
        .hit_slop(Edges::all(8.0))
        .cursor(Cursor::ResizeEastWest)
        .background(move || {
            let t = c.get();
            Some(if i.hovered() || cx.drag.with(Option::is_some) {
                t.fg_muted
            } else {
                t.border_strong
            })
        })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_key_down(move |ev| {
            let w = gui::untrack(|| cx.now()).width;
            let (min, max) = cx.latest.now(|p| (p.min_width, p.max_width));
            // The key toward the outside grows the frame, whichever side the handle is on.
            let out = if side > 0.0 {
                NamedKey::ArrowRight
            } else {
                NamedKey::ArrowLeft
            };
            let inn = if side > 0.0 {
                NamedKey::ArrowLeft
            } else {
                NamedKey::ArrowRight
            };
            let next = if ev.is(out) || ev.is(NamedKey::ArrowUp) {
                w + step(ev.modifiers.shift)
            } else if ev.is(inn) || ev.is(NamedKey::ArrowDown) {
                w - step(ev.modifiers.shift)
            } else if ev.is(NamedKey::Home) {
                min
            } else if ev.is(NamedKey::End) {
                max
            } else {
                return false;
            };
            cx.set_width(next);
            cx.announce();
            true
        })
        .on_drag(move |e| match e.phase {
            DragPhase::Start => {
                let w = gui::untrack(|| cx.now()).width;
                cx.drag.set(Some((e.x, w, gui::untrack(|| cx.scale.get()), false)));
            }
            DragPhase::Move => {
                let Some((sx, w0, s, claimed)) = cx.drag.get_untracked() else {
                    return;
                };
                let dx = e.x - sx;
                if !claimed {
                    if dx.abs() < ::primitives::carousel::CLICK_SLOP {
                        return;
                    }
                    gui::interact::claim_press();
                    cx.drag.set(Some((sx, w0, s, true)));
                }
                // Both edges move: the width grows by twice the pointer's travel, in page pixels.
                cx.set_width(w0 + side * 2.0 * dx / s.max(0.01));
            }
            DragPhase::End | DragPhase::Cancel => {
                let moved = cx.drag.get_untracked().is_some_and(|d| d.3);
                cx.drag.set(None);
                if moved {
                    cx.announce();
                }
            }
        })
}

/// Breakpoint marks either side of the centre at their scaled widths, each a button that jumps to it; the active
/// one is pressed.
fn ruler(cx: Cx) -> Div {
    let c = cx.c;
    row(0.0)
        .named("device-switcher-ruler")
        .role(Role::Group)
        .aria_label("Breakpoints")
        .height(RULER)
        .justify_content(Justify::Center)
        .child(
            // A zero-wide anchor at the centre; marks sit at ± half their scaled width.
            div().position(Position::Relative).width(0.0).height(RULER).child(each(
                move || {
                    cx.data
                        .with(|p| p.breakpoints.iter().map(|b| b.name.clone()).collect::<Vec<_>>())
                },
                Clone::clone,
                move |item| mark(cx, item.key()),
            )),
        )
        .inert(move || cx.disabled())
        .text_color(move || c.get().fg_muted)
}

fn mark(cx: Cx, name: String) -> Div {
    let c = cx.c;
    let i = Interaction::new();
    let bp = {
        let name = name.clone();
        Computed::new(move || {
            cx.data
                .with(|p| p.breakpoints.iter().find(|b| b.name == name).cloned())
                .unwrap_or_default()
        })
    };
    let active = {
        let name = name.clone();
        Computed::new(move || {
            let w = cx.now().width;
            cx.data
                .with(|p| active_breakpoint(&p.breakpoints, w).is_some_and(|b| b.name == name))
        })
    };
    let half = move || bp.with(|b| b.width) * cx.scale.get() / 2.0;
    div()
        .position(Position::Absolute)
        .left(0.0)
        .top(0.0)
        .child(
            div()
                .aria_hidden(true)
                .position(Position::Absolute)
                .top(6.0)
                .left(half)
                .width(2.0)
                .height(4.0)
                .background(move || {
                    Some(if active.get() {
                        c.get().fg
                    } else {
                        c.get().border_strong
                    })
                }),
        )
        .child(
            div()
                .aria_hidden(true)
                .position(Position::Absolute)
                .top(6.0)
                .left(move || -half() - 2.0)
                .width(2.0)
                .height(4.0)
                .background(move || {
                    Some(if active.get() {
                        c.get().fg
                    } else {
                        c.get().border_strong
                    })
                }),
        )
        .child(
            div()
                .named("device-switcher-mark")
                .interaction(i)
                .role(Role::Button)
                .focusable()
                .aria_label(move || bp.with(|b| Some(format!("{}, {} px", b.name, b.width))))
                .aria_pressed(move || Some(if active.get() { Toggled::True } else { Toggled::False }))
                .position(Position::Absolute)
                .top(12.0)
                .left(move || half() - 12.0)
                .width(24.0)
                .height(18.0)
                .radius(move || c.get().radius.sm)
                .display(Display::Flex)
                .justify_content(Justify::Center)
                .align_items(Align::Center)
                .cursor(Cursor::Pointer)
                .font_family(move || c.mono())
                .text_size(12.0)
                .font_weight(move || if active.get() { 600 } else { 400 })
                .text_color(move || if active.get() { c.get().fg } else { c.get().fg_muted })
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    let w = gui::untrack(|| bp.with(|b| b.width));
                    cx.set_width(w);
                    cx.announce();
                })
                .child(text(name)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_widest_reached_breakpoint_is_active() {
        let b = Breakpoint::defaults();
        assert_eq!(active_breakpoint(&b, 912.0).map(|x| x.name.as_str()), Some("md"));
        assert_eq!(active_breakpoint(&b, 390.0), None);
        assert_eq!(active_breakpoint(&b, 1024.0).map(|x| x.name.as_str()), Some("lg"));
    }

    #[test]
    fn a_turned_phone_is_still_the_phone() {
        let p = DevicePreset::defaults();
        assert_eq!(
            matching_preset(&p, DeviceSize::new(844.0, 390.0)).map(|x| x.id.as_str()),
            Some("phone")
        );
        assert_eq!(matching_preset(&p, DeviceSize::new(912.0, 700.0)), None);
    }

    #[test]
    fn fits_the_stage_and_never_enlarges() {
        assert!((fit_scale(DeviceSize::new(390.0, 844.0), (0.0, 560.0)) - 0.55).abs() < 0.001);
        assert!((fit_scale(DeviceSize::new(320.0, 200.0), (0.0, 560.0)) - 1.0).abs() < 0.001);
        let wide = fit_scale(DeviceSize::new(1440.0, 900.0), (900.0, 560.0));
        assert!(wide * 1440.0 <= 900.0 - 2.0 * PAD);
    }
}
