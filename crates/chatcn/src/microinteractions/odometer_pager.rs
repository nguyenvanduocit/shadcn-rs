//! Odometer pager interaction.

use super::run_check::{button, row, timed_phase};
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{AriaCurrent, Key, NamedKey, Role, Signal, TextField, text_bound};
use gui::{Computed, Element};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct OdometerPagerProps {
    /// page setting.
    pub page: Option<u64>,
    /// default page setting.
    pub default_page: u64,
    /// page count setting.
    pub page_count: u64,
    /// go to setting.
    pub go_to: bool,
    /// on page change setting.
    pub on_page_change: Option<gui::Callback<u64>>,
    /// label setting.
    pub label: String,
}
impl Default for OdometerPagerProps {
    fn default() -> Self {
        Self {
            page: Default::default(),
            default_page: 1,
            page_count: Default::default(),
            go_to: true,
            on_page_change: None,
            label: "Pagination".into(),
        }
    }
}
impl OdometerPagerProps {
    setters!(page: Option<u64>, default_page: u64, page_count: u64, go_to: bool, label: String);
    /// Install the on page change callback.
    #[must_use]
    pub fn on_page_change(mut self, f: impl Fn(u64) + 'static) -> Self {
        self.on_page_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the odometer pager.
pub fn odometer_pager<M>(props: impl IntoValue<OdometerPagerProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_page)));
        let max = move || p.with(|p| p.page_count);
        let page = move || {
            if max() == 0 {
                0
            } else {
                p.with(|p| p.page).unwrap_or_else(|| own.get()).clamp(1, max())
            }
        };
        let previous = Signal::new(0_u64);
        let _old = gui::watch(page, move |_, old| previous.set(*old));
        let (start, tick) = timed_phase(page, |old, new| {
            Some(Duration::from_millis(420 + old.abs_diff(*new).min(29) * 20))
        });
        let change = move |value: u64| {
            if max() == 0 {
                return;
            }
            let value = value.clamp(1, max());
            if page() == value {
                return;
            }
            if source.now(|p| p.page.is_none()) {
                own.set(value);
            }
            if let Some(f) = source.now(|p| p.on_page_change.clone()) {
                let _ = f.call(value);
            }
        };
        let field = TextField::new(gui::untrack(|| page().to_string()));
        let _sync = gui::watch(page, move |n, _| field.set_text(n.to_string()));
        let center = move || if max() >= 7 { page().clamp(3, max() - 2) } else { page() };
        let values = move || {
            let n = max();
            if n <= 7 {
                (1..=n).map(|v| (v, v)).collect::<Vec<_>>()
            } else {
                vec![(0, 1), (1, center() - 1), (2, center()), (3, center() + 1), (4, n)]
            }
        };
        row()
            .named("odometer-pager")
            .role(Role::Navigation)
            .aria_label(move || p.with(|p| p.label.clone()))
            .child(
                button(
                    "odometer-pager-previous",
                    || "Previous".into(),
                    move || change(page().saturating_sub(1)),
                )
                .disabled(move || page() <= 1),
            )
            .child(each(
                values,
                |(key, _)| *key,
                move |item| {
                    let go = move || item.with_item(|(_, value)| *value);
                    let number = move || {
                        let goal = go();
                        let Some(at) = start
                            .get()
                            .filter(|_| !crate::motion::reduced() && max() > 7 && matches!(item.key(), 1..=3))
                        else {
                            return goal;
                        };
                        let old = previous.get().clamp(3, max() - 2);
                        let old = match item.key() {
                            1 => old - 1,
                            2 => old,
                            _ => old + 1,
                        };
                        let duration = 420 + previous.get().abs_diff(page()).min(29) * 20;
                        let ms = tick
                            .get()
                            .saturating_sub(at)
                            .as_millis()
                            .saturating_sub(u128::from(item.key().saturating_sub(1)) * 55);
                        let scaled = u64::try_from(ms.min(u128::from(duration))).unwrap_or(duration);
                        let delta = u128::from(old.abs_diff(goal)) * u128::from(scaled) / u128::from(duration);
                        let offset = u64::try_from(delta).unwrap_or(u64::MAX);
                        if goal >= old {
                            old.saturating_add(offset)
                        } else {
                            old.saturating_sub(offset)
                        }
                    };
                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                        .named("odometer-pager-page")
                        .aria_label(move || format!("Page {}", go()))
                        .child(text_bound(move || number().to_string()))
                        .on_click(move |_| change(go()))
                        .into_div()
                        .aria_current(move || (go() == page()).then_some(AriaCurrent::Page))
                        .background(move || {
                            if go() == page() {
                                c.get().fill_active
                            } else {
                                c.get().card
                            }
                        })
                },
            ))
            .child(
                button(
                    "odometer-pager-next",
                    || "Next".into(),
                    move || change(page().saturating_add(1)),
                )
                .disabled(move || page() >= max()),
            )
            .child(show(
                move || p.with(|p| p.go_to) && max() > 0,
                move || {
                    shadcn::input()
                        .field(field)
                        .named("odometer-pager-goto")
                        .width(72.0)
                        .map(move |el| {
                            el.aria_label("Go to page").on_key_down(move |e| {
                                if e.key != Key::Named(NamedKey::Enter) {
                                    return false;
                                }
                                if field.edit.with_untracked(|e| e.preedit().is_none())
                                    && let Ok(value) = field.text().trim().parse::<u64>()
                                {
                                    change(value);
                                }
                                true
                            })
                        })
                },
            ))
            .into_element()
    })
    .into_element()
}
