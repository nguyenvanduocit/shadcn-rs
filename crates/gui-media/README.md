# gui-media

A local file can be displayed without converting a movie into a directory of still images.
Only applications using this crate need FFmpeg, ffprobe and an audio device for playback.
The gui crate knows about images and their GPU storage. It has no dependency on playback,
file formats or an audio backend.

## Embed a viewer

Create a player once in the window setup closure. Return its view from the component.

```rust,ignore
let setup = move || {
    let player = gui_media::Player::open(&path).map_err(|e| e.to_string());
    move || match &player {
        Ok(player) => player.view(),
        Err(message) => gui::IntoElement::into_element(gui::text(message.clone())),
    }
};
gui::run_until_closed("Viewer", setup, gui::RunOptions::default())
```

Pictures have zoom, drag and fit. Movies and sound files have a seek bar, play, pause,
rate, loop and mute. Audio-only files show the peak of the decoded block. Speed changes pitch.
Control the same view with `play`, `pause`, `seek(seconds)`, `set_rate`, `set_volume` and
`set_loop`. Observe `position`, `duration`, `current_frame`, `is_playing` and `error`.
The player probes on open. A worker then decodes off the UI thread. Playback uses the
audio queue's position when present and elapsed time for silent material.
The audio sink queues up to four 100 ms blocks. There is one outstanding frame delivery.
The video preview may skip late frames. Device output latency is not measured.

## Render an edit

```rust,ignore
let info = gui_media::Media::probe(&path, 30)?;
let mut frames = gui_media::Frames::new(path, info);
let frame = frames.frame_at(5.0)?;
let element = gui::image(frame);
```

One Frames cursor per independently timed view keeps a single last image and a decoder.
Indices refer to the output frame grid. The portable path streams RGBA through a bounded
OS pipe, using FFmpeg rotation and explicit libvpx decoding when VP8/VP9 has alpha.
A nonuniform time base can require decoding from the beginning on a seek. The cursor
is synchronous for deterministic export, so a slow decoder can block its caller.
Offline rendering selects every requested index and has no wall clock.

## Native inputs

Pass an optional factory to `Player::with_decoder`, or install a `Decoder` on `Frames`.
The decoder can hand back `ImageSource::from_gpu` and retain its backing storage until
GPU completion. A decoder miss selects the portable path for the rest of that cursor.
The renderer expects a sampleable 2D RGBA8 or BGRA8 unorm texture with premultiplied
alpha from the device passed to `GpuImage::texture`. It skips invalid imports.
External images must supply their own mip levels if desired. The raster path still
builds smaller levels on demand. Each distinct frame needs a fresh ImageSource identity.

This version targets local files of known duration and still pictures. Network streaming,
editing audio, HDR tone mapping and platform-specific device bridges are outside this crate.
