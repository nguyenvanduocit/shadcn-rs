Status: CODED

Voice 2 adds 18 element modules, 18 pages in the existing Voice category, and 23 scenarios in a separate integration module. All B33 files are unwired. Rustfmt parsed and formatted the owned Rust files. Cargo and scenario execution are reserved for the verifier under D252.

## Wiring

After B32's existing declarations in `crates/chatcn/src/voice/mod.rs`, add:

```rust
mod stipple_orb;
pub use stipple_orb::{stipple_orb, StippleOrbProps};
mod live_captions;
pub use live_captions::{live_captions, LiveCaptionsProps, CaptionSize, CaptionVariant, CaptionAlign, CaptionStatus};
mod voice_widget;
pub use voice_widget::{voice_widget, VoiceWidgetProps, WidgetView, VoiceSide, VoicePosition, VoiceOrbFactory};
mod camera_voice_view;
pub use camera_voice_view::{camera_voice_view, CameraVoiceViewProps, CameraMark, CameraFit, CameraVoiceStatus};
mod turn_latency_bar;
pub use turn_latency_bar::{turn_latency_bar, TurnLatencyBarProps, LatencyStage, LatencyStages, LatencyStatus, TurnLatency, LatencyBarSize, TurnLatencyChartProps, TurnLatencyBreakdownProps, turn_latency_chart, turn_latency_breakdown};
mod call_detail;
pub use call_detail::{call_detail, CallDetailProps, CallRecording, CallOutcomeTone, CallToolStatus, CallOutcome, CallTurn, CallToolCall, CallEvent};
mod mic_permission_gate;
pub use mic_permission_gate::{mic_permission_gate, MicPermissionGateProps, MicGateStatus, MicGateVariant, MicPlatform, MicGateRequest};
mod audio_device_test;
pub use audio_device_test::{audio_device_test, AudioDeviceTestProps, DeviceMicStatus, MicCheck, SpeakerCheck, ToneRequest};
mod particle_orb;
pub use particle_orb::{particle_orb, ParticleOrbProps};
mod pixel_orb;
pub use pixel_orb::{pixel_orb, PixelOrbProps};
mod wireframe_orb;
pub use wireframe_orb::{wireframe_orb, WireframeOrbProps};
mod voice_fullscreen;
pub use voice_fullscreen::{voice_fullscreen, VoiceFullscreenProps, VoiceCameraStatus};
mod call_screen;
pub use call_screen::{call_screen, CallScreenProps, CallScreenStatus, call_screen_control};
mod push_to_talk;
pub use push_to_talk::{push_to_talk, PushToTalkProps, TalkCancel, TalkStatus, TalkLayout, TalkSize, TalkPhase};
mod turn_indicator;
pub use turn_indicator::{turn_indicator, TurnIndicatorProps, TurnSpeaker, TurnTimelineProps, VoiceTurn, BargeIn, turn_timeline};
mod dither_orb;
pub use dither_orb::{dither_orb, DitherOrbProps, DitherForm, DitherTones, DitherAlgorithm};
mod halftone_orb;
pub use halftone_orb::{halftone_orb, HalftoneOrbProps};
mod ascii_orb;
pub use ascii_orb::{ascii_orb, AsciiOrbProps};
```

In `crates/chatcn/src/gallery/voice/mod.rs`, add these declarations and append the entries to the existing `PAGES` slice. The existing Voice category registration in `gallery/mod.rs` serves both batches.

```rust
pub mod stipple_orb;
pub mod live_captions;
pub mod voice_widget;
pub mod camera_voice_view;
pub mod turn_latency_bar;
pub mod call_detail;
pub mod mic_permission_gate;
pub mod audio_device_test;
pub mod particle_orb;
pub mod pixel_orb;
pub mod wireframe_orb;
pub mod voice_fullscreen;
pub mod call_screen;
pub mod push_to_talk;
pub mod turn_indicator;
pub mod dither_orb;
pub mod halftone_orb;
pub mod ascii_orb;
```

```rust
Page::new("stipple-orb", stipple_orb::render, stipple_orb::script),
Page::new("live-captions", live_captions::render, live_captions::script),
Page::new("voice-widget", voice_widget::render, voice_widget::script),
Page::new("camera-voice-view", camera_voice_view::render, camera_voice_view::script),
Page::new("turn-latency-bar", turn_latency_bar::render, turn_latency_bar::script),
Page::new("call-detail", call_detail::render, call_detail::script),
Page::new("mic-permission-gate", mic_permission_gate::render, mic_permission_gate::script),
Page::new("audio-device-test", audio_device_test::render, audio_device_test::script),
Page::new("particle-orb", particle_orb::render, particle_orb::script),
Page::new("pixel-orb", pixel_orb::render, pixel_orb::script),
Page::new("wireframe-orb", wireframe_orb::render, wireframe_orb::script),
Page::new("voice-fullscreen", voice_fullscreen::render, voice_fullscreen::script),
Page::new("call-screen", call_screen::render, call_screen::script),
Page::new("push-to-talk", push_to_talk::render, push_to_talk::script),
Page::new("turn-indicator", turn_indicator::render, turn_indicator::script),
Page::new("dither-orb", dither_orb::render, dither_orb::script),
Page::new("halftone-orb", halftone_orb::render, halftone_orb::script),
Page::new("ascii-orb", ascii_orb::render, ascii_orb::script),
```

Add `mod voice_b33;` to `crates/chatcn/tests/it/main.rs`.

## Element files and scenarios

Each row has a source under `src/voice` and its corresponding page under `src/gallery/voice`. The exact public items are in the exports above.

| Element file | Scenario functions in `tests/it/voice_b33.rs` |
| --- | --- |
| `stipple_orb.rs` | `stipple_orb_scenario` |
| `live_captions.rs` | `live_captions_scenario` |
| `voice_widget.rs` | `voice_widget_scenario` |
| `camera_voice_view.rs` | `camera_voice_view_scenario` |
| `turn_latency_bar.rs` | `turn_latency_bar_scenario`, `turn_latency_distinguishes_pending_from_a_fast_completed_turn` |
| `call_detail.rs` | `call_detail_scenario`, `call_detail_keyboard_seek_clamps_to_the_call_duration` |
| `mic_permission_gate.rs` | `mic_permission_gate_scenario`, `permission_gate_ignores_an_old_reply_after_controlled_state_changes` |
| `audio_device_test.rs` | `audio_device_test_scenario` |
| `particle_orb.rs` | `particle_orb_scenario` |
| `pixel_orb.rs` | `pixel_orb_scenario` |
| `wireframe_orb.rs` | `wireframe_orb_scenario` |
| `voice_fullscreen.rs` | `voice_fullscreen_scenario` |
| `call_screen.rs` | `call_screen_scenario` |
| `push_to_talk.rs` | `push_to_talk_scenario`, `push_to_talk_sends_once_when_hold_reaches_its_limit` |
| `turn_indicator.rs` | `turn_indicator_scenario`, `turn_timeline_reports_the_intersection_of_both_speakers` |
| `dither_orb.rs` | `dither_orb_scenario` |
| `halftone_orb.rs` | `halftone_orb_scenario` |
| `ascii_orb.rs` | `ascii_orb_scenario` |

## Integration

- The new orb surfaces share the state and audio-energy types from B32, along with a clock that freezes its elapsed phase while paused, hidden or outside the viewport. The seven renderers use distinct native drawing or glyph paths. The renderer prop on stipple, dither and halftone accepts B32 compatibility preferences, with one native backend.
- Captions and the call surfaces take B32 transcript segments. The widget gallery plays a deterministic transcript with the existing stream. Call detail reuses B32 playback controls and exposes its playhead and playback callbacks to the host. Call durations, timeline positions and latency values are milliseconds.
- The permission and test-tone request objects report a result only to the active instance and operation. Device selection uses B32's shared shadcn select adapter. Camera media, screen media, audio playback and DTMF tones are supplied by the host.

## For the verifier

- Compile after wiring B32 and B33, then run only the Voice 2 scenarios and gallery scripts, plain and cold. Check focus transfer in the widget, keyboard release delivery, nested playback scrubber shortcuts, late permission and tone replies, and latency and transcript windowing.
- Compare rendered states against the local Voice 2 preview PNGs. In particular, verify the caption wrap and overflow behavior, measured camera marks, reduced-motion paths, placement of fixed voice surfaces, and transitions across orb states. Source comparisons covered all 18 demo PNGs. Frame and timing parity remains unverified.
- Caption tokens append without per-word animation. Verify the fixed caption footprint and screen-reader announcements. Wrapping currently uses the layout engine's text flow rather than measured line-distance interpolation.
- Exact per-state orb damping, marker glide timing, and parity for every gallery state remain open for frame comparison. Native vector and character drawing are used for the visual forms.

## Engine gaps

- Microphone permission and capture, audio playback and device routing, camera and screen capture, live transport and DTMF audio require host services. The UI consumes typed state and forwards requests.
- The GUI's window key listener can start a hold when focus is clear and the component takes focus to receive release. The current key-up contract does not distinguish a physical release from the synthetic release on window focus loss. Push to talk also cancels on visibility or component focus loss.

## Self-check

- Reviewed all 18 element and gallery pairs and the Voice 2 scenarios against the local GUI, primitives, shadcn, and chatcn definitions. Checked imports, exports, prop types, closure captures, match arms, and scenario helper signatures. Cross-checked the handoff exports, scenario imports, and shared B32 orb, transcript, audio player, and device APIs.
- Made the camera, latency, and device test callback adapters return unit. Simplified callback forwarding in the latency bar, made microphone permission reply and device-list types explicit, and moved single-use callbacks into their closures.
- Rustfmt passed on all 37 owned Rust files. Compilation and scenario execution remain with the verifier under D252.
