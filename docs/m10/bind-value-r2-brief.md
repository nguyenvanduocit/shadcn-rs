# BIND-VALUE round 2: fix brief (orchestrator, 2026-12-01, engine lane, cap 3)

Read these:
- `docs/m10/bind-value-r1-codex.md`: FAIL, 1 IMPORTANT finding
- `docs/m10/bind-value-r1-claude.md`: FAIL, 1 IMPORTANT finding, which is issue 225/226
- D148(1) in `docs/decisions.tsv`, the architect's ruling

## 1. A write's base is the caller's current value (D148(1), Claude IMPORTANT)

The architect ruled that `UseModel::update` and `set` read the binding's current value for every `Bind` kind. There is no "as shown" snapshot and no turn-start snapshot. The proposal is the caller's current value with the edit applied. A snapshot would lose a same-turn update: that is React's stale-prop bug, and with several inputs in one turn it becomes the normal case here.

So the code path stays live. Make the rule explicit and tested:
- **A new test** in `once.rs`'s tests: `Bind::value(move || caller.get())`, with `on_change` writing back to `caller`, then two `update(+1)` calls in one `act`. `caller` must end at +2. Show that it fails against a snapshot variant.
- **The seeded callback generator:** its referee computes each proposal from the caller's current value at the moment of the update. Add sibling-order variation (model counter first or getter counter first), so the "base read live, not as shown" class is generated. Both orders must agree with the referee.
- **ADR-0026:** add one sentence to the bind table section: "a write's base is the binding's current value (D148)". This is a doc edit and needs no claim.
- **Out of your claims:** the `components.rs` integration assertion (21 becomes 23) belongs to K8-PORT, which applies it.

## 2. A getter must not write (Codex IMPORTANT)

`UseModel::set` reads the current value to skip equal writes. The getter runs in the handler's context (`once.rs:148`, `:165`), so a getter that writes a signal mutates live state silently. The repro is `Bind::value(move || { elsewhere.set(9); 4 })` followed by `model.set(4)`, which gives `elsewhere == 9`. The debug write check (`reactive/runtime.rs:1828`) returns early in that context.

**The rule.** A getter is a read. Wherever the engine invokes it, from a binding, `get`, `get_untracked`, `set`, `update` or the cold check, it runs in a read-only scope, so a write inside it is refused before mutation. The fault names the getter, the way a binding that writes is handled. This is the threat model: wrong app code gets a fault that names it, and the engine stays correct.

Reuse the existing read-only and phase mechanism. Do not invent a new one. If that needs `reactive/runtime.rs` (outside your claims), stop and ask once, naming every path you need.

**Test.** The Codex repro: after the fault, `elsewhere` is still 0, the fault names the getter, and the engine recovers.

Claude noted that a plain `text_bound` that writes a signal also raises no fault today. That is pre-existing and out of scope, unless the same read-only scope fixes it for free. Say which in the report.

## Rules

Same claims as round 1. Run only narrow tests, each plain and with `GUI_COLD_CHECK=1`:
- `--lib component`
- `--test seeded`

Also run `gui` clippy and fmt on your files. Add a "Round 2" section to `docs/m10/bind-value-r1-report.md`. Don't commit.
