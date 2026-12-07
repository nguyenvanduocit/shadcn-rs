import { appendFileSync, closeSync, existsSync, mkdirSync, openSync, readFileSync, readdirSync, renameSync, statSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import type { Config, Tier } from "./config.ts";
import type { RoundRecord } from "./logic.ts";
import type { Finding } from "./schemas.ts";

export type Phase = "build" | "review" | "design" | "commit" | "done" | "blocked" | "capped" | "stopped";
export type SlotRole = "hunt-codex" | "hunt-claude" | "verify-codex" | "verify-claude" | "architect";
export const TERMINAL = new Set<Phase>(["done", "blocked", "capped", "stopped"]);

/** One agent the current phase waits on, and the file it must write. */
export interface Slot {
  role: SlotRole;
  agentId: string;
  file: string;
  nudges: number;
  done: boolean;
}

export interface Run {
  task: string;
  title: string;
  scope: string;
  brief: string;
  tier: Tier;
  paths: string[];
  phase: Phase;
  /** The phase a blocked or stopped run returns to on resume. */
  resumePhase?: Phase;
  round: number;
  cap: number;
  engineer: { agentId: string; rounds: number; nudges: number } | null;
  slots: Slot[];
  /** Reviewers of the last round that reported IMPORTANT findings; they verify their own next round. */
  verifiers: { role: "codex" | "claude"; agentId: string; findings: Finding[] }[];
  history: RoundRecord[];
  lastDesignRound: number | null;
  /** The prompt each agent is working on: when it was sent. A turn ends after that. */
  sent: Record<string, number>;
  /** Rate-limited agents and when to try again. */
  retries: Record<string, { at: number; attempts: number }>;
  /** Resumes per agent (dropped connection, silent cut, lost prompt) since its last contract file. */
  resumes: Record<string, number>;
  /** The engineer was asked to hand over; a missing note is then written by the supervisor. */
  handingOver: boolean;
  steer: string[];
  note: string;
  updated: string;
}

let cfg: Config | null = null;

export function useConfig(c: Config): void {
  cfg = c;
}

export function config(): Config {
  if (!cfg) throw new Error("sup: no project configuration loaded");
  return cfg;
}

export const runDir = (task: string) => join(config().runs, task);
export const rel = (task: string, name: string) => join(runDir(task), name);
export const abs = (p: string) => join(config().root, p);
export const stopFile = () => join(config().runs, "STOP");

export function exists(p: string): boolean {
  return existsSync(abs(p));
}

export function readText(p: string): string | null {
  try {
    return readFileSync(abs(p), "utf8");
  } catch {
    return null;
  }
}

export function writeText(p: string, text: string): void {
  const full = abs(p);
  mkdirSync(dirname(full), { recursive: true });
  const tmp = `${full}.tmp`;
  writeFileSync(tmp, text);
  renameSync(tmp, full);
}

export function remove(p: string): void {
  if (exists(p)) unlinkSync(abs(p));
}

export function loadRun(task: string): Run | null {
  const text = readText(rel(task, "run.json"));
  return text ? (JSON.parse(text) as Run) : null;
}

export function saveRun(run: Run): void {
  run.updated = new Date().toISOString();
  writeText(rel(run.task, "run.json"), JSON.stringify(run, null, 2) + "\n");
}

export function allRuns(): Run[] {
  const dir = abs(config().runs);
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { withFileTypes: true })
    .filter((d) => d.isDirectory())
    .map((d) => loadRun(d.name))
    .filter((r): r is Run => r !== null);
}

/** One line per event in `<runs>/<TASK>/log.md`; the human-readable trail of a run. */
export function logRun(task: string, line: string): void {
  const full = abs(rel(task, "log.md"));
  mkdirSync(dirname(full), { recursive: true });
  appendFileSync(full, `- ${new Date().toISOString().slice(0, 16).replace("T", " ")} ${line}\n`);
}

function alive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    return (e as NodeJS.ErrnoException).code === "EPERM";
  }
}

/**
 * One `sup` process works on the runs at a time (a `wait` loop and a `steer` from another shell may
 * overlap). The lock is a file holding the owner's pid; a dead owner's lock is taken over.
 */
export async function withLock<T>(fn: () => Promise<T>, waitMs = 120_000): Promise<T> {
  const file = abs(join(config().runs, ".lock"));
  mkdirSync(dirname(file), { recursive: true });
  const until = Date.now() + waitMs;
  for (;;) {
    try {
      const fd = openSync(file, "wx");
      writeFileSync(fd, String(process.pid));
      closeSync(fd);
      break;
    } catch (e) {
      if ((e as NodeJS.ErrnoException).code !== "EEXIST") throw e;
      const pid = Number(readFileSync(file, "utf8").trim());
      const age = Date.now() - statSync(file).mtimeMs;
      if (!pid || !alive(pid) || age > 30 * 60_000) {
        unlinkSync(file);
        continue;
      }
      if (Date.now() > until) throw new Error(`sup: another sup process (pid ${pid}) holds ${file}`);
      await new Promise((r) => setTimeout(r, 250));
    }
  }
  try {
    return await fn();
  } finally {
    if (existsSync(file) && readFileSync(file, "utf8").trim() === String(process.pid)) unlinkSync(file);
  }
}
