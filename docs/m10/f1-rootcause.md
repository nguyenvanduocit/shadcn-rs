# F1 — why 14 rounds did not converge, and the design that ends it

## What the rounds found
Rounds 9–14 found 4–7 important bugs each. Every one had the same shape: a PoC declares a user type whose engine-invoked hook — Drop, Hash, Eq, Clone, init, a panic payload's Drop, a release job — does something adversarial. The hook panics, writes or reads engine state, or runs re-entrantly, at some moment inside the fork machinery (entry, drain, restore, release, arbitration). Each round fixed the moments it was shown. The next round found new hooks or new moments. engine.rs grew to 4,079 lines. The round-13 fault harness ran 7,936 cases and found nothing, yet review r14 then found 7 more, because the harness enumerated the hooks we had already thought of.

## Root cause (first principles + inversion)
- **The surface is too broad for its one user.** ADR-0028 has one user, the Check: rebuild from sources, lay out, paint, compare, discard. It "runs no handler, no effect, no hook, no timer, no cleanup". But the mechanism exposes a general-purpose transactional memory for ARBITRARY Rust types. It has public `engine_local!` with any type, generic `ForkMap<K, V>` / `ForkSlab<T>` with user K/V/T, public `in_cold_frame(any closure)`, and public `when_live(any closure)`.
- **That surface is unbounded.** Every trait a user type can implement is a hook the engine may call at an inconvenient moment. A reviewer can always write one more adversarial type. Patching moments can never converge on an unbounded surface. This is whack-a-mole, Goodhart on "review passes".
- **Production needs a closed set.** Production code uses exactly this:
  - keys: `u64`, `TypeId` (engine-defined Hash/Eq);
  - values: (), u64, NodeFlags, Bounds, WindowFocus, engine `State` structs, `Store` (sonner), `Rc<dyn Any>` (GLOBAL provide/inject), `MemoBox`;
  - forks: the Check (app.rs) plus tests;
  - releases: list/view.rs only.

## Mental models applied
1. **Minimal trusted base (seL4, capability design).** Shrink what the engine must be correct for to the closed set it actually serves. Every hook the engine calls on a type must be engine-defined.
2. **Make illegal states unrepresentable (type-driven design).** Bound the generics with sealed traits, so an adversarial key/value is a compile error, not a runtime case to recover from.
3. **Fail-stop for faults in engine-invoked hooks.** Precedents: Rust std aborts on a panic during unwinding; std collections leak on panic ("leak amplification", Vec::drain); Erlang "let it crash". After the first fault in a bookkeeping hook, the engine stops running user code for that fork. It leaks what remains (memory-safe, no user code) and restores live state by moves. Recovery is promised only for the fork BODY, which is the code the Check deliberately runs. It is not promised for a destructor that panics during cleanup.
4. **One oracle for semantics (differential / model-based testing: QuickCheck state machines, Csmith).** "The fork behaves like live" is a single property. Test it with random operation sequences against a plain std model, instead of enumerating cases by hand.
5. **Compose snapshots.** StateRecords are engine-owned types. Discard abandons records without user code, because a GC drops them. The Rust analogue of "abandon without user code" is: values are engine-typed (no user Drop), or user-owned values are leaked or dropped live by their owner, never by the fork machinery mid-teardown.
6. **Simplest mechanism that meets the guarantee (AGENTS.md).** Extra complexity must buy a guarantee. Most of the drain loop, arbitration and stand-in rounds exist only to survive adversarial hooks that a sealed surface makes impossible.

## Design (closes the class by construction)
D1. **Sealed keys.** `ForkMap<K, V>` requires `K: ForkKey`, a sealed trait implemented only for `u64`, `u32`, `TypeId` and engine id newtypes. No user Hash/Eq ever runs inside the engine. This closes r13#1 (Hash at restore) and r14#6 (equal-but-different keys) as compile errors.
D2. **Values: inert or owned.** `V: ForkValue`:
   - (a) inert data: `Copy` types, which cannot implement Drop and are copied bitwise without calling Clone; or engine structs that derive a sealed `Inert` marker checked by a derive or a lint;
   - (b) `Owned` values that hold user objects (`Rc<dyn Any>`, sonner `Store`, `MemoBox`, `OpenTooltip`). The fork never clones these. A fork write puts a NEW value in the overlay. At teardown the fork's overlay values are dropped one at a time, each under its own catch (never as a container). After the first panic, the remaining ones are leaked (fail-stop).

   This closes r14#2 (container drop) and r14#7 (clones, since there are none).
D3. **Engine-only fork entry.** `in_cold_frame` / `engine::fork` become `pub(crate)`. The public surface is only `Root::cold(|frame| ..)` / the Check, for tests and tools. External crates (primitives, shadcn) declare state only through `engine_local!` with the sealed bounds. Their tests use the Check through the public test API. Nested forks stay refused (ADR: forks do not nest).
D4. **Releases: one engine FIFO, crate-private.**
   - `when_live` becomes `pub(crate)`.
   - Releases live in one queue. Each job is popped from the front one at a time, so re-entrant drains keep FIFO by construction.
   - Each job runs under its own catch. Its payload is converted to a String at catch, and the original is leaked if its Drop could run user code: fail-stop, no payload drop.
   - The queue is drained at the next live settle AND at engine thread teardown (the engine's own TLS destructor runs the queue before other pieces die), so thread exit never loses a release.
   - Only list/view.rs uses it, and it is engine code.

   This closes r14#3, #4 and #5.
D5. **Panic payloads.** At every catch the engine makes, convert the payload immediately to a `String` (from `&str`/`String`, else the type name) and leak the original: `mem::forget` the Box. No arbitration ever drops a user payload. The body's panic is resumed as `String`. This closes the whole payload class: r13#3 and r14#3. Document that typed payloads do not cross a fork boundary.
D6. **Generation and id space is the engine's, not the piece's.**
   - Fork ids come from one fork-only region of one monotone engine counter, independent of how a piece was registered or re-initialised.
   - A piece whose init reads another piece is refused at declaration time for every policy, not only Shared (R4 for all inits).

   This closes r14#1.
D7. **Delete what D1–D6 make unnecessary.** Simplify the drain loop, stand-in rounds and arbitration to what engine-typed values need. Target: engine.rs fork machinery visibly smaller. Report the line counts before and after.
D8. **Verification that does not depend on us imagining cases.**
   - (a) A differential model test: random sequences of ForkMap/ForkSlab operations (insert, overwrite, remove, get, entry_mut, iter, len, contains) run (i) live on a std HashMap/Vec model and (ii) inside a fork. Assert identical observations inside the fork, and that live is untouched after it. Use proptest-style shrinking if the workspace has it, else a seeded generator with many seeds.
   - (b) The fault harness keeps only hooks that still exist after sealing: Owned value Drop, the fork body, and release jobs. It also asserts the winner's identity (r14 nit).
   - (c) compile_fail doctests: a user key type, a non-inert value without Owned, public in_cold_frame from another crate, public when_live.
D9. **ADR-0028:** a superseding section "the registry serves engine types only". It records the models above, what is fail-stop vs recovered, and the numbers.

## Revisit if
- A real (non-test) caller needs a user-defined key or a typed payload across a fork.
- ADR-0030 (Trial) needs to run handlers in a fork. Trial is a separate mechanism problem and must not widen this surface.
