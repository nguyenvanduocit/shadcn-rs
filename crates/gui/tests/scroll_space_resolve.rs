//! Time only commit apply, including resolution of the moved transform subtree.
#![cfg(feature = "testing")]

use std::time::Instant;

use gui::compositor::{Commit, Compositor};
use gui::scene::{Scene, TransformNode};
use gui::text::Glyphs;

#[test]
#[ignore = "render-thread timing, run the release build on a quiet host"]
fn scroll_space_resolve_measure() {
    let mut c = Compositor::new(Glyphs::for_os());
    let mut scene = Scene::new((800, 600), 1.0, None);
    let scroller = TransformNode {
        offset: (0.25, 0.125),
        ..TransformNode::default()
    };
    scene.properties.transforms.push(scroller);
    scene
        .properties
        .transforms
        .extend((1..10_000).map(|_| TransformNode { parent: 1, ..scroller }));
    let mut commit = Commit::default();
    commit.between(&Scene::default(), &scene);
    c.apply(&mut commit);
    c.compose(0_u64);
    let mut times = Vec::new();
    for step in 1..=128_u16 {
        commit.size = (800, 600);
        commit.scale = 1.0;
        commit.properties.lens = (10_001, 1, 1);
        commit.properties.transforms.push((
            1,
            TransformNode {
                scroll: (0.0, -f32::from(step)),
                ..scroller
            },
        ));
        let visits = c.resolve_visits();
        let start = Instant::now();
        c.apply(&mut commit);
        times.push(start.elapsed().as_micros());
        assert_eq!(c.resolve_visits().saturating_sub(visits), 10_000);
        c.compose(u64::from(step));
    }
    times.sort_unstable();
    let median = times.get(64).expect("timing samples");
    println!("FRAME-MEASURE resolve_10k: resolve_visits 10000 resolve_us {median}");
}
