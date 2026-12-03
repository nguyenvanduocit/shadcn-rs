//! A project's files as a tree: folders that fold open and closed
//! (`collapsible`) and ghost-button rows, one file selected.

use std::collections::HashMap;

use gui::prelude::*;
use gui::{Element, Icon, ScenarioError, Signal, div, icon};
use shadcn::{Button, ButtonSize, ButtonVariant, CollapsibleOptions, button, collapsible, theme};

use crate::{Render, Shot, demo, page};

/// A file or a folder of them.
enum Node {
    File {
        name: &'static str,
        path: &'static str,
    },
    Folder {
        name: &'static str,
        path: &'static str,
        children: &'static [Node],
    },
}

const FILES: &[Node] = &[
    Node::Folder {
        name: "app",
        path: "app",
        children: &[
            Node::File {
                name: "layout.tsx",
                path: "app/layout.tsx",
            },
            Node::File {
                name: "page.tsx",
                path: "app/page.tsx",
            },
        ],
    },
    Node::Folder {
        name: "components",
        path: "components",
        children: &[
            Node::Folder {
                name: "ui",
                path: "components/ui",
                children: &[Node::File {
                    name: "button.tsx",
                    path: "components/ui/button.tsx",
                }],
            },
            Node::File {
                name: "login-form.tsx",
                path: "components/login-form.tsx",
            },
        ],
    },
];

/// Every folder under `nodes`, by path.
fn folders(nodes: &[Node], into: &mut Vec<&'static str>) {
    for n in nodes {
        if let Node::Folder { path, children, .. } = n {
            into.push(path);
            folders(children, into);
        }
    }
}

/// The tree's state: which folders are open and which file is selected.
struct Tree {
    open: HashMap<&'static str, Signal<bool>>,
    selected: Signal<&'static str>,
}

/// A row: `<Button variant="ghost" size="sm" class="w-full justify-start font-normal">`.
fn row() -> Button {
    button(ButtonVariant::Ghost, ButtonSize::Sm)
        .width(pct(100.0))
        .justify_content(Justify::Start)
        .font_weight(400)
}

fn node(tree: &Tree, n: &Node) -> Element {
    let t = shadcn::use_theme();
    match n {
        Node::Folder { name, path, children } => {
            let Some(open) = tree.open.get(path) else {
                return Element::Empty;
            };
            let open = *open;
            let name = *name;
            let rows = children.iter().map(|c| node(tree, c)).collect::<Vec<_>>();
            collapsible(open, CollapsibleOptions::default(), move |cx| {
                let button = row();
                let i = button.interaction();
                let control = button
                    .text_color(move || (!open.get() && i.hovered()).then(|| theme().foreground))
                    .child(icon(Icon::ChevronRight).rotate(move || if open.get() { 90.0 } else { 0.0 }))
                    .child(icon(Icon::Folder))
                    .child(name);
                cx.column([
                    cx.trigger(control),
                    cx.content(
                        div()
                            .margin_left(16.0)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .children(rows),
                    ),
                ])
            })
            .into_element()
        }
        Node::File { name, path } => {
            let selected = tree.selected;
            let path = *path;
            let button = row();
            let i = button.interaction();
            button
                .background(move || {
                    let current = selected.get() == path;
                    if current && !(t.colors().dark && i.hovered()) {
                        Some(t.colors().accent)
                    } else if current {
                        Some(t.colors().accent.opacity(0.5))
                    } else if i.hovered() {
                        Some(if t.colors().dark {
                            t.colors().muted.opacity(0.5)
                        } else {
                            t.colors().muted
                        })
                    } else {
                        None
                    }
                })
                .text_color(move || {
                    if selected.get() == path {
                        Some(t.colors().accent_foreground)
                    } else {
                        i.hovered().then_some(t.colors().foreground)
                    }
                })
                .on_click(move |_| selected.set(path))
                .child(icon(Icon::File))
                .child(*name)
                .into_element()
        }
    }
}

pub fn render() -> Render {
    let mut paths = Vec::new();
    folders(FILES, &mut paths);
    let tree = Tree {
        // `<Collapsible default-open>`: every folder starts open.
        open: paths
            .into_iter()
            .map(|p| (p, Signal::labeled("folder open", true)))
            .collect(),
        selected: Signal::labeled("selected file", "components/ui/button.tsx"),
    };
    page(
        "File tree",
        demo(
            "FileTreeDemo.vue",
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .max_width(320.0)
                .padding_y(24.0)
                .text_size(14.0)
                .line_height(20.0)
                .children(FILES.iter().map(|n| node(&tree, n))),
        ),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = s.locate("layout.tsx")?;
    s.hover(x, y);
    s.frame("hover layout.tsx")?;
    s.click(x, y);
    s.frame("layout.tsx selected")?;
    s.click_text("components")?;
    s.frame("components closed")?;
    Ok(())
}
