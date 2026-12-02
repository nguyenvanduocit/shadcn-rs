//! A titled panel with swipe dismissal and optional snap points.
use crate::design::{DrawerFrame, use_design};
use crate::dialog::{
    Modal, ModalLook, ModalPanel, ModalRoot, ModalTitle, PanelStyle, modal_layer_with, modal_root, read_policy,
};
use crate::sheet::slide;
use crate::theme::{ColorRole, use_theme};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::{IntoValue, Value};
use gui::{Animation, Bind, Div, Easing, Element, IntoElement, Model, div};
use primitives::drawer::{ChangeReason, Drawer, DrawerOptions};
pub use primitives::drawer::{DrawerModal, SnapPoint, SwipeDirection as DrawerDirection};

const DURATION_MS: f32 = 500.0;

/// Configuration shared by the trigger and sliding panel.
#[derive(Clone)]
#[non_exhaustive]
pub struct DrawerProps {
    /// Edge the drawer opens from.
    pub direction: DrawerDirection,
    /// Binding for the selected snap point.
    pub snap: Bind<Option<SnapPoint>>,
    /// Available snap points in order.
    pub snap_points: Vec<SnapPoint>,
    /// Require drags to settle at consecutive snap points.
    pub sequential_snap: bool,
    /// Modality policy for the open panel.
    pub modal: Value<DrawerModal>,
    /// Callback consulted before dismissal.
    pub veto: Option<gui::Callback<(bool, ChangeReason), gui::Dismiss>>,
    /// Callback run after the drawer settles.
    pub settled: Option<gui::Callback<bool>>,
}

impl DrawerProps {
    /// Creates the configuration for the supplied direction.
    #[must_use]
    pub fn new(direction: DrawerDirection) -> Self {
        Self {
            direction,
            snap: Bind::default(),
            snap_points: Vec::new(),
            sequential_snap: false,
            modal: Value::Fixed(DrawerModal::On),
            veto: None,
            settled: None,
        }
    }
    setters!(
        direction: DrawerDirection,
        snap: Bind<Option<SnapPoint>>,
        snap_points: Vec<SnapPoint>,
        sequential_snap: bool,
        modal: Value<DrawerModal>,
        veto: Option<gui::Callback<(bool, ChangeReason), gui::Dismiss>>,
        settled: Option<gui::Callback<bool>>,
    );
}

/// Create a drawer opening from the requested edge with a labeled panel.
pub fn drawer(
    direction: DrawerDirection,
    title: impl Into<ModalTitle>,
    make: impl for<'s> FnOnce(ModalPanel<'s, DrawerProps>) -> ModalPanel<'s, DrawerProps>,
) -> ModalRoot<DrawerProps> {
    let t = use_theme();
    let design = use_design();
    let surface = div()
        .named("drawer-content")
        .background(move || {
            matches!(design.drawer().frame, DrawerFrame::Edge { .. }).then(|| t.color(ColorRole::Background))
        })
        .padding(move || match design.drawer().frame {
            DrawerFrame::Edge { .. } => 0.0,
            DrawerFrame::Floating { padding, .. } => padding,
        })
        .position(Position::Absolute)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .height(Length::Auto)
        .transition(Properties::TRANSFORM)
        .ease(Easing::CubicBezier(0.32, 0.72, 0.0, 1.0));
    modal_root(
        "drawer",
        DrawerProps::new(direction),
        mount,
        PanelStyle {
            surface,
            header: drawer_header,
            footer: drawer_footer(),
            title: |t| t.named("drawer-title").font_weight(600),
            look: ModalLook {
                centred: false,
                overlay_ms: Some(DURATION_MS),
                close_button: false,
            },
        },
        title,
        make,
    )
}

fn mount(props: DrawerProps, open: Bind<bool>, _: bool) -> (Modal, Value<bool>) {
    let bound_modal = matches!(props.modal, Value::Bound(_));
    let model = gui::component::once::use_model(open);
    let snap = gui::component::once::use_model(props.snap);
    let drawer = Drawer::new(model, Some(snap), move || {
        DrawerOptions::default()
            .direction(props.direction)
            .modal(read_policy(&props.modal))
            .snap_points(props.snap_points.clone())
            .sequential_snap(props.sequential_snap)
            .veto(props.veto.clone())
            .on_settled(props.settled.clone())
    });
    let overlay = if bound_modal {
        Value::Bound(std::rc::Rc::new(move || drawer.has_overlay()))
    } else {
        Value::Fixed(drawer.has_overlay())
    };
    (Modal::Drawer(drawer), overlay)
}
impl ModalRoot<DrawerProps> {
    /// Notify the caller after an opening or closing transition completes.
    pub fn on_open_complete(mut self, f: impl Into<gui::Callback<bool>>) -> Self {
        self.props.settled = Some(f.into());
        self
    }
    /// Bind whether the open drawer blocks interaction outside the panel.
    pub fn modal<M>(mut self, modal: impl IntoValue<DrawerModal, M>) -> Self {
        self.props.modal = modal.into_value();
        self
    }
    /// Set the positions at which the panel can settle after a drag.
    pub fn snap_points(mut self, points: impl IntoIterator<Item = SnapPoint>) -> Self {
        self.props.snap_points = points.into_iter().collect();
        self
    }
    /// Bind the active snap point to the caller's model.
    pub fn snap_point(mut self, point: impl Into<Model<Option<SnapPoint>>>) -> Self {
        self.props.snap = self.props.snap.with_model(point);
        self
    }
    /// Set the starting snap point for an uncontrolled drawer.
    pub fn default_snap_point(mut self, point: Option<SnapPoint>) -> Self {
        self.props.snap = self.props.snap.with_default(point);
        self
    }
    /// Choose whether a drag may skip intermediate snap points.
    pub fn sequential_snap(mut self, v: bool) -> Self {
        self.props.sequential_snap = v;
        self
    }
    /// Let the caller accept or veto an open-state change for the supplied reason.
    pub fn on_request(mut self, f: impl Into<gui::Callback<(bool, ChangeReason), gui::Dismiss>>) -> Self {
        self.props.veto = Some(f.into());
        self
    }
}
pub(crate) fn drawer_layer(d: Drawer, overlay: Value<bool>, root: Div, look: ModalLook) -> Element {
    let design = use_design();
    // The drawer's construction fixes its edge for this panel's lifetime.
    let direction = gui::untracked(|| d.options().direction);
    let mut content = d.content(placed(root, direction, d)).into_element();
    if let Some(children) = content.children_mut() {
        if direction == DrawerDirection::Down {
            children.insert(0, d.handle(drawer_handle()).into_element());
        }
        children.insert(0, floating_surface().into_element());
    }
    modal_layer_with(
        overlay,
        look,
        content,
        |frame| d.viewport(frame),
        move |o| {
            o.animation(move || {
                design
                    .motion()
                    .drawer_overlay_fades
                    .then(|| Animation::enter().fade(0.0))
            })
            .exit_animation(move || {
                design
                    .motion()
                    .drawer_overlay_fades
                    .then(|| Animation::exit().fade(0.0))
            })
            .opacity(move || {
                if design.motion().drawer_overlay_fades {
                    1.0 - d.progress()
                } else {
                    1.0
                }
            })
            .duration_ms(move || duration(d))
        },
    )
}

// Keep the swipe and snap measurement box edge-attached. The upstream
// floating background is an inset decoration behind that box's children.
fn floating_surface() -> Div {
    let design = use_design();
    let theme = use_theme();
    div()
        .named("drawer-floating-surface")
        .display(move || match design.drawer().frame {
            DrawerFrame::Edge { .. } => Display::None,
            DrawerFrame::Floating { .. } => Display::Block,
        })
        .position(Position::Absolute)
        .inset(move || match design.drawer().frame {
            DrawerFrame::Floating { inset, .. } => inset,
            DrawerFrame::Edge { .. } => 0.0,
        })
        .radius(move || match design.drawer().frame {
            DrawerFrame::Floating { corner, .. } => theme.corner(corner),
            DrawerFrame::Edge { .. } => 0.0,
        })
        .border(1.0)
        .border_color(move || theme.color(ColorRole::Border))
        .background(move || theme.color(ColorRole::Popover))
        .shadow(move || theme.shadow(design.drawer().shadow))
}
/// How long the drawer and its overlay move: nothing while dragged (the
/// pointer leads, `data-swiping:duration-0`), the release scalar's share of
/// 500 ms as a flung drawer finishes (`--drawer-swipe-strength`).
fn duration(d: Drawer) -> f32 {
    if d.dragging() {
        0.0
    } else if d.swiped() {
        DURATION_MS * d.release_scalar().unwrap_or(1.0)
    } else {
        DURATION_MS
    }
}

/// `root` on the edge of `direction`, moved by `d`'s snap point and swipe.
fn placed(root: Div, direction: DrawerDirection, d: Drawer) -> Div {
    let off = match direction {
        DrawerDirection::Up => (Calc::default(), Calc::fraction(-1.0)),
        DrawerDirection::Down => (Calc::default(), Calc::fraction(1.0)),
        DrawerDirection::Right => (Calc::fraction(1.0), Calc::default()),
        DrawerDirection::Left => (Calc::fraction(-1.0), Calc::default()),
    };
    let vertical = direction.vertical();
    let design = use_design();
    let theme = use_theme();
    let edge_corner = move || match design.drawer().frame {
        DrawerFrame::Edge { corner } => theme.corner(corner),
        DrawerFrame::Floating { .. } => 0.0,
    };
    // Dragged it moves with the pointer (`--drawer-swipe-movement-*`) from
    // its snap point (`--drawer-snap-point-offset`); let go short of
    // dismissing, it eases back. Bound to the node: a move renders nothing.
    let base = root
        .animation(slide(Animation::enter(), off))
        .exit_animation(slide(Animation::exit(), off))
        .duration_ms(move || duration(d))
        .translate_x(move || Calc::px(d.offset().0 + if vertical { 0.0 } else { d.snap_offset() }))
        .translate_y(move || Calc::px(d.offset().1 + if vertical { d.snap_offset() } else { 0.0 }));
    let mut placed = match direction {
        DrawerDirection::Up => base
            .left(0.0)
            .right(0.0)
            .top(0.0)
            .margin_bottom(96.0)
            .radius_bottom(edge_corner),
        DrawerDirection::Down => base
            .left(0.0)
            .right(0.0)
            .bottom(0.0)
            .margin_top(96.0)
            .radius_top(edge_corner),
        DrawerDirection::Right => base.top(0.0).bottom(0.0).right(0.0).width(pct(75.0)).max_width(384.0),
        DrawerDirection::Left => base.top(0.0).bottom(0.0).left(0.0).width(pct(75.0)).max_width(384.0),
    };
    if matches!(direction, DrawerDirection::Up | DrawerDirection::Down) {
        // `max-h-[80vh]`: the layer is the window's height.
        placed.style_mut().max_height = Length::Fraction(0.8);
    }
    placed
}

/// The grab bar atop a bottom drawer.
fn drawer_handle() -> Div {
    let t = use_theme();
    let design = use_design();
    div()
        .named("drawer-handle")
        .background(t.bind_ink(crate::theme::Tone::role(ColorRole::Muted)))
        .margin_x(Length::Auto)
        .margin_top(16.0)
        .display(move || {
            if design.drawer().handle == 0.0 {
                Display::None
            } else {
                Display::Block
            }
        })
        .height(move || design.drawer().handle)
        .width(100.0)
        .flex_shrink(0.0)
        .radius(9999.0)
}

#[must_use]
fn drawer_header(column: Div) -> Div {
    column.named("drawer-header").gap(6.0).padding(16.0)
}

#[must_use]
fn drawer_footer() -> Div {
    div()
        .named("drawer-footer")
        .margin_top(Length::Auto)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(16.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::Corner;
    use crate::theme::{RadiusStep, ShadowStep};
    use gui::{Scenario, inspect::OUTSIDE};

    fn node<'a>(scene: &'a Scenario, name: &str) -> &'a gui::layout::FrameNode {
        scene
            .last()
            .nodes
            .iter()
            .find(|n| n.name == Some(name))
            .expect("mounted drawer part")
    }

    #[test]
    fn rhea_overlay_opens_at_full_opacity() {
        for fades in [true, false] {
            let mut scene = Scenario::measuring(
                || {
                    drawer(DrawerDirection::Down, "Panel", |p| p)
                        .trigger(div().child("Open"))
                        .into_element()
                },
                600,
                400,
                1.0,
            )
            .expect("drawer");
            scene.act("set overlay motion", || {
                use_design().update(|d| d.motion.drawer_overlay_fades = fades)
            });
            scene.settle().expect("closed drawer");
            scene.play_motion();
            scene.click_text("Open").expect("trigger");
            scene.settle().expect("opening");
            scene.wait(std::time::Duration::from_millis(100));
            scene.settle().expect("sample during entry");
            let opacity = node(&scene, "dialog-overlay").look.opacity;
            if fades {
                assert!(opacity > 0.0 && opacity < 1.0, "fade at 100 ms: {opacity}");
            } else {
                assert_eq!(opacity, 1.0);
            }
        }
    }

    #[test]
    fn floating_frames_inset_the_surface_inside_the_swipe_box() {
        for direction in [
            DrawerDirection::Down,
            DrawerDirection::Up,
            DrawerDirection::Right,
            DrawerDirection::Left,
        ] {
            let mut scene = Scenario::measuring(
                move || {
                    drawer(direction, "Panel", |p| p.description("Details"))
                        .default_open(true)
                        .into_element()
                },
                600,
                400,
                1.0,
            )
            .expect("drawer");
            let design = use_design();
            for (name, corner, radius, padding, shadow, handle) in [
                ("maia", Corner::Step(RadiusStep::Xl4), 26.0, 16.0, ShadowStep::None, 6.0),
                ("mira", Corner::Step(RadiusStep::Xl), 14.0, 8.0, ShadowStep::None, 6.0),
                ("luma", Corner::Step(RadiusStep::Xl4), 26.0, 16.0, ShadowStep::Xl, 6.0),
                (
                    "rhea",
                    Corner::Capped(RadiusStep::Xl4, 24.0),
                    24.0,
                    16.0,
                    ShadowStep::Xl,
                    0.0,
                ),
            ] {
                scene.act("vega", || design.set(crate::design::VEGA));
                scene.settle().expect("vega");
                let id = node(&scene, "drawer-content").id;
                let before = gui::component::stats();
                scene.act(name, || {
                    design.update(|d| {
                        d.parts.drawer.frame = DrawerFrame::Floating {
                            inset: 8.0,
                            corner,
                            padding,
                        };
                        d.parts.drawer.shadow = shadow;
                        d.parts.drawer.handle = handle;
                        d.motion.drawer_overlay_fades = name != "rhea";
                    })
                });
                scene.settle().expect("floating frame");
                assert_eq!(before, gui::component::stats());
                let panel = node(&scene, "drawer-content");
                assert_eq!(panel.id, id);
                assert_eq!(panel.look.background, None);
                let bounds = panel.bounds(OUTSIDE);
                assert_eq!(
                    panel.content_box(OUTSIDE),
                    bounds.inset(padding, padding, padding, padding)
                );
                let surface = node(&scene, "drawer-floating-surface");
                assert_eq!(surface.bounds(OUTSIDE), bounds.inset(8.0, 8.0, 8.0, 8.0));
                assert_eq!(surface.look.border.left, 1.0);
                assert_eq!(surface.look.shape.radii().top_left, radius);
                assert_eq!(surface.look.background, Some(use_theme().color(ColorRole::Popover)));
                assert_eq!(surface.look.shadows, use_theme().shadow(shadow));
                if direction == DrawerDirection::Down && handle > 0.0 {
                    assert_eq!(node(&scene, "drawer-handle").bounds(OUTSIDE).height, handle);
                }
            }
        }
    }
}
