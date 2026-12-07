//! Shopping list page: sections, agent additions, a swap note, Buy what's left.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{ShoppingItem, ShoppingListProps, shopping_list};
use crate::gallery::{click_named, example, page_frame};

/// Dinners, Monday to Thursday.
#[must_use]
pub fn dinners() -> Vec<ShoppingItem> {
    let veg = Some("Veg".to_owned());
    let dairy = Some("Dairy".to_owned());
    let grocer = Some("Greengrocer".to_owned());
    let market = Some("Supermarket".to_owned());
    vec![
        ShoppingItem::new("leeks", "Leeks")
            .amount(Some("3".to_owned()))
            .price(Some(1.8))
            .section(veg.clone())
            .store(grocer.clone()),
        ShoppingItem::new("lemons", "Lemons")
            .amount(Some("4".to_owned()))
            .price(Some(1.2))
            .section(veg.clone())
            .store(grocer)
            .checked(true),
        ShoppingItem::new("kale", "Cavolo nero")
            .price(Some(2.0))
            .section(veg)
            .store(market.clone())
            .fresh(true)
            .note(Some("Swapped for spinach: the shop is out of spinach.".to_owned())),
        ShoppingItem::new("feta", "Feta")
            .amount(Some("200 g".to_owned()))
            .price(Some(2.5))
            .section(dairy)
            .store(market)
            .fresh(true),
    ]
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Shopping list",
        "Grouped by section, agent changes marked, a strike as you tick, and one Buy for what is left.",
        [
            example(
                "Shopping list",
                shopping_list(
                    ShoppingListProps::new(dinners())
                        .title(Some("Dinners, Mon to Thu".to_owned()))
                        .currency("GBP".to_owned())
                        .on_add(|title, answer| answer.done(Some(ShoppingItem::new(format!("new-{title}"), title))))
                        .on_buy(|_, reply| reply.done(None)),
                ),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(shopping_list(
                        ShoppingListProps::new(dinners())
                            .currency("GBP".to_owned())
                            .on_buy(|_, reply| reply.failed("The grocer's site is down. Nothing was ordered.")),
                    ))
                    .child(shopping_list(ShoppingListProps::new(
                        dinners().into_iter().map(|i| i.checked(true)).collect(),
                    )))
                    .child(shopping_list(ShoppingListProps::default()))
                    .child(shopping_list(ShoppingListProps::default().loading(true))),
            ),
        ],
    )
    .into_element()
}

/// Tick the first item, then buy the rest.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "shopping-list-item-box")?;
    s.frame("ticked")?;
    click_named(s, "shopping-list-buy")?;
    s.frame("ordered")?;
    Ok(())
}
