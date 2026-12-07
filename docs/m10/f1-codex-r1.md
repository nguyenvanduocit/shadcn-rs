Codex Astra r1 on F1: FAIL 9
1. systemic: SlabId = two u32 → handles Send+Sync but slabs thread-local; two threads' first handles both (0,0); move A's to B, dispose → destroys B's state. engine.rs:362.
2. systemic: rolled-back handle becomes live again: rollback truncates appended slots / restores generations; `made` from fork test + next live alloc gets identical id; made.dispose() destroys it. engine.rs:549, virtual_list.rs:2986.
3. arch: unmounting opened select leaks parts + scroll state: detached scroll entry owns layout hook which captures Rc<Parts>; disposal relies on Parts::drop; slab keeps last strong ref → cycle. select.rs:790, scroll.rs:382.
4. arch: Views can supersede live work from a fork (spawn through captured live handle replaces recipe, advances request number, replaces job, wakes worker; rollback leaves live sort cancelled); creating Views in a fork starts a real thread. view.rs:286, 396, 430.
5. arch: dropping Views after list owner ended: Inner::drop calls list.end_loan() before closed+wake; checked write panics in debug → worker never told to shut down. view.rs:305, virtual_list.rs:761.
6. arch: reorder runs caller's `to` closure under slab borrow (entry mut + slab immut) → re-entrant list.len()/new list panics on RefCell. virtual_list.rs:1175, 802.
7. systemic: fork cost grows with history: fork insertion clones whole free list; first write clones whole since_lent backlog. engine.rs:507, 492; virtual_list.rs:249.
8. systemic: process_state lint blind spots: `static X: &Counter = &Counter::new()` with atomic inside passes; macro-generated `static $name` escapes. process_state.rs:305, 344.
9. long-term: thread ordinals never reclaimed; 20 bits ≈ 12 days at one new thread/s, then panic. engine.rs:653.
Nit: Members registry reason stale (detached layout skips joining/notify). process_state.rs:150, write.rs:374, 440.
