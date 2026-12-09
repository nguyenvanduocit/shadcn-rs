Status: CODED

## Wiring

Append to `crates/chatcn/src/voice/mod.rs`.

```rust
mod voice_session;
pub use voice_session::{VoiceSessionState, VoiceSessionMode, VoiceSessionProps, voice_session};
mod voice_orb;
pub use voice_orb::{VoiceOrbState, VoiceOrbRenderer, VoiceOrbSize, VoiceOrbProps, voice_orb};
mod waveform;
pub use waveform::{WaveformVariant, WaveformProps, waveform};
mod audio_visualizer;
pub use audio_visualizer::{AudioVisualizerVariant, AudioVisualizerState, AudioVisualizerProps, audio_visualizer};
mod voice_controls;
pub use voice_controls::{VoiceControlsStatus, VoiceControlsSize, ChatcnMicrophoneError, VoiceControlsProps, voice_controls};
mod transcript;
pub use transcript::{TranscriptRole, TranscriptChannel, TranscriptLayout, TranscriptSegment, TranscriptProps, transcript};
mod audio_player;
pub use audio_player::{AudioPlayerVariant, AudioPlayerStatus, AudioPlayerProps, audio_player};
mod voice_picker;
pub use voice_picker::{VoicePickerVariant, VoicePreviewState, VoiceOption, VoicePreviewError, VoicePickerProps, voice_picker};
mod use_chatcn_audio_level;
pub use use_chatcn_audio_level::{AudioLevelFrame, AudioLevelOptions, AudioLevelSource, AudioLevel, use_chatcn_audio_level, audio_level_meter};
mod voice_type;
pub use voice_type::{VoiceTypeAxis, VoiceTypeWord, VoiceTypeProps, voice_type};
mod mic_selector;
pub use mic_selector::{AudioDevice, MicPermission, MicSelectorProps, MicSelectorLabels, mic_selector};
mod voice_memo;
pub use voice_memo::{VoiceMemoInput, VoiceMemoStatus, VoiceMemoRecording, VoiceMemoAction, VoiceMemoTranscript, VoiceMemoProps, voice_memo};
mod call_log_table;
pub use call_log_table::{CallLogEntry, CallLogTableProps, call_log_table};
mod voice_agent_config;
pub use voice_agent_config::{VoiceAgentSettings, VoiceAgentTool, VoiceAgentSave, VoiceAgentConfigProps, voice_agent_config};
mod human_transfer;
pub use human_transfer::{HumanTransferStatus, HumanTransferProps, human_transfer};
mod sentiment_track;
pub use sentiment_track::{SentimentPoint, SentimentEvent, SentimentTrackProps, sentiment_track};
mod call_simulator;
pub use call_simulator::{CallSimulatorStatus, SimCheckStatus, CallPersona, SimTurn, SimCheck, CallSimulatorProps, call_simulator};
mod presence_pill;
pub use presence_pill::{PresenceForm, PresenceAnchor, PresenceToolState, PresenceLine, PresenceTool, PresenceCore, PresencePillProps, presence_pill};
mod engraved_orb;
pub use engraved_orb::{EngravedOrbRenderer, EngravedOrbProps, engraved_orb};
```

The new `crates/chatcn/src/gallery/voice/mod.rs` declares all 19 pages and their `PAGES` slice. Add `pub mod voice;` and the following entry to `crates/chatcn/src/gallery/mod.rs`.

```rust
Category {
    title: "Voice",
    pages: voice::PAGES,
},
```

Add `mod voice;` to `crates/chatcn/tests/it/main.rs`.

## Elements

- [voice_session.rs](../../crates/chatcn/src/voice/voice_session.rs) exports `VoiceSessionState, VoiceSessionMode, VoiceSessionProps, voice_session`. Scenario `voice_session_gallery_responds_to_press`.
- [voice_orb.rs](../../crates/chatcn/src/voice/voice_orb.rs) exports `VoiceOrbState, VoiceOrbRenderer, VoiceOrbSize, VoiceOrbProps, voice_orb`. Scenario `voice_orb_gallery_shows_preview`.
- [waveform.rs](../../crates/chatcn/src/voice/waveform.rs) exports `WaveformVariant, WaveformProps, waveform`. Scenario `waveform_gallery_shows_preview`.
- [audio_visualizer.rs](../../crates/chatcn/src/voice/audio_visualizer.rs) exports `AudioVisualizerVariant, AudioVisualizerState, AudioVisualizerProps, audio_visualizer`. Scenario `audio_visualizer_gallery_shows_preview`.
- [voice_controls.rs](../../crates/chatcn/src/voice/voice_controls.rs) exports `VoiceControlsStatus, VoiceControlsSize, ChatcnMicrophoneError, VoiceControlsProps, voice_controls`. Scenario `voice_controls_gallery_shows_preview`.
- [transcript.rs](../../crates/chatcn/src/voice/transcript.rs) exports `TranscriptRole, TranscriptChannel, TranscriptLayout, TranscriptSegment, TranscriptProps, transcript`. Scenario `transcript_gallery_shows_preview`.
- [audio_player.rs](../../crates/chatcn/src/voice/audio_player.rs) exports `AudioPlayerVariant, AudioPlayerStatus, AudioPlayerProps, audio_player`. Scenario `audio_player_gallery_responds_to_press`.
- [voice_picker.rs](../../crates/chatcn/src/voice/voice_picker.rs) exports `VoicePickerVariant, VoicePreviewState, VoiceOption, VoicePreviewError, VoicePickerProps, voice_picker`. Scenario `voice_picker_gallery_shows_preview`.
- [use_chatcn_audio_level.rs](../../crates/chatcn/src/voice/use_chatcn_audio_level.rs) exports `AudioLevelFrame, AudioLevelOptions, AudioLevelSource, AudioLevel, use_chatcn_audio_level, audio_level_meter`. Scenario `use_chatcn_audio_level_gallery_shows_preview`.
- [voice_type.rs](../../crates/chatcn/src/voice/voice_type.rs) exports `VoiceTypeAxis, VoiceTypeWord, VoiceTypeProps, voice_type`. Scenario `voice_type_gallery_shows_preview`.
- [mic_selector.rs](../../crates/chatcn/src/voice/mic_selector.rs) exports `AudioDevice, MicPermission, MicSelectorProps, MicSelectorLabels, mic_selector`. Scenario `mic_selector_gallery_shows_preview`.
- [voice_memo.rs](../../crates/chatcn/src/voice/voice_memo.rs) exports `VoiceMemoInput, VoiceMemoStatus, VoiceMemoRecording, VoiceMemoAction, VoiceMemoTranscript, VoiceMemoProps, voice_memo`. Scenario `voice_memo_gallery_responds_to_press`.
- [call_log_table.rs](../../crates/chatcn/src/voice/call_log_table.rs) exports `CallLogEntry, CallLogTableProps, call_log_table`. Scenario `call_log_table_gallery_shows_preview`.
- [voice_agent_config.rs](../../crates/chatcn/src/voice/voice_agent_config.rs) exports `VoiceAgentSettings, VoiceAgentTool, VoiceAgentSave, VoiceAgentConfigProps, voice_agent_config`. Scenario `voice_agent_config_gallery_responds_to_press`.
- [human_transfer.rs](../../crates/chatcn/src/voice/human_transfer.rs) exports `HumanTransferStatus, HumanTransferProps, human_transfer`. Scenario `human_transfer_gallery_shows_preview`.
- [sentiment_track.rs](../../crates/chatcn/src/voice/sentiment_track.rs) exports `SentimentPoint, SentimentEvent, SentimentTrackProps, sentiment_track`. Scenario `sentiment_track_gallery_shows_preview`.
- [call_simulator.rs](../../crates/chatcn/src/voice/call_simulator.rs) exports `CallSimulatorStatus, SimCheckStatus, CallPersona, SimTurn, SimCheck, CallSimulatorProps, call_simulator`. Scenario `call_simulator_gallery_shows_preview`.
- [presence_pill.rs](../../crates/chatcn/src/voice/presence_pill.rs) exports `PresenceForm, PresenceAnchor, PresenceToolState, PresenceLine, PresenceTool, PresenceCore, PresencePillProps, presence_pill`. Scenario `presence_pill_gallery_responds_to_press`.
- [engraved_orb.rs](../../crates/chatcn/src/voice/engraved_orb.rs) exports `EngravedOrbRenderer, EngravedOrbProps, engraved_orb`. Scenario `engraved_orb_gallery_responds_to_press`.

## Engine gaps

- Audio device permission, capture, encoding, playback, speech synthesis and realtime voice transport require host integration. The components expose typed snapshots or callbacks for that boundary.
- The orb components use native vector drawing for all renderer choices. Check the native drawing and phase timing against the reference captures.
- Call log CSV goes to the host export callback or the clipboard when no callback is supplied.

## Known parity gaps

- Voice picker opens an inline disclosure for the popover variant. Anchored placement and radio focus movement still need parity work.
- Audio player forwards seek and playback requests. Audio loading, playback position and buffering come from the host. The waveform shares the playback position and the slider handles seeking.
- Transcript windowing and follow use message scroller. Playback highlighting is implemented. Active-row auto-scroll and UI checks for live announcements remain unverified.
- Call log accepts host-formatted timestamps. Locale and currency formatting beyond the currency label and two decimal places remain open.
- Audio level consumes timestamped RMS and spectrum frames. It does not own the sampling clock or enforce a retention window on the input snapshots.
- The gallery pages have representative fixtures and one scenario each. Full state coverage, accessibility tree checks, plain and cold execution, and screenshot comparison remain with the verifier.

## Verification

All new files remain unwired. Rustfmt parsed and formatted the owned Rust files. Compilation and runtime behavior remain unverified. Cargo, scenarios, scoreboard and verdict were deferred to the verifier.
