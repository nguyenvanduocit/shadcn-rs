# T-451: Peer sources and frame evidence
> Show the evidence behind an engine decision or a changed pixel.

- **priority**: high
- **effort**: L

## Criteria
- [x] Pin the renderer peers and link refx results back to their source revisions.
- [x] Trace a mounted binding and its repaint in both directions.
- [x] Compare the retained canvas with replay and a controlled draw omission.

## Notes

- lane: normal
- status: done
- round: 1
- note: D578–D579. See [design and limits](../../docs/frame-evidence.md) and [research](../../docs/research-2026-12-29-evidence.md).
