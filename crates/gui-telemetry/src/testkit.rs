//! What the crate's own tests share: a local logs intake that answers a script of statuses, synthetic frame blocks
//! and folders beside the test binary.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::encode;

pub(crate) fn unbase64(text: &str) -> Vec<u8> {
    let digits: Vec<u32> = text
        .bytes()
        .filter(|c| *c != b'=')
        .map(|c| match c {
            b'A'..=b'Z' => u32::from(c.wrapping_sub(b'A')),
            b'a'..=b'z' => u32::from(c.wrapping_sub(b'a')).wrapping_add(26),
            b'0'..=b'9' => u32::from(c.wrapping_sub(b'0')).wrapping_add(52),
            b'+' => 62,
            _ => 63,
        })
        .collect();
    let mut out = Vec::new();
    for chunk in digits.chunks(4) {
        let word = chunk
            .iter()
            .zip([18u32, 12, 6, 0])
            .fold(0u32, |w, (d, s)| w | d.wrapping_shl(s));
        out.extend(word.to_be_bytes().iter().skip(1).take(chunk.len().saturating_sub(1)));
    }
    out
}

/// A local logs intake: each logs post gets the next status of its script (202 once it runs out); the logs of a 2xx
/// are kept. Anything else (RUM) gets a 202.
pub(crate) struct Stub {
    pub(crate) url: String,
    got: Arc<Mutex<Vec<Value>>>,
    pub(crate) requests: Arc<Mutex<Vec<(usize, usize)>>>,
    script: Arc<Mutex<VecDeque<u16>>>,
}

impl Stub {
    pub(crate) fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let got = Arc::new(Mutex::new(Vec::new()));
        let script = Arc::new(Mutex::new(VecDeque::new()));
        let (store, statuses) = (Arc::clone(&got), Arc::clone(&script));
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
        }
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
