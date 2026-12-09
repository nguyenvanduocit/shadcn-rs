//! A windowed feed of generation groups and their outputs.

use super::generation_metadata::ImageParameters;
use super::generation_parts::StudioImage;
use super::studio_parts::{StudioStatus, action, button, card, col, finite, picture, step_index, window};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, FocusHandle, Key, ListState, NamedKey, Role, Signal, text, text_bound};

/// One prompt and its generated outputs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GenerationGroup {
    /// Stable group id.
    pub id: String,
    /// Generation prompt.
    pub prompt: String,
    /// Optional model name.
    pub model: Option<String>,
    /// Unix generation time.
    pub created_at: Option<u64>,
    /// Outputs in generation order.
    pub images: Vec<StudioImage>,
}
/// Selection payload and a focus return target.
#[derive(Clone, Debug)]
pub struct GenerationOpen {
    /// Selected output.
    pub image: StudioImage,
    /// Owning group.
    pub group: GenerationGroup,
    /// Tile focus handle.
    pub focus: FocusHandle,
}
#[derive(Clone, Debug, Default, PartialEq)]
struct FeedRow {
    id: String,
    group: usize,
    first: bool,
    images: Vec<StudioImage>,
}
#[derive(Clone, Debug)]
struct FeedImage(StudioImage);
impl PartialEq for FeedImage {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
            && self.0.src == other.0.src
            && self.0.thumbnail == other.0.thumbnail
            && self.0.alt == other.0.alt
            && self.0.width == other.0.width
            && self.0.height == other.0.height
            && self.0.status == other.0.status
            && self.0.progress.map(f32::to_bits) == other.0.progress.map(f32::to_bits)
            && self.0.error == other.0.error
            && parameters_equal(self.0.parameters.as_ref(), other.0.parameters.as_ref())
    }
}
impl Eq for FeedImage {}
fn row_layout(gap: impl Fn() -> f32 + 'static) -> gui::Div {
    gui::div().display(Display::Flex).gap(gap)
}
/// Configuration for generation feed.
#[non_exhaustive]
#[derive(Clone)]
pub struct GenerationFeedProps {
    /// Newest-first groups.
    pub groups: Value<Vec<GenerationGroup>>,
    /// Open a ready output with a return focus target.
    pub on_open: Option<Callback<GenerationOpen>>,
    /// Render per-tile controls.
    pub render_actions: Option<std::rc::Rc<dyn Fn(GenerationOpen) -> Element>>,
    /// Render group actions.
    pub render_group_actions: Option<std::rc::Rc<dyn Fn(GenerationGroup) -> Element>>,
    /// Retry a failed output.
    pub on_retry: Option<Callback<(StudioImage, GenerationGroup)>>,
    /// Roving focus image id.
    pub active_id: Bind<String>,
    /// First page loading.
    pub loading: Value<bool>,
    /// More pages are available.
    pub has_more: Value<bool>,
    /// A page is loading.
    pub loading_more: Value<bool>,
    /// Request the next page.
    pub on_load_more: Option<Callback<()>>,
    /// Empty slot.
    pub empty: Option<Element>,
    /// Preferred tile width.
    pub min_column_width: Value<f32>,
    /// Column limit.
    pub max_columns: Value<u16>,
    /// Tile gap.
    pub gap: Value<f32>,
    /// Feed inset.
    pub padding: Value<f32>,
    /// Feed name.
    pub label: Value<String>,
}

impl Default for GenerationFeedProps {
    fn default() -> Self {
        Self {
            groups: Value::Fixed(Vec::new()),
            on_open: None,
            render_actions: None,
            render_group_actions: None,
            on_retry: None,
            active_id: Bind::default_value(String::new()),
            loading: Value::Fixed(false),
            has_more: Value::Fixed(false),
            loading_more: Value::Fixed(false),
            on_load_more: None,
            empty: None,
            min_column_width: Value::Fixed(200.0),
            max_columns: Value::Fixed(5),
            gap: Value::Fixed(8.0),
            padding: Value::Fixed(16.0),
            label: Value::Fixed("Generations".into()),
        }
    }
}

impl GenerationFeedProps {
    setters!(render_actions: Option<std::rc::Rc<dyn Fn(GenerationOpen) -> Element>>, render_group_actions: Option<std::rc::Rc<dyn Fn(GenerationGroup) -> Element>>, empty: Option<Element>);
    reactive!(groups: Vec<GenerationGroup>, loading: bool, has_more: bool, loading_more: bool, min_column_width: f32, max_columns: u16, gap: f32, padding: f32, label: String);
    handler!(on_open: GenerationOpen, on_retry: (StudioImage,GenerationGroup), on_load_more: ());
    binding!(active_id, String, active_id_model, default_active_id, on_active_change);
}

/// A windowed feed of generation groups and their outputs.
pub fn generation_feed(props: GenerationFeedProps) -> Element {
    component(move || {
        let active = use_model(props.active_id);
        let groups = Computed::new(move || read(&props.groups));
        let pivot = Signal::new(String::new());
        let list = ListState::new(160.0);
        list.fit_rows(Some(544.0));
        list.keep_around_focus(2);
        let width = props.min_column_width;
        let limit = props.max_columns;
        let columns = Computed::new(move || {
            let viewport = gui::environment::window_size().map_or(640.0, |(w, _)| w);
            let size = finite(read(&width), 90.0, 600.0, 200.0);
            (1..=read(&limit).clamp(1, 12))
                .rev()
                .find(|n| f32::from(*n) * size <= viewport)
                .map(usize::from)
                .unwrap_or(1)
        });
        let rows = Computed::new(move || {
            groups.with(|all| {
                all.iter()
                    .enumerate()
                    .flat_map(|(group, g)| {
                        let n = columns.get();
                        g.images.chunks(n).enumerate().map(move |(row, images)| FeedRow {
                            id: format!("{}:{}:{row}", g.id.len(), g.id),
                            group,
                            first: row == 0,
                            images: images.to_vec(),
                        })
                    })
                    .collect::<Vec<_>>()
            })
        });
        let locations = Computed::new(move || {
            rows.with(|all| {
                all.iter()
                    .enumerate()
                    .flat_map(|(row, r)| {
                        r.images
                            .iter()
                            .enumerate()
                            .map(move |(column, i)| (i.id.clone(), row, column, r.group))
                    })
                    .collect::<Vec<_>>()
            })
        });
        let reveal = move |id: &str| {
            if let Some(row) =
                locations.with_untracked(|all| all.iter().find(|(key, _, _, _)| key == id).map(|(_, row, _, _)| *row))
            {
                if let Ok(row) = u64::try_from(row) {
                    list.scroll_to_row(row);
                }
            }
        };
        let _active = gui::watch(move || active.get().unwrap_or_default(), move |id, _| reveal(id));
        let ready = Computed::new(move || !read(&props.loading));
        let loading_next = Computed::new(move || read(&props.loading_more));
        let more = Computed::new(move || read(&props.has_more) && !loading_next.get());
        let requested = Signal::new(None::<usize>);
        let load = props.on_load_more;
        let _loading = gui::watch(
            move || loading_next.get(),
            move |on, _| {
                if !on {
                    requested.set(None);
                }
            },
        );
        let load_more = Callback::new(move |()| {
            let count = groups.with(Vec::len);
            if more.get() && requested.get_untracked() != Some(count) {
                if let Some(f) = &load {
                    requested.set(Some(count));
                    f.call(());
                }
            }
        });
        let automatic = load_more.clone();
        let gap = Computed::new(move || read(&props.gap));
        let c = crate::use_chatcn();
        let open = props.on_open;
        let retry = props.on_retry;
        let retrying = Signal::new(Vec::<String>::new());
        let _retries = gui::watch(
            move || groups.get(),
            move |next, before| {
                retrying.update(|ids| {
                    ids.retain(|id| {
                        let next = next.iter().flat_map(|g| &g.images).find(|i| &i.id == id);
                        let before = before.iter().flat_map(|g| &g.images).find(|i| &i.id == id);
                        next.is_some() && next == before
                    })
                });
            },
        );
        let group_actions = props.render_group_actions;
        let render = props.render_actions;
        card()
            .named("generation-feed")
            .role(Role::Feed)
            .aria_label(move || Some(read(&props.label)))
            .padding(move || read(&props.padding))
            .aria_busy(move || !ready.get() || loading_next.get())
            .on_key_down(move |e| {
                let target = locations.with_untracked(|all| {
                    let id = active.get_untracked().unwrap_or_default();
                    let n = all.iter().position(|(key, _, _, _)| *key == id).unwrap_or(0);
                    let (_, row, col, group) = all.get(n)?;
                    match e.key {
                        Key::Named(NamedKey::ArrowUp) => all.iter().rev().find(|(_, r, c, _)| r < row && c == col),
                        Key::Named(NamedKey::ArrowDown) => all.iter().find(|(_, r, c, _)| r > row && c == col),
                        Key::Named(NamedKey::PageUp) => all.iter().rev().find(|(_, _, c, g)| g < group && *c == 0),
                        Key::Named(NamedKey::PageDown) => all.iter().find(|(_, _, c, g)| g > group && *c == 0),
                        Key::Named(NamedKey::Home) if !e.modifiers.primary() => {
                            all.iter().find(|(_, _, _, g)| g == group)
                        }
                        Key::Named(NamedKey::End) if !e.modifiers.primary() => {
                            all.iter().rev().find(|(_, _, _, g)| g == group)
                        }
                        _ => step_index(n, all.len(), e).and_then(|n| all.get(n)),
                    }
                    .map(|(id, _, _, _)| id.clone())
                });
                if let Some(id) = target {
                    reveal(&id);
                    active.set(id.clone());
                    pivot.set(id);
                    true
                } else {
                    false
                }
            })
            .child(show(
                move || !ready.get(),
                || text("Loading generations…").role(Role::Status),
            ))
            .child(show(
                move || ready.get() && rows.with(Vec::is_empty),
                move || {
                    col(4.0).child(
                        props
                            .empty
                            .clone()
                            .unwrap_or_else(|| text("No generations yet").into_element()),
                    )
                },
            ))
            .child(show(
                move || ready.get(),
                move || {
                    let open = open.clone();
                    let retry = retry.clone();
                    let render = render.clone();
                    let group_actions = group_actions.clone();
                    let automatic = automatic.clone();
                    window(
                        &list,
                        rows,
                        |row| &row.id,
                        move |source| {
                            let row = move || source.get();
                            let group = move || {
                                groups
                                    .with(|groups| groups.get(source.with(|r| r.group)).cloned())
                                    .unwrap_or_default()
                            };
                            let auto = automatic.clone();
                            gui::on_mounted(move || {
                                let at = source.with_untracked(|r| r.group);
                                if at.saturating_add(2) >= groups.with_untracked(Vec::len) {
                                    auto.call(());
                                }
                            });
                            let open = open.clone();
                            let retry = retry.clone();
                            let render = render.clone();
                            let group_actions = group_actions.clone();
                            col(5.0)
                                .role(Role::Article)
                                .child(show(
                                    move || source.with(|r| r.first),
                                    move || {
                                        row_layout(move || gap.get())
                                            .child(text_bound(move || group().prompt).font_weight(600).flex_grow(1.0))
                                            .children(group_actions.as_ref().map(|render| render(gui::untrack(group))))
                                    },
                                ))
                                .child(row_layout(move || gap.get()).child(each(
                                    move || row().images.into_iter().map(FeedImage).collect(),
                                    |i| i.0.id.clone(),
                                    move |item| {
                                        let id = item.key();
                                        let cursor = id.clone();
                                        let request = id.clone();
                                        let open = open.clone();
                                        let retry = retry.clone();
                                        let render = render.clone();
                                        let focus = FocusHandle::new();
                                        let ask_focus = move || pivot.with(|key| key == &request);
                                        let _focus = gui::watch(ask_focus.clone(), move |on, _| {
                                            if *on {
                                                focus.focus();
                                            }
                                        });
                                        gui::on_mounted(move || {
                                            if gui::untrack(ask_focus) {
                                                focus.focus();
                                            }
                                        });
                                        let tile = move || item.with_item(|i| i.0.clone());
                                        let select = move || {
                                            active
                                                .with(|selected| {
                                                    if selected.is_empty() {
                                                        locations.with(|all| {
                                                            all.first().is_some_and(|(first, _, _, _)| first == &cursor)
                                                        })
                                                    } else {
                                                        selected == &cursor
                                                    }
                                                })
                                                .unwrap_or_default()
                                        };
                                        let select = std::rc::Rc::new(select);
                                        let tab = select.clone();
                                        let for_actions = select.clone();
                                        col(4.0)
                                            .flex_grow(1.0)
                                            .min_width(0.0)
                                            .child(
                                                button("generation-feed-image", move || tile().alt)
                                                    .track_focus(focus)
                                                    .tab_stop(move || tab())
                                                    .min_height(102.0)
                                                    .flex_direction(FlexDirection::Column)
                                                    .aria_description(move || {
                                                        let t = tile();
                                                        match t.status {
                                                            StudioStatus::Running => format!(
                                                                "Generating · {:.0}%",
                                                                100.0 * t.progress.unwrap_or_default()
                                                            ),
                                                            StudioStatus::Failed => {
                                                                t.error.unwrap_or_else(|| "Generation failed".into())
                                                            }
                                                            status => status.label().into(),
                                                        }
                                                    })
                                                    .border(1.0)
                                                    .border_color(move || {
                                                        if select() { c.get().accent } else { c.get().border }
                                                    })
                                                    .on_click(move |_| {
                                                        active.set(id.clone());
                                                        let image = tile();
                                                        if image.ready() {
                                                            if let Some(f) = &open {
                                                                f.call(GenerationOpen {
                                                                    image,
                                                                    group: group(),
                                                                    focus,
                                                                });
                                                            }
                                                        }
                                                    })
                                                    .child(picture(
                                                        move || tile().preview(),
                                                        move || tile().alt,
                                                        100.0,
                                                    )),
                                            )
                                            .child(show(
                                                move || tile().status == StudioStatus::Failed,
                                                move || {
                                                    let retry = retry.clone();
                                                    col(4.0)
                                                        .role(Role::Alert)
                                                        .child(text_bound(move || {
                                                            tile().error.unwrap_or_else(|| "Generation failed".into())
                                                        }))
                                                        .children(retry.into_iter().map(|f| {
                                                            action("generation-feed-retry", "Retry", move || {
                                                                let image = tile();
                                                                if !retrying
                                                                    .with_untracked(|ids| ids.contains(&image.id))
                                                                {
                                                                    retrying.update(|ids| ids.push(image.id.clone()));
                                                                    f.call((image, group()));
                                                                }
                                                            })
                                                            .disabled(move || {
                                                                retrying.with(|ids| ids.contains(&tile().id))
                                                            })
                                                        }))
                                                },
                                            ))
                                            .child(show(
                                                move || tile().ready() && for_actions(),
                                                move || {
                                                    col(4.0).children(render.as_ref().map(|render| {
                                                        render(GenerationOpen {
                                                            image: gui::untrack(tile),
                                                            group: gui::untrack(group),
                                                            focus,
                                                        })
                                                    }))
                                                },
                                            ))
                                    },
                                )))
                        },
                    )
                },
            ))
            .child(show(move || more.get(), move || {
                let load = load_more.clone();
                action("generation-feed-load", "Load more", move || {
                    load.call(());
                })
            }))
    })
    .into_element()
}

fn parameters_equal(a: Option<&ImageParameters>, b: Option<&ImageParameters>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            a.prompt == b.prompt
                && a.negative == b.negative
                && a.model == b.model
                && a.seed == b.seed
                && a.steps == b.steps
                && a.guidance.map(f32::to_bits) == b.guidance.map(f32::to_bits)
                && a.width == b.width
                && a.height == b.height
                && a.sampler == b.sampler
                && a.duration_ms == b.duration_ms
                && a.created_at == b.created_at
        }
        (None, None) => true,
        _ => false,
    }
}
