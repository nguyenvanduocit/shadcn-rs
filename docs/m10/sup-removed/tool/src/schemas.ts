/**
 * The files are the contract between the supervisor and its agents. A phase advances only when the
 * file it expects exists and parses: "done" is never taken from chat text (default FAIL).
 * Hand-written checks keep the CLI free of dependencies.
 */

export interface EngineerReport {
  status: "done" | "blocked" | "handoff";
  summary: string;
  claims: string[];
  files: string[];
  tests: string[];
  failure_classes: string[];
  blocked_reason?: string;
}

export interface Finding {
  severity: "important" | "plausible" | "nit" | "out-of-scope";
  class: "systemic" | "architectural" | "long-term" | "minor";
  failure_class: string;
  title: string;
  path: string;
  repro_ran: boolean;
  repro_output: string;
  detail: string;
}

export interface Review {
  verdict: "PASS" | "FAIL";
  findings: Finding[];
}

export interface Verify {
  results: { title: string; status: "FIXED" | "NOT_FIXED" | "CHANGED"; output: string }[];
}

export interface Design {
  decision: string;
  continue: boolean;
  reason: string;
}

export interface Commit {
  sha: string;
}

export type Parsed<T> = { ok: true; data: T } | { ok: false; why: string };

class Bad extends Error {}

type Obj = Record<string, unknown>;

function obj(v: unknown, at: string): Obj {
  if (!v || typeof v !== "object" || Array.isArray(v)) throw new Bad(`${at} must be an object`);
  return v as Obj;
}

function str(o: Obj, k: string, at: string, fallback?: string): string {
  const v = o[k];
  if (v === undefined && fallback !== undefined) return fallback;
  if (typeof v !== "string") throw new Bad(`${at}.${k} must be a string`);
  return v;
}

function oneOf<T extends string>(o: Obj, k: string, values: readonly T[], at: string, fallback?: T): T {
  const v = o[k] === undefined && fallback !== undefined ? fallback : o[k];
  if (!values.includes(v as T)) throw new Bad(`${at}.${k} must be one of ${values.join(" | ")}`);
  return v as T;
}

function strs(o: Obj, k: string, at: string): string[] {
  const v = o[k];
  if (v === undefined) return [];
  if (!Array.isArray(v) || v.some((x) => typeof x !== "string")) throw new Bad(`${at}.${k} must be an array of strings`);
  return v as string[];
}

function bool(o: Obj, k: string, at: string, fallback?: boolean): boolean {
  const v = o[k];
  if (v === undefined && fallback !== undefined) return fallback;
  if (typeof v !== "boolean") throw new Bad(`${at}.${k} must be true or false`);
  return v;
}

function arr(o: Obj, k: string, at: string): unknown[] {
  const v = o[k];
  if (v === undefined) return [];
  if (!Array.isArray(v)) throw new Bad(`${at}.${k} must be an array`);
  return v;
}

export function engineerReport(v: unknown): EngineerReport {
  const o = obj(v, "report");
  const r: EngineerReport = {
    status: oneOf(o, "status", ["done", "blocked", "handoff"] as const, "report"),
    summary: str(o, "summary", "report"),
    claims: strs(o, "claims", "report"),
    files: strs(o, "files", "report"),
    tests: strs(o, "tests", "report"),
    failure_classes: strs(o, "failure_classes", "report"),
  };
  if (typeof o.blocked_reason === "string") r.blocked_reason = o.blocked_reason;
  return r;
}

export function finding(v: unknown, at = "finding"): Finding {
  const o = obj(v, at);
  return {
    severity: oneOf(o, "severity", ["important", "plausible", "nit", "out-of-scope"] as const, at),
    class: oneOf(o, "class", ["systemic", "architectural", "long-term", "minor"] as const, at, "minor"),
    failure_class: str(o, "failure_class", at, ""),
    title: str(o, "title", at),
    path: str(o, "path", at, ""),
    repro_ran: bool(o, "repro_ran", at, false),
    repro_output: str(o, "repro_output", at, ""),
    detail: str(o, "detail", at, ""),
  };
}

export function review(v: unknown): Review {
  const o = obj(v, "review");
  return {
    verdict: oneOf(o, "verdict", ["PASS", "FAIL"] as const, "review"),
    findings: arr(o, "findings", "review").map((f, i) => finding(f, `review.findings[${i}]`)),
  };
}

export function verify(v: unknown): Verify {
  const o = obj(v, "verify");
  if (!Array.isArray(o.results)) throw new Bad("verify.results must be an array");
  return {
    results: o.results.map((x, i) => {
      const r = obj(x, `verify.results[${i}]`);
      const at = `verify.results[${i}]`;
      return { title: str(r, "title", at), status: oneOf(r, "status", ["FIXED", "NOT_FIXED", "CHANGED"] as const, at), output: str(r, "output", at, "") };
    }),
  };
}

export function design(v: unknown): Design {
  const o = obj(v, "design");
  return { decision: str(o, "decision", "design"), continue: bool(o, "continue", "design"), reason: str(o, "reason", "design", "") };
}

export function commit(v: unknown): Commit {
  const o = obj(v, "commit");
  const sha = str(o, "sha", "commit");
  if (!/^[0-9a-f]{7,40}$/.test(sha)) throw new Bad("commit.sha must be a 7 to 40 character hex sha");
  return { sha };
}

/** Parse a contract file's text with one of the checks above. */
export function parse<T>(path: string, text: string | null, check: (v: unknown) => T): Parsed<T> {
  if (text === null) return { ok: false, why: `${path} does not exist` };
  let json: unknown;
  try {
    json = JSON.parse(text);
  } catch (e) {
    return { ok: false, why: `${path} is not valid JSON: ${(e as Error).message}` };
  }
  try {
    return { ok: true, data: check(json) };
  } catch (e) {
    if (e instanceof Bad) return { ok: false, why: `${path} does not match the contract: ${e.message}` };
    throw e;
  }
}
