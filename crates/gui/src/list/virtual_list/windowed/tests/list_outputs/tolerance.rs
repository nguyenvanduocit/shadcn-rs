//! The test model uses a 100 px viewport, rows of 20 px and a known count.
//! Compare the reader's place before growth as well as the next frame.
use super::*;
use crate::ScrollHandle;

fn px(row: u64) -> f32 {
    20.0 * crate::convert::usize_to_f32(usize::try_from(row).unwrap())
}

#[derive(Clone, Copy)]
enum Pane {
    Plain(ScrollHandle),
    Rows(ListState),
}

impl Pane {
    fn follow(self, within: f32) {
        self.tolerance(within);
        self.permit(true);
    }

    fn at_end(self) -> bool {
        match self {
            Self::Plain(handle) => handle.at_end(),
            Self::Rows(list) => list.is_at_end(),
        }
    }

    fn permit(self, on: bool) {
        match self {
            Self::Plain(h) => h.follow_end(on),
            Self::Rows(list) => list.follow_tail(on),
        }
    }

    fn tolerance(self, px: f32) {
        match self {
            Self::Plain(h) => h.set_end_tolerance(px),
            Self::Rows(list) => list.set_end_tolerance(px),
        }
    }

    fn jump(self) {
        match self {
            Self::Plain(h) => h.scroll_to_end(),
            Self::Rows(list) => list.scroll_to_end(),
        }
    }

    fn top(self, scene: &Scenario, rows: u64) -> f32 {
        match self {
            Self::Plain(_) => scene.presented().scroll.first().unwrap().offset.1,
            Self::Rows(_) => {
                let anchor = frame_anchor(scene, rows, |_| 20.0);
                px(anchor.row) + anchor.offset
            }
        }
    }

    fn mount(self, rows: Signal<u64>) -> Scenario {
        self.scaled(rows, 1.0)
    }

    fn scaled(self, rows: Signal<u64>, scale: f32) -> Scenario {
        let mut scene = Scenario::measuring(
            move || match self {
                Self::Plain(handle) => div()
                    .height(100.0)
                    .overflow_y(crate::Overflow::Scroll)
                    .track_scroll(&handle)
                    .child(div().height(move || px(rows.get())))
                    .into_element(),
                Self::Rows(list) => virtual_each(&list, move || rows.get(), |i| i, |_| div().height(20.0))
                    .height(100.0)
                    .into_element(),
            },
            300,
            100,
            scale,
        )
        .unwrap();
        scene.settle().unwrap();
        scene
    }
}

#[derive(Clone, Copy, Debug)]
enum Edit {
    Wheel(f32),
    Grow,
    Rest,
}

fn replay_band(pane: Pane, within: f32, edits: &[Edit], cold: bool) {
    let count = Signal::new(15_u64);
    let scope = Scope::new();
    let commands = scope.run(|| counter(move || pane.follow(within)));
    pane.jump();
    let mut scene = pane.mount(count);
    scene.check_cold(cold);
    let reads = scope.run(|| counter(move || pane.at_end()));
    let mut rows = 15_u64;
    let mut top = 200.0_f32;
    let mut held = true;
    let mut expected_runs = 1_u32;
    scene.hover(20.0, 20.0);
    for &edit in std::iter::once(&Edit::Rest).chain(edits) {
        let previous = held;
        match edit {
            Edit::Rest => {}
            Edit::Wheel(delta) => {
                if delta != 0.0 {
                    scene.wheel(delta);
                }
                top = (top + delta).clamp(0.0, px(rows) - 100.0);
            }
            Edit::Grow => {
                rows = rows.saturating_add(2);
                scene.act("two rows", || count.set(rows));
                if held {
                    top = px(rows) - 100.0;
                }
            }
        }
        let end = px(rows) - 100.0;
        held = end - top <= within;
        expected_runs = expected_runs.saturating_add(u32::from(previous != held));
        scene.frame("follow tolerance").unwrap();
        let observed = match pane {
            Pane::Plain(handle) => {
                let scroll = scene.last().walk().find_map(|n| n.scroll(OUTSIDE)).unwrap();
                assert_eq!((scroll.max.1, scroll.offset.1), (end, top));
                assert_eq!(handle.offset().1, top);
                scene.presented().scroll.first().unwrap().offset.1
            }
            Pane::Rows(list) => {
                let anchor = frame_anchor(&scene, rows, |_| 20.0);
                assert_eq!(list.view().top, f64::from(top), "{edit:?}, within {within}");
                assert_eq!(list.stick() != Stick::Free, held, "{edit:?}, within {within}");
                px(anchor.row) + anchor.offset
            }
        };
        assert_eq!(observed, top, "{edit:?}, within {within}");
        assert_eq!(pane.at_end(), held, "{edit:?}, within {within}");
        assert_eq!(reads.get(), expected_runs, "{edit:?}, within {within}");
        assert_eq!(commands.get(), 1, "the command must not subscribe its effect");
        assert_eq!(worklist::visits(&mut scene), 0, "idle after {edit:?}");
    }
    scope.dispose();
}

#[test]
fn class37_follow_within_keeps_the_reader_offset_until_growth() {
    use Edit::{Grow, Rest, Wheel};
    replay_band(
        Pane::Rows(ListState::new(20.0)),
        8.0,
        &[
            Wheel(-4.0),
            Rest,
            Wheel(-4.0),
            Grow,
            Wheel(-9.0),
            Grow,
            Wheel(41.0),
            Grow,
        ],
        crate::app::cold_check_asked(),
    );
}

#[test]
fn class57_follow_within_tracks_the_boundary_alone() {
    use Edit::{Grow, Rest, Wheel};
    replay_band(
        Pane::Plain(ScrollHandle::new()),
        2.0,
        &[Wheel(-3.0), Rest, Wheel(1.0), Rest, Grow, Rest, Rest],
        crate::app::cold_check_asked(),
    );
}

#[test]
fn class59_follow_within_uses_the_last_settled_position() {
    let h = ScrollHandle::new();
    let pane = Pane::Plain(h);
    let rows = Signal::new(15);
    pane.follow(2.0);
    pane.jump();
    let mut s = pane.mount(rows);
    s.hover(20.0, 20.0);
    s.wheel(-3.0);
    s.frame("released").unwrap();
    assert!(!pane.at_end());
    s.act("widen without moving", || {
        pane.tolerance(3.0);
        assert!(!pane.at_end());
    });
    s.frame("same placement, different tolerance").unwrap();
    assert_eq!((h.offset().1, pane.at_end()), (197.0, true));
    s.act("grow", || rows.set(17));
    s.frame("follow").unwrap();
    assert_eq!(s.presented().scroll.first().unwrap().offset.1, 240.0);
}

#[test]
fn class60_follow_within_command_stays_out_of_its_callers_reads() {
    let h = ScrollHandle::new();
    let pane = Pane::Plain(h);
    let count = Signal::new(15);
    let scope = Scope::new();
    let runs = scope.run(|| counter(move || pane.follow(8.0)));
    pane.jump();
    let mut scene = pane.mount(count);
    scene.hover(20.0, 20.0);
    for delta in [-100.0, 96.0] {
        scene.wheel(delta);
        scene.frame("reader").unwrap();
        assert_eq!(runs.get(), 1);
    }
    scene.act("two more", || count.set(17));
    scene.frame("grow").unwrap();
    assert_eq!((runs.get(), h.offset().1), (1, 240.0));
    scope.dispose();
}

fn change_and_append(within: f32) {
    let list = ListState::new(20.0);
    let pane = Pane::Rows(list);
    let count = Signal::new(15);
    pane.follow(within);
    pane.jump();
    let mut scene = pane.mount(count);
    scene.hover(20.0, 20.0);
    scene.wheel(-4.0);
    scene.frame("four pixels away").unwrap();
    assert_eq!(pane.top(&scene, 15), 196.0);
    assert_eq!(list.is_at_end(), within >= 4.0);
    scene.act("inclusive boundary and append", || {
        list.set_end_tolerance(4.0);
        count.set(17);
    });
    scene.frame("first frame with two new rows").unwrap();
    assert_eq!(pane.top(&scene, 17), 240.0);
    assert_eq!(list.view().top, 240.0);
}

#[test]
fn follow_within_keep_hold_and_append() {
    change_and_append(5.0);
}

#[test]
fn follow_within_widen_and_append() {
    change_and_append(2.0);
}

#[test]
fn class61_follow_permission_never_moves_a_reader() {
    for pane in [Pane::Plain(ScrollHandle::new()), Pane::Rows(ListState::new(20.0))] {
        let rows = Signal::new(15);
        pane.permit(true);
        let mut scene = pane.mount(rows);
        assert_eq!(pane.top(&scene, 15), 0.0);
        scene.act("pause", || pane.permit(false));
        scene.frame("paused").unwrap();
        scene.hover(20.0, 20.0);
        scene.wheel(100.0);
        scene.frame("read the middle").unwrap();
        assert_eq!(pane.top(&scene, 15), 100.0);
        scene.act("grant permission", || pane.permit(true));
        scene.frame("no movement").unwrap();
        assert_eq!(pane.top(&scene, 15), 100.0);
        scene.act("explicit end request", || pane.jump());
        scene.frame("jump").unwrap();
        assert_eq!(pane.top(&scene, 15), 200.0);
    }
}

#[test]
fn class61_end_policy_does_not_jump_from_the_middle() {
    let list = ListState::new(20.0);
    let pane = Pane::Rows(list);
    let count = Signal::new(15);
    let mut scene = pane.mount(count);
    scene.hover(20.0, 20.0);
    scene.wheel(100.0);
    scene.frame("reader in the middle").unwrap();
    scene.act("enable", || list.set_stick(Stick::End));
    scene.frame("no jump").unwrap();
    assert_eq!(pane.top(&scene, 15), 100.0);
    scene.wheel(100.0);
    scene.frame("reader returns").unwrap();
    scene.act("append", || count.set(17));
    scene.frame("follow growth").unwrap();
    assert_eq!(pane.top(&scene, 17), 240.0);
}

#[test]
fn class61_follow_preserves_tolerance_even_when_disabled() {
    let pane = Pane::Plain(ScrollHandle::new());
    let rows = Signal::new(15);
    pane.follow(8.0);
    pane.jump();
    let mut scene = pane.mount(rows);
    scene.hover(20.0, 20.0);
    scene.wheel(-4.0);
    scene.frame("within eight").unwrap();
    for enabled in [false, true] {
        scene.act("toggle only", || pane.permit(enabled));
        scene.frame("unchanged geometry").unwrap();
        assert_eq!((pane.top(&scene, 15), pane.at_end()), (196.0, true));
    }
}

#[derive(Clone, Copy, Debug)]
enum PolicyEdit {
    Wheel(f32),
    Permit(bool),
    Tolerance(f32),
    Jump,
    Append,
    Room(f32),
    Rest,
}

/// Shuffle complete reader journeys. Each inner slice is one frame, so
/// the reference gap for setters cannot accidentally include an append.
fn policy_steps(pane: Pane, seed: u64) {
    use PolicyEdit::*;
    let mut rng = crate::testing::Rng::new(seed);
    let scale = [0.75, 1.5, 2.0][usize::try_from(seed % 3).unwrap()];
    let mut rows = if matches!(pane, Pane::Rows(_)) && seed.is_multiple_of(2) {
        100_000
    } else {
        15
    };
    let count = Signal::new(rows);
    let mut within = 8.0;
    let mut allowed = true;
    let mut room = 0.0;
    let mut top = px(rows) - 100.0;
    pane.follow(within);
    pane.jump();
    let mut scene = pane.scaled(count, scale);
    scene.hover(20.0, 20.0);
    let scope = Scope::new();
    let reads = scope.run(|| counter(move || pane.at_end()));
    let mut runs = 1_u32;
    let mut at_end = true;
    let mut journeys = vec![
        vec![
            vec![Wheel(-100.0)],
            vec![Permit(false)],
            vec![Permit(true)],
            vec![Append],
        ],
        vec![vec![Tolerance(2.0)], vec![Wheel(-4.0)], vec![Tolerance(4.0), Append]],
        vec![vec![Tolerance(5.0)], vec![Wheel(-4.0)], vec![Tolerance(4.0), Append]],
        vec![vec![Wheel(-4.0)], vec![Permit(false)], vec![Permit(true)], vec![Append]],
        vec![vec![Wheel(-4.0)], vec![Permit(false)], vec![Permit(true), Append]],
        vec![
            vec![Wheel(-4.0)],
            vec![Tolerance(3.0), Append],
            vec![Wheel(42.0)],
            vec![Append],
        ],
        vec![
            vec![Wheel(-4.0)],
            vec![Permit(false)],
            vec![Tolerance(3.0)],
            vec![Tolerance(5.0)],
            vec![Append],
        ],
    ];
    if matches!(pane, Pane::Rows(_)) {
        journeys.push(vec![vec![Wheel(-4.0)], vec![Room(16.0)], vec![Room(0.0)], vec![Append]]);
    }
    while !journeys.is_empty() {
        let pick = usize::try_from(rng.below(u64::try_from(journeys.len()).unwrap())).unwrap();
        let journey = journeys.swap_remove(pick);
        for mut step in std::iter::once(vec![Permit(true), Tolerance(8.0), Jump])
            .chain(journey)
            .chain([vec![Rest]])
        {
            // Both orders share the same pre-update reference placement.
            if matches!(step.as_slice(), [_, Append]) && !seed.is_multiple_of(2) {
                step.reverse();
            }
            let old_end = px(rows) + room - 100.0;
            let gap = old_end - top;
            let before = reads.get();
            if let [Wheel(delta)] = step.as_slice() {
                scene.wheel(*delta);
                top = (top + delta).clamp(0.0, old_end);
            } else {
                scene.act("edit follow and content", || {
                    for &edit in &step {
                        match edit {
                            Permit(on) => {
                                allowed = on;
                                pane.permit(on);
                            }
                            Tolerance(value) => {
                                within = value;
                                pane.tolerance(value);
                            }
                            Jump => {
                                top = old_end;
                                pane.jump();
                            }
                            Append => {
                                rows = rows.saturating_add(2);
                                count.set(rows);
                            }
                            Room(value) => {
                                let Pane::Rows(list) = pane else { unreachable!() };
                                room = value;
                                list.set_end_space(value);
                            }
                            Rest => {}
                            Wheel(_) => unreachable!(),
                        }
                    }
                });
            }
            let end = px(rows) + room - 100.0;
            if end > old_end && allowed && gap <= within {
                top = end;
            }
            top = top.min(end);
            let expected = end - top <= within;
            runs = runs.saturating_add(u32::from(at_end != expected));
            at_end = expected;
            scene.frame("follow policy").unwrap();
            assert_eq!(pane.top(&scene, rows), top, "{step:?}, scale {scale}, gap {gap}");
            assert_eq!(pane.at_end(), expected, "{step:?}, gap {gap}");
            if let Pane::Rows(list) = pane {
                assert_eq!(list.view().top, f64::from(top), "{step:?}");
                assert_eq!(list.end_space(), room);
                assert_eq!(list.stick() != Stick::Free, allowed && expected, "{step:?}");
            }
            assert_eq!(reads.get(), runs, "{step:?}");
            assert_eq!(worklist::visits(&mut scene), 0, "idle after {step:?}");
            if matches!(step.as_slice(), [Rest]) {
                assert_eq!(reads.get(), before);
            }
        }
    }
    scope.dispose();
}

#[test]
fn class61_seeded_permission_and_growth() {
    crate::testing::run_seeded(16, &[61, 1122], |seed| {
        policy_steps(Pane::Rows(ListState::new(20.0)), seed);
        policy_steps(Pane::Plain(ScrollHandle::new()), seed);
    });
}

pub(super) fn generated(seed: u64, cold: bool) {
    use Edit::{Grow, Rest, Wheel};
    let mut rng = crate::testing::Rng::new(seed);
    let within = [0.5, 2.0, 3.0, 8.0, 16.0, 64.0][usize::try_from(seed % 6).unwrap()];
    let delta = f32::from(u16::try_from(rng.below(9)).unwrap()) * within / 4.0;
    let edits = [
        Wheel(-within),
        Rest,
        Grow,
        Wheel(-2.0 * within),
        Rest,
        Wheel(within),
        Grow,
        Wheel(-delta),
        Rest,
        Grow,
        Wheel(200.0),
        Grow,
        Rest,
    ];
    for pane in [Pane::Plain(ScrollHandle::new()), Pane::Rows(ListState::new(20.0))] {
        replay_band(pane, within, &edits, cold);
    }
}
