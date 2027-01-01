//! Local media for gui. Frame numbers are zero-based on the requested output time grid.
mod player;
use anyhow::{Context, Result, bail, ensure};
use gui::ImageSource;
use num_traits::ToPrimitive;
pub use player::{Factory, Player};
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Media {
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub fps: u32,
    pub audio: bool,
    pub still: bool,
    pub seconds: f64,
    pub native_candidate: bool,
    alpha_decoder: Option<String>,
}

fn number(v: &serde_json::Value) -> Option<f64> {
    v.as_str()?.parse::<f64>().ok().filter(|n| n.is_finite() && *n > 0.0)
}
impl Media {
    pub fn probe(path: &Path, fps: u32) -> Result<Self> {
        ensure!(fps > 0, "frame rate must be positive");
        let out = Command::new("ffprobe")
            .args(["-v", "error", "-show_streams", "-show_format", "-of", "json", "-i"])
            .arg(path)
            .output()
            .context("start ffprobe")?;
        ensure!(
            out.status.success(),
            "{}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr)
        );
        let data: serde_json::Value = serde_json::from_slice(&out.stdout)?;
        let streams = data
            .get("streams")
            .and_then(serde_json::Value::as_array)
            .context("no streams")?;
        let audio = streams.iter().any(|s| s["codec_type"] == "audio");
        let video = streams.iter().find(|s| {
            s["codec_type"] == "video"
                && s.pointer("/disposition/attached_pic")
                    .and_then(serde_json::Value::as_u64)
                    != Some(1)
        });
        ensure!(audio || video.is_some(), "{}: no picture or audio", path.display());
        let v = video.unwrap_or(&serde_json::Value::Null);
        let dim = |key: &str| v[key].as_u64().and_then(|x| x.to_u32()).unwrap_or(0);
        let (mut width, mut height) = (dim("width"), dim("height"));
        let rotation = v["side_data_list"]
            .as_array()
            .and_then(|items| items.iter().find_map(|s| s["rotation"].as_i64()))
            .unwrap_or(0);
        if rotation.rem_euclid(180) == 90 {
            std::mem::swap(&mut width, &mut height);
        }
        let codec = v["codec_name"].as_str().unwrap_or_default();
        let alpha = v["tags"].as_object().is_some_and(|tags| {
            tags.iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("alpha_mode") && v == "1")
        }) || v["pix_fmt"].as_str().is_some_and(|s| s.starts_with("yuva"));
        let alpha_decoder = match codec {
            "vp8" if alpha => Some("libvpx".into()),
            "vp9" if alpha => Some("libvpx-vp9".into()),
            _ => None,
        };
        let duration = number(&v["duration"]).or_else(|| data.pointer("/format/duration").and_then(number));
        let still = video.is_some()
            && !audio
            && duration.is_none()
            && matches!(codec, "png" | "mjpeg" | "webp" | "bmp" | "tiff" | "jpeg2000" | "av1");
        let seconds = if still {
            0.0
        } else {
            duration.context("media needs a known duration")?
        };
        let frames = (seconds * f64::from(fps))
            .round()
            .to_u32()
            .context("duration out of range")?
            .max(1);
        let rate = format!("{fps}/1");
        let native_candidate = matches!(codec, "h264" | "hevc")
            && !alpha
            && rotation == 0
            && v["avg_frame_rate"] == rate
            && v["r_frame_rate"] == rate
            && matches!(v["pix_fmt"].as_str(), Some("yuv420p" | "yuvj420p"))
            && v["start_time"].as_str().is_some_and(|s| s.parse::<f64>() == Ok(0.0));
        Ok(Self {
            width,
            height,
            frames,
            fps,
            audio,
            still,
            seconds,
            native_candidate,
            alpha_decoder,
        })
    }
    pub fn index(&self, time: f64) -> u32 {
        (time * f64::from(self.fps) + 0.01)
            .floor()
            .max(0.0)
            .to_u32()
            .unwrap_or(u32::MAX)
            .min(self.frames.saturating_sub(1))
    }
}

/// Optional device decoder. A miss falls back to the portable reader.
pub trait Decoder {
    fn frame(&mut self, index: u32) -> Option<ImageSource>;
}

struct Pipe {
    child: Child,
    next: u32,
}
impl Drop for Pipe {
    fn drop(&mut self) {
        drop(self.child.kill());
        drop(self.child.wait());
    }
}
/// A single cursor per view. Repeated requests share one frame and sequential
/// requests share one decoder. Switching direction cannot accumulate readers.
pub struct Frames {
    path: PathBuf,
    info: Media,
    pipe: Option<Pipe>,
    last: Option<(u32, ImageSource)>,
    native: Option<Box<dyn Decoder>>,
}
impl Frames {
    pub fn new(path: PathBuf, info: Media) -> Self {
        Self {
            path,
            info,
            pipe: None,
            last: None,
            native: None,
        }
    }
    pub fn decoder(&mut self, decoder: Box<dyn Decoder>) {
        self.native = Some(decoder);
    }
    pub fn frame_at(&mut self, time: f64) -> Result<ImageSource> {
        self.frame(self.info.index(time))
    }
    pub fn frame(&mut self, index: u32) -> Result<ImageSource> {
        let index = index.min(self.info.frames.saturating_sub(1));
        if let Some((i, image)) = &self.last
            && *i == index
        {
            return Ok(image.clone());
        }
        let frame = if let Some(frame) = self.native.as_mut().and_then(|d| d.frame(index)) {
            frame
        } else {
            self.native = None;
            self.read(index)
                .with_context(|| format!("{} frame {index}", self.path.display()))?
        };
        self.last = Some((index, frame.clone()));
        Ok(frame)
    }
    fn read(&mut self, index: u32) -> Result<ImageSource> {
        let m = &self.info;
        let len = u64::from(m.width)
            .checked_mul(u64::from(m.height))
            .and_then(|n| n.checked_mul(4))
            .filter(|n| *n > 0 && *n <= 536870912)
            .context("invalid image dimensions")?;
        if self
            .pipe
            .as_ref()
            .is_none_or(|p| index < p.next || index > p.next.saturating_add(12))
        {
            self.pipe = None;
            let mut cmd = Command::new("ffmpeg");
            cmd.args(["-v", "error", "-nostdin", "-threads", "2"]);
            if let Some(dec) = &m.alpha_decoder {
                cmd.args(["-c:v", dec]);
            }
            if m.native_candidate && index > 0 {
                cmd.args(["-ss", &format!("{:.9}", f64::from(index) / f64::from(m.fps))]);
            }
            cmd.arg("-i")
                .arg(&self.path)
                .args(["-map", "0:V:0", "-an", "-sn", "-filter_threads", "1"]);
            // Apply fps before trim to keep VFR seeks on the same grid as sequential reads.
            let mut filter = format!("scale={}:{}", m.width, m.height);
            if !m.still {
                let start = if m.native_candidate { 0 } else { index };
                filter = format!("fps={},trim=start_frame={start},{filter}", m.fps);
            }
            cmd.args([
                "-vf",
                &filter,
                "-fps_mode",
                "passthrough",
                "-pix_fmt",
                "rgba",
                "-f",
                "rawvideo",
                "pipe:1",
            ]);
            self.pipe = Some(Pipe {
                child: cmd.stdout(Stdio::piped()).spawn()?,
                next: index,
            });
        }
        let pipe = self.pipe.as_mut().context("missing video reader")?;
        let mut bytes = vec![0; usize::try_from(len)?];
        while pipe.next <= index {
            if let Err(err) = pipe
                .child
                .stdout
                .as_mut()
                .context("no decoder output")?
                .read_exact(&mut bytes)
            {
                self.pipe = None;
                bail!("decoder stopped: {err}");
            }
            pipe.next = pipe.next.saturating_add(1);
        }
        if index == m.frames.saturating_sub(1) {
            self.pipe = None;
        }
        ImageSource::from_rgba(m.width, m.height, &bytes).context("invalid RGBA frame")
    }
}
