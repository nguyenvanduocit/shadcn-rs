//! App builder elements, as a user meets them: the element picker, the visual style panel, annotation pins, pending
//! edits, the layers panel, the version timeline, the theme token editor, the schema diagram and the device switcher.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a rig that did not mount, or a node a step needs that is missing, fails the test"
)]
#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use crate::support;

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use chatcn::app_builder::*;
use gui::component::once;
use gui::prelude::*;
use gui::{Modifiers, NamedKey, Signal};
use support::*;

/// `make` mounted with a signal the test drives, in a `width`×`height` window.
fn rig<T: Clone + PartialEq + 'static, E: IntoElement>(
    width: u32,
    height: u32,
    initial: T,
    make: impl Fn(Signal<T>) -> E + Clone + 'static,
) -> (gui::Scenario, Signal<T>) {
    let slot: Rc<OnceCell<Signal<T>>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(width, height, move || {
        once::component(move || {
            let v = Signal::new(initial.clone());
            slot.get_or_init(|| v);
            gui::div().width(pct(100.0)).padding(16.0).child(make(v))
        })
    });
    let v = *keep.get().expect("mounted");
    (s, v)
}

/// What a callback heard, shared with the test.
type Log<T> = Rc<RefCell<Vec<T>>>;

/// What the polite live regions say now.
fn said(s: &mut gui::Scenario) -> Vec<String> {
    with_role(s, "Status").into_iter().filter_map(|h| h.label).collect()
}

/// Whether the reader hears a node of `role` named `label`.
fn hears(s: &mut gui::Scenario, role: &str, label: &str) -> bool {
    with_role(s, role).iter().any(|h| h.label.as_deref() == Some(label))
}

/// The label of what has focus.
fn focused_label(s: &mut gui::Scenario) -> Option<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .find(|(id, _)| *id == tree.focus)
        .and_then(|(_, n)| n.label().map(str::to_owned))
}

/// The platform's shortcut modifier, on any platform.
fn primary() -> Modifiers {
    Modifiers::default().command(true).control(true)
}

/// Press `key` with `m` and settle.
fn press_with(s: &mut gui::Scenario, key: NamedKey, m: Modifiers) {
    s.press(key, m);
    s.settle().expect("settled");
}

/// Click at `(x, y)` inside the node named `name` and settle.
fn click_at(s: &mut gui::Scenario, name: &str, x: f32, y: f32) {
    let b = bounds(s, name).unwrap_or_else(|| panic!("a node named {name}"));
    s.click(b.x + x, b.y + y);
    s.settle().expect("settled");
}

// --- element picker ----------------------------------------------------------------------------------------------

fn pick_tree() -> Vec<PickNode> {
    vec![PickNode::new("div", Rect::new(0.0, 0.0, 400.0, 200.0)).children(vec![
        PickNode::new("section", Rect::new(0.0, 0.0, 400.0, 100.0))
            .named("Hero")
            .padding([10.0, 10.0, 10.0, 10.0])
            .children(vec![
                PickNode::new("h1", Rect::new(10.0, 10.0, 200.0, 40.0)).named("Headline"),
                PickNode::new("button", Rect::new(10.0, 60.0, 120.0, 30.0)).named("Primary button"),
            ]),
        PickNode::new("footer", Rect::new(0.0, 120.0, 400.0, 80.0)),
    ])]
}

fn picker_props() -> ElementPickerProps {
    ElementPickerProps::default().tree(pick_tree()).height(Some(200.0))
}

#[test]
fn element_picker_click_selects_the_deepest_element_and_says_so() {
    let heard: Log<Option<String>> = Rc::default();
    let log = heard.clone();
    let mut s = mount(move || element_picker(picker_props()).on_value_change(move |v| log.borrow_mut().push(v)));
    assert!(!has(&s, "element-picker-selection"));
    assert!(shows(&s, "Hover the preview and click an element"));
    click_at(&mut s, "element-picker-preview", 20.0, 20.0);
    assert_eq!(heard.borrow().as_slice(), [Some("0.0.0".to_owned())]);
    assert!(has(&s, "element-picker-selection"));
    let sel = bounds(&s, "element-picker-selection").expect("selection");
    let preview = bounds(&s, "element-picker-preview").expect("preview");
    assert!((sel.x - (preview.x + 10.0)).abs() < 1.0 && (sel.width - 200.0).abs() < 1.0);
    assert!(said(&mut s).iter().any(|w| w == "Selected h1 Headline, 200 by 40"));
    assert_eq!(count(&s, "element-picker-crumb"), 3, "div, section Hero, h1 Headline");
}

#[test]
fn element_picker_hover_shows_tag_size_and_padding() {
    let mut s = mount(|| element_picker(picker_props()));
    let p = bounds(&s, "element-picker-preview").expect("preview");
    s.hover(p.x + 300.0, p.y + 95.0);
    s.settle().expect("settled");
    assert!(has(&s, "element-picker-hover"));
    assert!(texts(&s).iter().any(|t| t == "section Hero 400×100"), "{:?}", texts(&s));
    s.leave();
    s.settle().expect("settled");
    assert!(!has(&s, "element-picker-hover"));
}

#[test]
fn element_picker_arrow_keys_walk_the_tree_and_escape_clears_then_stops() {
    let mut s = mount(|| element_picker(picker_props()).default_value(Some("0.0.0".to_owned())));
    click_at(&mut s, "element-picker-preview", 20.0, 20.0);
    let path = |s: &gui::Scenario| text_in(s, "element-picker-path").unwrap_or_default();
    press(&mut s, NamedKey::ArrowUp);
    assert!(path(&s).ends_with("section Hero"), "{}", path(&s));
    press(&mut s, NamedKey::ArrowDown);
    assert!(path(&s).ends_with("h1 Headline"));
    press(&mut s, NamedKey::ArrowRight);
    assert!(path(&s).ends_with("button Primary button"));
    press(&mut s, NamedKey::ArrowRight);
    assert!(path(&s).ends_with("button Primary button"), "the last sibling stays");
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "element-picker-selection"));
    assert!(has(&s, "element-picker-catcher"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "element-picker-catcher"), "the second Escape stops picking");
    assert!(shows(&s, "Turn on picking to select an element"));
}

#[test]
fn element_picker_mirrors_left_and_right_in_rtl() {
    let mut s = mount(|| {
        let _ = primitives::direction::provide_direction(Signal::new(gui::Direction::Rtl));
        element_picker(picker_props()).default_value(Some("0.0.1".to_owned()))
    });
    click_at(&mut s, "element-picker-preview", 20.0, 70.0);
    press(&mut s, NamedKey::ArrowRight);
    assert!(
        text_in(&s, "element-picker-path")
            .unwrap_or_default()
            .ends_with("h1 Headline")
    );
}

#[test]
fn element_picker_command_l_attaches_once_until_the_app_answers() {
    let added: Log<String> = Rc::default();
    let log = added.clone();
    let (mut s, in_chat) = rig(640, 400, Vec::<String>::new(), move |in_chat| {
        let log = log.clone();
        element_picker(move || {
            let log = log.clone();
            picker_props()
                .in_chat(in_chat.get())
                .on_add_to_chat(move |e| log.borrow_mut().push(e.path))
        })
        .default_value(Some("0.0.1".to_owned()))
    });
    click_at(&mut s, "element-picker-preview", 20.0, 70.0);
    s.shortcut('l', primary());
    s.settle().expect("settled");
    assert_eq!(added.borrow().as_slice(), ["0.0.1"]);
    s.shortcut('l', primary());
    s.settle().expect("settled");
    assert_eq!(added.borrow().len(), 1, "a second press waits for the app");
    act(&mut s, || in_chat.set(vec!["0.0.1".to_owned()]));
    s.shortcut('l', primary());
    s.settle().expect("settled");
    assert_eq!(added.borrow().len(), 1, "already in the chat");
    assert!(said(&mut s).iter().any(|w| w.contains("already in the chat")));
    act(&mut s, || in_chat.set(Vec::new()));
    s.shortcut('l', primary());
    s.settle().expect("settled");
    assert_eq!(added.borrow().len(), 2, "detached, it can be attached again");
}

#[test]
fn element_picker_selecting_the_same_element_again_does_not_attach_it_twice() {
    let added: Log<String> = Rc::default();
    let log = added.clone();
    let mut s = mount_sized(640, 400, move || {
        element_picker(picker_props().on_add_to_chat(move |e| log.borrow_mut().push(e.path)))
    });
    click_at(&mut s, "element-picker-preview", 20.0, 70.0);
    s.shortcut('l', primary());
    s.settle().expect("settled");
    click_at(&mut s, "element-picker-preview", 20.0, 70.0);
    s.shortcut('l', primary());
    s.settle().expect("settled");
    assert_eq!(added.borrow().len(), 1, "still waiting for the app to answer the first");
}

#[test]
fn element_picker_calls_the_add_handler_its_props_hold_when_pressed() {
    let added: Log<&'static str> = Rc::default();
    let log = added.clone();
    let (mut s, which) = rig(640, 400, "first", move |which| {
        let log = log.clone();
        element_picker(move || {
            let log = log.clone();
            let w = which.get();
            picker_props().on_add_to_chat(move |_| log.borrow_mut().push(w))
        })
        .default_value(Some("0.1".to_owned()))
    });
    act(&mut s, || which.set("second"));
    click(&mut s, "element-picker-add");
    assert_eq!(added.borrow().as_slice(), ["second"]);
}

#[test]
fn element_picker_follows_disabled_from_its_props_while_mounted() {
    let heard: Log<Option<String>> = Rc::default();
    let log = heard.clone();
    let (mut s, disabled) = rig(640, 400, false, move |disabled| {
        let log = log.clone();
        element_picker(move || {
            picker_props()
                .disabled(disabled.get())
                .disabled_reason(Some("The agent is editing this page.".to_owned()))
        })
        .on_value_change(move |v| log.borrow_mut().push(v))
    });
    assert!(has(&s, "element-picker-catcher"));
    act(&mut s, || disabled.set(true));
    assert!(!has(&s, "element-picker-catcher"));
    assert!(!has(&s, "element-picker-add"));
    assert!(shows(&s, "The agent is editing this page."));
    click_at(&mut s, "element-picker-preview", 20.0, 20.0);
    assert!(heard.borrow().is_empty(), "nothing is picked while disabled");
    act(&mut s, || disabled.set(false));
    click_at(&mut s, "element-picker-preview", 20.0, 20.0);
    assert_eq!(heard.borrow().len(), 1);
}

#[test]
fn element_picker_lets_clicks_through_only_when_picking_is_off() {
    let clicks: Log<()> = Rc::default();
    let log = clicks.clone();
    let mut s = mount(move || {
        element_picker(picker_props().screen(move || {
            let log = log.clone();
            gui::div()
                .named("screen-button")
                .role(gui::Role::Button)
                .width(120.0)
                .height(30.0)
                .margin_left(10.0)
                .margin_top(60.0)
                .on_click(move |_| log.borrow_mut().push(()))
                .into_element()
        }))
    });
    click(&mut s, "screen-button");
    assert!(
        clicks.borrow().is_empty(),
        "while picking, the preview's buttons do not fire"
    );
    assert!(has(&s, "element-picker-selection"), "the click picked instead");
    click(&mut s, "element-picker-toggle");
    assert!(!has(&s, "element-picker-catcher"));
    click(&mut s, "screen-button");
    assert_eq!(clicks.borrow().len(), 1);
}

#[test]
fn element_picker_drops_a_selection_whose_element_left_the_tree() {
    let heard: Log<Option<String>> = Rc::default();
    let log = heard.clone();
    let (mut s, tree) = rig(640, 400, pick_tree(), move |tree| {
        let log = log.clone();
        element_picker(move || ElementPickerProps::default().tree(tree.get()).height(Some(200.0)))
            .default_value(Some("0.1".to_owned()))
            .on_value_change(move |v| log.borrow_mut().push(v))
    });
    assert!(has(&s, "element-picker-selection"));
    act(&mut s, || {
        tree.update(|t| {
            if let Some(root) = t.first_mut() {
                root.children.truncate(1);
            }
        });
    });
    assert!(!has(&s, "element-picker-selection"));
    assert_eq!(heard.borrow().as_slice(), [None]);
}

#[test]
fn element_picker_crumbs_are_a_navigation_of_buttons_that_select() {
    let mut s = mount(|| element_picker(picker_props()).default_value(Some("0.0.0".to_owned())));
    assert!(hears(&mut s, "Navigation", "Element path"));
    assert!(hears(&mut s, "Button", "section Hero"));
    click(&mut s, "element-picker-crumb");
    assert_eq!(count(&s, "element-picker-crumb"), 1, "the root alone");
    assert!(said(&mut s).iter().any(|w| w == "Selected div, 400 by 200"));
}

#[test]
fn element_picker_outlines_what_is_in_the_chat_and_keeps_its_footprint() {
    let (mut s, in_chat) = rig(640, 400, Vec::<String>::new(), move |in_chat| {
        element_picker(move || picker_props().in_chat(in_chat.get())).default_value(Some("0.0".to_owned()))
    });
    let before = bounds(&s, "element-picker").expect("picker");
    act(&mut s, || in_chat.set(vec!["0.0.1".to_owned()]));
    assert_eq!(bounds(&s, "element-picker"), Some(before));
    assert!(has(&s, "element-picker-selection"), "the selection stays");
}

/// The bounds of the `k`th node named `name`.
fn nth(s: &gui::Scenario, name: &str, k: usize) -> gui::Bounds {
    s.last()
        .walk()
        .filter(|n| n.name == Some(name))
        .nth(k)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .unwrap_or_else(|| panic!("node {k} named {name}"))
}

/// The text the first field under a node named `name` holds.
fn field_text(s: &gui::Scenario, name: &str) -> Option<String> {
    let nodes = &s.last().walk().cloned().collect::<Vec<_>>();
    let root = nodes.iter().position(|n| n.name == Some(name))?;
    nodes.iter().enumerate().skip(root).find_map(|(i, n)| {
        let mut up = Some(i);
        while let Some(k) = up {
            if k == root {
                return match &n.content {
                    gui::layout::Content::Input { edit, .. } => Some(edit.text.to_string()),
                    _ => None,
                };
            }
            up = nodes.get(k).and_then(|x| x.parent);
        }
        None
    })
}

/// Click the centre of the `k`th node named `name` and settle.
fn click_nth(s: &mut gui::Scenario, name: &str, k: usize) {
    let b = nth(s, name, k);
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.settle().expect("settled");
}

/// Drag from the centre of the first node named `name` by `(dx, dy)` and settle.
fn drag_by(s: &mut gui::Scenario, name: &str, dx: f32, dy: f32) {
    let b = bounds(s, name).unwrap_or_else(|| panic!("a node named {name}"));
    let from = (b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.drag(from, (from.0 + dx, from.1 + dy));
    s.settle().expect("settled");
}

// --- visual style panel ------------------------------------------------------------------------------------------

fn headline_style() -> VisualStyle {
    VisualStyle::default().px(StyleKey::FontSize, 46.0)
}

fn style_props() -> VisualStylePanelProps {
    VisualStylePanelProps::default()
        .element(Some(StyleTarget::new("h1").named("Headline")))
        .base(headline_style())
}

#[test]
fn visual_style_panel_steps_a_number_tells_its_key_and_resets_to_the_code() {
    let edits: Log<(Option<f64>, StyleKey)> = Rc::default();
    let log = edits.clone();
    let mut s = mount(move || {
        visual_style_panel(style_props().on_edit(move |v, k| {
            let n = v.get(k).and_then(|x| match x {
                StyleValue::Number(n) => Some(*n),
                _ => None,
            });
            log.borrow_mut().push((n, k));
        }))
    });
    assert!(
        !has(&s, "visual-style-panel-reset"),
        "nothing differs from the code yet"
    );
    click(&mut s, "number-field-input");
    press_with(&mut s, NamedKey::ArrowUp, Modifiers::default().shift(true));
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(
        edits.borrow().as_slice(),
        [(Some(56.0), StyleKey::FontSize), (Some(55.0), StyleKey::FontSize)]
    );
    assert!(has(&s, "visual-style-panel-reset"));
    assert!(hears(&mut s, "Button", "Reset all 1 changes"));
    click(&mut s, "visual-style-panel-reset");
    assert_eq!(edits.borrow().last(), Some(&(Some(46.0), StyleKey::FontSize)));
    assert!(!has(&s, "visual-style-panel-reset"));
}

#[test]
fn visual_style_panel_commits_typing_on_enter_and_escape_reverts_it() {
    let edits: Log<StyleKey> = Rc::default();
    let log = edits.clone();
    let mut s = mount(move || visual_style_panel(style_props().on_edit(move |_, k| log.borrow_mut().push(k))));
    click(&mut s, "number-field-input");
    type_text(&mut s, "9");
    press(&mut s, NamedKey::Escape);
    assert!(edits.borrow().is_empty(), "Escape drops what was typed");
    type_text(&mut s, "0");
    press(&mut s, NamedKey::Enter);
    assert_eq!(edits.borrow().len(), 1, "Enter commits once");
}

#[test]
fn visual_style_panel_a_field_left_with_tab_commits_and_follows_its_value_again() {
    // The size field is the panel's one tab stop here, so a button after it takes the Tab.
    let (mut s, v) = rig(640, 900, headline_style(), |v| {
        gui::div()
            .child(visual_style_panel(style_props()).value_model(v))
            .child(
                gui::div()
                    .named("after")
                    .role(gui::Role::Button)
                    .aria_label("After")
                    .focusable(),
            )
    });
    click(&mut s, "number-field-input");
    type_text(&mut s, "0");
    press(&mut s, NamedKey::Tab);
    assert_eq!(focused_label(&mut s).as_deref(), Some("After"));
    let size = |v: &VisualStyle| match v.get(StyleKey::FontSize) {
        Some(StyleValue::Number(n)) => Some(*n),
        _ => None,
    };
    assert_ne!(v.with_untracked(size), Some(46.0), "Tab commits what was typed");
    act(&mut s, || v.set(headline_style().px(StyleKey::FontSize, 20.0)));
    assert_eq!(field_text(&s, "number-field-input").as_deref(), Some("20"));
}

#[test]
fn visual_style_panel_explains_how_to_pick_without_an_element() {
    let mut s = mount(|| visual_style_panel(VisualStylePanelProps::default().base(headline_style())));
    assert!(shows(&s, "Pick an element in the preview to style it."));
    assert!(!has(&s, "number-field-input"));
    assert!(hears(&mut s, "Form", "Style"));
}

#[test]
fn visual_style_panel_changes_nothing_while_disabled() {
    let edits: Log<StyleKey> = Rc::default();
    let log = edits.clone();
    let mut s = mount(move || {
        visual_style_panel(
            style_props()
                .disabled(true)
                .disabled_reason(Some("The agent is editing.".to_owned()))
                .on_edit(move |_, k| log.borrow_mut().push(k)),
        )
    });
    assert!(shows(&s, "The agent is editing."));
    click(&mut s, "number-field-input");
    press(&mut s, NamedKey::ArrowUp);
    assert!(edits.borrow().is_empty());
}

#[test]
fn visual_style_panel_writes_css_with_palette_values() {
    let style = VisualStyle::default()
        .px(StyleKey::FontSize, 40.0)
        .with(StyleKey::TextColor, StyleValue::word("primary"));
    let css = visual_style_to_css(&style, &[PaletteColor::new("primary", "#a8471f")]);
    assert_eq!(css, "font-size: 40px; color: #a8471f;");
    assert_eq!(
        changed_keys(&headline_style(), &style),
        vec![StyleKey::FontSize, StyleKey::TextColor]
    );
}

// --- annotation pins ---------------------------------------------------------------------------------------------

fn three_pins() -> Vec<AnnotationPin> {
    vec![
        AnnotationPin::new("pin-1", 0.2, 0.2, "Shorter headline").on("h1 Headline"),
        AnnotationPin::new("pin-2", 0.6, 0.4, "Bigger button"),
        AnnotationPin::new("pin-3", 0.4, 0.8, "Done already").resolved(true),
    ]
}

#[test]
fn annotation_pins_c_then_a_click_drops_a_note_and_enter_saves_it() {
    let pins: Log<Vec<AnnotationPin>> = Rc::default();
    let log = pins.clone();
    let mut s = mount_sized(640, 560, move || {
        annotation_pins(
            AnnotationPinsProps::default()
                .height(300.0)
                .target_at(TargetAt::new(|x, _| (x < 200.0).then(|| "h1 Headline".to_owned()))),
        )
        .on_pins_change(move |p| log.borrow_mut().push(p))
    });
    click(&mut s, "annotation-pins-preview");
    s.shortcut('c', Modifiers::default());
    s.settle().expect("settled");
    assert!(has(&s, "annotation-pins-catcher"));
    let p = bounds(&s, "annotation-pins-preview").expect("preview");
    click_at(&mut s, "annotation-pins-catcher", p.width / 4.0, p.height / 2.0);
    assert!(!has(&s, "annotation-pins-catcher"), "placing stops after a drop");
    assert!(has(&s, "annotation-pins-note"));
    let placed = pins.borrow().last().cloned().unwrap_or_default();
    assert_eq!(placed.len(), 1);
    assert_eq!(
        placed.first().and_then(|p| p.target.clone()).as_deref(),
        Some("h1 Headline")
    );
    assert!(
        placed
            .first()
            .is_some_and(|p| (p.x - 0.25).abs() < 0.02 && (p.y - 0.5).abs() < 0.02)
    );
    type_text(&mut s, "Shorter");
    press(&mut s, NamedKey::Enter);
    assert!(!has(&s, "annotation-pins-note"));
    let saved = pins.borrow().last().cloned().unwrap_or_default();
    assert_eq!(saved.first().map(|p| p.comment.as_str()), Some("Shorter"));
    assert!(shows(&s, "1 open note"));
}

#[test]
fn annotation_pins_an_empty_note_closed_with_escape_goes_away() {
    let mut s = mount_sized(640, 560, || {
        annotation_pins(AnnotationPinsProps::default().height(300.0)).default_placing(true)
    });
    click_at(&mut s, "annotation-pins-catcher", 50.0, 50.0);
    assert_eq!(count(&s, "annotation-pins-pin"), 1);
    press(&mut s, NamedKey::Escape);
    assert_eq!(count(&s, "annotation-pins-pin"), 0);
    assert!(!has(&s, "annotation-pins-note"));
}

#[test]
fn annotation_pins_send_once_until_the_app_answers() {
    let sent: Log<Vec<String>> = Rc::default();
    let log = sent.clone();
    let (mut s, sending) = rig(640, 560, false, move |sending| {
        let log = log.clone();
        annotation_pins(move || {
            let log = log.clone();
            AnnotationPinsProps::default()
                .height(260.0)
                .sending(sending.get())
                .on_send(move |p| log.borrow_mut().push(p.into_iter().map(|p| p.id).collect()))
        })
        .default_pins(three_pins())
    });
    assert!(shows(&s, "2 open notes"));
    click(&mut s, "annotation-pins-send");
    click(&mut s, "annotation-pins-send");
    assert_eq!(
        sent.borrow().as_slice(),
        [vec!["pin-1".to_owned(), "pin-2".to_owned()]],
        "the resolved note stays"
    );
    act(&mut s, || sending.set(true));
    act(&mut s, || sending.set(false));
    click(&mut s, "annotation-pins-send");
    assert_eq!(sent.borrow().len(), 2, "answered, it can send again");
    assert!(said(&mut s).iter().any(|w| w == "Sending 2 notes"));
}

#[test]
fn annotation_pins_a_pin_moves_only_past_the_slop() {
    let pins: Log<Vec<AnnotationPin>> = Rc::default();
    let log = pins.clone();
    let mut s = mount_sized(640, 560, move || {
        annotation_pins(AnnotationPinsProps::default().height(300.0))
            .default_pins(vec![AnnotationPin::new("pin-1", 0.5, 0.5, "Note")])
            .on_pins_change(move |p| log.borrow_mut().push(p))
    });
    drag_by(&mut s, "annotation-pins-pin", 1.0, 1.0);
    assert!(
        pins.borrow().is_empty(),
        "a press that barely moves is a click, not a move"
    );
    assert!(has(&s, "annotation-pins-note"), "the click opened the note");
    press(&mut s, NamedKey::Escape);
    let p = bounds(&s, "annotation-pins-preview").expect("preview");
    drag_by(&mut s, "annotation-pins-pin", p.width / 10.0, 0.0);
    let moved = pins.borrow().last().cloned().unwrap_or_default();
    assert!(moved.first().is_some_and(|p| (p.x - 0.6).abs() < 0.02), "{moved:?}");
}

#[test]
fn annotation_pins_take_nothing_while_disabled() {
    let mut s = mount_sized(640, 560, || {
        annotation_pins(
            AnnotationPinsProps::default()
                .height(260.0)
                .disabled(true)
                .disabled_reason(Some("Notes come back when the agent finishes.".to_owned())),
        )
        .default_pins(three_pins())
    });
    assert!(shows(&s, "Notes come back when the agent finishes."));
    assert!(!has(&s, "annotation-pins-add"));
    click(&mut s, "annotation-pins-preview");
    s.shortcut('c', Modifiers::default());
    s.settle().expect("settled");
    assert!(!has(&s, "annotation-pins-catcher"));
}

#[test]
fn annotation_pins_number_the_message_as_the_preview_does() {
    let msg = format_annotation_message(&three_pins());
    assert!(msg.contains("1. ") && msg.contains("2. "), "{msg}");
    assert!(!msg.contains("Done already"), "a resolved note is not sent");
    assert!(msg.contains("h1 Headline"));
}

// --- pending edits -----------------------------------------------------------------------------------------------

fn four_edits() -> Vec<PendingEdit> {
    vec![
        PendingEdit::new("e1", "h1", "Headline", "Font size", "46 px", "40 px"),
        PendingEdit::new("e2", "p", "Intro", "Line height", "1.6", "1.5"),
        PendingEdit::new("e3", "button", "Primary button", "Fill", "#a8471f", "#c2410c").kind(EditKind::Color),
        PendingEdit::new("e4", "h2", "Section title", "Text", "This week", "Classes").kind(EditKind::Text),
    ]
}

#[test]
fn pending_edits_count_opens_the_list_read_as_words() {
    let mut s = mount(|| pending_edits(PendingEditsProps::default().edits(four_edits())));
    assert!(shows(&s, "4 visual edits"));
    assert!(!has(&s, "pending-edits-list"));
    click(&mut s, "pending-edits-count");
    assert_eq!(count(&s, "pending-edits-row"), 4);
    assert!(hears(&mut s, "ListItem", "Headline font size, 46 px to 40 px"));
    assert!(hears(&mut s, "Button", "Undo font size on Headline"));
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("4 visual edits") && h.expanded == Some(true))
    );
}

#[test]
fn pending_edits_save_is_told_once_until_the_status_changes() {
    let saves: Log<()> = Rc::default();
    let log = saves.clone();
    let (mut s, status) = rig(640, 400, SaveStatus::Idle, move |status| {
        let log = log.clone();
        pending_edits(move || {
            let log = log.clone();
            PendingEditsProps::default()
                .edits(four_edits())
                .status(status.get())
                .on_save(move || log.borrow_mut().push(()))
        })
    });
    click(&mut s, "pending-edits-save");
    click(&mut s, "pending-edits-save");
    assert_eq!(saves.borrow().len(), 1);
    act(&mut s, || status.set(SaveStatus::Error));
    act(&mut s, || status.set(SaveStatus::Idle));
    click(&mut s, "pending-edits-save");
    assert_eq!(saves.borrow().len(), 2);
}

#[test]
fn pending_edits_discard_all_is_told_once_until_the_edits_change() {
    let told: Log<()> = Rc::default();
    let log = told.clone();
    let (mut s, edits) = rig(640, 400, four_edits(), move |edits| {
        let log = log.clone();
        pending_edits(move || {
            let log = log.clone();
            PendingEditsProps::default()
                .edits(edits.get())
                .on_discard_all(move || log.borrow_mut().push(()))
        })
        .default_expanded(true)
    });
    click(&mut s, "pending-edits-discard-all");
    click(&mut s, "pending-edits-discard-all");
    assert_eq!(told.borrow().len(), 1, "a second press waits for the app");
    act(&mut s, || edits.set(four_edits().into_iter().take(2).collect()));
    click(&mut s, "pending-edits-discard-all");
    assert_eq!(told.borrow().len(), 2);
}

#[test]
fn pending_edits_undo_is_told_once_per_edit() {
    let undone: Log<String> = Rc::default();
    let log = undone.clone();
    let mut s = mount(move || {
        pending_edits(
            PendingEditsProps::default()
                .edits(four_edits())
                .on_discard(move |id| log.borrow_mut().push(id)),
        )
        .default_expanded(true)
    });
    click(&mut s, "pending-edits-undo");
    click(&mut s, "pending-edits-undo");
    assert_eq!(undone.borrow().as_slice(), ["e1"]);
    click_nth(&mut s, "pending-edits-undo", 1);
    assert_eq!(undone.borrow().as_slice(), ["e1", "e2"]);
}

#[test]
fn pending_edits_a_failed_save_says_why_and_retries() {
    let retried: Log<()> = Rc::default();
    let log = retried.clone();
    let mut s = mount(move || {
        pending_edits(
            PendingEditsProps::default()
                .edits(four_edits())
                .status(SaveStatus::Error)
                .error(Some("The file changed.".to_owned()))
                .on_retry(move || log.borrow_mut().push(())),
        )
    });
    assert!(shows(&s, "Not saved. The file changed."));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    click(&mut s, "pending-edits-retry");
    click(&mut s, "pending-edits-retry");
    assert_eq!(retried.borrow().len(), 1);
}

#[test]
fn pending_edits_saved_says_where() {
    let mut s = mount(|| {
        pending_edits(
            PendingEditsProps::default()
                .status(SaveStatus::Saved)
                .saved_to(Some("app/page.tsx".to_owned())),
        )
    });
    assert!(shows(&s, "Saved to app/page.tsx"));
    assert!(!has(&s, "pending-edits-save"));
    assert!(with_role(&mut s, "Status").iter().any(|h| h.role == "Status"));
}

#[test]
fn pending_edit_markers_number_each_edit_over_its_element() {
    let mut s = mount(|| {
        gui::div()
            .position(gui::Position::Relative)
            .width(400.0)
            .height(300.0)
            .child(pending_edit_markers(PendingEditMarkersProps::default().markers(vec![
                EditMarker::new(
                    "e1",
                    Rect::new(10.0, 10.0, 200.0, 40.0),
                    "Headline font size, 46 px to 40 px",
                ),
                EditMarker::new(
                    "e2",
                    Rect::new(10.0, 60.0, 200.0, 40.0),
                    "Intro line height, 1.6 to 1.5",
                ),
            ])))
    });
    assert_eq!(count(&s, "pending-edits-marker"), 2);
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Edit 2: Intro line height, 1.6 to 1.5"))
    );
}

// --- layers panel ------------------------------------------------------------------------------------------------

fn page_layers() -> Vec<LayerNode> {
    vec![LayerNode::new("page", "Page", LayerKind::Frame).children(vec![
        LayerNode::new("hero", "Hero", LayerKind::Section).children(vec![
            LayerNode::new("title", "Title", LayerKind::Heading),
            LayerNode::new("cta", "Book", LayerKind::Button),
        ]),
        LayerNode::new("footer", "Footer", LayerKind::Section).locked(true),
    ])]
}

fn open_all() -> Vec<String> {
    vec!["page".to_owned(), "hero".to_owned()]
}

#[test]
fn layers_panel_click_selects_and_arrows_walk_the_rows() {
    let picked: Log<Option<String>> = Rc::default();
    let log = picked.clone();
    let mut s = mount(move || {
        layers_panel(LayersPanelProps::default())
            .default_layers(page_layers())
            .default_expanded(open_all())
            .on_selected_id_change(move |id| log.borrow_mut().push(id))
    });
    assert_eq!(count(&s, "layers-panel-row"), 5);
    click(&mut s, "layers-panel-row");
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::End);
    assert_eq!(
        picked.borrow().as_slice(),
        [
            Some("page".to_owned()),
            Some("hero".to_owned()),
            Some("footer".to_owned())
        ]
    );
    assert!(
        focused_label(&mut s).is_some_and(|l| l.starts_with("Footer")),
        "focus follows the keys"
    );
}

#[test]
fn layers_panel_alt_arrow_reorders_and_says_where() {
    let changes: Log<LayerChange> = Rc::default();
    let log = changes.clone();
    let mut s = mount(move || {
        layers_panel(LayersPanelProps::default().on_layers_change(move |_, ch| log.borrow_mut().push(ch)))
            .default_layers(page_layers())
            .default_expanded(open_all())
    });
    click_nth(&mut s, "layers-panel-row", 2);
    press_with(&mut s, NamedKey::ArrowDown, Modifiers::default().alt(true));
    assert_eq!(
        changes.borrow().as_slice(),
        [LayerChange::Move {
            id: "title".to_owned(),
            parent: Some("hero".to_owned()),
            index: 1
        }]
    );
    assert!(said(&mut s).iter().any(|w| w == "Title moved to position 2 in Hero"));
}

#[test]
fn layers_panel_a_locked_layer_does_not_move_or_rename() {
    let changes: Log<LayerChange> = Rc::default();
    let log = changes.clone();
    let mut s = mount(move || {
        layers_panel(LayersPanelProps::default().on_layers_change(move |_, ch| log.borrow_mut().push(ch)))
            .default_layers(page_layers())
            .default_expanded(open_all())
    });
    click_nth(&mut s, "layers-panel-row", 4);
    press_with(&mut s, NamedKey::ArrowUp, Modifiers::default().alt(true));
    press(&mut s, NamedKey::F2);
    assert!(changes.borrow().is_empty());
    assert!(!has(&s, "layers-panel-rename"));
}

#[test]
fn layers_panel_shortcuts_hide_and_f2_renames() {
    let changes: Log<LayerChange> = Rc::default();
    let log = changes.clone();
    let mut s = mount(move || {
        layers_panel(LayersPanelProps::default().on_layers_change(move |_, ch| log.borrow_mut().push(ch)))
            .default_layers(page_layers())
            .default_expanded(open_all())
    });
    click_nth(&mut s, "layers-panel-row", 2);
    s.shortcut('h', primary().shift(true));
    s.settle().expect("settled");
    assert_eq!(
        changes.borrow().last(),
        Some(&LayerChange::Visibility {
            id: "title".to_owned(),
            hidden: true
        })
    );
    assert!(with_role(&mut s, "TreeItem").iter().any(|h| {
        h.label
            .as_deref()
            .is_some_and(|l| l.starts_with("Title") && l.contains("hidden"))
    }));
    press(&mut s, NamedKey::F2);
    assert!(has(&s, "layers-panel-rename"));
    type_text(&mut s, "Headline");
    press(&mut s, NamedKey::Enter);
    assert!(
        matches!(changes.borrow().last(), Some(LayerChange::Rename { id, name }) if id == "title" && name.ends_with("Headline")),
        "{:?}",
        changes.borrow().last()
    );
    assert!(!has(&s, "layers-panel-rename"));
}

#[test]
fn layers_panel_read_only_changes_nothing() {
    let changes: Log<LayerChange> = Rc::default();
    let log = changes.clone();
    let mut s = mount(move || {
        layers_panel(
            LayersPanelProps::default()
                .read_only(true)
                .on_layers_change(move |_, ch| log.borrow_mut().push(ch)),
        )
        .default_layers(page_layers())
        .default_expanded(open_all())
    });
    click_nth(&mut s, "layers-panel-row", 2);
    press_with(&mut s, NamedKey::ArrowDown, Modifiers::default().alt(true));
    s.shortcut('h', primary().shift(true));
    s.settle().expect("settled");
    press(&mut s, NamedKey::F2);
    assert!(changes.borrow().is_empty());
}

#[test]
fn layers_panel_mirrors_expand_and_collapse_in_rtl() {
    let opened: Log<Vec<String>> = Rc::default();
    let log = opened.clone();
    let mut s = mount(move || {
        let _ = primitives::direction::provide_direction(Signal::new(gui::Direction::Rtl));
        layers_panel(LayersPanelProps::default())
            .default_layers(page_layers())
            .on_expanded_change(move |e| log.borrow_mut().push(e))
    });
    click(&mut s, "layers-panel-row");
    press(&mut s, NamedKey::ArrowLeft);
    assert_eq!(
        opened.borrow().last().cloned(),
        Some(vec!["page".to_owned()]),
        "Left opens in right-to-left"
    );
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(opened.borrow().last().cloned(), Some(Vec::new()));
}

#[test]
fn layers_panel_states_load_fail_and_retry() {
    let retried: Log<()> = Rc::default();
    let log = retried.clone();
    let mut s = mount(|| layers_panel(LayersPanelProps::default().loading(true)));
    assert!(said(&mut s).iter().any(|w| w == "Loading layers"));
    let mut s2 = mount(move || {
        layers_panel(
            LayersPanelProps::default()
                .error(Some("The preview stopped responding.".to_owned()))
                .on_retry(move || log.borrow_mut().push(())),
        )
    });
    assert!(shows(&s2, "The preview stopped responding."));
    click(&mut s2, "layers-panel-retry");
    assert_eq!(retried.borrow().len(), 1);
    let s3 = mount(|| layers_panel(LayersPanelProps::default()));
    assert!(has(&s3, "layers-panel-empty"));
}

#[test]
fn layers_panel_moves_refuse_a_cycle() {
    let l = page_layers();
    assert!(
        move_layer(&l, "page", Some("hero"), 0).is_none(),
        "a layer cannot go inside itself"
    );
    let moved = move_layer(&l, "footer", Some("hero"), 0).expect("moved");
    assert_eq!(find_layer(&moved, "hero").map(|h| h.children.len()), Some(3));
}

/// `n` flat layers, `l0` to `l{n-1}`.
fn many_layers(n: usize) -> Vec<LayerNode> {
    (0..n)
        .map(|k| LayerNode::new(format!("l{k}"), format!("Layer {k}"), LayerKind::Text))
        .collect()
}

#[test]
fn layers_panel_a_drag_in_a_scrolled_tree_drops_where_the_line_is() {
    let changes: Log<LayerChange> = Rc::default();
    let log = changes.clone();
    let mut s = mount_sized(480, 600, move || {
        layers_panel(
            LayersPanelProps::default()
                .max_height(Some(280.0))
                .on_layers_change(move |_, ch| log.borrow_mut().push(ch)),
        )
        .default_layers(many_layers(40))
    });
    let tree = bounds(&s, "layers-panel-tree").expect("the tree");
    let x = tree.x + tree.width / 2.0;
    s.hover(x, tree.y + 100.0);
    assert!(s.wheel(196.0), "the tree scrolls");
    s.settle().expect("settled");
    // The first row whole in view, l<t>, dragged to just inside the top of the row five below it, l<t+5>.
    let first = s
        .last()
        .walk()
        .filter(|n| n.name == Some("layers-panel-row"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .filter(|b| b.y >= tree.y - 0.5)
        .min_by(|a, b| a.y.total_cmp(&b.y))
        .expect("a row in view");
    s.drag(
        (x, first.y + first.height / 2.0),
        (x, first.y + 5.0 * first.height + 3.0),
    );
    s.settle().expect("settled");
    let got = changes.borrow().clone();
    let [LayerChange::Move { id, parent, index }] = got.as_slice() else {
        panic!("one move: {got:?}");
    };
    let t: usize = id.trim_start_matches('l').parse().expect("a layer id");
    assert!(t > 0, "the tree had scrolled");
    assert_eq!(
        (parent.clone(), *index),
        (None, t + 4),
        "l{t} dropped before l{}, as the line shows",
        t + 5
    );
}

#[test]
fn layers_panel_mounts_only_the_rows_in_view_and_keys_reach_the_last() {
    let mut s = mount_sized(480, 600, move || {
        layers_panel(LayersPanelProps::default().max_height(Some(280.0))).default_layers(many_layers(1000))
    });
    let rows = count(&s, "layers-panel-row");
    // Ten in view, plus the list's prefetch margin on each side and the kept tab stop: never the thousand.
    assert!(rows > 0 && rows <= 64, "{rows} rows mounted for 10 in view");
    click(&mut s, "layers-panel-row");
    press(&mut s, NamedKey::End);
    assert!(
        focused_label(&mut s).is_some_and(|l| l.starts_with("Layer 999")),
        "End scrolls the last row in and focuses it: {:?}",
        focused_label(&mut s)
    );
    assert!(count(&s, "layers-panel-row") <= 64);
}

#[test]
fn layers_panel_tab_leaves_the_tree_past_the_row_buttons() {
    let mut s = mount(move || {
        gui::div()
            .child(
                layers_panel(LayersPanelProps::default())
                    .default_layers(page_layers())
                    .default_expanded(open_all()),
            )
            .child(
                gui::div()
                    .named("after")
                    .role(gui::Role::Button)
                    .aria_label("After")
                    .focusable(),
            )
    });
    click_nth(&mut s, "layers-panel-row", 2);
    press(&mut s, NamedKey::Tab);
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("After"),
        "the tree is one tab stop; lock and hide are on Cmd+Shift+L and H"
    );
}

// --- version timeline --------------------------------------------------------------------------------------------

const NOW: i64 = 1_800_000_000_000;

fn three_versions() -> Vec<AppVersion> {
    vec![
        AppVersion::new("v3", 3, "Add a waitlist", NOW - 5 * 60_000),
        AppVersion::new("v2", 2, "Show prices", NOW - 3 * 3_600_000),
        AppVersion::new("v1", 1, "A booking page", NOW - 2 * 86_400_000),
    ]
}

fn timeline_props() -> VersionTimelineProps {
    VersionTimelineProps::default()
        .versions(three_versions())
        .current_id(Some("v3".to_owned()))
        .now(Some(NOW))
}

#[test]
fn version_timeline_restore_asks_first_and_is_told_once() {
    let restored: Log<String> = Rc::default();
    let log = restored.clone();
    let (mut s, restoring) = rig(640, 600, None::<String>, move |restoring| {
        let log = log.clone();
        version_timeline(move || {
            let log = log.clone();
            timeline_props()
                .restoring_id(restoring.get())
                .on_restore(move |id| log.borrow_mut().push(id))
        })
    });
    assert_eq!(
        count(&s, "version-timeline-restore"),
        2,
        "the current version has no Restore"
    );
    click(&mut s, "version-timeline-restore");
    assert!(shows(&s, "Restore v2? v3 stays in history."));
    click(&mut s, "version-timeline-cancel");
    assert!(restored.borrow().is_empty());
    click(&mut s, "version-timeline-restore");
    click(&mut s, "version-timeline-restore-confirm");
    assert_eq!(restored.borrow().as_slice(), ["v2"]);
    click(&mut s, "version-timeline-restore");
    click(&mut s, "version-timeline-restore-confirm");
    assert_eq!(restored.borrow().len(), 1, "asked once until the app answers");
    act(&mut s, || restoring.set(Some("v2".to_owned())));
    assert!(has(&s, "version-timeline-restoring"));
}

#[test]
fn version_timeline_compare_orders_the_two_picked_by_number() {
    let pairs: Log<Option<(String, String)>> = Rc::default();
    let log = pairs.clone();
    let mut s = mount_sized(640, 700, move || {
        version_timeline(timeline_props()).on_compare_change(move |p| log.borrow_mut().push(p))
    });
    click(&mut s, "version-timeline-compare");
    assert!(shows(&s, "Pick two versions to compare."));
    click_nth(&mut s, "version-timeline-version", 0);
    click_nth(&mut s, "version-timeline-version", 2);
    assert_eq!(
        pairs.borrow().last().cloned().flatten(),
        Some(("v1".to_owned(), "v3".to_owned()))
    );
    assert!(shows(&s, "v1 → v3"));
    assert!(said(&mut s).iter().any(|w| w == "Comparing v1 with v3"));
}

#[test]
fn version_timeline_picking_previews_and_says_which() {
    let shown: Log<Option<String>> = Rc::default();
    let log = shown.clone();
    let mut s = mount_sized(640, 600, move || {
        version_timeline(timeline_props()).on_value_change(move |v| log.borrow_mut().push(v))
    });
    click_nth(&mut s, "version-timeline-version", 1);
    assert_eq!(shown.borrow().as_slice(), [Some("v2".to_owned())]);
    assert!(said(&mut s).iter().any(|w| w == "Showing v2"));
    assert!(shows(&s, "3 h ago"));
}

#[test]
fn scaled_preview_control_in_a_version_thumbnail_takes_a_click() {
    let clicks = Signal::new(0);
    let mut s = mount_sized(640, 600, move || {
        let version = AppVersion {
            thumbnail: Some(chatcn::computer_use::Screen::new(move || preview_control(clicks))),
            ..AppVersion::new("v1".to_owned(), 1, "A prompt", NOW)
        };
        version_timeline(
            VersionTimelineProps::default()
                .versions(vec![version])
                .thumbnail_width(440.0)
                .now(Some(NOW)),
        )
    });
    click_scaled_control(&mut s, 88.0 / 440.0);
    assert_eq!(clicks.get_untracked(), 1);
    assert!(hears(&mut s, "Button", "Preview action"));
}

#[test]
fn scaled_preview_thumbnail_does_not_consume_the_hosts_shortcut() {
    let host = gui::FocusHandle::new();
    let preview = gui::FocusHandle::new();
    let host_keys = Signal::new(0_u32);
    let preview_keys = Signal::new(0_u32);
    let mut s = mount_sized(640, 600, move || {
        let screen = chatcn::computer_use::Screen::new(move || {
            gui::div()
                .named("preview-page-origin")
                .position(Position::Relative)
                .child(
                    gui::div()
                        .position(Position::Absolute)
                        .left(120.0)
                        .top(20.0)
                        .size(40.0)
                        .track_focus(preview)
                        .on_click(|_| {})
                        .on_window_key(move |e| {
                            if e.is(NamedKey::F2) {
                                preview_keys.update(|n| *n = n.saturating_add(1));
                                return true;
                            }
                            false
                        }),
                )
                .into_element()
        });
        let version = AppVersion {
            thumbnail: Some(screen),
            ..AppVersion::new("v1".to_owned(), 1, "A prompt", NOW)
        };
        gui::div()
            .child(
                gui::div()
                    .named("focus host")
                    .size(40.0)
                    .track_focus(host)
                    .on_window_key(move |e| {
                        if e.is(NamedKey::F2) {
                            host_keys.update(|n| *n = n.saturating_add(1));
                        }
                        false
                    }),
            )
            .child(version_timeline(
                VersionTimelineProps::default()
                    .versions(vec![version])
                    .thumbnail_width(440.0)
                    .now(Some(NOW)),
            ))
    });
    click(&mut s, "focus host");
    assert!(s.read(|| host.is_focused()), "click focused the host");
    s.press(NamedKey::F2, Modifiers::default());
    assert_eq!(preview_keys.get_untracked(), 0);
    assert_eq!(host_keys.get_untracked(), 1);
    act(&mut s, || {
        preview.focus();
        assert!(
            host.is_focused(),
            "a refused focus request leaves the host focused in the same turn"
        );
    });
    assert!(s.read(|| host.is_focused()), "an unclicked preview cannot take focus");
    for _ in 0..4 {
        s.press(NamedKey::Tab, Modifiers::default());
        assert!(
            !s.read(|| preview.is_focused()),
            "Tab cannot enter an unclicked preview"
        );
    }
    click_scaled_control(&mut s, 88.0 / 440.0);
    assert!(s.read(|| preview.is_focused()), "click focused the preview");
    s.press(NamedKey::F2, Modifiers::default());
    assert_eq!(preview_keys.get_untracked(), 1);
}

#[test]
fn version_timeline_states() {
    let s = mount(|| version_timeline(VersionTimelineProps::default().loading(true)));
    assert!(has(&s, "version-timeline-loading"));
    let s = mount(|| version_timeline(VersionTimelineProps::default()));
    assert!(shows(&s, "No versions yet. Each prompt you send makes one."));
    let mut s = mount(|| version_timeline(VersionTimelineProps::default().error(Some("Offline.".to_owned()))));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert_eq!(time_ago(NOW, NOW - 30_000), "now");
    assert_eq!(time_ago(NOW, NOW - 2 * 86_400_000), "2 d ago");
}

#[test]
fn version_timeline_builds_thumbnails_only_for_rows_in_view() {
    let built = Rc::new(std::cell::Cell::new(0_u32));
    let tally = built.clone();
    let _s = mount_sized(640, 900, move || {
        let screen = chatcn::computer_use::Screen::new(move || {
            tally.set(tally.get() + 1);
            gui::div().size(40.0).into_element()
        });
        let versions: Vec<AppVersion> = (0..200_u32)
            .map(|k| AppVersion {
                thumbnail: Some(screen.clone()),
                ..AppVersion::new(format!("v{k}"), k, "A prompt", NOW - i64::from(k) * 60_000)
            })
            .collect();
        version_timeline(VersionTimelineProps::default().versions(versions).now(Some(NOW)))
    });
    let n = built.get();
    assert!(n > 0 && n <= 30, "{n} thumbnails built for 200 versions");
}

#[test]
fn version_timeline_ages_follow_the_now_prop() {
    let (mut s, now) = rig(640, 600, NOW, move |now| {
        version_timeline(move || timeline_props().now(Some(now.get())))
    });
    assert!(shows(&s, "5 min ago"));
    act(&mut s, || now.set(NOW + 60 * 60_000));
    assert!(shows(&s, "1 h ago"), "{:?}", texts(&s));
}

#[test]
fn version_timeline_ages_follow_the_wall_clock_without_a_now() {
    let mut s = mount_sized(640, 600, move || {
        let wall = gui::clock::wall_time()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        version_timeline(VersionTimelineProps::default().versions(vec![AppVersion::new(
            "v1",
            1,
            "A booking page",
            wall - 5 * 60_000,
        )]))
    });
    assert!(shows(&s, "5 min ago"), "{:?}", texts(&s));
    step(&mut s, 60 * 60_000);
    assert!(shows(&s, "1 h ago"), "an hour later: {:?}", texts(&s));
}

// --- theme token editor ------------------------------------------------------------------------------------------

fn theme_base() -> ThemeValues {
    [
        ("--primary", "oklch(0.52 0.135 42)"),
        ("--background", "#ffffff"),
        ("--foreground", "#111111"),
        ("--radius", "10px"),
        ("--font", "Sans"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

fn theme_props() -> ThemeTokenEditorProps {
    ThemeTokenEditorProps::default()
        .tokens(vec![
            ThemeTokenDef::color("--primary", "Primary"),
            ThemeTokenDef::color("--background", "Background"),
            ThemeTokenDef::length("--radius", "Radius", 0.0, 24.0, 1.0, "px"),
            ThemeTokenDef::font("--font", "Font", &["Sans", "Serif", "Mono"]),
        ])
        .base(theme_base())
        .pairs(vec![ContrastPair::new(
            "Text on background",
            "--foreground",
            "--background",
        )])
}

#[test]
fn theme_token_editor_a_slider_key_writes_oklch_and_the_dot_resets_it() {
    let values: Log<ThemeValues> = Rc::default();
    let log = values.clone();
    let mut s = mount_sized(640, 720, move || {
        theme_token_editor(theme_props().default_open_token(Some("--primary".to_owned())))
            .default_value(theme_base())
            .on_value_change(move |v| log.borrow_mut().push(v))
    });
    assert_eq!(count(&s, "theme-token-editor-slider"), 4, "L, C and H, and the radius");
    click(&mut s, "theme-token-editor-slider");
    press(&mut s, NamedKey::Home);
    press(&mut s, NamedKey::ArrowRight);
    let primary = |v: &Log<ThemeValues>| v.borrow().last().and_then(|m| m.get("--primary").cloned());
    assert_eq!(primary(&values).as_deref(), Some("oklch(0.01 0.135 42)"));
    assert!(has(&s, "theme-token-editor-reset"));
    click(&mut s, "theme-token-editor-reset");
    assert_eq!(primary(&values).as_deref(), Some("oklch(0.52 0.135 42)"));
    assert!(!has(&s, "theme-token-editor-reset"));
}

#[test]
fn theme_token_editor_contrast_follows_the_tokens_live() {
    let (mut s, values) = rig(640, 720, theme_base(), |values| {
        theme_token_editor(theme_props()).value_model(values)
    });
    let pair = |s: &mut gui::Scenario| {
        with_role(s, "Group")
            .into_iter()
            .filter_map(|h| h.label)
            .find(|l| l.starts_with("Text on background"))
            .unwrap_or_default()
    };
    assert!(pair(&mut s).ends_with("passes AAA"), "{}", pair(&mut s));
    act(&mut s, || {
        values.update(|v| {
            v.insert("--background".to_owned(), "#777777".to_owned());
        })
    });
    assert!(pair(&mut s).ends_with("fails, needs 4.5"), "{}", pair(&mut s));
    act(&mut s, || {
        values.update(|v| {
            v.insert("--background".to_owned(), "teal".to_owned());
        })
    });
    assert_eq!(
        pair(&mut s),
        "Text on background: unknown",
        "an unknown colour never passes"
    );
}

#[test]
fn theme_token_editor_presets_and_fonts_write_their_tokens() {
    let values: Log<ThemeValues> = Rc::default();
    let log = values.clone();
    let mut s = mount_sized(640, 720, move || {
        theme_token_editor(
            theme_props().presets(vec![ThemePreset::new("Glaze", &[("--primary", "oklch(0.5 0.09 200)")])]),
        )
        .default_value(theme_base())
        .on_value_change(move |v| log.borrow_mut().push(v))
    });
    click(&mut s, "theme-token-editor-preset");
    assert_eq!(
        values
            .borrow()
            .last()
            .and_then(|v| v.get("--primary").cloned())
            .as_deref(),
        Some("oklch(0.5 0.09 200)")
    );
    click_nth(&mut s, "theme-token-editor-font", 2);
    assert_eq!(
        values.borrow().last().and_then(|v| v.get("--font").cloned()).as_deref(),
        Some("Mono")
    );
}

#[test]
fn theme_token_editor_changes_nothing_while_disabled() {
    let values: Log<ThemeValues> = Rc::default();
    let log = values.clone();
    let mut s = mount_sized(640, 720, move || {
        theme_token_editor(theme_props().disabled(true))
            .default_value(theme_base())
            .on_value_change(move |v| log.borrow_mut().push(v))
    });
    click_nth(&mut s, "theme-token-editor-font", 1);
    click(&mut s, "theme-token-editor-color-row");
    assert!(values.borrow().is_empty());
}

#[test]
fn theme_token_editor_formats_and_checks() {
    assert_eq!(format_oklch(0.5, 0.1, 200.0), "oklch(0.5 0.1 200)");
    assert_eq!(wcag_level(7.2, false), Some("AAA"));
    assert_eq!(wcag_level(3.2, true), Some("AA"));
    assert!(contrast_ratio("#111111", "#ffffff").is_some_and(|r| r > 18.0));
}

// --- database schema diagram -------------------------------------------------------------------------------------

fn schema() -> Vec<DbTable> {
    vec![
        DbTable::new(
            "members",
            vec![DbColumn::new("id", "uuid").pk(), DbColumn::new("email", "text")],
        )
        .row_count(1284)
        .rows(vec![
            vec!["a1".to_owned(), "ana@example.com".to_owned()],
            vec!["b2".to_owned(), "bo@example.com".to_owned()],
        ]),
        DbTable::new(
            "bookings",
            vec![
                DbColumn::new("id", "uuid").pk(),
                DbColumn::new("member_id", "uuid").references("members", "id"),
            ],
        )
        .row_count(3417),
        DbTable::new(
            "waitlist",
            (0..10).map(|k| DbColumn::new(format!("c{k}"), "text")).collect(),
        )
        .row_count(0)
        .status(SchemaStatus::New),
    ]
}

fn schema_props() -> DbSchemaDiagramProps {
    DbSchemaDiagramProps::default().tables(schema()).height(420.0)
}

#[test]
fn db_schema_diagram_counts_and_names_every_table() {
    let mut s = mount_sized(900, 600, || db_schema_diagram(schema_props()));
    assert!(shows(&s, "3 tables, 1 relation"));
    assert_eq!(count(&s, "db-schema-diagram-table"), 3);
    assert!(hears(&mut s, "Button", "bookings table, 2 columns, 3,417 rows"));
    assert!(hears(&mut s, "Button", "waitlist table, 10 columns, 0 rows, new"));
    assert!(shows(&s, "2 more columns"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("member_id, uuid, references members.id"))
    );
}

#[test]
fn db_schema_diagram_a_table_opens_its_rows_as_a_table_and_escape_closes() {
    let open: Log<Option<String>> = Rc::default();
    let log = open.clone();
    let mut s = mount_sized(900, 600, move || {
        db_schema_diagram(schema_props()).on_selected_change(move |v| log.borrow_mut().push(v))
    });
    click(&mut s, "db-schema-diagram-table");
    assert_eq!(open.borrow().as_slice(), [Some("members".to_owned())]);
    assert!(hears(&mut s, "Table", "members"));
    assert_eq!(with_role(&mut s, "ColumnHeader").len(), 2);
    assert_eq!(count(&s, "db-schema-diagram-row"), 2);
    assert!(shows(&s, "ana@example.com"));
    assert!(said(&mut s).iter().any(|w| w == "members, 1,284 rows"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "db-schema-diagram-rows"));
    assert_eq!(open.borrow().last(), Some(&None));
}

#[test]
fn db_schema_diagram_rows_loading_and_empty() {
    let s = mount_sized(900, 600, || {
        db_schema_diagram(schema_props().rows_loading(true)).default_selected(Some("members".to_owned()))
    });
    assert!(has(&s, "db-schema-diagram-rows-loading"));
    let s = mount_sized(900, 600, || {
        db_schema_diagram(schema_props()).default_selected(Some("waitlist".to_owned()))
    });
    assert!(shows(&s, "No rows yet. Rows appear once the app writes to waitlist."));
}

#[test]
fn db_schema_diagram_zoom_keys_and_buttons_and_fit() {
    let mut s = mount_sized(900, 600, || db_schema_diagram(schema_props()));
    let zoom = |s: &gui::Scenario| text_in(s, "db-schema-diagram-zoom").unwrap_or_default();
    let fitted = zoom(&s);
    click(&mut s, "db-schema-diagram-zoom-in");
    assert_ne!(zoom(&s), fitted);
    click_at(&mut s, "db-schema-diagram-canvas", 4.0, 4.0);
    s.shortcut('0', Modifiers::default());
    s.settle().expect("settled");
    assert_eq!(zoom(&s), fitted, "0 fits again");
    let before = bounds(&s, "db-schema-diagram-table").expect("table");
    press_with(&mut s, NamedKey::ArrowLeft, Modifiers::default().shift(true));
    let after = bounds(&s, "db-schema-diagram-table").expect("table");
    assert!((after.x - before.x - 160.0).abs() < 0.5, "Shift and an arrow pan 160");
}

#[test]
fn db_schema_diagram_drag_pans_past_the_slop_and_a_short_press_opens() {
    let open: Log<Option<String>> = Rc::default();
    let log = open.clone();
    let mut s = mount_sized(900, 600, move || {
        db_schema_diagram(schema_props()).on_selected_change(move |v| log.borrow_mut().push(v))
    });
    let before = bounds(&s, "db-schema-diagram-table").expect("table");
    drag_by(&mut s, "db-schema-diagram-table", 60.0, 30.0);
    let after = bounds(&s, "db-schema-diagram-table").expect("table");
    assert!((after.x - before.x - 60.0).abs() < 0.5 && (after.y - before.y - 30.0).abs() < 0.5);
    assert!(
        open.borrow().is_empty(),
        "a drag from a table pans; it does not open it"
    );
    drag_by(&mut s, "db-schema-diagram-table", 1.0, 1.0);
    assert_eq!(open.borrow().as_slice(), [Some("members".to_owned())]);
}

#[test]
fn db_schema_diagram_drops_a_selection_whose_table_left() {
    let (mut s, tables) = rig(900, 600, schema(), |tables| {
        db_schema_diagram(move || DbSchemaDiagramProps::default().tables(tables.get()).height(420.0))
            .default_selected(Some("bookings".to_owned()))
    });
    assert!(has(&s, "db-schema-diagram-rows"));
    act(&mut s, || tables.update(|t| t.retain(|x| x.name != "bookings")));
    assert!(!has(&s, "db-schema-diagram-rows"));
    assert!(shows(&s, "2 tables, 0 relations"));
}

#[test]
fn db_schema_diagram_states() {
    let s = mount(|| db_schema_diagram(DbSchemaDiagramProps::default().loading(true).height(200.0)));
    assert!(has(&s, "db-schema-diagram-loading"));
    let s = mount(|| db_schema_diagram(DbSchemaDiagramProps::default().height(200.0)));
    assert!(shows(
        &s,
        "No tables yet. Ask the agent to add a database and the schema shows here."
    ));
    let retried: Log<()> = Rc::default();
    let log = retried.clone();
    let mut s = mount(move || {
        db_schema_diagram(
            DbSchemaDiagramProps::default()
                .height(200.0)
                .error(Some("Migration failed.".to_owned()))
                .on_retry(move || log.borrow_mut().push(())),
        )
    });
    click(&mut s, "db-schema-diagram-retry");
    assert_eq!(retried.borrow().len(), 1);
}

#[test]
fn db_schema_diagram_lays_out_by_depth_and_ignores_missing_tables() {
    let t = schema();
    assert_eq!(relations(&t).len(), 1);
    let at = layout_tables(&t, 8);
    let x = |n: &str| at.iter().find(|a| a.0 == n).map(|a| a.1).unwrap_or(-1.0);
    assert!(x("bookings") > x("members"));
    let h = |k: usize| t.get(k).map_or(0.0, |x| table_height(x, 8));
    assert!(h(2) > h(1));
}

// --- device switcher ---------------------------------------------------------------------------------------------

type Sizes = Log<(DeviceSize, Option<String>)>;

fn preview_control(clicks: Signal<u32>) -> gui::Element {
    gui::div()
        .named("preview-page-origin")
        .position(Position::Relative)
        .child(
            gui::div()
                .position(Position::Absolute)
                .left(120.0)
                .top(20.0)
                .size(40.0)
                .role(gui::Role::Button)
                .aria_label("Preview action")
                .on_click(move |_| clicks.update(|n| *n = n.saturating_add(1))),
        )
        .into_element()
}

fn click_scaled_control(s: &mut gui::Scenario, scale: f32) {
    assert!(scale > 0.0 && scale < 1.0, "a reduced preview");
    click_at(s, "preview-page-origin", 140.0 * scale, 40.0 * scale);
}

#[test]
fn scaled_preview_control_in_device_switcher_takes_a_click_when_enabled() {
    let clicks = Signal::new(0);
    let screen = chatcn::computer_use::Screen::new(move || preview_control(clicks));
    let (mut s, disabled) = rig(640, 600, false, move |disabled| {
        let screen = screen.clone();
        device_switcher(move || {
            DeviceSwitcherProps::default()
                .screen_slot(screen.clone())
                .disabled(disabled.get())
        })
        .default_size(DeviceSize::new(1280.0, 640.0))
    });
    let scale = bounds(&s, "device-switcher-page").expect("preview bounds").width / 1280.0;
    click_scaled_control(&mut s, scale);
    assert_eq!(clicks.get_untracked(), 1);
    assert!(hears(&mut s, "Button", "Preview action"));
    act(&mut s, || disabled.set(true));
    click_scaled_control(&mut s, scale);
    assert_eq!(clicks.get_untracked(), 1);
    assert!(!hears(&mut s, "Button", "Preview action"));
}

fn switcher(log: Sizes, size: DeviceSize) -> DeviceSwitcher {
    device_switcher(
        DeviceSwitcherProps::default()
            .height(560.0)
            .on_size_change(move |s, p| log.borrow_mut().push((s, p))),
    )
    .default_size(size)
}

#[test]
fn device_switcher_presets_and_rotate_tell_the_size_and_preset() {
    let sizes: Sizes = Rc::default();
    let log = sizes.clone();
    let mut s = mount_sized(1000, 700, move || switcher(log, DeviceSize::new(390.0, 844.0)));
    assert!(hears(&mut s, "RadioButton", "Phone, 390 by 844"));
    click(&mut s, "device-switcher-rotate");
    assert_eq!(
        sizes.borrow().last().cloned(),
        Some((DeviceSize::new(844.0, 390.0), Some("phone".to_owned())))
    );
    click_nth(&mut s, "device-switcher-preset", 2);
    assert_eq!(
        sizes.borrow().last().cloned(),
        Some((DeviceSize::new(1180.0, 820.0), Some("tablet".to_owned()))),
        "a turned device stays turned"
    );
    assert!(said(&mut s).iter().any(|w| w == "1180 by 820, lg"));
}

#[test]
fn device_switcher_handle_keys_step_and_reach_the_ends() {
    let sizes: Sizes = Rc::default();
    let log = sizes.clone();
    let mut s = mount_sized(1000, 700, move || switcher(log, DeviceSize::new(390.0, 844.0)));
    click_nth(&mut s, "device-switcher-handle", 1);
    press(&mut s, NamedKey::ArrowRight);
    press_with(&mut s, NamedKey::ArrowRight, Modifiers::default().shift(true));
    press(&mut s, NamedKey::Home);
    press(&mut s, NamedKey::End);
    let widths: Vec<f32> = sizes.borrow().iter().map(|(s, _)| s.width).collect();
    assert_eq!(widths, [400.0, 500.0, 320.0, 1920.0]);
    click_nth(&mut s, "device-switcher-handle", 0);
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(
        sizes.borrow().last().map(|(s, _)| s.width),
        Some(1910.0),
        "toward the centre narrows from the left"
    );
    assert!(said(&mut s).iter().any(|w| w == "1910 by 844, 2xl"));
}

#[test]
fn device_switcher_a_handle_drag_resizes_from_the_centre_past_the_slop() {
    let sizes: Sizes = Rc::default();
    let log = sizes.clone();
    let mut s = mount_sized(1000, 700, move || switcher(log, DeviceSize::new(390.0, 844.0)));
    let pct: f32 = text_in(&s, "device-switcher-scale")
        .and_then(|t| t.trim_end_matches('%').trim().parse().ok())
        .expect("a scale");
    let b = nth(&s, "device-switcher-handle", 1);
    let from = (b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.drag(from, (from.0 + 1.0, from.1));
    s.settle().expect("settled");
    assert!(sizes.borrow().is_empty(), "inside the slop nothing resizes");
    s.drag(from, (from.0 + 40.0, from.1));
    s.settle().expect("settled");
    let want = (390.0 + 2.0 * 40.0 / (pct / 100.0)).round();
    assert_eq!(sizes.borrow().last().map(|(s, _)| s.width), Some(want));
    assert!(said(&mut s).iter().any(|w| w.starts_with(&format!("{want} by 844"))));
}

#[test]
fn device_switcher_ruler_jumps_to_a_breakpoint_and_fields_step() {
    let sizes: Sizes = Rc::default();
    let log = sizes.clone();
    let mut s = mount_sized(1000, 700, move || switcher(log, DeviceSize::new(390.0, 844.0)));
    assert!(hears(&mut s, "Button", "md, 768 px"));
    click(&mut s, "device-switcher-mark");
    assert_eq!(sizes.borrow().last().map(|(s, _)| s.width), Some(640.0));
    assert!(shows(&s, "sm"));
    click(&mut s, "number-field-input");
    press_with(&mut s, NamedKey::ArrowUp, Modifiers::default().shift(true));
    assert_eq!(sizes.borrow().last().map(|(s, _)| s.width), Some(650.0));
}

#[test]
fn device_switcher_a_width_typed_then_clicked_away_commits_and_follows_again() {
    let sizes: Sizes = Rc::default();
    let log = sizes.clone();
    let mut s = mount_sized(1000, 700, move || switcher(log, DeviceSize::new(390.0, 844.0)));
    click(&mut s, "number-field-input");
    press(&mut s, NamedKey::End);
    type_text(&mut s, "0");
    click(&mut s, "device-switcher-rotate");
    let widths: Vec<f32> = sizes.borrow().iter().map(|(s, _)| s.width).collect();
    assert_eq!(
        widths.len(),
        2,
        "leaving the field commits it, then the rotate: {widths:?}"
    );
    let now = sizes.borrow().last().map(|(s, _)| s.width).expect("told");
    assert_eq!(
        field_text(&s, "number-field-input"),
        Some(format_number(f64::from(now))),
        "the field shows the size after the rotate"
    );
}

#[test]
fn device_switcher_changes_nothing_while_disabled_and_says_when_empty() {
    let sizes: Sizes = Rc::default();
    let log = sizes.clone();
    let mut s = mount_sized(1000, 700, move || {
        device_switcher(
            DeviceSwitcherProps::default()
                .disabled(true)
                .on_size_change(move |s, p| log.borrow_mut().push((s, p))),
        )
        .default_size(DeviceSize::new(390.0, 844.0))
    });
    click(&mut s, "device-switcher-rotate");
    click(&mut s, "device-switcher-preset");
    click_nth(&mut s, "device-switcher-handle", 1);
    press(&mut s, NamedKey::End);
    assert!(sizes.borrow().is_empty());
    assert!(shows(&s, "Nothing to preview yet. The first build shows here."));
}

#[test]
fn device_switcher_matches_breakpoints_and_presets() {
    let b = Breakpoint::defaults();
    assert_eq!(active_breakpoint(&b, 912.0).map(|x| x.name.as_str()), Some("md"));
    let p = DevicePreset::defaults();
    assert_eq!(
        matching_preset(&p, DeviceSize::new(1180.0, 820.0)).map(|x| x.id.as_str()),
        Some("tablet")
    );
    assert!(fit_scale(DeviceSize::new(1440.0, 900.0), (0.0, 560.0)) < 1.0);
}
