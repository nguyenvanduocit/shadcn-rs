//! What the crate's own tests share: a local logs intake that answers a script of statuses, synthetic frame blocks
//! and folders beside the test binary.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::encode;

#[path = "../tests/support/frames.rs"]
mod frames;
pub(crate) use frames::{decode_blobs, read_hex};

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

/// A local logs intake: each logs post gets the next status of its script (202 once it runs out); the logs of a 2xx
/// are kept. A RUM post gets the next status of its own script (202 once it runs out); the events of a 2xx are kept.
pub(crate) struct Stub {
    pub(crate) url: String,
    got: Arc<Mutex<Vec<Value>>>,
    pub(crate) requests: Arc<Mutex<Vec<(usize, usize)>>>,
    script: Arc<Mutex<VecDeque<u16>>>,
    rum_got: Arc<Mutex<Vec<Value>>>,
    rum_script: Arc<Mutex<VecDeque<u16>>>,
}

impl Stub {
    pub(crate) fn start() -> Self {
        Self::before_log_reply(|| {})
    }

    /// Let a test hold the response after the intake has processed the request.
    pub(crate) fn before_log_reply(mut received: impl FnMut() + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let got = Arc::new(Mutex::new(Vec::new()));
        let script = Arc::new(Mutex::new(VecDeque::new()));
        let (store, statuses) = (Arc::clone(&got), Arc::clone(&script));
        let rum_got = Arc::new(Mutex::new(Vec::new()));
        let rum_script = Arc::new(Mutex::new(VecDeque::new()));
        let (rum_store, rum_statuses) = (Arc::clone(&rum_got), Arc::clone(&rum_script));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let sizes = Arc::clone(&requests);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let mut r = BufReader::new(stream);
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 {
                    continue;
                }
                let mut len = 0usize;
                loop {
                    let mut header = String::new();
                    if r.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                        break;
                    }
                    if let Some(n) = header.to_ascii_lowercase().strip_prefix("content-length:") {
                        len = n.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0; len];
                if r.read_exact(&mut body).is_err() {
                    continue;
                }
                let status = if line.starts_with("POST /logs?") {
                    let status = statuses.lock().unwrap().pop_front().unwrap_or(202);
                    let json = miniz_oxide::inflate::decompress_to_vec_zlib(&body).unwrap();
                    let logs: Vec<Value> = serde_json::from_slice(&json).unwrap();
                    sizes.lock().unwrap().push((json.len(), logs.len()));
                    if (200..300).contains(&status) {
                        store.lock().unwrap().extend(logs);
                    }
                    received();
                    status
                } else if line.starts_with("POST /rum?") {
                    let status = rum_statuses.lock().unwrap().pop_front().unwrap_or(202);
                    if (200..300).contains(&status) {
                        let text = String::from_utf8_lossy(&body);
                        let events = text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
                        rum_store.lock().unwrap().extend(events);
                    }
                    status
                } else {
                    202
                };
                drop(write!(
                    r.get_mut(),
                    "HTTP/1.1 {status} Result\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                ));
            }
        });
        Self {
            url,
            got,
            script,
            requests,
            rum_got,
            rum_script,
        }
    }

    /// The statuses the next RUM posts get, in turn.
    pub(crate) fn answer_rum(&self, statuses: &[u16]) {
        let mut script = self.rum_script.lock().unwrap();
        script.clear();
        script.extend(statuses);
    }

    /// Every RUM event taken so far.
    pub(crate) fn rum_events(&self) -> Vec<Value> {
        self.rum_got.lock().unwrap().clone()
    }

    /// The statuses the next logs posts get, in turn.
    pub(crate) fn answer(&self, statuses: &[u16]) {
        let mut script = self.script.lock().unwrap();
        script.clear();
        script.extend(statuses);
    }

    /// Every log taken so far.
    pub(crate) fn logs(&self) -> Vec<Value> {
        self.got.lock().unwrap().clone()
    }
}

/// A session's two clocks under a test's control: session-monotonic ns (`gui::clock`, which stops while the system
/// sleeps on macOS) and the wall clock in epoch ms (which does not).
pub(crate) struct FakeClock {
    mono_ns: u64,
    epoch_ms: u64,
}

impl FakeClock {
    /// At session-monotonic 0, the wall clock reading `epoch_ms`.
    pub(crate) fn new(epoch_ms: u64) -> Self {
        Self { mono_ns: 0, epoch_ms }
    }

    /// Both clocks move on by `ns`.
    pub(crate) fn run(&mut self, ns: u64) {
        self.mono_ns = self.mono_ns.saturating_add(ns);
        self.epoch_ms = self.epoch_ms.saturating_add(ns / 1_000_000);
    }

    /// The system sleeps `ms`: the wall clock moves on, the session's monotonic clock does not.
    pub(crate) fn sleep_ms(&mut self, ms: u64) {
        self.epoch_ms = self.epoch_ms.saturating_add(ms);
    }

    /// The wall clock is slewed ahead by `ms` (a time sync).
    pub(crate) fn drift_ms(&mut self, ms: u64) {
        self.epoch_ms = self.epoch_ms.saturating_add(ms);
    }

    /// Both clocks, read together.
    pub(crate) fn now(&self) -> crate::wall::Sample {
        crate::wall::Sample {
            mono_ns: self.mono_ns,
            epoch_ms: self.epoch_ms,
        }
    }
}

/// A fresh folder beside the test binary (never the system's temporary folder).
pub(crate) fn folder(name: &str) -> PathBuf {
    let dir = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("gui-telemetry-unit")
        .join(format!("{name}-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    dir
}

/// Runs `body` while another thread spawns `/usr/bin/true` without pause: each child holds a copy of every
/// descriptor the process has open until it execs (issue 1078).
pub(crate) fn while_spawning<T>(body: impl FnOnce() -> T) -> T {
    use std::sync::atomic::{AtomicBool, Ordering};
    let stop = Arc::new(AtomicBool::new(false));
    let spawner = {
        let stop = Arc::clone(&stop);
        std::thread::spawn(move || {
            let mut children = 0u32;
            while !stop.load(Ordering::Relaxed) {
                drop(std::process::Command::new("/usr/bin/true").status());
                children = children.saturating_add(1);
            }
            children
        })
    };
    let result = body();
    stop.store(true, Ordering::Relaxed);
    assert!(spawner.join().unwrap() > 0, "no child was spawned");
    result
}

/// A frame's block: a `FrameRecord` at `t0_ns` on `page`, `missed` vblanks, and `entries` attribution entries whose
/// times vary with `seed` (so blocks compress as little as real ones).
pub(crate) fn block(t0_ns: u64, page: u16, missed: u16, entries: u16, seed: u64) -> Vec<u8> {
    let mut b = vec![0u8; encode::RECORD_BYTES];
    b[0] = 1;
    b[4..6].copy_from_slice(&page.to_le_bytes());
    b[24..32].copy_from_slice(&t0_ns.to_le_bytes());
    b[52..56].copy_from_slice(&2_000_000u32.to_le_bytes());
    b[96..98].copy_from_slice(&missed.to_le_bytes());
    b.extend_from_slice(&[1, 0]);
    b.extend_from_slice(&entries.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for i in 0..u32::from(entries) {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        b.extend_from_slice(&i.saturating_add(2).to_le_bytes());
        b.extend_from_slice(&((1u32 << 28) | i).to_le_bytes());
        b.extend_from_slice(&[3, 10, 0, 0]);
        b.extend_from_slice(&[4u32, 2].map(u32::to_le_bytes).concat());
        b.extend_from_slice(&state.to_le_bytes());
    }
    b
}
