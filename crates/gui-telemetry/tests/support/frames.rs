//! Invoke the independent v3 wire referee from Rust tests.

use std::process::{Command, Stdio};

use serde_json::Value;

pub(crate) fn decode_blobs(blobs: &[&str]) -> Result<Value, String> {
    let mut child = Command::new("python3")
        .args(["-B", "tests/support/field_referee.py", "--decode-blobs"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let stdin = child.stdin.take().ok_or("referee stdin unavailable")?;
    serde_json::to_writer(stdin, blobs).map_err(|e| e.to_string())?;
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}

pub(crate) fn read_hex<const N: usize>(hex: &str, offset: usize) -> [u8; N] {
    let mut out = [0; N];
    for (i, byte) in out.iter_mut().enumerate() {
        let start = offset.saturating_add(i).saturating_mul(2);
        *byte = u8::from_str_radix(hex.get(start..start.saturating_add(2)).unwrap(), 16).unwrap();
    }
    out
}
