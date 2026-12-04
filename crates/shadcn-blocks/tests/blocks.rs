use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use gui::events::NamedKey;
use gui::{Scenario, ScenarioError, Signal};
use shadcn_blocks::{Task, TaskPriority, TaskStatus, datatable_drag_and_drop_04, features_section_22};

#[test]
fn features_call_each_host_action() -> Result<(), ScenarioError> {
    let action = Rc::new(Cell::new(""));
    let fired = Rc::clone(&action);
    let mut scene = Scenario::measuring(
        move || {
            gui::component::once::component(move || {
                shadcn::install(shadcn::Theme::default(), shadcn::VEGA);
                let start = Rc::clone(&fired);
                features_section_22(move || start.set("start"), move || fired.set("pricing"))
            })
        },
        960,
        760,
        1.0,
    )?;
    scene.settle()?;
    scene.click_text("Get started free")?;
    assert_eq!(action.get(), "start");
    scene.click_text("View pricing")?;
    assert_eq!(action.get(), "pricing");
    Ok(())
}

fn task(id: u64, title: &str, priority: TaskPriority, status: TaskStatus) -> Task {
    Task {
        id,
        title: title.to_owned(),
        assignee: if id == 1 { "Ava" } else { "Ben" }.to_owned(),
        priority,
        status,
        due: None,
        effort: 2,
    }
}

#[test]
fn board_reorders_moves_filters_and_resets() -> Result<(), ScenarioError> {
    use TaskPriority::{High, Normal, Urgent};
    use TaskStatus::{Done, InProgress, ToDo};

    let initial = vec![
        task(1, "Checkout redesign", Urgent, ToDo),
        Task {
            due: Some(jiff::civil::date(2026, 10, 9)),
            ..task(2, "Invite emails", Normal, ToDo)
        },
        task(3, "Provider setup", High, InProgress),
    ];
    let fixture = initial.clone();
    let signal = Rc::new(OnceCell::new());
    let mounted = Rc::clone(&signal);
    let mut scene = Scenario::measuring(
        move || {
            gui::component::once::component(move || {
                shadcn::install(shadcn::Theme::default(), shadcn::VEGA);
                let tasks = Signal::new(fixture);
                let _existing = mounted.get_or_init(|| tasks);
                datatable_drag_and_drop_04(tasks, Signal::new(jiff::civil::date(2026, 10, 11)))
            })
        },
        960,
        760,
        1.0,
    )?;
    scene.settle()?;
    scene.locate("Oct 9 · Overdue")?;
    let tasks = signal
        .get()
        .copied()
        .ok_or_else(|| ScenarioError::TextNotFound("task model".into()))?;
    let from = first_handle(&scene)?;
    let (_, to) = scene.locate("Invite emails")?;
    scene.drag(from, (from.0, to));
    scene.settle()?;
    assert_eq!(
        scene.read(|| tasks.with(|items| items.first().map(|task| task.id))),
        Some(2)
    );

    let (_, done) = scene.locate("Done")?;
    let from = first_handle(&scene)?;
    scene.drag(from, (from.0, done));
    scene.settle()?;
    assert_eq!(
        scene.read(|| tasks.with(|items| items.iter().find(|task| task.id == 2).map(|task| task.status))),
        Some(Done),
    );
    scene.locate("1 of 3 tasks done · 0 overdue")?;
    scene.locate("Oct 9")?;
    assert!(scene.locate("Oct 9 · Overdue").is_err());

    scene.click_text("P0")?;
    scene.settle()?;
    scene.locate("Checkout redesign")?;
    assert!(scene.locate("Provider setup").is_err());
    scene.click_text("Reset board")?;
    scene.settle()?;
    assert_eq!(scene.read(|| tasks.get()), initial);
    scene.locate("Provider setup")?;

    scene.click_text("Everyone")?;
    scene.settle()?;
    let (x, y) = first_named(&scene, "dropdown-menu-checkbox-item")?;
    scene.click(x, y);
    scene.settle()?;
    assert!(scene.locate("Invite emails").is_err());
    scene.press(NamedKey::Escape, Default::default());
    scene.click_text("Reset board")?;
    scene.settle()?;

    let handle = first_handle(&scene)?;
    scene.click(handle.0, handle.1);
    scene.press(NamedKey::ArrowDown, Default::default());
    scene.settle()?;
    assert_eq!(
        scene.read(|| tasks.with(|items| items.first().map(|task| task.id))),
        Some(2)
    );

    scene.click_text("Sort: Manual")?;
    scene.settle()?;
    scene.click_text("By priority")?;
    scene.settle()?;
    assert!(scene.locate("Checkout redesign")?.1 < scene.locate("Invite emails")?.1);

    let action = first_named(&scene, "release-task-actions")?;
    scene.click(action.0, action.1);
    scene.settle()?;
    scene.click_text("Move to In progress")?;
    scene.settle()?;
    assert_eq!(
        scene.read(|| tasks.with(|items| items.iter().find(|task| task.id == 1).map(|task| task.status))),
        Some(InProgress),
    );
    Ok(())
}

fn first_handle(scene: &Scenario) -> Result<(f32, f32), ScenarioError> {
    first_named(scene, "release-drag-handle")
}

fn first_named(scene: &Scenario, name: &'static str) -> Result<(f32, f32), ScenarioError> {
    scene
        .last()
        .nodes
        .iter()
        .filter(|node| node.name == Some(name))
        .map(|node| node.bounds(gui::inspect::OUTSIDE))
        .min_by(|a, b| a.y.total_cmp(&b.y))
        .map(|bounds| (bounds.x + bounds.width * 0.5, bounds.y + bounds.height * 0.5))
        .ok_or_else(|| ScenarioError::TextNotFound(name.into()))
}
