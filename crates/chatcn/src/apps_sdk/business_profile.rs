//! Business profile for an app response.

use super::widget_skeletons::{action, card, column, heading, line, row};
use crate::agents::parts::Latest;
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Signal};
use gui::{Computed, Element};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BusinessProfileAction {
    /// id value.
    pub id: String,
    /// label value.
    pub label: String,
    /// icon value.
    pub icon: Option<gui::Icon>,
    /// href value.
    pub href: Option<String>,
    /// on click value.
    pub on_click: Option<Callback<()>>,
    /// primary value.
    pub primary: bool,
}
impl BusinessProfileAction {
    setters!(id: String, label: String, icon: Option<gui::Icon>, href: Option<String>, on_click: Option<Callback<()>>, primary: bool);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BusinessProfileDetail {
    /// id value.
    pub id: String,
    /// label value.
    pub label: String,
    /// value value.
    pub value: String,
    /// href value.
    pub href: Option<String>,
    /// copy value.
    pub copy: bool,
}
impl BusinessProfileDetail {
    setters!(id: String, label: String, value: String, href: Option<String>, copy: bool);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BusinessProfileHours {
    /// day value.
    pub day: u8,
    /// open value.
    pub open: u16,
    /// close value.
    pub close: u16,
}
impl BusinessProfileHours {
    setters!(day: u8, open: u16, close: u16);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BusinessProfileLocalTime {
    /// day value.
    pub day: u8,
    /// minute value.
    pub minute: u16,
}
impl BusinessProfileLocalTime {
    setters!(day: u8, minute: u16);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BusinessProfileProps {
    /// kind setting.
    pub kind: BusinessProfileKind,
    /// name setting.
    pub name: String,
    /// subtitle setting.
    pub subtitle: String,
    /// image setting.
    pub image: Option<gui::ImageSource>,
    /// cover setting.
    pub cover: Option<gui::ImageSource>,
    /// verified setting.
    pub verified: bool,
    /// rating setting.
    pub rating: Option<f32>,
    /// review count setting.
    pub review_count: Option<u64>,
    /// facts setting.
    pub facts: Vec<String>,
    /// actions setting.
    pub actions: Vec<BusinessProfileAction>,
    /// details setting.
    pub details: Vec<BusinessProfileDetail>,
    /// hours setting.
    pub hours: Vec<BusinessProfileHours>,
    /// time zone setting.
    pub time_zone: String,
    /// now setting.
    pub now: Option<std::time::SystemTime>,
    /// locale setting.
    pub locale: String,
    /// local time setting.
    pub local_time: Option<BusinessProfileLocalTime>,
    /// on open link setting.
    pub on_open_link: Option<Callback<String, ()>>,
    /// hours label setting.
    pub hours_label: String,
    /// verified label setting.
    pub verified_label: String,
}
impl Default for BusinessProfileProps {
    fn default() -> Self {
        Self {
            kind: Default::default(),
            name: "Business".to_owned(),
            subtitle: "".to_owned(),
            image: Default::default(),
            cover: Default::default(),
            verified: Default::default(),
            rating: Default::default(),
            review_count: Default::default(),
            facts: Default::default(),
            actions: Default::default(),
            details: Default::default(),
            hours: Default::default(),
            time_zone: "UTC".to_owned(),
            now: Default::default(),
            locale: "en".to_owned(),
            local_time: Default::default(),
            on_open_link: None,
            hours_label: "Hours".to_owned(),
            verified_label: "Verified".to_owned(),
        }
    }
}
impl BusinessProfileProps {
    setters!(kind: BusinessProfileKind, name: String, subtitle: String, image: Option<gui::ImageSource>, cover: Option<gui::ImageSource>, verified: bool, rating: Option<f32>, review_count: Option<u64>, facts: Vec<String>, actions: Vec<BusinessProfileAction>, details: Vec<BusinessProfileDetail>, hours: Vec<BusinessProfileHours>, time_zone: String, now: Option<std::time::SystemTime>, locale: String, local_time: Option<BusinessProfileLocalTime>, hours_label: String, verified_label: String);
    /// Install the on open link handler.
    #[must_use]
    pub fn on_open_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_link = Some(Callback::new(f));
        self
    }
}

/// The subject of the profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BusinessProfileKind {
    /// A business or place.
    #[default]
    Company,
    /// A person.
    Person,
}

fn clock_label(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// Build the business profile.
pub fn business_profile<M>(props: impl IntoValue<BusinessProfileProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let hours = Signal::new(false);
        let copy = crate::hooks::use_copy();
        let tick = crate::agents::parts::use_now(std::time::Duration::from_secs(60), move || {
            p.with(|p| p.now.is_none() && p.local_time.is_none())
        });
        let local = move || {
            p.with(|p| {
                p.local_time.clone().or_else(|| {
                    let zone = crate::composer::ScheduleZone::common()
                        .into_iter()
                        .find(|z| z.name == p.time_zone)?;
                    let _ = tick.get();
                    let now = p.now.unwrap_or_else(gui::clock::wall_time);
                    let seconds = zone.local_seconds(crate::composer::zone::seconds_of(now));
                    Some(BusinessProfileLocalTime {
                        day: u8::try_from(seconds.div_euclid(86400).saturating_add(4).rem_euclid(7)).ok()?,
                        minute: u16::try_from(seconds.div_euclid(60).rem_euclid(1440)).ok()?,
                    })
                })
            })
        };
        let picture = move |cover: bool| {
            gui::component::dynamic_view(
                move || crate::agents::parts::Pic(p.with(|p| if cover { p.cover.clone() } else { p.image.clone() })),
                move |picture| {
                    gui::div().children(picture.0.clone().map(|image| {
                        gui::image(image)
                            .width(if cover { gui::prelude::pct(100.0) } else { px(44.0) })
                            .height(if cover { 110.0 } else { 44.0 })
                            .aria_hidden(true)
                    }))
                },
            )
        };
        let open = move |url| {
            if let Some(f) = source.now(|p| p.on_open_link.clone()) {
                let _ = f.call(url);
            }
        };

        card("business-profile")
            .child(picture(true))
            .child(
                row().child(picture(false)).child(
                    column()
                        .child(heading(move || p.with(|p| p.name.clone())))
                        .child(line(move || p.with(|p| p.subtitle.clone())))
                        .child(show(
                            move || p.with(|p| p.verified),
                            move || line(move || p.with(|p| p.verified_label.clone())),
                        )),
                ),
            )
            .child(line(move || {
                p.with(|p| {
                    let mut parts = p.facts.clone();
                    parts.extend(p.rating.filter(|n| n.is_finite()).map(|n| format!("★ {n:.1}")));
                    parts.extend(p.review_count.map(|n| format!("{n} reviews")));
                    parts.join(" · ")
                })
            }))
            .child(
                line(move || {
                    p.with(|p| {
                        let Some(t) = local() else {
                            return p.time_zone.clone();
                        };
                        if p.kind == BusinessProfileKind::Person {
                            return format!("{} local time · {}", clock_label(t.minute), p.time_zone);
                        }
                        if p.hours.is_empty() {
                            return String::new();
                        }
                        let open = p.hours.iter().any(|h| {
                            if h.open < h.close {
                                h.day == t.day && (h.open..h.close).contains(&t.minute)
                            } else if h.open > h.close {
                                h.day == t.day && t.minute >= h.open
                                    || (h.day.wrapping_add(1)) % 7 == t.day && t.minute < h.close
                            } else {
                                false
                            }
                        });
                        if open { "Open now".into() } else { "Closed now".into() }
                    })
                })
                .named("business-profile-status"),
            )
            .child(row().child(each(
                move || p.with(|p| p.actions.iter().take(4).cloned().collect::<Vec<_>>()),
                |a| a.id.clone(),
                move |item| {
                    let label = item;
                    let state = item;
                    action(
                        "business-profile-action",
                        move || label.with_item(|a| a.label.clone()),
                        move || {
                            let a = item.item_untracked();
                            if let Some(f) = a.on_click {
                                let _ = f.call(());
                            } else if let Some(url) = a.href {
                                open(url);
                            }
                        },
                    )
                    .disabled(move || {
                        state.with_item(|a| {
                            a.on_click.is_none() && (a.href.is_none() || p.with(|p| p.on_open_link.is_none()))
                        })
                    })
                },
            )))
            .child(column().child(each(
                move || p.with(|p| p.details.clone()),
                |d| d.id.clone(),
                move |item| {
                    let detail = item;
                    let link = item;
                    let available = item;
                    let copyable = item;
                    row()
                        .child(line(move || item.with_item(|d| format!("{} · {}", d.label, d.value))))
                        .child(show(
                            move || available.with_item(|d| d.href.is_some()) && p.with(|p| p.on_open_link.is_some()),
                            move || {
                                action(
                                    "business-profile-link",
                                    || "Open link".into(),
                                    move || {
                                        if let Some(url) = link.with_item(|d| d.href.clone()) {
                                            open(url);
                                        }
                                    },
                                )
                            },
                        ))
                        .child(show(
                            move || copyable.with_item(|d| d.copy),
                            move || {
                                action(
                                    "business-profile-copy",
                                    move || if copy.copied() { "Copied".into() } else { "Copy".into() },
                                    move || {
                                        copy.copy(detail.with_item(|d| d.value.clone()));
                                    },
                                )
                            },
                        ))
                },
            )))
            .child(show(
                move || p.with(|p| !p.hours.is_empty()),
                move || {
                    column()
                        .child(
                            action(
                                "business-profile-hours",
                                move || p.with(|p| p.hours_label.clone()),
                                move || hours.set(!hours.get_untracked()),
                            )
                            .aria_expanded(move || Some(hours.get())),
                        )
                        .child(show(
                            move || hours.get(),
                            move || {
                                column().child(each(
                                    move || p.with(|p| p.hours.clone()),
                                    |h| (h.day, h.open, h.close),
                                    |item| {
                                        line(move || {
                                            item.with_item(|h| {
                                                let day = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
                                                    .get(usize::from(h.day))
                                                    .copied()
                                                    .unwrap_or("Unknown day");
                                                format!("{day} · {}–{}", clock_label(h.open), clock_label(h.close))
                                            })
                                        })
                                    },
                                ))
                            },
                        ))
                },
            ))
            .into_element()
    })
    .into_element()
}

impl Eq for BusinessProfileAction {}
