//! Browser tabs, location chrome and live progress.
use super::app_window::{
    ChromeTab, WindowControlStyle, WindowControlsProps, chrome_tabs, tab_selection, window_controls,
};
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback};
use gui::{Computed, Element, Role, div, text_bound};

/// A browser tab in the title strip.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct BrowserTab {
    /// Stable tab id.
    pub id: String,
    /// Title.
    pub title: String,
    /// Optional favicon.
    pub icon: Option<FrameSlot>,
}
/// Browser activity indicator.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum BrowserLoading {
    /// Idle.
    #[default]
    Idle,
    /// Unknown progress.
    Indeterminate,
    /// Fraction of completed work.
    Progress(f32),
}
/// Configuration for BrowserFrame.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct BrowserFrameProps {
    /// The url.
    pub url: String,
    /// The tabs.
    pub tabs: Vec<BrowserTab>,
    /// The title.
    pub title: String,
    /// The favicon.
    pub favicon: Option<FrameSlot>,
    /// The active tab.
    pub active_tab: Bind<Option<String>>,
    /// The on close tab.
    pub on_close_tab: Option<Callback<String>>,
    /// The on new tab.
    pub on_new_tab: Option<Callback<()>>,
    /// The loading.
    pub loading: BrowserLoading,
    /// The on back.
    pub on_back: Option<Callback<()>>,
    /// The on forward.
    pub on_forward: Option<Callback<()>>,
    /// The on reload.
    pub on_reload: Option<Callback<()>>,
    /// The on stop.
    pub on_stop: Option<Callback<()>>,
    /// The navigation.
    pub navigation: bool,
    /// The controls.
    pub controls: WindowControlStyle,
    /// The actions.
    pub actions: Option<FrameSlot>,
    /// The width.
    pub width: Length,
    /// The height.
    pub height: Length,
    /// The rtl.
    pub rtl: bool,
}
impl Default for BrowserFrameProps {
    fn default() -> Self {
        Self {
            url: Default::default(),
            tabs: Default::default(),
            title: "New tab".into(),
            favicon: Default::default(),
            active_tab: Default::default(),
            on_close_tab: Default::default(),
            on_new_tab: Default::default(),
            loading: Default::default(),
            on_back: Default::default(),
            on_forward: Default::default(),
            on_reload: Default::default(),
            on_stop: Default::default(),
            navigation: true,
            controls: WindowControlStyle::None,
            actions: Default::default(),
            width: Length::Fraction(1.0),
            height: Length::Px(420.0),
            rtl: Default::default(),
        }
    }
}
impl BrowserFrameProps {
    setters!(url: String, tabs: Vec<BrowserTab>, title: String, favicon: Option<FrameSlot>, active_tab: Bind<Option<String>>, on_close_tab: Option<Callback<String>>, on_new_tab: Option<Callback<()>>, loading: BrowserLoading, on_back: Option<Callback<()>>, on_forward: Option<Callback<()>>, on_reload: Option<Callback<()>>, on_stop: Option<Callback<()>>, navigation: bool, controls: WindowControlStyle, actions: Option<FrameSlot>, width: Length, height: Length, rtl: bool);
}

/// Split an address for display, preserving authority and keeping URL text left to right.
pub fn browser_address(url: &str) -> (bool, &str, &str) {
    let (protocol, path) = url.split_once("://").unwrap_or(("", url));
    let at = path.find(['/', '?', '#']).unwrap_or(path.len());
    let authority = path.get(..at).unwrap_or_default();
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let remainder = path.get(at..).unwrap_or_default();
    (
        protocol.eq_ignore_ascii_case("https") && !authority.is_empty(),
        authority,
        remainder,
    )
}
/// A browser frame around a real GUI subtree.
pub fn browser_frame<M>(props: impl IntoValue<BrowserFrameProps, M>, content: impl IntoElement) -> Element {
    let props = props.into_value();
    let content = content.into_element();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let selected = tab_selection(initial.active_tab);
        let tabs = Computed::new(move || {
            data.with(|p| {
                if p.tabs.is_empty() {
                    vec![ChromeTab {
                        id: "current".into(),
                        label: p.title.clone(),
                        spoken: p.title.clone(),
                        icon: p.favicon.clone(),
                        running: false,
                        failed: false,
                    }]
                } else {
                    p.tabs
                        .iter()
                        .map(|t| ChromeTab {
                            id: t.id.clone(),
                            label: t.title.clone(),
                            spoken: t.title.clone(),
                            icon: t.icon.clone(),
                            running: false,
                            failed: false,
                        })
                        .collect()
                }
            })
        });
        let busy = move || data.with(|p| p.loading != BrowserLoading::Idle);
        let rtl = move || data.with(|p| p.rtl);
        let nav = move |kind| {
            latest.now(|p| match kind {
                0 => p.on_back.clone(),
                1 => p.on_forward.clone(),
                _ => {
                    if p.loading != BrowserLoading::Idle {
                        p.on_stop.clone().or_else(|| p.on_reload.clone())
                    } else {
                        p.on_reload.clone()
                    }
                }
            })
        };
        panel(0.0)
            .named("browser-frame")
            .padding(0.0)
            .overflow(Overflow::Hidden)
            .width(move || data.with(|p| p.width))
            .aria_busy(busy)
            .child(
                row(5.0)
                    .padding_x(8.0)
                    .height(36.0)
                    .child(window_controls(move || {
                        WindowControlsProps::default().controls(data.with(|p| p.controls))
                    }))
                    .child(chrome_tabs(
                        tabs,
                        selected,
                        move || latest.now(|p| p.on_close_tab.clone()),
                        rtl,
                    ))
                    .child(show(
                        move || data.with(|p| p.on_new_tab.is_some()),
                        move || {
                            button(
                                "browser-frame-new-tab",
                                || "New tab".into(),
                                || false,
                                move || {
                                    if let Some(cb) = latest.now(|p| p.on_new_tab.clone()) {
                                        cb.call(());
                                    }
                                },
                            )
                        },
                    )),
            )
            .child(
                row(6.0)
                    .named("browser-frame-toolbar")
                    .height(36.0)
                    .padding_x(8.0)
                    .role(Role::Toolbar)
                    .direction(move || if rtl() { Direction::Rtl } else { Direction::Ltr })
                    .child(show(
                        move || data.with(|p| p.navigation),
                        move || {
                            row(3.0).children((0..3).map(|i| {
                                button(
                                    "browser-frame-navigation",
                                    move || {
                                        match i {
                                            0 => "Back",
                                            1 => "Forward",
                                            _ if busy() => "Stop loading",
                                            _ => "Reload",
                                        }
                                        .into()
                                    },
                                    move || nav(i).is_none(),
                                    move || {
                                        if let Some(cb) = nav(i) {
                                            cb.call(());
                                        }
                                    },
                                )
                            }))
                        },
                    ))
                    .child(
                        row(0.0)
                            .named("browser-frame-address")
                            .direction(Direction::Ltr)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .padding_x(8.0)
                            .height(26.0)
                            .radius(7.0)
                            .background(move || c.get().inset)
                            .child(
                                text_bound(move || {
                                    data.with(|p| {
                                        let (secure, host, _) = browser_address(&p.url);
                                        format!("{}{host}", if secure { "▣ " } else { "" })
                                    })
                                })
                                .nowrap(true),
                            )
                            .child(muted(move || data.with(|p| browser_address(&p.url).2.to_owned())).truncate(true)),
                    )
                    .child(slot(move || data.with(|p| p.actions.clone()))),
            )
            .child(
                div()
                    .height(3.0)
                    .position(Position::Relative)
                    .background(move || c.get().border)
                    .child(show(busy, move || {
                        let reduced = crate::motion::reduced();
                        div()
                            .named("browser-frame-progress")
                            .role(Role::ProgressIndicator)
                            .aria_label("Page loading")
                            .aria_value_range(move || {
                                gui::ValueRange::default()
                                    .min(0.0)
                                    .max(1.0)
                                    .now(data.with(|p| match p.loading {
                                        BrowserLoading::Progress(v) => Some(f64::from(unit(v))),
                                        _ => None,
                                    }))
                            })
                            .height(3.0)
                            .background(move || c.get().accent)
                            .width(move || {
                                Length::Fraction(data.with(|p| match p.loading {
                                    BrowserLoading::Progress(v) => unit(v),
                                    _ => 0.28,
                                }))
                            })
                            .child(show(
                                move || !reduced && data.with(|p| p.loading == BrowserLoading::Indeterminate),
                                move || {
                                    div()
                                        .height(3.0)
                                        .width(22.0)
                                        .background(move || c.get().primary)
                                        .animation(
                                            Animation::new(
                                                vec![gui::motion::Keyframe::new(
                                                    0.0,
                                                    gui::motion::Pose::default().opacity(Some(0.2)),
                                                )],
                                                1.0,
                                                crate::motion::EASE_IN_OUT,
                                            )
                                            .infinite(),
                                        )
                                },
                            ))
                    })),
            )
            .child(
                div()
                    .named("browser-frame-page")
                    .role(Role::TabPanel)
                    .height(move || data.with(|p| p.height))
                    .overflow(Overflow::Hidden)
                    .child(content),
            )
    })
    .into_element()
}
