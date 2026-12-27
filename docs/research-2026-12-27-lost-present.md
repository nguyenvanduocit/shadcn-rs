# A present the Simulator does not show (2026-12-27)

After a quick drag of a scrolled list, the iOS Simulator sometimes goes on showing the drag's first frame. The app
drew and presented the right last picture. The picture stays wrong until the next present, whatever causes it. Cove
found it. Decision: D552.

## What was measured

iOS 26.3 Simulator (26.3.1, 23D8133), the docs app at eab2f039, dev profile at `opt-level` 2, with a private wgpu that
logs each drawable's texture and a hash of its pixels at the present. Each drag: `touch` down, two moves, up, through
the devtools socket; then a screenshot of the Simulator's screen compared with the right picture. The arms were
interleaved in one run of 9 minutes, at a load of 48 falling to 7.

| Drawables | Before the drag | Drags | Right last picture presented | Screen wrong |
|---|---|---|---|---|
| 2 (latency 1) | devtools screenshot | 40 | 38 | 8 |
| 2 | the same wait, no screenshot | 40 | 27 | 1 |
| 2 | nothing | 40 | 37 | 1 |
| 3 (latency 2) | devtools screenshot | 40 | 35 | 0 |
| 3 | the same wait, no screenshot | 40 | 36 | 0 |
| 3 | nothing | 40 | 37 | 0 |

- Two drawables: 10 of 102. Three: 0 of 108. A drag whose last move never reached the app's picture is left out of
  both. Why some do not was not looked into.
- The screenshot makes it more frequent; it happens without one.
- With two drawables, where `CAMetalLayer` handed out a texture it had not used before in that run, 9 of 11 drags went
  wrong; where it did not, 1 of 91. An earlier run of 32 drags separated fully (6 and 26), this one does not.

## What it is and is not

- **It stays wrong** because the record of what the window shows follows the submit: `present_to` (`gpu/mod.rs`)
  clears `stale` before `queue.present`. The frames after it have no damage and present nothing.
- **Why the present is lost is unknown.** The layer makes a new texture during the drag although two are in rotation,
  and a present into it often does not reach the screen. A minimal Metal app with the same layer settings never showed it.
- Tried and refuted as the trigger: GPU work that overlaps the present, the drawable let go unused as such, Core
  Animation commits on the main thread, a wheel instead of a touch.
- Smaller runs, a screenshot before each drag, high load: keeping the unused drawable did not help (11 of 24 wrong);
  presenting after the commands are scheduled gave 0 of 10, and in a `CATransaction` 0 of 12, too few to rely on.
- The engine cannot learn of it there: the Simulator's drawables do not respond to `addPresentedHandler:`. macOS does
  get "never shown" (`gui-display/src/presented.rs`) and uses it for telemetry only.
- Not seen on a real iPhone or a Mac, and not looked for there.

## Peers

- **Flutter (iOS)** no longer presents through `CAMetalLayer`. `FlutterMetalLayer.mm:325-340` sets the layer's
  `contents` to the texture's surface on the main thread and calls `setNeedsDisplay`, with the comment "This is needed
  otherwise frame gets skipped on touch begin / end. Go figure." The same symptom, unexplained there too.
- **Flutter (Impeller)** waits for the commands to be scheduled and presents the drawable on the main thread in a
  transaction when the layer asks for one (`surface_mtl.mm:258-308`).
- **GPUI and Chromium** run three drawables on macOS; we run two for one frame less of latency
  ([research-gpu-peers-A-present](m10/research-gpu-peers-A-present.md)).

## What was chosen

Three drawables, on the Simulator target alone. It avoids the fault and does not explain it. A device and a Mac keep
two, and with them their latency. In the Simulator it costs up to one refresh of latency, a frame clock that
blocks on the acquire less often, and about 12 MB at 1206×2622 (from the code, not measured).

Rejected: one more present after a drag, a timer, or a poll (a steady window presents nothing, D519, D521); three
drawables everywhere (a frame of latency on real devices for a fault seen only in the Simulator); Flutter's way (a
second presentation path to own).

## Look again when

- a present is seen lost on a real iPhone or a Mac (issue #1243), or
- a newer Simulator runtime runs this batch clean with two drawables.
