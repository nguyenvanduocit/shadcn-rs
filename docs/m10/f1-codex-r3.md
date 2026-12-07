Codex Astra r3 on F1: FAIL 7 (LOANS fork-range ids confirmed working)
1. arch: reorder_with loop: mapping of loan A takes loan B and adjusts a row; A's next iteration take()s B's note; A returns Err but B commits its stale snapshot → adjustment undone. Ownership check guards only the final swap; each take() unguarded. virtual_list.rs:954.
2. arch: mapping during anchor mapping (after heights committed) splices → outer writes stale anchor, returns Ok; splice during measurement mapping → Err but rejected loan stays active, notes accumulate. Need one commit decision after all callbacks. virtual_list.rs:969, 1379.
3. systemic: other public handles mint ids from restored counters: TimerId (clock.rs:430), Registration (holder.rs:33), FocusHandle (focus.rs:179), NodeRef (access.rs:88) → a fork's retained TimerId cancels a later live timer.
4. arch: focus handoff: live hand_on queued, fork hand_on overwrites Cell inside Rc<FocusRoot>; rollback restores the same Rc → live request lost. focus.rs:27, 124.
5. arch: mapping alternating a row height ±1 → reorder_with loops forever; need bounded refusal that preserves heights and ends the loan. virtual_list.rs:953.
6. systemic: HANDLES policy matched by bare type name; unrelated `struct State(Rc<Cell<u64>>)` elsewhere passes. Qualify by defining path. process_state.rs:1008.
7. long-term: Outcome::Failed (comparator panic) after list disposal returns before disposal check → recipe snapshot + comparator retained. view.rs:384, 451.
