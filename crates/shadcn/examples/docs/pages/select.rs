use gui::prelude::*;
use gui::{Bind, Div, Modifiers, NamedKey, ScenarioError, Signal, div, text};
use shadcn::{ContentCx, SelectContent, SelectCx, SelectModel, SelectSize, select, theme};

use crate::{MOTION_MS, Render, Shot, demo, motion_frames, page, section};

const FRUITS: [(&str, &str); 5] = [
    ("apple", "Apple"),
    ("banana", "Banana"),
    ("blueberry", "Blueberry"),
    ("grapes", "Grapes"),
    ("pineapple", "Pineapple"),
];

/// SelectScrollable's regions and their time zones.
const ZONES: [(&str, &[(&str, &str)]); 5] = [
    (
        "North America",
        &[
            ("est", "Eastern Standard Time (EST)"),
            ("cst", "Central Standard Time (CST)"),
            ("mst", "Mountain Standard Time (MST)"),
            ("pst", "Pacific Standard Time (PST)"),
            ("akst", "Alaska Standard Time (AKST)"),
            ("hst", "Hawaii Standard Time (HST)"),
        ],
    ),
    (
        "Europe & Africa",
        &[
            ("gmt", "Greenwich Mean Time (GMT)"),
            ("cet", "Central European Time (CET)"),
            ("eet", "Eastern European Time (EET)"),
            ("west", "Western European Summer Time (WEST)"),
            ("cat", "Central Africa Time (CAT)"),
            ("eat", "East Africa Time (EAT)"),
        ],
    ),
    (
        "Asia",
        &[
            ("msk", "Moscow Time (MSK)"),
            ("ist", "India Standard Time (IST)"),
            ("cst_china", "China Standard Time (CST)"),
            ("jst", "Japan Standard Time (JST)"),
            ("kst", "Korea Standard Time (KST)"),
            ("ist_indonesia", "Indonesia Central Standard Time (WITA)"),
        ],
    ),
    (
        "Australia & Pacific",
        &[
            ("awst", "Australian Western Standard Time (AWST)"),
            ("acst", "Australian Central Standard Time (ACST)"),
            ("aest", "Australian Eastern Standard Time (AEST)"),
            ("nzst", "New Zealand Standard Time (NZST)"),
            ("fjt", "Fiji Time (FJT)"),
        ],
    ),
    (
        "South America",
        &[
            ("art", "Argentina Time (ART)"),
            ("bot", "Bolivia Time (BOT)"),
            ("brt", "Brasilia Time (BRT)"),
            ("clt", "Chile Standard Time (CLT)"),
        ],
    ),
];

/// The fruits' list: one group, labelled.
fn fruits<M: SelectModel>(cx: SelectCx<M>) -> SelectContent<M> {
    cx.content(|c| {
        [c.group(|g| {
            std::iter::once(g.label("Fruits").into_element())
                .chain(FRUITS.map(|(v, l)| g.item(v, l).into_element()))
                .collect::<Vec<_>>()
        })]
    })
}

/// A labelled group of `items` (value, label).
fn zone_group<M: SelectModel>(c: ContentCx<M>, region: &str, items: &[(&str, &str)]) -> Div {
    c.group(|g| {
        std::iter::once(g.label(region).into_element())
            .chain(items.iter().map(|(v, l)| g.item(*v, *l).into_element()))
            .collect::<Vec<_>>()
    })
}

pub fn render() -> Render {
    let fruit = Signal::labeled("fruit", None::<String>);
    let small = Signal::labeled("timezone", Some("est".to_owned()));
    Box::new(move || {
        let t = theme();
        let zones = |cx: SelectCx<Option<String>>| {
            cx.content(|c| {
                [
                    c.group(|g| {
                        [
                            g.label("North America").into_element(),
                            g.item("est", "Eastern Standard Time (EST)").into_element(),
                            g.item("cst", "Central Standard Time (CST)").into_element(),
                            g.item("pst", "Pacific Standard Time (PST)")
                                .disabled(true)
                                .into_element(),
                        ]
                    }),
                    c.separator(),
                    c.group(|g| {
                        [
                            g.label("Europe & Africa").into_element(),
                            g.item("gmt", "Greenwich Mean Time (GMT)").into_element(),
                            g.item("cet", "Central European Time (CET)").into_element(),
                        ]
                    }),
                ]
            })
        };
        page(
            "Select",
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(24.0)
                .child(demo(
                    "SelectDemo.vue",
                    select(fruit, |cx| {
                        [cx.value("Select a fruit").into_element(), fruits(cx).into_element()]
                    })
                    .width(180.0),
                ))
                .child(demo(
                    "SelectMultipleDemo.vue",
                    select(Bind::<Vec<String>>::default(), |cx| {
                        [cx.value("Select a fruit").into_element(), fruits(cx).into_element()]
                    })
                    .width(180.0),
                ))
                .child(demo(
                    "SelectScrollable.vue",
                    select(Bind::<Option<String>>::default(), |cx| {
                        [
                            cx.value("Select a timezone").into_element(),
                            cx.content(|c| ZONES.map(|(region, zones)| zone_group(c, region, zones)))
                                .into_element(),
                        ]
                    })
                    .width(280.0),
                ))
                .child(section(
                    "Small, groups, separator, disabled item",
                    div().display(Display::Flex).child(
                        select(small, move |cx| {
                            [cx.value("Select a timezone").into_element(), zones(cx).into_element()]
                        })
                        .size(SelectSize::Sm)
                        .width(280.0),
                    ),
                ))
                .child(
                    text(format!(
                        "Fruit: {}. Timezone: {}.",
                        fruit.get().unwrap_or_default(),
                        small.get().unwrap_or_default()
                    ))
                    .text_size(14.0)
                    .line_height(20.0)
                    .text_color(t.muted_foreground),
                ),
        )
    })
}

fn key(s: &mut Shot, k: NamedKey) {
    s.press(k, Modifiers::default());
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    motion_frames(s, "opening", &MOTION_MS, |s| s.click_text("Select a fruit"))?;
    motion_frames(s, "closing", &MOTION_MS, |s| {
        s.press(NamedKey::Escape, Modifiers::default());
        Ok(())
    })?;
    s.click_text("Select a fruit")?;
    s.frame("open")?;
    let (x, y) = s.locate("Banana")?;
    s.hover(x, y);
    s.frame("hover banana")?;
    key(s, NamedKey::ArrowDown);
    s.frame("arrow down")?;
    key(s, NamedKey::Enter);
    s.frame("enter picks blueberry")?;
    s.click_text("Blueberry")?;
    s.settle()?;
    s.frame("reopen highlights the chosen")?;
    s.type_text("p");
    s.frame("typeahead p")?;
    key(s, NamedKey::Escape);
    s.frame("escape closes")?;
    s.click_text("Eastern Standard Time (EST)")?;
    s.frame("small open")?;
    s.click_text("Greenwich Mean Time (GMT)")?;
    s.frame("picked gmt")?;
    // A pick, then a click on what lay under the list once the next frame
    // shows it gone (the multiple select's trigger). Input lands as the
    // pixels show (ADR-0033, `presented_routing`): with no frame between,
    // the click would land on the closed list still on screen, which
    // takes nothing.
    s.click_text("Blueberry")?;
    s.settle()?;
    s.click_text("Pineapple")?;
    s.settle()?;
    s.click_text("Select a fruit")?;
    s.frame("pick then click")?;
    key(s, NamedKey::Escape);
    // Its list gone from the screen before the trigger is clicked again.
    s.settle()?;
    // `multiple` (the first select shows Blueberry by now): each pick
    // toggles and the list stays open.
    s.click_text("Select a fruit")?;
    s.frame("multiple open")?;
    s.click_text("Apple")?;
    s.click_text("Grapes")?;
    s.frame("apple and grapes, still open")?;
    key(s, NamedKey::Escape);
    s.frame("multiple shows both")?;
    s.click_text("Select a timezone")?;
    s.frame("scrollable open")?;
    Ok(())
}
