Codex Astra r2 on F1: FAIL 8
1. systemic: IdLeases::next checks the fork flag only when leasing a block → within a block a fork issues the next live id (7), rollback restores 6, live issues 7 again → two Bytes with different payloads equal. Existing content-id test asserts the collision. engine.rs:733, 1380; chunk/mod.rs:179.
2. arch: Heights loan identified by per-list counter + shape, both restored by rollback → a fork's retained loan matches a later live loan at the same shape; reorder_with accepts the fork's heights and consumes the live loan. virtual_list.rs:829, 887.
3. arch: Inner::drop of a fork-created Views ends the list's current loan even if it never requested one → cancels a live request. view.rs:319, 858.
4. arch: worker delivery after list disposed → owner-facing reorder_with panics (debug); release resubmits the recipe forever (refusal treated as shape change). view.rs:386, 401.
5. arch: reorder_with validates before the caller's mapping; mapping takes a new loan; outer resumes, clears s.lent, installs superseded result. virtual_list.rs:904, 910.
6. systemic: Noted shared vector at capacity → fork's first append grows (copies) the whole allocation; rollback keeps the bigger buffer. virtual_list.rs:374, 2939.
7. long-term: rollback re-pushes a slot with exhausted generation (MAX) → second fork issues MAX, rollback, live issues MAX again → alias. engine.rs:467, 629.
8. systemic: lint skips Rc<dyn Trait> (stateful trait objects) and statics named `_COUNTER`. process_state.rs:778, 358.
Common root (my merge): identity minted by state that rollback restores (id cursor, loan counter, generation, free list) — anything a fork mints must be unforgeable by later live code; plus loan ownership not carried by the holder.
