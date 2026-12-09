//! Explore variations as a foldable, keyboard-operable lineage tree.

use super::studio_parts::{StudioStatus, button, card, character, col, heading, picture, row, step_index, window};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, FocusHandle, Key, ListState, NamedKey, Role, Signal, text, text_bound};

/// Orientation for a lineage map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineageOrientation {
    /// Indent variations across the row.
    #[default]
    Horizontal,
    /// Compact vertical tree.
    Vertical,
}
/// One generation in the tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineageNode {
    /// Stable id.
    pub id: String,
    /// Parent image, if any.
    pub parent_id: Option<String>,
    /// Transformation kind.
    pub kind: String,
    /// Visible label.
    pub label: String,
    /// Full-size image.
    pub src: Option<gui::ImageSource>,
    /// Preview image.
    pub thumbnail: Option<gui::ImageSource>,
    /// Image description.
    pub alt: String,
    /// Original prompt.
    pub prompt: String,
    /// Creation time, Unix seconds.
    pub created_at: u64,
    /// Author.
    pub author: String,
    /// Run state.
    pub status: StudioStatus,
    /// Failure details.
    pub error: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
struct TreeRow {
    node: LineageNode,
    depth: usize,
    branch: bool,
}
fn tree_rows(nodes: &[LineageNode], folded: &[String]) -> Vec<TreeRow> {
    let mut children = std::collections::BTreeMap::<Option<&str>, Vec<&LineageNode>>::new();
    let ids: std::collections::HashSet<_> = nodes.iter().map(|n| n.id.as_str()).collect();
    for n in nodes {
        let parent = n
            .parent_id
            .as_deref()
            .filter(|id| ids.contains(id) && id != &n.id.as_str());
        children.entry(parent).or_default().push(n);
    }
    let roots = children.get(&None).cloned().unwrap_or_default();
    let mut stack: Vec<_> = roots.into_iter().rev().map(|n| (n, 0_usize)).collect();
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    while let Some((node, depth)) = stack.pop() {
        if !seen.insert(node.id.as_str()) {
            continue;
        }
        let descendants = children.get(&Some(node.id.as_str()));
        out.push(TreeRow {
            node: node.clone(),
            depth,
            branch: descendants.is_some(),
        });
        if !folded.contains(&node.id) {
            if let Some(descendants) = descendants {
                stack.extend(descendants.iter().rev().map(|n| (*n, depth.saturating_add(1))));
            }
        }
    }
    out
}
/// Configuration for remix lineage.
#[non_exhaustive]
#[derive(Clone)]
pub struct RemixLineageProps {
    /// Lineage records.
    pub nodes: Value<Vec<LineageNode>>,
    /// Open image id.
    pub value: Bind<String>,
    /// Open an image.
    pub on_open: Option<Callback<LineageNode>>,
    /// Map orientation.
    pub orientation: Value<LineageOrientation>,
    /// Folded branch ids.
    pub collapsed: Bind<Vec<String>>,
    /// Detail actions.
    pub actions: Option<Element>,
    /// Waiting for history.
    pub loading: Value<bool>,
    /// Hide open-image details.
    pub hide_details: Value<bool>,
    /// Tree viewport height.
    pub max_height: Value<f32>,
    /// Tree name.
    pub label: Value<String>,
}

impl Default for RemixLineageProps {
    fn default() -> Self {
        Self {
            nodes: Value::Fixed(Vec::new()),
            value: Bind::default_value(String::new()),
            on_open: None,
            orientation: Value::Fixed(LineageOrientation::Horizontal),
            collapsed: Bind::default_value(Vec::new()),
            actions: None,
            loading: Value::Fixed(false),
            hide_details: Value::Fixed(false),
            max_height: Value::Fixed(440.0),
            label: Value::Fixed("Remix lineage".into()),
        }
    }
}

impl RemixLineageProps {
    setters!(actions: Option<Element>);
    reactive!(nodes: Vec<LineageNode>, orientation: LineageOrientation, loading: bool, hide_details: bool, max_height: f32, label: String);
    handler!(on_open: LineageNode);
    binding!(value, String, value_model, default_value, on_value_change);
    binding!(
        collapsed,
        Vec<String>,
        collapsed_model,
        default_collapsed,
        on_collapsed_change
    );
}

/// Explore variations as a foldable, keyboard-operable lineage tree.
pub fn remix_lineage(props: RemixLineageProps) -> Element {
    component(move || {
        let selected = use_model(props.value);
        let collapsed = use_model(props.collapsed);
        let all = Computed::new(move || read(&props.nodes));
        let ordered = Computed::new(move || all.with(|nodes| tree_rows(nodes, &collapsed.get().unwrap_or_default())));
        let current = Computed::new(move || {
            all.with(|nodes| {
                let id = selected.get().unwrap_or_default();
                nodes
                    .iter()
                    .find(|n| n.id == id)
                    .or_else(|| nodes.iter().max_by_key(|n| n.created_at))
                    .cloned()
            })
        });
        let focused = Signal::new(String::new());
        let list = ListState::new(70.0);
        list.fit_rows(Some(gui::untrack(|| read(&props.max_height)).max(70.0)));
        let open = Callback::new(move |node: LineageNode| {
            selected.set(node.id.clone());
            if let Some(f) = &props.on_open {
                f.call(node);
            }
        });
        let enter = open.clone();
        let breadcrumb_open = open.clone();
        let breadcrumb = Computed::new(move || {
            let mut path: Vec<(String, String)> = Vec::new();
            let mut id = current.with(|node| node.as_ref().map(|node| node.id.clone()));
            all.with(|nodes| {
                while let Some(key) = id.take() {
                    if path.iter().any(|(previous, _)| previous == &key) {
                        break;
                    }
                    let Some(node) = nodes.iter().find(|node| node.id == key) else {
                        break;
                    };
                    path.push((node.id.clone(), node.label.clone()));
                    id = node.parent_id.clone();
                }
            });
            path.reverse();
            path
        });
        let move_focus = move |i: usize| {
            if let Some(id) = ordered.with_untracked(|r| r.get(i).map(|r| r.node.id.clone())) {
                focused.set(id);
                if let Ok(i) = u64::try_from(i) {
                    list.scroll_to_row(i);
                }
            }
        };
        let fold = move |id: &str| {
            collapsed.update(|ids| {
                if ids.iter().any(|s| s == id) {
                    ids.retain(|s| s != id);
                } else {
                    ids.push(id.to_owned());
                }
            });
        };
        let key_fold = fold;
        let loading = props.loading;
        let loaded = loading.clone();
        let c = crate::use_chatcn();
        let orientation = props.orientation;
        card()
            .named("remix-lineage")
            .child(heading("Remix lineage"))
            .child(show(
                move || read(&loading),
                || text("Loading lineage…").role(Role::Status),
            ))
            .child(show(
                move || !read(&loaded) && ordered.with(Vec::is_empty),
                || text("No variations yet"),
            ))
            .child(
                col(4.0)
                    .focusable()
                    .role(Role::Tree)
                    .aria_label(move || Some(read(&props.label)))
                    .on_key_down(move |e| {
                        let rows = ordered.get_untracked();
                        let id = focused.get_untracked();
                        let i = rows.iter().position(|r| r.node.id == id).unwrap_or(0);
                        let Some(row) = rows.get(i) else {
                            return false;
                        };
                        match e.key {
                            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                                enter.call(row.node.clone());
                                true
                            }
                            Key::Named(NamedKey::ArrowRight) => {
                                if collapsed.with(|ids| ids.contains(&row.node.id)).unwrap_or_default() {
                                    key_fold(&row.node.id);
                                } else if rows
                                    .get(i.saturating_add(1))
                                    .is_some_and(|next| next.node.parent_id.as_ref() == Some(&row.node.id))
                                {
                                    move_focus(i.saturating_add(1));
                                }
                                true
                            }
                            Key::Named(NamedKey::ArrowLeft) => {
                                if row.branch && !collapsed.with(|ids| ids.contains(&row.node.id)).unwrap_or_default() {
                                    key_fold(&row.node.id);
                                } else if let Some(at) = rows
                                    .iter()
                                    .position(|r| Some(&r.node.id) == row.node.parent_id.as_ref())
                                {
                                    move_focus(at);
                                }
                                true
                            }
                            _ if character(e, "*") => {
                                let siblings: Vec<_> = rows
                                    .iter()
                                    .filter(|r| r.node.parent_id == row.node.parent_id)
                                    .map(|r| r.node.id.clone())
                                    .collect();
                                collapsed.update(|ids| ids.retain(|id| !siblings.contains(id)));
                                true
                            }
                            _ => {
                                if let Some(i) = step_index(i, rows.len(), e) {
                                    move_focus(i);
                                    true
                                } else {
                                    false
                                }
                            }
                        }
                    })
                    .child(window(
                        &list,
                        ordered,
                        |r| &r.node.id,
                        move |item| {
                            let open = open.clone();
                            let orientation = orientation.clone();
                            let active =
                                move || current.with(|a| a.as_ref().is_some_and(|a| item.with(|r| r.node.id == a.id)));
                            let focus = FocusHandle::new();
                            let wants = move || item.with(|item| item.node.id == focused.get());
                            let _focus = gui::watch(wants, move |on, _| {
                                if *on {
                                    focus.focus();
                                }
                            });
                            row(5.0)
                                .padding_left(move || {
                                    let depth = item.with(|r| r.depth.min(12));
                                    f32::from(u16::try_from(depth).unwrap_or_default())
                                        * if read(&orientation) == LineageOrientation::Horizontal {
                                            16.0
                                        } else {
                                            8.0
                                        }
                                })
                                .role(Role::TreeItem)
                                .aria_selected(move || Some(active()))
                                .aria_expanded(move || {
                                    item.with(|r| {
                                        r.branch.then(|| {
                                            !collapsed.with(|ids| ids.contains(&r.node.id)).unwrap_or_default()
                                        })
                                    })
                                })
                                .child(show(
                                    move || item.with(|r| r.branch),
                                    move || {
                                        button("remix-lineage-fold", move || {
                                            if collapsed
                                                .with(|ids| item.with(|r| ids.contains(&r.node.id)))
                                                .unwrap_or_default()
                                            {
                                                "Expand".into()
                                            } else {
                                                "Fold".into()
                                            }
                                        })
                                        .on_click(move |_| item.with_untracked(|r| fold(&r.node.id)))
                                    },
                                ))
                                .child(
                                    button("remix-lineage-image", move || {
                                        item.with(|r| format!("{} · {}", r.node.label, r.node.status.label()))
                                    })
                                    .track_focus(focus)
                                    .flex_grow(1.0)
                                    .background(move || active().then(|| c.get().fill_active))
                                    .on_click(move |_| {
                                        open.call(item.with_untracked(|r| r.node.clone()));
                                    })
                                    .child(col(0.0).width(64.0).child(picture(
                                        move || item.with(|r| r.node.thumbnail.clone().or_else(|| r.node.src.clone())),
                                        move || item.with(|r| r.node.alt.clone()),
                                        52.0,
                                    ))),
                                )
                        },
                    )),
            )
            .child(show(
                move || !read(&props.hide_details) && current.with(Option::is_some),
                move || {
                    col(4.0)
                        .named("remix-lineage-detail")
                        .child(row(4.0).role(Role::Navigation).aria_label("Variation path").child(each(
                            move || breadcrumb.get(),
                            |(id, _)| id.clone(),
                            {
                                let open = breadcrumb_open.clone();
                                move |item| {
                                    let open = open.clone();
                                    button("remix-lineage-ancestor", move || {
                                        item.with_item(|(_, label): &(String, String)| label.clone())
                                    })
                                    .aria_current(move || {
                                        current
                                            .with(|n| n.as_ref().is_some_and(|n| n.id == item.key()))
                                            .then_some(gui::AriaCurrent::Page)
                                    })
                                    .on_click(move |_| {
                                        let node = all
                                            .with_untracked(|nodes| nodes.iter().find(|n| n.id == item.key()).cloned());
                                        if let Some(node) = node {
                                            open.call(node);
                                        }
                                    })
                                }
                            },
                        )))
                        .child(text_bound(move || {
                            current.with(|r| r.as_ref().map(|r| r.prompt.clone()).unwrap_or_default())
                        }))
                        .child(
                            text_bound(move || {
                                current.with(|r| r.as_ref().and_then(|r| r.error.clone()).unwrap_or_default())
                            })
                            .role(Role::Alert),
                        )
                        .children(props.actions.clone())
                },
            ))
    })
    .into_element()
}
