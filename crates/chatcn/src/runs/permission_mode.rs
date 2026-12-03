//! Permission mode: the composer's compact selector for how far the agent may go on its own (Ask before edits,
//! Edit automatically, Plan only), shown as a glyph and a short label. It is a menu of radio items, so the current
//! mode is announced as checked; [`next_permission_mode`] is what Shift+Tab in the composer cycles to.
//!
//! A risky mode (Full access, [`full_access_mode`]) inverts the trigger and carries a word, Unsupervised by
//! default, never colour alone. Picking it asks once, in a small confirmation beside the trigger (Escape or Cancel
//! keeps the current mode), unless `confirm_risky` decides instead. Icon only keeps the name "Permissions: Plan
//! only". The glyph crossfades over 150 ms when the mode changes from the pointer.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Bind, Callback, Element, FocusHandle, Icon, Model, NamedKey, Role, Side, Signal, div, icon, text, text_bound,
};

use crate::motion;
use crate::primitives::menu::{menu, menu_content, menu_radio_item, menu_trigger};
use crate::runs::glyphs;
use crate::runs::parts::{Tone, act, announcer};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One mode.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PermissionModeOption {
    /// Its id, the value kept.
    pub id: String,
    /// Its short name: Plan only.
    pub label: String,
    /// Its glyph.
    pub icon: Icon,
    /// What it lets the agent do, in the menu.
    pub description: Option<String>,
    /// It acts without asking: the trigger inverts, the row carries the risky word and turning it on asks once.
    pub risky: bool,
    /// Listed but not pickable.
    pub disabled: bool,
}

impl PermissionModeOption {
    setters!(description: Option<String>, risky: bool, disabled: bool);

    /// Mode `id` named `label` with `icon`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, icon: Icon) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon,
            description: None,
            risky: false,
            disabled: false,
        }
    }
}

/// The usual three: ask before edits, edit automatically, plan only.
#[must_use]
pub fn permission_modes() -> Vec<PermissionModeOption> {
    vec![
        PermissionModeOption::new("ask", "Ask before edits", crate::icons::hand())
            .description(Some("Shows each change and waits for you".to_owned())),
        PermissionModeOption::new("auto", "Edit automatically", Icon::Pencil)
            .description(Some("Edits files, asks before commands".to_owned())),
        PermissionModeOption::new("plan", "Plan only", Icon::ListTodo)
            .description(Some("Reads and plans, changes nothing".to_owned())),
    ]
}

/// The fourth, risky mode: edits and runs commands without asking.
#[must_use]
pub fn full_access_mode() -> PermissionModeOption {
    PermissionModeOption::new("full", "Full access", glyphs::zap())
        .description(Some("Edits and runs commands without asking".to_owned()))
        .risky(true)
}

/// The mode after `value` in `modes`, skipping disabled ones and wrapping (what Shift+Tab picks). `value` when
/// nothing else can be picked.
#[must_use]
pub fn next_permission_mode(modes: &[PermissionModeOption], value: &str) -> String {
    let at = modes.iter().position(|m| m.id == value);
    let n = modes.len();
    (1..=n)
        .filter_map(|k| modes.get(at.map_or(k.saturating_sub(1), |a| a.saturating_add(k).checked_rem(n).unwrap_or(0))))
        .find(|m| !m.disabled)
        .map_or_else(|| value.to_owned(), |m| m.id.clone())
}

/// What a permission selector lists.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PermissionModeProps {
    /// The modes; [`permission_modes`] by default.
    pub modes: Vec<PermissionModeOption>,
    /// Only the glyph shows (narrow composers); the name stays.
    pub icon_only: bool,
    /// Where the menu opens: above the composer by default.
    pub side: Side,
    /// The trigger can't be used (a run is streaming).
    pub disabled: bool,
    /// The word a risky mode carries: Unsupervised.
    pub risky_tag: String,
}

impl Default for PermissionModeProps {
    fn default() -> Self {
        Self {
            modes: permission_modes(),
            icon_only: false,
            side: Side::Top,
            disabled: false,
            risky_tag: "Unsupervised".to_owned(),
        }
    }
}

impl PermissionModeProps {
    setters!(
        modes: Vec<PermissionModeOption>,
        icon_only: bool,
        side: Side,
        disabled: bool,
        risky_tag: String,
    );
}

/// A permission selector being built.
#[must_use]
pub struct PermissionMode {
    props: PermissionModeProps,
    value: Bind<String>,
    confirm_risky: Option<Callback<String, bool>>,
}

/// A permission selector on `props`, its own mode (the first) until bound.
pub fn permission_mode(props: PermissionModeProps) -> PermissionMode {
    let first = props.modes.first().map(|m| m.id.clone()).unwrap_or_default();
    PermissionMode {
        props,
        value: Bind::default_value(first),
        confirm_risky: None,
    }
}

impl PermissionMode {
    /// The mode is the caller's, both ways.
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The mode is the caller's value (a closure or a value); a pick only calls `on_change`.
    pub fn value<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.value = self.value.with_value(value);
        self
    }

    /// The mode at first, kept by the selector.
    pub fn default_value(mut self, id: impl Into<String>) -> Self {
        self.value = self.value.with_default(id.into());
        self
    }

    /// Hears every change of mode.
    pub fn on_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// Decides whether a risky mode turns on, in place of the inline confirmation (your own dialog).
    pub fn confirm_risky(mut self, f: impl Fn(String) -> bool + 'static) -> Self {
        self.confirm_risky = Some(Callback::new(f));
        self
    }
}

impl IntoElement for PermissionMode {
    fn into_element(self) -> Element {
        let Self {
            props,
            value,
            confirm_risky,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let value = once::use_model(value);
            let modes = props.modes.clone();
            // What the radio group shows: the mode, or it again after a risky pick waits for its confirmation.
            let picked = Signal::new(value.get_untracked().unwrap_or_default());
            let _follow = gui::watch(
                move || value.get().unwrap_or_default(),
                move |v, _| picked.set(v.clone()),
            );
            let pending: Signal<Option<String>> = Signal::new(None);
            let open = Signal::new(false);
            let said = Signal::new(String::new());
            let by_key = Signal::new(false);
            let trigger_focus = FocusHandle::new();
            let find = {
                let modes = modes.clone();
                move |id: &str| modes.iter().find(|m| m.id == id).cloned()
            };
            let commit = {
                let find = find.clone();
                move |id: String| {
                    pending.set(None);
                    value.set(id.clone());
                    picked.set(value.get_untracked().unwrap_or_default());
                    if let Some(m) = find(&id) {
                        said.set(format!("Permissions: {}", m.label));
                    }
                }
            };
            let current = {
                let find = find.clone();
                move || find(&value.get().unwrap_or_default())
            };
            let risky_now = {
                let current = current.clone();
                move || current().is_some_and(|m| m.risky)
            };
            let on_pick = {
                let (find, commit) = (find.clone(), commit.clone());
                move |id: String| {
                    let now = value.get_untracked().unwrap_or_default();
                    if id == now {
                        return;
                    }
                    let risky = find(&id).is_some_and(|m| m.risky);
                    if !risky {
                        commit(id);
                        return;
                    }
                    // A risky mode waits: the group shows the current mode until it is confirmed.
                    picked.set(now);
                    match &confirm_risky {
                        Some(f) => {
                            if f.call(id.clone()) == Some(true) {
                                commit(id);
                            }
                        }
                        None => pending.set(Some(id)),
                    }
                }
            };
            let icon_only = props.icon_only;
            let label_of = {
                let current = current.clone();
                move || current().map(|m| m.label).unwrap_or_default()
            };
            let (risky_a, risky_b, risky_c) = (risky_now.clone(), risky_now.clone(), risky_now);
            let (label_a, label_b) = (label_of.clone(), label_of);
            let i = Interaction::new();
            let trigger = div()
                .named("permission-mode-trigger")
                .interaction(i)
                .track_focus(trigger_focus)
                .focusable()
                .role(Role::Button)
                .disabled(props.disabled)
                .aria_label(move || Some(format!("Permissions: {}", label_a())))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .height(28.0)
                .padding_left(8.0)
                .padding_right(6.0)
                .radius(move || c.get().radius.sm)
                .text_size(13.0)
                .font_weight(500)
                .icon_size(14.0)
                .nowrap(true)
                .cursor(Cursor::Pointer)
                .opacity(if props.disabled { 0.5 } else { 1.0 })
                .text_color(move || {
                    let t = c.get();
                    if risky_a() {
                        t.bg
                    } else if i.hovered() || open.get() {
                        t.fg
                    } else {
                        t.fg_muted
                    }
                })
                .background(move || {
                    let t = c.get();
                    if risky_b() {
                        Some(t.fg)
                    } else {
                        (i.hovered() || open.get()).then_some(t.fill_hover)
                    }
                })
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                // A mode picked after a key press swaps its glyph at once.
                .on_key_down(move |_| {
                    by_key.set(true);
                    false
                })
                .on_mouse_down(move |_| by_key.set(false))
                .child(
                    div()
                        .named("permission-mode-glyph")
                        .aria_hidden(true)
                        .size(14.0)
                        .flex_shrink(0.0)
                        .position(Position::Relative)
                        .child(dynamic_view(
                            {
                                let current = current.clone();
                                move || current().map(|m| m.icon)
                            },
                            move |g: &Option<Icon>| {
                                let layer = div()
                                    .position(Position::Absolute)
                                    .inset(0.0)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .justify_content(Justify::Center);
                                let layer = if gui::untrack(|| by_key.get()) {
                                    layer
                                } else {
                                    layer.animation(motion::fade_in(motion::FAST))
                                };
                                match g {
                                    Some(g) => layer.child(icon(*g)),
                                    None => layer,
                                }
                            },
                        )),
                )
                .when(!icon_only, |d| {
                    d.child(text_bound(label_b).named("permission-mode-label"))
                })
                .child(
                    icon(Icon::ChevronDown)
                        .size(12.0)
                        .text_color(move || if risky_c() { c.get().bg } else { c.get().fg_subtle }),
                );
            let tag = props.risky_tag.clone();
            let rows: Vec<_> = modes
                .iter()
                .map(|m| {
                    let item = menu_radio_item(&m.label, &m.id, m.disabled)
                        .flex_wrap(true)
                        .column_gap(8.0)
                        .when(m.risky, |r| r.child(risky_word(c, &tag)));
                    match &m.description {
                        Some(d) => item.child(
                            text(d.clone())
                                .named("permission-mode-description")
                                .width(Length::Fraction(1.0))
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle),
                        ),
                        None => item,
                    }
                })
                .collect();
            let content = menu_content().side(props.side).width(272.0).child(
                shadcn::dropdown_menu_radio_group()
                    .model(picked)
                    .on_change(move |id: String| on_pick(id))
                    .children(rows),
            );
            let confirm = {
                let (find, commit) = (find, commit);
                move || {
                    let (find, commit) = (find.clone(), commit.clone());
                    once::component(move || confirmation(c, pending, trigger_focus, find, commit))
                }
            };
            div()
                .named("permission-mode")
                .position(Position::Relative)
                .display(Display::Flex)
                .child(announcer("permission-mode-said", move || said.get()))
                .child(menu().open(open).child(menu_trigger(trigger)).child(content))
                .child(show(move || pending.with(Option::is_some), confirm))
        })
        .into_element()
    }
}

/// The risky word beside a mode: a hairline box, not colour.
fn risky_word(c: ChatcnHandle, tag: &str) -> gui::Div {
    div()
        .named("permission-mode-risky")
        .padding_x(5.0)
        .height(18.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .radius(move || c.get().radius.xs)
        .border(1.0)
        .border_color(move || c.get().border_strong)
        .text_size(11.0)
        .font_weight(500)
        .text_color(move || c.get().fg_muted)
        .child(text(tag.to_owned()))
}

/// The inline question before a risky mode turns on: Cancel (or Escape) keeps the mode, Turn on commits it.
fn confirmation(
    c: ChatcnHandle,
    pending: Signal<Option<String>>,
    trigger: FocusHandle,
    find: impl Fn(&str) -> Option<PermissionModeOption> + 'static,
    commit: impl Fn(String) + Clone + 'static,
) -> gui::Div {
    let id = pending.get_untracked().unwrap_or_default();
    let mode = find(&id);
    let label = mode.as_ref().map(|m| m.label.clone()).unwrap_or_default();
    let what = mode.and_then(|m| m.description).unwrap_or_default();
    let yes = FocusHandle::new();
    gui::component::on_mounted(move || yes.focus());
    let cancel = move || {
        pending.set(None);
        trigger.focus();
    };
    let cancel_b = cancel;
    let on_id = id;
    div()
        .named("permission-mode-confirm")
        .role(Role::AlertDialog)
        .aria_label(format!("Turn on {label}?"))
        .position(Position::Absolute)
        .bottom(Length::Calc { fraction: 1.0, px: 6.0 })
        .left(0.0)
        .width(272.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(12.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
        .text_color(move || c.get().fg)
        .animation(drop_in())
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Escape) {
                cancel();
                true
            } else {
                false
            }
        })
        .child(text(format!("Turn on {label}?")).text_size(14.0).font_weight(500))
        .child(text(what).text_size(13.0).text_color(move || c.get().fg_muted))
        .child(
            div()
                .display(Display::Flex)
                .justify_content(Justify::End)
                .gap(6.0)
                .child(
                    act(c, "permission-mode-cancel", Tone::Quiet, || false)
                        .child(text("Cancel"))
                        .on_click(move |_| cancel_b()),
                )
                .child(
                    act(c, "permission-mode-turn-on", Tone::Solid, || false)
                        .track_focus(yes)
                        .child(text("Turn on"))
                        .on_click(move |_| {
                            commit(on_id.clone());
                            trigger.focus();
                        }),
                ),
        )
}

/// The confirmation drops in 4 px with a 200 ms fade (only the fade under reduced motion).
fn drop_in() -> gui::Animation {
    use gui::motion::{Keyframe, Pose};
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.translate_y(Some(gui::style::Calc::px(-4.0)))
    };
    gui::Animation::new(vec![Keyframe::new(0.0, from)], motion::DISCLOSE, motion::EASE_OUT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_tab_cycles_past_disabled_modes_and_wraps() {
        let mut modes = permission_modes();
        assert_eq!(next_permission_mode(&modes, "ask"), "auto");
        assert_eq!(next_permission_mode(&modes, "plan"), "ask");
        if let Some(m) = modes.get_mut(1) {
            m.disabled = true;
        }
        assert_eq!(next_permission_mode(&modes, "ask"), "plan");
        assert_eq!(next_permission_mode(&modes, "nope"), "ask");
        assert_eq!(next_permission_mode(&[], "ask"), "ask");
    }
}
