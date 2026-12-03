//! Paste chip: a 37 line paste folded into a chip in the composer, sent with the message, and every state.

use std::time::Duration;

use gui::component::{each, once};
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, div};

use super::stack;
use crate::composer::{PromptInputProps, prompt_input, prompt_input_submit};
use crate::conversation::{
    PasteChipsOptions, PastedText, paste_chip, paste_chip_group, paste_chip_tray, use_paste_chips,
};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// A TypeScript helper, 37 lines.
pub const RETRY_TS: &str = "type RetryOptions = {
  attempts: number;
  baseMs: number;
  maxMs: number;
  retryOn: (status: number) => boolean;
};

const defaults: RetryOptions = {
  attempts: 5,
  baseMs: 200,
  maxMs: 4000,
  retryOn: (s) => s === 429 || s >= 500,
};

export async function withRetry<T>(
  run: () => Promise<Response>,
  options: Partial<RetryOptions> = {},
): Promise<T> {
  const o = { ...defaults, ...options };
  let attempt = 0;
  while (true) {
    const res = await run();
    if (res.ok) return (await res.json()) as T;
    if (!o.retryOn(res.status)) {
      throw new Error(`Request failed: ${res.status}`);
    }
    attempt += 1;
    const wait = Math.min(o.maxMs, o.baseMs * 2 ** attempt);
    await sleep(wait);
  }
}

function sleep(ms: number) {
  return new Promise((r) => setTimeout(r, ms));
}

// attempts is never read inside the loop
";

/// An nginx log, 11 lines.
pub const LOG: &str = "[error] 4127#0: *88 upstream timed out (110: Connection timed out) while reading response header
[error] 4127#0: *91 upstream timed out (110: Connection timed out) while reading response header
[warn] 4127#0: *92 an upstream response is buffered to a temporary file
[error] 4127#0: *97 upstream timed out (110: Connection timed out) while reading response header
[error] 4127#0: *98 no live upstreams while connecting to upstream
[error] 4127#0: *99 no live upstreams while connecting to upstream
[info] 4127#0: *101 client closed connection while waiting for request
[error] 4127#0: *104 upstream timed out (110: Connection timed out) while reading response header
[error] 4127#0: *108 no live upstreams while connecting to upstream
[warn] 4127#0: *110 upstream server temporarily disabled
[error] 4127#0: *112 upstream timed out (110: Connection timed out) while reading response header";

const SQL: &str = "-- Split the order totals by export batch
SELECT b.id, b.started_at, count(o.id) AS orders,
       sum(o.total) AS gross
FROM export_batches b
JOIN orders o ON o.batch_id = b.id
WHERE b.started_at > now() - interval '1 day'
GROUP BY b.id, b.started_at
ORDER BY b.started_at DESC;";

const JSON: &str = "{
  \"id\": \"evt_3Q8xLm2v\",
  \"type\": \"payout.failed\",
  \"data\": {
    \"amount\": 184200,
    \"currency\": \"eur\",
    \"failure_code\": \"account_closed\"
  }
}";

const CSV: &str = "date,merchant,gross,fee,net
2026-10-01,Padaria Lisboa,1840.20,52.10,1788.10
2026-10-01,Kaffeehaus Wien,920.00,26.40,893.60
2026-10-02,Padaria Lisboa,1702.75,48.30,1654.45
2026-10-02,Bodega Sur,610.00,17.70,592.30
2026-10-03,Kaffeehaus Wien,1011.40,29.10,982.30";

const PY: &str = "def load_payouts(path):
    rows = []
    with open(path) as f:
        for line in f:
            if not line.strip():
                continue
            rows.append(parse(line))
    return rows
";

const NOTES: &str = "Notes from the Thursday sync
Exports moved to the new queue on Monday.
Two merchants saw duplicate payouts.
Finance wants a report by Friday.
Next sync moves to 10:00.";

/// A label over its example.
fn labelled(label: &'static str, body: impl IntoElement) -> Div {
    stack(8.0)
        .min_width(0.0)
        .child(div().text_size(12.0).font_weight(500).opacity(0.6).child(label))
        .child(body)
}

/// A sent user message: its pastes, then its words in a bubble.
fn sent(pastes: Vec<PastedText>, words: String) -> Div {
    let c = use_chatcn();
    stack(6.0)
        .align_items(Align::End)
        .child(paste_chip_group(pastes))
        .child(
            div()
                .padding_x(16.0)
                .padding_y(10.0)
                .radius(move || c.get().radius.xl)
                .background(move || c.get().fill)
                .text_size(14.0)
                .child(gui::text(words)),
        )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        // The demo: a composer holding a folded paste, and the thread it sends into.
        let chips =
            use_paste_chips(PasteChipsOptions::default().initial(vec![PastedText::new("retry", RETRY_TS).at(Some(0))]));
        let thread = Signal::new(Vec::<(u64, Vec<PastedText>, String)>::new());
        let next = Signal::new(0_u64);
        let (c1, c2, c3) = (chips.clone(), chips.clone(), chips.clone());
        let props = PromptInputProps::default()
            .has_content(move || !c2.pastes().is_empty())
            .on_submit(move |submit| {
                let n = next.get_untracked();
                next.set(n.saturating_add(1));
                let pastes = c1.take();
                thread.update(|t| t.push((n, pastes, submit.text)));
            });
        let composer = prompt_input(props)
            .default_value("This helper never gives up when the gateway keeps returning 503. What am I missing?")
            .editor(chips.editor())
            .attachments(move || !c3.pastes().is_empty(), move || chips.tray())
            .actions(prompt_input_submit);
        let demo = stack(16.0)
            .width(640.0)
            .child(each(
                move || thread.get(),
                |m: &(u64, Vec<PastedText>, String)| m.0,
                |row| {
                    let (_, pastes, words) = row.with_item(Clone::clone);
                    sent(pastes, words)
                },
            ))
            .child(composer);
        // The states.
        let pasted = |id: &str, text: &str| PastedText::new(id, text);
        let two = prompt_input(PromptInputProps::default())
            .default_value("Why did the exports fail at 09:41?")
            .attachments(true, move || {
                paste_chip_tray(vec![pasted("log", LOG), pasted("sql", SQL)]).on_remove(|_| {})
            })
            .actions(prompt_input_submit);
        let threshold = use_paste_chips(PasteChipsOptions::default().min_lines(Some(4)));
        let (t1, t2) = (threshold.clone(), threshold.clone());
        let small = prompt_input(
            PromptInputProps::default()
                .placeholder("Paste 4 lines or more and they fold into a chip\u{2026}")
                .has_content(move || !t1.pastes().is_empty()),
        )
        .editor(threshold.editor())
        .attachments(move || !t2.pastes().is_empty(), move || threshold.tray())
        .actions(prompt_input_submit);
        let guesses = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(8.0)
            .child(paste_chip(pasted("json", JSON)).on_remove(|| {}))
            .child(paste_chip(pasted("csv", CSV)).on_remove(|| {}))
            .child(paste_chip(pasted("py", PY)).on_remove(|| {}))
            .child(paste_chip(pasted("notes", NOTES)).on_remove(|| {}));
        let states = div()
            .display(Display::Grid)
            .grid_columns(vec![gui::Track::Fr(1.0), gui::Track::Fr(1.0)])
            .column_gap(40.0)
            .row_gap(48.0)
            .width(pct(100.0))
            .child(labelled("Two pastes in the composer", two))
            .child(labelled(
                "In the sent message",
                sent(
                    vec![pasted("log", LOG)],
                    "Why did the exports fail at 09:41?".to_owned(),
                ),
            ))
            .child(labelled("Language guesses", guesses))
            .child(labelled("Threshold of 4 lines", small));
        page_frame(
            "Paste chip",
            "A long paste folds into a chip with its outline, a language guess and its line count; it goes out \
             with the message and opens as a preview.",
            [example("In a composer", demo), example("States", states)],
        )
    })
    .into_element()
}

/// The composer with its chip, the preview open, then the message sent.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(Duration::from_millis(250));
    s.frame("folded")?;
    crate::gallery::click_named(s, "paste-chip")?;
    s.wait(Duration::from_millis(250));
    s.frame("preview")?;
    s.press(gui::NamedKey::Escape, gui::Modifiers::default());
    s.wait(Duration::from_millis(250));
    crate::gallery::click_named(s, "send-button")?;
    s.wait(Duration::from_millis(250));
    s.frame("sent")?;
    Ok(())
}
