//! Voice: the elements of chatcn's Voice category, laid out as [`crate::composer`] is.

mod parts;
mod voice_session;
pub use voice_session::{VoiceSessionMode, VoiceSessionProps, VoiceSessionState, voice_session};
mod voice_orb;
pub use voice_orb::{VoiceOrbProps, VoiceOrbRenderer, VoiceOrbSize, VoiceOrbState, voice_orb};
mod waveform;
pub use waveform::{WaveformProps, WaveformVariant, waveform};
mod audio_visualizer;
pub use audio_visualizer::{AudioVisualizerProps, AudioVisualizerState, AudioVisualizerVariant, audio_visualizer};
mod voice_controls;
pub use voice_controls::{
    ChatcnMicrophoneError, VoiceControlsProps, VoiceControlsSize, VoiceControlsStatus, voice_controls,
};
mod transcript;
pub use transcript::{
    TranscriptChannel, TranscriptLayout, TranscriptProps, TranscriptRole, TranscriptSegment, transcript,
};
mod audio_player;
pub use audio_player::{AudioPlayerProps, AudioPlayerStatus, AudioPlayerVariant, audio_player};
mod voice_picker;
pub use voice_picker::{
    VoiceOption, VoicePickerProps, VoicePickerVariant, VoicePreviewError, VoicePreviewState, voice_picker,
};
mod use_chatcn_audio_level;
pub use use_chatcn_audio_level::{
    AudioLevel, AudioLevelFrame, AudioLevelOptions, AudioLevelSource, audio_level_meter, use_chatcn_audio_level,
};
mod voice_type;
pub use voice_type::{VoiceTypeAxis, VoiceTypeProps, VoiceTypeWord, voice_type};
mod mic_selector;
pub use mic_selector::{AudioDevice, MicPermission, MicSelectorLabels, MicSelectorProps, mic_selector};
mod voice_memo;
pub use voice_memo::{
    VoiceMemoAction, VoiceMemoInput, VoiceMemoProps, VoiceMemoRecording, VoiceMemoStatus, VoiceMemoTranscript,
    voice_memo,
};
mod call_log_table;
pub use call_log_table::{CallLogEntry, CallLogTableProps, call_log_table};
mod voice_agent_config;
pub use voice_agent_config::{
    VoiceAgentConfigProps, VoiceAgentSave, VoiceAgentSettings, VoiceAgentTool, voice_agent_config,
};
mod human_transfer;
pub use human_transfer::{HumanTransferProps, HumanTransferStatus, human_transfer};
mod sentiment_track;
pub use sentiment_track::{SentimentEvent, SentimentPoint, SentimentTrackProps, sentiment_track};
mod call_simulator;
pub use call_simulator::{
    CallPersona, CallSimulatorProps, CallSimulatorStatus, SimCheck, SimCheckStatus, SimTurn, call_simulator,
};
mod presence_pill;
pub use presence_pill::{
    PresenceAnchor, PresenceCore, PresenceForm, PresenceLine, PresencePillProps, PresenceTool, PresenceToolState,
    presence_pill,
};
mod engraved_orb;
pub use engraved_orb::{EngravedOrbProps, EngravedOrbRenderer, engraved_orb};
