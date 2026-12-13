# TELEMETRY-FIX round 2 independent Codex verification

**PASS. All three round-one findings are FIXED.** All commands ran on macOS with `SHADCN_RS_AGENT=TELEMETRY-FIX` exported.

## 1. Held HTTP 202 at exit — FIXED

The loopback receiver committed the session and held its response through shutdown. With an unwritable carry, stderr reported one uncertain log and zero spool losses. With a writable carry, the next worker offered the original payload exactly once and its window contained no `dropped.spool`. I also reran the retained round-one repro binary. Its receiver committed the session and stderr printed `spool 1`, which the permanent parent test explicitly rejects.

```sh
for mode in refused carry; do
  TELEMETRY_HELD_SESSION_ACK=$mode cargo test -p gui-telemetry --lib worker::conserve::held_session_ack_at_exit_is_uncertain -- --exact --nocapture
done
```

```text
refused:
telemetry could not persist exit counts
uncertain 1
test worker::conserve::held_session_ack_at_exit_is_uncertain ... ok
carry:
test worker::conserve::held_session_ack_at_exit_is_uncertain ... ok
```

## 2. Six-second relay on seed 17 — FIXED

I reran the real delay in a temporary public-API repro using seed 17's original eight groups. The relay held the complete first POST for six seconds. The production HTTP client had closed the connection by the time the intake read the held payload. After shutdown and restart, the first POST matched that payload and all 21 IDs arrived in order. Both plain and cold runs produced the same output.

```sh
cargo test -p gui-telemetry --test poc_telemetry_fix_seed17 six_second_relay_seed_17 -- --exact --nocapture
GUI_COLD_CHECK=1 cargo test -p gui-telemetry --test poc_telemetry_fix_seed17 six_second_relay_seed_17 -- --exact --nocapture
```

```text
seed 17: 6 s relay, client closed before receipt, first batch reoffered identically, 21 ordered IDs
test six_second_relay_seed_17 ... ok
```

The permanent test drives the same ordering without a sleep. It delivers the client timeout before receipt, checks that the flight clears, and checks eight surviving groups at shutdown. The round-one test failed this ordering with `stop returned while the intake held its answer` (exit 101). Seed 71 still exercises an actually pending flight. The generated fixture retains the byte and count limits, complete ID sequence, restart and retry-wake checks.

```sh
cargo test -p gui-telemetry --lib worker::conserve::seed_17_timeout_precedes_relay_receipt -- --exact
```

```text
test worker::conserve::seed_17_timeout_precedes_relay_receipt ... ok
```

## 3. Replay of the wrong group — FIXED

The permanent test suppresses the ACK for 0, explicitly requires an error for `[0, 2, 2]`, and requires logical order `[0, 2]` for `[0, 0, 2]`. I reran the retained round-one oracle repro and confirmed it still accepts the wrong trace. The new oracle compares complete batch payloads, requires exactly one physical replay, and preserves the first-delivery order check. The isolation test also still requires exactly one rejection.

```sh
cargo test -p gui-telemetry --lib worker::conserve::replay_of_an_acknowledged_group_cannot_stand_in_for_the_lost_ack -- --exact
```

```text
test worker::conserve::replay_of_an_acknowledged_group_cannot_stand_in_for_the_lost_ack ... ok
```

The nine scoped Rust tests passed together both plain and with `GUI_COLD_CHECK=1` (`9 passed; 0 failed` each). They retain the earlier acknowledged-before-close, unsent-loss and refusing-disk checks. The handoff records the three red runs before the fixes. The round-one review independently records the same three failures. I removed the temporary relay repro after verification.
