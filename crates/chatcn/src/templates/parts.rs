use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{AriaCurrent, Div, Element, FocusHandle, Role, Signal};
use shadcn::{ButtonSize, ButtonVariant, button};

pub(super) use crate::commerce::parts::windowed;
pub(super) use crate::evals::scores_parts::OnePress;
pub(super) use crate::generative_ui::parts::Timer;
pub(super) use crate::observability::parts::{col, quiet, row};
use crate::shell::{
    ChatLayoutMode, ChatLayoutProps, KeyboardShortcutsProps, Shortcut, chat_layout, keyboard_shortcuts,
};

/// Desktop, phone, or the shell's automatic layout.
pub type TemplateLayout = ChatLayoutMode;
/// Account shown in the application rail.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TemplateAccount {
    /// The name for this record.
    pub name: String,
    /// The plan for this record.
    pub plan: String,
}
impl Default for TemplateAccount {
    fn default() -> Self {
        Self {
            name: "Workspace".into(),
            plan: Default::default(),
        }
    }
}
impl TemplateAccount {
    setters!(name: String, plan: String);
}
/// A project identified across navigation and updates.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TemplateProject {
    /// Stable identifier.
    pub id: String,
    /// The name for this record.
    pub name: String,
    /// The detail for this record.
    pub detail: String,
}
impl Default for TemplateProject {
    fn default() -> Self {
        Self {
            id: Default::default(),
            name: Default::default(),
            detail: Default::default(),
        }
    }
}
impl TemplateProject {
    setters!(id: String, name: String, detail: String);
}
/// Source for this component.
pub(super) struct Source<T: 'static>(Signal<Value<T>>);
impl<T> Clone for Source<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Source<T> {}
impl<T: Clone + 'static> Source<T> {
    /// Provide new handling for source.
    pub(super) fn new(value: Value<T>) -> Self {
        Self(Signal::new(value))
    }
    /// Provide read handling for source.
    pub(super) fn read<R>(self, f: impl FnOnce(&T) -> R) -> R {
        let value = self.0.get_untracked();
        f(&crate::read(&value))
    }
    /// Provide now handling for source.
    pub(super) fn now<R>(self, f: impl FnOnce(&T) -> R) -> R {
        gui::untrack(|| self.read(f))
    }
}
/// Provide heading handling for source.
pub(super) fn heading(level: usize, label: impl Fn() -> String + 'static) -> gui::Text {
    let c = crate::use_chatcn();
    gui::text_bound(label)
        .role(Role::Heading)
        .aria_level(level)
        .text_size(if level == 1 { 23.0 } else { 16.0 })
        .font_weight(600)
        .text_color(move || c.get().fg)
}
/// Provide button label handling for source.
pub(super) fn button_label(name: &'static str, label: impl Fn() -> String + 'static, run: impl Fn() + 'static) -> Div {
    button(ButtonVariant::Outline, ButtonSize::Sm)
        .named(name)
        .child(gui::text_bound(label))
        .on_click(move |_| run())
        .into_div()
        .hit_slop(5.0)
}
/// Provide action handling for source.
pub(super) fn action(name: &'static str, label: &'static str, run: impl Fn() + 'static) -> Div {
    button_label(name, move || label.into(), run)
}
/// Provide selected handling for source.
pub(super) fn selected(item: Div, on: impl Fn() -> bool + 'static) -> Div {
    item.aria_current(move || on().then_some(AriaCurrent::Page))
}
/// Provide status handling for source.
pub(super) fn status(words: impl Fn() -> String + 'static) -> Div {
    col(0.0)
        .role(Role::Status)
        .aria_live(gui::Live::Polite)
        .child(quiet(crate::use_chatcn(), words))
}
/// Provide alert handling for source.
pub(super) fn alert(words: impl Fn() -> String + 'static) -> Div {
    col(0.0).role(Role::Alert).child(quiet(crate::use_chatcn(), words))
}
/// Provide pane handling for source.
pub(super) fn pane(name: &'static str) -> Div {
    col(10.0)
        .named(name)
        .padding(15.0)
        .min_width(0.0)
        .max_height(600.0)
        .overflow(Overflow::Auto)
}
/// Provide rail handling for source.
pub(super) fn rail(
    name: &'static str,
    title: impl Fn() -> String + 'static,
    detail: impl Fn() -> String + 'static,
    account: impl Fn() -> TemplateAccount + Copy + 'static,
) -> Div {
    let c = crate::use_chatcn();
    col(9.0)
        .named(name)
        .role(Role::Navigation)
        .aria_label("Workspace navigation")
        .padding(12.0)
        .height(pct(100.0))
        .min_height(180.0)
        .background(move || c.get().surface)
        .child(heading(2, title))
        .child(quiet(c, detail))
        .child(quiet(c, move || {
            let a = account();
            if a.plan.is_empty() {
                a.name
            } else {
                format!("{} · {}", a.name, a.plan)
            }
        }))
}
/// Provide view links handling for source.
pub(super) fn view_links<V: Copy + Eq + 'static>(
    tabs: &'static [(V, &'static str, &'static str)],
    current: Signal<V>,
    go: impl Fn(V) + Copy + 'static,
) -> Div {
    col(5.0).children(
        tabs.iter().copied().map(move |(view, name, label)| {
            selected(action(name, label, move || go(view)), move || current.get() == view)
        }),
    )
}
/// Provide shell handling for source.
pub(super) fn shell(
    layout: impl Fn() -> TemplateLayout + 'static,
    focus: FocusHandle,
    sidebar: Div,
    body: Div,
    panel: Option<(&'static str, Signal<bool>, Div)>,
    shortcuts: &[(&str, &str, &str)],
) -> Element {
    let help = Signal::new(false);
    let keys: Vec<_> = std::iter::once(("Toggle navigation", "Mod+B", "Navigation"))
        .chain(shortcuts.iter().copied())
        .enumerate()
        .map(|(i, (label, keys, group))| Shortcut {
            id: i.to_string(),
            label: label.into(),
            keys: keys.into(),
            group: group.into(),
            when: None,
        })
        .collect();
    let side = sidebar.child(action("template-shortcuts", "Shortcuts", move || help.set(true)));
    let body = body.child(keyboard_shortcuts(
        KeyboardShortcutsProps::default().shortcuts(keys).open_model(help),
    ));
    let mut props = ChatLayoutProps::default()
        .layout(layout)
        .composer_focus(Some(focus))
        .skip_label("Skip to workspace")
        .sidebar(Some(side.into_element()))
        .children(Some(body.into_element()));
    if let Some((label, open, panel)) = panel {
        props = props
            .panel_label(label)
            .panel_open_model(open)
            .panel(Some(panel.into_element()));
    }
    chat_layout(props)
}
/// Provide loading handling for source.
pub(super) fn loading(
    when: impl Fn() -> bool + Copy + 'static,
    chapter: &'static str,
    content: impl Fn() -> Element + 'static,
) -> Element {
    col(0.0)
        .aria_busy(when)
        .child(show(when, move || {
            col(10.0)
                .min_height(220.0)
                .child(status(move || format!("Loading {chapter}")))
                .child(shadcn::skeleton().height(22.0).width(pct(80.0)))
                .child(shadcn::skeleton().height(100.0).width(pct(100.0)))
        }))
        .child(
            col(0.0)
                .display(move || if when() { Display::None } else { Display::Flex })
                .child(content()),
        )
        .into_element()
}
/// Provide field handling for source.
pub(super) fn field(read: impl Fn() -> String + Copy + 'static, change: impl Fn(String) + 'static) -> shadcn::Input {
    let value = Signal::new(gui::untrack(read));
    let _sync = gui::watch(read, move |v, _| value.set(v.clone()));
    shadcn::input().model(value).on_change(move |text: String| {
        change(text);
        value.set(gui::untrack(read));
    })
}
/// Provide choice handling for source.
pub(super) fn choice<T: Clone + Default + PartialEq>(list: &[T], id: Option<&str>, key: impl Fn(&T) -> &str) -> T {
    id.and_then(|id| list.iter().find(|item| key(item) == id))
        .or_else(|| list.first())
        .cloned()
        .unwrap_or_default()
}
/// Provide duration ms handling for source.
pub(super) fn duration_ms(at: std::time::Duration) -> u64 {
    u64::try_from(at.as_millis()).unwrap_or(u64::MAX)
}
/// Provide entered handling for source.
pub(super) fn entered(event: &gui::KeyEvent, field: gui::TextField) -> bool {
    event.is(gui::NamedKey::Enter)
        && !event.modifiers.shift
        && !event.repeat
        && !field.edit.with_untracked(|edit| edit.preedit().is_some())
}
