# ANNOUNCE round 1: brief (engine lane, cap 3)

Decision D160 (architect, `docs/decisions.tsv`). Read it first.

## Goal

Live announcements are a queue that the engine owns per window. They are not view nodes. Today each toast announcement mounts a layout node, a paint node, a control scope and 2 signals. That is about 460 UI-thread allocations in stress "Burst 30" (D156, TOAST-ALLOC).

## API (`gui::access`)

```rust
pub enum Live { Polite, Assertive }
pub fn announce(text: impl Into<SharedString>, politeness: Live) -> Announcement;
#[must_use] pub struct Announcement { .. }
impl Announcement { pub fn label(self, label: impl Into<SharedString>) -> Self; }
```

- **Ownership.** The handle belongs to the current scope. Dropping it, or disposing the scope, withdraws the announcement. This matches Reka `ToastAnnounce.vue`'s cancel-on-dispose.
- **Label.** `label` sets the provider label that is read before the text.

## Engine side

- **Live regions.** Each window keeps one hidden live-region node per politeness, at the end of its AccessKit tree.
- **Children.** Each announcement is one child with a fresh, stable id from a per-window counter. Children keep call order and are sent as an access delta (ADR-0021).
- **Withdrawal.** An announcement is withdrawn when its handle drops, or after a timeout. Read the timeout from `gui::clock` so replay stays deterministic.
- **No view cost.** No layout, paint, scope or signal per announcement.
- **Updates.** An update is a new `announce`, with a fresh identity (ADR-0025).
- **Multiple windows.** The queue is per window. Flutter's single global announce breaks with several windows (`references/flutter/packages/flutter/lib/src/semantics/semantics_service.dart:64`).

## Engine lane

1. **Research note** in `docs/research-2026-12-01-announce.md`. Cover Flutter `SemanticsService.announce`, AccessKit live regions, and React Aria `LiveAnnouncer` if you can find it. Include their failure reports: duplicate speech, speech lost on re-render, multi-window.
2. **Red tests first**, for each failure class this touches:
   - disposal mid-flight, so a withdrawn announcement never speaks;
   - a late write after dispose;
   - re-entry, meaning `announce` from inside a handler during a turn;
   - two windows;
   - fork and cold isolation, so a cold frame never announces;
   - replay determinism of ids and timeouts;
   - no per-frame work while idle;
   - the cost of one announcement, with no layout or paint nodes and no scope.
3. **Access generator.** Extend it with seeded announce/drop/timeout steps, and use the AccessKit tree as an independent referee. Show that a broken variant fails it.
4. **Do not migrate the toaster.** TOAST-ALLOC does that in its next round.

## Claims

Yours: `crates/gui/src/access.rs`, `crates/gui/src/access/` (tests and bound), plus your docs. If you need the window/app or engine files, ask once and list every path.

Write `docs/m10/announce-r1-report.md`. Don't commit.
