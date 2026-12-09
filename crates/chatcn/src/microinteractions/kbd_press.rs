//! Kbd press interaction.

use super::run_check::row;
use gui::component::once;
use gui::component::{dynamic_view, each};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Key, KeyEvent, NamedKey, Role, Signal, div, text_bound};

fn key_name(key: &str, symbol: bool) -> String {
    match (key.to_ascii_lowercase().as_str(), symbol) {
        ("mod", true) if cfg!(target_os = "macos") => "⌘".into(),
        ("mod", _) => {
            if cfg!(target_os = "macos") {
                "Command".into()
            } else {
                "Ctrl".into()
            }
        }
        ("shift", true) => "⇧".into(),
        ("alt", true) if cfg!(target_os = "macos") => "⌥".into(),
        ("escape", true) => "Esc".into(),
        ("enter", true) => "↵".into(),
        ("arrowleft", true) => "←".into(),
        ("arrowright", true) => "→".into(),
        ("arrowup", true) => "↑".into(),
        ("arrowdown", true) => "↓".into(),
        ("shift", false) => "Shift".into(),
        ("alt", _) => "Alt".into(),
        ("escape", false) => "Escape".into(),
        ("enter", false) => "Enter".into(),
        ("arrowleft", false) => "Left Arrow".into(),
        ("arrowright", false) => "Right Arrow".into(),
        ("arrowup", false) => "Up Arrow".into(),
        ("arrowdown", false) => "Down Arrow".into(),
        _ => key.to_uppercase(),
    }
}

/// Match an exact shortcut. A host can use this in an ancestor key handler for window-wide focus scope.
pub fn kbd_press_matches(keys: &[String], event: &KeyEvent) -> bool {
    if event.repeat {
        return false;
    }
    let Some((key, modifiers)) = keys.split_last() else {
        return false;
    };
    let has = |name: &str| modifiers.iter().any(|m| m.eq_ignore_ascii_case(name));
    let mac = cfg!(target_os = "macos");
    if event.modifiers.shift != has("shift")
        || event.modifiers.alt != has("alt")
        || event.modifiers.command != (has("command") || (mac && has("mod")))
        || event.modifiers.control != (has("ctrl") || has("control") || (!mac && has("mod")))
    {
        return false;
    }
    match &event.key {
        Key::Character(ch) => ch.eq_ignore_ascii_case(key),
        Key::Named(named) => match named {
            NamedKey::Enter => key.eq_ignore_ascii_case("enter"),
            NamedKey::Escape => key.eq_ignore_ascii_case("escape"),
            NamedKey::Tab => key.eq_ignore_ascii_case("tab"),
            NamedKey::Space => key.eq_ignore_ascii_case("space"),
            NamedKey::ArrowLeft => key.eq_ignore_ascii_case("arrowleft"),
            NamedKey::ArrowRight => key.eq_ignore_ascii_case("arrowright"),
            NamedKey::ArrowUp => key.eq_ignore_ascii_case("arrowup"),
            NamedKey::ArrowDown => key.eq_ignore_ascii_case("arrowdown"),
            _ => false,
        },
        _ => false,
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct KbdPressProps {
    /// keys setting.
    pub keys: Vec<String>,
    /// listen setting.
    pub listen: bool,
    /// on trigger setting.
    pub on_trigger: Option<gui::Callback<KeyEvent, bool>>,
    /// press setting.
    pub press: u64,
}
impl Default for KbdPressProps {
    fn default() -> Self {
        Self {
            keys: vec!["mod".into(), "k".into()],
            listen: Default::default(),
            on_trigger: None,
            press: Default::default(),
        }
    }
}
impl KbdPressProps {
    setters!(keys: Vec<String>, listen: bool, press: u64);
    /// Install the on trigger callback.
    #[must_use]
    pub fn on_trigger(mut self, f: impl Fn(KeyEvent) -> bool + 'static) -> Self {
        self.on_trigger = Some(gui::Callback::new(f));
        self
    }
}

/// Build the kbd press.
pub fn kbd_press<M>(props: impl IntoValue<KbdPressProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let generation = Signal::new(0_u64);
        let _watch = gui::watch(
            move || p.with(|p| p.press),
            move |_, _| generation.update(|n| *n = n.wrapping_add(1)),
        );
        let spoken = move || p.with(|p| p.keys.iter().map(|s| key_name(s, false)).collect::<Vec<_>>().join(" "));
        let root = row()
            .named("kbd-press")
            .role(Role::Image)
            .aria_label(spoken)
            .on_key_down(move |e| {
                let matches = source.now(|p| p.listen && kbd_press_matches(&p.keys, e));
                if !matches {
                    return false;
                }
                generation.update(|n| *n = n.wrapping_add(1));
                source
                    .now(|p| p.on_trigger.clone())
                    .and_then(|f| f.call(e.clone()))
                    .unwrap_or(false)
            });
        let root = root.focusable().tab_stop(move || p.with(|p| p.listen));
        root.child(each(
            move || (0..p.with(|p| p.keys.len())).collect::<Vec<_>>(),
            |i| *i,
            move |item| {
                let i = item.key();
                dynamic_view(
                    move || (generation.get(), crate::motion::reduced()),
                    move |(count, reduced)| {
                        let cap = div()
                            .named("kbd-press-key")
                            .aria_hidden(true)
                            .background(move || c.get().fill)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .border_bottom(2.0)
                            .radius(move || c.get().radius.sm)
                            .padding_x(6.0)
                            .padding_y(2.0)
                            .child(
                                text_bound(move || {
                                    p.with(|p| p.keys.get(i).map_or_else(String::new, |s| key_name(s, true)))
                                })
                                .text_size(12.0),
                            );
                        if *count == 0 {
                            return cap;
                        }
                        let delay = f32::from(u16::try_from(i.min(16)).unwrap_or_default()) * 0.03;
                        let down = if *reduced {
                            Pose::default().opacity(Some(0.62))
                        } else {
                            Pose::default().translate_y(Some(Calc::px(2.0)))
                        };
                        cap.animation(
                            gui::Animation::new(
                                vec![
                                    Keyframe::new(
                                        0.0,
                                        Pose::default().opacity(Some(1.0)).translate_y(Some(Calc::px(0.0))),
                                    ),
                                    Keyframe::new(0.25, down),
                                    Keyframe::new(0.7, down),
                                ],
                                0.16 + (0.08 - delay).max(0.0),
                                crate::motion::EASE_OUT,
                            )
                            .delay(delay),
                        )
                    },
                )
            },
        ))
        .into_element()
    })
    .into_element()
}
