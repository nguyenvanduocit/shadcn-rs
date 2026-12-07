import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { execFileSync } from "node:child_process";

/**
 * Per-project configuration: `sup.json` at the project root. Every field is optional; the defaults
 * fit any git repository. A project adds its own rules (what to read, how to check, an optional
 * task ledger) so the same CLI runs on any project.
 */

export type Tier = "small" | "ordinary" | "core";
export type Role = "engineer" | "codex" | "claude" | "architect";

export interface AgentModel {
  /** `provider/model`, as `paseo run --provider` takes it. */
  provider: string;
  mode: string;
  thinking?: string;
}

export interface GuardConfig {
  /** Command prefix, e.g. ["python3", ".claude/guard/guard.py"]. Gets claim/start/round/done/issue. */
  cmd: string[];
  /** Extra arguments appended to every call, e.g. ["--as", "engineering-manager"]. */
  as?: string[];
  /** JSON ledger with {tasks: {ID: {title, status, round, cap, paths}}}. */
  ledger: string;
}

export interface Prompts {
  /** One line on what the project is, for reviewers. */
  project: string;
  /** Files every engineer reads first. */
  read: string[];
  /** What round 1 does before code. */
  firstRound: string;
  /** How to check the tree builds at session start. */
  buildCheck: string;
  /** Checks at the end of every round. */
  finalChecks: string;
  /** Checks before committing. */
  commitChecks: string[];
  /** Extra standing rules for engineers. */
  rules: string[];
  /** How to record an out-of-scope finding. */
  issue: string;
  /** Review brief the reviewers read, if any. */
  reviewBrief: string;
  /** Repro file for a reviewer; {task} and {provider} are filled in. */
  reproFile: string;
  /** What reviewers look for. */
  reviewLook: string;
  /** Architect's role file and research instruction. */
  architectRead: string;
  architectResearch: string;
  /** How the architect records the decision. */
  architectRecord: string;
  /** Commit message trailer. */
  commitTrailer: string;
}

export interface Limits {
  /** Hand the engineer over before the next round once its context holds this many tokens. */
  handoffTokens: number;
  /** Hand over after this many rounds on one engineer even with room left (anchoring). */
  roundsPerEngineer: number;
  /** Turns that end without the expected file before the run is blocked. */
  nudges: number;
  /** Backoff for a rate-limited turn, in minutes. */
  retryMinutes: number[];
  /** A running turn with no activity for this long is cut. */
  silentMinutes: number;
  /** A prompt that has not started a turn after this long is sent again. */
  startMinutes: number;
  /** Resumes of one agent without a new contract file before the run parks. */
  resumes: number;
  /** Characters a fresh agent inherits from one findings file. */
  findingsChars: number;
  /** Default review round cap when no ledger gives one. */
  cap: number;
}

export interface Config {
  root: string;
  /** Where run state and contract files live, relative to root. */
  runs: string;
  guard: GuardConfig | null;
  /** Report files outside the claimed paths are refused, except under these prefixes. */
  exempt: string[];
  models: Record<Role, Record<Tier, AgentModel>>;
  limits: Limits;
  prompts: Prompts;
}

const MODELS: Config["models"] = {
  engineer: {
    small: { provider: "claude/claude-sonnet-5-5", mode: "bypassPermissions" },
    ordinary: { provider: "claude/claude-opus-5-5", mode: "bypassPermissions", thinking: "medium" },
    core: { provider: "claude/claude-opus-5-5", mode: "bypassPermissions", thinking: "high" },
  },
  codex: {
    small: { provider: "codex/gpt-6.2-sol", mode: "full-access", thinking: "medium" },
    ordinary: { provider: "codex/gpt-6.2-sol", mode: "full-access", thinking: "high" },
    core: { provider: "codex/gpt-6.2-astra", mode: "full-access", thinking: "high" },
  },
  claude: {
    small: { provider: "claude/claude-sonnet-5-5", mode: "bypassPermissions" },
    ordinary: { provider: "claude/claude-sonnet-5-5", mode: "bypassPermissions" },
    core: { provider: "claude/claude-opus-5-5", mode: "bypassPermissions", thinking: "high" },
  },
  architect: {
    small: { provider: "claude/claude-opus-5-5", mode: "bypassPermissions", thinking: "high" },
    ordinary: { provider: "claude/claude-opus-5-5", mode: "bypassPermissions", thinking: "high" },
    core: { provider: "claude/claude-opus-5-5", mode: "bypassPermissions", thinking: "high" },
  },
};

export const DEFAULT_LIMITS: Limits = {
  handoffTokens: 200_000,
  roundsPerEngineer: 3,
  nudges: 2,
  retryMinutes: [2, 5, 10, 20, 30, 30, 60],
  silentMinutes: 45,
  startMinutes: 5,
  resumes: 3,
  findingsChars: 16_000,
  cap: 3,
};

const PROMPTS: Prompts = {
  project: "a software project",
  read: ["README.md"],
  firstRound: "Write failing tests for the behaviour first, then the code.",
  buildCheck: "Check the project builds and its tests compile. If it fails in paths you do not own, note it in your report and keep to your paths; if it fails in yours, fix that first.",
  finalChecks: "At the end run the formatter, the linter and the relevant tests.",
  commitChecks: [],
  rules: [],
  issue: "Record anything outside scope in your report's summary; do not fix it on the side.",
  reviewBrief: "",
  reproFile: "a new test file named repro_{task}_{provider}",
  reviewLook: "Look for: whether each test would still pass with the fix removed; ordering and reentrancy; unbounded growth; error and panic paths.",
  architectRead: "",
  architectResearch: "Look at how established projects solve the same contract and where they broke.",
  architectRecord: "",
  commitTrailer: "",
};

/** The project root: the nearest directory above `from` with a sup.json, else the git toplevel. */
export function findRoot(from: string): string {
  for (let d = resolve(from); ; d = dirname(d)) {
    if (existsSync(join(d, "sup.json"))) return d;
    if (dirname(d) === d) break;
  }
  try {
    return execFileSync("git", ["-C", from, "rev-parse", "--show-toplevel"], { encoding: "utf8" }).trim();
  } catch {
    throw new Error(`sup: ${from} is not inside a git repository and no sup.json was found above it`);
  }
}

export function loadConfig(root: string): Config {
  const file = join(root, "sup.json");
  const raw = existsSync(file) ? (JSON.parse(readFileSync(file, "utf8")) as Partial<Config> & { models?: Partial<Config["models"]> }) : {};
  const models = { ...MODELS };
  for (const [role, tiers] of Object.entries(raw.models ?? {})) {
    models[role as Role] = { ...MODELS[role as Role], ...tiers };
  }
  return {
    root,
    runs: raw.runs ?? ".sup/runs",
    guard: raw.guard ?? null,
    exempt: raw.exempt ?? [],
    models,
    limits: { ...DEFAULT_LIMITS, ...(raw.limits ?? {}) },
    prompts: { ...PROMPTS, ...(raw.prompts ?? {}) },
  };
}
