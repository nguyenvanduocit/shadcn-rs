//! An accessible windowed grid of style presets, including bounded multiselect.
use super::{
    image_generation::focus_item,
    image_loader::{column, picture, row},
};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, each, once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, FocusHandle, ImageSource, NamedKey, Registry, Role, Signal};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{
    MessageScrollerDefaultScrollPosition, MessageScrollerProps, MessageScrollerScrollAlign,
    MessageScrollerScrollOptions, message_scroller, message_scroller_provider,
};
use std::{collections::BTreeSet, fmt, rc::Rc};

/// A preview drawn in the mounted tile's scope.
#[derive(Clone)]
pub struct StylePreview(Rc<dyn Fn() -> Element>);
impl StylePreview {
    /// Retain a painter for the preset tile.
    pub fn new<E: IntoElement>(f: impl Fn() -> E + 'static) -> Self {
        Self(Rc::new(move || f().into_element()))
    }
}
impl fmt::Debug for StylePreview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StylePreview").finish_non_exhaustive()
    }
}
impl PartialEq for StylePreview {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for StylePreview {}
/// A style option with an image or a custom preview.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StylePreset {
    /// Stable style id.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Extra words included in the accessible name.
    pub description: Option<String>,
    /// Host-decoded thumbnail.
    pub thumbnail: Option<ImageSource>,
    /// Custom preview, taking precedence over the thumbnail.
    pub render: Option<StylePreview>,
    /// Whether this style is unavailable.
    pub disabled: bool,
}
// Pictures compare by their shared pixels, so equality is total.
impl Eq for StylePreset {}
/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct StylePickerProps {
    /// Styles.
    pub styles: Value<Vec<StylePreset>>,
    /// Value.
    pub value: Bind<Vec<String>>,
    /// Multiple.
    pub multiple: Value<bool>,
    /// Max.
    pub max: Value<Option<usize>>,
    /// None option.
    pub none_option: Value<Option<String>>,
    /// Columns.
    pub columns: Value<Option<usize>>,
    /// Loading.
    pub loading: Value<bool>,
    /// Loading count.
    pub loading_count: Value<usize>,
    /// Empty.
    pub empty: Value<String>,
    /// Disabled.
    pub disabled: Value<bool>,
    /// Label.
    pub label: Value<String>,
}
impl Default for StylePickerProps {
    fn default() -> Self {
        Self {
            styles: Value::Fixed(Vec::new()),
            value: Bind::default(),
            multiple: Value::Fixed(false),
            max: Value::Fixed(None),
            none_option: Value::Fixed(None),
            columns: Value::Fixed(None),
            loading: Value::Fixed(false),
            loading_count: Value::Fixed(6),
            empty: Value::Fixed("No styles available".to_owned()),
            disabled: Value::Fixed(false),
            label: Value::Fixed("Style".to_owned()),
        }
    }
}
impl StylePickerProps {
    setters!(value: Bind<Vec<String>>);
    /// Bind styles to a value or getter.
    #[must_use]
    pub fn styles<M>(mut self, value: impl IntoValue<Vec<StylePreset>, M>) -> Self {
        self.styles = value.into_value();
        self
    }

    /// Bind multiple to a value or getter.
    #[must_use]
    pub fn multiple<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.multiple = value.into_value();
        self
    }

    /// Bind max to a value or getter.
    #[must_use]
    pub fn max<M>(mut self, value: impl IntoValue<Option<usize>, M>) -> Self {
        self.max = value.into_value();
        self
    }

    /// Bind none option to a value or getter.
    #[must_use]
    pub fn none_option<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.none_option = value.into_value();
        self
    }

    /// Bind columns to a value or getter.
    #[must_use]
    pub fn columns<M>(mut self, value: impl IntoValue<Option<usize>, M>) -> Self {
        self.columns = value.into_value();
        self
    }

    /// Bind loading to a value or getter.
    #[must_use]
    pub fn loading<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.loading = value.into_value();
        self
    }

    /// Bind loading count to a value or getter.
    #[must_use]
    pub fn loading_count<M>(mut self, value: impl IntoValue<usize, M>) -> Self {
        self.loading_count = value.into_value();
        self
    }

    /// Bind empty to a value or getter.
    #[must_use]
    pub fn empty<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.empty = value.into_value();
        self
    }

    /// Bind disabled to a value or getter.
    #[must_use]
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }

    /// Bind label to a value or getter.
    #[must_use]
    pub fn label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.label = value.into_value();
        self
    }
}
impl StylePickerProps {
    /// Initial value when locally owned.
    pub fn default_value(mut self, value: Vec<String>) -> Self {
        self.value = self.value.with_default(value);
        self
    }
    /// Observe value changes.
    pub fn on_value_change(mut self, action: impl Into<Callback<Vec<String>>>) -> Self {
        self.value = self.value.on_change(action);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tile {
    None(String),
    Style(StylePreset),
}
impl Tile {
    fn key(&self) -> String {
        match self {
            Self::None(_) => "none".into(),
            Self::Style(s) => format!("style:{}", s.id),
        }
    }
    fn disabled(&self) -> bool {
        matches!(self,Self::Style(p) if p.disabled)
    }
    fn label(&self) -> &str {
        match self {
            Self::None(s) => s,
            Self::Style(s) => &s.label,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
struct StyleRow {
    key: String,
    tiles: Vec<Tile>,
}

fn tile_width(columns: usize) -> f32 {
    let n = f32::from(u16::try_from(columns.max(1)).unwrap_or(u16::MAX));
    (100.0 / n - 1.2).max(1.0)
}
fn column_at_width(width: f32) -> usize {
    (1_u16..=32)
        .rev()
        .find(|n| f32::from(*n) * 104.0 <= width)
        .map_or(1, usize::from)
}

/// Show the style choices. Only visible rows construct thumbnails.
pub fn style_picker(p: StylePickerProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let model = use_model(p.value.clone());
        let foci = Registry::<(String, FocusHandle)>::new();
        let focus = Signal::new(None::<String>);
        let measured = Signal::new(3_usize);
        let width = Signal::new(384.0_f32);
        let layout = p.columns.clone();
        let columns = Computed::new(move || read(&layout).unwrap_or_else(|| measured.get()).clamp(1, 32));
        let input = p.clone();
        let tiles = Computed::new(move || {
            let mut seen = BTreeSet::new();
            read(&input.none_option)
                .map(Tile::None)
                .into_iter()
                .chain(
                    read(&input.styles)
                        .into_iter()
                        .filter(|s| seen.insert(s.id.clone()))
                        .map(Tile::Style),
                )
                .collect::<Vec<_>>()
        });
        let rows = Computed::new(move || {
            tiles.with(|v| {
                v.chunks(columns.get())
                    .filter_map(|chunk| {
                        Some(StyleRow {
                            key: chunk.first()?.key(),
                            tiles: chunk.to_vec(),
                        })
                    })
                    .collect::<Vec<_>>()
            })
        });
        let valid = Computed::new(move || {
            tiles.with(|items| {
                items
                    .iter()
                    .filter_map(|t| {
                        if let Tile::Style(s) = t {
                            Some(s.id.clone())
                        } else {
                            None
                        }
                    })
                    .collect::<BTreeSet<_>>()
            })
        });
        let selection_policy = p.multiple.clone();
        let _selection_prune = gui::watch(
            move || valid.get(),
            move |alive, _| {
                if !model.is_controlled() {
                    let mut current = model.get_untracked().unwrap_or_default();
                    let before = current.len();
                    current.retain(|id| alive.contains(id));
                    if current.len() != before {
                        model.set(current);
                    }
                }
            },
        );
        let chosen = Computed::new(move || {
            valid.with(|valid| {
                let mut seen = BTreeSet::new();
                model
                    .get()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|v| valid.contains(v) && seen.insert(v.clone()))
                    .take(if read(&selection_policy) { usize::MAX } else { 1 })
                    .collect::<Vec<_>>()
            })
        });
        let options = p.clone();
        let select = move |tile: &Tile| {
            if read(&options.disabled) || tile.disabled() {
                return;
            }
            match tile {
                Tile::None(_) => model.set(Vec::new()),
                Tile::Style(s) => {
                    let mut next = chosen.get_untracked();
                    if read(&options.multiple) {
                        if next.contains(&s.id) {
                            next.retain(|id| id != &s.id);
                        } else if read(&options.max).is_none_or(|n| next.len() < n) {
                            next.push(s.id.clone());
                        } else {
                            return;
                        }
                    } else {
                        next = vec![s.id.clone()];
                    }
                    model.set(next);
                }
            }
        };
        let resting = Computed::new(move || {
            tiles.with(|tiles| {
                let saved = focus.get();
                let picks = chosen.get();
                tiles
                    .iter()
                    .find(|t| !t.disabled() && saved.as_ref() == Some(&t.key()))
                    .or_else(|| {
                        tiles.iter().find(|t| {
                            !t.disabled()
                                && match t {
                                    Tile::Style(s) => picks.contains(&s.id),
                                    Tile::None(_) => picks.is_empty(),
                                }
                        })
                    })
                    .or_else(|| tiles.iter().find(|t| !t.disabled()))
                    .map(Tile::key)
            })
        });
        let (loading, skeleton, empty, empty_copy, grid, status) = (
            p.loading.clone(),
            p.clone(),
            p.clone(),
            p.empty.clone(),
            p.clone(),
            p.clone(),
        );
        let direction = primitives::use_direction(None);
        column(8.0)
            .named("style-picker")
            .on_measured(move |gui::Placed { bounds: b, .. }| {
                width.set(b.width);
                measured.set(column_at_width(b.width));
            })
            .child(show(
                move || read(&loading),
                move || {
                    let count = skeleton.loading_count.clone();
                    row(6.0)
                        .named("style-picker-loading")
                        .aria_label("Loading styles")
                        .child(each(
                            move || (0..read(&count).min(64)).collect(),
                            |i| *i,
                            move |_| {
                                div()
                                    .width(move || pct(tile_width(columns.get())))
                                    .aspect_ratio(1.25)
                                    .aria_hidden(true)
                                    .radius(move || c.get().radius.md)
                                    .background(move || Some(c.get().inset))
                            },
                        ))
                },
            ))
            .child(show(
                move || !read(&empty.loading) && tiles.with(|v| v.iter().all(|t| matches!(t, Tile::None(_)))),
                move || {
                    let message = empty_copy.clone();
                    text_bound(move || read(&message)).named("style-picker-empty")
                },
            ))
            .child(show(
                move || !read(&p.loading) && tiles.with(|v| !v.is_empty()),
                move || {
                    let (grid, select) = (grid.clone(), select.clone());
                    message_scroller_provider(
                        MessageScrollerProps::default()
                            .default_scroll_position(MessageScrollerDefaultScrollPosition::Start),
                        move |scroller| {
                            let scroll = scroller.clone();
                            let (label, radio, keys, availability) =
                                (grid.label.clone(), grid.multiple.clone(), grid.clone(), grid.clone());
                            let arrow_select = select.clone();
                            message_scroller()
                                .height(move || {
                                    let count = rows.with(Vec::len).clamp(1, 3);
                                    let tile = width.get() * tile_width(columns.get()) / 100.0;
                                    f32::from(u16::try_from(count).unwrap_or(3)) * (tile + 58.0)
                                })
                                .child(
                                    scroller
                                        .viewport(
                                            move || rows.get(),
                                            |r: &StyleRow| (&r.key, false),
                                            move |_, line| {
                                                let (select, policy) = (select.clone(), availability.clone());
                                                row(6.0).min_height(106.0).child(each(
                                                    move || line.with(|r| r.tiles.clone()),
                                                    Tile::key,
                                                    move |tile| {
                                                        let handle = FocusHandle::new();
                                                        foci.register((tile.key(), handle));
                                                        let i = Interaction::new();
                                                        let (p, cap, kind, action) = (
                                                            policy.disabled.clone(),
                                                            policy.clone(),
                                                            policy.multiple.clone(),
                                                            select.clone(),
                                                        );
                                                        let selection = move || {
                                                            chosen.with(|v| {
                                                                tile.with_item(|t| match t {
                                                                    Tile::None(_) => v.is_empty(),
                                                                    Tile::Style(s) => v.contains(&s.id),
                                                                })
                                                            })
                                                        };
                                                        let hard = move || read(&p) || tile.with_item(Tile::disabled);
                                                        let blocked = move || {
                                                            read(&cap.multiple)
                                                                && !selection()
                                                                && tile.with_item(|t| matches!(t, Tile::Style(_)))
                                                                && read(&cap.max)
                                                                    .is_some_and(|max| chosen.with(Vec::len) >= max)
                                                        };
                                                        let can_select = blocked.clone();
                                                        let hard_click = hard.clone();
                                                        let use_tile = move || {
                                                            if !hard_click() && !can_select() {
                                                                focus.set(Some(tile.key()));
                                                                action(&tile.item_untracked());
                                                            }
                                                        };
                                                        let activate = use_tile.clone();
                                                        column(4.0)
                                                            .named("style-picker-tile")
                                                            .width(move || pct(tile_width(columns.get())))
                                                            .role(move || {
                                                                if read(&kind) {
                                                                    Role::CheckBox
                                                                } else {
                                                                    Role::RadioButton
                                                                }
                                                            })
                                                            .disabled(hard)
                                                            .unavailable(blocked)
                                                            .focusable()
                                                            .track_focus(handle)
                                                            .interaction(i)
                                                            .tab_stop(move || {
                                                                resting.get().as_ref() == Some(&tile.key())
                                                            })
                                                            .aria_checked(move || Some(gui::Toggled::from(selection())))
                                                            .aria_label(move || {
                                                                Some(tile.with_item(|t| match t {
                                                                    Tile::None(label) => label.clone(),
                                                                    Tile::Style(s) => {
                                                                        s.description.as_ref().map_or_else(
                                                                            || s.label.clone(),
                                                                            |d| format!("{}, {d}", s.label),
                                                                        )
                                                                    }
                                                                }))
                                                            })
                                                            .on_click(move |_| use_tile())
                                                            .on_key_down(move |e| {
                                                                if e.is(NamedKey::Space) || e.is(NamedKey::Enter) {
                                                                    if !e.repeat {
                                                                        activate();
                                                                    }
                                                                    true
                                                                } else {
                                                                    false
                                                                }
                                                            })
                                                            .child(
                                                                div()
                                                                    .width(pct(100.0))
                                                                    .aspect_ratio(1.0)
                                                                    .position(Position::Relative)
                                                                    .radius(move || c.get().radius.md)
                                                                    .overflow(Overflow::Hidden)
                                                                    .background(move || Some(c.get().inset))
                                                                    .border(1.0)
                                                                    .border_color(move || c.get().border)
                                                                    .ring(move || {
                                                                        (selection() || i.focus_visible())
                                                                            .then(|| Ring::new(2.0, c.get().accent))
                                                                    })
                                                                    .child(dynamic_view(
                                                                        move || {
                                                                            tile.with_item(|t| {
                                                                                if let Tile::Style(s) = t {
                                                                                    s.render.clone()
                                                                                } else {
                                                                                    None
                                                                                }
                                                                            })
                                                                        },
                                                                        move |render| {
                                                                            if let Some(r) = render {
                                                                                (r.0)()
                                                                            } else {
                                                                                div()
                                                                                    .position(Position::Absolute)
                                                                                    .inset(0.0)
                                                                                    .child(picture(
                                                                                        move || {
                                                                                            tile.with_item(|t| {
                                                                                                if let Tile::Style(s) =
                                                                                                    t
                                                                                                {
                                                                                                    s.thumbnail.clone()
                                                                                                } else {
                                                                                                    None
                                                                                                }
                                                                                            })
                                                                                        },
                                                                                        move || {
                                                                                            tile.with_item(|t| t.label().to_owned())
                                                                                        },
                                                                                    ))
                                                                                    .into_element()
                                                                            }
                                                                        },
                                                                    ))
                                                                    .child(show(selection, move || {
                                                                        text("✓")
                                                                            .aria_hidden(true)
                                                                            .pass_through()
                                                                            .position(Position::Absolute)
                                                                            .top(4.0)
                                                                            .right(4.0)
                                                                            .padding(3.0)
                                                                            .radius(move || c.get().radius.sm)
                                                                            .background(move || Some(c.get().card))
                                                                    })),
                                                            )
                                                            .child(
                                                                text_bound(move || {
                                                                    tile.with_item(|t| t.label().to_owned())
                                                                })
                                                                .text_size(13.0),
                                                            )
                                                            .child(
                                                                text_bound(move || {
                                                                    tile.with_item(|t| match t {
                                                                        Tile::Style(style) => style
                                                                            .description
                                                                            .clone()
                                                                            .unwrap_or_default(),
                                                                        Tile::None(_) => String::new(),
                                                                    })
                                                                })
                                                                .text_size(11.0)
                                                                .text_color(move || c.get().fg_muted)
                                                                .aria_hidden(true),
                                                            )
                                                    },
                                                ))
                                            },
                                        )
                                        .gap(8.0)
                                        .viewport(move |v| {
                                            let (label, radio, keys, scroll, select) = (
                                                label.clone(),
                                                radio.clone(),
                                                keys.clone(),
                                                scroll.clone(),
                                                arrow_select.clone(),
                                            );
                                            v.named("style-picker-grid")
                                                .role(move || if read(&radio) { Role::Group } else { Role::RadioGroup })
                                                .aria_label(move || Some(read(&label)))
                                                .on_key_down(move |e| {
                                                    if read(&keys.disabled) {
                                                        return false;
                                                    }
                                                    let target = rows.with_untracked(|rows| {
                                                        let r = resting.get_untracked();
                                                        let (line, at) =
                                                            rows.iter().enumerate().find_map(|(y, row)| {
                                                                row.tiles
                                                                    .iter()
                                                                    .position(|t| Some(t.key()) == r)
                                                                    .map(|x| (y, x))
                                                            })?;
                                                        let row = rows.get(line)?;
                                                        let back = (e.is(NamedKey::ArrowLeft)
                                                            && direction.get() == Direction::Ltr)
                                                            || (e.is(NamedKey::ArrowRight)
                                                                && direction.get() == Direction::Rtl);
                                                        if e.is(NamedKey::Home) || e.is(NamedKey::End) {
                                                            let range = if e.modifiers.control {
                                                                rows
                                                            } else {
                                                                std::slice::from_ref(row)
                                                            };
                                                            let edge = range.iter().flat_map(|r| &r.tiles);
                                                            return if e.is(NamedKey::Home) {
                                                                edge.filter(|t| !t.disabled()).next().cloned()
                                                            } else {
                                                                edge.filter(|t| !t.disabled()).next_back().cloned()
                                                            };
                                                        }
                                                        if e.is(NamedKey::ArrowLeft) || e.is(NamedKey::ArrowRight) {
                                                            let iter = rows.iter().flat_map(|r| &r.tiles);
                                                            let global = line
                                                                .saturating_mul(columns.get_untracked())
                                                                .saturating_add(at);
                                                            return if back {
                                                                iter.take(global)
                                                                    .filter(|t| !t.disabled())
                                                                    .last()
                                                                    .cloned()
                                                            } else {
                                                                iter.skip(global + 1).find(|t| !t.disabled()).cloned()
                                                            };
                                                        }
                                                        if e.is(NamedKey::ArrowUp) {
                                                            return rows.iter().take(line).rev().find_map(|r| {
                                                                r.tiles.get(at).filter(|t| !t.disabled()).cloned()
                                                            });
                                                        }
                                                        if e.is(NamedKey::ArrowDown) {
                                                            return rows.iter().skip(line + 1).find_map(|r| {
                                                                r.tiles.get(at).filter(|t| !t.disabled()).cloned()
                                                            });
                                                        }
                                                        None
                                                    });
                                                    if let Some(tile) = target {
                                                        let key = tile.key();
                                                        focus.set(Some(key.clone()));
                                                        if !read(&keys.multiple) {
                                                            select(&tile);
                                                        }
                                                        if let Some(at) = rows.with_untracked(|rs| {
                                                            rs.iter()
                                                                .position(|r| r.tiles.iter().any(|t| t.key() == key))
                                                        }) {
                                                            scroll.scroll_to_message(
                                                                at,
                                                                MessageScrollerScrollOptions::default()
                                                                    .align(MessageScrollerScrollAlign::Nearest),
                                                            );
                                                        }
                                                        focus_item(foci, &key);
                                                        gui::after_layout(move || focus_item(foci, &key));
                                                        true
                                                    } else {
                                                        false
                                                    }
                                                })
                                        }),
                                )
                        },
                    )
                },
            ))
            .child(crate::conversation::parts::announcer(
                "style-picker-announcement",
                move || {
                    if !read(&status.multiple) || read(&status.loading) {
                        return String::new();
                    }
                    let count = chosen.with(Vec::len);
                    read(&status.max)
                        .map_or_else(|| format!("{count} selected"), |n| format!("{count} of {n} selected"))
                },
            ))
    })
    .into_element()
}
