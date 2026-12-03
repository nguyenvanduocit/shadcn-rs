//! A scheme switch on an already mounted page of base components.

use gui::component::once;
use gui::prelude::*;
use gui::{Scenario, column};
use shadcn::theme::{ColorRole, Scheme, ThemeHandle};
use shadcn::{BadgeVariant, ButtonSize, ButtonVariant, Orientation};

fn page() -> gui::Element {
    once::component(|| {
        column(|lay| {
            lay.hug(shadcn::button(ButtonVariant::Default, ButtonSize::Default).child("Save"));
            lay.hug(shadcn::badge(BadgeVariant::Secondary).child("Draft"));
            lay.hug(shadcn::separator(Orientation::Horizontal));
            lay.hug(shadcn::kbd().child("K"));
            lay.hug(shadcn::progress(40.0));
        })
    })
    .into_element()
}

#[test]
fn a_card_installs_each_filled_section_on_its_own_root() {
    let mut s = Scenario::measuring(
        || {
            shadcn::questionnaire(vec![shadcn::QuestionnaireItem::new("task", &["a"])])
                .compose(|root, form| {
                    root.child(form.card(|card| {
                        card.section(|section| {
                            section.fill(gui::div().named("plain-section"), |parts| {
                                parts.header(|header| header.title("Task"))
                            })
                        })
                        .section(|section| {
                            form.item("task").card_section(section, |parts, _| {
                                parts.content(|body| body.content_child("First question"))
                            })
                        })
                    }))
                })
                .into_element()
        },
        320,
        180,
        1.0,
    )
    .expect("card scenario");
    s.settle().expect("mounted");
    let nodes = &s.last().nodes;
    let parent_name = |name| {
        nodes
            .iter()
            .find(|n| n.name == Some(name))
            .and_then(|n| n.parent)
            .and_then(|index| nodes.get(index))
            .and_then(|parent| parent.name)
    };
    assert_eq!(parent_name("plain-section"), Some("card"));
    assert_eq!(parent_name("card-header"), Some("plain-section"));
    assert_eq!(parent_name("questionnaire-item"), Some("card"));
    assert_eq!(parent_name("card-content"), Some("questionnaire-item"));
}

#[test]
fn a_button_group_hugs_its_compound_input_and_both_labels() {
    let field = gui::TextField::new("");
    let mut s = Scenario::measuring(
        move || {
            gui::div()
                .display(Display::Grid)
                .max_width(384.0)
                .child(shadcn::button_group_with(Orientation::Horizontal, |group| {
                    group.text(|part| part.line_height(LineHeight::Relative(1.0)).child("https://"));
                    group.child(
                        shadcn::input_group(shadcn::input_group_input(&field)).addon(
                            shadcn::input_group_addon(shadcn::InputGroupAlign::InlineEnd)
                                .child(gui::icon(gui::Icon::Link2)),
                        ),
                    );
                    group.text(|part| part.named("domain-suffix").child(".com"));
                }))
                .into_element()
        },
        384,
        80,
        1.0,
    )
    .expect("button group scenario");
    s.settle().expect("mounted");
    let box_of = |name| {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some(name))
            .expect("group")
            .bounds(gui::inspect::OUTSIDE)
    };
    let group = box_of("button-group");
    let input = box_of("input-group");
    let suffix = box_of("domain-suffix");
    assert!((suffix.x - input.right()).abs() <= 1.0);
    assert!((group.width - 332.0).abs() <= 1.0, "group {group:?}, input {input:?}");
    assert!(
        (suffix.right() - group.right()).abs() <= 1.0,
        "group {group:?}, input {input:?}, suffix {suffix:?}"
    );
}

#[test]
fn a_link_in_an_empty_description_keeps_its_click_handler() {
    let clicked = gui::Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            shadcn::empty(|empty| {
                empty.content(|content| {
                    content
                        .description_with_link("Need help? ", gui::span("Contact").on_click(move |_| clicked.set(true)))
                })
            })
            .into_element()
        },
        320,
        180,
        1.0,
    )
    .expect("empty scenario");
    s.settle().expect("mounted");
    s.click_text("Contact").expect("link handles click");
    assert!(clicked.get_untracked());
}

#[test]
fn an_avatar_publishes_a_new_decoded_picture_and_retires_its_fallback() {
    use primitives::avatar::ImageLoad;
    let load = gui::Signal::new(ImageLoad::Pending);
    let mut s = Scenario::measuring(
        move || {
            shadcn::avatar(|parts| {
                parts.image_with(move || load.get(), |_| {}, |image| image);
                parts.fallback("AB");
            })
            .into_element()
        },
        80,
        80,
        1.0,
    )
    .expect("avatar scenario");
    s.settle().expect("mounted");
    assert!(s.locate("AB").is_ok());
    let source = gui::ImageSource::from_rgba(1, 1, &[255; 4]).expect("one pixel");
    s.act("decoded", || load.set(ImageLoad::Ready(source)));
    s.settle().expect("updated");
    assert!(s.last().nodes.iter().any(|n| n.name == Some("avatar-image")));
    assert!(s.locate("AB").is_err());
}

fn assert_badge_color(s: &Scenario, theme: ThemeHandle) {
    let badge = s
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some("badge"))
        .and_then(|node| node.look.background);
    assert_eq!(badge, Some(theme.color(ColorRole::Secondary)));
}

fn switch() -> Result<(u64, u64, u64), gui::ScenarioError> {
    let theme = shadcn::use_theme();
    let mut s = Scenario::measuring(page, 320, 240, 1.0)?;
    s.settle()?;
    assert_badge_color(&s, theme);
    let before = gui::component::stats();
    s.act("dark scheme", || theme.update(|t| t.scheme = Scheme::Dark));
    let frame = s.frame("dark scheme")?;
    let after = gui::component::stats();
    assert!(frame.setups.is_empty());
    assert_eq!((after.setups, after.unmounts), (before.setups, before.unmounts));
    assert_badge_color(&s, theme);
    Ok((
        after.setups.abs_diff(before.setups),
        after.unmounts.abs_diff(before.unmounts),
        frame.bindings,
    ))
}

#[test]
fn mounted_base_controls_follow_the_scheme() {
    switch().expect("scheme switch");
}

#[test]
#[ignore = "score.py --measure"]
#[expect(clippy::print_stdout, reason = "score reads the measured frame")]
fn scheme_switch_measure() {
    let (setups, unmounts, bindings) = switch().expect("scheme switch");
    println!("BASE-MEASURE scheme-switch: setups {setups} unmounts {unmounts} bindings {bindings}");
}

#[test]
fn a_nested_override_builds_the_badge_and_progress_under_its_providers() {
    let dark = gui::Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            shadcn::with_theme(
                move |theme| theme.scheme = if dark.get() { Scheme::Dark } else { Scheme::Light },
                move || {
                    shadcn::with_design(
                        move |design| design.parts.progress.height = if dark.get() { 13.0 } else { 7.0 },
                        || {
                            gui::column(|lay| {
                                lay.hug(shadcn::badge(BadgeVariant::Secondary).child("Draft"));
                                lay.hug(shadcn::progress(50.0));
                            })
                        },
                    )
                },
            )
            .into_element()
        },
        240,
        120,
        1.0,
    )
    .expect("override scenario");
    for (scheme, height) in [(Scheme::Dark, 13.0), (Scheme::Light, 7.0)] {
        s.act("set override", || dark.set(scheme == Scheme::Dark));
        s.settle().expect("settled");
        let theme = shadcn::Theme::default();
        let palette = if scheme == Scheme::Dark {
            theme.colors.dark
        } else {
            theme.colors.light
        };
        let node = |name| s.last().nodes.iter().find(|n| n.name == Some(name)).expect("mounted");
        assert_eq!(node("badge").look.background, Some(palette.painted().secondary));
        assert_eq!(node("progress").bounds(gui::inspect::OUTSIDE).height, height);
    }
}

#[test]
fn changing_a_buttons_variant_keeps_the_focused_node() {
    use gui::events::{Modifiers, NamedKey};
    let selected = gui::Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            once::component(move || {
                shadcn::button(
                    move || {
                        if selected.get() {
                            ButtonVariant::Default
                        } else {
                            ButtonVariant::Outline
                        }
                    },
                    ButtonSize::Xs,
                )
                .child("Count")
            })
            .into_element()
        },
        200,
        100,
        1.0,
    )
    .expect("grid button");
    s.settle().expect("mounted");
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle().expect("focused");
    let focused = s.read(gui::focus::focused);
    assert!(focused.is_some());
    let button = |s: &Scenario| {
        let n = s
            .last()
            .nodes
            .iter()
            .find(|n| n.name == Some("button"))
            .expect("button");
        (n.id, n.look.background)
    };
    let (id, fill) = button(&s);
    let before = gui::component::stats();
    s.act("select", || selected.set(true));
    s.settle().expect("selected");
    let (next_id, next_fill) = button(&s);
    assert_eq!(next_id, id);
    assert_ne!(next_fill, fill);
    assert_eq!(s.read(gui::focus::focused), focused);
    let after = gui::component::stats();
    assert_eq!((after.setups, after.unmounts), (before.setups, before.unmounts));
}

#[test]
fn disposing_a_provider_drops_late_writes_and_reads_the_defaults() {
    let default_theme = shadcn::use_theme().get();
    let default_design = shadcn::use_design().get();
    let owner = gui::Scope::new();
    let (theme, design) = owner.run(|| shadcn::install(shadcn::Theme::default(), shadcn::VEGA));
    theme.update(|_| owner.dispose());
    theme.update(|_| panic!("late theme edit"));
    design.update(|_| panic!("late design edit"));
    theme.set(shadcn::Theme::default().scheme(Scheme::Dark));
    let mut changed = shadcn::VEGA;
    changed.parts.progress.height = 42.0;
    design.set(changed);
    assert_eq!(theme.get(), default_theme);
    assert_eq!(design.get(), default_design);
}
