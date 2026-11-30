# ENGFIX research: unfocused keys and layers (issue 113), chunk cold check in parallel (issue 114)

Engine lane (D112). Contracts: key dispatch under the layer stack (ADR-0024), the data-chunk cold check
(ADR-0018, ADR-0023).

## Issue 113: which layers may take a key no focused node takes

### The defect

`InputState::key` (`crates/gui/src/interact.rs`) sent a key that no focused chain took to the root of the
**top frame layer** (a deferred subtree) whenever that layer was not the focused node's. A toaster is a
deferred subtree that is shown while a toast is up, so it became that top layer. With nothing focused, a
shortcut on the page root (Cmd+K) never ran while a toast was shown. The same rule also sent a key from a
focused popover past its own chain to the toaster instead of the page.

### Peers

- reka `ToastViewport` listens on `document` for its hotkey only and focuses the viewport when it is
  pressed. The region itself takes no key (`references/reka-ui/packages/core/src/Toast/ToastViewport.vue:72-77`).
  Its docs say the same: users "jump to the viewport by pressing a hotkey"
  (`references/reka-ui/docs/content/docs/components/toast.md:66-69`).
- dioxus-components keeps a `focus_region` callback for the hotkey, not a key listener on the region
  (`references/dioxus-components/primitives/src/toast.rs:227-234`).
- In the DOM, a key with nothing focused goes to `body`, then `document`. A key from a focused node inside a
  portal bubbles through the portal's ancestors to `body` and `document`. A teleported subtree that holds no
  focus is never on that path. A modal makes the rest inert, and reka's `FocusScope` keeps focus inside it.

### Rule (ADR-0024 addition)

After the focused chain and Escape, a key goes to the **floor**: the page's root, or the root of the top modal
layer's subtree when a modal is open, since everything below it is inert. This mirrors "document". A layer
that is not modal and holds no focus takes no key, and neither does any layer stacked above the floor. A
chain that already climbed through the floor (focus is in the floor's subtree) does not ask it again. Window
listeners (`on_window_key`) come after the floor, as before. A toaster's hotkey belongs there, which is
reka's document listener.

### Failure classes touched

- Class 7 (nesting and wrappers): the rule "a key goes on to the document" must hold for a focused node
  inside a layer as well as at the top. Tests:
  `a_key_no_focused_node_takes_skips_a_layer_holding_no_focus` covers nothing focused and focus inside a
  popover, with a toaster above. `a_key_no_focused_node_takes_goes_to_the_top_modal_layer` covers a modal
  between them.
- Red before the fix: with the old routing restored, both tests took the key at `toaster`.

## Issue 114: the chunk cold check panics under parallel tests

### Root cause (measured)

The panic was `Queue::write_buffer: Buffer with 'gui cold check globals' label is invalid`, raised from
`Runtime::alone` (`crates/gui/src/chunk/runtime.rs`) right after the buffer was created. Steps that pinned it:

1. wgpu reports no error for an object created on a lost device. It drops `ErrorType::DeviceLost`
   (`wgpu-30.0.2/src/backend/wgpu_core.rs:304`), so the buffer is born invalid and the first write panics.
2. A diagnostic around `cold_pairs` showed the renderer's lost flag false on entry and true after the panic.
   The device was lost **during** the cold pass.
3. The lost callback's message was `Unexpected error variant (driver implementation is at fault)`. wgpu-core
   loses the device on any `hal::DeviceError::Unexpected` (`wgpu-core-30.0.2/src/device/resource.rs:701-710`).
   On Metal, that error comes from `newCounterSampleBufferWithDescriptor` failing while a timestamp query set
   is created (`wgpu-hal-30.0.2/src/metal/device.rs:1962-1973`).
4. Every chunk `Runtime` made two timestamp query sets (`chunk/timing.rs`, `Timing::new`). With the cold check on,
   each renderer had two runtimes, so four sets. Eight scenarios at once used 32 and passed. A ninth failed.
   Twenty plain renderers alive at once fail at the seventeenth (34 sets). That matches Metal's limit of about 32
   counter sample buffers per process.

So the shared state is neither the device nor the chunk registry nor the cold copy's data. It is a per-process
driver resource that every owner took without a budget.

### Fix

- The cold-check runtime (`Runtime::cold`) holds no timestamp queries. It measures nothing.
- `Timing::new` takes a process-wide lease (`TIMED_AT_ONCE` = 8 runtimes, 16 sets, half of Metal's limit, which
  leaves room for sets freed late and for the app's own). A runtime with no lease left runs untimed:
  `Drawn::gpu` is `None`, which the API already gives on an adapter without timestamps. No test reads GPU
  timings. The stress bench uses one renderer.
- Alternatives rejected:
  - A mutex that serialises scenarios (what APP did) hides the class and slows every suite.
  - Timestamps only on request (devtools and bench) would change the public measurement API for no guarantee
    beyond the lease's.
  - Catching the failure is impossible: wgpu loses the device before returning.
- Revisit when: wgpu reports counter-buffer exhaustion as a recoverable error, or Metal's limit changes.

### Failure classes touched

- New class 17 (a scarce process-wide resource taken per owner).
  - `renderers_alive_at_once_keep_their_devices` holds 20 renderers at once. With the lease disabled, renderer
    16 of 20 lost its device.
  - `chunks_checked_cold_on_eight_threads_at_once` runs eight chart scenarios checked cold at once. It was red
    beside the existing cold test before the fix.
- Class 12 (check work touching live work): the cold copy no longer takes a live resource (timestamp leases)
  from the renderers.
