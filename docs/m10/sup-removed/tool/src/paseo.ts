import { execFile } from "node:child_process";
import { closeSync, existsSync, openSync, readdirSync, readFileSync, readSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import type { AgentModel } from "./config.ts";

const exec = promisify(execFile);

export interface AgentState {
  status: string;
  /** When Paseo last updated the agent, ms. */
  updatedAt: number;
}

export interface CreateInput {
  model: AgentModel;
  cwd: string;
  title: string;
  prompt: string;
  labels: Record<string, string>;
}

/** What the supervisor needs from Paseo. The CLI adapter below is the real one; tests use a fake. */
export interface PaseoPort {
  create(o: CreateInput): Promise<string>;
  /** `interrupt` replaces a running turn; `queue` waits for it. */
  send(id: string, text: string, behavior: "queue" | "interrupt"): Promise<void>;
  /** Null when the agent no longer exists. */
  state(id: string): Promise<AgentState | null>;
  /** The error text of the last failed turn. */
  lastError(id: string): Promise<string>;
  archive(id: string): Promise<void>;
  /** Tokens in the agent's context window, when its provider keeps a readable transcript. */
  contextTokens(id: string): number | null;
  /** Latest write to the provider's own transcript, ms, when there is one. */
  lastActivity(id: string): number | null;
}

/**
 * The caller's agent variables are dropped: run from inside an agent, `paseo run` puts the new agent
 * in the caller's workspace and ignores --cwd (seen 2026-11-27), and `send` changes its default
 * behaviour. sup always names the workspace and the behaviour itself.
 */
function env(): NodeJS.ProcessEnv {
  const e = { ...process.env };
  for (const k of ["PASEO_AGENT_ID", "PASEO_WORKSPACE_ID", "PASEO_AGENT_CWD"]) delete e[k];
  return e;
}

async function paseo(args: string[], timeout = 60_000): Promise<string> {
  try {
    const { stdout } = await exec(process.env.SUP_PASEO ?? "paseo", args, { timeout, maxBuffer: 16 << 20, env: env() });
    return stdout;
  } catch (e) {
    const err = e as { stderr?: string; stdout?: string; message: string };
    throw new Error(`paseo ${args[0]} failed: ${(err.stderr || err.stdout || err.message).trim().slice(0, 400)}`);
  }
}

const paseoHome = () => process.env.PASEO_HOME ?? join(homedir(), ".paseo");

/**
 * Paseo's own record of an agent (`$PASEO_HOME/agents/<project>/<id>.json`). Only the provider
 * session id is read from it, to find the Claude Code transcript; everything else goes through the CLI.
 */
function record(id: string): { cwd?: string; provider?: string; sessionId?: string } | null {
  const dir = join(paseoHome(), "agents");
  if (!existsSync(dir)) return null;
  for (const sub of readdirSync(dir)) {
    const f = join(dir, sub, `${id}.json`);
    if (!existsSync(f)) continue;
    try {
      const d = JSON.parse(readFileSync(f, "utf8")) as { cwd?: string; provider?: string; persistence?: { sessionId?: string }; runtimeInfo?: { sessionId?: string } };
      return { cwd: d.cwd, provider: d.provider, sessionId: d.persistence?.sessionId ?? d.runtimeInfo?.sessionId };
    } catch {
      return null;
    }
  }
  return null;
}

/** Claude Code keeps `~/.claude/projects/<cwd with every non-alphanumeric as ->/<session>.jsonl`. */
export function claudeTranscript(cwd: string, sessionId: string): string {
  const home = process.env.CLAUDE_CONFIG_DIR ?? join(homedir(), ".claude");
  return join(home, "projects", cwd.replace(/[^a-zA-Z0-9]/g, "-"), `${sessionId}.jsonl`);
}

/** The context size of the last assistant message in a Claude Code transcript: input plus cache. */
export function transcriptContext(path: string): number | null {
  if (!existsSync(path)) return null;
  const size = statSync(path).size;
  const len = Math.min(size, 512 * 1024);
  const buf = Buffer.alloc(len);
  const fd = openSync(path, "r");
  try {
    readSync(fd, buf, 0, len, size - len);
  } finally {
    closeSync(fd);
  }
  const lines = buf.toString("utf8").split("\n").reverse();
  for (const line of lines) {
    if (!line.includes('"usage"')) continue;
    try {
      const u = (JSON.parse(line) as { message?: { usage?: Record<string, number> } }).message?.usage;
      if (u) return (u.input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0);
    } catch {
      // a line cut at the start of the window
    }
  }
  return null;
}

function transcriptOf(id: string): string | null {
  const r = record(id);
  if (!r?.sessionId || !r.cwd || r.provider !== "claude") return null;
  return claudeTranscript(r.cwd, r.sessionId);
}

/** A Paseo workspace rooted at `cwd`, preferring one titled "sup"; null lets `paseo run` create one. */
async function workspaceFor(cwd: string): Promise<string | null> {
  const list = JSON.parse(await paseo(["workspace", "ls", "--json"])) as { workspaceId: string; cwd: string; name: string }[];
  const here = list.filter((w) => w.cwd === cwd);
  return (here.find((w) => w.name === "sup") ?? here[0])?.workspaceId ?? null;
}

export const cliPaseo: PaseoPort = {
  async create(o) {
    const args = ["run", "--no-wait", "--json", "--title", o.title.slice(0, 80), "--provider", o.model.provider, "--mode", o.model.mode, "--cwd", o.cwd];
    const ws = await workspaceFor(o.cwd);
    if (ws) args.push("--workspace", ws);
    if (o.model.thinking) args.push("--thinking", o.model.thinking);
    for (const [k, v] of Object.entries(o.labels)) args.push("--label", `${k}=${v}`);
    args.push("--", o.prompt);
    // `paseo run` may print a "Created workspace" line before the JSON.
    const text = await paseo(args, 180_000);
    const out = JSON.parse(text.slice(text.indexOf("{"))) as { agentId?: string; id?: string };
    const id = out.agentId ?? out.id;
    if (!id) throw new Error(`paseo run returned no agent id: ${JSON.stringify(out).slice(0, 200)}`);
    return id;
  },
  async send(id, text, behavior) {
    // Paseo accepts `queue` only from an agent sender. sup sends as a person and sends a queued prompt
    // only to an agent whose turn has ended, where the default (start a turn now) is the same thing.
    await paseo(["send", id, "--no-wait", ...(behavior === "interrupt" ? ["--behavior", "interrupt"] : []), "--prompt", text]);
  },
  async state(id) {
    let out: string;
    try {
      out = await paseo(["inspect", id, "--json"]);
    } catch (e) {
      if (/AGENT_NOT_FOUND|not found|unknown agent/i.test((e as Error).message)) return null;
      throw e;
    }
    const d = JSON.parse(out) as { Status?: string; UpdatedAt?: string; Archived?: boolean };
    if (!d.Status || d.Archived) return null;
    return { status: d.Status, updatedAt: d.UpdatedAt ? Date.parse(d.UpdatedAt) : 0 };
  },
  async lastError(id) {
    const out = JSON.parse(await paseo(["logs", id, "--json", "--tail", "8"])) as { items?: { type: string; text?: string; error?: unknown }[] };
    const items = (out.items ?? []).reverse();
    const sys = items.find((i) => i.type === "assistant_message" && i.text?.includes("[System Error]"));
    if (sys?.text) return sys.text;
    const err = items.find((i) => i.error);
    return err ? JSON.stringify(err.error).slice(0, 400) : "turn failed (no error text in the agent log)";
  },
  async archive(id) {
    await paseo(["archive", id]).catch(() => undefined);
  },
  contextTokens(id) {
    const t = transcriptOf(id);
    return t ? transcriptContext(t) : null;
  },
  lastActivity(id) {
    const t = transcriptOf(id);
    return t && existsSync(t) ? statSync(t).mtimeMs : null;
  },
};
