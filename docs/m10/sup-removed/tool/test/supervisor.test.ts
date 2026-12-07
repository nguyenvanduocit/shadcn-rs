import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { after, beforeEach, describe, it } from "node:test";
import { fileURLToPath } from "node:url";
import { loadConfig } from "../src/config.ts";
import type { CreateInput, PaseoPort } from "../src/paseo.ts";
import { loadRun, saveRun, useConfig } from "../src/state.ts";
import { Supervisor } from "../src/supervisor.ts";

/**
 * Scenario tests: the real Supervisor, real git and (for the ledger case) the real guard.py of this
 * repository, on a fixture checkout (.fixture/, git-ignored), with a fake Paseo and a fake clock.
 */

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..", "..", "..");
const fx = resolve(here, "..", ".fixture");

const sh = (cmd: string, ...args: string[]) => execFileSync(cmd, args, { cwd: fx, encoding: "utf8" });

function write(path: string, text: string): void {
  mkdirSync(dirname(join(fx, path)), { recursive: true });
  writeFileSync(join(fx, path), text);
}

function fixture(withGuard: boolean): void {
  rmSync(fx, { recursive: true, force: true });
  mkdirSync(fx, { recursive: true });
  sh("git", "init", "-q");
  const sup: Record<string, unknown> = { runs: "runs", exempt: ["docs/"] };
  if (withGuard) {
    for (const f of ["guard.py", "roles.json"]) {
      mkdirSync(join(fx, ".claude/guard"), { recursive: true });
      copyFileSync(join(repo, ".claude/guard", f), join(fx, ".claude/guard", f));
    }
    const task = { lane: "critical", wave: 1, status: "planned", round: 0, cap: 2, cap_base: 2, title: "Test task" };
    write(".claude/guard/ledger.json", JSON.stringify({
      goal: "test", wave: 1, limits: { review_rounds: 2, wip: 99, cargo_concurrent: 9, uncommitted_files_warn: 99 },
      tasks: { T1: task, T2: task, T3: task },
    }));
    sup.guard = { cmd: ["python3", ".claude/guard/guard.py"], as: ["--as", "engineering-manager"], ledger: ".claude/guard/ledger.json" };
  }
  write("sup.json", JSON.stringify(sup));
  write("docs/brief.md", "# brief\n");
  for (const t of ["t1", "t2", "t3"]) write(`crates/${t}/a.rs`, "fn a() {}\n");
  sh("git", "add", "-A");
  sh("git", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "base");
  useConfig(loadConfig(fx));
}

interface FakeAgent { id: string; prompt: string; labels: Record<string, string>; sent: { text: string; behavior: string }[]; archived: boolean; status: string; updatedAt: number; error: string; ctx: number | null }

class FakePaseo implements PaseoPort {
  agents = new Map<string, FakeAgent>();
  t = 1_000_000;
  private n = 0;
  failCreateRole: string | null = null;
  async create(o: CreateInput) {
    if (this.failCreateRole === o.labels["sup-role"]) throw new Error("Paseo refused agent creation");
    const id = `agent-${++this.n}-xxxxxxxx`;
    this.agents.set(id, { id, prompt: o.prompt, labels: o.labels, sent: [], archived: false, status: "running", updatedAt: this.t, error: "", ctx: null });
    return id;
  }
  failSends = 0;
  async send(id: string, text: string, behavior: string) {
    const a = this.agents.get(id)!;
    if (a.archived) throw new Error("archived");
    if (this.failSends > 0) {
      this.failSends--;
      throw new Error("paseo send failed: refused");
    }
    a.sent.push({ text, behavior });
    // A queued prompt starts its turn about two seconds later: the agent stays as it was until then.
  }
  async state(id: string) {
    const a = this.agents.get(id);
    return !a || a.archived ? null : { status: a.status, updatedAt: a.updatedAt };
  }
  async lastError(id: string) { return this.agents.get(id)!.error; }
  async archive(id: string) { this.agents.get(id)!.archived = true; }
  contextTokens(id: string) { return this.agents.get(id)?.ctx ?? null; }
  lastActivity() { return null; }

  /** The agent's current turn ends (it started after the last prompt and finished now). */
  finish(a: FakeAgent, status = "idle", error = "") {
    this.t += 5_000;
    a.status = status;
    a.error = error;
    a.updatedAt = this.t;
  }
  live(role: string) { return [...this.agents.values()].filter((a) => a.labels["sup-role"] === role && !a.archived); }
  last(a: FakeAgent) { return a.sent.at(-1)?.text ?? ""; }
}

describe("supervisor scenarios", () => {
  let paseo: FakePaseo;
  let sup: Supervisor;
  const start = (task: string) => sup.start({ task, brief: "docs/brief.md", tier: "small", paths: [`crates/${task.toLowerCase()}`] });
  const fresh = (withGuard = true) => {
    fixture(withGuard);
    paseo = new FakePaseo();
    sup = new Supervisor(paseo, () => paseo.t);
  };
  beforeEach(() => fresh());
  after(() => rmSync(fx, { recursive: true, force: true }));

  it("runs build -> two reviews -> commit -> done, on files only, with the ledger", async () => {
    await start("T1");
    const [eng] = paseo.live("engineer");
    assert.match(eng.prompt, /r1-report\.json/);
    assert.match(eng.prompt, /You are run by the sup supervisor/);

    await sup.tick(); // still running: nothing happens
    assert.equal(eng.sent.length, 0);

    // Chat text alone does not move the task: a turn without the file is a reminder.
    paseo.finish(eng);
    await sup.tick();
    assert.match(paseo.last(eng), /Your turn ended but/);
    assert.equal(loadRun("T1")!.phase, "build");
    await sup.tick(); // the reminder is queued, not started: no second reminder
    assert.equal(eng.sent.length, 1);

    write("runs/T1/r1-report.json", JSON.stringify({ status: "done", summary: "s", files: ["crates/t1/a.rs"] }));
    paseo.finish(eng);
    await sup.tick();
    const hunters = [...paseo.live("hunt-codex"), ...paseo.live("hunt-claude")];
    assert.equal(hunters.length, 2);

    for (const p of ["codex", "claude"]) write(`runs/T1/r1-review-${p}.json`, JSON.stringify({ verdict: "PASS", findings: [] }));
    for (const h of hunters) paseo.finish(h);
    await sup.tick();
    assert.equal(loadRun("T1")!.phase, "commit");
    assert.match(paseo.last(eng), /Commit it now/);

    write("crates/t1/a.rs", "fn a() { 1; }\n");
    sh("git", "add", "crates/t1/a.rs");
    sh("git", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "T1");
    write("runs/T1/r1-commit.json", JSON.stringify({ sha: sh("git", "rev-parse", "HEAD").trim() }));
    paseo.finish(eng);
    await sup.tick();
    assert.equal(loadRun("T1")!.phase, "done");
    assert.equal(JSON.parse(readFileSync(join(fx, ".claude/guard/ledger.json"), "utf8")).tasks.T1.status, "done");
    assert.ok(eng.archived);
    assert.ok(existsSync(join(fx, "runs/T1/prompts")));
  });

  it("works on a project without a ledger: title and cap from the command", async () => {
    fresh(false);
    await sup.start({ task: "X1", brief: "docs/brief.md", tier: "small", paths: [], title: "Plain task", cap: 1 });
    const run = loadRun("X1")!;
    assert.equal(run.title, "Plain task");
    assert.equal(run.cap, 1);
    const [eng] = paseo.live("engineer");
    write("runs/X1/r1-report.json", JSON.stringify({ status: "done", summary: "s", files: ["anything/at/all.rs"] }));
    paseo.finish(eng);
    await sup.tick();
    assert.equal(loadRun("X1")!.phase, "review");
    const bad = { severity: "important", title: "bug", repro_ran: true, failure_class: "ORDER" };
    write("runs/X1/r1-review-codex.json", JSON.stringify({ verdict: "FAIL", findings: [bad] }));
    write("runs/X1/r1-review-claude.json", JSON.stringify({ verdict: "PASS", findings: [] }));
    for (const h of [...paseo.live("hunt-codex"), ...paseo.live("hunt-claude")]) paseo.finish(h);
    await sup.tick();
    assert.equal(loadRun("X1")!.phase, "capped");
    assert.ok(existsSync(join(fx, "runs/X1/r2-findings.md")));
  });

  it("writes the handover itself when the leaving engineer will not, and starts a fresh one", async () => {
    write("sup.json", JSON.stringify({ ...JSON.parse(readFileSync(join(fx, "sup.json"), "utf8")), limits: { roundsPerEngineer: 1 } }));
    useConfig(loadConfig(fx));
    await start("T2");
    const [eng] = paseo.live("engineer");
    write("runs/T2/r1-report.json", JSON.stringify({ status: "done", summary: "s", files: ["crates/t2/a.rs"] }));
    paseo.finish(eng);
    await sup.tick();
    const bad = { severity: "important", title: "bug", repro_ran: true, failure_class: "ORDER" };
    write("runs/T2/r1-review-codex.json", JSON.stringify({ verdict: "FAIL", findings: [bad] }));
    write("runs/T2/r1-review-claude.json", JSON.stringify({ verdict: "PASS", findings: [] }));
    write("crates/t2/a.rs", "fn a() { /* half done */ }\n");
    for (const h of [...paseo.live("hunt-codex"), ...paseo.live("hunt-claude")]) paseo.finish(h);
    await sup.tick();

    const run = loadRun("T2")!;
    assert.equal(run.round, 2);
    assert.equal(run.handingOver, true);
    assert.match(paseo.last(eng), /handing T2 to a fresh engineer/);
    // The codex reviewer with an open finding is kept to verify it next round.
    assert.equal(run.verifiers.length, 1);

    for (let i = 0; i <= 2; i++) {
      paseo.finish(eng);
      await sup.tick();
    }
    assert.ok(eng.archived);
    const note = readFileSync(join(fx, "runs/T2/handoff.md"), "utf8");
    assert.match(note, /written by the supervisor/);
    assert.match(note, /crates\/t2\/a\.rs/);
    const [next] = paseo.live("engineer");
    assert.notEqual(next.id, eng.id);
    assert.match(next.prompt, /handoff\.md/);
    assert.equal(loadRun("T2")!.phase, "build");
  });

  it("hands over when the engineer's context is large", async () => {
    await start("T2");
    const [eng] = paseo.live("engineer");
    eng.ctx = 250_000;
    write("runs/T2/r1-report.json", JSON.stringify({ status: "done", summary: "s", files: [] }));
    paseo.finish(eng);
    await sup.tick();
    write("runs/T2/r1-review-codex.json", JSON.stringify({ verdict: "FAIL", findings: [{ severity: "important", title: "b", repro_ran: true }] }));
    write("runs/T2/r1-review-claude.json", JSON.stringify({ verdict: "PASS", findings: [] }));
    for (const h of [...paseo.live("hunt-codex"), ...paseo.live("hunt-claude")]) paseo.finish(h);
    await sup.tick();
    assert.match(paseo.last(eng), /context holds 250k tokens/);
  });

  it("cuts a silent running turn with an interrupt; a busy one is left alone", async () => {
    await start("T1");
    const [eng] = paseo.live("engineer");
    paseo.t += 10 * 60_000;
    await sup.tick();
    assert.equal(eng.sent.length, 0);
    paseo.t += 46 * 60_000;
    await sup.tick();
    assert.match(paseo.last(eng), /cut your turn: no activity for 45 min/);
    assert.equal(eng.sent.at(-1)!.behavior, "interrupt");
    assert.equal(loadRun("T1")!.resumes[eng.id], 1);
  });

  it("sends a prompt again when it never started a turn", async () => {
    await start("T1");
    const [eng] = paseo.live("engineer");
    paseo.finish(eng);
    await sup.tick(); // reminder queued
    paseo.t += 6 * 60_000; // ... and never started
    await sup.tick();
    assert.equal(eng.sent.length, 2);
    assert.equal(eng.sent[1].text, eng.sent[0].text);
  });

  it("waits on a rate limit, parks after repeated dropped connections, blocks anything else", async () => {
    await start("T3");
    const [eng] = paseo.live("engineer");
    paseo.finish(eng, "error", "[System Error] You've hit your weekly limit · resets Dec 2 at 1pm");
    await sup.tick();
    let run = loadRun("T3")!;
    assert.equal(run.phase, "build");
    assert.equal(run.retries[eng.id].attempts, 0);
    await sup.tick(); // not due yet
    assert.equal(eng.sent.length, 0);
    paseo.t += 3 * 60_000;
    await sup.tick();
    assert.match(paseo.last(eng), /Continue exactly where you stopped/);

    for (let i = 0; i < 3; i++) {
      paseo.finish(eng, "error", "socket hang up");
      await sup.tick();
      paseo.t += 61 * 60_000;
      await sup.tick();
    }
    assert.equal(loadRun("T3")!.phase, "build");
    paseo.finish(eng, "error", "socket hang up");
    await sup.tick();
    run = loadRun("T3")!;
    assert.equal(run.phase, "blocked");
    assert.match(run.note, /parked after 3 resumes/);

    await sup.resume("T3");
    assert.equal(loadRun("T3")!.phase, "build");
    paseo.finish(eng, "error", "Session start timed out after 180s");
    await sup.tick();
    assert.equal(loadRun("T3")!.phase, "blocked");
  });

  it("resumes an engineer with the owner's decision and waits for a fresh report", async () => {
    await start("T1");
    const [eng] = paseo.live("engineer");
    const file = "runs/T1/r1-report.json";
    write(file, JSON.stringify({ status: "blocked", summary: "decision needed" }));
    paseo.finish(eng);
    await sup.tick();
    assert.equal(loadRun("T1")!.phase, "blocked");

    await sup.steer("T1", "Use the new owner rule.");
    await sup.resume("T1");
    assert.match(paseo.last(eng), /Use the new owner rule/);
    assert.equal(existsSync(join(fx, file)), false);
    await sup.tick();
    assert.equal(loadRun("T1")!.phase, "build");

    write(file, JSON.stringify({ status: "done", summary: "fixed" }));
    paseo.finish(eng);
    await sup.tick();
    assert.equal(loadRun("T1")!.phase, "review");
  });

  it("retries a missing reviewer before accepting any review verdict", async () => {
    await start("T1");
    const [eng] = paseo.live("engineer");
    write("runs/T1/r1-report.json", JSON.stringify({ status: "done", summary: "s", files: [] }));
    paseo.failCreateRole = "hunt-claude";
    paseo.finish(eng);
    await sup.tick();
    const [codex] = paseo.live("hunt-codex");
    write("runs/T1/r1-review-codex.json", JSON.stringify({ verdict: "PASS", findings: [] }));
    paseo.finish(codex);
    await sup.tick();
    assert.equal(loadRun("T1")!.phase, "review");
    assert.deepEqual(loadRun("T1")!.history, []);

    paseo.failCreateRole = null;
    await sup.tick();
    const [claude] = paseo.live("hunt-claude");
    assert.ok(claude);
    assert.equal(paseo.live("hunt-codex")[0]?.id, codex.id);
    assert.equal(paseo.live("hunt-codex").length, 1);
    write("runs/T1/r1-review-claude.json", JSON.stringify({ verdict: "PASS", findings: [] }));
    paseo.finish(claude);
    await sup.tick();
    assert.equal(loadRun("T1")!.phase, "commit");
  });

  it("keeps the CLI watcher alive across blocked and capped runs", async () => {
    await start("T1");
    await start("T2");
    const first = loadRun("T1")!;
    const second = loadRun("T2")!;
    first.phase = "blocked";
    first.note = "decision needed";
    second.phase = "capped";
    second.note = "round limit";
    saveRun(first);
    saveRun(second);

    const child = spawn(process.execPath, [resolve(here, "../src/cli.ts"), "wait", "every=10ms", "timeout=2s"], { cwd: fx });
    let output = "";
    let completed = false;
    child.stdout.on("data", (chunk) => {
      output += String(chunk);
      if (completed || !output.includes("T1 blocked") || !output.includes("T2 capped")) return;
      completed = true;
      first.phase = "done";
      second.phase = "done";
      saveRun(first);
      saveRun(second);
    });
    const code = await new Promise((resolve, reject) => {
      child.once("error", reject);
      child.once("close", resolve);
    });
    assert.equal(code, 0, output);
    assert.match(output, /T1 done/);
    assert.match(output, /T2 done/);
  });

  it("recovers a transition that failed half way, and parks if it keeps failing", async () => {
    await start("T1");
    const [eng] = paseo.live("engineer");
    write("runs/T1/r1-report.json", JSON.stringify({ status: "done", summary: "s", files: [] }));
    paseo.finish(eng);
    await sup.tick();
    for (const p of ["codex", "claude"]) write(`runs/T1/r1-review-${p}.json`, JSON.stringify({ verdict: "PASS", findings: [] }));
    paseo.failSends = 1; // the commit prompt is refused (seen live: Paseo rejected a queued send)
    for (const h of [...paseo.live("hunt-codex"), ...paseo.live("hunt-claude")]) paseo.finish(h);
    await sup.tick();
    assert.equal(loadRun("T1")!.phase, "review"); // half way: waits on no agent
    await sup.tick();
    const run = loadRun("T1")!;
    assert.equal(run.phase, "commit");
    assert.equal(run.history.length, 1);
    assert.match(paseo.last(eng), /Commit it now/);

    await sup.stop("T1");
    fresh();
    await start("T1");
    const [e2] = paseo.live("engineer");
    write("runs/T1/r1-report.json", JSON.stringify({ status: "done", summary: "s", files: [] }));
    paseo.finish(e2);
    await sup.tick();
    for (const p of ["codex", "claude"]) write(`runs/T1/r1-review-${p}.json`, JSON.stringify({ verdict: "PASS", findings: [] }));
    paseo.failSends = 99;
    for (const h of [...paseo.live("hunt-codex"), ...paseo.live("hunt-claude")]) paseo.finish(h);
    for (let i = 0; i < 6; i++) await sup.tick();
    assert.equal(loadRun("T1")!.phase, "blocked");
    assert.match(loadRun("T1")!.note, /parked after 3 resumes of transiti/);
  });

  it("does nothing while halted", async () => {
    await start("T1");
    const [eng] = paseo.live("engineer");
    write("runs/STOP", "x");
    paseo.finish(eng);
    await sup.tick();
    assert.equal(eng.sent.length, 0);
  });
});
