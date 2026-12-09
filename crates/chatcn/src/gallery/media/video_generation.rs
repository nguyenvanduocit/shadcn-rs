//! Video generation examples.
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::media::{GenerationStatus, VideoGenerationProps, VideoPlayerProps, VideoResolution, video_generation};

/// Build the example and states.
pub fn render() -> Element {
    component(|| {
        let time = Signal::new(2.5);
        let picture = super::scene(1);
        page_frame(
            "Video generation",
            "Follow a video render and control playback through host-supplied media state.",
            [
                example(
                    "Playback",
                    video_generation(
                        VideoGenerationProps::default()
                            .prompt("Clouds over the ridge".to_owned())
                            .status(GenerationStatus::Done)
                            .src(Some("demo:ridge".to_owned()))
                            .poster_src(picture.clone())
                            .duration(6.0)
                            .fps(Some(24))
                            .resolution(Some(VideoResolution::Size(1920, 1080)))
                            .audio(Some(false))
                            .player(
                                VideoPlayerProps::default()
                                    .current_time(move || time.get())
                                    .on_seek(move |n| time.set(n)),
                            ),
                    ),
                ),
                example(
                    "Rendering",
                    video_generation(
                        VideoGenerationProps::default()
                            .status(GenerationStatus::Generating)
                            .poster_src(picture)
                            .progress(Some(48.0))
                            .eta_ms(Some(21000))
                            .on_cancel(|| {}),
                    ),
                ),
                example(
                    "Failed",
                    video_generation(
                        VideoGenerationProps::default()
                            .status(GenerationStatus::Failed)
                            .on_retry(|| {}),
                    ),
                ),
            ],
        )
    })
    .into_element()
}

/// Exercise the preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "video-player-play")?;
    s.frame("playing")?;
    click_named(s, "video-player-mute")?;
    s.frame("muted")?;
    Ok(())
}
