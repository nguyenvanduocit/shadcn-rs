//! Inline chip: an atomic token inside text (a mention, a file, a link, a command, a prompt variable). It is 20 px
//! tall, so in a 24 px line it never grows the line, and it sits on the prose baseline (place it in a paragraph with
//! `gui::text(..).child(chip)`). Selected, its ink inverts; a variable gets a solid outline. With `on_remove` it is a
//! focusable button that Backspace or Delete removes, focus moving to `then_focus`.
//!
//! It reads as its kind and name ("File: runs.ts"); its icon is decorative. Chips are inserted and removed from the
//! keyboard, so nothing about them animates.

use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, FocusHandle, Icon, NamedKey, Role, div, icon, text_bound};

use crate::theme::use_chatcn;

/// What a chip stands for: its icon, its shape and the word a reader hears first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum InlineChipKind {
    /// A file: its path is the value.
    #[default]
    File,
    /// A folder.
    Folder,
    /// A code symbol.
    Symbol,
    /// A person.
    Person,
    /// An agent.
    Agent,
    /// A connector (an app the assistant reaches).
    Connector,
    /// A link.
    Url,
    /// A slash command, its name shown after a quiet `/`.
    Command,
    /// A prompt variable still to fill: outlined, not filled.
    Variable,
}

impl InlineChipKind {
    /// The word a reader hears before the name.
    #[must_use]
    pub const fn noun(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Folder => "Folder",
            Self::Symbol => "Symbol",
            Self::Person => "Person",
            Self::Agent => "Agent",
            Self::Connector => "Connector",
            Self::Url => "Link",
            Self::Command => "Command",
            Self::Variable => "Variable",
        }
    }

    /// The kind's icon; commands and variables have none.
    #[must_use]
    pub fn icon(self) -> Option<Icon> {
        match self {
            Self::File => Some(Icon::FileCode),
            Self::Folder => Some(Icon::Folder),
            Self::Symbol => Some(Icon::Braces),
            Self::Person => Some(Icon::User),
            Self::Agent => Some(Icon::Bot),
            Self::Connector => Some(super::glyphs::plug()),
            Self::Url => Some(Icon::Link2),
            Self::Command | Self::Variable => None,
        }
    }

    /// The name a reader hears for a chip of this kind labelled `label` ("Command: /review").
    #[must_use]
    pub fn spoken(self, label: &str) -> String {
        match self {
            Self::Command => format!("{}: /{label}", self.noun()),
            _ => format!("{}: {label}", self.noun()),
        }
    }
}

/// What a chip shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct InlineChipProps {
    /// Its kind: icon, shape and spoken word.
    pub kind: InlineChipKind,
    /// Its name; a command's without the slash. A value or a closure.
    pub label: Value<String>,
    /// The full value, shown as a tooltip (a file's path).
    pub value: Option<String>,
    /// An icon in place of the kind's (a connector's logo).
    pub icon: Option<Icon>,
    /// Inverted ink; a variable gets a solid outline. A value or a closure.
    pub selected: Value<bool>,
    /// Makes the chip a focusable button that Backspace or Delete removes.
    pub on_remove: Option<Callback<()>>,
    /// Where focus goes once the chip is removed (its neighbour).
    pub then_focus: Option<FocusHandle>,
    /// A removable chip's own focus handle, so a neighbour's removal can hand focus to it.
    pub focus: Option<FocusHandle>,
}

impl Default for InlineChipProps {
    fn default() -> Self {
        Self {
            kind: InlineChipKind::default(),
            label: Value::Fixed(String::new()),
            value: None,
            icon: None,
            selected: Value::Fixed(false),
            on_remove: None,
            then_focus: None,
            focus: None,
        }
    }
}

impl InlineChipProps {
    /// A chip of `kind` named `label`.
    #[must_use]
    pub fn new(kind: InlineChipKind, label: impl Into<String>) -> Self {
        Self {
            kind,
            label: Value::Fixed(label.into()),
            ..Self::default()
        }
    }

    setters!(
        kind: InlineChipKind,
        value: Option<String>,
        icon: Option<Icon>,
        then_focus: Option<FocusHandle>,
        focus: Option<FocusHandle>,
    );

    /// Set [`label`](Self::label): a value or a closure.
    #[must_use]
    pub fn label<M>(mut self, label: impl IntoValue<String, M>) -> Self {
        self.label = label.into_value();
        self
    }

    /// Set [`selected`](Self::selected): a value or a closure.
    #[must_use]
    pub fn selected<M>(mut self, selected: impl IntoValue<bool, M>) -> Self {
        self.selected = selected.into_value();
        self
    }

    /// Set [`on_remove`](Self::on_remove).
    #[must_use]
    pub fn on_remove(mut self, f: impl Fn() + 'static) -> Self {
        self.on_remove = Some(Callback::new(move |()| f()));
        self
    }
}

/// An inline chip. Name: `inline-chip`.
#[must_use]
pub fn inline_chip(props: InlineChipProps) -> Element {
    let c = use_chatcn();
    let InlineChipProps {
        kind,
        label,
        value,
        icon: custom,
        selected,
        on_remove,
        then_focus,
        focus,
    } = props;
    let glyph = custom.or_else(|| kind.icon());
    let has_icon = glyph.is_some();
    let variable = kind == InlineChipKind::Variable;
    let (sel_bg, sel_fg, sel_ring, sel_icon) = (selected.clone(), selected.clone(), selected.clone(), selected);
    let spoken = label.clone();
    let shown = label;
    let i = Interaction::new();
    let removable = on_remove.is_some();
    let chip = div()
        .named("inline-chip")
        .interaction(i)
        .aria_label(move || Some(kind.spoken(&crate::read(&spoken))))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .height(20.0)
        .max_width(256.0)
        .margin_x(1.0)
        .padding_left(if has_icon { 4.0 } else { 6.0 })
        .padding_right(6.0)
        .radius(move || c.get().radius.xs)
        .text_size(13.0)
        .line_height(LineHeight::Px(20.0))
        .font_weight(500)
        .icon_size(14.0)
        .nowrap(true)
        .background(move || {
            let t = c.get();
            match (variable, crate::read(&sel_bg)) {
                (true, false) => None,
                (false, true) => Some(t.accent),
                _ => Some(t.fill),
            }
        })
        .text_color(move || {
            let t = c.get();
            match (variable, crate::read(&sel_fg)) {
                (true, false) => t.fg_muted,
                (false, true) => t.accent_fg,
                _ => t.fg,
            }
        })
        // A hairline inside for tokens with an icon, the outline for a variable (solid: gui draws no dashed edge),
        // the ink outline for a selected variable; the focus ring for a removable chip.
        .ring(move || {
            let t = c.get();
            let on = crate::read(&sel_ring);
            if removable && i.focus_visible() {
                return Some(Ring::new(2.0, t.accent));
            }
            match (variable, on, has_icon) {
                (true, true, _) => Some(Ring::new(1.0, t.fg).offset(-1.0)),
                (true, false, _) => Some(Ring::new(1.0, t.border_strong).offset(-1.0)),
                (false, false, true) => Some(Ring::new(1.0, t.border).offset(-1.0)),
                _ => None,
            }
        })
        .when_some(glyph, |d, g| {
            d.child(
                div()
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .flex_shrink(0.0)
                    .text_color(move || {
                        let t = c.get();
                        if crate::read(&sel_icon) {
                            t.accent_fg.opacity(0.7)
                        } else {
                            t.fg_subtle
                        }
                    })
                    .child(icon(g)),
            )
        })
        .when(kind == InlineChipKind::Command, |d| {
            d.child(gui::text("/").aria_hidden(true).text_color(move || c.get().fg_subtle))
        })
        .child(
            text_bound(move || crate::read(&shown))
                .named("inline-chip-label")
                .aria_hidden(true)
                .min_width(0.0)
                .truncate(true),
        );
    let chip = match on_remove {
        Some(remove) => match focus {
            Some(h) => chip.track_focus(h),
            None => chip.focusable(),
        }
        .role(Role::Button)
        .aria_description("Backspace or Delete removes it")
        .cursor(Cursor::Default)
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Backspace) || ev.is(NamedKey::Delete) {
                let _ = remove.call(());
                if let Some(next) = then_focus {
                    next.focus();
                }
                return true;
            }
            false
        }),
        None => chip.role(Role::GenericContainer),
    };
    match value {
        Some(v) => shadcn::tooltip(chip, gui::text(v)).into_element(),
        None => chip.into_element(),
    }
}
