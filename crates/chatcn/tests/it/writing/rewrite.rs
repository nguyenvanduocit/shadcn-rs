//! Rewriting a passage: summary length and tone controls.

use chatcn::writing::*;
use gui::NamedKey;

use super::support::*;
use super::{Log, rig};

// --- summary length ----------------------------------------------------------------------------------------------

fn levels() -> Vec<SummaryLevel> {
    vec![
        SummaryLevel::new("tldr", "TL;DR").text("Short one."),
        SummaryLevel::new("brief", "Brief").text("A brief summary of the outage."),
        SummaryLevel::new("standard", "Standard").text("The standard summary, with a few more words in it."),
        SummaryLevel::new("detailed", "Detailed"),
    ]
}

#[test]
fn summary_length_shows_two_equal_paragraphs_as_two() {
    let (mut s, _) = rig(640, 400, (), |_| {
        summary_length(SummaryLengthProps::new(vec![
            SummaryLevel::new("tldr", "TL;DR").text("One line."),
            SummaryLevel::new("brief", "Brief").text("Same words.\n\nSame words.\n\nLast one."),
        ]))
    });
    click(&mut s, "summary-length-stop");
    // The swap's own frame, so its report is read before a settle drains it.
    s.press(NamedKey::ArrowRight, gui::Modifiers::default());
    let swap = s.frame("swap").expect("a frame");
    s.settle().expect("settled");
    assert_eq!(count(&s, "summary-length-paragraph"), 3, "equal paragraphs both show");
    assert!(
        swap.duplicate_keys.is_empty(),
        "equal paragraphs do not share a key: {:?}",
        swap.duplicate_keys
    );
}

#[test]
fn summary_length_swaps_the_text_by_key_and_moves_focus_with_the_choice() {
    let heard: Log<String> = Log::default();
    let log = heard.clone();
    let (mut s, _) = rig(640, 400, (), move |_| {
        let log = log.clone();
        summary_length(SummaryLengthProps::new(levels())).on_value_change(move |v| log.borrow_mut().push(v))
    });
    assert!(shows(&s, "Short one."), "the shortest shows first");
    click(&mut s, "summary-length-stop");
    press(&mut s, NamedKey::ArrowRight);
    assert!(shows(&s, "A brief summary of the outage."));
    press(&mut s, NamedKey::ArrowRight);
    assert!(
        shows(&s, "The standard summary, with a few more words in it."),
        "focus followed: a second key works"
    );
    press(&mut s, NamedKey::Home);
    assert!(shows(&s, "Short one."));
    press(&mut s, NamedKey::End);
    assert!(
        has(&s, "summary-length-writing"),
        "a length without text says it is being written"
    );
    assert!(shows(&s, "Writing the detailed version"));
    assert_eq!(heard.borrow().as_slice(), ["brief", "standard", "tldr", "detailed"]);
}

#[test]
fn summary_length_reads_each_stop_with_its_word_count_and_leaves_unknown_counts_out() {
    let (mut s, _) = rig(640, 400, (), |_| summary_length(SummaryLengthProps::new(levels())));
    let stops = with_role(&mut s, "RadioButton");
    let names: Vec<_> = stops.iter().filter_map(|h| h.label.clone()).collect();
    assert_eq!(
        names,
        ["TL;DR, 2 words", "Brief, 6 words", "Standard, 10 words", "Detailed"]
    );
    assert!(!shows(&s, "0 words"), "an unknown count is never shown as zero");
    assert_eq!(with_role(&mut s, "RadioGroup").len(), 1);
}

#[test]
fn summary_length_keeps_the_chosen_length_by_id_when_levels_arrive() {
    let (mut s, levels_now) = rig(640, 400, levels(), |l| {
        summary_length(move || SummaryLengthProps::new(l.get())).default_value("standard".into())
    });
    assert!(shows(&s, "The standard summary, with a few more words in it."));
    // A shorter level arrives first in the list: the choice stays on Standard, not on its old index.
    act(&mut s, || {
        levels_now.update(|l| l.insert(0, SummaryLevel::new("one", "One line").text("One line.")));
    });
    assert!(shows(&s, "The standard summary, with a few more words in it."));
    // Its id leaves: the shortest is shown.
    act(&mut s, || levels_now.update(|l| l.retain(|x| x.id != "standard")));
    assert!(shows(&s, "One line."));
}

#[test]
fn summary_length_follows_a_controlled_value() {
    let (mut s, v) = rig(640, 400, "tldr".to_owned(), |v| {
        summary_length(SummaryLengthProps::new(levels())).model(v)
    });
    assert!(shows(&s, "Short one."));
    act(&mut s, || v.set("brief".into()));
    assert!(shows(&s, "A brief summary of the outage."));
    click(&mut s, "summary-length-stop");
    assert_eq!(v.get_untracked(), "tldr", "a pick writes the model");
}

#[test]
fn summary_length_retry_reaches_the_app_each_press_even_when_it_fails_the_same_way() {
    let asked: Log<String> = Log::default();
    let log = asked.clone();
    let (mut s, error) = rig(640, 400, Some("Upload the rest, then retry.".to_owned()), move |e| {
        let log = log.clone();
        summary_length(move || {
            let log = log.clone();
            let mut l = levels();
            if let Some(d) = l.get_mut(3) {
                d.error = e.get();
            }
            SummaryLengthProps::new(l).on_retry(move |id| log.borrow_mut().push(id))
        })
        .default_value("detailed".into())
    });
    assert!(shows(&s, "Upload the rest, then retry."));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    click(&mut s, "summary-length-retry");
    // The app answered and the state is as it was (the same error): the next press still reaches it.
    click(&mut s, "summary-length-retry");
    assert_eq!(asked.borrow().as_slice(), ["detailed", "detailed"]);
    act(&mut s, || error.set(None));
    assert!(has(&s, "summary-length-writing"));
    act(&mut s, || error.set(Some("Upload the rest, then retry.".into())));
    click(&mut s, "summary-length-retry");
    assert_eq!(asked.borrow().len(), 3);
}

#[test]
fn summary_length_locks_the_ruler_while_disabled() {
    let (mut s, off) = rig(640, 400, true, |d| {
        summary_length(move || SummaryLengthProps::new(levels()).disabled(d.get()))
    });
    click(&mut s, "summary-length-stop");
    press(&mut s, NamedKey::End);
    assert!(shows(&s, "Short one."), "neither a click nor a key moves it");
    assert!(with_role(&mut s, "RadioButton").iter().all(|h| h.disabled));
    act(&mut s, || off.set(false));
    click(&mut s, "summary-length-stop");
    press(&mut s, NamedKey::End);
    assert!(has(&s, "summary-length-writing"));
}

// --- tone controls -----------------------------------------------------------------------------------------------

const ORIGINAL: &str = "one two three four five six";

fn ready() -> Vec<(ToneValue, ToneRewrite)> {
    vec![
        (ToneValue::new(1, 1), ToneRewrite::Text("the centre text".into())),
        (ToneValue::new(0, 1), ToneRewrite::Text("formal text here".into())),
        (ToneValue::new(1, 2), ToneRewrite::Loading),
        (ToneValue::new(2, 1), ToneRewrite::Error("Cut off at the limit.".into())),
    ]
}

fn pad_value(s: &mut gui::Scenario) -> Option<String> {
    with_role(s, "Slider").first().and_then(|h| h.label.clone())
}

#[test]
fn tone_controls_starts_at_the_centre_and_moves_one_stop_per_arrow() {
    let seen: Log<ToneValue> = Log::default();
    let log = seen.clone();
    let (mut s, _) = rig(800, 400, (), move |_| {
        let log = log.clone();
        tone_controls(ToneControlsProps::new(ORIGINAL).rewrites(ready()))
            .on_value_change(move |v| log.borrow_mut().push(v))
    });
    assert!(shows(&s, "Neutral, same length"));
    assert!(shows(&s, "the centre text"));
    assert!(shows(&s, "6 → 3 words"), "the word count states the change");
    assert_eq!(pad_value(&mut s).as_deref(), Some("Tone and length"));
    click(&mut s, "tone-controls-pad");
    // The click at the pad's centre picks the centre: no change is told.
    assert!(seen.borrow().is_empty());
    press(&mut s, NamedKey::ArrowLeft);
    assert!(shows(&s, "Formal, same length"));
    assert!(shows(&s, "formal text here"));
    press(&mut s, NamedKey::ArrowLeft);
    assert!(shows(&s, "Formal, same length"), "the clamp holds at the edge");
    press(&mut s, NamedKey::Home);
    assert!(shows(&s, "Neutral, same length"));
    press(&mut s, NamedKey::ArrowUp);
    assert!(shows(&s, "Neutral, longer"));
    assert_eq!(
        seen.borrow().as_slice(),
        [ToneValue::new(0, 1), ToneValue::new(1, 1), ToneValue::new(1, 2)]
    );
}

#[test]
fn tone_controls_keeps_the_last_text_while_a_point_loads() {
    let (mut s, _) = rig(800, 400, (), |_| {
        tone_controls(ToneControlsProps::new(ORIGINAL).rewrites(ready()))
    });
    click(&mut s, "tone-controls-pad");
    press(&mut s, NamedKey::ArrowUp);
    assert!(has(&s, "tone-controls-loading"));
    assert!(
        shows(&s, "the centre text"),
        "the last text stays in place instead of collapsing"
    );
    assert!(shows(&s, "6 words"), "no count change is claimed while loading");
}

#[test]
fn tone_controls_forgets_the_last_rewrite_when_the_passage_changes() {
    let (mut s, passage) = rig(800, 400, (ORIGINAL.to_owned(), ready()), |p| {
        tone_controls(move || {
            let (text, rewrites) = p.get();
            ToneControlsProps::new(text).rewrites(rewrites)
        })
    });
    assert!(shows(&s, "the centre text"));
    // A new passage arrives with its rewrites still loading.
    act(&mut s, || {
        passage.set((
            "A brand new passage to rewrite.".to_owned(),
            vec![(ToneValue::new(1, 1), ToneRewrite::Loading)],
        ));
    });
    assert!(
        !texts(&s).join(" ").contains("the centre text"),
        "the old passage's rewrite is gone: {:?}",
        texts(&s)
    );
    assert!(has(&s, "tone-controls-loading"));
}

#[test]
fn tone_controls_retry_reaches_the_app_each_press_even_when_it_fails_the_same_way() {
    let asked: Log<ToneValue> = Log::default();
    let log = asked.clone();
    let (mut s, rewrites) = rig(800, 400, ready(), move |r| {
        let log = log.clone();
        tone_controls(move || {
            let log = log.clone();
            ToneControlsProps::new(ORIGINAL)
                .rewrites(r.get())
                .on_retry(move |v| log.borrow_mut().push(v))
        })
        .default_value(ToneValue::new(2, 1))
    });
    assert!(shows(&s, "Cut off at the limit."));
    click(&mut s, "tone-controls-retry");
    click(&mut s, "tone-controls-retry");
    assert_eq!(
        asked.borrow().len(),
        2,
        "the same error again: the next press still reaches the app"
    );
    let set = |r: &mut Vec<(ToneValue, ToneRewrite)>, w: ToneRewrite| {
        if let Some(x) = r.iter_mut().find(|(k, _)| *k == ToneValue::new(2, 1)) {
            x.1 = w;
        }
    };
    act(&mut s, || rewrites.update(|r| set(r, ToneRewrite::Loading)));
    act(&mut s, || {
        rewrites.update(|r| set(r, ToneRewrite::Error("Cut off at the limit.".into())))
    });
    click(&mut s, "tone-controls-retry");
    assert_eq!(asked.borrow().len(), 3, "a new failure can be retried");
}

#[test]
fn tone_controls_replaces_with_the_ready_text_and_shows_the_original_on_press() {
    let applied: Log<(String, ToneValue)> = Log::default();
    let log = applied.clone();
    let (mut s, _) = rig(800, 400, (), move |_| {
        let log = log.clone();
        tone_controls(
            ToneControlsProps::new(ORIGINAL)
                .rewrites(ready())
                .on_apply(move |t, v| log.borrow_mut().push((t, v))),
        )
    });
    click(&mut s, "tone-controls-original");
    assert!(shows(&s, ORIGINAL));
    click(&mut s, "tone-controls-original");
    assert!(shows(&s, "the centre text"));
    click(&mut s, "tone-controls-apply");
    assert_eq!(
        applied.borrow().as_slice(),
        [("the centre text".to_owned(), ToneValue::new(1, 1))]
    );
}

#[test]
fn tone_controls_clamps_a_controlled_value_and_stops_that_shrink() {
    let (mut s, v) = rig(800, 400, ToneValue::new(9, 9), |v| {
        tone_controls(ToneControlsProps::new(ORIGINAL).rewrites(ready())).model(v)
    });
    assert!(
        shows(&s, "Casual, longer"),
        "an out of range value shows the nearest stop"
    );
    act(&mut s, || v.set(ToneValue::new(0, 1)));
    assert!(shows(&s, "Formal, same length"));
}

#[test]
fn tone_controls_locks_the_pad_and_replace_while_disabled() {
    let applied: Log<String> = Log::default();
    let log = applied.clone();
    let (mut s, _) = rig(800, 400, (), move |_| {
        let log = log.clone();
        tone_controls(
            ToneControlsProps::new(ORIGINAL)
                .rewrites(ready())
                .disabled(true)
                .on_apply(move |t, _| log.borrow_mut().push(t)),
        )
    });
    click(&mut s, "tone-controls-pad");
    press(&mut s, NamedKey::ArrowLeft);
    assert!(shows(&s, "Neutral, same length"));
    click(&mut s, "tone-controls-apply");
    assert!(applied.borrow().is_empty());
}

#[test]
fn tone_controls_picks_by_drag_only_past_the_slop_and_a_plain_click_still_picks() {
    let (mut s, _) = rig(800, 400, (), |_| {
        tone_controls(ToneControlsProps::new(ORIGINAL).rewrites(ready()))
    });
    let b = bounds(&s, "tone-controls-pad").expect("pad");
    // A click near the left middle stop picks it.
    s.click(b.x + 22.0, b.y + b.height / 2.0);
    ok(s.settle());
    assert!(shows(&s, "Formal, same length"));
    // A drag to the right edge picks the stop it ends on.
    s.drag(
        (b.x + 22.0, b.y + b.height / 2.0),
        (b.x + b.width - 22.0, b.y + b.height / 2.0),
    );
    ok(s.settle());
    assert!(shows(&s, "Casual, same length"));
}
