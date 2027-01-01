# From a timestamp to a displayed frame

The acceptance point is the first correct picture after opening or scrubbing, with an independent
check of all frame positions during export. Measure startup separately from throughput. A single
still at 5 s in Studio's 7.7 s reveal.mp4 previously needed 233 cache files, 21 MiB and 6.05 s
in one local run. That work grew with the entire input even for a one-frame request.

## Ownership

| Boundary | Owns | Lifetime |
| --- | --- | --- |
| Media | Stream description, output time grid | Source revision |
| Frames | Last decoded image and one decoder | One view or one export part |
| Player | Controls, clock and bounded delivery | Mounted component |
| ImageSource | Immutable CPU pixels or an external frame | Last visible use |
| Renderer | Sampling texture and bindings | Device and frame cache |
| Native bridge | The producer's pixel buffer | Through completion of submitted GPU work |

A file path alone cannot identify a frame. A timestamp alone cannot identify a source revision.
Studio hashes source metadata and the output frame rate, and creates a cursor per clip. Each new
image gets a distinct shared allocation. The renderer keys the binding by that identity and retains
the source for as long as it caches the texture. The native import additionally attaches a retained
pixel buffer to the HAL texture drop callback so the decoder cannot reuse a surface still being
sampled. A replay on a different device asks the source to import again.

## Decisions and failure cases

- A portable linear decoder reads the next frame from a pipe. Short jumps drain intervening frames.
  A backwards jump reopens the decoder. For variable frame rates FFmpeg first selects the output
  cadence, then trims to the requested index. That trades seek time for consistent frame selection.
- On macOS the Studio bridge checks sample timestamps, size, orientation and pixel format. It
  accepts ordinary opaque 8-bit 4:2:0 at the requested cadence. A mismatch hands the same index to
  the portable path. AVFoundation selects its decoding backend. A successful texture import alone
  does not prove that a particular decoder ran in hardware.
- A player may drop obsolete display instants. An exporter cannot. A busy UI has at most one
  outstanding picture delivery. An exporter requests consecutive indices directly. The boundary
  is the same for both. Audio advances independently of UI delivery and the player samples the
  sink position on each tick. A stall longer than the audio queue can still underrun.
- An external texture has no CPU backing for automatic mip generation. Importers may provide
  a mip chain. Otherwise minification uses the base level. An unimportable texture is rejected.
  A native decoder should decline unsupported formats before constructing an external image.
- The player uses local files with known duration. Short audio, rotated movies, transparent
  WebM, seeks across keyframes and a silent clip require separate checks. Reading a directory of
  images in advance would hide cursor bugs, so verify the cache contents as well as pixels.

## Precedents

[Apple AVAssetReaderOutput](https://developer.apple.com/documentation/avfoundation/avassetreaderoutput)
lets a consumer request samples. When using
[shared sample data](https://developer.apple.com/documentation/avfoundation/avassetreaderoutput/alwayscopiessampledata)
the renderer treats it as immutable.
[GStreamer appsink](https://gstreamer.freedesktop.org/documentation/app/appsink.html)
makes the choice between bounded backpressure and dropping stale frames explicit. The preview
and export modes above apply those different policies at the consumer boundary.
