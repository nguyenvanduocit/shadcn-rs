//! An ANSI keyboard illustration with physical key feedback and timed typing.
use super::plain_screen::{
    FrameOptions, FrameScriptOptions, FrameStep, FrameWidth, col, frame_viewport, row, unit, use_frame_script,
};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Role, Signal, div, text};
use std::time::Duration;

/// Cap material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardVariant {
    /// Dark keycaps.
    #[default]
    Dark,
    /// Pale keycaps.
    Light,
}
/// Case view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardView {
    /// Straight overhead.
    #[default]
    Flat,
    /// Slanted case.
    Angled,
}
/// Modifier legends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardModifiers {
    /// Command and Option.
    #[default]
    Mac,
    /// Windows and Alt.
    Pc,
}
/// Function row presentation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardFunctionRow {
    /// Full height.
    #[default]
    Full,
    /// Half height.
    Half,
    /// Omitted.
    None,
}
/// Configuration for Keyboard.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct KeyboardProps {
    /// The width.
    pub width: f32,
    /// The variant.
    pub variant: KeyboardVariant,
    /// The view.
    pub view: KeyboardView,
    /// The modifiers.
    pub modifiers: KeyboardModifiers,
    /// The fn row.
    pub fn_row: KeyboardFunctionRow,
    /// The pressed.
    pub pressed: Vec<String>,
    /// The highlight.
    pub highlight: Vec<String>,
    /// The listen.
    pub listen: bool,
    /// The backlight.
    pub backlight: f32,
    /// The on key press.
    pub on_key_press: Option<Callback<String>>,
    /// The label.
    pub label: String,
}
impl Default for KeyboardProps {
    fn default() -> Self {
        Self {
            width: 640.0,
            variant: Default::default(),
            view: Default::default(),
            modifiers: Default::default(),
            fn_row: Default::default(),
            pressed: Default::default(),
            highlight: Default::default(),
            listen: Default::default(),
            backlight: Default::default(),
            on_key_press: Default::default(),
            label: "Keyboard".into(),
        }
    }
}
impl KeyboardProps {
    setters!(width: f32, variant: KeyboardVariant, view: KeyboardView, modifiers: KeyboardModifiers, fn_row: KeyboardFunctionRow, pressed: Vec<String>, highlight: Vec<String>, listen: bool, backlight: f32, on_key_press: Option<Callback<String>>, label: String);
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Cap {
    code: String,
    legend: String,
    shifted: String,
    units: u16,
}
fn cap(code: &str, label: &str, shifted: &str, units: u16) -> Cap {
    Cap {
        code: code.into(),
        legend: label.into(),
        shifted: shifted.into(),
        units,
    }
}
fn letters(keys: &str) -> Vec<Cap> {
    keys.chars()
        .map(|c| cap(&format!("Key{c}"), &c.to_string(), "", 4))
        .collect()
}
fn ansi(mods: KeyboardModifiers) -> Vec<Vec<Cap>> {
    let (meta, alt) = if mods == KeyboardModifiers::Mac {
        ("⌘", "⌥")
    } else {
        ("⊞", "Alt")
    };
    let mut numbers = vec![cap("Backquote", "`", "~", 4)];
    for (n, s) in "1234567890".chars().zip("!@#$%^&*()".chars()) {
        numbers.push(cap(&format!("Digit{n}"), &n.to_string(), &s.to_string(), 4));
    }
    numbers.extend([
        cap("Minus", "-", "_", 4),
        cap("Equal", "=", "+", 4),
        cap("Backspace", "delete", "", 8),
    ]);
    let mut top = vec![cap("Tab", "tab", "", 6)];
    top.extend(letters("QWERTYUIOP"));
    top.extend([
        cap("BracketLeft", "[", "{", 4),
        cap("BracketRight", "]", "}", 4),
        cap("Backslash", "\\", "|", 6),
    ]);
    let mut middle = vec![cap("CapsLock", "caps", "", 7)];
    middle.extend(letters("ASDFGHJKL"));
    middle.extend([
        cap("Semicolon", ";", ":", 4),
        cap("Quote", "'", "\"", 4),
        cap("Enter", "return", "", 9),
    ]);
    let mut lower = vec![cap("ShiftLeft", "shift", "", 9)];
    lower.extend(letters("ZXCVBNM"));
    lower.extend([
        cap("Comma", ",", "<", 4),
        cap("Period", ".", ">", 4),
        cap("Slash", "/", "?", 4),
        cap("ShiftRight", "shift", "", 11),
    ]);
    let bottom = vec![
        cap("ControlLeft", "ctrl", "", 6),
        cap("AltLeft", alt, "", 6),
        cap("MetaLeft", meta, "", 6),
        cap("Space", "", "", 24),
        cap("MetaRight", meta, "", 6),
        cap("AltRight", alt, "", 6),
        cap("ArrowLeft", "←", "", 4),
        cap("ArrowDown", "↓", "", 4),
        cap("ArrowRight", "→", "", 4),
    ];
    vec![numbers, top, middle, lower, bottom]
}

/// Provide logical key handling for cap.
pub(super) fn logical_key(ev: &gui::KeyEvent) -> Option<String> {
    for (key, code) in [
        (gui::NamedKey::Enter, "Enter"),
        (gui::NamedKey::Space, "Space"),
        (gui::NamedKey::Backspace, "Backspace"),
        (gui::NamedKey::Escape, "Escape"),
        (gui::NamedKey::ArrowLeft, "ArrowLeft"),
        (gui::NamedKey::ArrowRight, "ArrowRight"),
        (gui::NamedKey::ArrowUp, "ArrowUp"),
        (gui::NamedKey::ArrowDown, "ArrowDown"),
    ] {
        if ev.is(key) {
            return Some(code.into());
        }
    }
    ev.text.as_ref().and_then(|s| s.chars().next()).and_then(code_for)
}
fn code_for(c: char) -> Option<String> {
    if c.is_ascii_alphabetic() {
        return Some(format!("Key{}", c.to_ascii_uppercase()));
    }
    if c.is_ascii_digit() {
        return Some(format!("Digit{c}"));
    }
    Some(
        match c {
            ' ' => "Space",
            '\n' => "Enter",
            '.' => "Period",
            ',' => "Comma",
            '-' => "Minus",
            ';' => "Semicolon",
            '/' => "Slash",
            _ => return None,
        }
        .into(),
    )
}
fn caps(
    layout: Vec<Cap>,
    height: f32,
    data: Computed<KeyboardProps>,
    latest: crate::agents::parts::Latest<KeyboardProps>,
    physical: Signal<Option<String>>,
) -> Div {
    let c = use_chatcn();
    row(4.0).children(layout.into_iter().map(|cap| {
        let shown = cap.code.clone();
        let hot = cap.code.clone();
        let pressed =
            Computed::new(move || physical.with(|p| p.as_ref() == Some(&shown)) || data.with(|p| p.pressed.contains(&shown)));
        let down = move || pressed.get();
        let accent = move || data.with(|p| p.highlight.contains(&hot));
        col(3.0)
            .named("keyboard-cap")
            .aria_hidden(true)
            .position(Position::Relative)
            .width(f32::from(cap.units) * 9.0)
            .height(height)
            .justify_content(Justify::Center)
            .align_items(Align::Center)
            .radius(5.0)
            .border(1.0)
            .border_color(move || c.get().border_strong)
            .background(move || {
                if down() {
                    c.get().accent
                } else if data.with(|p| p.variant == KeyboardVariant::Light) {
                    c.get().surface
                } else {
                    c.get().inset
                }
            })
            .text_color(move || if down() { c.get().accent_fg } else { c.get().fg })
            .ring(move || accent().then(|| Ring::new(2.0, c.get().accent)))
            .translate_y(move || Calc::px(if down() && !crate::motion::reduced() { 2.0 } else { 0.0 }))
            .transition(Properties::TRANSFORM)
            .duration_ms(move || if down() { 100.0 } else { 160.0 })
            .on_click(move |_| {
                if let Some(cb) = latest.now(|p| p.on_key_press.clone()) {
                    cb.call(cap.code.clone());
                }
            })
            .child(text(cap.shifted).text_size(10.0))
            .child(
                text(cap.legend)
                    .text_size(12.0)
                    .opacity(move || 0.7 + unit(data.with(|p| p.backlight)) * 0.3),
            )
    }))
}
/// Draw the keyboard. Its keys are a picture and do not add tab stops.
pub fn keyboard<M>(props: impl IntoValue<KeyboardProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let physical = Signal::new(None::<String>);
        let c = use_chatcn();
        frame_viewport(
            move || {
                let mut frame = FrameOptions::desktop(610.0, 320.0);
                frame.width = FrameWidth::Pixels(data.with(|p| p.width));
                frame
            },
            col(5.0)
                .named("keyboard")
                .direction(Direction::Ltr)
                .role(Role::Image)
                .aria_label(move || {
                    Some(data.with(|p| {
                        if p.highlight.is_empty() {
                            p.label.clone()
                        } else {
                            format!("{}: {}", p.label, p.highlight.join(" + "))
                        }
                    }))
                })
                .padding(12.0)
                .height(pct(100.0))
                .background(move || c.get().fill_active)
                .on_key_down(move |ev| {
                    if data.with(|p| p.listen) {
                        physical.set(logical_key(ev));
                    }
                    false
                })
                .on_key_up(move |_| {
                    physical.set(None);
                    false
                })
                .child(gui::component::dynamic_view(
                    move || data.with(|p| p.fn_row),
                    move |kind| {
                        if *kind == KeyboardFunctionRow::None {
                            return Element::Empty;
                        }
                        let mut f = vec![cap("Escape", "esc", "", 4)];
                        f.extend((1..=12).map(|n| cap(&format!("F{n}"), &format!("F{n}"), "", 4)));
                        caps(
                            f,
                            if *kind == KeyboardFunctionRow::Half { 22.0 } else { 37.0 },
                            data,
                            latest,
                            physical,
                        )
                        .into_element()
                    },
                ))
                .child(gui::component::dynamic_view(
                    move || data.with(|p| p.modifiers),
                    move |mods| {
                        col(5.0).children(ansi(*mods).into_iter().map(|r| caps(r, 40.0, data, latest, physical)))
                    },
                ))
                .child(
                    div()
                        .height(move || {
                            if data.with(|p| p.view == KeyboardView::Angled) {
                                13.0
                            } else {
                                4.0
                            }
                        })
                        .background(move || c.get().border_strong),
                ),
        )
    })
    .into_element()
}
/// The current typed line and pressed physical keys.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TypeAlongState {
    /// Text typed so far.
    pub typed: String,
    /// Physical codes currently pressed.
    pub pressed: Vec<String>,
    /// Whether all characters have arrived.
    pub done: bool,
}
/// Type a line with a stable rhythm and Shift for uppercase letters.
pub fn use_type_along(
    text: String,
    cps: f32,
    start_delay: Duration,
    play: FrameScriptOptions,
    paused: impl Fn() -> bool + 'static,
) -> Signal<TypeAlongState> {
    let mut steps = Vec::new();
    let cps = if cps.is_finite() { cps.clamp(1.0, 90.0) } else { 11.0 };
    let base = 1.0 / cps;
    let chars = text.chars().count();
    if crate::motion::reduced() || chars == 0 {
        return Signal::new(TypeAlongState {
            typed: text,
            pressed: Vec::new(),
            done: true,
        });
    }
    for (i, ch) in text.chars().enumerate() {
        let mut pressed = code_for(ch).into_iter().collect::<Vec<_>>();
        if ch.is_uppercase() {
            pressed.push("ShiftLeft".into());
        }
        let drift = f32::from(u16::try_from(i.wrapping_mul(47) % 101).unwrap_or(50)) / 100.0;
        let wait = if i == 0 {
            start_delay
        } else {
            Duration::from_secs_f32(base * (0.24 + drift * 0.4))
        };
        steps.push(FrameStep {
            wait,
            set: gui::Derive::new(move |mut s: TypeAlongState| {
                s.pressed = pressed.clone();
                s
            }),
        });
        steps.push(FrameStep {
            wait: Duration::from_secs_f32(base * (if ",.;\n".contains(ch) { 1.0 } else { 0.51 })),
            set: gui::Derive::new(move |mut s: TypeAlongState| {
                s.typed.push(ch);
                s.pressed.clear();
                s.done = i.saturating_add(1) == chars;
                s
            }),
        });
    }
    use_frame_script(TypeAlongState::default(), steps, play, paused)
}
