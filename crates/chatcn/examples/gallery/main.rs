//! The chatcn gallery: every element chatcn documents in a sidebar by category, the built ones open on their
//! page (`chatcn::gallery`), the rest marked "planned".
//!
//! `cargo run -p chatcn --features gallery --example gallery` opens it in a window: ⌘K (Ctrl+K) searches every
//! element, the sun/moon button switches the scheme, the select picks the theme source (shadcn's own tokens or one
//! of chatcn's ten presets). `-- --dark` starts dark. `-- --shots <dir> [name…] [--dark]` plays each built page's
//! script headless into `<dir>/<name>/` (a PNG per step, its overlay and layout dump beside it).

use std::path::PathBuf;
use std::sync::Arc;

use chatcn::gallery::{self, Entry};
use chatcn::theme::use_chatcn;
use chatcn::{ChatcnTheme, Preset};
use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::{Div, Element, Icon, KeyEvent, RunOptions, Scenario, ScenarioError, Signal, div, icon, text};
use shadcn::{
    ButtonSize, ButtonVariant, CommandItem, CommandSection, Scheme, button, command, command_input, command_list,
    dialog, kbd, native_select, native_select_option,
};

/// musl's allocator serialises every thread on one lock
/// (<https://nickb.dev/blog/default-musl-allocator-considered-harmful-to-performance/>).
#[cfg(target_env = "musl")]
#[global_allocator]
static HEAP: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> Result<(), ScenarioError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dark = args.iter().any(|a| a == "--dark");
    if let Some(at) = args.iter().position(|a| a == "--shots") {
        let mut rest = args.iter().skip(at.saturating_add(1)).filter(|a| !a.starts_with("--"));
        let Some(dir) = rest.next() else {
            eprintln!("usage: gallery --shots <dir> [name…] [--dark]");
            return Ok(());
        };
        let only: Vec<&String> = rest.collect();
        return shots(&PathBuf::from(dir), &only, dark);
    }
    shadcn::run(
        gui::field::app!(),
        "chatcn gallery",
        move |_events| move || themed(dark, shell),
        RunOptions::default(),
    )
}

/// `view` under the shadcn theme (vega) and chatcn's ink preset, the scheme dark when `dark`.
fn themed(dark: bool, view: fn() -> Element) -> Element {
    once::component(move || {
        let (theme, _) = shadcn::install(shadcn::Theme::default(), shadcn::VEGA);
        if dark {
            theme.update(|t| t.scheme = Scheme::Dark);
        }
        chatcn::theme::install(Preset::Ink.into());
        view()
    })
    .into_element()
}

/// Play the script of each built page in `only` (every built page when empty) into `dir/<name>/`.
fn shots(dir: &std::path::Path, only: &[&String], dark: bool) -> Result<(), ScenarioError> {
    for (_, page) in gallery::pages().filter(|(_, p)| only.is_empty() || only.iter().any(|o| *o == p.name)) {
        let render = page.render;
        let out = dir.join(page.name);
        let mut s = Scenario::new(move || themed(dark, render), &out, 960, 640, 2.0)?;
        (page.script)(&mut s)?;
        println!("{}: {}", page.name, out.display());
    }
    for name in only.iter().filter(|o| gallery::page(o).is_none()) {
        eprintln!("{name}: no page built yet");
    }
    Ok(())
}

/// The inventory grouped by category, in its own order.
fn categories() -> Vec<(&'static str, Vec<Entry>)> {
    let mut out: Vec<(&'static str, Vec<Entry>)> = Vec::new();
    for e in gallery::entries() {
        match out.iter_mut().find(|(c, _)| *c == e.category) {
            Some((_, list)) => list.push(e),
            None => out.push((e.category, vec![e])),
        }
    }
    out
}

/// ⌘K on macOS, Ctrl+K elsewhere.
fn is_search_key(e: &KeyEvent) -> bool {
    e.modifiers.primary() && matches!(&e.key, gui::Key::Character(c) if c.eq_ignore_ascii_case("k"))
}

/// The gallery: sidebar, toolbar, the open page, and the search palette.
fn shell() -> Element {
    let c = use_chatcn();
    let first = gallery::pages().next().map_or("send-button", |(_, p)| p.name);
    let route = Signal::labeled("gallery route", first);
    let searching = Signal::labeled("gallery search", false);
    let source = Signal::labeled("gallery theme source", Preset::Ink.name().to_owned());
    let _watch = gui::watch(
        move || source.get(),
        move |name, _| {
            let next = Preset::from_name(name).map_or(ChatcnTheme::Shadcn, ChatcnTheme::Preset);
            use_chatcn().set(next);
        },
    );
    div()
        .named("gallery")
        .size(pct(100.0))
        .display(Display::Flex)
        .background(move || c.get().bg)
        .text_color(move || c.get().fg)
        .on_key_down(move |e| {
            let hit = is_search_key(e);
            if hit {
                searching.update(|s| *s = !*s);
            }
            hit
        })
        .child(sidebar(route))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(toolbar(route, searching, source))
                .child(
                    div()
                        .named("gallery-page")
                        .flex_grow(1.0)
                        .min_height(0.0)
                        .overflow_y(Overflow::Scroll)
                        .child(dynamic_view(
                            move || route.get(),
                            |name: &&'static str| gallery::page(name).map_or_else(|| planned(name), |p| (p.render)()),
                        )),
                ),
        )
        .child(palette(route, searching))
        .into_element()
}

/// Every category, the ones with built pages open; a row per element, the unbuilt ones marked "planned".
fn sidebar(route: Signal<&'static str>) -> Div {
    let c = use_chatcn();
    div()
        .named("gallery-sidebar")
        .width(260.0)
        .flex_shrink(0.0)
        .overflow_y(Overflow::Scroll)
        .padding(8.0)
        .border_right(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().bg_subtle)
        .children(categories().into_iter().map(move |(category, entries)| {
            let built = entries.iter().filter(|e| gallery::page(e.name).is_some()).count();
            let open = Signal::new(built > 0);
            let count = format!("{built}/{}", entries.len());
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(
                    div()
                        .role(gui::Role::Button)
                        .focusable()
                        .aria_expanded(move || Some(open.get()))
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .padding_x(8.0)
                        .height(28.0)
                        .radius(move || c.get().radius.sm)
                        .text_size(12.0)
                        .font_weight(500)
                        .text_color(move || c.get().fg_subtle)
                        .icon_size(12.0)
                        .on_click(move |_| open.update(|o| *o = !*o))
                        .child(
                            icon(Icon::ChevronRight)
                                .size(12.0)
                                .rotate(move || if open.get() { 90.0 } else { 0.0 }),
                        )
                        .child(text(category).flex_grow(1.0))
                        .child(text(count).tabular_nums(true)),
                )
                .child(show(
                    move || open.get(),
                    move || {
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .padding_bottom(6.0)
                            .children(entries.iter().map(|e| item(route, e.name)))
                    },
                ))
        }))
}

/// A sidebar row: a built element opens its page; an unbuilt one opens its "planned" note.
fn item(route: Signal<&'static str>, name: &'static str) -> Div {
    let c = use_chatcn();
    let built = gallery::page(name).is_some();
    div()
        .role(gui::Role::Link)
        .focusable()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_left(26.0)
        .padding_right(8.0)
        .height(26.0)
        .radius(move || c.get().radius.sm)
        .text_size(13.0)
        .background(move || {
            if route.get() == name {
                c.get().fill_active
            } else {
                gui::Color::TRANSPARENT
            }
        })
        .text_color(move || if built { c.get().fg } else { c.get().fg_faint })
        .on_click(move |_| route.set(name))
        .child(text(name).flex_grow(1.0).truncate(true).nowrap(true).min_width(0.0))
        .when(!built, |d| {
            d.child(text("planned").text_size(11.0).text_color(move || c.get().fg_faint))
        })
}

/// The bar over the page: its name, search, the scheme and the theme source.
fn toolbar(route: Signal<&'static str>, searching: Signal<bool>, source: Signal<String>) -> Div {
    let c = use_chatcn();
    let sources = std::iter::once(native_select_option("shadcn", "shadcn tokens"))
        .chain(Preset::ALL.iter().map(|p| native_select_option(p.name(), p.name())))
        .collect::<Vec<_>>();
    div()
        .named("gallery-toolbar")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(52.0)
        .flex_shrink(0.0)
        .padding_x(16.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            gui::text_bound(move || route.get().to_owned())
                .font_weight(600)
                .flex_grow(1.0),
        )
        .child(
            button(ButtonVariant::Outline, ButtonSize::Sm)
                .named("gallery-search")
                .icon_start(icon(Icon::Search))
                .child("Search")
                .child(kbd().child(if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl K" }))
                .on_click(move |_| searching.set(true)),
        )
        .child(
            button(ButtonVariant::Ghost, ButtonSize::IconSm)
                .named("gallery-scheme")
                .aria_label("Switch light and dark".to_owned())
                .on_click(move |_| use_chatcn().shadcn().update(|t| t.scheme = t.scheme.toggled()))
                .child(dynamic_view(
                    move || c.shadcn().scheme(),
                    |s| icon(if *s == Scheme::Dark { Icon::Sun } else { Icon::Moon }),
                )),
        )
        .child(div().width(150.0).child(native_select(sources).model(source)))
}

/// The page of an element not built yet.
fn planned(name: &'static str) -> Element {
    let c = use_chatcn();
    div()
        .named("gallery-planned")
        .padding(32.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(text(name).text_size(24.0).font_weight(600))
        .child(text("Planned: a later batch builds this element.").text_color(move || c.get().fg_muted))
        .into_element()
}

/// ⌘K: every element by name, by category; picking one opens it.
fn palette(route: Signal<&'static str>, searching: Signal<bool>) -> Element {
    let sections: Vec<CommandSection> = categories()
        .into_iter()
        .map(|(category, entries)| {
            CommandSection::group(
                Some(category),
                entries.iter().map(|e| CommandItem::new(e.name)).collect::<Vec<_>>(),
            )
        })
        .chain(std::iter::once(CommandSection::empty("No elements found.")))
        .collect();
    let names: Vec<&'static str> = gallery::entries().map(|e| e.name).collect();
    let on_select = move |item: CommandItem| {
        if let Some(&name) = names.iter().find(|n| **n == item.value) {
            route.set(name);
            searching.set(false);
        }
    };
    let row = |item: &CommandItem, row: Div| {
        let built = gallery::page(&item.value).is_some();
        row.child(text(item.value.clone()).flex_grow(1.0))
            .when(!built, |d| d.child(text("planned").text_size(11.0)))
    };
    dialog("Search elements", |p| {
        p.hidden_header()
            .description("Search for an element to open.")
            .named("gallery-palette")
            .padding(0.0)
            .gap(0.0)
            .max_width(560.0)
            .overflow(Overflow::Hidden)
            .child(
                command().child(command_input("Search elements...")).child(
                    command_list(Arc::new(sections), row)
                        .on_select(on_select)
                        .max_h_px(360.0),
                ),
            )
    })
    .open(searching)
    .into_element()
}

#[cfg(test)]
mod tests {
    use gui::{Modifiers, NamedKey, Scenario};

    use super::*;

    fn mounted() -> Scenario {
        let mut s = Scenario::measuring(|| themed(false, shell), 1_200, 800, 1.0).expect("scenario");
        s.settle().expect("mounted");
        s
    }

    fn named(s: &Scenario, name: &str) -> Option<gui::Bounds> {
        s.last()
            .walk()
            .find(|n| n.name == Some(name))
            .map(|n| n.bounds(gui::inspect::OUTSIDE))
    }

    #[test]
    fn the_shell_opens_on_a_built_page_and_lists_the_planned_ones() {
        let mut s = mounted();
        assert!(
            named(&s, "gallery-page").is_some() && named(&s, "gallery-planned").is_none(),
            "the first built page is open"
        );
        s.locate("tool-call")
            .expect("a built element in the open Agents category");
        s.locate("planned").expect("unbuilt elements are marked planned");
        s.click_text("message-actions")
            .expect("a planned element in an open category");
        s.settle().expect("drawn");
        assert!(named(&s, "gallery-planned").is_some(), "its page says it is planned");
        assert!(named(&s, "thinking-indicator").is_none(), "the page it left is gone");
        s.click_text("thinking-indicator").expect("a built element");
        s.settle().expect("drawn");
        assert!(named(&s, "thinking-indicator").is_some(), "back on a built page");
    }

    #[test]
    fn primary_k_opens_the_search_and_picking_opens_the_element() {
        let mut s = mounted();
        let primary = Modifiers::default()
            .command(cfg!(target_os = "macos"))
            .control(!cfg!(target_os = "macos"));
        s.shortcut('k', primary);
        s.settle().expect("opened");
        assert!(named(&s, "gallery-palette").is_some(), "⌘K opens the search");
        s.type_text("tool-call");
        s.settle().expect("filtered");
        s.press(NamedKey::Enter, Modifiers::default());
        s.wait(std::time::Duration::from_millis(500));
        s.settle().expect("picked");
        assert!(named(&s, "gallery-palette").is_none(), "picking closes it");
        assert!(named(&s, "tool-call").is_some(), "and opens the element");
    }
}
