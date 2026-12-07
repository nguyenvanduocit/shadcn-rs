//! Planning elements, as a user meets them: tasks, todo lists, plans, subagents, handoffs, queued messages, the
//! context meter, agent cards and workflows.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]

use crate::support;

use std::cell::{Cell, OnceCell};
use std::rc::Rc;
use std::time::Duration;

use chatcn::planning::*;
use gui::component::once;
use gui::prelude::*;
use gui::{NamedKey, Signal};
use support::*;

/// `make(signal)` mounted in a `width`×`height` window, with the signal of `initial` the test drives (the first
/// instance's: a cold rebuild runs the closure again).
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
            gui::div().width(560.0).child(make(v))
        })
    });
    let v = *keep.get().expect("mounted");
    (s, v)
}

/// The boxes of every node named `name`, in tree order.
fn every(s: &gui::Scenario, name: &str) -> Vec<gui::Bounds> {
    s.last()
        .nodes
        .iter()
        .filter(|n| n.name == Some(name))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect()
}

// --- task -------------------------------------------------------------------------------------------------------

#[test]
fn task_running_counts_seconds_then_shows_its_duration_and_draws_its_check() {
    let (mut s, status) = rig(640, 200, TaskStatus::InProgress, |st| {
        task(move || {
            TaskProps::new("Run the test suite", st.get())
                .active_title(Some("Running the test suite".to_owned()))
                .detail(Some("pnpm test".to_owned()))
        })
    });
    assert!(shows(&s, "Running the test suite"), "the active title while it runs");
    assert!(has(&s, "task-status-spinner"));
    assert_eq!(text_in(&s, "task-meta").as_deref(), Some("0 s"));
    step(&mut s, 999);
    assert_eq!(text_in(&s, "task-meta").as_deref(), Some("0 s"), "not a second yet");
    step(&mut s, 1_500);
    assert_eq!(text_in(&s, "task-meta").as_deref(), Some("2 s"));
    act(&mut s, || status.set(TaskStatus::Done));
    assert!(shows(&s, "Run the test suite"), "the imperative title once done");
    assert_eq!(
        text_in(&s, "task-meta").as_deref(),
        Some("2.4 s"),
        "the measured duration"
    );
    assert!(has(&s, "task-status-done"));
    assert!(has(&s, "task-status-draw"), "finishing on screen draws the check");
}

#[test]
fn task_that_mounts_done_stays_still() {
    let mut s = mount(|| {
        task(TaskProps::new("Install dependencies", TaskStatus::Done).duration(Some(Duration::from_millis(8_400))))
    });
    assert!(has(&s, "task-status-done"));
    assert!(
        !has(&s, "task-status-draw"),
        "no check animation for a task already done"
    );
    assert_eq!(text_in(&s, "task-meta").as_deref(), Some("8.4 s"));
    let row = heard(&mut s)
        .into_iter()
        .find(|h| h.label.as_deref().is_some_and(|l| l.starts_with("Done: ")));
    assert!(row.is_some(), "the status is spoken before the title");
}

#[test]
fn task_failed_opens_its_details_and_says_failed_in_words() {
    let mut s = mount(|| {
        task(TaskProps::new("Build the docs", TaskStatus::Failed).detail(Some("pnpm build".to_owned())))
            .details(gui::text("Type error in app/runs/page.tsx."))
    });
    assert!(has(&s, "task-details"), "a failure opens itself");
    assert_eq!(
        text_in(&s, "task-meta").as_deref(),
        Some("Failed"),
        "never colour alone"
    );
    let b = with_role(&mut s, "Button")
        .into_iter()
        .next()
        .expect("the row is a button");
    assert_eq!(b.expanded, Some(true));
    assert_eq!(b.label.as_deref(), Some("Failed: Build the docs, pnpm build"));
    click(&mut s, "task-row");
    step(&mut s, 300);
    assert!(!has(&s, "task-details"), "a press folds it");
}

#[test]
fn task_with_details_toggles_from_the_keyboard() {
    let mut s = mount(|| {
        task(TaskProps::new("Run the migrations", TaskStatus::Done)).details(gui::text("Applied 2 migrations."))
    });
    assert!(!has(&s, "task-details"), "a done task starts folded");
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "task-details"), "Enter opens it");
    press(&mut s, NamedKey::Space);
    step(&mut s, 300);
    assert!(!has(&s, "task-details"), "Space folds it");
}

#[test]
fn task_without_details_is_not_a_button() {
    let mut s = mount(|| task(TaskProps::new("Post the release notes", TaskStatus::Pending)));
    assert!(with_role(&mut s, "Button").is_empty());
    assert!(has(&s, "task-status-pending"));
    assert_eq!(
        text_in(&s, "task-meta").as_deref(),
        Some(""),
        "pending shows nothing on the right"
    );
}

#[test]
fn task_status_changes_keep_the_row_footprint() {
    let (mut s, status) = rig(640, 200, TaskStatus::Pending, |st| {
        task(move || TaskProps::new("Deploy", st.get()).detail(Some("vercel deploy".to_owned())))
    });
    let before = bounds(&s, "task-row").expect("a row");
    for st in TaskStatus::ALL {
        act(&mut s, || status.set(st));
        let now = bounds(&s, "task-row").expect("a row");
        assert_eq!((now.width, now.height), (before.width, before.height), "{st:?}");
    }
}

// --- todo list --------------------------------------------------------------------------------------------------

fn todos(done: usize) -> Vec<TodoItem> {
    ["Read the layout", "Add the skeleton", "Run the tests"]
        .iter()
        .enumerate()
        .map(|(at, t)| {
            let status = match at.cmp(&done) {
                std::cmp::Ordering::Less => TaskStatus::Done,
                std::cmp::Ordering::Equal => TaskStatus::InProgress,
                std::cmp::Ordering::Greater => TaskStatus::Pending,
            };
            TodoItem::new(format!("t{at}"), *t, status).active_title(Some(format!("Doing: {t}")))
        })
        .collect()
}

#[test]
fn todo_list_counts_in_place_and_speaks_one_sentence_per_change() {
    let (mut s, done) = rig(640, 400, 1_usize, |d| {
        todo_list(move || TodoListProps::new(todos(d.get())))
    });
    assert_eq!(text_in(&s, "todo-list-count").as_deref(), Some("1 of 3"));
    assert_eq!(count(&s, "todo-item"), 3);
    assert!(!has(&s, "task-status-draw"), "a list that mounts finished stays still");
    let items = with_role(&mut s, "ListItem");
    assert_eq!(
        items.first().and_then(|h| h.label.clone()).as_deref(),
        Some("Done: Read the layout")
    );
    act(&mut s, || done.set(2));
    assert_eq!(text_in(&s, "todo-list-count").as_deref(), Some("2 of 3"));
    assert_eq!(
        count(&s, "task-status-draw"),
        1,
        "only the todo that just finished draws its check"
    );
    let said = with_role(&mut s, "Status").into_iter().find_map(|h| h.label);
    assert_eq!(said.as_deref(), Some("Done: Add the skeleton. 2 of 3 done."));
    act(&mut s, || done.set(3));
    assert!(shows(&s, "All done"), "the title once every todo settled");
}

#[test]
fn todo_list_folded_says_what_is_happening_now() {
    let mut s = mount(|| todo_list(TodoListProps::new(todos(1)).collapsible(true)).default_open(false));
    assert!(!has(&s, "todo-item"), "folded");
    assert_eq!(
        text_in(&s, "todo-list-title").as_deref(),
        Some("Doing: Add the skeleton")
    );
    assert!(has(&s, "todo-list-rail"), "the rail stays");
    let b = with_role(&mut s, "Button")
        .into_iter()
        .next()
        .expect("the header folds");
    assert_eq!(b.expanded, Some(false));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(count(&s, "todo-item"), 3, "Enter unfolds it");
    assert_eq!(text_in(&s, "todo-list-title").as_deref(), Some("Todos"));
}

#[test]
fn todo_list_empty_and_loading_have_their_looks() {
    let s = mount(|| todo_list(TodoListProps::default()));
    assert!(has(&s, "todo-list-empty"));
    assert!(!has(&s, "todo-list-count"), "no count without todos");
    let s = mount(|| todo_list(TodoListProps::default().loading(true)));
    assert!(has(&s, "todo-list-loading"));
    assert!(!has(&s, "todo-list-empty"));
}

#[test]
fn todo_list_failed_todo_retries_once_per_press() {
    let tries: Rc<Cell<u32>> = Rc::default();
    let t = tries.clone();
    let mut s = mount(move || {
        todo_list(
            TodoListProps::new(vec![
                TodoItem::new("x", "Deploy", TaskStatus::Failed).detail(Some("Build failed.".to_owned())),
            ])
            .on_retry(move |id| {
                assert_eq!(id, "x");
                t.set(t.get().saturating_add(1));
            }),
        )
    });
    assert!(shows(&s, "Build failed."));
    click(&mut s, "todo-retry");
    assert_eq!(tries.get(), 1);
}

#[test]
fn todo_list_reads_todo_write_from_a_stream() {
    let input = serde_json::json!({ "todos": [
        { "content": "Read", "activeForm": "Reading", "status": "completed" },
        { "content": "Edit", "activeForm": "Editing", "status": "in_progress" },
    ]});
    let s = mount(move || todo_list(TodoListProps::new(TodoItem::from_todo_write(&input))));
    assert!(shows(&s, "Editing"));
    assert_eq!(text_in(&s, "todo-list-count").as_deref(), Some("1 of 2"));
}

// --- plan -------------------------------------------------------------------------------------------------------

fn plan_steps(n: usize) -> Vec<PlanStep> {
    (1..=n)
        .map(|i| PlanStep::new(format!("s{i}"), format!("Step {i}")))
        .collect()
}

/// A plan awaiting approval whose answers land in the cells the test holds.
#[derive(Clone, Default)]
struct Answers {
    approved: Rc<Cell<u32>>,
    rejected: Rc<OnceCell<Option<String>>>,
    saved: Rc<OnceCell<Vec<PlanStep>>>,
}

impl Answers {
    fn props(&self, steps: Vec<PlanStep>) -> PlanProps {
        let (a, r, s) = (self.approved.clone(), self.rejected.clone(), self.saved.clone());
        PlanProps::new("Paginate the runs list", steps, PlanState::AwaitingApproval)
            .on_approve(move |_| a.set(a.get().saturating_add(1)))
            .on_reject(move |n| assert!(r.set(n).is_ok(), "rejected once"))
            .on_steps_change(move |steps| assert!(s.set(steps).is_ok(), "saved once"))
    }
}

#[test]
fn plan_awaiting_approval_approves_once_and_says_so_politely() {
    let answers = Answers::default();
    let a = answers.clone();
    let mut s = mount_sized(640, 480, move || plan(a.props(plan_steps(3))));
    assert_eq!(text_in(&s, "plan-state").as_deref(), Some("Awaiting approval"));
    assert_eq!(count(&s, "plan-step-number"), 3, "numbered while it waits");
    let region = with_role(&mut s, "Region")
        .into_iter()
        .next()
        .expect("a labelled region");
    assert_eq!(region.label.as_deref(), Some("Plan: Paginate the runs list"));
    click(&mut s, "plan-approve");
    assert_eq!(answers.approved.get(), 1);
}

#[test]
fn plan_calls_the_handler_its_props_hold_now_not_the_first_one() {
    let calls: Rc<Cell<(u32, u32)>> = Rc::default();
    let k = calls.clone();
    let (mut s, which) = rig(640, 480, 0_u8, move |w| {
        let k = k.clone();
        plan(move || {
            let k = k.clone();
            let second = w.get() == 1;
            PlanProps::new("Plan", plan_steps(1), PlanState::AwaitingApproval).on_approve(move |_| {
                let (a, b) = k.get();
                k.set(if second { (a, b + 1) } else { (a + 1, b) });
            })
        })
    });
    act(&mut s, || which.set(1));
    click(&mut s, "plan-approve");
    assert_eq!(calls.get(), (0, 1), "the replaced handler is the one called");
}

#[test]
fn plan_reject_asks_for_a_note_and_escape_leaves_it() {
    let answers = Answers::default();
    let a = answers.clone();
    let mut s = mount_sized(640, 480, move || plan(a.props(plan_steps(2))));
    click(&mut s, "plan-reject");
    assert!(has(&s, "plan-reject-note"), "Reject opens a note for the agent");
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "plan-reject-note"), "Escape leaves the note");
    assert!(answers.rejected.get().is_none(), "nothing rejected");
    click(&mut s, "plan-reject");
    type_text(&mut s, "cache it instead");
    press(&mut s, NamedKey::Enter);
    assert_eq!(answers.rejected.get(), Some(&Some("cache it instead".to_owned())));
}

#[test]
fn plan_running_highlights_the_current_step_and_counts_steps() {
    let (mut s, current) = rig(640, 480, "s2".to_owned(), |cur| {
        plan(move || {
            PlanProps::new("Fix the waterfall", plan_steps(4), PlanState::Running).current_step_id(Some(cur.get()))
        })
    });
    assert_eq!(text_in(&s, "plan-state").as_deref(), Some("Step 2 of 4"));
    assert_eq!(count(&s, "task-status-done"), 1);
    assert_eq!(count(&s, "task-status-spinner"), 1);
    assert!(!has(&s, "plan-step-number"), "glyphs, not numbers, once it runs");
    act(&mut s, || current.set("s4".to_owned()));
    assert_eq!(text_in(&s, "plan-state").as_deref(), Some("Step 4 of 4"));
    assert_eq!(count(&s, "task-status-done"), 3);
    assert_eq!(
        count(&s, "task-status-draw"),
        2,
        "the two steps that finished on screen draw their checks"
    );
}

#[test]
fn plan_every_state_has_its_look() {
    for state in PlanState::ALL {
        let s = mount_sized(640, 480, move || plan(PlanProps::new("Plan", plan_steps(2), state)));
        assert!(has(&s, "plan-header"), "{state:?}");
        match state {
            PlanState::Drafting => assert!(has(&s, "plan-caret"), "the caret on the last step"),
            PlanState::AwaitingApproval => assert!(has(&s, "plan-approval")),
            PlanState::Approved => assert!(has(&s, "plan-approved")),
            PlanState::Running => assert_eq!(text_in(&s, "plan-state").as_deref(), Some("Step 1 of 2")),
            PlanState::Done => assert_eq!(text_in(&s, "plan-state").as_deref(), Some("2 of 2 done")),
            PlanState::Rejected => assert!(has(&s, "plan-rejected")),
        }
    }
}

#[test]
fn plan_editing_adds_removes_moves_and_saves_steps() {
    let answers = Answers::default();
    let a = answers.clone();
    let mut s = mount_sized(640, 600, move || plan(a.props(plan_steps(2))));
    click(&mut s, "plan-edit");
    assert_eq!(count(&s, "plan-step-input"), 2);
    // Focus is on the first step: Enter adds a step under it and moves there.
    press(&mut s, NamedKey::Enter);
    assert_eq!(count(&s, "plan-step-input"), 3, "Enter adds a step below");
    type_text(&mut s, "Step new");
    // Alt+ArrowDown moves it below Step 2, and the move is announced.
    s.press(NamedKey::ArrowDown, gui::Modifiers::default().alt(true));
    ok(s.settle());
    let said = with_role(&mut s, "Status").into_iter().find_map(|h| h.label);
    assert_eq!(said.as_deref(), Some("Moved step 2 to position 3 of 3"));
    // An empty step goes with Backspace.
    press(&mut s, NamedKey::Enter);
    assert_eq!(count(&s, "plan-step-input"), 4);
    press(&mut s, NamedKey::Backspace);
    assert_eq!(count(&s, "plan-step-input"), 3, "Backspace in an empty step removes it");
    s.press(NamedKey::Enter, gui::Modifiers::default().control(true));
    ok(s.settle());
    let saved: Vec<String> = answers
        .saved
        .get()
        .expect("saved")
        .iter()
        .map(|p| p.title.clone())
        .collect();
    assert_eq!(saved, ["Step 1", "Step 2", "Step new"]);
    assert!(!has(&s, "plan-editor"), "saving leaves edit mode");
}

#[test]
fn plan_escape_cancels_editing_and_handles_move_steps() {
    let answers = Answers::default();
    let a = answers.clone();
    let mut s = mount_sized(640, 600, move || plan(a.props(plan_steps(3))).default_editing(true));
    assert!(has(&s, "plan-editor"));
    let handle = bounds(&s, "plan-handle").expect("a handle");
    s.click(handle.x + handle.width / 2.0, handle.y + handle.height / 2.0);
    ok(s.settle());
    press(&mut s, NamedKey::End);
    let said = with_role(&mut s, "Status").into_iter().find_map(|h| h.label);
    assert_eq!(said.as_deref(), Some("Moved step 1 to position 3 of 3"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "plan-editor"), "Escape cancels");
    assert!(answers.saved.get().is_none(), "nothing saved");
}

#[test]
fn plan_from_a_streamed_tool_call_drafts_then_waits() {
    use chatcn::stream::script;
    let run = script()
        .assistant()
        .tool_call("propose_plan")
        .stream_input(serde_json::json!({ "title": "Fix", "steps": [{ "title": "Read" }, { "title": "Edit" }] }))
        .await_approval("plan")
        .output(serde_json::json!("ok"))
        .build();
    let slot: Rc<OnceCell<chatcn::ChatcnStream>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount(move || {
        once::component(move || {
            let stream = chatcn::ChatcnStream::play(run.clone());
            slot.get_or_init(|| stream);
            plan(move || PlanProps::from_tool(&stream.tool("call-1").unwrap_or_default()))
        })
    });
    step(&mut s, 200);
    assert_eq!(text_in(&s, "plan-state").as_deref(), Some("Drafting"));
    step(&mut s, 3_000);
    assert_eq!(text_in(&s, "plan-state").as_deref(), Some("Awaiting approval"));
    assert_eq!(count(&s, "plan-step"), 2);
    let stream = *keep.get().expect("mounted");
    act(&mut s, || {
        let _ = stream.resolve("plan", chatcn::contract::Decision::deny(Some("no".to_owned())));
    });
    assert!(shows(&s, "Rejected: no"));
}

// --- subagent ---------------------------------------------------------------------------------------------------

#[test]
fn subagent_hud_crossfades_in_place_and_settling_is_said_once() {
    let (mut s, state) = rig(640, 300, (SubagentStatus::Running, "Reading a.ts".to_owned()), |st| {
        subagent(move || {
            let (status, line) = st.get();
            SubagentProps::new("Explore agent", status)
                .activity(Some(line))
                .tool_count(Some(3))
                .summary(Some("Found the blocking await.".to_owned()))
        })
    });
    assert_eq!(text_in(&s, "subagent-hud").as_deref(), Some("Reading a.ts"));
    assert_eq!(text_in(&s, "subagent-meta").as_deref(), Some("3 tools · 0 s"));
    let before = bounds(&s, "subagent-row").expect("a row");
    act(&mut s, || {
        state.set((SubagentStatus::Running, "Reading b.ts".to_owned()))
    });
    assert!(texts(&s).contains(&"Reading b.ts".to_owned()), "the new line is in");
    step(&mut s, 300);
    assert_eq!(count(&s, "subagent-activity"), 1, "the old line is gone after its fade");
    let after = bounds(&s, "subagent-row").expect("a row");
    assert_eq!(
        (before.width, before.height),
        (after.width, after.height),
        "no layout shift"
    );
    let said = with_role(&mut s, "Status").into_iter().find_map(|h| h.label);
    assert_eq!(said.as_deref(), Some(""), "the HUD is not live");
    act(&mut s, || state.set((SubagentStatus::Done, String::new())));
    step(&mut s, 300);
    assert_eq!(
        text_in(&s, "subagent-hud").as_deref(),
        Some("Found the blocking await.")
    );
    let said = with_role(&mut s, "Status").into_iter().find_map(|h| h.label);
    assert_eq!(said.as_deref(), Some("Explore agent done"));
}

#[test]
fn subagent_failed_or_waiting_opens_its_trace_by_itself() {
    let retries: Rc<Cell<u32>> = Rc::default();
    let r = retries.clone();
    let mut s = mount(move || {
        subagent(
            SubagentProps::new("Lint agent", SubagentStatus::Failed)
                .error(Some("eslint exited with code 2".to_owned()))
                .on_retry(move || r.set(r.get().saturating_add(1))),
        )
    });
    assert!(has(&s, "subagent-trace"));
    assert_eq!(
        text_in(&s, "subagent-meta").as_deref(),
        Some("Failed"),
        "never colour alone"
    );
    click(&mut s, "subagent-retry");
    assert_eq!(retries.get(), 1);
    let s = mount(|| subagent(SubagentProps::new("Deploy agent", SubagentStatus::Waiting)));
    assert!(has(&s, "subagent-trace"), "waiting opens too");
    assert!(has(&s, "subagent-hand"));
}

#[test]
fn subagent_expands_from_the_keyboard_and_nests() {
    let mut s = mount_sized(640, 600, || {
        subagent(SubagentProps::new("Lead", SubagentStatus::Done).task(Some("Compare.".to_owned()))).child(subagent(
            SubagentProps::new("Child", SubagentStatus::Done).steps(vec![SubagentStep::new(
                "a",
                "Read",
                TaskStatus::Done,
            )]),
        ))
    });
    assert!(!has(&s, "subagent-trace"), "a done subagent starts folded");
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "subagent-task"));
    assert_eq!(count(&s, "subagent-row"), 2, "the nested subagent sits on the rail");
    let b = with_role(&mut s, "Button")
        .into_iter()
        .next()
        .expect("the row is a button");
    assert_eq!(b.expanded, Some(true));
}

#[test]
fn subagent_every_status_keeps_the_row_height() {
    for st in SubagentStatus::ALL {
        let s = mount(move || subagent(SubagentProps::new("Agent", st)));
        let row = bounds(&s, "subagent-row").expect("a row");
        assert!((row.height - 34.0).abs() < 0.5, "{st:?}: {}", row.height);
    }
}

// --- handoff ----------------------------------------------------------------------------------------------------

#[test]
fn handoff_reads_as_one_sentence_note() {
    let mut s = mount(|| {
        handoff(
            HandoffProps::new("Research agent", "Coding agent")
                .reason(Some("needs a code change".to_owned()))
                .context(Some("2 files".to_owned())),
        )
    });
    let note = with_role(&mut s, "Note").into_iter().next().expect("a note");
    assert_eq!(
        note.label.as_deref(),
        Some("Research agent handed off to Coding agent: needs a code change. 2 files")
    );
    assert!(shows(
        &s,
        "Research agent handed off to Coding agent: needs a code change"
    ));
    assert!(shows(&s, "2 files"));
}

#[test]
fn handoff_pending_says_handing_off_and_settles_in_place() {
    let (mut s, status) = rig(640, 200, HandoffStatus::Pending, |st| {
        handoff(move || HandoffProps::new("Coding agent", "Review agent").status(st.get()))
    });
    assert!(shows(&s, "Handing off to Review agent"));
    let before = bounds(&s, "handoff").expect("a handoff");
    act(&mut s, || status.set(HandoffStatus::Done));
    assert!(shows(&s, "Coding agent handed off to Review agent"));
    let after = bounds(&s, "handoff").expect("a handoff");
    assert_eq!(before.height, after.height);
}

// --- agent card -------------------------------------------------------------------------------------------------

fn coding_agent() -> AgentCardProps {
    AgentCardProps::new("coding agent")
        .description(Some("Plans and edits code.".to_owned()))
        .model(Some("claude-sonnet-5-5".to_owned()))
        .tools(
            [
                "read_file",
                "edit_file",
                "search_code",
                "run_command",
                "web_fetch",
                "git_diff",
            ]
            .map(str::to_owned)
            .to_vec(),
        )
        .status(AgentStatus::Running)
}

#[test]
fn agent_card_is_a_named_group_with_a_monogram_and_a_worded_status() {
    let mut s = mount(|| agent_card(coding_agent()));
    let group = with_role(&mut s, "Group")
        .into_iter()
        .find(|h| h.label.is_some())
        .expect("a group");
    assert_eq!(group.label.as_deref(), Some("coding agent"));
    assert_eq!(text_in(&s, "agent-monogram").as_deref(), Some("C"));
    assert_eq!(
        text_in(&s, "agent-status-label").as_deref(),
        Some("Running"),
        "a word beside the glyph"
    );
    assert!(has(&s, "agent-status-spinner"));
    assert_eq!(count(&s, "agent-tool"), 4, "four chips by default");
    let more = with_role(&mut s, "Button")
        .into_iter()
        .find_map(|h| h.label)
        .expect("the +2 button");
    assert_eq!(
        more, "Show 2 more tools: web_fetch, git_diff",
        "it names every hidden tool"
    );
    assert!(shows(&s, "+2"));
    assert_eq!(with_role(&mut s, "DescriptionList").len(), 1);
}

#[test]
fn agent_card_status_and_variant_change_in_place() {
    let (mut s, props) = rig(640, 400, coding_agent(), |p| agent_card(move || p.get()));
    act(&mut s, || props.update(|p| p.status = AgentStatus::Failed));
    assert_eq!(text_in(&s, "agent-status-label").as_deref(), Some("Failed"));
    act(&mut s, || props.update(|p| p.max_tools = 6));
    assert_eq!(count(&s, "agent-tool"), 6);
    assert!(!has(&s, "agent-tools-more"));
    act(&mut s, || props.update(|p| p.variant = AgentCardVariant::Row));
    assert!(has(&s, "agent-card-row"));
    assert!(!has(&s, "agent-card-body"));
}

// --- context meter ----------------------------------------------------------------------------------------------

fn window() -> ContextMeterProps {
    ContextMeterProps::new(200_000, ContextSegment::breakdown(3_100, 12_400, 61_000, 21_900))
        .model(Some("claude-sonnet-5-5".to_owned()))
}

#[test]
fn context_meter_names_what_it_shows_first_and_opens_a_breakdown() {
    let mut s = mount_sized(640, 480, || context_meter(window()));
    let trigger = with_role(&mut s, "Button")
        .into_iter()
        .find_map(|h| h.label)
        .expect("a trigger");
    assert_eq!(trigger, "49%, context window used: 98.4k of 200k tokens");
    assert_eq!(text_in(&s, "context-meter-label").as_deref(), Some("49%"));
    assert!(has(&s, "context-meter-ring"));
    assert!(!has(&s, "context-meter-breakdown"));
    click(&mut s, "context-meter");
    assert!(has(&s, "context-meter-breakdown"), "a click opens the breakdown");
    assert_eq!(with_role(&mut s, "DescriptionList").len(), 1);
    assert!(shows(&s, "61\u{2009}000"), "counts grouped by thin spaces");
    assert!(shows(&s, "Free"));
    assert!(shows(&s, "claude-sonnet-5-5"));
    assert!(!has(&s, "context-meter-warning"), "no warning under the line");
}

#[test]
fn context_meter_warns_past_its_line_and_compact_now_calls_the_handler_held_now() {
    let calls = Rc::new(Cell::new((0u32, 0u32)));
    let (first, second) = (calls.clone(), calls.clone());
    let (mut s, props) = rig(640, 480, window().used(Some(170_000)), move |p| {
        let first = first.clone();
        context_meter(move || {
            let first = first.clone();
            p.get()
                .on_compact(move || first.set((first.get().0 + 1, first.get().1)))
        })
    });
    assert_eq!(text_in(&s, "context-meter-label").as_deref(), Some("85%"));
    click(&mut s, "context-meter");
    assert!(has(&s, "context-meter-warning"), "past 80% the breakdown warns");
    // The caller swaps the handler while the meter is mounted: the new one answers.
    act(&mut s, || {
        props.update(|p| {
            let second = second.clone();
            p.on_compact = None;
            *p = p
                .clone()
                .on_compact(move || second.set((second.get().0, second.get().1 + 1)));
        });
    });
    click(&mut s, "context-meter-compact");
    assert_eq!(calls.get().0 + calls.get().1, 1, "one press, one call");
    act(&mut s, || props.update(|p| p.used = Some(196_000)));
    assert_eq!(text_in(&s, "context-meter-label").as_deref(), Some("98%"));
}

#[test]
fn context_meter_bar_fills_to_its_fraction_and_compaction_says_so() {
    let (mut s, props) = rig(640, 300, window().variant(ContextMeterVariant::Bar), |p| {
        context_meter(move || p.get())
    });
    step(&mut s, 400);
    assert_eq!(text_in(&s, "context-meter-label").as_deref(), Some("98.4k / 200k"));
    let track = bounds(&s, "context-meter-bar").expect("a bar");
    let fill = bounds(&s, "context-meter-fill").expect("a fill");
    assert!(
        (fill.width - track.width * 0.492).abs() < 1.0,
        "the fill is as wide as the fraction"
    );
    act(&mut s, || {
        props.update(|p| {
            p.used = Some(40_000);
            p.compacted = Some(Compacted::default().freed_tokens(Some(58_400)));
        });
    });
    step(&mut s, 400);
    let fill = bounds(&s, "context-meter-fill").expect("a fill");
    assert!((fill.width - track.width * 0.2).abs() < 1.0);
    assert!(has(&s, "context-meter-compacted"));
    let trigger = with_role(&mut s, "Button")
        .into_iter()
        .find_map(|h| h.label)
        .expect("a trigger");
    assert!(trigger.ends_with("Context compacted"), "{trigger}");
}

#[test]
fn context_compaction_divider_reads_as_one_sentence() {
    let mut s = mount(|| {
        context_compaction_divider(
            ContextCompactionDividerProps::default()
                .freed_tokens(Some(104_000))
                .note(Some("34 messages summarized".to_owned())),
        )
    });
    let sentence = "Context compacted: 34 messages summarized · 104k tokens freed";
    assert!(heard(&mut s).iter().any(|h| h.label.as_deref() == Some(sentence)));
    assert!(shows(&s, sentence));
}

// --- queued messages --------------------------------------------------------------------------------------------

fn queue() -> Vec<QueuedMessage> {
    vec![
        QueuedMessage::new("q1", "Also add a test for the empty runs list."),
        QueuedMessage::new("q2", "Then open a draft PR against main."),
    ]
}

fn said(s: &mut gui::Scenario) -> Option<String> {
    with_role(s, "Status")
        .into_iter()
        .find_map(|h| h.label.filter(|l| !l.is_empty()))
}

fn texts_of(q: &[QueuedMessage]) -> Vec<String> {
    q.iter().map(|m| m.text.clone()).collect()
}

#[test]
fn queued_messages_count_say_when_they_send_and_hide_when_cleared() {
    let mut s = mount_sized(640, 400, || queued_messages().default_items(queue()));
    assert_eq!(text_in(&s, "queued-messages-count").as_deref(), Some("2 queued"));
    assert_eq!(
        text_in(&s, "queued-messages-hint").as_deref(),
        Some("Sends when the agent finishes this run.")
    );
    assert_eq!(count(&s, "queued-message"), 2);
    assert_eq!(count(&s, "queued-bullet-clock"), 2);
    click(&mut s, "queued-messages-clear");
    assert!(!has(&s, "queued-messages"), "an empty queue hides itself");
    assert_eq!(said(&mut s).as_deref(), Some("Queue cleared."));
}

#[test]
fn queued_messages_bullet_switches_mode_as_a_toggle_and_the_caller_hears_it() {
    let (mut s, items) = rig(640, 400, queue(), |q| queued_messages().items(q));
    let toggles: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l.starts_with("Steer message"))
        .collect();
    assert_eq!(toggles, ["Steer message 1 now", "Steer message 2 now"]);
    click(&mut s, "queued-bullet");
    assert_eq!(
        items.get().first().map(|m| m.mode),
        Some(QueueMode::Steer),
        "the caller's queue changes"
    );
    assert_eq!(count(&s, "queued-bullet-steer"), 1);
    assert_eq!(
        text_in(&s, "queued-messages-hint").as_deref(),
        Some("Steering goes in at the next step. The rest waits for this run.")
    );
    assert_eq!(said(&mut s).as_deref(), Some("Message 1 steers at the next step"));
    // The caller's runtime delivers it: a spinner and "Steering", no actions while it sends.
    act(&mut s, || items.update(|q| q[0].status = QueueStatus::Sending));
    assert!(has(&s, "queued-bullet-sending"));
    assert!(has(&s, "queued-steering"));
    assert_eq!(count(&s, "queued-edit"), 1, "the sending message has no actions");
}

#[test]
fn queued_messages_remove_with_undo_restores_in_place_and_the_window_expires() {
    let (mut s, items) = rig(640, 400, queue(), |q| queued_messages().items(q));
    click(&mut s, "queued-remove");
    assert_eq!(texts_of(&items.get()), ["Then open a draft PR against main."]);
    assert!(has(&s, "queued-undo-row"));
    assert_eq!(said(&mut s).as_deref(), Some("Message removed. Undo is available."));
    let undo = bounds(&s, "queued-undo-row").expect("an undo row");
    let rest = bounds(&s, "queued-message").expect("the other message");
    assert!(undo.y < rest.y, "Undo takes the removed message's place");
    click(&mut s, "queued-undo");
    assert_eq!(texts_of(&items.get()), texts_of(&queue()), "restored where it was");
    assert!(!has(&s, "queued-undo-row"));
    // Removed again, the window runs out after five seconds once neither the pointer nor focus holds it.
    click(&mut s, "queued-remove");
    s.hover(1.0, 390.0);
    ok(s.settle());
    press(&mut s, NamedKey::Tab);
    step(&mut s, 4_900);
    assert!(has(&s, "queued-undo-row"));
    step(&mut s, 200);
    assert!(!has(&s, "queued-undo-row"), "the window closes");
    assert_eq!(items.get().len(), 1);
}

#[test]
fn queued_messages_undo_waits_while_hovered() {
    let mut s = mount_sized(640, 400, || queued_messages().default_items(queue()).undo_ms(1_000));
    click(&mut s, "queued-remove");
    // The pointer that pressed Remove is over Undo now, which holds the window until it leaves.
    step(&mut s, 2_000);
    assert!(has(&s, "queued-undo-row"));
    // Focus leaves Undo too, so only the pointer holds the window from here.
    s.hover(1.0, 390.0);
    ok(s.settle());
    press(&mut s, NamedKey::Tab);
    step(&mut s, 600);
    let b = bounds(&s, "queued-undo-row").expect("an undo row");
    s.hover(b.x + 20.0, b.y + b.height / 2.0);
    ok(s.settle());
    step(&mut s, 2_000);
    assert!(has(&s, "queued-undo-row"), "hovering pauses the window");
    s.hover(1.0, 390.0);
    ok(s.settle());
    step(&mut s, 300);
    assert!(has(&s, "queued-undo-row"), "it resumes with what was left");
    step(&mut s, 200);
    assert!(!has(&s, "queued-undo-row"));
}

#[test]
fn queued_messages_edit_in_place_from_the_keyboard() {
    let (mut s, items) = rig(640, 400, queue(), |q| queued_messages().items(q));
    // Tab passes Clear, then rests on the first message; Enter there edits it.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(items.get().len(), 2, "Enter did not land on Clear");
    assert!(has(&s, "queued-input"), "the message becomes a field");
    type_text(&mut s, " Use vitest.");
    s.press(NamedKey::Enter, gui::Modifiers::default().shift(true));
    ok(s.settle());
    assert!(has(&s, "queued-input"), "Shift+Enter adds a line");
    press(&mut s, NamedKey::Enter);
    assert!(!has(&s, "queued-input"), "Enter saves");
    let first = items.get().first().map(|m| m.text.clone()).unwrap_or_default();
    assert!(
        first.starts_with("Also add a test for the empty runs list. Use vitest."),
        "{first:?}"
    );
    // Escape leaves the text as it was. Focus came back to the row: Enter edits again.
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "queued-input"));
    type_text(&mut s, "zzz");
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "queued-input"));
    assert_eq!(items.get().first().map(|m| m.text.clone()), Some(first));
    // Delete on the focused row removes it and focus goes to Undo.
    press(&mut s, NamedKey::Delete);
    assert_eq!(items.get().len(), 1);
    press(&mut s, NamedKey::Enter);
    assert_eq!(items.get().len(), 2, "Enter on the focused Undo restores");
}

#[test]
fn queued_messages_handles_reorder_and_failed_ones_retry_once_per_press() {
    let retried = Rc::new(Cell::new(0));
    let r = retried.clone();
    let start = vec![
        QueuedMessage::new("q1", "Rename RunsHeaderSkeleton to RunsHeaderFallback.").status(QueueStatus::Failed),
        QueuedMessage::new("q2", "Then run the e2e suite."),
    ];
    let (mut s, items) = rig(640, 400, start, move |q| {
        let r = r.clone();
        queued_messages().items(q).on_retry(move |id: String| {
            assert_eq!(id, "q1");
            r.set(r.get() + 1);
        })
    });
    assert!(shows(&s, "Not delivered. Check your connection, then retry."));
    click(&mut s, "queued-retry");
    assert_eq!(retried.get(), 1);
    assert_eq!(count(&s, "queued-handle"), 2);
    // The second message's handle: ArrowUp moves it first.
    let b = *every(&s, "queued-handle").get(1).expect("a second handle");
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    ok(s.settle());
    press(&mut s, NamedKey::ArrowUp);
    assert_eq!(texts_of(&items.get())[0], "Then run the e2e suite.");
    assert_eq!(said(&mut s).as_deref(), Some("Moved message 2 to position 1 of 2"));
}

// --- workflow ---------------------------------------------------------------------------------------------------

fn run_graph() -> WorkflowProps {
    WorkflowProps::new(
        vec![
            WorkflowNode::new("triage", "Triage issue")
                .status(TaskStatus::Done)
                .detail(Some("Haiku 5.5".to_owned())),
            WorkflowNode::new("repro", "Reproduce").status(TaskStatus::Done),
            WorkflowNode::new("search", "Search code").status(TaskStatus::Done),
            WorkflowNode::new("fix", "Write the fix")
                .status(TaskStatus::InProgress)
                .detail(Some("Sonnet 5.5".to_owned())),
            WorkflowNode::new("pr", "Open pull request"),
        ],
        vec![
            WorkflowEdge::new("triage", "repro"),
            WorkflowEdge::new("triage", "search"),
            WorkflowEdge::new("repro", "fix"),
            WorkflowEdge::new("search", "fix"),
            WorkflowEdge::new("fix", "pr"),
        ],
    )
}

#[test]
fn workflow_lays_out_columns_names_its_nodes_and_flows_into_the_running_one() {
    let (mut s, props) = rig(1_100, 300, run_graph(), |p| workflow(move || p.get()));
    let names: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(
        names.contains(&"Write the fix, In progress, Sonnet 5.5".to_owned()),
        "{names:?}"
    );
    assert_eq!(count(&s, "workflow-node"), 5);
    let nodes = every(&s, "workflow-node");
    let xs: Vec<f32> = nodes.iter().map(|b| b.x).collect();
    assert!(
        xs[0] < xs[1] && (xs[1] - xs[2]).abs() < 0.5 && xs[2] < xs[3] && xs[3] < xs[4],
        "{xs:?}"
    );
    assert!((nodes[0].y - nodes[3].y).abs() < 0.5, "a short column centres");
    assert!(count(&s, "workflow-flow") >= 2, "the edges into the running node flow");
    act(&mut s, || props.update(|p| p.running = Some(false)));
    assert_eq!(count(&s, "workflow-flow"), 0, "the flow stops with the run");
}

#[test]
fn workflow_keys_follow_edges_and_columns_and_select() {
    let picked: Rc<Cell<u32>> = Rc::default();
    let p = picked.clone();
    let (mut s, selected) = rig(1_100, 300, None::<String>, move |sel| {
        let p = p.clone();
        workflow(run_graph())
            .selected(sel)
            .on_select(move |_: Option<String>| p.set(p.get() + 1))
    });
    s.press(NamedKey::Tab, gui::Modifiers::default());
    ok(s.settle());
    press(&mut s, NamedKey::Enter);
    assert_eq!(selected.get().as_deref(), Some("fix"), "Tab enters on the running node");
    for (key, want) in [
        (NamedKey::ArrowRight, "pr"),
        (NamedKey::ArrowLeft, "fix"),
        (NamedKey::ArrowLeft, "repro"),
        (NamedKey::ArrowDown, "search"),
        (NamedKey::Home, "triage"),
        (NamedKey::End, "pr"),
    ] {
        press(&mut s, key);
        press(&mut s, NamedKey::Space);
        assert_eq!(selected.get().as_deref(), Some(want), "after {key:?}");
    }
    press(&mut s, NamedKey::Space);
    assert_eq!(selected.get(), None, "a second press deselects");
    assert_eq!(picked.get(), 8);
    let pressed = heard(&mut s).into_iter().filter(|h| h.role == "Button").count();
    assert!(pressed >= 5);
}

#[test]
fn workflow_interactive_zooms_with_its_controls_and_fits_again() {
    let mut s = mount_sized(1_100, 500, || workflow(run_graph().interactive(true).height(360.0)));
    let fit = text_in(&s, "workflow-zoom").expect("a zoom level");
    click(&mut s, "workflow-zoom-in");
    let zoomed = text_in(&s, "workflow-zoom").expect("a zoom level");
    assert_ne!(fit, zoomed);
    click(&mut s, "workflow-fit");
    assert_eq!(
        text_in(&s, "workflow-zoom"),
        Some(fit),
        "Fit returns to the fitted zoom"
    );
    assert_eq!(with_role(&mut s, "Toolbar").len(), 1);
}

// --- review round 1 regressions ---------------------------------------------------------------------------------

/// The live signals and cleanups on the scenario's thread.
fn graph(s: &mut gui::Scenario) -> (usize, usize) {
    s.read(|| (gui::reactive::graph().signals, gui::reactive::cleanups()))
}

/// The centre of the `nth` node named `name`.
fn centre(s: &gui::Scenario, name: &str, nth: usize) -> (f32, f32) {
    let b = *every(s, name).get(nth).expect("a node");
    (b.x + b.width / 2.0, b.y + b.height / 2.0)
}

#[test]
fn plan_added_steps_never_take_a_caller_id() {
    let answers = Answers::default();
    let a = answers.clone();
    let steps = vec![PlanStep::new("new-0", "Step 1"), PlanStep::new("new-1", "Step 2")];
    let mut s = mount_sized(640, 600, move || plan(a.props(steps.clone())).default_editing(true));
    click(&mut s, "plan-add-step");
    click(&mut s, "plan-add-step");
    assert_eq!(count(&s, "plan-step-input"), 4, "each Add step is its own row");
    type_text(&mut s, "Step 4");
    click(&mut s, "plan-save");
    let saved = answers.saved.get().expect("saved");
    let titles: Vec<&str> = saved.iter().map(|p| p.title.as_str()).collect();
    assert_eq!(
        titles,
        ["Step 1", "Step 2", "Step 4"],
        "the empty added step is dropped"
    );
    let ids: Vec<&str> = saved.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(&ids[..2], ["new-0", "new-1"], "the caller's steps keep their ids");
    assert!(ids[2] != "new-0" && ids[2] != "new-1", "{ids:?}");
}

#[test]
fn plan_controlled_editing_loads_its_drafts_however_it_turns_on() {
    let answers = Answers::default();
    let a = answers.clone();
    let (mut s, editing) = rig(640, 600, false, move |e| plan(a.props(plan_steps(3))).editing(e));
    assert!(!has(&s, "plan-editor"));
    act(&mut s, || editing.set(true));
    assert_eq!(
        count(&s, "plan-step-input"),
        3,
        "the steps load when the caller turns editing on"
    );
    click(&mut s, "plan-save");
    let saved: Vec<String> = answers
        .saved
        .get()
        .expect("saved")
        .iter()
        .map(|p| p.title.clone())
        .collect();
    assert_eq!(saved, ["Step 1", "Step 2", "Step 3"]);
}

#[test]
fn plan_grip_drag_moves_a_step_to_the_slot_under_the_pointer() {
    let answers = Answers::default();
    let a = answers.clone();
    let mut s = mount_sized(640, 600, move || plan(a.props(plan_steps(3))).default_editing(true));
    let from = centre(&s, "plan-handle", 0);
    let below = every(&s, "plan-edit-step").get(2).copied().expect("a third row");
    s.drag(from, (from.0, below.y + below.height * 0.75));
    ok(s.settle());
    click(&mut s, "plan-save");
    let saved: Vec<String> = answers
        .saved
        .get()
        .expect("saved")
        .iter()
        .map(|p| p.title.clone())
        .collect();
    assert_eq!(saved, ["Step 2", "Step 3", "Step 1"]);
}

#[test]
fn plan_grip_dragged_onto_the_next_grip_takes_that_slot() {
    let answers = Answers::default();
    let a = answers.clone();
    let steps = vec![PlanStep::new("a", "First"), PlanStep::new("b", "Second")];
    let mut s = mount_sized(640, 600, move || plan(a.props(steps.clone())).default_editing(true));
    let (from, to) = (centre(&s, "plan-handle", 0), centre(&s, "plan-handle", 1));
    s.drag(from, to);
    ok(s.settle());
    click(&mut s, "plan-save");
    let saved: Vec<String> = answers
        .saved
        .get()
        .expect("saved")
        .iter()
        .map(|p| p.title.clone())
        .collect();
    assert_eq!(saved, ["Second", "First"]);
}

#[test]
fn plan_grip_dragged_back_onto_the_previous_grip_takes_that_slot() {
    let answers = Answers::default();
    let a = answers.clone();
    let steps = vec![PlanStep::new("a", "First"), PlanStep::new("b", "Second")];
    let mut s = mount_sized(640, 600, move || plan(a.props(steps.clone())).default_editing(true));
    let (from, to) = (centre(&s, "plan-handle", 1), centre(&s, "plan-handle", 0));
    s.drag(from, to);
    ok(s.settle());
    click(&mut s, "plan-save");
    let saved: Vec<String> = answers
        .saved
        .get()
        .expect("saved")
        .iter()
        .map(|p| p.title.clone())
        .collect();
    assert_eq!(saved, ["Second", "First"]);
}

#[test]
fn plan_edit_sessions_release_what_they_made() {
    let mut s = mount_sized(640, 600, || plan(Answers::default().props(plan_steps(3))));
    let mut after = Vec::new();
    for _ in 0..3 {
        for _ in 0..10 {
            click(&mut s, "plan-edit");
            click(&mut s, "plan-cancel");
        }
        after.push(graph(&mut s));
    }
    assert_eq!(
        after[1], after[2],
        "signals and cleanups stay level across blocks of sessions: {after:?}"
    );
}

#[test]
fn queued_messages_undo_never_doubles_a_message_the_owner_brought_back() {
    let (mut s, items) = rig(640, 400, queue(), |q| queued_messages().items(q));
    click(&mut s, "queued-remove");
    act(&mut s, || items.set(queue()));
    click(&mut s, "queued-undo");
    let ids: Vec<String> = items.get().iter().map(|m| m.id.clone()).collect();
    assert_eq!(ids, ["q1", "q2"], "Undo does not insert an id already there");
    assert!(!has(&s, "queued-undo-row"));
}

#[test]
fn queued_messages_undo_holds_while_focused_after_a_mouse_removal() {
    let mut s = mount_sized(640, 400, || queued_messages().default_items(queue()).undo_ms(1_000));
    click(&mut s, "queued-remove");
    s.hover(1.0, 390.0);
    ok(s.settle());
    step(&mut s, 3_000);
    assert!(
        has(&s, "queued-undo-row"),
        "focus on Undo holds the window, however it came"
    );
    press(&mut s, NamedKey::Tab);
    step(&mut s, 1_100);
    assert!(!has(&s, "queued-undo-row"), "it runs again once focus leaves");
}

#[test]
fn queued_messages_handle_drag_moves_a_message_to_the_slot_under_the_pointer() {
    let (mut s, items) = rig(640, 400, queue(), |q| queued_messages().items(q));
    let from = centre(&s, "queued-handle", 0);
    let below = every(&s, "queued-message").get(1).copied().expect("a second row");
    s.drag(from, (from.0, below.y + below.height * 0.75));
    ok(s.settle());
    assert_eq!(texts_of(&items.get())[0], "Then open a draft PR against main.");
}

#[test]
fn queued_messages_handle_dragged_onto_the_next_handle_takes_that_slot() {
    let (mut s, items) = rig(640, 400, queue(), |q| queued_messages().items(q));
    let (from, to) = (centre(&s, "queued-handle", 0), centre(&s, "queued-handle", 1));
    s.drag(from, to);
    ok(s.settle());
    assert_eq!(texts_of(&items.get())[0], "Then open a draft PR against main.");
}

#[test]
fn queued_messages_edit_sessions_and_undo_windows_release_what_they_made() {
    let mut s = mount_sized(640, 400, || queued_messages().default_items(queue()));
    let mut after = Vec::new();
    for _ in 0..3 {
        for _ in 0..10 {
            click(&mut s, "queued-edit");
            press(&mut s, NamedKey::Escape);
        }
        after.push(graph(&mut s));
    }
    assert_eq!(after[1], after[2], "edit sessions: {after:?}");
    click(&mut s, "queued-remove");
    let row = centre(&s, "queued-undo-row", 0);
    let mut held = Vec::new();
    for _ in 0..3 {
        for _ in 0..10 {
            s.hover(row.0, row.1);
            ok(s.settle());
            s.hover(1.0, 390.0);
            ok(s.settle());
        }
        held.push(graph(&mut s));
    }
    assert_eq!(held[1], held[2], "undo pauses and resumes: {held:?}");
}
