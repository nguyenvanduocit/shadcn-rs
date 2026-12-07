import { execFile } from "node:child_process";
import { readFileSync } from "node:fs";
import { promisify } from "node:util";
import type { Role, Tier } from "./config.ts";
import { backoff, classifyFailure, fallbackHandoff, mergeReviews, needsHandoff, nextAfterReview, outsideClaim, turnVerdict } from "./logic.ts";
import type { PaseoPort } from "./paseo.ts";
import { architectPrompt, commitPrompt, engineerPrompt, findingsMarkdown, handoffPrompt, huntPrompt, nextRoundPrompt, resumeEngineerPrompt, verifyPrompt } from "./prompts.ts";
import * as schema from "./schemas.ts";
import {
  abs, allRuns, config, exists, loadRun, logRun, readText, rel, remove, saveRun, stopFile, TERMINAL, writeText, type Run, type Slot, type SlotRole,
} from "./state.ts";

const exec = promisify(execFile);

interface LedgerTask { status: string; round: number; cap: number; title: string; paths?: string[] }

function ledger(): Record<string, LedgerTask> | null {
  const g = config().guard;
  if (!g) return null;
  return (JSON.parse(readFileSync(abs(g.ledger), "utf8")) as { tasks: Record<string, LedgerTask> }).tasks;
}

/** The project's task guard, when sup.json names one. Without it every call succeeds and does nothing. */
async function guard(...args: string[]): Promise<{ ok: boolean; out: string }> {
  const g = config().guard;
  if (!g) return { ok: true, out: "" };
  const [cmd, ...pre] = g.cmd;
  try {
    const { stdout, stderr } = await exec(cmd, [...pre, ...args, ...(g.as ?? [])], { cwd: config().root, timeout: 30_000 });
    return { ok: true, out: (stdout + stderr).trim() };
  } catch (e) {
    const err = e as { stdout?: string; stderr?: string; message: string };
    return { ok: false, out: ((err.stdout ?? "") + (err.stderr ?? "") || err.message).trim() };
  }
}

async function git(...args: string[]): Promise<string> {
  try {
    const { stdout } = await exec("git", ["-C", config().root, ...args], { timeout: 20_000, maxBuffer: 4 << 20 });
    return stdout;
  } catch (e) {
    return `(git ${args[0]} failed: ${(e as Error).message.slice(0, 200)})`;
  }
}

async function commitExists(sha: string): Promise<boolean> {
  try {
    await exec("git", ["-C", config().root, "cat-file", "-e", `${sha}^{commit}`], { timeout: 10_000 });
    return true;
  } catch {
    return false;
  }
}

const short = (id: string) => id.slice(0, 8);

export interface StartInput { task: string; brief: string; tier: Tier; paths: string[]; scope?: string; title?: string; cap?: number }

/**
 * The outer loop of a task, as a CLI: every `tick` polls the agents the runs wait on and moves each
 * run through build -> review -> (fix | design) -> commit, starting a fresh, short agent for each job.
 * There is no daemon: all state lives in `<runs>/<TASK>/` (run.json, log.md and the contract files),
 * so any `sup` invocation in any shell picks up where the last one stopped.
 */
export class Supervisor {
  paseo: PaseoPort;
  now: () => number;

  constructor(paseo: PaseoPort, now: () => number = Date.now) {
    this.paseo = paseo;
    this.now = now;
  }

  private halted(): boolean {
    return exists(stopFile());
  }

  // ------------------------------------------------------------------ agent effects
  /** Keep every prompt in the run directory: an audit trail, and the text to send again if it is lost. */
  private keep(run: Run, id: string, text: string): void {
    writeText(rel(run.task, `prompts/${short(id)}-${this.now()}.md`), text);
    writeText(rel(run.task, `prompts/${short(id)}-last.md`), text);
  }

  private async spawn(run: Run, role: "engineer" | SlotRole, model: Role, title: string, prompt: string): Promise<string> {
    if (this.halted()) throw new Error(`${stopFile()} exists; sup starts no agents.`);
    const m = config().models[model][run.tier];
    const sentAt = this.now();
    const id = await this.paseo.create({ model: m, cwd: config().root, title: `${title}`.slice(0, 80), prompt, labels: { "sup-task": run.task, "sup-role": role } });
    run.sent[id] = sentAt;
    this.keep(run, id, prompt);
    logRun(run.task, `r${run.round} started ${role} ${short(id)} (${m.provider}${m.thinking ? ` ${m.thinking}` : ""})`);
    return id;
  }

  private async send(run: Run, id: string, text: string, behavior: "queue" | "interrupt" = "queue"): Promise<void> {
    if (this.halted()) throw new Error(`${stopFile()} exists; sup sends no prompts.`);
    const sentAt = this.now();
    await this.paseo.send(id, text, behavior);
    run.sent[id] = sentAt;
    this.keep(run, id, text);
  }

  private async archive(run: Run, id: string): Promise<void> {
    delete run.sent[id];
    delete run.retries[id];
    delete run.resumes[id];
    await this.paseo.archive(id);
  }

  private others(task: string): string[] {
    return Object.entries(ledger() ?? {})
      .filter(([k, t]) => k !== task && t.status === "active")
      .map(([k, t]) => `${k} (${(t.paths ?? []).slice(0, 4).join(", ")}${(t.paths ?? []).length > 4 ? ", ..." : ""})`);
  }

  private block(run: Run, phase: "blocked" | "capped", why: string): void {
    if (!TERMINAL.has(run.phase)) run.resumePhase = run.phase;
    run.phase = phase;
    run.note = why;
    saveRun(run);
    logRun(run.task, `${phase.toUpperCase()}: ${why}`);
  }

  /** Remind an agent that ended its turn without its contract file; block after the limit. */
  private async nudge(run: Run, id: string, count: number, why: string, what: string): Promise<number> {
    if (count >= config().limits.nudges) {
      this.block(run, "blocked", `${short(id)} ended ${count + 1} turns without ${what}: ${why}`);
      return count + 1;
    }
    await this.send(run, id, `Your turn ended but ${why}. If your job is finished, write ${what} now as the prompt asked. If you cannot finish, say why in that file (an engineer uses "status": "blocked"). The supervisor reads only the file.`);
    logRun(run.task, `reminded ${short(id)}: ${why}`);
    return count + 1;
  }

  /**
   * Spend one resume of `id`. Past the limit the run parks, so a hang cannot loop forever. False when
   * parked.
   */
  private countResume(run: Run, id: string, why: string): boolean {
    const n = (run.resumes[id] ?? 0) + 1;
    run.resumes[id] = n;
    if (n > config().limits.resumes) {
      this.block(run, "blocked", `parked after ${n - 1} resumes of ${short(id)} without progress; last: ${why}`);
      return false;
    }
    saveRun(run);
    return true;
  }

  /** A contract file arrived: the agent made progress, so its resume budget starts over. */
  private progressed(run: Run, id: string): void {
    delete run.resumes[id];
    delete run.resumes.transition;
  }

  // ------------------------------------------------------------------ commands
  async start(input: StartInput): Promise<string> {
    const existing = loadRun(input.task);
    if (existing && !TERMINAL.has(existing.phase)) throw new Error(`${input.task} already runs (phase ${existing.phase}).`);
    if (existing?.phase === "done") throw new Error(`${input.task} is done.`);
    if (existing) throw new Error(`${input.task} has a ${existing.phase} run; use \`sup resume ${input.task}\`.`);
    if (!exists(input.brief)) throw new Error(`Brief ${input.brief} does not exist.`);
    const tasks = ledger();
    let title = input.title ?? input.task;
    let cap = input.cap ?? config().limits.cap;
    let paths = input.paths;
    let round = 1;
    if (tasks) {
      let t = tasks[input.task];
      if (!t) throw new Error(`${input.task} is not in the ledger ${config().guard!.ledger}.`);
      if (input.paths.length) {
        const r = await guard("claim", input.task, ...input.paths);
        if (!r.ok) throw new Error(r.out);
      }
      if (t.status === "planned") {
        const r = await guard("start", input.task);
        if (!r.ok) throw new Error(r.out);
      } else if (t.status !== "active") {
        throw new Error(`${input.task} is ${t.status} in the ledger.`);
      }
      t = ledger()![input.task];
      round = t.round + 1;
      const r = await guard("round", input.task, String(round));
      if (!r.ok) throw new Error(r.out);
      title = input.title ?? t.title;
      cap = t.cap;
      paths = t.paths ?? input.paths;
    }
    const run: Run = {
      task: input.task, title, scope: input.scope || `${title}, as the brief ${input.brief} defines it.`,
      brief: input.brief, tier: input.tier, paths, phase: "build", round, cap,
      engineer: null, slots: [], verifiers: [], history: [], lastDesignRound: null,
      sent: {}, retries: {}, resumes: {}, handingOver: false, steer: [], note: "", updated: "",
    };
    saveRun(run);
    const id = await this.spawn(run, "engineer", "engineer", `[guard:${run.task} r${round}] engineer`, engineerPrompt(run, false));
    run.engineer = { agentId: id, rounds: 0, nudges: 0 };
    saveRun(run);
    return `${run.task} started: round ${round}/${run.cap}, engineer ${short(id)}.`;
  }

  async stop(task: string): Promise<string> {
    const run = loadRun(task);
    if (!run) throw new Error(`No run for ${task}.`);
    if (!TERMINAL.has(run.phase)) run.resumePhase = run.phase;
    run.phase = "stopped";
    run.retries = {};
    run.note = "stopped by the owner";
    saveRun(run);
    logRun(task, "stopped by the owner; agents are left for inspection");
    return `${task} stopped. Its agents keep their state; \`sup resume ${task}\` continues.`;
  }

  async steer(task: string, text: string): Promise<string> {
    const run = loadRun(task);
    if (!run) throw new Error(`No run for ${task}.`);
    run.steer.push(text);
    saveRun(run);
    logRun(task, `owner note: ${text}`);
    return `Noted for ${task}; it goes into the engineer's next prompt.`;
  }

  async resume(task: string): Promise<string> {
    const run = loadRun(task);
    if (!run) throw new Error(`No run for ${task}.`);
    if (!TERMINAL.has(run.phase)) return `${task} is already running (${run.phase}).`;
    if (run.phase === "done") throw new Error(`${task} is done.`);
    if (run.phase === "capped") {
      const t = ledger()?.[task];
      const cap = t?.cap ?? run.cap;
      if (run.round + 1 > cap) throw new Error(`${task} is at its cap ${cap}. Close it, or raise the cap${t ? " in the ledger" : ""} first.`);
      run.cap = cap;
      run.phase = "review";
      run.note = "";
      run.resumes = {};
      saveRun(run);
      await this.beginRound(run, run.round + 1);
      if (loadRun(task)?.phase === "build") logRun(task, `resumed by the owner at round ${run.round}/${run.cap}`);
      return `${task} resumed at round ${run.round}.`;
    }
    const phase = run.resumePhase ?? "build";
    const engineer = run.engineer;
    if (phase === "build" && engineer) {
      const file = rel(task, `r${run.round}-report.json`);
      const previous = readText(file);
      const report = schema.parse(file, previous, schema.engineerReport);
      if (previous !== null && report.ok && report.data.status === "blocked") {
        const archive = rel(task, `r${run.round}-blocked-${this.now()}.json`);
        writeText(archive, previous);
        remove(file);
        try {
          await this.send(run, engineer.agentId, resumeEngineerPrompt(run));
        } catch (error) {
          writeText(file, previous);
          remove(archive);
          throw error;
        }
        run.steer = [];
        engineer.nudges = 0;
        delete run.retries[engineer.agentId];
        run.resumes = {};
        run.phase = phase;
        run.note = "";
        saveRun(run);
        logRun(task, "resumed by the owner (build); waiting for a fresh engineer report");
        return `${task} resumed (build); the engineer was prompted to continue.`;
      }
    }
    run.phase = phase;
    run.slots = run.slots.map((s) => ({ ...s, nudges: 0 }));
    if (run.engineer) run.engineer.nudges = 0;
    run.note = "";
    run.resumes = {}; // the owner's resume starts every budget over
    // Whatever the agents did while the run was stopped counts as a finished turn on the next tick.
    for (const w of this.waited(run)) run.sent[w.id] = 0;
    saveRun(run);
    logRun(task, `resumed by the owner (${run.phase})`);
    return `${task} resumed (${run.phase}); the next tick picks its agents up.`;
  }

  status(): string {
    const runs = allRuns();
    const halted = this.halted() ? `${stopFile()} present: nothing new starts.\n` : "";
    if (!runs.length) return `${halted}No supervised runs. Start one with: sup start <TASK> <brief> tier=core|ordinary|small [paths=a,b].`;
    return halted + runs.map((r) => {
      const waiting = this.waited(r).map((w) => `${w.role}:${short(w.id)}`).join(" ");
      const retry = Object.keys(r.retries).length ? ` retry ${Object.keys(r.retries).length}` : "";
      const ctx = r.engineer ? this.paseo.contextTokens(r.engineer.agentId) : null;
      return `${r.task} ${r.phase} r${r.round}/${r.cap}${TERMINAL.has(r.phase) ? "" : ` waiting ${waiting || "-"}`}${ctx ? ` eng-ctx ${Math.round(ctx / 1000)}k` : ""}${retry}${TERMINAL.has(r.phase) && r.note ? ` | ${r.note}` : ""}`;
    }).join("\n");
  }

  // ------------------------------------------------------------------ the loop
  /** The agents a run is waiting on right now. */
  waited(run: Run): { id: string; role: string }[] {
    if (TERMINAL.has(run.phase)) return [];
    return run.phase === "build" || run.phase === "commit"
      ? (run.engineer ? [{ id: run.engineer.agentId, role: "engineer" }] : [])
      : run.slots.filter((s) => !s.done).map((s) => ({ id: s.agentId, role: s.role }));
  }

  /** One pass over every live run. Safe to call at any time and from any shell (under the lock). */
  async tick(): Promise<void> {
    if (this.halted()) return;
    for (const r of allRuns()) {
      if (TERMINAL.has(r.phase)) continue;
      if (!this.waited(r).length || (r.phase === "review" && this.reviewersMissing(r))) {
        try {
          await this.recover(r);
        } catch (e) {
          console.error(`sup: ${r.task} recovery: ${(e as Error).message.slice(0, 300)}`);
        }
        continue;
      }
      for (const w of this.waited(r)) {
        const run = loadRun(r.task);
        if (!run || !this.waited(run).some((x) => x.id === w.id)) continue;
        try {
          await this.poll(run, w.id, w.role);
        } catch (e) {
          // Not logged to the run: a Paseo outage would repeat this every tick. The next tick retries.
          console.error(`sup: ${run.task} ${w.role} ${short(w.id)}: ${(e as Error).message.slice(0, 300)}`);
        }
      }
    }
  }

  /**
   * A live run that waits on no agent: a transition failed half way (Paseo refused a send, a spawn
   * failed). Redo the transition from the files; each attempt spends a resume, so a lasting failure
   * parks the run for the owner instead of looping.
   */
  private async recover(run: Run): Promise<void> {
    if (run.phase === "review" && this.reviewersMissing(run)) {
      const why = "review is missing a required reviewer";
      if (!this.countResume(run, "transition", why)) return;
      const file = rel(run.task, `r${run.round}-report.json`);
      const report = schema.parse(file, readText(file), schema.engineerReport);
      if (!report.ok) return this.block(run, "blocked", `cannot recover review: ${report.why}`);
      logRun(run.task, `recovering: ${why}`);
      await this.startReview(run, report.data);
      this.progressed(run, "transition");
      saveRun(run);
      return;
    }
    const why = `${run.phase} waits on no agent (an earlier transition failed)`;
    if (!this.countResume(run, "transition", why)) return;
    logRun(run.task, `recovering: ${why}`);
    if (run.phase === "review" && run.slots.length && run.slots.every((s) => s.done)) return this.advance(run);
    if ((run.phase === "build" || run.phase === "commit") && !run.engineer) {
      const prompt = run.phase === "commit" ? commitPrompt(run) : engineerPrompt(run, exists(rel(run.task, "handoff.md")));
      const id = await this.spawn(run, "engineer", "engineer", `[guard:${run.task} r${run.round}] engineer`, prompt);
      run.engineer = { agentId: id, rounds: 0, nudges: 0 };
      saveRun(run);
      return;
    }
    this.block(run, "blocked", `${why}; fix the cause and \`sup resume ${run.task}\``);
  }

  private async poll(run: Run, id: string, role: string): Promise<void> {
    const L = config().limits;
    const retry = run.retries[id];
    if (retry) {
      if (retry.at > this.now()) return;
      const st = await this.paseo.state(id);
      if (st?.status !== "running") await this.send(run, id, "The last turn failed on a rate limit or a dropped connection. Continue exactly where you stopped.");
      delete run.retries[id];
      saveRun(run);
      logRun(run.task, `resumed ${role} ${short(id)} after retry ${retry.attempts + 1}`);
      return;
    }
    const st = await this.paseo.state(id);
    const sentAt = run.sent[id] ?? 0;
    const verdict = turnVerdict({
      status: st?.status ?? null,
      updatedAt: st?.updatedAt ?? 0,
      sentAt,
      lastActivity: Math.max(st?.updatedAt ?? 0, this.paseo.lastActivity(id) ?? 0),
      now: this.now(),
      silentMs: L.silentMinutes * 60_000,
      startMs: L.startMinutes * 60_000,
    });
    switch (verdict) {
      case "waiting":
      case "running":
        return;
      case "gone":
        return this.block(run, "blocked", `${role} ${short(id)} is gone (closed or archived) before writing its file`);
      case "silent": {
        const why = `no activity for ${L.silentMinutes} min`;
        if (!this.countResume(run, id, why)) return;
        logRun(run.task, `watchdog: ${role} ${short(id)} ${why}; cutting the turn`);
        await this.send(run, id, `The supervisor cut your turn: ${why}. Continue where you stopped. If a command hung, do not rerun it as is: find out why, and say so in your result file.`, "interrupt");
        saveRun(run);
        return;
      }
      case "not-started": {
        const why = `the prompt sent ${Math.round((this.now() - sentAt) / 60_000)} min ago never started a turn`;
        if (!this.countResume(run, id, why)) return;
        logRun(run.task, `${role} ${short(id)}: ${why}; sending it again`);
        await this.send(run, id, readText(rel(run.task, `prompts/${short(id)}-last.md`)) ?? "Continue your task where you stopped.");
        saveRun(run);
        return;
      }
      case "failed": {
        const message = await this.paseo.lastError(id);
        const kind = classifyFailure(message);
        const what = `${role} ${short(id)} failed (${message.slice(0, 160)})`;
        delete run.sent[id];
        if (kind === "fatal") return this.block(run, "blocked", what);
        // A dropped connection counts against the resume budget; a rate limit only waits.
        if (kind === "transient" && !this.countResume(run, id, what)) return;
        const attempts = (run.retries[id]?.attempts ?? -1) + 1;
        run.retries[id] = { at: this.now() + backoff(attempts, L.retryMinutes), attempts };
        saveRun(run);
        logRun(run.task, `${what}; ${kind} retry in ${backoff(attempts, L.retryMinutes) / 60_000} min`);
        return;
      }
      case "ended":
        delete run.sent[id];
        saveRun(run);
        return this.handle(run, id, role);
    }
  }

  private async handle(run: Run, id: string, role: string): Promise<void> {
    if (role === "engineer") return this.onEngineer(run, id);
    const slot = run.slots.find((s) => s.agentId === id && !s.done);
    if (!slot) return;
    if (slot.role === "architect") return this.onArchitect(run, slot);
    return this.onReviewer(run, slot);
  }

  private async onEngineer(run: Run, id: string): Promise<void> {
    if (!run.engineer || run.engineer.agentId !== id) return;
    if (run.phase === "commit") {
      const file = rel(run.task, `r${run.round}-commit.json`);
      const p = schema.parse(file, readText(file), schema.commit);
      if (!p.ok || !(await commitExists(p.data.sha))) {
        run.engineer.nudges = await this.nudge(run, id, run.engineer.nudges, p.ok ? `commit ${p.data.sha} does not exist` : p.why, file);
        if (run.phase === "commit") saveRun(run);
        return;
      }
      const done = await guard("done", run.task);
      run.phase = "done";
      run.note = `committed ${p.data.sha.slice(0, 10)}${done.ok ? "" : `; guard done failed: ${done.out}`}`;
      for (const v of run.verifiers) await this.archive(run, v.agentId);
      await this.archive(run, id);
      saveRun(run);
      logRun(run.task, `DONE: committed ${p.data.sha.slice(0, 10)} after ${run.round} round(s)`);
      return;
    }
    if (run.phase !== "build") return;
    const file = rel(run.task, `r${run.round}-report.json`);
    const p = schema.parse(file, readText(file), schema.engineerReport);
    if (!p.ok) {
      // A leaving engineer that will not write its handover does not stop the run.
      if (run.handingOver && run.engineer.nudges >= config().limits.nudges) return this.replaceEngineer(run, `no report after ${run.engineer.nudges} reminders`);
      run.engineer.nudges = await this.nudge(run, id, run.engineer.nudges, p.why, file);
      if (run.phase === "build") saveRun(run);
      return;
    }
    const report = p.data;
    this.progressed(run, id);
    if (report.status === "blocked") return this.block(run, "blocked", `engineer: ${report.blocked_reason ?? report.summary}`);
    if (report.status === "handoff") {
      writeText(rel(run.task, `r${run.round}-handoff-report.json`), readText(file) ?? "");
      remove(file);
      return this.replaceEngineer(run, exists(rel(run.task, "handoff.md")) ? "" : "it reported handoff without writing handoff.md");
    }
    run.paths = ledger()?.[run.task]?.paths ?? run.paths;
    const outside = outsideClaim(report.files, run.paths, [...config().exempt, config().runs + "/"]);
    if (outside.length) {
      run.engineer.nudges = await this.nudge(run, id, run.engineer.nudges,
        `the report names files outside the claimed paths (${outside.join(", ")}); undo those edits or get them claimed, then rewrite the report`, file);
      if (run.phase === "build") saveRun(run);
      return;
    }
    run.engineer.rounds += 1;
    run.engineer.nudges = 0;
    await this.startReview(run, report);
  }

  /** Ask the engineer to hand over. The previous handoff.md is set aside so a new one is detectable. */
  private async startHandover(run: Run, why: string): Promise<void> {
    if (!run.engineer) return;
    const old = readText(rel(run.task, "handoff.md"));
    if (old !== null) {
      writeText(rel(run.task, `handoff-before-r${run.round}.md`), old);
      remove(rel(run.task, "handoff.md"));
    }
    run.handingOver = true;
    run.engineer.nudges = 0;
    logRun(run.task, `handover of ${short(run.engineer.agentId)}: ${why}`);
    await this.send(run, run.engineer.agentId, handoffPrompt(run, why));
    saveRun(run);
  }

  /** Archive the engineer and start a fresh one; write the handover from git if it wrote none. */
  private async replaceEngineer(run: Run, missing: string): Promise<void> {
    const old = run.engineer;
    if (missing || !exists(rel(run.task, "handoff.md"))) {
      const paths = run.paths.length ? run.paths : ["."];
      writeText(rel(run.task, "handoff.md"), fallbackHandoff({
        task: run.task, round: run.round, why: missing || "handoff.md missing",
        status: await git("status", "--porcelain", "--", ...paths),
        diffStat: await git("diff", "--stat", "--", ...paths),
        report: readText(rel(run.task, `r${run.round}-handoff-report.json`)) ?? readText(rel(run.task, `r${run.round - 1}-report.json`)),
        log: readText(rel(run.task, "log.md")) ?? "",
      }));
      logRun(run.task, `wrote a fallback handover (${missing || "handoff.md missing"})`);
    }
    if (old) await this.archive(run, old.agentId);
    run.handingOver = false;
    run.engineer = null;
    const id = await this.spawn(run, "engineer", "engineer", `[guard:${run.task} r${run.round}] engineer (handoff)`, engineerPrompt(run, true));
    run.engineer = { agentId: id, rounds: 0, nudges: 0 };
    saveRun(run);
  }

  private reviewersMissing(run: Run): boolean {
    const roles = ["hunt-codex", "hunt-claude", ...run.verifiers.map((v) => `verify-${v.role}`)];
    return roles.some((role) => !run.slots.some((slot) => slot.role === role));
  }

  private async startReview(run: Run, report: schema.EngineerReport): Promise<void> {
    if (run.phase !== "review") {
      run.phase = "review";
      run.slots = [];
      saveRun(run);
    }
    const others = this.others(run.task);
    for (const provider of ["codex", "claude"] as const) {
      if (run.slots.some((s) => s.role === `hunt-${provider}`)) continue;
      const file = rel(run.task, `r${run.round}-review-${provider}.json`);
      const id = await this.spawn(run, `hunt-${provider}`, provider, `[guard:${run.task} r${run.round}] ${provider} hunt`,
        huntPrompt(run, provider, file, report.claims, report.files, others));
      run.slots.push({ role: `hunt-${provider}`, agentId: id, file, nudges: 0, done: false });
      saveRun(run);
    }
    for (const v of run.verifiers) {
      if (run.slots.some((s) => s.role === `verify-${v.role}`)) continue;
      const file = rel(run.task, `r${run.round}-verify-${v.role}.json`);
      let id = v.agentId;
      try {
        await this.send(run, id, verifyPrompt(run, file, v.findings, report.claims, false));
      } catch {
        id = await this.spawn(run, `verify-${v.role}`, v.role, `[guard:${run.task} r${run.round}] ${v.role} verify`, verifyPrompt(run, file, v.findings, report.claims, true));
      }
      run.slots.push({ role: `verify-${v.role}`, agentId: id, file, nudges: 0, done: false });
      saveRun(run);
    }
  }

  private async onReviewer(run: Run, slot: Slot): Promise<void> {
    const text = readText(slot.file);
    const p = slot.role.startsWith("verify") ? schema.parse(slot.file, text, schema.verify) : schema.parse(slot.file, text, schema.review);
    if (!p.ok) {
      slot.nudges = await this.nudge(run, slot.agentId, slot.nudges, p.why, slot.file);
      if (!TERMINAL.has(run.phase)) saveRun(run);
      return;
    }
    slot.done = true;
    this.progressed(run, slot.agentId);
    saveRun(run);
    if (!this.reviewersMissing(run) && run.slots.every((s) => s.done)) await this.advance(run);
  }

  /** Merge a finished review round and move the task on. */
  private async advance(run: Run): Promise<void> {
    const reviews: Record<string, schema.Review> = {};
    const verifies: Record<string, schema.Verify> = {};
    for (const s of run.slots) {
      if (s.role.startsWith("hunt")) {
        const p = schema.parse(s.file, readText(s.file), schema.review);
        if (p.ok) reviews[s.role.slice(5)] = p.data;
      } else if (s.role.startsWith("verify")) {
        const p = schema.parse(s.file, readText(s.file), schema.verify);
        if (p.ok) verifies[s.role.slice(7)] = p.data;
      }
    }
    const merged = mergeReviews(reviews, verifies);
    // A recovered transition runs this again for the same round: keep one record per round.
    run.history = run.history.filter((h) => h.round !== run.round);
    run.history.push({ round: run.round, verdict: merged.verdict, failureClasses: merged.failureClasses, important: merged.important.length });
    writeText(rel(run.task, `r${run.round}-merged.md`), findingsMarkdown(run, run.round + 1, merged));
    for (const f of merged.other.filter((x) => x.severity === "out-of-scope")) {
      await guard("issue", run.task, "triage", f.class, `${f.title} ${f.path} (reviewer ${f.by}, ${run.task} r${run.round})`);
    }
    logRun(run.task, `r${run.round} review ${merged.verdict}: ${merged.important.length} important, ${merged.reopened.length} not fixed, ${merged.plausible.length} plausible; classes ${merged.failureClasses.join(", ") || "-"}`);

    // Reviewers whose findings are still open verify them next round; the rest are archived.
    const keep: Run["verifiers"] = [];
    for (const s of run.slots.filter((x) => x.role !== "architect")) {
      const hunt = s.role.startsWith("hunt");
      const by = (hunt ? s.role.slice(5) : s.role.slice(7)) as "codex" | "claude";
      const own = hunt
        ? merged.important.filter((f) => f.by === by)
        : (run.verifiers.find((v) => v.role === by)?.findings ?? []).filter((f) => merged.reopened.some((r) => r.by === by && r.title === f.title));
      const existing = keep.find((k) => k.role === by);
      if (own.length && merged.verdict === "FAIL") {
        if (existing && hunt) {
          await this.archive(run, existing.agentId);
          existing.agentId = s.agentId;
          existing.findings = [...existing.findings, ...own];
        } else if (existing) {
          existing.findings = [...own, ...existing.findings];
          await this.archive(run, s.agentId);
        } else {
          keep.push({ role: by, agentId: s.agentId, findings: own });
        }
      } else {
        await this.archive(run, s.agentId);
      }
    }
    run.verifiers = keep;
    run.slots = [];

    const next = nextAfterReview(run.round, run.cap, merged, run.history.slice(0, -1), run.lastDesignRound);
    if (next.kind === "commit") {
      run.phase = "commit";
      run.steer = [];
      if (run.engineer) {
        run.engineer.nudges = 0;
        await this.send(run, run.engineer.agentId, commitPrompt(run));
      } else {
        const id = await this.spawn(run, "engineer", "engineer", `[guard:${run.task} r${run.round}] commit`, commitPrompt(run));
        run.engineer = { agentId: id, rounds: 0, nudges: 0 };
      }
      saveRun(run);
      logRun(run.task, `review PASS at round ${run.round}; committing`);
      return;
    }
    writeText(rel(run.task, `r${run.round + 1}-findings.md`), findingsMarkdown(run, run.round + 1, merged));
    if (next.kind === "capped") return this.block(run, "capped", `${next.reason}. Close it, or raise the cap, then \`sup resume ${run.task}\`.`);
    if (next.kind === "design") {
      run.phase = "design";
      run.lastDesignRound = run.round;
      const file = rel(run.task, "design.json");
      const id = await this.spawn(run, "architect", "architect", `[guard:${run.task}] architect design`, architectPrompt(run, next.repeated));
      run.slots = [{ role: "architect", agentId: id, file, nudges: 0, done: false }];
      saveRun(run);
      logRun(run.task, `round ${run.round} repeated class ${next.repeated.join(", ")}; design step by the architect`);
      return;
    }
    await this.beginRound(run, next.round);
  }

  /** Open fix round `round`: record it in the guard, then reuse or hand over the engineer. */
  private async beginRound(run: Run, round: number): Promise<void> {
    const g = await guard("round", run.task, String(round));
    if (!g.ok) return this.block(run, "capped", g.out);
    run.round = round;
    run.phase = "build";
    run.slots = [];
    const eng = run.engineer;
    if (!eng) {
      const id = await this.spawn(run, "engineer", "engineer", `[guard:${run.task} r${round}] engineer`, engineerPrompt(run, exists(rel(run.task, "handoff.md"))));
      run.engineer = { agentId: id, rounds: 0, nudges: 0 };
      run.steer = [];
      saveRun(run);
      return;
    }
    eng.nudges = 0;
    const L = config().limits;
    const why = needsHandoff(this.paseo.contextTokens(eng.agentId), eng.rounds, L.handoffTokens, L.roundsPerEngineer);
    saveRun(run);
    if (why) await this.startHandover(run, why);
    else await this.send(run, eng.agentId, nextRoundPrompt(run));
    run.steer = [];
    saveRun(run);
  }

  private async onArchitect(run: Run, slot: Slot): Promise<void> {
    const p = schema.parse(slot.file, readText(slot.file), schema.design);
    if (!p.ok || !exists(rel(run.task, "design.md"))) {
      slot.nudges = await this.nudge(run, slot.agentId, slot.nudges, p.ok ? `${rel(run.task, "design.md")} is missing` : p.why, slot.file);
      if (!TERMINAL.has(run.phase)) saveRun(run);
      return;
    }
    slot.done = true;
    this.progressed(run, slot.agentId);
    await this.archive(run, slot.agentId);
    logRun(run.task, `design: ${p.data.decision}`);
    if (!p.data.continue) return this.block(run, "blocked", `architect: ${p.data.reason || p.data.decision}`);
    // A design changes the model the engineer works from: a fresh engineer takes over.
    const g = await guard("round", run.task, String(run.round + 1));
    if (!g.ok) return this.block(run, "capped", g.out);
    run.round += 1;
    run.phase = "build";
    run.slots = [];
    saveRun(run);
    if (run.engineer) await this.startHandover(run, "design step changed the model");
    else await this.beginRound(run, run.round);
  }
}

/** Halt or unhalt: while the stop file exists, no agent is started or prompted. */
export function halt(on: boolean): string {
  if (on) {
    writeText(stopFile(), `halted ${new Date().toISOString()}\n`);
    return `Halted: ${stopFile()} written. Running turns finish; nothing new starts.`;
  }
  remove(stopFile());
  return "Unhalted.";
}
