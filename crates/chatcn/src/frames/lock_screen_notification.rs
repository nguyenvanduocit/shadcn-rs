//! Lock screen with a collapsed notification stack and focused actions.
use super::phone_frame::{PhoneFrameProps, PhoneStatusBarProps, phone_frame, phone_status_bar};
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, ListState, Signal};
use gui::{Computed, Element, Role, div, text, text_bound};
/// Status mark on a notification.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotificationStatus {
    /// Successful result.
    #[default]
    Success,
    /// Failed.
    Error,
    /// Needs attention.
    Attention,
}
/// A notification action.
#[derive(Clone, PartialEq)]
pub struct NotificationAction {
    /// Button label.
    pub label: String,
    /// App callback.
    pub on_select: Option<Callback<()>>,
}
/// One lock-screen notification.
#[derive(Clone, Default, PartialEq)]
pub struct LockScreenNotificationData {
    /// Stable id.
    pub id: String,
    /// App or sender.
    pub app: String,
    /// App glyph.
    pub icon: Option<FrameSlot>,
    /// Badge.
    pub status: NotificationStatus,
    /// Display timestamp.
    pub time: String,
    /// Notification body.
    pub body: String,
    /// Actions for the expanded card.
    pub actions: Vec<NotificationAction>,
}
/// Configuration for LockScreenNotification.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct LockScreenNotificationProps {
    /// The notifications.
    pub notifications: Vec<LockScreenNotificationData>,
    /// The time.
    pub time: String,
    /// The date.
    pub date: String,
    /// The wallpaper.
    pub wallpaper: Option<FrameSlot>,
    /// The expanded.
    pub expanded: Bind<bool>,
    /// The controls.
    pub controls: bool,
    /// The phone.
    pub phone: PhoneFrameProps,
}
impl Default for LockScreenNotificationProps {
    fn default() -> Self {
        Self {
            notifications: Default::default(),
            time: "10:24".into(),
            date: Default::default(),
            wallpaper: Default::default(),
            expanded: Default::default(),
            controls: true,
            phone: Default::default(),
        }
    }
}
impl LockScreenNotificationProps {
    setters!(notifications: Vec<LockScreenNotificationData>, time: String, date: String, wallpaper: Option<FrameSlot>, expanded: Bind<bool>, controls: bool, phone: PhoneFrameProps);
}

/// A lock screen whose stack opens as one interaction and announces only arrivals.
pub fn lock_screen_notification<M>(props: impl IntoValue<LockScreenNotificationProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let expanded = gui::once::use_model(initial.expanded);
        let rows = Computed::new(move || data.with(|p| p.notifications.clone()));
        let owner = gui::Owner::current();
        let stack = gui::FocusHandle::new();
        let first = gui::FocusHandle::new();
        let notice = Signal::new(None::<String>);
        let _live = gui::watch(
            move || rows.get(),
            move |now, before| {
                let ids: std::collections::BTreeSet<_> = before.iter().map(|n| &n.id).collect();
                let fresh: Vec<_> = now
                    .iter()
                    .filter(|n| !ids.contains(&n.id))
                    .map(|n| format!("{}: {}", n.app, n.body))
                    .collect();
                if !fresh.is_empty() {
                    notice.set(Some(fresh.join(". ")));
                }
            },
        );
        let open = move |yes| {
            expanded.set(yes);
            if let Some(owner) = owner {
                owner.after_layout(move || {
                    if expanded.get_untracked() == Some(yes) {
                        if yes {
                            first.focus();
                        } else {
                            stack.focus();
                        }
                    }
                });
            }
        };
        let c = use_chatcn();
        let bar = FrameSlot::new(phone_status_bar(move || {
            PhoneStatusBarProps::default().time(data.with(|p| p.time.clone()))
        }));
        phone_frame(
            move || {
                data.with(|p| p.phone.clone())
                    .status_bar(FrameStatusBar::Custom(bar.clone()))
            },
            col(14.0)
                .named("notification-lock-screen")
                .height(pct(100.0))
                .padding_top(75.0)
                .padding_bottom(32.0)
                .padding_x(16.0)
                .position(Position::Relative)
                .background(move || c.get().inset)
                .child(
                    div()
                        .position(Position::Absolute)
                        .inset(0.0)
                        .aria_hidden(true)
                        .inert(true)
                        .child(slot(move || data.with(|p| p.wallpaper.clone()))),
                )
                .child(
                    col(3.0)
                        .align_items(Align::Center)
                        .aria_hidden(true)
                        .child(text_bound(move || data.with(|p| p.date.clone())).text_size(17.0))
                        .child(
                            text_bound(move || data.with(|p| p.time.clone()))
                                .text_size(78.0)
                                .tabular_nums(true),
                        ),
                )
                .child(div().flex_grow(1.0).min_height(0.0))
                .child(show(
                    move || !rows.with(Vec::is_empty) && !expanded.get().unwrap_or(false),
                    move || {
                        let front = move || rows.with(|r| r.first().cloned().unwrap_or_default());
                        panel(5.0)
                            .named("lock-notification-stack")
                            .role(Role::Button)
                            .focusable()
                            .track_focus(stack)
                            .aria_expanded(Some(false))
                            .aria_label(move || {
                                let n = front();
                                Some(format!(
                                    "{}: {}. {} more",
                                    n.app,
                                    n.body,
                                    rows.with(|r| r.len().saturating_sub(1))
                                ))
                            })
                            .on_click(move |_| open(true))
                            .child(
                                row(6.0)
                                    .child(slot(move || front().icon))
                                    .child(text_bound(move || front().app).font_weight(600))
                                    .child(div().flex_grow(1.0))
                                    .child(muted(move || front().time)),
                            )
                            .child(text_bound(move || front().body).line_clamp(2))
                            .child(show(
                                move || rows.with(|r| r.len() > 1),
                                move || muted(move || format!("{} more", rows.with(|r| r.len().saturating_sub(1)))),
                            ))
                    },
                ))
                .child(show(
                    move || expanded.get().unwrap_or(false),
                    move || {
                        let list = ListState::new(105.0);
                        list.fit_rows(Some(410.0));
                        col(8.0)
                            .named("lock-notification-expanded")
                            .max_height(470.0)
                            .min_height(0.0)
                            .track_focus(first)
                            .tab_stop(false)
                            .child(
                                windowed(
                                    list,
                                    rows,
                                    |n| &n.id,
                                    move |n| {
                                        panel(6.0)
                                            .named("lock-notification-card")
                                            .child(
                                                row(6.0)
                                                    .child(slot(move || n.with(|n| n.icon.clone())))
                                                    .child(
                                                        text_bound(move || n.with(|n| n.app.clone())).font_weight(600),
                                                    )
                                                    .child(
                                                        text_bound(move || {
                                                            n.with(|n| {
                                                                match n.status {
                                                                    NotificationStatus::Success => "✓",
                                                                    NotificationStatus::Error => "×",
                                                                    NotificationStatus::Attention => "!",
                                                                }
                                                                .into()
                                                            })
                                                        })
                                                        .text_color(move || {
                                                            n.with(|n| match n.status {
                                                                NotificationStatus::Success => c.get().status.green.fg,
                                                                NotificationStatus::Error => c.get().status.red.fg,
                                                                NotificationStatus::Attention => {
                                                                    c.get().status.amber.fg
                                                                }
                                                            })
                                                        }),
                                                    )
                                                    .child(div().flex_grow(1.0))
                                                    .child(muted(move || n.with(|n| n.time.clone()))),
                                            )
                                            .child(text_bound(move || n.with(|n| n.body.clone())))
                                            .child(dynamic_view(
                                                move || {
                                                    n.with(|n| {
                                                        n.actions.iter().map(|a| a.label.clone()).collect::<Vec<_>>()
                                                    })
                                                },
                                                move |labels| {
                                                    row(5.0).children(labels.iter().cloned().enumerate().map(
                                                        |(i, label)| {
                                                            button(
                                                                "lock-notification-action",
                                                                move || label.clone(),
                                                                move || {
                                                                    n.with(|n| {
                                                                        n.actions
                                                                            .get(i)
                                                                            .is_none_or(|a| a.on_select.is_none())
                                                                    })
                                                                },
                                                                move || {
                                                                    let id = n.with_untracked(|n| n.id.clone());
                                                                    if let Some(cb) = latest.now(|p| {
                                                                        p.notifications
                                                                            .iter()
                                                                            .find(|n| n.id == id)
                                                                            .and_then(|n| n.actions.get(i))
                                                                            .and_then(|a| a.on_select.clone())
                                                                    }) {
                                                                        cb.call(());
                                                                    }
                                                                },
                                                            )
                                                        },
                                                    ))
                                                },
                                            ))
                                    },
                                )
                                .min_height(0.0),
                            )
                            .child(button(
                                "lock-notification-show-less",
                                || "Show less".into(),
                                || false,
                                move || open(false),
                            ))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.controls),
                    move || {
                        row(0.0)
                            .justify_content(Justify::Between)
                            .aria_hidden(true)
                            .child(panel(0.0).radius(22.0).child(text("◉")))
                            .child(panel(0.0).radius(22.0).child(text("▣")))
                    },
                ))
                .child(crate::agents::parts::announcer("lock-notification-status", move || {
                    notice.get()
                })),
        )
    })
    .into_element()
}
