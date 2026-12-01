//! Shared positioned-edit sequence for the Taffy oracle fixtures (LAY-ORACLE r2).

use super::{Desc, Style, build_ours, change, compare_cold, desc_at, positioned_fixture, space, words};
use gui::layout::engine::Schedule;
use taffy::prelude::{AvailableSpace, Position};

fn leaves(node: &Desc, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
    if node.children.is_empty() {
        out.push(path.clone());
    }
    for (i, child) in node.children.iter().enumerate() {
        path.push(i);
        leaves(child, path, out);
        path.pop();
    }
}

fn exercise(seed: u64, schedule: Schedule) {
    let (mut rng, mut desc) = positioned_fixture(seed);
    let mut available = space(&mut rng);
    let mut ours = build_ours(&desc);
    ours.recount();
    let check = |ours: &mut super::Ours, desc: &Desc, available, edit| {
        ours.compute_root(available, &mut (), schedule);
        assert_eq!(
            compare_cold(ours, desc, available),
            None,
            "seed {seed} {schedule:?} {edit}"
        );
    };
    check(&mut ours, &desc, available, "initial");
    let mut paths = Vec::new();
    leaves(&desc, &mut Vec::new(), &mut paths);
    let path = &paths[rng.below(paths.len())];
    let leaf = desc_at(&mut desc, path);
    leaf.style = Style {
        position: Position::Absolute,
        ..Style::default()
    };
    leaf.text = Some(words(&mut rng));
    change(&mut ours, path, &desc, true);
    for width in [100.0, 48.0] {
        available.width = AvailableSpace::Definite(width);
        check(&mut ours, &desc, available, "positioned resize");
    }
    desc_at(&mut desc, path).text = Some(words(&mut rng));
    change(&mut ours, path, &desc, false);
    check(&mut ours, &desc, available, "positioned text edit");
}

#[test]
fn positioned_text_after_two_containing_block_widths_matches_cold() {
    gui::layout::engine::set_memo_min(0);
    for seed in 0..120 {
        for (parallel, reverse) in [(false, false), (true, false), (false, true)] {
            exercise(seed, Schedule { parallel, reverse });
        }
    }
}
