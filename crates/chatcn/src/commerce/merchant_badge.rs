//! Merchant badge: inline, the store's mark (given, or a monogram), its name and what its trust means in words; it
//! opens a popover with the full card. The site writes the part someone had to register in full ink and the rest in
//! gray, so `shop.northfold.co` and `northfold-outlet.shop` read differently at a glance. A warning turns the badge
//! into a plain Check this store and puts the warning behind a red rule.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Icon, Interaction, Role, Signal, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{Latest, col, review_count, row, stars};
use crate::theme::{ChatcnHandle, use_chatcn};

/// How far the store is trusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Trust {
    /// Its identity was confirmed.
    Verified,
    /// Nobody checked it.
    #[default]
    Unverified,
    /// Something is wrong with it.
    Warning,
}

/// Inline badge or the card on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MerchantLayout {
    /// A badge in text that opens the card.
    #[default]
    Inline,
    /// The card.
    Card,
}

/// A fact about the store: "Ships from", "Portland, OR".
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MerchantFact {
    /// What it is.
    pub label: String,
    /// Its value.
    pub value: String,
}

impl MerchantFact {
    /// `label`: `value`.
    #[must_use]
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// A policy link.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MerchantPolicy {
    /// Its name.
    pub label: String,
    /// Where it goes.
    pub href: String,
}

impl MerchantPolicy {
    /// `label` at `href`.
    #[must_use]
    pub fn new(label: impl Into<String>, href: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            href: href.into(),
        }
    }
}

/// Every string the badge writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MerchantBadgeLabels {
    /// "About".
    pub about: String,
    /// "Verified".
    pub verified: String,
    /// "Not verified".
    pub unverified: String,
    /// "Check this store".
    pub check: String,
    /// "Verified by".
    pub verified_by: String,
    /// "since".
    pub since: String,
    /// "We couldn't confirm who runs this store. Pay with buyer protection."
    pub unverified_advice: String,
    /// "Secure connection".
    pub secure: String,
    /// "Site".
    pub site: String,
    /// "reviews".
    pub reviews: String,
    /// "Policies".
    pub policies: String,
}

impl Default for MerchantBadgeLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            about: s("About"),
            verified: s("Verified"),
            unverified: s("Not verified"),
            check: s("Check this store"),
            verified_by: s("Verified by"),
            since: s("since"),
            unverified_advice: s("We couldn't confirm who runs this store. Pay with buyer protection."),
            secure: s("Secure connection"),
            site: s("Site"),
            reviews: s("reviews"),
            policies: s("Policies"),
        }
    }
}

/// A merchant badge.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MerchantBadgeProps {
    /// The store's name.
    pub name: String,
    /// Its site's host.
    pub domain: Option<String>,
    /// Its mark: an image; default a monogram.
    pub logo: Option<gui::ImageSource>,
    /// How far it is trusted.
    pub trust: Trust,
    /// Who checked it.
    pub verified_by: Option<String>,
    /// Since when.
    pub since: Option<String>,
    /// What is wrong, for `Warning`.
    pub warning: Option<String>,
    /// Stars out of five.
    pub rating: Option<f64>,
    /// How many reviews.
    pub review_count: Option<u64>,
    /// Ships from, returns, support.
    pub facts: Vec<MerchantFact>,
    /// Policy links.
    pub policies: Vec<MerchantPolicy>,
    /// Open a policy link.
    pub on_open_url: Option<Callback<String>>,
    /// Badge or card.
    pub layout: MerchantLayout,
    /// The card is open at mount.
    pub default_open: bool,
    /// Every string.
    pub labels: MerchantBadgeLabels,
}

impl Default for MerchantBadgeProps {
    fn default() -> Self {
        Self {
            name: String::new(),
            domain: None,
            logo: None,
            trust: Trust::Unverified,
            verified_by: None,
            since: None,
            warning: None,
            rating: None,
            review_count: None,
            facts: Vec::new(),
            policies: Vec::new(),
            on_open_url: None,
            layout: MerchantLayout::Inline,
            default_open: false,
            labels: MerchantBadgeLabels::default(),
        }
    }
}

impl MerchantBadgeProps {
    /// A badge for `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    setters!(
        name: String,
        domain: Option<String>,
        logo: Option<gui::ImageSource>,
        trust: Trust,
        verified_by: Option<String>,
        since: Option<String>,
        warning: Option<String>,
        rating: Option<f64>,
        review_count: Option<u64>,
        facts: Vec<MerchantFact>,
        policies: Vec<MerchantPolicy>,
        layout: MerchantLayout,
        default_open: bool,
        labels: MerchantBadgeLabels,
    );

    /// A policy link calls `f` with its address.
    #[must_use]
    pub fn on_open_url(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_url = Some(Callback::new(f));
        self
    }

    /// The trust in words.
    #[must_use]
    pub fn trust_words(&self) -> String {
        match self.trust {
            Trust::Verified => self.labels.verified.clone(),
            Trust::Unverified => self.labels.unverified.clone(),
            Trust::Warning => self.labels.check.clone(),
        }
    }

    /// The badge's name: "About Northfold Supply, Verified".
    #[must_use]
    pub fn badge_name(&self) -> String {
        format!("{} {}, {}", self.labels.about, self.name, self.trust_words())
    }
}

/// A host split where the registered part starts: `("shop.", "northfold.co")`. Two-part public suffixes such as
/// `co.uk` keep three labels.
#[must_use]
pub fn split_host(host: &str) -> (String, String) {
    let host = host.trim().trim_start_matches("https://").trim_start_matches("http://");
    let host = host.split('/').next().unwrap_or_default();
    let labels: Vec<&str> = host.split('.').collect();
    let n = labels.len();
    let two_part = [
        "co.uk", "com.au", "co.nz", "co.jp", "com.br", "org.uk", "ac.uk", "co.in",
    ];
    let tail2 = labels
        .get(n.saturating_sub(2)..)
        .map(|t| t.join("."))
        .unwrap_or_default();
    let keep = if two_part.contains(&tail2.as_str()) { 3 } else { 2 };
    if n <= keep {
        return (String::new(), host.to_owned());
    }
    let cut = n.saturating_sub(keep);
    let head = labels.get(..cut).map(|h| h.join(".")).unwrap_or_default();
    let reg = labels.get(cut..).map(|r| r.join(".")).unwrap_or_default();
    (format!("{head}."), reg)
}

fn monogram(c: ChatcnHandle, name: &str, size: f32) -> Div {
    let letter: String = name
        .chars()
        .find(|ch| ch.is_alphanumeric())
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect();
    div()
        .aria_hidden(true)
        .flex_shrink(0.0)
        .size(size)
        .radius(move || c.get().radius.sm)
        .background(move || c.get().fill_active)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .text_size(size * 0.55)
        .font_weight(600)
        .child(gui::text(letter))
}

/// A logo as a view's key: an image is equal only to itself (shared pixels), which is a full equivalence.
#[derive(Clone, Debug, PartialEq)]
struct Logo(Option<gui::ImageSource>);

impl Eq for Logo {}

fn mark(c: ChatcnHandle, data: Computed<MerchantBadgeProps>, size: f32) -> Element {
    gui::component::dynamic_view(
        move || data.with(|p| (Logo(p.logo.clone()), p.name.clone())),
        move |(Logo(logo), name): &(Logo, String)| match logo {
            Some(src) => gui::image(src.clone())
                .size(size)
                .radius(4.0)
                .aria_hidden(true)
                .into_element(),
            None => monogram(c, name, size).into_element(),
        },
    )
    .into_element()
}

fn trust_glyph(c: ChatcnHandle, trust: Trust, size: f32) -> Element {
    match trust {
        Trust::Verified => icon(glyphs::shield_check())
            .size(size)
            .aria_hidden(true)
            .text_color(move || c.get().status.green.fg)
            .into_element(),
        Trust::Unverified => icon(glyphs::shield())
            .size(size)
            .aria_hidden(true)
            .text_color(move || c.get().fg_subtle)
            .into_element(),
        Trust::Warning => icon(Icon::TriangleAlert)
            .size(size)
            .aria_hidden(true)
            .text_color(move || c.get().status.red.fg)
            .into_element(),
    }
}

/// A merchant badge showing `props` (a value, or a closure).
pub fn merchant_badge<M>(props: impl IntoValue<MerchantBadgeProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        gui::component::dynamic_view(
            move || data.with(|p| p.layout),
            move |l: &MerchantLayout| match l {
                MerchantLayout::Card => card(c, data, latest).into_element(),
                MerchantLayout::Inline => badge(c, data, latest),
            },
        )
        .into_element()
    })
    .into_element()
}

fn badge(c: ChatcnHandle, data: Computed<MerchantBadgeProps>, latest: Latest<MerchantBadgeProps>) -> Element {
    let open = Signal::new(gui::untrack(|| data.with(|p| p.default_open)));
    let i = Interaction::new();
    let warn = move || data.with(|p| p.trust == Trust::Warning);
    let trigger = div()
        .named("merchant-badge")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(move || Some(data.with(MerchantBadgeProps::badge_name)))
        .aria_expanded(move || Some(open.get()))
        .display(Display::Flex)
        .inline(true)
        .align_items(Align::Center)
        .gap(4.0)
        .padding_x(6.0)
        .height(22.0)
        .radius(move || c.get().radius.sm)
        .border(1.0)
        .border_color(move || if warn() { c.get().status.red.fg } else { c.get().border })
        .background(move || {
            if warn() {
                c.get().status.red.bg
            } else if i.hovered() || open.get() {
                c.get().fill_hover
            } else {
                c.get().fill
            }
        })
        .cursor(Cursor::Pointer)
        .text_size(12.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .transition(Properties::COLORS)
        .duration_ms(crate::motion::FAST * 1000.0)
        .child(gui::component::dynamic_view(warn, move |w: &bool| {
            if *w {
                row(4.0)
                    .text_color(move || c.get().status.red.fg)
                    .child(trust_glyph(c, Trust::Warning, 12.0))
                    .child(text_bound(move || data.with(|p| p.labels.check.clone())).font_weight(500))
                    .into_element()
            } else {
                row(4.0)
                    .child(mark(c, data, 14.0))
                    .child(text_bound(move || data.with(|p| p.name.clone())).font_weight(500))
                    .child(gui::component::dynamic_view(
                        move || data.with(|p| p.trust),
                        move |t: &Trust| trust_glyph(c, *t, 12.0),
                    ))
                    .into_element()
            }
        }));
    crate::primitives::popover::popover(trigger, move |p| p.width(300.0).child(card_body(c, data, latest)))
        .open(open)
        .into_element()
}

fn card(c: ChatcnHandle, data: Computed<MerchantBadgeProps>, latest: Latest<MerchantBadgeProps>) -> Div {
    div()
        .named("merchant-badge-card")
        .role(Role::Group)
        .aria_label(move || Some(data.with(|p| p.name.clone())))
        .width(pct(100.0))
        .max_width(320.0)
        .padding(14.0)
        .radius(move || c.get().radius.xl)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .child(card_body(c, data, latest))
}

fn card_body(c: ChatcnHandle, data: Computed<MerchantBadgeProps>, latest: Latest<MerchantBadgeProps>) -> Div {
    let trust_line = move || {
        data.with(|p| match p.trust {
            Trust::Verified => {
                let mut s = p.labels.verified.clone();
                if let Some(by) = &p.verified_by {
                    s = format!("{} {by}", p.labels.verified_by);
                }
                if let Some(since) = &p.since {
                    s = format!("{s} {} {since}", p.labels.since);
                }
                s
            }
            Trust::Unverified => format!("{}. {}", p.labels.unverified, p.labels.unverified_advice),
            Trust::Warning => p.labels.check.clone(),
        })
    };
    col(10.0)
        .text_size(13.0)
        .text_color(move || c.get().fg)
        .child(
            row(10.0).child(mark(c, data, 32.0)).child(
                col(2.0)
                    .min_width(0.0)
                    .child(
                        text_bound(move || data.with(|p| p.name.clone()))
                            .role(Role::Heading)
                            .aria_level(3_usize)
                            .font_weight(600),
                    )
                    .child(
                        row(4.0)
                            .named("merchant-badge-trust")
                            .align_items(Align::Start)
                            .text_size(12.0)
                            .text_color(move || {
                                data.with(|p| match p.trust {
                                    Trust::Verified => c.get().status.green.fg,
                                    Trust::Unverified => c.get().fg_muted,
                                    Trust::Warning => c.get().status.red.fg,
                                })
                            })
                            .child(gui::component::dynamic_view(
                                move || data.with(|p| p.trust),
                                move |t: &Trust| trust_glyph(c, *t, 13.0),
                            ))
                            .child(text_bound(trust_line)),
                    ),
            ),
        )
        .child(show(
            move || data.with(|p| p.trust == Trust::Warning && p.warning.is_some()),
            move || {
                div()
                    .named("merchant-badge-warning")
                    .role(Role::Alert)
                    .padding_x(10.0)
                    .padding_y(6.0)
                    .border_left(2.0)
                    .border_color(move || c.get().status.red.fg)
                    .text_color(move || c.get().status.red.fg)
                    .text_size(12.0)
                    .child(text_bound(move || data.with(|p| p.warning.clone().unwrap_or_default())))
            },
        ))
        .child(show(
            move || data.with(|p| p.domain.is_some()),
            move || {
                let host = move || data.with(|p| p.domain.clone().unwrap_or_default());
                row(4.0)
                    .named("merchant-badge-site")
                    .aria_label(move || {
                        Some(data.with(|p| format!("{}, {}, {}", p.labels.secure, p.labels.site, host())))
                    })
                    .text_size(12.0)
                    .child(
                        icon(glyphs::lock())
                            .size(12.0)
                            .aria_hidden(true)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        row(0.0)
                            .aria_hidden(true)
                            .child(text_bound(move || split_host(&host()).0).text_color(move || c.get().fg_subtle))
                            .child(text_bound(move || split_host(&host()).1).font_weight(500)),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| p.rating.is_some()),
            move || {
                row(6.0)
                    .named("merchant-badge-rating")
                    .aria_label(move || {
                        Some(data.with(|p| {
                            let r = p.rating.unwrap_or_default();
                            match p.review_count {
                                Some(n) => format!("{r:.1} out of 5, {} {}", review_count(n), p.labels.reviews),
                                None => format!("{r:.1} out of 5"),
                            }
                        }))
                    })
                    .text_size(12.0)
                    .child(stars(c, move || data.with(|p| p.rating.unwrap_or_default())))
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                let r = p.rating.unwrap_or_default();
                                match p.review_count {
                                    Some(n) => format!("{r:.1} · {} {}", review_count(n), p.labels.reviews),
                                    None => format!("{r:.1}"),
                                }
                            })
                        })
                        .aria_hidden(true)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_muted),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| !p.facts.is_empty()),
            move || {
                col(4.0)
                    .role(Role::DescriptionList)
                    .text_size(12.0)
                    .child(gui::component::each(
                        move || data.with(|p| p.facts.clone()),
                        |f: &MerchantFact| f.label.clone(),
                        move |r: gui::component::Row<MerchantFact, String>| {
                            row(8.0)
                                .justify_content(Justify::Between)
                                .child(
                                    text_bound(move || r.with_item(|f| f.label.clone()))
                                        .role(Role::Term)
                                        .text_color(move || c.get().fg_muted),
                                )
                                .child(text_bound(move || r.with_item(|f| f.value.clone())).role(Role::Definition))
                        },
                    ))
            },
        ))
        .child(show(
            move || data.with(|p| !p.policies.is_empty()),
            move || {
                row(4.0)
                    .named("merchant-badge-policies")
                    .role(Role::Navigation)
                    .aria_label(move || Some(data.with(|p| p.labels.policies.clone())))
                    .flex_wrap(true)
                    .child(gui::component::each(
                        move || data.with(|p| p.policies.clone()),
                        |p: &MerchantPolicy| p.label.clone(),
                        move |r: gui::component::Row<MerchantPolicy, String>| {
                            button(ButtonVariant::Link, ButtonSize::Xs)
                                .named("merchant-badge-policy")
                                .role(Role::Link)
                                .on_click(move |_| {
                                    let href = r.with_item(|p| p.href.clone());
                                    if let Some(cb) = latest.now(|p| p.on_open_url.clone()) {
                                        let _ = cb.call(href);
                                    }
                                })
                                .child(text_bound(move || r.with_item(|p| p.label.clone())))
                                .into_div()
                        },
                    ))
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_split_at_the_registered_name() {
        assert_eq!(
            split_host("shop.northfold.co"),
            ("shop.".to_owned(), "northfold.co".to_owned())
        );
        assert_eq!(
            split_host("northfold-outlet.shop"),
            (String::new(), "northfold-outlet.shop".to_owned())
        );
        assert_eq!(
            split_host("www.store.co.uk"),
            ("www.".to_owned(), "store.co.uk".to_owned())
        );
        let p = MerchantBadgeProps::new("Northfold Supply").trust(Trust::Verified);
        assert_eq!(p.badge_name(), "About Northfold Supply, Verified");
    }
}
