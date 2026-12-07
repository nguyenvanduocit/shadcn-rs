import type { Finding, Review, Verify } from "./schemas.ts";

/** Pure decisions of the supervisor. No IO here, so every rule is unit-tested. */

export interface RoundRecord {
  round: number;
  verdict: "PASS" | "FAIL";
  failureClasses: string[];
  important: number;
}

export interface Merged {
  verdict: "PASS" | "FAIL";
  /** IMPORTANT findings that carry a run repro (the evidence gate), from hunters. */
  important: (Finding & { by: string })[];
  /** Findings without a run repro, downgraded from IMPORTANT. */
  plausible: (Finding & { by: string })[];
  /** Verified findings that are still open (NOT_FIXED or CHANGED). */
  reopened: { by: string; title: string; status: string; output: string }[];
  other: (Finding & { by: string })[];
  failureClasses: string[];
}

/**
 * Merge the reviews of one round. An IMPORTANT finding counts only with a repro that ran (evidence
 * gate); otherwise it is PLAUSIBLE and does not fail the round. A verifier's NOT_FIXED or CHANGED
 * fails the round like a new IMPORTANT finding.
 */
export function mergeReviews(reviews: Record<string, Review>, verifies: Record<string, Verify>): Merged {
  const important: Merged["important"] = [];
  const plausible: Merged["plausible"] = [];
  const other: Merged["other"] = [];
  for (const [by, review] of Object.entries(reviews)) {
    for (const f of review.findings) {
      if (f.severity === "important" && f.repro_ran) important.push({ ...f, by });
      else if (f.severity === "important" || f.severity === "plausible") plausible.push({ ...f, by, severity: "plausible" });
      else other.push({ ...f, by });
    }
  }
  const reopened: Merged["reopened"] = [];
  for (const [by, v] of Object.entries(verifies)) {
    for (const r of v.results) if (r.status !== "FIXED") reopened.push({ by, ...r });
  }
  const failureClasses = [...new Set(important.map((f) => f.failure_class.trim()).filter(Boolean))].sort();
  const verdict = important.length === 0 && reopened.length === 0 ? "PASS" : "FAIL";
  return { verdict, important, plausible, reopened, other, failureClasses };
}

export type Next =
  | { kind: "commit" }
  | { kind: "build"; round: number }
  | { kind: "design"; repeated: string[] }
  | { kind: "capped"; reason: string };

/**
 * After a merged review: commit on PASS; past the cap, stop. A round that repeats a failure class of
 * the previous round goes to the architect instead of another fix round. If the class repeats again
 * right after a design step, the design did not close it: stop for the owner rather than loop.
 */
export function nextAfterReview(round: number, cap: number, merged: Merged, history: RoundRecord[], lastDesignRound: number | null): Next {
  if (merged.verdict === "PASS") return { kind: "commit" };
  if (round + 1 > cap) return { kind: "capped", reason: `round ${round} failed and the cap is ${cap}` };
  const prev = history.filter((h) => h.round === round - 1 && h.verdict === "FAIL").at(-1);
  const repeated = prev ? merged.failureClasses.filter((c) => prev.failureClasses.includes(c)) : [];
  if (repeated.length > 0) {
    if (lastDesignRound !== null && lastDesignRound >= round - 1) {
      return { kind: "capped", reason: `class ${repeated.join(", ")} repeated after the design step of round ${lastDesignRound}` };
    }
    return { kind: "design", repeated };
  }
  return { kind: "build", round: round + 1 };
}

const RATE = /rate.?limit|\b429\b|overloaded|\b529\b|quota|usage limit|weekly limit|hit your .{0,20}limit|too many requests|capacity/i;
const TRANSIENT = /ECONNRESET|socket hang up|EPIPE|connection (closed|reset|lost)|network|fetch failed/i;

/**
 * How a failed turn is handled.
 * - `rate`: the provider is saturated; wait with backoff as long as it takes (the work is intact).
 * - `transient`: a dropped connection; resume, but it counts against the resume limit.
 * - `fatal`: anything else, including timeouts: a timeout means something hung, and retrying it
 *   blindly loops.
 */
export function classifyFailure(message: string): "rate" | "transient" | "fatal" {
  if (RATE.test(message)) return "rate";
  if (TRANSIENT.test(message)) return "transient";
  return "fatal";
}

export interface TurnView {
  /** Paseo status, or null when the agent is gone. */
  status: string | null;
  /** When Paseo last updated the agent (ms). */
  updatedAt: number;
  /** When the supervisor sent the prompt it waits on (ms). */
  sentAt: number;
  /** Latest sign of life: Paseo update or the provider's own transcript (ms). */
  lastActivity: number;
  now: number;
  silentMs: number;
  startMs: number;
}

export type TurnVerdict = "waiting" | "running" | "ended" | "failed" | "gone" | "silent" | "not-started";

/**
 * Where the turn the supervisor waits on stands, from one poll. A turn has ended when the agent is
 * not running and Paseo updated it after the prompt was sent (a queued prompt starts about two
 * seconds after `paseo send`; until then the agent is idle with an older update). A running turn
 * with no sign of life for `silentMs` is cut; a prompt that never started a turn in `startMs` is sent again.
 */
export function turnVerdict(v: TurnView): TurnVerdict {
  if (v.status === null || v.status === "closed") return "gone";
  if (v.status === "running" || v.status === "initializing") {
    return v.now - Math.max(v.lastActivity, v.sentAt) >= v.silentMs ? "silent" : "running";
  }
  if (v.updatedAt > v.sentAt) return v.status === "error" ? "failed" : "ended";
  return v.now - v.sentAt >= v.startMs ? "not-started" : "waiting";
}

/** Cut text to `max` characters on a line boundary, saying how much was left out and where. */
export function cap(text: string, max: number, where: string): string {
  if (text.length <= max) return text;
  const cut = text.lastIndexOf("\n", max);
  const kept = text.slice(0, cut > max / 2 ? cut : max);
  return `${kept}\n\n[... ${text.length - kept.length} more characters in ${where}]\n`;
}

export interface FallbackInput {
  task: string;
  round: number;
  why: string;
  status: string;
  diffStat: string;
  report: string | null;
  log: string;
}

/**
 * The handover the supervisor writes itself when the leaving engineer wrote none: facts only, from
 * git and the run's own files, so the run moves on instead of stopping.
 */
export function fallbackHandoff(f: FallbackInput): string {
  return cap([
    `# ${f.task} handover (written by the supervisor, round ${f.round})`,
    `The previous engineer did not write a handover (${f.why}). These are facts from git and the run files, not its notes. Read the code yourself.`,
    "## Uncommitted changes in the claimed paths (git status)",
    "```",
    f.status.trim() || "(none)",
    "```",
    "## Size of those changes (git diff --stat)",
    "```",
    f.diffStat.trim() || "(none)",
    "```",
    "## Last report it wrote",
    "```json",
    f.report?.trim() || "(none)",
    "```",
    "## Run log (latest)",
    f.log.trim().split("\n").slice(-25).join("\n") || "(empty)",
  ].join("\n\n") + "\n", 12_000, "git and the run files");
}

/** Hand the engineer over to a fresh agent before the next round, or null to keep it. */
export function needsHandoff(contextTokens: number | null, rounds: number, maxTokens: number, maxRounds: number): string | null {
  if (rounds >= maxRounds) return `${rounds} rounds on one engineer`;
  if (contextTokens !== null && contextTokens >= maxTokens) return `context holds ${Math.round(contextTokens / 1000)}k tokens`;
  return null;
}

function within(file: string, path: string): boolean {
  const a = file.replace(/^\.\//, "").replace(/\/+$/, "");
  const b = path.replace(/^\.\//, "").replace(/\/+$/, "");
  return b === "" || b === "." || a === b || a.startsWith(b + "/");
}

/** Files a report names outside the task's claimed paths (exempt prefixes aside). No paths: no claim. */
export function outsideClaim(files: string[], paths: string[], exempt: string[]): string[] {
  if (!paths.length) return [];
  return files.filter((f) => !exempt.some((e) => f.startsWith(e)) && !paths.some((p) => within(f, p)));
}

/** Backoff in ms for the n-th retry (0-based), capped at the last step. */
export function backoff(attempt: number, minutes: number[]): number {
  return minutes[Math.min(attempt, minutes.length - 1)] * 60_000;
}

/** Split `start K4f docs/brief.md tier=core paths=a,b` into positionals and key=value options. */
export function parseArgs(words: string[]): { cmd: string; pos: string[]; opts: Record<string, string> } {
  const rest = words.filter(Boolean);
  const cmd = rest.shift() ?? "status";
  const pos: string[] = [];
  const opts: Record<string, string> = {};
  for (const w of rest) {
    const m = /^([a-z]+)=(.*)$/s.exec(w);
    if (m) opts[m[1]] = m[2];
    else pos.push(w);
  }
  return { cmd, pos, opts };
}

/** `90s`, `5m`, `2h` or plain seconds, in ms. */
export function duration(text: string): number {
  const m = /^(\d+(?:\.\d+)?)(ms|s|m|h)?$/.exec(text.trim());
  if (!m) throw new Error(`not a duration: ${text} (use 30s, 5m, 2h)`);
  const n = Number(m[1]);
  return n * ({ ms: 1, s: 1000, m: 60_000, h: 3_600_000 } as const)[(m[2] ?? "s") as "ms" | "s" | "m" | "h"];
}
