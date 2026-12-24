//! The same AccessKit node can gain, change, and lose an optional property.
#![expect(clippy::expect_used, reason = "missing scenario output fails the test")]
use accesskit::{AriaCurrent, Node, NodeId, Role, TreeUpdate};
use gui::access::Accessibility;
use gui::prelude::*;
use gui::{Scenario, Signal, Toggled, div};

fn state(value: u8) -> Option<bool> {
    match value {
        0 => None,
        1 => Some(false),
        _ => Some(true),
    }
}

fn scene(mode: Signal<u8>, current: Signal<Option<AriaCurrent>>, name: Signal<Option<String>>) -> Scenario {
    Scenario::measuring(
        move || {
            let read = move || {
                let v = mode.get();
                assert_ne!(v, 3, "attribute panic");
                state(v)
            };
            div()
                .child(
                    div()
                        .role(Role::Row)
                        .aria_selected(true)
                        .aria_selected(read)
                        .aria_current(current),
                )
                .child(div().role(Role::TreeItem).aria_expanded(read))
                .child(
                    div()
                        .role(Role::CheckBox)
                        .aria_checked(read)
                        .aria_label("fixed")
                        .aria_label(move || name.get()),
                )
                .child(div().role(Role::Button).aria_checked(Toggled::Mixed).aria_pressed(read))
                .into_element()
        },
        240,
        100,
        1.0,
    )
    .expect("scenario")
}

fn node(update: &TreeUpdate, role: Role) -> (NodeId, &Node) {
    update
        .nodes
        .iter()
        .find(|(_, n)| n.role() == role)
        .map(|(id, n)| (*id, n))
        .expect("role")
}

fn update(s: &Scenario, cache: &mut Accessibility) -> TreeUpdate {
    cache.update(s.last(), None, 1.0, "test", &mut gui::text::TextSystem::new())
}

#[test]
fn class_6_8_11_removal_is_sent_on_the_original_node() {
    let mode = Signal::new(2);
    let mut s = scene(mode, Signal::new(None), Signal::new(None));
    let mut cache = Accessibility::default();
    s.settle().expect("mount");
    let initial = update(&s, &mut cache);
    for v in [1, 0, 2] {
        s.act("change", || mode.set(v));
        s.settle().expect("changed");
        let delta = update(&s, &mut cache);
        assert!(!cache.stats().full);
        for role in [Role::Row, Role::TreeItem, Role::CheckBox, Role::Button] {
            let (id, n) = node(&delta, role);
            assert_eq!(id, node(&initial, role).0);
            match role {
                Role::Row => assert_eq!(n.is_selected(), state(v)),
                Role::TreeItem => assert_eq!(n.is_expanded(), state(v)),
                _ => assert_eq!(n.toggled(), state(v).map(Toggled::from)),
            }
        }
    }
}

#[test]
fn class_1_a_panicking_binding_holds_absence_over_a_fixed_true_value() {
    let mode = Signal::new(0);
    let mut s = scene(mode, Signal::new(None), Signal::new(None));
    s.settle().expect("mount");
    s.act("panic", || mode.set(3));
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.settle())).is_err());
    s.settle().expect("held");
    let tree = update(&s, &mut Accessibility::default());
    assert_eq!(node(&tree, Role::Row).1.is_selected(), None);
    s.act("recover", || mode.set(1));
    s.settle().expect("recover");
    let tree = update(&s, &mut Accessibility::default());
    assert_eq!(node(&tree, Role::Row).1.is_selected(), Some(false));
}

// The oracle builds a new view with fixed setters, omitting the setter
// entirely where a real row or leaf would omit its property.
fn cold(value: Option<bool>, current: Option<AriaCurrent>, name: Option<&str>) -> TreeUpdate {
    let mut row = div().role(Role::Row);
    let mut item = div().role(Role::TreeItem);
    let mut check = div().role(Role::CheckBox);
    let mut button = div().role(Role::Button);
    if let Some(value) = value {
        row = row.aria_selected(value);
        item = item.aria_expanded(value);
        check = check.aria_checked(value);
        button = button.aria_checked(value);
    }
    if let Some(current) = current {
        row = row.aria_current(current);
    }
    if let Some(name) = name {
        check = check.aria_label(name);
    }
    let root = div().child(row).child(item).child(check).child(button).into_element();
    let mut text = gui::text::TextSystem::new();
    let frame = gui::layout::layout(
        &root,
        240.0,
        100.0,
        &Default::default(),
        &mut gui::Motion::default(),
        &mut text,
    );
    gui::access::tree(&frame, None, 1.0, "test", &mut text)
}

#[derive(Debug, PartialEq)]
struct Properties {
    selected: Option<bool>,
    expanded: Option<bool>,
    checked: Option<Toggled>,
    pressed: Option<Toggled>,
    current: Option<AriaCurrent>,
    label: Option<String>,
}

fn properties(tree: &TreeUpdate) -> Properties {
    let row = node(tree, Role::Row).1;
    let check = node(tree, Role::CheckBox).1;
    Properties {
        selected: row.is_selected(),
        expanded: node(tree, Role::TreeItem).1.is_expanded(),
        checked: check.toggled(),
        pressed: node(tree, Role::Button).1.toggled(),
        current: row.aria_current(),
        label: check.label().map(str::to_owned),
    }
}

#[test]
fn generated_presence_edits_match_a_cold_accessibility_tree() {
    gui::testing::run_seeded(4, &[], |seed| {
        let mode = Signal::new(0);
        let current = Signal::new(None);
        let name = Signal::new(None);
        let mut s = scene(mode, current, name);
        s.check_cold(true);
        s.settle().expect("mount");
        let mut cache = Accessibility::default();
        let mut delivered = update(&s, &mut cache);
        let mut rng = gui::testing::Rng::new(seed);
        for step in 0..48 {
            let v = u8::try_from(rng.below(3)).expect("bounded choice");
            s.act("presence", || match rng.below(3) {
                0 => mode.set(v),
                1 => current.set(state(v).map(|on| if on { AriaCurrent::Page } else { AriaCurrent::False })),
                _ => name.set(state(v).map(|on| if on { "Minimum" } else { "" }.to_owned())),
            });
            s.settle().expect("step");
            for (id, next) in update(&s, &mut cache).nodes {
                let (_, previous) = delivered
                    .nodes
                    .iter_mut()
                    .find(|(old, _)| *old == id)
                    .expect("same node");
                *previous = next;
            }
            let fresh = cold(
                state(mode.get_untracked()),
                current.get_untracked(),
                name.get_untracked().as_deref(),
            );
            assert_eq!(properties(&delivered), properties(&fresh), "seed {seed} step {step}");
        }
    });
    // The original bug emitted false for a missing attribute. Those
    // snapshots must remain distinguishable to the generator's referee.
    let absent = properties(&cold(None, None, None));
    assert_ne!(absent, properties(&cold(Some(false), None, None)));
    assert_ne!(absent, properties(&cold(None, Some(AriaCurrent::False), None)));
    assert_ne!(absent, properties(&cold(None, None, Some(""))));
}

fn label(target: gui::NodeRef) -> gui::Div {
    div().role(Role::Label).label_for(target)
}

#[test]
fn label_activates_the_live_carrier_in_either_order() {
    use gui::window::Input;
    for (before, siblings, role) in [
        (true, 0, Role::CheckBox),
        (false, 0, Role::Switch),
        (true, 1000, Role::RadioButton),
    ] {
        let target = gui::NodeRef::new();
        let generation = Signal::new(1_u64);
        let disabled = Signal::new(false);
        let focus = gui::FocusHandle::new();
        let calls = Signal::new(Vec::new());
        let mut s = Scenario::measuring(
            move || {
                let label = label(target).key(7).child(gui::text("Choice"));
                let control = div()
                    .key(8)
                    .disabled(move || disabled.get())
                    .child(gui::component::dynamic_view(
                        move || generation.get(),
                        move |&g| {
                            (g != 0).then(|| {
                                div()
                                    .key(g)
                                    .node_ref(target)
                                    .track_focus(focus)
                                    .role(role)
                                    .on_click(move |_| calls.update(|v| v.push(g)))
                                    .on_click(move |_| calls.update(|v| v.push(9)))
                                    .child(gui::text("Control"))
                            })
                        },
                    ));
                let mut root = if before {
                    div().child(label).child(control)
                } else {
                    div().child(control).child(label)
                };
                for _ in 0..siblings {
                    root = root.child(div().size(1.0));
                }
                root.into_element()
            },
            240,
            160,
            1.0,
        )
        .expect("scenario");
        s.settle().expect("mount");
        let (x, y) = s.locate("Choice").expect("label");
        s.send(Input::MouseDown { x, y });
        s.send(Input::MouseUp { x, y });
        assert_eq!(calls.get_untracked(), [1, 9]);
        assert!(s.read(|| focus.is_focused()));
        s.send(Input::MouseDown { x, y });
        s.act("replace", || generation.set(2));
        s.send(Input::MouseUp { x, y });
        assert_eq!(calls.get_untracked(), [1, 9, 2, 9]);
        s.send(Input::MouseDown { x, y });
        s.act("disable ancestor", || disabled.set(true));
        s.send(Input::MouseUp { x, y });
        s.act("remove", || {
            disabled.set(false);
            generation.set(0);
        });
        s.settle().expect("removed");
        let (x, y) = s.locate("Choice").expect("label");
        s.send(Input::MouseDown { x, y });
        s.send(Input::MouseUp { x, y });
        assert_eq!(calls.get_untracked(), [1, 9, 2, 9]);
    }
}

#[test]
fn interactive_descendants_and_drag_do_not_activate_the_label() {
    use gui::window::Input;
    let target = gui::NodeRef::new();
    let calls = Signal::new(0_u32);
    let mut s = Scenario::measuring(
        move || {
            label(target)
                .child(gui::text("Choice"))
                .child(div().role(Role::Link).child(gui::text("Help")))
                .child(
                    div()
                        .role(Role::CheckBox)
                        .node_ref(target)
                        .focusable()
                        .on_click(move |_| calls.update(|n| *n += 1))
                        .child(gui::text("Control")),
                )
                .into_element()
        },
        240,
        160,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("mount");
    s.click_text("Control").expect("control");
    let (x, y) = s.locate("Help").expect("link");
    s.send(Input::MouseDown { x, y });
    s.send(Input::MouseUp { x, y });
    let (x, y) = s.locate("Choice").expect("label");
    s.send(Input::MouseDown { x, y });
    s.send(Input::PointerMoved { x: x + 30.0, y });
    s.send(Input::PointerMoved { x, y });
    s.send(Input::MouseUp { x, y });
    assert_eq!(calls.get_untracked(), 1);
    s.click_text("Choice").expect("activate");
    assert_eq!(calls.get_untracked(), 2);
}

#[test]
fn label_handler_changes_the_control_before_its_default_click() {
    let target = gui::NodeRef::new();
    let focus = gui::FocusHandle::new();
    let unavailable_focus = gui::FocusHandle::new();
    let generation = Signal::new(0_u64);
    let clicked = Signal::new(Vec::new());
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    label(target)
                        .on_click(move |_| generation.update(|n| *n += 1))
                        .child(gui::text("Label")),
                )
                .child(gui::component::dynamic_view(
                    move || generation.get(),
                    move |&g| {
                        div()
                            .key(g)
                            .node_ref(target)
                            .disabled(g == 2)
                            .unavailable(g == 3)
                            .track_focus(if g == 3 { unavailable_focus } else { focus })
                            .on_click(move |_| clicked.update(|v| v.push(g)))
                    },
                ))
                .into_element()
        },
        200,
        100,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("mount");
    s.click_text("Label").expect("replace");
    assert_eq!(clicked.get_untracked(), [1]);
    let causes = s.frame("forwarded click").expect("frame").causes;
    assert_eq!(
        causes.iter().filter(|cause| cause.starts_with("click (")).count(),
        2,
        "{causes:?}"
    );
    s.click_text("Label").expect("disable");
    assert_eq!(clicked.get_untracked(), [1]);
    s.click_text("Label").expect("unavailable");
    assert!(s.read(|| unavailable_focus.is_focused()));
    assert_eq!(clicked.get_untracked(), [1]);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum LabelChild {
    #[default]
    Text,
    SpinButton,
    Focusable,
    Keyboard,
    Role(Role),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LabelCase {
    inside_control: bool,
    wrapper_handler: bool,
    disable_on_focus: bool,
    child: LabelChild,
    observe_label: Option<bool>,
}

impl gui::component::Choice for LabelCase {}

struct ClickScene {
    scenario: Scenario,
    case: Signal<LabelCase>,
    disabled: Signal<bool>,
    calls: Signal<Vec<&'static str>>,
    control_focus: gui::FocusHandle,
    child_focus: gui::FocusHandle,
}

impl ClickScene {
    fn new(associated: bool) -> Self {
        let case = Signal::new(LabelCase::default());
        let disabled = Signal::new(false);
        let calls = Signal::new(Vec::new());
        let target = gui::NodeRef::new();
        let control_focus = gui::FocusHandle::new();
        let child_focus = gui::FocusHandle::new();
        let label_focus = gui::FocusHandle::new();
        let scenario = Scenario::measuring(
            move || {
                let root = div().on_click(move |_| calls.update(|v| v.push("row")));
                root.child(gui::component::dynamic_view(
                    move || case.get(),
                    move |&c| {
                        let mut label = div().role(Role::Label).aria_label("Associated label");
                        if associated {
                            label = label.label_for(target);
                        }
                        if let Some(focusable) = c.observe_label {
                            if focusable {
                                label = label.track_focus(label_focus);
                            }
                            label = label.on_click(move |_| {
                                calls.update(|v| {
                                    v.push(if label_focus.is_focused() {
                                        "focused label"
                                    } else {
                                        "blurred label"
                                    });
                                })
                            });
                        }
                        let child = match c.child {
                            LabelChild::Text => div(),
                            LabelChild::SpinButton => div()
                                .role(Role::SpinButton)
                                .track_focus(child_focus)
                                .on_key_down(|_| false),
                            LabelChild::Focusable => div().track_focus(child_focus),
                            LabelChild::Keyboard => div().on_key_down(|_| false),
                            LabelChild::Role(role) => div().role(role),
                        };
                        let label = label.child(child.child(gui::text("Choice")));
                        let mut control = div()
                            .role(Role::CheckBox)
                            .node_ref(target)
                            .track_focus(control_focus)
                            .disabled(disabled)
                            .focus_on_press(move |_| {
                                if c.disable_on_focus {
                                    disabled.set(true);
                                }
                                true
                            })
                            .child(gui::text("Control"));
                        let mut wrapper = div();
                        if c.wrapper_handler {
                            wrapper = wrapper.on_click(move |_| calls.update(|v| v.push("wrapper")));
                        } else {
                            control = control.on_click(move |_| calls.update(|v| v.push("control")));
                        }
                        if c.inside_control {
                            wrapper.child(control.child(label))
                        } else {
                            div().child(label).child(wrapper.child(control))
                        }
                    },
                ))
                .into_element()
            },
            240,
            160,
            1.0,
        )
        .expect("click scene");
        Self {
            scenario,
            case,
            disabled,
            calls,
            control_focus,
            child_focus,
        }
    }

    fn click(&mut self, case: LabelCase, text: &str) -> (Vec<&'static str>, bool, bool, bool) {
        self.activate(case, Some(text))
    }

    fn activate(&mut self, case: LabelCase, pointer: Option<&str>) -> (Vec<&'static str>, bool, bool, bool) {
        self.scenario.act("edit", || {
            self.case.set(case);
            self.disabled.set(false);
            self.calls.set(Vec::new());
            gui::focus::set_focus(None, false);
        });
        self.scenario.settle().expect("edit settled");
        if let Some(text) = pointer {
            let (x, y) = self.scenario.locate(text).expect("click target");
            self.scenario.click(x, y);
        } else {
            let tree = gui::access::tree(
                self.scenario.last(),
                None,
                1.0,
                "test",
                &mut gui::text::TextSystem::new(),
            );
            let (target_node, _) = tree
                .nodes
                .iter()
                .find(|(_, n)| n.label() == Some("Associated label"))
                .expect("label");
            self.scenario.send(gui::window::Input::Act(accesskit::ActionRequest {
                action: accesskit::Action::Click,
                target_tree: accesskit::TreeId::ROOT,
                target_node: *target_node,
                data: None,
            }));
        }
        self.scenario.settle().expect("click settled");
        self.scenario.read(|| {
            (
                self.calls.get(),
                self.control_focus.is_focused(),
                self.child_focus.is_focused(),
                self.disabled.get(),
            )
        })
    }
}

fn check_label(case: LabelCase, live: &mut ClickScene) {
    // The direct scene has no forwarding association. Interactive content
    // receives its own click. Plain label text stands in for the control.
    let text = if case.child == LabelChild::Text {
        "Control"
    } else {
        "Choice"
    };
    let direct = ClickScene::new(false).click(case, text);
    assert_eq!(live.click(case, "Choice"), direct, "{case:?}");
    // AT requests the label itself, even if it contains another interactive child.
    let direct = ClickScene::new(false).click(case, "Control");
    assert_eq!(live.activate(case, None), direct, "AT {case:?}");
}

#[test]
fn a_label_inside_its_own_control_activates_it_once() {
    check_label(
        LabelCase {
            inside_control: true,
            ..Default::default()
        },
        &mut ClickScene::new(true),
    );
}

#[test]
fn a_spin_button_inside_a_label_receives_its_own_click() {
    check_label(
        LabelCase {
            child: LabelChild::SpinButton,
            ..Default::default()
        },
        &mut ClickScene::new(true),
    );
}

#[test]
fn a_label_uses_the_controls_wrapper_handler() {
    check_label(
        LabelCase {
            wrapper_handler: true,
            ..Default::default()
        },
        &mut ClickScene::new(true),
    );
}

#[test]
fn a_control_disabled_by_its_focus_policy_receives_no_click() {
    check_label(
        LabelCase {
            disable_on_focus: true,
            ..Default::default()
        },
        &mut ClickScene::new(true),
    );
}

#[test]
fn generated_label_edits_match_a_fresh_direct_click() {
    gui::testing::run_seeded(4, &[], |seed| {
        let mut rng = gui::testing::Rng::new(seed);
        let mut live = ClickScene::new(true);
        live.scenario.check_cold(true);
        for _ in 0..12 {
            let child = match rng.below(5) {
                0 => LabelChild::Text,
                1 => LabelChild::SpinButton,
                2 => LabelChild::Focusable,
                3 => LabelChild::Keyboard,
                _ => LabelChild::Role(
                    *rng.pick(&[
                        Role::SpinButton,
                        Role::Slider,
                        Role::TextInput,
                        Role::ComboBox,
                        Role::ListBox,
                        Role::Switch,
                        Role::Tab,
                        Role::MenuItem,
                        Role::ColorWell,
                        Role::ScrollBar,
                        Role::DisclosureTriangle,
                    ])
                    .expect("control roles"),
                ),
            };
            let case = LabelCase {
                inside_control: rng.below(2) == 1,
                wrapper_handler: rng.below(2) == 1,
                disable_on_focus: rng.below(2) == 1,
                child,
                observe_label: None,
            };
            check_label(case, &mut live);
            let focusable = rng.below(2) == 1;
            let case = LabelCase {
                child: LabelChild::Text,
                observe_label: Some(focusable),
                ..case
            };
            let pointer = ClickScene::new(true).click(case, "Choice");
            assert_eq!(
                pointer.0.first(),
                Some(&if focusable { "focused label" } else { "blurred label" })
            );
            assert_eq!(live.activate(case, None), pointer, "seed {seed} {case:?}");
        }
    });
}
