//! Acting tab bar interaction.

use super::run_check::{icon_mark, row};
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Key, NamedKey, Role, Signal, div};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
/// Destination in the application bar.
pub enum ActingTab {
    /// App home.
    #[default]
    Home,
    /// Search.
    Search,
    /// Inbox.
    Inbox,
    /// User profile.
    Profile,
}
impl ActingTab {
    const ALL: [Self; 4] = [Self::Home, Self::Search, Self::Inbox, Self::Profile];
    fn number(self) -> u8 {
        match self {
            Self::Home => 0,
            Self::Search => 1,
            Self::Inbox => 2,
            Self::Profile => 3,
        }
    }
    fn at(i: u8) -> Self {
        Self::ALL.get(usize::from(i)).copied().unwrap_or_default()
    }
    fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Search => "Search",
            Self::Inbox => "Inbox",
            Self::Profile => "Profile",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Self::Home => Icon::House,
            Self::Search => Icon::Search,
            Self::Inbox => Icon::Inbox,
            Self::Profile => Icon::User,
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ActingTabBarProps {
    /// value setting.
    pub value: Option<ActingTab>,
    /// default value setting.
    pub default_value: ActingTab,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<ActingTab>>,
    /// labels setting.
    pub labels: [String; 4],
    /// inbox badge setting.
    pub inbox_badge: bool,
}
impl Default for ActingTabBarProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: None,
            labels: ["Home", "Search", "Inbox", "Profile"].map(str::to_owned),
            inbox_badge: Default::default(),
        }
    }
}
impl ActingTabBarProps {
    setters!(value: Option<ActingTab>, default_value: ActingTab, labels: [String;4], inbox_badge: bool);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(ActingTab) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the acting tab bar.
pub fn acting_tab_bar<M>(props: impl IntoValue<ActingTabBarProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = Signal::new(gui::untrack(move || p.with(|p| p.default_value)));
        let value = move || p.with(|p| p.value).unwrap_or_else(|| own.get());
        let read_only = move || p.with(|p| p.value.is_some() && p.on_value_change.is_none());
        let focus = [
            gui::FocusHandle::new(),
            gui::FocusHandle::new(),
            gui::FocusHandle::new(),
            gui::FocusHandle::new(),
        ];
        let lock = crate::evals::scores_parts::OnePress::new(value);
        let pick = move |tab: ActingTab| {
            if read_only() || tab == value() {
                return;
            }
            let (controlled, on_change) = source.now(|p| (p.value.is_some(), p.on_value_change.clone()));
            lock.run(|| {
                if !controlled {
                    own.set(tab);
                }
                if let Some(f) = on_change {
                    let _ = f.call(tab);
                }
            });
        };
        let (at, tick) = super::run_check::phase(value, Duration::from_millis(1000), |_, _| true);
        let old = Signal::new(ActingTab::Home);
        let _old = gui::watch(value, move |_, old_value| old.set(*old_value));
        let t = move || {
            at.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |start| {
                (tick.get().saturating_sub(start).as_secs_f32() / 1.0).clamp(0.0, 1.0)
            })
        };
        let pill = move || {
            let from = f32::from(old.get().number());
            let to = f32::from(value().number());
            let first = crate::motion::EASE_OUT.at((t() * 3.75).clamp(0.0, 1.0));
            let second = crate::motion::EASE_OUT.at(((t() - 0.06) * 3.75).clamp(0.0, 1.0));
            let (lead, trail) = if to >= from { (second, first) } else { (first, second) };
            let left = from + (to - from) * lead;
            let right = from + (to - from) * trail + 1.0;
            (left * 25.0, (right - left) * 25.0)
        };
        div()
            .named("acting-tab-bar")
            .role(Role::Navigation)
            .aria_label("App navigation")
            .child(
                row()
                    .named("acting-tab-list")
                    .role(Role::TabList)
                    .aria_label("Main tabs")
                    .position(Position::Relative)
                    .gap(0.0)
                    .height(48.0)
                    .padding_y(3.0)
                    .radius(move || c.get().radius.lg)
                    .background(move || c.get().inset)
                    .child(
                        div()
                            .position(Position::Absolute)
                            .left(move || pct(pill().0))
                            .width(move || pct(pill().1))
                            .top(3.0)
                            .bottom(3.0)
                            .inert(true)
                            .aria_hidden(true)
                            .background(move || c.get().accent)
                            .radius(move || c.get().radius.lg),
                    )
                    .child(each(
                        || ActingTab::ALL.to_vec(),
                        |tab| *tab,
                        move |item| {
                            let tab = item.key();
                            let Some(handle) = focus.get(usize::from(tab.number())).copied() else {
                                return div();
                            };
                            let active = move || value() == tab;
                            let label = move || {
                                p.with(|p| {
                                    p.labels
                                        .get(usize::from(tab.number()))
                                        .cloned()
                                        .unwrap_or_else(|| tab.label().to_owned())
                                })
                            };
                            let shape = move || {
                                if !active() || crate::motion::reduced() {
                                    return (0.0, 0.0, 1.0);
                                }
                                let q = t();
                                let bump = (std::f32::consts::PI * q).sin();
                                match tab {
                                    ActingTab::Home => (-5.0 * bump, -7.0 * bump, 1.0 + 0.08 * bump),
                                    ActingTab::Search => {
                                        (0.0, 22.0 * (q * std::f32::consts::TAU).sin(), 1.0 + 0.11 * bump)
                                    }
                                    ActingTab::Inbox => (-8.0 * (1.0 - q).powi(2), 0.0, 1.0 - 0.07 * bump),
                                    ActingTab::Profile => (0.0, 6.0 * bump, 1.0 + 0.12 * bump),
                                }
                            };
                            div()
                                .named("acting-tab")
                                .role(Role::Tab)
                                .track_focus(handle)
                                .tab_stop(active)
                                .aria_selected(move || Some(active()))
                                .aria_label(move || {
                                    if tab == ActingTab::Inbox && p.with(|p| p.inbox_badge) {
                                        format!("{}, unread", label())
                                    } else {
                                        label()
                                    }
                                })
                                .unavailable(read_only)
                                .width(pct(25.0))
                                .height(42.0)
                                .position(Position::Relative)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center)
                                .on_click(move |_| pick(tab))
                                .on_key_down(move |e| {
                                    let index = tab.number();
                                    let next = match e.key {
                                        Key::Named(NamedKey::ArrowRight) => ActingTab::at((index + 1) % 4),
                                        Key::Named(NamedKey::ArrowLeft) => ActingTab::at((index + 3) % 4),
                                        Key::Named(NamedKey::Home) => ActingTab::Home,
                                        Key::Named(NamedKey::End) => ActingTab::Profile,
                                        Key::Named(NamedKey::Enter | NamedKey::Space) => {
                                            if !e.repeat {
                                                pick(tab);
                                            }
                                            return true;
                                        }
                                        _ => return false,
                                    };
                                    pick(next);
                                    if let Some(target) = focus.get(usize::from(next.number())) {
                                        target.focus();
                                    }
                                    true
                                })
                                .child(
                                    icon_mark(tab.icon(), 20.0)
                                        .text_color(move || if active() { c.get().accent_fg } else { c.get().fg })
                                        .translate_y(move || gui::style::Calc::px(shape().0))
                                        .rotate(move || shape().1)
                                        .scale(move || shape().2),
                                )
                                .child(show(
                                    move || tab == ActingTab::Inbox && p.with(|p| p.inbox_badge),
                                    move || {
                                        div()
                                            .position(Position::Absolute)
                                            .right(pct(25.0))
                                            .top(7.0)
                                            .width(6.0)
                                            .height(6.0)
                                            .radius(3.0)
                                            .background(move || c.get().status.red.fg)
                                            .aria_hidden(true)
                                    },
                                ))
                        },
                    )),
            )
            .into_element()
    })
    .into_element()
}
