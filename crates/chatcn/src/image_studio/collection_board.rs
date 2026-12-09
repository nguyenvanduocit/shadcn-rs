//! Organize a windowed image collection and defer bulk deletes for undo.

use super::studio_parts::{action, button, card, character, col, double_press, picture, row, step_index, window};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, FocusHandle, Key, ListState, NamedKey, Role, Signal, text, text_bound};

/// An image in the library.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CollectionImage {
    /// Stable id.
    pub id: String,
    /// Thumbnail or decoded image.
    pub image: Option<gui::ImageSource>,
    /// Description.
    pub alt: String,
    /// Original width.
    pub width: u32,
    /// Original height.
    pub height: u32,
    /// Whether source has transparency.
    pub has_alpha: bool,
}
/// A named set of image ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CollectionBoard {
    /// Stable id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Optional folder.
    pub folder_id: Option<String>,
    /// Image ids in the board.
    pub image_ids: Vec<String>,
}
/// Board grouping.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CollectionFolder {
    /// Stable id.
    pub id: String,
    /// Folder name.
    pub name: String,
}
fn toggle_id(model: gui::UseModel<Vec<String>>, id: &str) {
    model.update(|ids| {
        if ids.iter().any(|key| key == id) {
            ids.retain(|key| key != id);
        } else {
            ids.push(id.into());
        }
    });
}
/// Configuration for collection board.
#[non_exhaustive]
#[derive(Clone)]
pub struct CollectionBoardProps {
    /// Library in display order.
    pub images: Value<Vec<CollectionImage>>,
    /// Boards and membership.
    pub boards: Bind<Vec<CollectionBoard>>,
    /// Folder groups.
    pub folders: Value<Vec<CollectionFolder>>,
    /// Active board id.
    pub active_id: Bind<String>,
    /// Selected image ids.
    pub selected_ids: Bind<Vec<String>>,
    /// Open an image.
    pub on_open: Option<Callback<CollectionImage>>,
    /// Download selected images.
    pub on_download: Option<Callback<Vec<String>>>,
    /// Delete the selected images after undo.
    pub on_delete: Option<Callback<Vec<String>>>,
    /// Report board membership changes.
    pub on_add_to_board: Option<Callback<(String, Vec<String>)>>,
    /// Library is loading.
    pub loading: Value<bool>,
    /// Name of the library root.
    pub all_label: Value<String>,
    /// Delete undo interval.
    pub undo_ms: Value<u64>,
}

impl Default for CollectionBoardProps {
    fn default() -> Self {
        Self {
            images: Value::Fixed(Vec::new()),
            boards: Bind::default_value(Vec::new()),
            folders: Value::Fixed(Vec::new()),
            active_id: Bind::default_value("all".into()),
            selected_ids: Bind::default_value(Vec::new()),
            on_open: None,
            on_download: None,
            on_delete: None,
            on_add_to_board: None,
            loading: Value::Fixed(false),
            all_label: Value::Fixed("All generations".into()),
            undo_ms: Value::Fixed(6000),
        }
    }
}

impl CollectionBoardProps {
    reactive!(images: Vec<CollectionImage>, folders: Vec<CollectionFolder>, loading: bool, all_label: String, undo_ms: u64);
    handler!(on_open: CollectionImage, on_download: Vec<String>, on_delete: Vec<String>, on_add_to_board: (String,Vec<String>));
    binding!(
        boards,
        Vec<CollectionBoard>,
        boards_model,
        default_boards,
        on_boards_change
    );
    binding!(active_id, String, active_id_model, default_active_id, on_active_change);
    binding!(
        selected_ids,
        Vec<String>,
        selected_ids_model,
        default_selected_ids,
        on_selected_change
    );
}

/// Organize a windowed image collection and defer bulk deletes for undo.
pub fn collection_board(props: CollectionBoardProps) -> Element {
    component(move || {
        let boards = use_model(props.boards);
        let active = use_model(props.active_id);
        let selected = use_model(props.selected_ids);
        let images = Computed::new(move || read(&props.images));
        let pending = Signal::new(Vec::<String>::new());
        let timer = Signal::new(None::<gui::clock::TimerId>);
        let rows = Computed::new(move || {
            let board = active.get().unwrap_or_default();
            let members = boards
                .with(|boards| boards.iter().find(|b| b.id == board).map(|b| b.image_ids.clone()))
                .flatten();
            images.with(|all| {
                all.iter()
                    .filter(|i| {
                        !pending.with(|ids| ids.contains(&i.id))
                            && (board == "all" || members.as_ref().is_some_and(|ids| ids.contains(&i.id)))
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
        });
        let eligible = move || {
            rows.with(|rows| {
                selected
                    .with(|ids| {
                        rows.iter()
                            .filter(|image| ids.contains(&image.id))
                            .map(|i| i.id.clone())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            })
        };
        let delete = props.on_delete;
        let remove = Callback::new(move |ids: Vec<String>| {
            if ids.is_empty() {
                return;
            }
            let board = active.get_untracked().unwrap_or_default();
            if board != "all" {
                boards.update(|all| {
                    if let Some(b) = all.iter_mut().find(|b| b.id == board) {
                        b.image_ids.retain(|id| !ids.contains(id));
                    }
                });
            } else if let Some(f) = &delete {
                let delay = read(&props.undo_ms);
                if delay == 0 {
                    f.call(ids);
                } else if timer.get_untracked().is_none() {
                    pending.set(ids.clone());
                    let f = f.clone();
                    timer.set(Some(gui::clock::after(
                        std::time::Duration::from_millis(delay),
                        move || {
                            timer.set(None);
                            pending.set(Vec::new());
                            let still_present = images.with_untracked(|all| {
                                ids.iter()
                                    .filter(|id| all.iter().any(|i| &i.id == *id))
                                    .cloned()
                                    .collect::<Vec<_>>()
                            });
                            if !still_present.is_empty() {
                                f.call(still_present);
                            }
                        },
                    )));
                }
            }
            selected.set(Vec::new());
        });
        let remove_key = remove.clone();
        let open = props.on_open;
        let open_key = open.clone();
        let focused = Signal::new(String::new());
        let last_click = Signal::new(None);
        let list = ListState::new(86.0);
        list.fit_rows(Some(420.0));
        let rename = Signal::new(None::<String>);
        let draft = gui::TextField::new("");
        let folder = props.folders;
        let add = props.on_add_to_board;
        let c = crate::use_chatcn();
        let load = props.loading;
        let wait = load.clone();
        card()
            .named("collection-board")
            .child(
                row(12.0)
                    .child(
                        col(4.0)
                            .width(180.0)
                            .role(Role::Navigation)
                            .aria_label("Boards")
                            .child(
                                button("collection-board-all", move || read(&props.all_label)).on_click(move |_| {
                                    active.set("all".into());
                                    selected.set(Vec::new());
                                }),
                            )
                            .child(each(
                                move || boards.get().unwrap_or_default(),
                                |b| b.id.clone(),
                                move |board| {
                                    let add = add.clone();
                                    let folder = folder.clone();
                                    let id = board.key();
                                    let edited = id.clone();
                                    let wanted = id.clone();
                                    let dest = id.clone();
                                    let begin = move || {
                                        draft.set_text(board.with_item(|b| b.name.clone()));
                                        rename.set(Some(board.key()));
                                        draft.focus.focus();
                                    };
                                    col(3.0)
                                        .child(
                                            button("collection-board-board", move || {
                                                board.with_item(|b| {
                                                    let group = read(&folder)
                                                        .into_iter()
                                                        .find(|f| Some(&f.id) == b.folder_id.as_ref());
                                                    format!(
                                                        "{}{} · {}",
                                                        group.map(|f| format!("{} / ", f.name)).unwrap_or_default(),
                                                        b.name,
                                                        b.image_ids.len()
                                                    )
                                                })
                                            })
                                            .aria_selected(move || {
                                                Some(active.with(|active| active == &id).unwrap_or_default())
                                            })
                                            .on_click(move |_| {
                                                active.set(board.key());
                                                selected.set(Vec::new());
                                            })
                                            .on_key_down(move |e| {
                                                if e.key == Key::Named(NamedKey::F2) {
                                                    begin();
                                                    true
                                                } else {
                                                    false
                                                }
                                            }),
                                        )
                                        .child(show(
                                            move || rename.with(|r| r.as_ref() == Some(&wanted)),
                                            move || {
                                                let id = edited.clone();
                                                col(0.0)
                                                    .on_key_down(move |e| match e.key {
                                                        Key::Named(NamedKey::Escape) => {
                                                            rename.set(None);
                                                            true
                                                        }
                                                        Key::Named(NamedKey::Enter)
                                                            if draft.edit.with_untracked(|e| e.preedit().is_none()) =>
                                                        {
                                                            let name = draft.text();
                                                            if !name.trim().is_empty() {
                                                                boards.update(|all| {
                                                                    if let Some(b) = all.iter_mut().find(|b| b.id == id)
                                                                    {
                                                                        b.name = name;
                                                                    }
                                                                });
                                                            }
                                                            rename.set(None);
                                                            true
                                                        }
                                                        _ => false,
                                                    })
                                                    .child(
                                                        shadcn::input().field(draft).named("collection-board-rename"),
                                                    )
                                            },
                                        ))
                                        .children(add.into_iter().map(move |f| {
                                            let id = dest.clone();
                                            action("collection-board-add", "Add selected", move || {
                                                let ids = gui::untrack(eligible);
                                                if !ids.is_empty() {
                                                    boards.update(|all| {
                                                        if let Some(b) = all.iter_mut().find(|b| b.id == id) {
                                                            for k in &ids {
                                                                if !b.image_ids.contains(k) {
                                                                    b.image_ids.push(k.clone());
                                                                }
                                                            }
                                                        }
                                                    });
                                                    f.call((id.clone(), ids));
                                                }
                                            })
                                            .disabled(move || eligible().is_empty())
                                        }))
                                },
                            )),
                    )
                    .child(
                        col(5.0)
                            .flex_grow(1.0)
                            .focusable()
                            .role(Role::ListBox)
                            .aria_label("Collection images")
                            .on_key_down(move |e| {
                                let all = rows.get_untracked();
                                let id = focused.get_untracked();
                                let at = all.iter().position(|i| i.id == id).unwrap_or(0);
                                if e.modifiers.primary() && character(e, "a") {
                                    selected.set(all.into_iter().map(|i| i.id).collect());
                                    return true;
                                }
                                match e.key {
                                    Key::Named(NamedKey::Escape) => {
                                        selected.set(Vec::new());
                                        true
                                    }
                                    Key::Named(NamedKey::Delete | NamedKey::Backspace) => {
                                        remove_key.call(gui::untrack(eligible));
                                        true
                                    }
                                    Key::Named(NamedKey::Enter) => {
                                        if let (Some(f), Some(i)) = (&open_key, all.get(at)) {
                                            f.call(i.clone());
                                        }
                                        true
                                    }
                                    Key::Named(NamedKey::Space) => {
                                        if let Some(i) = all.get(at) {
                                            toggle_id(selected, &i.id);
                                        }
                                        true
                                    }
                                    _ => {
                                        if let Some(next) = step_index(at, all.len(), e) {
                                            if let Some(item) = all.get(next) {
                                                focused.set(item.id.clone());
                                                if e.modifiers.shift {
                                                    selected.update(|ids| {
                                                        for item in
                                                            all.get(at.min(next)..=at.max(next)).into_iter().flatten()
                                                        {
                                                            if !ids.contains(&item.id) {
                                                                ids.push(item.id.clone());
                                                            }
                                                        }
                                                    });
                                                }
                                            }
                                            if let Ok(i) = u64::try_from(next) {
                                                list.scroll_to_row(i);
                                            }
                                            true
                                        } else {
                                            false
                                        }
                                    }
                                }
                            })
                            .child(show(
                                move || read(&load),
                                || text("Loading collections…").role(Role::Status),
                            ))
                            .child(show(
                                move || !read(&wait) && rows.with(Vec::is_empty),
                                || text("No images in this collection"),
                            ))
                            .child(window(
                                &list,
                                rows,
                                |i| &i.id,
                                move |item| {
                                    let open = open.clone();
                                    let click_open = open.clone();
                                    let focus = FocusHandle::new();
                                    let wants = move || item.with(|i| i.id == focused.get());
                                    let _focus = gui::watch(wants, move |on, _| {
                                        if *on {
                                            focus.focus();
                                        }
                                    });
                                    button("collection-board-image", move || item.with(|i| i.alt.clone()))
                                        .track_focus(focus)
                                        .role(Role::ListBoxOption)
                                        .aria_selected(move || {
                                            Some(
                                                selected
                                                    .with(|ids| item.with(|i| ids.contains(&i.id)))
                                                    .unwrap_or_default(),
                                            )
                                        })
                                        .background(move || {
                                            selected
                                                .with(|ids| item.with(|i| ids.contains(&i.id)))
                                                .unwrap_or_default()
                                                .then(|| c.get().fill_active)
                                        })
                                        .on_click(move |event| {
                                            let image = item.get_untracked();
                                            if double_press(last_click, &image.id) {
                                                if let Some(f) = &click_open {
                                                    f.call(image);
                                                }
                                                return;
                                            }
                                            let id = image.id;
                                            let prior = focused.get_untracked();
                                            focused.set(id.clone());
                                            if event.modifiers.shift {
                                                rows.with_untracked(|all| {
                                                    let from = all.iter().position(|i| i.id == prior);
                                                    let to = all.iter().position(|i| i.id == id);
                                                    if let (Some(a), Some(b)) = (from, to) {
                                                        selected.update(|ids| {
                                                            for row in
                                                                all.get(a.min(b)..=a.max(b)).into_iter().flatten()
                                                            {
                                                                if !ids.contains(&row.id) {
                                                                    ids.push(row.id.clone());
                                                                }
                                                            }
                                                        });
                                                    }
                                                });
                                            } else {
                                                toggle_id(selected, &id);
                                            }
                                        })
                                        .on_key_down(move |e| {
                                            if e.key == Key::Named(NamedKey::Enter) {
                                                if let Some(f) = &open {
                                                    f.call(item.get_untracked());
                                                }
                                                true
                                            } else {
                                                false
                                            }
                                        })
                                        .child(col(0.0).width(74.0).child(picture(
                                            move || item.with(|i| i.image.clone()),
                                            move || item.with(|i| i.alt.clone()),
                                            66.0,
                                        )))
                                },
                            )),
                    ),
            )
            .child(
                row(4.0)
                    .child(text_bound(move || format!("{} selected", eligible().len())).role(Role::Status))
                    .children(props.on_download.into_iter().map(|f| {
                        action("collection-board-download", "Download", move || {
                            f.call(gui::untrack(eligible));
                        })
                        .disabled(move || eligible().is_empty())
                    }))
                    .child(
                        action("collection-board-delete", "Remove", move || {
                            remove.call(gui::untrack(eligible));
                        })
                        .disabled(move || eligible().is_empty()),
                    ),
            )
            .child(show(
                move || !pending.with(Vec::is_empty),
                move || {
                    action("collection-board-undo", "Undo delete", move || {
                        if let Some(id) = timer.get_untracked() {
                            gui::clock::cancel(id);
                            timer.set(None);
                        }
                        pending.set(Vec::new());
                    })
                },
            ))
    })
    .into_element()
}
