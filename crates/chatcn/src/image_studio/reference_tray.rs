//! Manage image references, roles, weight, and ordering.

use super::generation_parts::reorder;
use super::relight_sphere::range;
use super::studio_parts::{action, button, card, col, picture, row};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::each;
use gui::component::once::{component, use_model};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, DragPhase, Key, NamedKey, Role, Signal, text_bound};

/// How a reference conditions the result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReferenceKind {
    /// Visual treatment.
    #[default]
    Style,
    /// Character identity.
    Character,
    /// Composition.
    Composition,
}
impl ReferenceKind {
    fn label(self) -> &'static str {
        match self {
            Self::Style => "Style",
            Self::Character => "Character",
            Self::Composition => "Composition",
        }
    }
    fn next(self) -> Self {
        match self {
            Self::Style => Self::Character,
            Self::Character => Self::Composition,
            Self::Composition => Self::Style,
        }
    }
}
/// An accepted reference.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StudioReference {
    /// Stable id.
    pub id: String,
    /// Decoded image.
    pub src: Option<gui::ImageSource>,
    /// Image description.
    pub alt: String,
    /// Conditioning kind.
    pub kind: ReferenceKind,
    /// Strength percentage.
    pub weight: u8,
}
#[derive(Clone, Debug, PartialEq)]
struct ReferenceKey(StudioReference);
impl Eq for ReferenceKey {}
enum ReferenceChange {
    Kind(ReferenceKind),
    Weight(u8),
}
/// Image returned by a host picker or a drop handler.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReferenceInput {
    /// Stable id supplied by the host.
    pub id: String,
    /// Decoded image.
    pub src: Option<gui::ImageSource>,
    /// Image description.
    pub alt: String,
    /// MIME type.
    pub mime: String,
    /// Original encoded byte count.
    pub bytes: u64,
}
/// One picker or drop delivery.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReferenceBatch {
    /// Host-generated batch id.
    pub id: u64,
    /// Sources in order.
    pub inputs: Vec<ReferenceInput>,
}
/// Why a reference was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReferenceRejection {
    /// Not an allowed image type.
    Type,
    /// Encoded file too large.
    Size,
    /// The tray is full.
    Full,
}
/// Configuration for reference tray.
#[non_exhaustive]
#[derive(Clone)]
pub struct ReferenceTrayProps {
    /// Reference images.
    pub value: Bind<Vec<StudioReference>>,
    /// Maximum references.
    pub max: Value<usize>,
    /// Initial role for an incoming reference.
    pub default_kind: Value<ReferenceKind>,
    /// Accepted MIME types.
    pub accept: Value<Vec<String>>,
    /// Maximum encoded file bytes.
    pub max_file_size: Value<u64>,
    /// Host reference factory.
    pub create_reference: Option<std::rc::Rc<dyn Fn(ReferenceInput, ReferenceKind) -> StudioReference>>,
    /// Report rejected inputs.
    pub on_reject: Option<Callback<(ReferenceRejection, usize)>>,
    /// Ask the host to pick reference files.
    pub on_pick: Option<Callback<()>>,
    /// Host picker or drop result with a unique batch id.
    pub incoming: Value<Option<ReferenceBatch>>,
    /// Lock editing.
    pub disabled: Value<bool>,
    /// Tray name.
    pub label: Value<String>,
    /// Mirror reordering keys.
    pub rtl: Value<bool>,
}

impl Default for ReferenceTrayProps {
    fn default() -> Self {
        Self {
            value: Bind::default_value(Vec::new()),
            max: Value::Fixed(6),
            default_kind: Value::Fixed(ReferenceKind::Style),
            accept: Value::Fixed(vec!["image/*".into()]),
            max_file_size: Value::Fixed(20_000_000),
            create_reference: None,
            on_reject: None,
            on_pick: None,
            incoming: Value::Fixed(None),
            disabled: Value::Fixed(false),
            label: Value::Fixed("References".into()),
            rtl: Value::Fixed(false),
        }
    }
}

impl ReferenceTrayProps {
    setters!(create_reference: Option<std::rc::Rc<dyn Fn(ReferenceInput,ReferenceKind)->StudioReference>>);
    reactive!(max: usize, default_kind: ReferenceKind, accept: Vec<String>, max_file_size: u64, incoming: Option<ReferenceBatch>, disabled: bool, label: String, rtl: bool);
    handler!(on_reject: (ReferenceRejection,usize), on_pick: ());
    binding!(value, Vec<StudioReference>, value_model, default_value, on_value_change);
}

/// Manage image references, roles, weight, and ordering.
pub fn reference_tray(props: ReferenceTrayProps) -> Element {
    component(move || {
        let model = use_model(props.value);
        let max = Computed::new(move || read(&props.max));
        let disabled = Computed::new(move || read(&props.disabled));
        let incoming = Computed::new(move || read(&props.incoming));
        let accept = props.accept;
        let limit = props.max_file_size;
        let factory = props.create_reference;
        let ordered = Signal::new(None::<u64>);
        let apply = move |batch: &ReferenceBatch| {
            if disabled.get_untracked() || ordered.get_untracked() == Some(batch.id) {
                return;
            }
            ordered.set(Some(batch.id));
            let mut next = model.get_untracked().unwrap_or_default();
            let kind = read(&props.default_kind);
            let mut rejected = std::collections::BTreeMap::new();
            for source in &batch.inputs {
                let reason = if !read(&accept)
                    .iter()
                    .any(|ty| ty == &source.mime || ty == "image/*" && source.mime.starts_with("image/"))
                {
                    Some(ReferenceRejection::Type)
                } else if source.bytes > read(&limit) {
                    Some(ReferenceRejection::Size)
                } else if next.len() >= max.get_untracked() {
                    Some(ReferenceRejection::Full)
                } else {
                    None
                };
                if let Some(reason) = reason {
                    let count = rejected.entry(reason).or_insert(0_usize);
                    *count = count.saturating_add(1);
                    continue;
                }
                let reference = factory.as_ref().map_or_else(
                    || StudioReference {
                        id: source.id.clone(),
                        src: source.src.clone(),
                        alt: source.alt.clone(),
                        kind,
                        weight: 100,
                    },
                    |factory| factory(source.clone(), kind),
                );
                if !next.iter().any(|r| r.id == reference.id) {
                    next.push(reference);
                }
            }
            model.set(next);
            if let Some(f) = &props.on_reject {
                for item in rejected {
                    f.call(item);
                }
            }
        };
        let initial = apply.clone();
        gui::on_mounted(move || {
            if let Some(batch) = incoming.get_untracked() {
                initial(&batch);
            }
        });
        let _incoming = gui::watch(
            move || incoming.get(),
            move |batch, _| {
                if let Some(batch) = batch {
                    apply(batch);
                }
            },
        );
        let note = Signal::new(String::new());
        let drag = Signal::new(None::<f32>);
        let rtl = Computed::new(move || read(&props.rtl));
        let c = crate::use_chatcn();
        card()
            .named("reference-tray")
            .role(Role::List)
            .aria_label(move || Some(read(&props.label)))
            .child(text_bound(move || {
                format!(
                    "{} / {} references",
                    model.with(Vec::len).unwrap_or_default(),
                    max.get()
                )
            }))
            .child(row(8.0).overflow(Overflow::Scroll).child(each(
                move || model.get().unwrap_or_default().into_iter().map(ReferenceKey).collect(),
                |r| r.0.id.clone(),
                move |item| {
                    let id = item.key();
                    let key_id = id.clone();
                    let move_id = id.clone();
                    let photo = move || item.with_item(|r| r.0.src.clone());
                    let update = move |change: ReferenceChange| {
                        model.update(|all| {
                            if let Some(reference) = all.iter_mut().find(|r| r.id == id) {
                                match change {
                                    ReferenceChange::Kind(kind) => reference.kind = kind,
                                    ReferenceChange::Weight(weight) => reference.weight = weight,
                                }
                            }
                        })
                    };
                    let update = std::rc::Rc::new(update);
                    let weight = update.clone();
                    let remove_id = item.key();
                    let move_alt = item.key();
                    col(4.0)
                        .named("reference-tray-card")
                        .role(Role::ListItem)
                        .width(136.0)
                        .flex_shrink(0.0)
                        .focusable()
                        .aria_label(move || {
                            Some(item.with_item(|r| format!("{} · {} · {}%", r.0.alt, r.0.kind.label(), r.0.weight)))
                        })
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .radius(move || c.get().radius.md)
                        .disabled(move || disabled.get())
                        .on_key_down(move |e| {
                            if matches!(e.key, Key::Named(NamedKey::Delete | NamedKey::Backspace)) {
                                model.update(|all| all.retain(|r| r.id != key_id));
                                note.set("Reference removed".into());
                                return true;
                            }
                            if !e.modifiers.alt {
                                return false;
                            }
                            let left = rtl.get();
                            let hop = match e.key {
                                Key::Named(NamedKey::ArrowLeft) => Some(if left { 1 } else { -1 }),
                                Key::Named(NamedKey::ArrowRight) => Some(if left { -1 } else { 1 }),
                                Key::Named(NamedKey::Home) => Some(-2),
                                Key::Named(NamedKey::End) => Some(2),
                                _ => None,
                            };
                            if let Some(hop) = hop {
                                model.update(|all| {
                                    reorder(
                                        all,
                                        |r| r.id == move_alt,
                                        |i, last| match hop {
                                            -2 => 0,
                                            -1 => i.saturating_sub(1),
                                            1 => i.saturating_add(1),
                                            _ => last,
                                        },
                                    )
                                });
                                note.set("Reference moved".into());
                                true
                            } else {
                                false
                            }
                        })
                        .on_drag(move |e| match e.phase {
                            DragPhase::Start if !e.on_control => drag.set(Some(e.x)),
                            DragPhase::End => {
                                if let Some(start) = drag.get_untracked() {
                                    let dx = e.x - start;
                                    if dx.abs() > 32.0 {
                                        model.update(|all| {
                                            reorder(
                                                all,
                                                |r| r.id == move_id,
                                                |i, _| {
                                                    if dx > 0.0 {
                                                        i.saturating_add(1)
                                                    } else {
                                                        i.saturating_sub(1)
                                                    }
                                                },
                                            )
                                        });
                                    }
                                }
                                drag.set(None);
                            }
                            DragPhase::Cancel => drag.set(None),
                            _ => {}
                        })
                        .child(picture(photo, move || item.with_item(|r| r.0.alt.clone()), 84.0))
                        .child(
                            button("reference-tray-kind", move || {
                                item.with_item(|r| r.0.kind.label().to_owned())
                            })
                            .on_click(move |_| update(ReferenceChange::Kind(item.with_item(|r| r.0.kind.next())))),
                        )
                        .child(range(
                            "reference-tray-weight",
                            "Weight",
                            0.0,
                            100.0,
                            5.0,
                            move || item.with_item(|r| f32::from(r.0.weight)),
                            move |v| {
                                weight(ReferenceChange::Weight(
                                    (0..=100_u8).find(|n| f32::from(*n) >= v).unwrap_or(100),
                                ))
                            },
                        ))
                        .child(action("reference-tray-remove", "Remove", move || {
                            model.update(|all| all.retain(|r| r.id != remove_id));
                            note.set("Reference removed".into());
                        }))
                },
            )))
            .children(props.on_pick.into_iter().map(|f| {
                action("reference-tray-add", "Add reference", move || {
                    f.call(());
                })
                .disabled(move || disabled.get() || model.with(Vec::len).unwrap_or_default() >= max.get())
            }))
            .child(crate::conversation::parts::announcer(
                "reference-tray-live",
                move || note.get(),
            ))
    })
    .into_element()
}
