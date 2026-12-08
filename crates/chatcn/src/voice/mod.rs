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

// B33.
mod ascii_orb;
mod audio_device_test;
mod call_detail;
mod call_screen;
mod camera_voice_view;
mod dither_orb;
mod halftone_orb;
mod live_captions;
mod mic_permission_gate;
mod particle_orb;
mod pixel_orb;
mod push_to_talk;
mod stipple_orb;
mod turn_indicator;
mod turn_latency_bar;
mod voice_fullscreen;
mod voice_widget;
mod wireframe_orb;

pub use ascii_orb::{AsciiOrbProps, ascii_orb};
pub use audio_device_test::{
    AudioDeviceTestProps, DeviceMicStatus, MicCheck, SpeakerCheck, ToneRequest, audio_device_test,
};
pub use call_detail::{
    CallDetailProps, CallEvent, CallOutcome, CallOutcomeTone, CallRecording, CallToolCall, CallToolStatus, CallTurn,
    call_detail,
};
pub use call_screen::{CallScreenProps, CallScreenStatus, call_screen, call_screen_control};
pub use camera_voice_view::{CameraFit, CameraMark, CameraVoiceStatus, CameraVoiceViewProps, camera_voice_view};
pub use dither_orb::{DitherAlgorithm, DitherForm, DitherOrbProps, DitherTones, dither_orb};
pub use halftone_orb::{HalftoneOrbProps, halftone_orb};
pub use live_captions::{CaptionAlign, CaptionSize, CaptionStatus, CaptionVariant, LiveCaptionsProps, live_captions};
pub use mic_permission_gate::{
    MicGateRequest, MicGateStatus, MicGateVariant, MicPermissionGateProps, MicPlatform, mic_permission_gate,
};
pub use particle_orb::{ParticleOrbProps, particle_orb};
pub use pixel_orb::{PixelOrbProps, pixel_orb};
pub use push_to_talk::{PushToTalkProps, TalkCancel, TalkLayout, TalkPhase, TalkSize, TalkStatus, push_to_talk};
pub use stipple_orb::{StippleOrbProps, stipple_orb};
pub use turn_indicator::{
    BargeIn, TurnIndicatorProps, TurnSpeaker, TurnTimelineProps, VoiceTurn, turn_indicator, turn_timeline,
};
pub use turn_latency_bar::{
    LatencyBarSize, LatencyStage, LatencyStages, LatencyStatus, TurnLatency, TurnLatencyBarProps,
    TurnLatencyBreakdownProps, TurnLatencyChartProps, turn_latency_bar, turn_latency_breakdown, turn_latency_chart,
};
pub use voice_fullscreen::{VoiceCameraStatus, VoiceFullscreenProps, voice_fullscreen};
pub use voice_widget::{VoiceOrbFactory, VoicePosition, VoiceSide, VoiceWidgetProps, WidgetView, voice_widget};
pub use wireframe_orb::{WireframeOrbProps, wireframe_orb};
