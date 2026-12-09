//! Arrange image references and apply or share the board.

use super::generation_parts::{StudioAnswer, reorder};
use super::reference_tray::{ReferenceBatch, ReferenceInput};
use super::studio_parts::{action, button, card, col, finite, picture, row};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, DragPhase, Key, NamedKey, Role, Signal, TextField, text, text_bound};

/// One image on a moodboard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoodboardItem {
    /// Stable id.
    pub id: String,
    /// Decoded preview.
    pub src: Option<gui::ImageSource>,
    /// Image description.
    pub alt: String,
    /// Source width.
    pub width: u32,
    /// Source height.
    pub height: u32,
}
/// Import a board code through application storage.
#[derive(Clone, Debug)]
pub struct MoodboardImport {
    /// User-provided code.
    pub code: String,
    /// Import acknowledgement.
    pub answer: StudioAnswer<()>,
}
/// Deterministic share identifier over the current ordered set.
pub fn moodboard_code(items: &[MoodboardItem]) -> String {
    let code = items.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, item| {
        item.id
            .len()
            .to_le_bytes()
            .into_iter()
            .chain(item.id.bytes())
            .fold(hash, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
    });
    format!("MB-{code:016X}")
}
/// Configuration for moodboard.
#[non_exhaustive]
#[derive(Clone)]
pub struct MoodboardProps {
    /// Current images.
    pub items: Bind<Vec<MoodboardItem>>,
    /// Board name.
    pub name: Bind<String>,
    /// Custom share code.
    pub code: Value<Option<String>>,
    /// Apply board references.
    pub on_apply: Option<Callback<Vec<MoodboardItem>>>,
    /// Already in prompt.
    pub applied: Value<bool>,
    /// Import a shared code.
    pub on_import_code: Option<Callback<MoodboardImport>>,
    /// Open the host image picker.
    pub on_pick: Option<Callback<()>>,
    /// Host picker result.
    pub incoming: Value<Option<ReferenceBatch>>,
    /// Create a tile from a picked image.
    pub create_item: Option<std::rc::Rc<dyn Fn(ReferenceInput) -> MoodboardItem>>,
    /// Tile width.
    pub column_width: Value<f32>,
    /// Lock edits.
    pub read_only: Value<bool>,
    /// Loading state.
    pub loading: Value<bool>,
    /// Item limit.
    pub max: Value<usize>,
}

impl Default for MoodboardProps {
    fn default() -> Self {
        Self {
            items: Bind::default_value(Vec::new()),
            name: Bind::default_value("Moodboard".into()),
            code: Value::Fixed(None),
            on_apply: None,
            applied: Value::Fixed(false),
            on_import_code: None,
            on_pick: None,
            incoming: Value::Fixed(None),
            create_item: None,
            column_width: Value::Fixed(140.0),
            read_only: Value::Fixed(false),
            loading: Value::Fixed(false),
            max: Value::Fixed(24),
        }
    }
}

impl MoodboardProps {
    setters!(create_item: Option<std::rc::Rc<dyn Fn(ReferenceInput)->MoodboardItem>>);
    reactive!(code: Option<String>, applied: bool, incoming: Option<ReferenceBatch>, column_width: f32, read_only: bool, loading: bool, max: usize);
    handler!(on_apply: Vec<MoodboardItem>, on_import_code: MoodboardImport, on_pick: ());
    binding!(items, Vec<MoodboardItem>, items_model, default_items, on_items_change);
    binding!(name, String, name_model, default_name, on_name_change);
}

/// Arrange image references and apply or share the board.
pub fn moodboard(props: MoodboardProps) -> Element {
    component(move || {
        let items = use_model(props.items);
        let name = use_model(props.name);
        let readonly = Computed::new(move || read(&props.read_only));
        let loading = Computed::new(move || read(&props.loading));
        let limit = Computed::new(move || read(&props.max));
        let width = Computed::new(move || finite(read(&props.column_width), 82.0, 260.0, 140.0));
        let applied = Computed::new(move || read(&props.applied));
        let code = Computed::new(move || {
            read(&props.code).unwrap_or_else(|| moodboard_code(&items.get().unwrap_or_default()))
        });
        let editing = Signal::new(false);
        let name_field = TextField::new("");
        let import_field = TextField::new("");
        let copied = crate::hooks::use_copy();
        let pending = Signal::new(false);
        let imported = Signal::new(None::<String>);
        let epoch = Signal::new(0_u64);
        let import = props.on_import_code;
        let apply = props.on_apply;
        let apply_guard = Signal::new(false);
        let _applied = gui::watch(move || (applied.get(), items.get()), move |_, _| apply_guard.set(false));
        let pick = props.on_pick;
        let source = Computed::new(move || read(&props.incoming));
        let accepted = Signal::new(None::<u64>);
        let make = props.create_item;
        let ingest = move |batch: &ReferenceBatch| {
            if readonly.get_untracked() || accepted.get_untracked() == Some(batch.id) {
                return;
            }
            accepted.set(Some(batch.id));
            items.update(|items| {
                for file in &batch.inputs {
                    if items.len() >= limit.get_untracked() {
                        break;
                    }
                    if !file.mime.starts_with("image/") {
                        continue;
                    }
                    let tile = make.as_ref().map_or_else(
                        || MoodboardItem {
                            id: file.id.clone(),
                            src: file.src.clone(),
                            alt: file.alt.clone(),
                            ..Default::default()
                        },
                        |f| f(file.clone()),
                    );
                    if !items.iter().any(|old| old.id == tile.id) {
                        items.push(tile);
                    }
                }
            });
        };
        let first = ingest.clone();
        gui::on_mounted(move || {
            if let Some(batch) = source.get_untracked() {
                first(&batch);
            }
        });
        let _source = gui::watch(
            move || source.get(),
            move |batch, _| {
                if let Some(batch) = batch {
                    ingest(batch);
                }
            },
        );
        let begin = move || {
            name_field.set_text(name.get_untracked().unwrap_or_default());
            editing.set(true);
            name_field.focus.focus();
        };
        let save = move || {
            let title = name_field.text();
            if !title.trim().is_empty() {
                name.set(title);
            }
            editing.set(false);
        };
        let start = Signal::new(None::<f32>);
        card()
            .named("moodboard")
            .child(
                row(8.0)
                    .child(show(
                        move || !editing.get(),
                        move || {
                            button("moodboard-name", move || name.get().unwrap_or_default())
                                .disabled(move || readonly.get())
                                .on_click(move |_| begin())
                        },
                    ))
                    .child(show(
                        move || editing.get(),
                        move || {
                            col(0.0)
                                .on_key_down(move |e| match e.key {
                                    Key::Named(NamedKey::Escape) => {
                                        editing.set(false);
                                        true
                                    }
                                    Key::Named(NamedKey::Enter)
                                        if name_field.edit.with_untracked(|e| e.preedit().is_none()) =>
                                    {
                                        save();
                                        true
                                    }
                                    _ => false,
                                })
                                .child(shadcn::input().field(name_field).named("moodboard-name-input"))
                        },
                    ))
                    .child(
                        button("moodboard-copy", move || {
                            if copied.copied() { "Copied".into() } else { code.get() }
                        })
                        .aria_label(move || Some(format!("Copy board code {}", code.get())))
                        .on_click(move |_| copied.copy(code.get_untracked())),
                    ),
            )
            .child(show(
                move || loading.get(),
                || text("Loading moodboard…").role(Role::Status),
            ))
            .child(show(
                move || !loading.get() && items.with(Vec::is_empty).unwrap_or(true),
                || text("Add images to build a moodboard"),
            ))
            .child(
                row(6.0)
                    .role(Role::List)
                    .aria_label("Board images")
                    .max_height(320.0)
                    .overflow(Overflow::Scroll)
                    .child(each(
                        move || {
                            items
                                .with(|items| items.iter().map(|i| i.id.clone()).collect::<Vec<_>>())
                                .unwrap_or_default()
                        },
                        Clone::clone,
                        move |item| {
                            let id = item.key();
                            let reorder_id = id.clone();
                            let drag_id = id.clone();
                            let delete = id.clone();
                            let found = Computed::new(move || {
                                items
                                    .with(|all| all.iter().find(|a| a.id == id).cloned())
                                    .flatten()
                                    .unwrap_or_default()
                            });
                            let image = move || found.get();
                            col(4.0)
                                .named("moodboard-image")
                                .focusable()
                                .role(Role::ListItem)
                                .width(move || width.get())
                                .flex_shrink(0.0)
                                .aria_label(move || {
                                    Some(format!("{} · image {}", image().alt, item.index().saturating_add(1)))
                                })
                                .on_key_down(move |event| {
                                    if readonly.get() {
                                        return false;
                                    }
                                    if matches!(event.key, Key::Named(NamedKey::Delete | NamedKey::Backspace)) {
                                        items.update(|all| all.retain(|i| i.id != delete));
                                        return true;
                                    }
                                    if !event.modifiers.alt {
                                        return false;
                                    }
                                    let sign = match event.key {
                                        Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => -1,
                                        Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => 1,
                                        _ => 0,
                                    };
                                    if sign != 0 {
                                        items.update(|all| {
                                            reorder(
                                                all,
                                                |i| i.id == reorder_id,
                                                |at, _| {
                                                    if sign < 0 {
                                                        at.saturating_sub(1)
                                                    } else {
                                                        at.saturating_add(1)
                                                    }
                                                },
                                            )
                                        });
                                        true
                                    } else {
                                        false
                                    }
                                })
                                .on_drag(move |event| match event.phase {
                                    DragPhase::Start if !readonly.get() && !event.on_control => {
                                        start.set(Some(event.x))
                                    }
                                    DragPhase::End => {
                                        if let Some(x) = start.get_untracked() {
                                            let dx = event.x - x;
                                            if dx.abs() > 32.0 && !readonly.get() {
                                                items.update(|all| {
                                                    reorder(
                                                        all,
                                                        |i| i.id == drag_id,
                                                        |i, _| {
                                                            if dx < 0.0 {
                                                                i.saturating_sub(1)
                                                            } else {
                                                                i.saturating_add(1)
                                                            }
                                                        },
                                                    )
                                                });
                                            }
                                        }
                                        start.set(None);
                                    }
                                    DragPhase::Cancel => start.set(None),
                                    _ => {}
                                })
                                .child(picture(
                                    {
                                        let image = image.clone();
                                        move || image().src
                                    },
                                    move || image().alt,
                                    110.0,
                                ))
                                .child(show(
                                    move || !readonly.get(),
                                    move || {
                                        let id = item.key();
                                        action("moodboard-remove", "Remove", move || {
                                            items.update(|all| all.retain(|i| i.id != id))
                                        })
                                    },
                                ))
                        },
                    )),
            )
            .child(
                row(6.0)
                    .children(pick.into_iter().map(|f| {
                        action("moodboard-add", "Add images", move || {
                            f.call(());
                        })
                        .disabled(move || readonly.get() || items.with(Vec::len).unwrap_or_default() >= limit.get())
                    }))
                    .children(apply.into_iter().map(|f| {
                        button("moodboard-apply", move || {
                            if applied.get() {
                                "In prompt".into()
                            } else {
                                "Apply to prompt".into()
                            }
                        })
                        .disabled(move || {
                            applied.get() || apply_guard.get() || items.with(Vec::is_empty).unwrap_or(true)
                        })
                        .on_click(move |_| {
                            if !apply_guard.get_untracked() {
                                apply_guard.set(true);
                                f.call(items.get_untracked().unwrap_or_default());
                            }
                        })
                    })),
            )
            .child(
                col(4.0)
                    .children(import.into_iter().map(|f| {
                        col(4.0)
                            .child(
                                shadcn::input()
                                    .field(import_field)
                                    .named("moodboard-import-field")
                                    .placeholder("Board code".to_owned()),
                            )
                            .child(
                                action("moodboard-import", "Import", move || {
                                    if pending.get_untracked() || readonly.get_untracked() {
                                        return;
                                    }
                                    let code = import_field.text().trim().to_owned();
                                    if code.is_empty() {
                                        imported.set(Some("Enter a board code".into()));
                                        return;
                                    }
                                    let id = epoch.get_untracked().saturating_add(1);
                                    epoch.set(id);
                                    pending.set(true);
                                    imported.set(None);
                                    f.call(MoodboardImport {
                                        code,
                                        answer: StudioAnswer(Callback::new(move |result: Result<(), String>| {
                                            if epoch.is_alive()
                                                && epoch.get_untracked() == id
                                                && pending.get_untracked()
                                            {
                                                pending.set(false);
                                                imported
                                                    .set(Some(result.err().unwrap_or_else(|| "Board imported".into())));
                                            }
                                        })),
                                    });
                                })
                                .disabled(move || pending.get() || readonly.get()),
                            )
                    }))
                    .child(text_bound(move || imported.get().unwrap_or_default()).role(Role::Status)),
            )
    })
    .into_element()
}
