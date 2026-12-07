import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  backoff, cap, classifyFailure, duration, fallbackHandoff, mergeReviews, needsHandoff, nextAfterReview, outsideClaim, parseArgs, turnVerdict,
} from "../src/logic.ts";
import { commit, engineerReport, finding, parse, review as parseReview, type Finding, type Review } from "../src/schemas.ts";

const f = (over: Partial<Finding>): Finding => finding({ severity: "important", title: "t", ...over });
const review = (findings: Finding[]): Review => ({ verdict: findings.some((x) => x.severity === "important") ? "FAIL" : "PASS", findings });

describe("mergeReviews", () => {
  it("passes when no finding is important", () => {
    assert.equal(mergeReviews({ codex: review([f({ severity: "nit" })]), claude: review([]) }, {}).verdict, "PASS");
  });

  it("counts an important finding only with a run repro (evidence gate)", () => {
    const m = mergeReviews({ codex: review([f({ repro_ran: false, failure_class: "ORDER" })]) }, {});
    assert.equal(m.verdict, "PASS");
    assert.equal(m.plausible.length, 1);
    assert.deepEqual(m.failureClasses, []);
  });

  it("fails on a run repro and collects its class", () => {
    const m = mergeReviews({ codex: review([f({ repro_ran: true, failure_class: "ORDER" })]), claude: review([f({ repro_ran: true, failure_class: "ORDER" })]) }, {});
    assert.equal(m.verdict, "FAIL");
    assert.equal(m.important.length, 2);
    assert.deepEqual(m.failureClasses, ["ORDER"]);
  });

  it("fails when a verifier says NOT_FIXED or CHANGED even with clean hunters", () => {
    const m = mergeReviews({ codex: review([]), claude: review([]) }, { codex: { results: [{ title: "x", status: "CHANGED", output: "" }] } });
    assert.equal(m.verdict, "FAIL");
    assert.equal(m.reopened.length, 1);
  });
});

describe("nextAfterReview", () => {
  const fail = (classes: string[]) => mergeReviews({ c: review(classes.map((c) => f({ repro_ran: true, failure_class: c }))) }, {});
  const hist = (round: number) => [{ round, verdict: "FAIL" as const, failureClasses: ["A"], important: 1 }];

  it("commits on PASS", () => assert.deepEqual(nextAfterReview(1, 3, mergeReviews({}, {}), [], null), { kind: "commit" }));
  it("opens the next round on a new class", () => assert.deepEqual(nextAfterReview(1, 3, fail(["A"]), [], null), { kind: "build", round: 2 }));
  it("sends a repeated class to the architect", () => assert.deepEqual(nextAfterReview(2, 3, fail(["A", "B"]), hist(1), null), { kind: "design", repeated: ["A"] }));
  it("stops when the class repeats right after a design step", () => assert.equal(nextAfterReview(3, 5, fail(["A"]), hist(2), 2).kind, "capped"));
  it("stops at the cap before anything else", () => assert.equal(nextAfterReview(3, 3, fail(["A"]), hist(2), null).kind, "capped"));
});

describe("failures", () => {
  it("classifies failures; a timeout is not retried blindly", () => {
    assert.equal(classifyFailure("429 Too Many Requests"), "rate");
    assert.equal(classifyFailure("API Error: Overloaded"), "rate");
    // The text Paseo shows for a Claude plan limit (seen 2026-11-27).
    assert.equal(classifyFailure("[System Error] You've hit your weekly limit · resets Dec 2 at 1pm (Asia/Saigon)"), "rate");
    assert.equal(classifyFailure("socket hang up"), "transient");
    assert.equal(classifyFailure("Session start timed out after 180s"), "fatal");
    assert.equal(classifyFailure("TypeError: x is undefined"), "fatal");
  });
});

describe("turnVerdict", () => {
  const now = 100 * 60_000;
  const base = { now, silentMs: 45 * 60_000, startMs: 5 * 60_000, sentAt: now - 60_000 };

  it("a queued prompt has not started yet: the agent is idle with an older update", () => {
    assert.equal(turnVerdict({ ...base, status: "idle", updatedAt: base.sentAt - 1, lastActivity: base.sentAt - 1 }), "waiting");
  });
  it("a turn ended when the agent is idle and updated after the prompt", () => {
    assert.equal(turnVerdict({ ...base, status: "idle", updatedAt: base.sentAt + 5, lastActivity: base.sentAt + 5 }), "ended");
    assert.equal(turnVerdict({ ...base, status: "error", updatedAt: base.sentAt + 5, lastActivity: base.sentAt + 5 }), "failed");
  });
  it("cuts a silent running turn, not a busy one; transcript activity counts", () => {
    const old = now - 46 * 60_000;
    assert.equal(turnVerdict({ ...base, sentAt: old, status: "running", updatedAt: old, lastActivity: old }), "silent");
    assert.equal(turnVerdict({ ...base, sentAt: old, status: "running", updatedAt: old, lastActivity: now - 60_000 }), "running");
  });
  it("names a prompt that never started a turn, and a vanished agent", () => {
    const old = now - 6 * 60_000;
    assert.equal(turnVerdict({ ...base, sentAt: old, status: "idle", updatedAt: old - 1, lastActivity: old - 1 }), "not-started");
    assert.equal(turnVerdict({ ...base, status: null, updatedAt: 0, lastActivity: 0 }), "gone");
    assert.equal(turnVerdict({ ...base, status: "closed", updatedAt: now, lastActivity: now }), "gone");
  });
});

describe("helpers", () => {
  it("caps inherited text on a line boundary and says where the rest is", () => {
    const text = Array.from({ length: 100 }, (_, i) => `line ${i}`).join("\n");
    const out = cap(text, 200, "r2-review-codex.json");
    assert.ok(out.length < 320);
    assert.match(out, /more characters in r2-review-codex.json/);
    assert.equal(cap("short", 200, "x"), "short");
  });

  it("builds a factual fallback handover", () => {
    const note = fallbackHandoff({ task: "K4f", round: 2, why: "no handoff.md", status: " M crates/gui/src/a.rs", diffStat: " a.rs | 3 +-", report: '{"status":"handoff"}', log: "- one" });
    assert.match(note, /written by the supervisor/);
    assert.match(note, /crates\/gui\/src\/a.rs/);
  });

  it("hands over on rounds or context tokens", () => {
    assert.match(needsHandoff(null, 3, 200_000, 3)!, /rounds/);
    assert.match(needsHandoff(250_000, 1, 200_000, 3)!, /250k tokens/);
    assert.equal(needsHandoff(50_000, 1, 200_000, 3), null);
  });

  it("finds files outside the claim, with exempt prefixes; no claim means no check", () => {
    assert.deepEqual(outsideClaim(["crates/gui/src/a.rs", "crates/gui/src/layout/x.rs", "docs/m10/n.md", "crates/gui/src/layoutx.rs"], ["crates/gui/src/a.rs", "crates/gui/src/layout"], ["docs/"]),
      ["crates/gui/src/layoutx.rs"]);
    assert.deepEqual(outsideClaim(["anything.rs"], [], []), []);
  });

  it("backs off, parses arguments and durations", () => {
    assert.equal(backoff(0, [2, 5]), 120_000);
    assert.equal(backoff(9, [2, 5]), 300_000);
    assert.deepEqual(parseArgs(["start", "K4f", "docs/a.md", "tier=core", "paths=a,b"]), { cmd: "start", pos: ["K4f", "docs/a.md"], opts: { tier: "core", paths: "a,b" } });
    assert.equal(parseArgs([]).cmd, "status");
    assert.equal(duration("90s"), 90_000);
    assert.equal(duration("2h"), 7_200_000);
    assert.throws(() => duration("soon"));
  });
});

describe("contracts", () => {
  it("default FAIL: missing, broken or off-contract files do not parse", () => {
    assert.equal(parse("x", null, engineerReport).ok, false);
    assert.equal(parse("x", "{", engineerReport).ok, false);
    const bad = parse("x", JSON.stringify({ status: "finished", summary: "s" }), engineerReport);
    assert.ok(!bad.ok && /status must be one of/.test(bad.why));
    assert.equal(parse("x", JSON.stringify({ sha: "not a sha" }), commit).ok, false);
  });
  it("fills defaults the way the contract says", () => {
    const r = parse("x", JSON.stringify({ verdict: "FAIL", findings: [{ severity: "important", title: "t" }] }), parseReview);
    assert.ok(r.ok);
    assert.deepEqual(r.data.findings[0], { severity: "important", class: "minor", failure_class: "", title: "t", path: "", repro_ran: false, repro_output: "", detail: "" });
  });
});
