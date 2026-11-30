//! A component's docs page, as ui.shadcn.com lays one out: its title and what
//! its module doc says, then each shadcn-vue demo it reproduces in a
//! Preview | Code block (the live demo, and the Rust that renders it), then
//! the rest of its gallery page.

use std::rc::Rc;

use gui::prelude::*;
use gui::{Bind, Div, Element, Icon, Signal, div, icon, text};
use shadcn::{
    BadgeVariant, CodeBlockContentProps, CodeBlockProps, badge, code_block, code_block_copy_button, highlighted_lines,
    tabs, theme,
};

use super::Part;
use super::catalog::{Catalog, Entry};
use super::fidelity::{Verdicts, grade_badge};
use super::lift::Lifted;
use super::prose::{h1, h2, h3, inline, lead};
use super::source;

/// The name of the box holding the rest of the gallery page.
pub const PLAYGROUND: &str = "docs-playground";

/// The doc's first paragraph split as the module docs open, `Badge
/// (`ui/badge`): a small label…`: the registry item, and the sentence after
/// it, capitalised; the other paragraphs follow as notes.
pub(super) struct Doc {
    pub(super) registry: Option<String>,
    pub(super) lead: String,
    pub(super) notes: Vec<String>,
}

pub(super) fn parse_doc(doc: &str) -> Doc {
    let mut paragraphs = doc
        .split("\n\n")
        .map(|p| p.lines().map(str::trim).collect::<Vec<_>>().join(" "))
        .filter(|p| !p.is_empty());
    let first = paragraphs.next().unwrap_or_default();
    let registry = first
        .split_once("(`")
        .and_then(|(_, rest)| rest.split_once("`):"))
        .filter(|(item, _)| item.starts_with("ui/"));
    let (registry, lead) = match registry {
        Some((item, rest)) => {
            let rest = rest.trim();
            let mut c = rest.chars();
            let lead = c
                .next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default();
            (Some(item.to_owned()), lead)
        }
        None => (None, first),
    };
    Doc {
        registry,
        lead,
        notes: paragraphs.collect(),
    }
}

/// `ButtonWithIcon.vue` on the Button page → `With Icon`; `ButtonDemo.vue` → `Demo`.
pub fn demo_title(page_title: &str, file: &str) -> String {
    let stem = file.trim_end_matches(".vue");
    let prefix: String = page_title.split_whitespace().collect();
    let rest = stem
        .strip_prefix(prefix.as_str())
        .filter(|r| !r.is_empty())
        .unwrap_or(stem);
    let rest = rest.strip_suffix("Demo").filter(|r| !r.is_empty()).unwrap_or(rest);
    let mut words = String::new();
    for (i, c) in rest.char_indices() {
        let prev = rest.get(..i).and_then(|p| p.chars().last());
        if c.is_uppercase() && prev.is_some_and(char::is_lowercase) {
            words.push(' ');
        }
        words.push(c);
    }
    words
}

fn header(entry: &Entry) -> Div {
    let t = theme();
    let doc = parse_doc(&entry.doc);
    let tags = div()
        .display(Display::Flex)
        .flex_wrap(true)
        .gap(8.0)
        .when_some(doc.registry, |d, item| {
            d.child(
                badge(BadgeVariant::Secondary)
                    .child(icon(Icon::Layers))
                    .child(format!("shadcn-vue {item}")),
            )
        })
        .child(
            badge(BadgeVariant::Outline)
                .child(icon(Icon::FileCode))
                .child(entry.path.clone()),
        );
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .child(h1(&entry.title))
        .when(!doc.lead.is_empty(), |d| d.child(lead(&doc.lead)))
        .child(tags)
        .children(doc.notes.iter().map(|n| {
            inline(n)
                .text_size(14.0)
                .line_height(20.0)
                .line_height(LineHeight::Relative(1.625))
                .text_color(t.muted_foreground)
        }))
}

/// The demo's preview: `flex min-h-[350px] items-center justify-center p-10`
/// in a bordered box, at the height a demo of a few controls reads well at.
fn preview(demo: Element) -> Div {
    let t = theme();
    div()
        .named("docs-preview")
        .width(pct(100.0))
        .min_height(240.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(10.0)
        .border(1.0)
        .border_color(t.border)
        .padding(24.0)
        .child(demo)
}

fn code_view(entry: &Entry, file: &str) -> Div {
    let t = theme();
    let Some(found) = source::demo_code(&entry.source, file) else {
        return div().child(
            inline(&format!(
                "`{file}` reaches `demo()` from outside `{}`, so there is no call here to show.",
                entry.path
            ))
            .text_size(14.0)
            .line_height(20.0)
            .text_color(t.muted_foreground),
        );
    };
    let p = CodeBlockProps::default();
    let block = code_block(
        p,
        CodeBlockContentProps::default(),
        highlighted_lines(&found.code, "rust"),
    )
    .header(
        Some(Icon::FileCode),
        entry.path.clone(),
        [code_block_copy_button(found.code.clone())],
    )
    .content_style(|c| c.max_height(520.0))
    .build();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .when(!found.exact, |d| {
            d.child(
                inline(&format!(
                    "`{file}` is named in a list; this is the call that maps it through `demo()`."
                ))
                .text_size(14.0)
                .line_height(20.0)
                .text_color(t.muted_foreground),
            )
        })
        .child(block)
}

/// A demo's block: its heading, file and verdict, then Preview | Code.
fn demo_block(
    entry: &Entry,
    file: &'static str,
    demo: Element,
    code: impl Clone + FnOnce() -> Div + 'static,
    verdicts: Signal<Rc<Verdicts>>,
) -> Div {
    let t = theme();
    let page = entry.page.name;
    let grades = gui::component::dynamic_view(
        move || {
            verdicts.with(|v| {
                let (light, dark) = v.of(page, file);
                [light, dark].map(|j| j.map(|j| (j.grade, j.score.to_bits())))
            })
        },
        move |_| {
            verdicts.with_untracked(|v| {
                let (light, dark) = v.of(page, file);
                div()
                    .margin_left(Length::Auto)
                    .display(Display::Flex)
                    .gap(6.0)
                    .when_some(light, |d, j| d.child(grade_badge(Some("Light"), j)))
                    .when_some(dark, |d, j| d.child(grade_badge(Some("Dark"), j)))
            })
        },
    );
    let heading = div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .child(h3(&demo_title(&entry.title, file)))
        .child(
            text(file)
                .font_family(FontFamily::GEIST_MONO)
                .text_size(12.0)
                .line_height(16.0)
                .text_color(t.muted_foreground),
        )
        .child(grades);
    // The page supplies a new description when it renders. Keep the tabs
    // mounted and deliver that description to the preview through its slot.
    let shown = gui::component(gui::Slot(demo), move |outer| {
        let slot = outer.props();
        let code = code();
        let shown = tabs(Bind::default_value("preview".to_owned()), move |cx| {
            let demo = gui::component((), move |_| move || slot.with(|s| s.0.clone())).named("docs-demo");
            vec![
                cx.list(|l| {
                    vec![
                        l.trigger_with("preview", "Preview", icon(Icon::Eye)).child("Preview"),
                        l.trigger_with("code", "Code", icon(Icon::Code2)).child("Code"),
                    ]
                }),
                cx.content("preview").child(preview(demo.into_element())).finish(),
                cx.content("code").child(code.clone()).finish(),
            ]
        })
        .gap(12.0)
        .into_element();
        move || shown.clone()
    });
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
        .child(heading)
        .child(shown)
}

/// The page of `entry`, from its lifted gallery page.
pub fn parts(catalog: &Rc<Catalog>, index: usize, lifted: Lifted, verdicts: Signal<Rc<Verdicts>>) -> Vec<Part> {
    let Some(entry) = catalog.entries.get(index) else {
        return Vec::new();
    };
    let t = theme();
    let mut parts = vec![Part::new("top", None, header(entry))];
    for (file, demo) in lifted.demos {
        let catalog = Rc::clone(catalog);
        let code = move || {
            catalog
                .entries
                .get(index)
                .map_or_else(div, |entry| code_view(entry, file))
        };
        parts.push(Part::keyed(
            gui::key_of(file),
            Some(demo_title(&entry.title, file)),
            demo_block(entry, file, demo, code, verdicts),
        ));
    }
    if let Some(rest) = lifted.rest {
        parts.push(Part::new(
            "playground",
            Some("Playground"),
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(16.0)
                .child(h2("Playground"))
                .child(
                    text("The gallery page's own examples, beyond shadcn-vue's demos.")
                        .text_size(14.0)
                        .line_height(20.0)
                        .text_color(t.muted_foreground),
                )
                // The gallery lays its page out at its own widths: wider than
                // the column, it scrolls sideways rather than run under "On this page".
                .child(
                    div()
                        .named(PLAYGROUND)
                        .width(pct(100.0))
                        .overflow_x(Overflow::Scroll)
                        .overflow_y(Overflow::Hidden)
                        .child(rest),
                ),
        ));
    }
    parts
}
