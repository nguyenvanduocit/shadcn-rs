//! Dashboard frame and touch-sized controls, with a schematic route.
use super::plain_screen::*;
use crate::voice::{VoiceOrbProps, VoiceOrbState, voice_orb};
use crate::{read, use_chatcn};
use gui::component::{each, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Role, Toggled, div, text, text_bound};
/// Dashboard viewport shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CarScreen {
    /// 1920 by 720.
    #[default]
    Wide,
    /// 1200 by 1600.
    Portrait,
}
/// Tile position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CarTilePlace {
    /// Primary map or application.
    #[default]
    Main,
    /// Secondary information.
    Side,
}
/// A dash launcher app.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CarDockItem {
    /// Stable id.
    pub id: String,
    /// Accessible title.
    pub label: String,
    /// Text glyph.
    pub mark: String,
}
/// A position along the schematic route.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CarMapStop {
    /// Stable id.
    pub id: String,
    /// Fraction of completed route.
    pub at: f32,
    /// Displayed stop.
    pub label: String,
}
/// Configuration for CarDisplay.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct CarDisplayProps {
    /// The screen.
    pub screen: CarScreen,
    /// The context.
    pub context: bool,
    /// The day.
    pub day: bool,
    /// The rtl.
    pub rtl: bool,
    /// The frame.
    pub frame: Option<FrameOptions>,
}
impl Default for CarDisplayProps {
    fn default() -> Self {
        Self {
            screen: Default::default(),
            context: Default::default(),
            day: Default::default(),
            rtl: Default::default(),
            frame: Default::default(),
        }
    }
}
impl CarDisplayProps {
    setters!(screen: CarScreen, context: bool, day: bool, rtl: bool, frame: Option<FrameOptions>);
}

/// Configuration for CarDock.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct CarDockProps {
    /// The items.
    pub items: Vec<CarDockItem>,
    /// The active.
    pub active: Vec<String>,
    /// The on select.
    pub on_select: Option<Callback<String>>,
    /// The time.
    pub time: String,
    /// The temperature.
    pub temperature: String,
}
impl Default for CarDockProps {
    fn default() -> Self {
        Self {
            items: [
                ("map", "Maps", "↱"),
                ("music", "Music", "♫"),
                ("phone", "Phone", "☎"),
                ("chat", "Messages", "▢"),
                ("home", "Home", "⌂"),
            ]
            .map(|(id, label, mark)| CarDockItem {
                id: id.into(),
                label: label.into(),
                mark: mark.into(),
            })
            .to_vec(),
            active: Default::default(),
            on_select: Default::default(),
            time: "9:41".into(),
            temperature: Default::default(),
        }
    }
}
impl CarDockProps {
    setters!(items: Vec<CarDockItem>, active: Vec<String>, on_select: Option<Callback<String>>, time: String, temperature: String);
}

/// Configuration for CarMap.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct CarMapProps {
    /// The distance to turn.
    pub distance_to_turn: String,
    /// The road.
    pub road: String,
    /// The arrival.
    pub arrival: String,
    /// The duration.
    pub duration: String,
    /// The distance.
    pub distance: String,
    /// The stops.
    pub stops: Vec<CarMapStop>,
}
impl Default for CarMapProps {
    fn default() -> Self {
        Self {
            distance_to_turn: Default::default(),
            road: Default::default(),
            arrival: Default::default(),
            duration: Default::default(),
            distance: Default::default(),
            stops: Default::default(),
        }
    }
}
impl CarMapProps {
    setters!(distance_to_turn: String, road: String, arrival: String, duration: String, distance: String, stops: Vec<CarMapStop>);
}

/// Configuration for CarVoiceBar.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct CarVoiceBarProps {
    /// The state.
    pub state: VoiceOrbState,
    /// The level.
    pub level: Option<f32>,
    /// The input level.
    pub input_level: Option<f32>,
    /// The output level.
    pub output_level: Option<f32>,
    /// The transcript.
    pub transcript: String,
    /// The core.
    pub core: Option<FrameSlot>,
    /// The on stop.
    pub on_stop: Option<Callback<()>>,
}
impl Default for CarVoiceBarProps {
    fn default() -> Self {
        Self {
            state: Default::default(),
            level: Default::default(),
            input_level: Default::default(),
            output_level: Default::default(),
            transcript: Default::default(),
            core: Default::default(),
            on_stop: Default::default(),
        }
    }
}
impl CarVoiceBarProps {
    setters!(state: VoiceOrbState, level: Option<f32>, input_level: Option<f32>, output_level: Option<f32>, transcript: String, core: Option<FrameSlot>, on_stop: Option<Callback<()>>);
}

/// Render live dashboard content at automotive dimensions.
pub fn car_display<M>(props: impl IntoValue<CarDisplayProps, M>, children: impl IntoElement) -> Element {
    let props = props.into_value();
    let children = children.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let options = move || {
            data.with(|p| {
                let mut f = p.frame.unwrap_or_else(|| match p.screen {
                    CarScreen::Wide => FrameOptions::desktop(1920.0, 720.0),
                    CarScreen::Portrait => FrameOptions::desktop(1200.0, 1600.0),
                });
                f.bezel = FrameBezel::Thin;
                f
            })
        };
        frame_viewport(
            options,
            div()
                .named("car-display")
                .size(pct(100.0))
                .position(Position::Relative)
                .direction(move || {
                    if data.with(|p| p.rtl) {
                        Direction::Rtl
                    } else {
                        Direction::Ltr
                    }
                })
                .background(move || {
                    if data.with(|p| p.day) {
                        c.get().surface
                    } else {
                        c.get().inset
                    }
                })
                .child(children)
                .child(show(
                    move || data.with(|p| p.context),
                    move || {
                        div()
                            .position(Position::Absolute)
                            .bottom(-166.0)
                            .left(move || {
                                if data.with(|p| p.rtl) {
                                    Length::Fraction(0.75)
                                } else {
                                    Length::Fraction(0.06)
                                }
                            })
                            .width(236.0)
                            .height(220.0)
                            .radius(118.0)
                            .border(22.0)
                            .border_color(move || c.get().border_strong)
                            .aria_hidden(true)
                            .pass_through()
                    },
                )),
        )
    })
    .into_element()
}
/// Lay tiles into one stable dashboard area.
pub fn car_grid(children: impl IntoIterator<Item = Div>) -> Div {
    div()
        .display(Display::Grid)
        .gap(14.0)
        .grid_columns(vec![Track::Auto, Track::Fr(2.0), Track::Fr(1.0)])
        .grid_rows(vec![Track::Fr(1.0)])
        .named("car-grid")
        .height(pct(100.0))
        .min_width(0.0)
        .padding(14.0)
        .align_items(Align::Stretch)
        .children(children)
}
/// A dashboard tile that remains in its assigned place when hidden.
pub fn car_tile(place: CarTilePlace, hidden: impl Fn() -> bool + Copy + 'static, content: impl IntoElement) -> Div {
    panel(8.0)
        .named("car-tile")
        .grid_column(GridSpan {
            start: Some(if place == CarTilePlace::Main { 2 } else { 3 }),
            span: Some(1),
        })
        .grid_row(GridSpan {
            start: Some(1),
            span: Some(1),
        })
        .min_width(0.0)
        .opacity(move || if hidden() { 0.0 } else { 1.0 })
        .inert(hidden)
        .transition(Properties::OPACITY)
        .duration_ms(if crate::motion::reduced() { 0.0 } else { 180.0 })
        .child(content)
}
/// A full-sized dashboard action.
pub fn car_action(label: impl Into<String>, primary: bool, activate: impl Fn() + 'static) -> Element {
    shadcn::button(
        if primary {
            shadcn::ButtonVariant::Default
        } else {
            shadcn::ButtonVariant::Outline
        },
        shadcn::ButtonSize::Lg,
    )
    .named("car-action")
    .height(76.0)
    .min_width(76.0)
    .on_click(move |_| activate())
    .child(text(label))
    .into_element()
}
/// An application dock with current-item semantics.
pub fn car_dock<M>(props: impl IntoValue<CarDockProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        col(8.0)
            .named("car-dock")
            .role(Role::Toolbar)
            .padding(10.0)
            .child(text_bound(move || data.with(|p| p.time.clone())).tabular_nums(true))
            .child(each(
                move || data.with(|p| p.items.clone()),
                |i| i.id.clone(),
                move |item| {
                    let selected = move || item.with_item(|i| data.with(|p| p.active.contains(&i.id)));
                    row(0.0)
                        .named("car-dock-app")
                        .role(Role::Button)
                        .focusable()
                        .size(76.0)
                        .radius(16.0)
                        .aria_label(move || Some(item.with_item(|p| p.label.clone())))
                        .aria_pressed(move || Some(if selected() { Toggled::True } else { Toggled::False }))
                        .justify_content(Justify::Center)
                        .background(move || if selected() { c.get().fill_active } else { c.get().fill })
                        .on_click(move |_| {
                            if let Some(cb) = latest.now(|p| p.on_select.clone()) {
                                cb.call(item.with_item(|p| p.id.clone()));
                            }
                        })
                        .child(text_bound(move || item.with_item(|p| p.mark.clone())).text_size(29.0))
                },
            ))
            .child(muted(move || data.with(|p| p.temperature.clone())))
    })
    .into_element()
}
/// A schematic route. Stops are clipped to the route's normalized domain.
pub fn car_map<M>(props: impl IntoValue<CarMapProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        panel(12.0)
            .named("car-map")
            .height(pct(100.0))
            .position(Position::Relative)
            .aria_label("Route overview")
            .child(
                row(12.0)
                    .child(
                        text_bound(move || data.with(|p| p.distance_to_turn.clone()))
                            .font_weight(650)
                            .text_size(32.0),
                    )
                    .child(text_bound(move || data.with(|p| p.road.clone())).text_size(24.0)),
            )
            .child(
                div()
                    .named("car-map-route")
                    .flex_grow(1.0)
                    .position(Position::Relative)
                    .min_height(100.0)
                    .overflow(Overflow::Hidden)
                    .background(move || c.get().status.green.bg)
                    .radius(12.0)
                    .children((1_u16..8).map(|n| {
                        div()
                            .position(Position::Absolute)
                            .top(Length::Fraction(f32::from(n) / 8.0))
                            .left(0.0)
                            .right(0.0)
                            .height(2.0)
                            .rotate(-12.0)
                            .background(move || c.get().border)
                            .aria_hidden(true)
                    }))
                    .child(
                        div()
                            .position(Position::Absolute)
                            .left(Length::Fraction(0.1))
                            .right(Length::Fraction(0.1))
                            .top(Length::Fraction(0.5))
                            .height(8.0)
                            .radius(4.0)
                            .background(move || c.get().status.blue.fg),
                    )
                    .child(each(
                        move || {
                            data.with(|p| {
                                p.stops
                                    .iter()
                                    .map(|s| (s.id.clone(), s.label.clone(), unit(s.at).to_bits()))
                                    .collect()
                            })
                        },
                        |s: &(String, String, u32)| s.0.clone(),
                        move |stop| {
                            row(3.0)
                                .position(Position::Absolute)
                                .top(Length::Fraction(0.45))
                                .left(move || Length::Fraction(0.1 + 0.8 * f32::from_bits(stop.with_item(|s| s.2))))
                                .child(text("●"))
                                .child(muted(move || stop.with_item(|s| s.1.clone())))
                        },
                    )),
            )
            .child(
                row(14.0)
                    .child(text_bound(move || data.with(|p| p.arrival.clone())).font_weight(650))
                    .child(muted(move || data.with(|p| format!("{} · {}", p.duration, p.distance)))),
            )
    })
    .into_element()
}
/// Bottom voice overlay, with a custom core option and stop action.
pub fn car_voice_bar<M>(props: impl IntoValue<CarVoiceBarProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        show(
            move || data.with(|p| p.state != VoiceOrbState::Idle),
            move || {
                panel(0.0)
                    .named("car-voice-bar")
                    .position(Position::Absolute)
                    .bottom(24.0)
                    .left(Length::Fraction(0.2))
                    .right(Length::Fraction(0.2))
                    .animation(crate::motion::enter(0.2))
                    .child(
                        row(12.0)
                            .min_height(76.0)
                            .child(slot(move || data.with(|p| p.core.clone())))
                            .child(show(
                                move || data.with(|p| p.core.is_none()),
                                move || {
                                    voice_orb(
                                        VoiceOrbProps::default()
                                            .state(move || data.with(|p| p.state))
                                            .level(move || data.with(|p| p.level))
                                            .input_level(move || data.with(|p| p.input_level))
                                            .output_level(move || data.with(|p| p.output_level)),
                                    )
                                },
                            ))
                            .child(
                                text_bound(move || data.with(|p| p.transcript.clone()))
                                    .truncate(true)
                                    .flex_grow(1.0),
                            )
                            .child(show(
                                move || data.with(|p| p.on_stop.is_some()),
                                move || {
                                    car_action("Stop", false, move || {
                                        if let Some(cb) = latest.now(|p| p.on_stop.clone()) {
                                            cb.call(());
                                        }
                                    })
                                },
                            )),
                    )
            },
        )
    })
    .into_element()
}
