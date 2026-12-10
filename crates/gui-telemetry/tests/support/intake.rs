use serde_json::Value;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// One request the stub got: its request line, headers, body (inflated when it came deflated), bytes on the wire and
/// the status it answered.
#[derive(Clone, Debug)]
pub struct Got {
    pub line: String,
    pub headers: String,
    pub body: Vec<u8>,
    pub wire: Vec<u8>,
    pub status: u16,
}

impl Got {
    pub fn is_logs(&self) -> bool {
        self.line.starts_with("POST /api/v2/logs")
    }

    pub fn accepted(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn logs(&self) -> Vec<Value> {
        serde_json::from_slice::<Vec<Value>>(&self.body).unwrap()
    }
}

/// A local intake: answers each logs request with the next scripted status (202 once the script is spent), every
/// other request with 202, or never, when it hangs.
pub struct Intake {
    pub url: String,
    got: Arc<Mutex<Vec<Got>>>,
}

impl Intake {
    pub fn start(statuses: &[u16]) -> Self {
        Self::serve(statuses, false, Duration::ZERO)
    }

    /// Takes each request and never answers it.
    pub fn hanging() -> Self {
        Self::serve(&[], true, Duration::ZERO)
    }

    pub fn serve(statuses: &[u16], hang: bool, delay: Duration) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/api/v2", listener.local_addr().unwrap());
        let got = Arc::new(Mutex::new(Vec::new()));
        let script = Arc::new(Mutex::new(statuses.iter().copied().collect::<VecDeque<u16>>()));
        let sink = Arc::clone(&got);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let (sink, script) = (Arc::clone(&sink), Arc::clone(&script));
                std::thread::spawn(move || answer(stream, &sink, &script, hang, delay));
            }
        });
        Self { url, got }
    }

    pub fn requests(&self) -> Vec<Got> {
        self.got.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Every log of every accepted logs request, in arrival order.
    pub fn logs(&self) -> Vec<Value> {
        self.requests()
            .iter()
            .filter(|g| g.is_logs() && g.accepted())
            .flat_map(Got::logs)
            .collect()
    }

    pub fn wait_for(&self, what: &str, done: impl Fn(&[Got]) -> bool) {
        let until = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
        while !done(&self.requests()) {
            assert!(Instant::now() < until, "waited for {what}: {:#?}", self.requests());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn answer(stream: TcpStream, sink: &Mutex<Vec<Got>>, script: &Mutex<VecDeque<u16>>, hang: bool, delay: Duration) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let (mut headers, mut length, mut deflated) = (String::new(), 0usize, false);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
            break;
        }
        let lower = header.to_ascii_lowercase();
        if let Some(n) = lower.strip_prefix("content-length:") {
            length = n.trim().parse().unwrap();
        }
        if lower.starts_with("content-encoding:") && lower.contains("deflate") {
            deflated = true;
        }
        headers.push_str(&header);
    }
    let mut wire = vec![0; length];
    if reader.read_exact(&mut wire).is_err() {
        return;
    }
    let body = if deflated {
        miniz_oxide::inflate::decompress_to_vec_zlib(&wire).unwrap()
    } else {
        wire.clone()
    };
    let status = if hang {
        0
    } else if line.starts_with("POST /api/v2/logs") {
        script
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .unwrap_or(202)
    } else {
        202
    };
    sink.lock().unwrap_or_else(PoisonError::into_inner).push(Got {
        line,
        headers,
        body,
        wire,
        status,
    });
    if hang {
        std::thread::sleep(Duration::from_secs(120));
        return;
    }
    std::thread::sleep(delay);
    let reply = format!("HTTP/1.1 {status} Answer\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
    reader.get_mut().write_all(reply.as_bytes()).ok();
}
