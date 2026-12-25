# T-401: EFFECT-LOST-WRITES
> An effect that writes a signal behind a computed it read keeps hearing that signal.

- **priority**: high
- **effort**: S

## Criteria
- [x] Scenario: Every outside write reaches the effect
  - Given an effect that reads a computed over a signal and writes that signal itself
  - When the signal is written five times from outside
  - Then the effect runs after each write, plain and with GUI_COLD_CHECK=1

## Notes

- lane: critical
- status: done
- round: 2
- note: Cove's board has this as T-094. Reproduced there on 2026-12-22: five outside writes ran the effect 0 times.
- note: reactive/runtime.rs has had no commit since bf9beded (2026-12-16), so it is most likely still there at a96aefa3.
- note: #528 may be the same fault; not confirmed. It moved to REACTIVE-NITS: its test is in the chatcn crate, which is not in this repo.
- note: done 2026-12-26 (D526, docs/research-2026-12-25-t094.md). Test: an_effect_writing_twice_behind_a_computed_it_read_hears_the_next_writes, plain and cold. What the reviews left is #1202 to #1205 on REACTIVE-NITS.

### Open issues
