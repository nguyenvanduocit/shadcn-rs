//! One worker owns the decode cursor and the audio device. UI changes are
//! coalesced while decoding. At most one full frame waits in the UI mailbox.
use super::*;
use gui::{Color, Element, Signal, component::dynamic_view, div, image, mailbox, prelude::*, text, text_bound};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

pub type Factory = fn(&Path, &Media) -> Option<Box<dyn Decoder>>;

// ImageSource compares shared frame identity (Arc::ptr_eq), so equality is total.
// Keep diagnostics cheap even for a full-resolution CPU frame.
#[derive(Clone, PartialEq)]
struct Picture(ImageSource);
impl Eq for Picture {}
impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Picture").field(&self.0.size()).finish()
    }
}

#[derive(Default)]
struct Control {
    seek: Option<f64>,
    playing: bool,
    volume: f32,
    speed: f32,
    repeat: bool,
}
struct Update {
    time: f64,
    ended: bool,
    frame: Option<ImageSource>,
    level: [f32; 64],
}
struct Audio {
    _device: rodio::MixerDeviceSink,
    sink: rodio::Player,
    pipe: Pipe,
    from: f64,
    queued: u64,
    eof: bool,
    peaks: std::collections::VecDeque<[f32; 64]>,
}
impl Audio {
    fn start(path: &Path, from: f64) -> Result<Self> {
        let device = rodio::DeviceSinkBuilder::open_default_sink().context("open audio device")?;
        let sink = rodio::Player::connect_new(device.mixer());
        let child = Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-ss", &from.to_string(), "-i"])
            .arg(path)
            .args([
                "-map", "0:a:0", "-vn", "-f", "f32le", "-ar", "48000", "-ac", "2", "pipe:1",
            ])
            .stdout(Stdio::piped())
            .spawn()?;
        Ok(Self {
            _device: device,
            sink,
            pipe: Pipe { child, next: 0 },
            from,
            queued: 0,
            eof: false,
            peaks: std::collections::VecDeque::new(),
        })
    }
    fn tick(&mut self, c: &Control) -> Result<f64> {
        self.sink.set_volume(c.volume);
        self.sink.set_speed(c.speed);
        while self.sink.len() < 4 && !self.eof {
            let mut bytes = [0; 38400];
            let mut rest = &mut bytes[..];
            let stdout = self.pipe.child.stdout.as_mut().context("no audio stream")?;
            while !rest.is_empty() {
                let n = stdout.read(rest)?;
                if n == 0 {
                    self.eof = true;
                    ensure!(self.pipe.child.wait()?.success(), "audio decode failed");
                    break;
                }
                rest = rest.get_mut(n..).context("audio size")?;
            }
            let left = rest.len();
            let samples: Vec<_> = bytes
                .get(..bytes.len().saturating_sub(left))
                .context("audio length")?
                .as_chunks::<4>()
                .0
                .iter()
                .copied()
                .map(f32::from_le_bytes)
                .collect();
            if !samples.is_empty() {
                let mut peaks = [0.0; 64];
                for (peak, bin) in peaks.iter_mut().zip(samples.chunks(150)) {
                    *peak = bin.iter().fold(0.0_f32, |a, b| a.max(b.abs())).min(1.0);
                }
                self.peaks.push_back(peaks);
                self.sink.append(rodio::buffer::SamplesBuffer::new(
                    rodio::nz!(2),
                    rodio::nz!(48000),
                    samples,
                ));
                self.queued = self.queued.saturating_add(1);
            }
        }
        let queued = self.sink.len();
        while self.peaks.len() > queued {
            self.peaks.pop_front();
        }
        let played = self.queued.saturating_sub(queued.to_u64().unwrap_or(0));
        let within = if self.sink.empty() {
            0.0
        } else {
            (self.sink.get_pos().as_secs_f64() * f64::from(c.speed)).min(0.1)
        };
        Ok(self.from + played.to_f64().unwrap_or_default() * 0.1 + within)
    }
}
struct Request {
    position: Option<f64>,
    playing: bool,
    volume: f32,
    speed: f32,
    repeat: bool,
}
fn run(
    path: PathBuf,
    info: Media,
    factory: Option<Factory>,
    rx: mpsc::Receiver<Request>,
    tx: &gui::Sender<Result<Update>>,
    pending: &AtomicBool,
) -> Result<()> {
    let mut frames = Frames::new(path.clone(), info.clone());
    if let Some(d) = factory.and_then(|f| f(&path, &info)) {
        frames.decoder(d);
    }
    let mut c = Control {
        volume: 1.0,
        speed: 1.0,
        ..Control::default()
    };
    let mut time = 0.0;
    let mut previous = None;
    let mut audio = None;
    let mut audio_done = false;
    let mut last = Instant::now();
    let mut dirty = true;
    let mut ended = false;
    loop {
        let wait = if dirty {
            0
        } else if c.playing {
            8
        } else {
            200
        };
        match rx.recv_timeout(Duration::from_millis(wait)) {
            Ok(r) => {
                ended = false;
                if r.position.is_some() {
                    c.seek = r.position;
                }
                if !c.playing && r.playing {
                    last = Instant::now();
                }
                c.playing = r.playing;
                c.volume = r.volume;
                c.speed = r.speed;
                c.repeat = r.repeat;
                dirty = true;
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if !dirty && !c.playing {
            continue;
        }
        dirty = false;
        if let Some(pos) = c.seek.take() {
            time = pos;
            audio = None;
            audio_done = false;
            last = Instant::now();
        }
        let mut level = [0.0; 64];
        if c.playing {
            if info.audio && !audio_done {
                if audio.is_none() {
                    audio = Some(Audio::start(&path, time)?);
                }
                if let Some(a) = audio.as_mut() {
                    time = time.max(a.tick(&c)?);
                    if let Some(peaks) = a.peaks.front() {
                        level = *peaks;
                    }
                    if a.eof && a.sink.empty() {
                        audio_done = true;
                        audio = None;
                    }
                }
            } else {
                time += last.elapsed().as_secs_f64() * f64::from(c.speed);
            }
            if time >= info.seconds {
                audio = None;
                audio_done = false;
                if c.repeat {
                    time = 0.0;
                } else {
                    time = info.seconds;
                    ended = true;
                    c.playing = false;
                }
            }
        } else {
            audio = None;
        }
        last = Instant::now();
        if pending.swap(true, Ordering::AcqRel) {
            dirty = true;
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        let index = info.index(time);
        let frame = if info.width > 0 && previous != Some(index) {
            previous = Some(index);
            Some(frames.frame(index)?)
        } else {
            None
        };
        if tx
            .send(Ok(Update {
                time,
                ended,
                frame,
                level,
            }))
            .is_err()
        {
            return Ok(());
        }
    }
}

/// Mount once in a gui setup closure. Clones control the same player.
#[derive(Clone)]
pub struct Player {
    info: Media,
    tx: mpsc::Sender<Request>,
    position: Signal<f64>,
    playing: Signal<bool>,
    volume: Signal<f32>,
    speed: Signal<f32>,
    repeat: Signal<bool>,
    picture: Signal<Option<ImageSource>>,
    level: Signal<[f32; 64]>,
    error: Signal<String>,
    zoom: Signal<f32>,
    pan: Signal<(f32, f32)>,
    origin: Signal<(f32, f32)>,
}
impl Player {
    fn controls(info: Media, tx: mpsc::Sender<Request>) -> Self {
        Self {
            info,
            tx,
            position: Signal::new(0.0),
            playing: Signal::new(false),
            volume: Signal::new(1.0),
            speed: Signal::new(1.0),
            repeat: Signal::new(false),
            picture: Signal::new(None),
            level: Signal::new([0.0; 64]),
            error: Signal::new(String::new()),
            zoom: Signal::new(1.0),
            pan: Signal::new((0.0, 0.0)),
            origin: Signal::new((0.0, 0.0)),
        }
    }
    pub fn open(path: &Path) -> Result<Self> {
        Self::with_decoder(path, None)
    }
    pub fn with_decoder(path: &Path, factory: Option<Factory>) -> Result<Self> {
        let path = path.canonicalize()?;
        let info = Media::probe(&path, 30)?;
        let (tx, rx) = mpsc::channel();
        let p = Self::controls(info.clone(), tx);
        let Self {
            position,
            playing,
            picture,
            level,
            error,
            ..
        } = p;
        let busy = Arc::new(AtomicBool::new(false));
        let pending = Arc::clone(&busy);
        let update = mailbox(move |result: Result<Update>| {
            pending.store(false, Ordering::Release);
            match result {
                Ok(u) => {
                    position.set(u.time);
                    level.set(u.level);
                    if u.ended {
                        playing.set(false);
                    }
                    if let Some(frame) = u.frame {
                        picture.set(Some(frame));
                    }
                }
                Err(e) => {
                    playing.set(false);
                    error.set(format!("{e:#}"));
                }
            }
        });
        std::thread::Builder::new().name("gui-media".into()).spawn(move || {
            if let Err(e) = run(path, info, factory, rx, &update, &busy) {
                let _delivery = update.send(Err(e));
            }
        })?;
        Ok(p)
    }
    fn send(&self, position: Option<f64>) {
        let r = Request {
            position,
            playing: self.playing.get(),
            volume: self.volume.get(),
            speed: self.speed.get(),
            repeat: self.repeat.get(),
        };
        if self.tx.send(r).is_err() {
            self.playing.set(false);
        }
    }
    pub fn play(&self) {
        if self.info.still {
            return;
        }
        self.playing.set(true);
        self.send((self.position.get() >= self.info.seconds).then_some(0.0));
    }
    pub fn pause(&self) {
        self.playing.set(false);
        self.send(None);
    }
    pub fn seek(&self, seconds: f64) {
        if seconds.is_finite() {
            self.send(Some(seconds.clamp(0.0, self.info.seconds)));
        }
    }
    pub fn set_volume(&self, v: f32) {
        if v.is_finite() {
            self.volume.set(v.clamp(0.0, 1.0));
            self.send(None);
        }
    }
    pub fn set_rate(&self, v: f32) {
        if v.is_finite() {
            self.speed.set(v.clamp(0.25, 4.0));
            self.send(None);
        }
    }
    pub fn set_loop(&self, v: bool) {
        self.repeat.set(v);
        self.send(None);
    }
    pub fn position(&self) -> f64 {
        self.position.get()
    }
    pub fn current_frame(&self) -> Option<ImageSource> {
        self.picture.get()
    }
    pub fn error(&self) -> String {
        self.error.get()
    }
    pub fn is_playing(&self) -> bool {
        self.playing.get()
    }
    pub fn duration(&self) -> f64 {
        self.info.seconds
    }
    pub fn view(&self) -> Element {
        let Self {
            position,
            playing,
            volume,
            speed,
            repeat,
            picture,
            level,
            error,
            zoom,
            pan,
            origin,
            ..
        } = *self;
        let (w, h) = (
            self.info.width.to_f32().unwrap_or_default(),
            self.info.height.to_f32().unwrap_or_default(),
        );
        let duration = self.info.seconds;
        let visual = if w > 0.0 {
            gui::component::redraw(
                move || picture.get().map(Picture),
                move |frame| {
                    let Some(Picture(frame)) = frame else {
                        return div().into_element();
                    };
                    image(frame.clone())
                        .width(px(w))
                        .height(px(h))
                        .flex_shrink(0.0)
                        .translate_x(move || Calc::px(pan.get().0))
                        .translate_y(move || Calc::px(pan.get().1))
                        .scale(move || {
                            let (x, y) = gui::environment::window_size().unwrap_or((w, h + 68.0));
                            zoom.get() * (x / w).min((y - 68.0).max(1.0) / h)
                        })
                        .into_element()
                },
            )
            .into_element()
        } else {
            div()
                .width(pct(70.0))
                .height(px(180.0))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(2.0)
                .children((0..64).map(move |i| {
                    div()
                        .flex_grow(1.0)
                        .flex_basis(px(0.0))
                        .height(move || px(3.0 + 176.0 * level.get().get(i).copied().unwrap_or_default().sqrt()))
                        .radius(3.0)
                        .background(Color::hex(0x57d9c7))
                }))
                .into_element()
        };
        let button = |name: Box<dyn Fn() -> String>, act: Box<dyn Fn()>| {
            div()
                .padding(9.0)
                .radius(7.0)
                .background(Color::hex(0x243148))
                .cursor(Cursor::Pointer)
                .on_click(move |_| act())
                .child(text_bound(name))
        };
        let mut bar = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(10.0)
            .height(px(68.0))
            .padding_x(14.0)
            .flex_shrink(0.0);
        if self.info.still {
            bar = bar
                .child(button(
                    Box::new(|| "−".into()),
                    Box::new(move || {
                        zoom.set((zoom.get() / 1.25).max(0.1));
                        pan.set((0.0, 0.0));
                    }),
                ))
                .child(button(
                    Box::new(|| "Fit".into()),
                    Box::new(move || {
                        zoom.set(1.0);
                        pan.set((0.0, 0.0));
                    }),
                ))
                .child(button(
                    Box::new(|| "+".into()),
                    Box::new(move || zoom.set((zoom.get() * 1.25).min(16.0))),
                ))
                .child(text(format!("{w} × {h}")));
        } else {
            let (p, s, r, l, m) = (self.clone(), self.clone(), self.clone(), self.clone(), self.clone());
            bar = bar
                .child(button(
                    Box::new(move || if playing.get() { "Pause".into() } else { "Play".into() }),
                    Box::new(move || if playing.get() { p.pause() } else { p.play() }),
                ))
                .child(
                    div()
                        .flex_grow(1.0)
                        .height(px(18.0))
                        .cursor(Cursor::Pointer)
                        .background(Color::hex(0x243148))
                        .on_drag(move |e| s.seek(duration * f64::from(e.x / e.bounds.width.max(1.0))))
                        .child(
                            div()
                                .height(pct(100.0))
                                .width(move || pct((position.get() / duration * 100.0).to_f32().unwrap_or_default()))
                                .background(Color::hex(0x57d9c7)),
                        ),
                )
                .child(text_bound(move || format!("{:.1} / {duration:.1} s", position.get())))
                .child(button(
                    Box::new(move || format!("{}×", speed.get())),
                    Box::new(move || r.set_rate(if speed.get() >= 2.0 { 0.5 } else { speed.get() * 2.0 })),
                ))
                .child(button(
                    Box::new(move || if repeat.get() { "Loop on".into() } else { "Loop".into() }),
                    Box::new(move || l.set_loop(!repeat.get())),
                ));
            if self.info.audio {
                bar = bar.child(button(
                    Box::new(move || {
                        if volume.get() > 0.0 {
                            "Mute".into()
                        } else {
                            "Unmute".into()
                        }
                    }),
                    Box::new(move || m.set_volume(if volume.get() > 0.0 { 0.0 } else { 1.0 })),
                ));
            }
        }
        div()
            .size(pct(100.0))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .background(Color::hex(0x0b101b))
            .text_color(Color::WHITE)
            .child(
                div()
                    .flex_grow(1.0)
                    .flex_basis(px(0.0))
                    .min_height(px(0.0))
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .overflow(Overflow::Hidden)
                    .on_drag(move |e| {
                        let (x, y) = e.window_position;
                        if e.phase == gui::events::DragPhase::Start {
                            origin.set((x - pan.get().0, y - pan.get().1));
                        } else if zoom.get() > 1.0 {
                            let (a, b) = origin.get();
                            let dx = e.bounds.width * (zoom.get() - 1.0) * 0.5;
                            let dy = e.bounds.height * (zoom.get() - 1.0) * 0.5;
                            pan.set(((x - a).clamp(-dx, dx), (y - b).clamp(-dy, dy)));
                        }
                    })
                    .child(visual),
            )
            .child(dynamic_view(
                move || error.get(),
                |e| {
                    if e.is_empty() {
                        div().display(Display::None).into_element()
                    } else {
                        text(e.clone()).into_element()
                    }
                },
            ))
            .child(bar)
            .into_element()
    }
}

#[test]
fn a_new_picture_is_drawn_even_when_the_playhead_stays_still() {
    let info = Media {
        width: 64,
        height: 64,
        frames: 30,
        fps: 30,
        audio: false,
        still: false,
        seconds: 1.0,
        native_candidate: false,
        alpha_decoder: None,
    };
    let (tx, _rx) = mpsc::channel();
    let player = Player::controls(info, tx);
    let picture = player.picture;
    let mut app = gui::Scenario::measuring(move || player.view(), 640, 180, 1.0).expect("viewer");
    app.settle().expect("empty viewer");
    for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
        let frame = ImageSource::from_rgba(1, 1, &color).expect("pixel");
        app.act("deliver a picture", || picture.set(Some(frame)));
        app.settle().expect("picture");
        assert_eq!(app.shot(false).expect("canvas").straight(320, 56), Some(color));
    }
}
