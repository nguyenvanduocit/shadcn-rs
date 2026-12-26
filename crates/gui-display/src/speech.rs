//! Speech to text on the device (ADR-0061): what is asked of the system's
//! recognizer and what it says back, and the rules for what it heard. No
//! audio leaves the device.
//!
//! What was said is private. The `Debug` of a [`Heard`] gives only how long
//! its words are, so they reach no log line.

use std::borrow::Cow;
use std::fmt;
use std::time::Duration;

/// The language spoken, by its BCP 47 tag.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Language(Cow<'static, str>);

impl Language {
    /// Vietnamese.
    pub const VI_VN: Self = Self(Cow::Borrowed("vi-VN"));
    /// English, as spoken in the United States.
    pub const EN_US: Self = Self(Cow::Borrowed("en-US"));

    /// The language of a tag with its region, as `fr-FR`.
    pub fn new(tag: impl Into<Cow<'static, str>>) -> Self {
        Self(tag.into())
    }

    /// Its tag.
    #[must_use]
    pub fn tag(&self) -> &str {
        &self.0
    }
}

/// What a session listens for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listen {
    /// The language spoken.
    pub language: Language,
    /// How much audio it takes before it ends by itself: a minute unless
    /// set. Apple plans for a minute a session at most, and whether that
    /// holds on the device is not known: past it the recognizer may end the
    /// session first, as [`EndReason::Failed`] with the words heard so far.
    pub limit: Duration,
    /// Names and terms to favour, each a word or two. The first hundred
    /// count.
    pub phrases: Vec<String>,
}

impl Listen {
    /// Listen for `language`, for a minute at most.
    #[must_use]
    pub fn new(language: Language) -> Self {
        Self {
            language,
            limit: Duration::from_secs(60),
            phrases: Vec::new(),
        }
    }
}

/// Whether a session could listen now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Availability {
    /// It could, and the user is asked nothing.
    Ready,
    /// It could once the user allows it: the system asks as the first
    /// session starts.
    WillAsk,
    /// It could not.
    Unavailable(Unavailable),
}

/// Why no session can listen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// The user refused the microphone, or a profile keeps it from them.
    MicrophoneDenied,
    /// The user refused speech recognition.
    SpeechDenied,
    /// A profile or parental controls keep speech recognition from the user.
    SpeechRestricted,
    /// This device cannot recognize the language itself.
    LanguageNotOnDevice,
    /// The recognizer says that it cannot now.
    RecognizerNotReady,
    /// There is no microphone.
    NoInputDevice,
    /// Another session listens.
    Busy,
    /// The app's `Info.plist` lacks this key, which says why the app listens.
    MissingUsageKey(UsageKey),
    /// This system has no recognizer that gui knows.
    Unsupported,
}

/// A key an app's `Info.plist` must have to listen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageKey {
    /// `NSMicrophoneUsageDescription`.
    Microphone,
    /// `NSSpeechRecognitionUsageDescription`.
    SpeechRecognition,
}

impl UsageKey {
    /// The key as the `Info.plist` has it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Microphone => "NSMicrophoneUsageDescription",
            Self::SpeechRecognition => "NSSpeechRecognitionUsageDescription",
        }
    }
}

/// Why a session ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EndReason {
    /// The app stopped it.
    Stopped,
    /// It took all the audio of [`Listen::limit`].
    Limit,
    /// The app went to the background, or its window was hidden or closed.
    Background,
    /// A call or another app took the microphone (iOS).
    Interrupted,
    /// The microphone went away or changed.
    InputChanged,
    /// It never listened.
    Unavailable(Unavailable),
    /// The recognizer gave up: its error's domain and code, never its
    /// message, which may quote what was said.
    Failed(String),
}

/// What is asked of the system, each under its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Whether a session could listen for the language: asks the user
    /// nothing and opens nothing. Answered by [`Heard::Available`].
    Check(u64, Language),
    /// Listen. Any session before it has ended or been cancelled.
    Start(u64, Listen),
    /// Close the microphone and give the last words, then
    /// [`Heard::Ended`].
    Stop(u64),
    /// Close the microphone and say no more of it.
    Cancel(u64),
}

impl Ask {
    /// The answer of a system with no recognizer.
    #[must_use]
    pub fn unsupported(&self) -> Option<(u64, Heard)> {
        match self {
            Self::Check(id, _) => Some((
                *id,
                Heard::Available(Availability::Unavailable(Unavailable::Unsupported)),
            )),
            Self::Start(id, _) => Some((*id, Heard::Ended(EndReason::Unavailable(Unavailable::Unsupported)))),
            Self::Stop(_) | Self::Cancel(_) => None,
        }
    }
}

/// What the system says of one number.
#[derive(Clone, PartialEq)]
pub enum Heard {
    /// The answer to [`Ask::Check`].
    Available(Availability),
    /// Sound arrives: the session listens.
    Listening,
    /// Every word heard so far, the ones before it corrected.
    Text(String),
    /// How loud it is, 0 to 1.
    Level(f32),
    /// The session ended; nothing comes after it.
    Ended(EndReason),
}

impl fmt::Debug for Heard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Available(availability) => f.debug_tuple("Available").field(availability).finish(),
            Self::Listening => f.write_str("Listening"),
            Self::Text(text) => write!(f, "Text({} characters)", text.chars().count()),
            Self::Level(level) => f.debug_tuple("Level").field(level).finish(),
            Self::Ended(why) => f.debug_tuple("Ended").field(why).finish(),
        }
    }
}

/// The words of a session, from a recognizer that gives the whole text again
/// with each result, but after a pause may start over with the new words
/// alone (seen on macOS by gpui-kit, ADR-0061).
#[derive(Default)]
pub struct Transcript {
    /// The words before the recognizer last started over.
    kept: String,
    /// Its last result.
    last: String,
    /// Whether that result ended with a pause.
    paused: bool,
}

impl Transcript {
    /// Take a result, and whether it ended with a pause.
    pub fn take(&mut self, result: &str, paused: bool) {
        // One with no words says nothing of those before it.
        if result.is_empty() {
            return;
        }
        if self.paused && starts_over(&self.last, result) {
            self.kept = joined(&self.kept, &self.last);
        }
        result.clone_into(&mut self.last);
        self.paused = paused;
    }

    /// Every word heard.
    #[must_use]
    pub fn text(&self) -> String {
        joined(&self.kept, &self.last)
    }
}

/// Whether `next` starts over instead of going on from `last`, which it may
/// correct as it does: they then begin with less than half of `last` in
/// common.
fn starts_over(last: &str, next: &str) -> bool {
    fn letters(text: &str) -> impl Iterator<Item = char> {
        text.chars().flat_map(char::to_lowercase)
    }
    let common = letters(last).zip(letters(next)).take_while(|(a, b)| a == b).count();
    common.saturating_mul(2) < letters(last).count()
}

/// `a` and `b` with a space between them where their scripts have one.
fn joined(a: &str, b: &str) -> String {
    let space = match (a.chars().next_back(), b.chars().next()) {
        (Some(before), Some(after)) => {
            !before.is_whitespace()
                && !after.is_whitespace()
                && !matches!(after, ',' | '.' | '?' | '!' | ';' | ':' | ')')
                && !unspaced(before)
                && !unspaced(after)
        }
        _ => false,
    };
    format!("{a}{}{b}", if space { " " } else { "" })
}

/// Whether `c` is of a script written with no spaces: Chinese and Japanese,
/// with their punctuation.
fn unspaced(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF00}'..='\u{FFEF}')
}

/// How loud `samples` (each -1 to 1) are, 0 to 1: a quiet room is 0, speech
/// near the microphone most of the way up.
#[must_use]
pub fn level(samples: impl Iterator<Item = f32>) -> f32 {
    /// The levels shown as 0 and as 1, in decibels below the loudest.
    const QUIET: f32 = -50.0;
    const LOUD: f32 = -10.0;
    let (sum, count) = samples.fold((0.0_f32, 0.0_f32), |(sum, count), s| (sum + s * s, count + 1.0));
    let decibels = 10.0 * (sum / count.max(1.0)).log10();
    if decibels.is_finite() {
        ((decibels - QUIET) / (LOUD - QUIET)).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(results: &[(&str, bool)]) -> String {
        let mut words = Transcript::default();
        for (result, paused) in results {
            words.take(result, *paused);
        }
        words.text()
    }

    #[test]
    fn words_from_before_a_restart_are_kept_and_corrections_are_not_doubled() {
        let restarted = [("xin", false), ("xin chào", true), ("hôm", false), ("hôm nay", true)];
        assert_eq!(heard(&restarted), "xin chào hôm nay");
        // The same words go on after a pause, with a capital and a word mended.
        let went_on = [("xin chao bạn", true), ("Xin chào bạn. Hôm nay", false)];
        assert_eq!(heard(&went_on), "Xin chào bạn. Hôm nay");
        // With no pause a result replaces the last, however different.
        assert_eq!(heard(&[("recognise", false), ("wreck a nice", false)]), "wreck a nice");
        // A last result with no words loses none.
        assert_eq!(heard(&[("xin chào", false), ("", true)]), "xin chào");
        assert_eq!(heard(&[("今天很好。", true), ("明天", false)]), "今天很好。明天");
    }

    #[test]
    fn a_level_is_a_number_from_0_to_1() {
        assert_eq!(level([].into_iter()), 0.0);
        assert_eq!(level([0.0; 480].into_iter()), 0.0);
        assert_eq!(level([1.0; 480].into_iter()), 1.0);
        assert_eq!(level([f32::NAN].into_iter()), 0.0);
        let speech = level([0.05; 480].into_iter());
        assert!((0.3..0.8).contains(&speech), "{speech}");
    }

    #[test]
    fn what_was_said_is_not_in_a_debug_text() {
        let text = format!("{:?}", Heard::Text("bí mật".to_owned()));
        assert_eq!(text, "Text(6 characters)");
    }
}
