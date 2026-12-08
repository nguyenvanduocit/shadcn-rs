use super::{InlineSlot, Paragraph, Run};
use crate::style::TextCase;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::sync::Arc;

struct Cached {
    source: String,
    case: TextCase,
    runs: Vec<Run>,
    boxes: Vec<InlineSlot>,
    display: Arc<DisplayText>,
    used: u64,
}

#[derive(Default)]
pub(super) struct CaseCache(foldhash::HashMap<u64, Cached>);

impl CaseCache {
    pub fn get(&mut self, p: Paragraph<'_>, case: TextCase, frame: u64) -> Option<Arc<DisplayText>> {
        if case == TextCase::None && p.runs.iter().all(|r| r.text.case == TextCase::None) {
            return None;
        }
        let mut key = std::collections::hash_map::DefaultHasher::new();
        p.content.hash(&mut key);
        case.hash(&mut key);
        for run in p.runs {
            run.range.hash(&mut key);
            run.text.case.hash(&mut key);
        }
        let hash = key.finish();
        if let Some(cached) = self.0.get_mut(&hash)
            && cached.case == case
            && cached.source == p.content
            && cached.runs == p.runs
            && cached.boxes == p.boxes
        {
            cached.used = frame;
            return Some(cached.display.clone());
        }
        let display = Arc::new(DisplayText::new(p, case));
        self.0.insert(
            hash,
            Cached {
                source: p.content.to_owned(),
                case,
                runs: p.runs.to_vec(),
                boxes: p.boxes.to_vec(),
                display: display.clone(),
                used: frame,
            },
        );
        Some(display)
    }

    pub fn end_frame(&mut self, frame: u64) {
        self.0.retain(|_, entry| frame.saturating_sub(entry.used) < 2);
    }
}

/// UTF-8 boundaries in both spellings. Even an equal-length replacement
/// can have different caret stops (ß and SS both occupy two bytes).
pub(super) struct DisplayText {
    pub content: String,
    edits: Vec<CaseEdit>,
    /// Multi-scalar source graphemes whose display spelling changed.
    /// Run styling still uses scalar offsets within these graphemes.
    graphemes: Vec<CaseEdit>,
    pub(super) source_graphemes: std::sync::OnceLock<super::ranges::GraphemeCheckpoints>,
    runs: Vec<Run>,
    boxes: Vec<InlineSlot>,
}

impl DisplayText {
    fn new(p: Paragraph<'_>, base: TextCase) -> Self {
        let has = |case| base == case || p.runs.iter().any(|r| r.text.case == case);
        let mut analysis = parley_engine::Analysis::new();
        if !p.content.is_ascii() || has(TextCase::Capitalize) {
            parley_engine::Analyzer::new().analyze(
                p.content,
                &Default::default(),
                &mut analysis,
                &parley_engine::AnalysisDataSources::new(None),
            );
        }
        // Final sigma depends on surrounding characters. Its scalar count
        // equals the isolated mapping, so both iterators advance together.
        let lower = has(TextCase::Lower).then(|| p.content.to_lowercase());
        let mut lower_chars = lower.as_deref().unwrap_or("").chars();
        let mut content = String::with_capacity(p.content.len());
        let mut edits = Vec::new();
        let mut graphemes = Vec::new();
        let mut cluster = (0, 0);
        let mut runs = p.runs.iter().peekable();
        let mut word_initial = true;
        for (index, (at, ch)) in p.content.char_indices().enumerate() {
            while runs.next_if(|r| r.range.end <= at).is_some() {}
            let case = runs
                .peek()
                .filter(|r| r.range.contains(&at))
                .map_or(base, |r| r.text.case);
            let start = content.len();
            let mut lowered = lower_chars.by_ref().take(ch.to_lowercase().count());
            word_initial |= analysis.char_info().get(index).is_some_and(|i| i.is_word_boundary());
            let initial = word_initial && ch.is_alphanumeric();
            if initial {
                word_initial = false;
            }
            match case {
                TextCase::Upper => content.extend(ch.to_uppercase()),
                TextCase::Lower => content.extend(&mut lowered),
                TextCase::Capitalize if initial && ch.is_lowercase() => {
                    let mut buf = [0; 4];
                    content.push_str(
                        &icu_casemap::CaseMapper::new().titlecase_segment_with_only_case_data_to_string(
                            ch.encode_utf8(&mut buf),
                            &icu_locale_core::LanguageIdentifier::UNKNOWN,
                            Default::default(),
                        ),
                    );
                }
                _ => content.push(ch),
            }
            lowered.for_each(drop);
            let next = at.saturating_add(ch.len_utf8());
            if analysis
                .char_info()
                .get(index.saturating_add(1))
                .is_none_or(|i| i.is_grapheme_start())
            {
                if cluster.0 < at && p.content.get(cluster.0..next) != content.get(cluster.1..) {
                    graphemes.push(CaseEdit {
                        source: cluster.0..next,
                        display: cluster.1..content.len(),
                    });
                }
                cluster = (next, content.len());
            }
            if content.len().saturating_sub(start) != ch.len_utf8()
                || content.get(start..).is_some_and(|s| s.chars().nth(1).is_some())
            {
                edits.push(CaseEdit {
                    source: at..at.saturating_add(ch.len_utf8()),
                    display: start..content.len(),
                });
            }
        }
        let mut result = Self {
            content,
            edits,
            graphemes,
            source_graphemes: std::sync::OnceLock::new(),
            runs: p.runs.to_vec(),
            boxes: p.boxes.to_vec(),
        };
        for run in &mut result.runs {
            run.range = to_display(&result.edits, run.range.start)..to_display(&result.edits, run.range.end);
        }
        for slot in &mut result.boxes {
            slot.at = to_display(&result.edits, slot.at);
        }
        result
    }

    pub fn paragraph(&self) -> Paragraph<'_> {
        Paragraph {
            content: &self.content,
            runs: &self.runs,
            boxes: &self.boxes,
        }
    }

    pub fn display(&self, source: usize) -> usize {
        to_display(&self.edits, source)
    }

    pub fn needs_source_mapping(&self) -> bool {
        !self.edits.is_empty() || !self.graphemes.is_empty()
    }

    pub fn source(&self, display: usize, forward: bool) -> usize {
        let count = self.graphemes.partition_point(|edit| edit.display.start < display);
        if let Some(edit) = self.graphemes.get(..count).and_then(|p| p.last())
            && display < edit.display.end
        {
            return if forward { edit.source.end } else { edit.source.start };
        }
        self.source_scalar(display, forward)
    }

    pub fn source_scalar(&self, display: usize, forward: bool) -> usize {
        translate(&self.edits, display, forward, |edit| (&edit.display, &edit.source))
    }
}

struct CaseEdit {
    source: Range<usize>,
    display: Range<usize>,
}

fn to_display(edits: &[CaseEdit], at: usize) -> usize {
    translate(edits, at, false, |edit| (&edit.source, &edit.display))
}

/// Between substitutions the bytes advance one-for-one. Inside a
/// substitution movement selects the boundary in its direction of travel.
fn translate(
    edits: &[CaseEdit],
    at: usize,
    forward: bool,
    ranges: impl Fn(&CaseEdit) -> (&Range<usize>, &Range<usize>),
) -> usize {
    let count = edits.partition_point(|edit| ranges(edit).0.start < at);
    let Some(last) = edits.get(..count).and_then(|prefix| prefix.last()) else {
        return at;
    };
    let (from, to) = ranges(last);
    if at < from.end {
        if forward { to.end } else { to.start }
    } else {
        to.end.saturating_add(at.saturating_sub(from.end))
    }
}
