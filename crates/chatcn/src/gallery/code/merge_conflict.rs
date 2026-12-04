//! Merge conflict: three conflicts in a retry helper between main and an agent branch, the second merge still
//! arriving when the page opens. Then a merge the agent could not make, all resolved and marked, no conflicts,
//! loading, an error and read only.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{
    ConflictChoice, ConflictHunk, ConflictResolution, ConflictResolutions, MergeConflictProps, MergeSuggestion,
    merge_conflict,
};
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

fn ready(text: &str, why: &str) -> Option<MergeSuggestion> {
    Some(MergeSuggestion::Ready {
        text: text.to_owned(),
        why: why.to_owned(),
    })
}

fn conflicts(second_ready: bool) -> Vec<ConflictHunk> {
    vec![
        ConflictHunk::new(
            "signature",
            12,
            "export async function retryWithBackoff<T>(\n  run: () => Promise<T>,\n  { attempts = 5, base = 250 }: RetryOptions = {},\n): Promise<T> {\n",
            "export async function retryWithBackoff<T>(\n  run: () => Promise<T>,\n  { attempts = 4, base = 200, sleep = wait, random = Math.random }: RetryOptions = {},\n): Promise<T> {\n",
        )
        .scope("retryWithBackoff".to_owned())
        .suggestion(ready(
            "export async function retryWithBackoff<T>(\n  run: () => Promise<T>,\n  { attempts = 5, base = 250, sleep = wait, random = Math.random }: RetryOptions = {},\n): Promise<T> {\n",
            "Keeps main's budget of 5 attempts from 250 ms and adds the injected sleep and random from the branch.",
        )),
        ConflictHunk::new(
            "delay",
            21,
            "    const delay = base * 2 ** i * Math.random()\n    log.warn(\"payout retry\", { attempt: i + 1, delay })\n    await wait(delay)\n",
            "    await sleep(base * 2 ** i * random())\n",
        )
        .scope("retryWithBackoff".to_owned())
        .suggestion(if second_ready {
            ready(
                "    const delay = base * 2 ** i * random()\n    log.warn(\"payout retry\", { attempt: i + 1, delay })\n    await sleep(delay)\n",
                "Keeps main's warning and routes the wait through the injected sleep and random.",
            )
        } else {
            Some(MergeSuggestion::Loading)
        }),
        ConflictHunk::new(
            "options",
            40,
            "export interface RetryOptions {\n  attempts?: number\n  base?: number\n}\n",
            "export interface RetryOptions {\n  attempts?: number\n  base?: number\n  /** Injected in tests. */\n  sleep?: (ms: number) => Promise<void>\n  random?: () => number\n}\n",
        )
        .scope("RetryOptions".to_owned())
        .suggestion(ready(
            "export interface RetryOptions {\n  attempts?: number\n  base?: number\n  /** Injected in tests. */\n  sleep?: (ms: number) => Promise<void>\n  random?: () => number\n}\n",
            "main did not touch this interface since the branch point, so the branch's version is the whole change.",
        )),
    ]
}

fn labelled(p: MergeConflictProps) -> MergeConflictProps {
    p.ours_label("main".to_owned())
        .theirs_label("agent/retry-clock".to_owned())
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let merged = Signal::new(false);
        let completed = Signal::new(false);
        tick(Duration::from_millis(2_500), move || {
            merged.set(true);
            false
        });
        let demo = merge_conflict(move || {
            labelled(MergeConflictProps::new("src/payouts/retry.ts", conflicts(merged.get()))).completed(completed.get())
        })
        .on_complete(move |_| completed.set(true));
        let all: ConflictResolutions = conflicts(true)
            .iter()
            .map(|h| (h.id.clone(), ConflictResolution::new(ConflictChoice::Merge, h.text_for(ConflictChoice::Merge))))
            .collect();
        let failed = vec![
            ConflictHunk::new("lock", 8, "\"version\": \"2.4.0\",\n", "\"version\": \"2.5.0-rc.1\",\n")
                .scope("package.json".to_owned())
                .suggestion(Some(MergeSuggestion::Failed {
                    why: "both sides bumped the version on purpose, so a person has to pick the release.".to_owned(),
                })),
        ];
        let column = |items: Vec<Element>| {
            items.into_iter().fold(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .width(880.0),
                gui::Div::child,
            )
        };
        let states = column(vec![
            merge_conflict(labelled(MergeConflictProps::new("package.json", failed))).on_complete(|_| {}).into_element(),
            merge_conflict(labelled(MergeConflictProps::new("src/payouts/retry.ts", conflicts(true))).completed(true))
                .default_resolutions(all)
                .on_complete(|_| {})
                .into_element(),
            merge_conflict(MergeConflictProps::new("src/payouts/retry.ts", Vec::new())).into_element(),
            merge_conflict(MergeConflictProps::default().loading(true)).into_element(),
            merge_conflict(MergeConflictProps::default().error(Some(
                "The merge state could not be read. Run git status in the sandbox, then try again.".to_owned(),
            )))
            .on_retry(|| {})
            .into_element(),
            merge_conflict(labelled(MergeConflictProps::new("src/payouts/retry.ts", conflicts(true)).disabled(true)))
                .into_element(),
        ]);
        page_frame(
            "Merge conflict",
            "Merge conflicts one decision at a time: both sides, the agent's merge with its reasoning, and the choices.",
            [
                example("Merge conflict", div().width(880.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Keep ours on the first, wait for the second merge, use every merge, then mark the file resolved.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("open")?;
    click_named(s, "merge-conflict-keep-ours")?;
    s.frame("kept-ours")?;
    s.wait(Duration::from_millis(2_800));
    s.settle()?;
    click_named(s, "merge-conflict-use-all")?;
    s.frame("merged")?;
    click_named(s, "merge-conflict-complete")?;
    s.frame("resolved")?;
    Ok(())
}
