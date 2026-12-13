//! Isolate the process-wide live-byte counter from other test workloads.
use gui::style::{FontFamily, ResolvedText};
use gui::text::TextSystem;

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

#[test]
fn one_large_family_stack_is_reclaimed_after_64_normal_frames() {
    static NAMES: [&str; 32_768] = ["Unavailable test family"; 32_768];
    let mut system = TextSystem::new();
    let ordinary = ResolvedText::root(gui::Color::BLACK);
    let live = [1, 2_048, 32_768, 1].map(|n| {
        let pulse = ordinary.clone().family(FontFamily::INTER.names(&NAMES[..n]));
        system.measure("x", &pulse, None);
        system.end_frame();
        for _ in 0..64 {
            system.measure("a", &ordinary, None);
            system.end_frame();
        }
        gui::heap::now().expect("counting allocator").live
    });
    eprintln!("live bytes after 64 ordinary frames: {live:?}");
    for recovered in &live[1..] {
        assert!(*recovered <= live[0], "live bytes after each pulse: {live:?}");
    }
}
