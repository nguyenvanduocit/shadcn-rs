# T-450: Ordered GPU work and frame verification
> Preserve draw order, sampling and complete window pixels on Apple silicon.

- **priority**: high
- **effort**: L

## Criteria
- [x] Bound late input by the frame deadline and FIFO order.
- [x] Keep direct draws and fragment blur available when GPU features are absent.
- [x] Check synthetic presentations against independent expected pixels.

## Notes

- lane: normal
- status: done
- round: 1
- note: D577. See [research and boundaries](../../docs/research-2026-12-29-render.md).
