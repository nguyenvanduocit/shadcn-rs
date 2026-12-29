# T-452 · Evidence at a settled frame

The user wants to identify a transient pixel change, test an alternative and
export a reproducer. Session owns observations. No experiment should change
the next real frame. Compare small synthetic scenes first. A changed control,
a lost subscriber link or an unreproducible prefix invalidates a conclusion.

## Sources

All paths are under references, pinned in [peers.lock](../tools/peers.lock).

- rr 73a7a5931847, src/ReplayTimeline.cc:587–601. Seek before a mark and
  execute forward to it, removing breakpoints. Our mark is a command prefix.
  Recreate it in a child and compare every preceding observation. No OS snapshot.
- perfetto 7e86efa66417, src/trace_processor/perfetto_sql/stdlib/slices/flow.sql:17–31.
  Keep root, node and predecessor distinct. Link a signal by runtime ID to a
  subscriber and its published node to owned chunks. Preserve intermediate writes
  when several reports settle together. A temporal neighbour alone is ambiguous.
- renderdoc 0fbee98867be, renderdoc/driver/vulkan/vk_pixelhistory.cpp:4773–4787.
  Bind history to a target, pixel and event sequence, handle unavailable inputs.
  Our portable boundary is a display item. Measure ordered prefix colors plus an
  isolated WGSL quad variant. A display item may encode several GPU operations.
- llvm 90ca88a20391, llvm/tools/llvm-reduce/deltas/Delta.cpp:69–85.
  Refine deletion chunks down to one. The pinned tree exposes llvm-reduce
  instead of the historical bugpoint directory.
- hypothesis 9e779bb67ffb, hypothesis/tests/conjecture/test_shrinker.py:56–83.
  Deletion can be enough or fail under dependent choices. Recheck the answer
  after every accepted deletion. Failed input preconditions are invalid cases.
  Unresolved execution stops reduction. Final replay must match.

## Failure boundaries

Use the [existing engine fork](adr/0028-a-frame-can-fork-in-release.md) for
layout reads, holds, disposal and unwind. Discard a trial on failed checks,
live writes, missing GPU inputs, differing controls or cancellation. Detached
layout paths never enter the live tree. Scale explicit sizes and the default
once, since ResolvedText::provide inherits the resolved size. Reactivity
diagnosis walks both lists with visited sets. Recording failure after input
stops observation and leaves the action successful. A transient A→B→A needs
an ordered scan because a binary search on endpoint equality misses B.

Keep incident execution separate from field input replay. A CLI prefix does
not reproduce external scheduling. Revisit the boundary for a recorded app
with an async divergence that needs a deterministic mail or clock schedule.
