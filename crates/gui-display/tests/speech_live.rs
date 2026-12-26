//! The real recognizer of this Mac, opening nothing (ADR-0061): which
//! languages it knows on the device, and that a process with no usage keys,
//! as this one, is refused before the user is asked or a microphone opens.
//!
//! It asks for no permission, makes no recognition task and touches no
//! audio. A start is tried only once a check has said that the first key is
//! missing, which is what a start looks at first.
//!
//! `cargo test -p gui-display --features testing --test speech_live`

#[cfg(not(target_os = "macos"))]
fn main() {
    println!("speech_live: skipped (macOS only)");
}

#[cfg(target_os = "macos")]
fn main() {
    match run() {
        Ok(()) => println!("speech_live: PASS"),
        Err(why) => {
            eprintln!("speech_live: FAILED: {why}");
            std::process::exit(1);
        }
    }
}

#[cfg(target_os = "macos")]
fn run() -> Result<(), String> {
    use gui_display::speech::{
        Ask, Availability, EndReason, Heard, Language, Listen, Recognizer, Unavailable, UsageKey,
    };
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let expect = |what: &str, got: Vec<(u64, Heard)>, want: Vec<(u64, Heard)>| {
        println!("{what}: {got:?}");
        if got == want {
            Ok(())
        } else {
            Err(format!("{what}: {got:?}, not {want:?}"))
        }
    };
    // What this Mac says of each language. Which it has is the user's
    // choice, so it is shown; that one that does not exist is refused, holds.
    for language in [Language::VI_VN, Language::EN_US] {
        let refused = Recognizer::refuses_language(&language);
        println!("{} on this device: {refused:?}", language.tag());
    }
    let unknown = Recognizer::refuses_language(&Language::new("tlh-KX"));
    if unknown != Some(Unavailable::LanguageNotOnDevice) {
        return Err(format!("a language no recognizer has: {unknown:?}"));
    }

    let steps = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&steps);
    let mut recognizer = Recognizer::new(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
    });
    let missing = Unavailable::MissingUsageKey(UsageKey::Microphone);
    // Returns here, before a start is tried, if this process has the key.
    expect(
        "a check with no usage key",
        recognizer.ask(Ask::Check(1, Language::VI_VN), true),
        vec![(1, Heard::Available(Availability::Unavailable(missing.clone())))],
    )?;
    expect(
        "a start with no usage key",
        recognizer.ask(Ask::Start(2, Listen::new(Language::VI_VN)), true),
        vec![(2, Heard::Ended(EndReason::Unavailable(missing))), (2, Heard::Closed)],
    )?;
    for ask in [Ask::Stop(2), Ask::Cancel(2)] {
        expect("what comes after it", recognizer.ask(ask, true), Vec::new())?;
    }
    drop(recognizer);
    match steps.load(Ordering::SeqCst) {
        0 => Ok(()),
        n => Err(format!("{n} steps, though the system was asked nothing")),
    }
}
