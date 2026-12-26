## Findings

Five IMPORTANT findings from static review. I did not build, run tests, or edit files. The triggers below are traced from the code, so they remain unverified by execution under AGENTS.md’s reproduction rule.

1. **IMPORTANT — A panicking effect can lose `Ended` and make live execution disagree with replay.**  
   `crates/gui/src/window.rs:1288`, `crates/gui/src/speech.rs:303–320`, `crates/gui/src/reactive/runtime.rs:3569–3582`

   **Trigger:** Start a session. Register an effect that panics when the phase returns to Idle. The platform answers Unsupported. `end()` removes the session, then `show()` flushes the effect before `ended.post()`. Live `Said::Speech` delivery has no enclosing engine turn, so the flush opens its own turn and propagates the panic before the post. The session is already gone. Replay and `Scenario::speech` have an enclosing engine turn that collects the panic.

   **Fix:** Deliver live speech through the owning pipeline’s engine turn, matching `app.rs:3976` and `3985`. Ensure posting the terminal result survives a panicking phase observer.

2. **IMPORTANT — Malformed speech records expose the transcript in parser errors.**  
   `crates/gui/src/compositor/input_log.rs:539,568,1053–1059`

   **Trigger:** Parse a truncated recording containing `50 speech 1 text "bí mật` with its closing quote missing. `tokens()` reports an unterminated string. The outer `fail` closure appends the entire original line, including the spoken words. This also defeats `parse_heard()`’s deliberate attempt to avoid quoting the payload.

   **Fix:** Sanitize speech records at the outer parser error boundary, including tokenization failures. Retain the line number and a safe diagnostic without incorporating the original line or arbitrary speech tokens.

3. **IMPORTANT — A disposed owner can still produce `Ended` through a re-entrant cleanup.**  
   `crates/gui/src/speech.rs:143–148,186–194,303–320`, `crates/gui/src/reactive/runtime.rs:832–835,883–885,2053–2086`

   **Trigger:** Create an `Ended` port in a surviving parent scope. In a child scope, register a cleanup that calls `stop()` through a captured handle slot, then create the dictation and start it. Dispose the child while Asking. Its signals are disposed before the queued cleanups run. The earlier cleanup calls `stop()` while the session remains in `SESSIONS`. `end()` removes it, `show()` returns because the phase signal is dead, and the parent port receives `Ended(Stopped)`. The dictation’s release callback subsequently finds nothing.

   **Fix:** Treat a dead dictation owner as cancellation at the terminal transition itself. Remove the session, cancel any outstanding platform work, and suppress the post regardless of cleanup order.

4. **IMPORTANT — A pending Busy rejection can prevent a legitimate new session.**  
   `crates/gui/src/speech.rs:163–179`, `crates/gui/tests/speech.rs:76–90`

   **Trigger:** Within one turn, start A, start B, cancel A, then restart A before B’s zero-delay Busy timer runs. B has never asked the platform to listen, yet its presence in `SESSIONS` makes the second A start Busy. The platform receives `Start(A), Cancel(A)` and no replacement Start.

   **Fix:** Determine microphone occupancy from sessions that actually claimed the platform, using `asked`. Keep pending Busy answers separate from that occupancy decision.

5. **IMPORTANT — The referee accepts missing Stop requests and repeats the Busy bug.**  
   `crates/gui/tests/speech.rs:80,112–120,178–195,329–338`

   **Trigger:** Consider a broken implementation with `ask(Ask::Stop(id))` removed from `speech.rs:192`. The referee still enters Finishing and schedules its deadline. `Platform::take()` validates a Stop only when one arrives. Its `open` value remains unchanged whether Stop arrived or not. A subsequent platform end or timeout Cancel satisfies the remaining assertions. Separately, the referee computes Busy using the same `!runs.is_empty()` rule as production, accepting finding 4.

   **Fix:** Independently model microphone ownership and required outgoing requests. Assert the ordered requests after each action, including the mandatory Stop when Listening becomes Finishing. Demonstrate that deleting Stop and admitting a spurious Busy rejection both fail the referee.

## Classes checked without another finding

| Failure classes | Result from reading |
|---|---|
| 2, 4, 8 — Re-entry, ordering, identity | Session removal precedes terminal callbacks. Late results for removed IDs cannot end a replacement session. Start is queued before phase observers can cancel it. |
| 3, 15 — Disposal and owner gates | Ordinary release cancels an outstanding request. Timer callbacks use the dictation’s owner. The cleanup-order exception is finding 3. |
| 5 — Value assumptions | Nonfinite levels become zero, finite levels are clamped, and transcript corrections retain the latest text. |
| 12, 38 — Fork isolation and replay | Fresh fork-local registries, refusal of fork starts/checks, replay suppression of asks, and fresh replay-thread numbering look sound. The live turn discrepancy is finding 1. |
| Privacy and serialization | `Heard::Text` and `Ended` debug formatting reveal character counts. Redaction replaces every character uniformly. Valid quoted text, escapes, availability variants, and terminal reasons have matching encoders and decoders. |
| Stop, limit, interruption and late timers | The single removal point prevents duplicate terminal delivery in ordinary orders. A finishing session retains its latest text and resolves as Stopped. |

I excluded the accepted step-2 platform cancellation on window close. Exact-content replay logs intentionally retain speech under ADR-0061. The privacy assessment distinguishes those recordings from diagnostics and redacted reports.

The project’s `.claude/skills/review/SKILL.md` was absent, so I used the supplied AGENTS.md, ADR, and failure-class checklist directly.