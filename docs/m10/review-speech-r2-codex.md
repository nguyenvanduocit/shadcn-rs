1. **FIXED** — `crates/gui/src/app.rs:684–685,2903–2904,3986–3996,4043`; `crates/gui/src/window.rs:1291–1293`. Live, scenario and replay delivery all run inside the owning window’s turn.

2. **NOT FIXED** — `crates/gui/src/compositor/input_log.rs:541–546,1177,1318–1322,1854–1859`. The original example is protected, but `50 "speech" 1 text "bí mật` still exposes the transcript. Tokenization accepts quoted event names, while the redaction check requires an unquoted whitespace-delimited `speech`.

3. **FIXED** — `crates/gui/src/speech.rs:187–193,209–215,240–243`. A dead owner cancels without posting `Ended`.

4. **FIXED** — `crates/gui/src/speech.rs:163–180`. Pending Busy rejections no longer occupy the microphone.

5. **NOT FIXED** — `crates/gui/tests/speech.rs:84,192–198,320–353`. Occupancy is corrected, but Stop verification happens only after waiting. Listening → stop with missing `Ask::Stop` → timeout → Cancel clears `platform.open` → referee removes the run → both compare equal. The missing Stop escapes detection.

**New IMPORTANT bugs introduced by these fixes:** None identified by static verification.