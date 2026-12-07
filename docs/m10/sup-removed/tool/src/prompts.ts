import { cap, type Merged } from "./logic.ts";
import type { Finding } from "./schemas.ts";
import { config, rel, type Run } from "./state.ts";

/**
 * Prompts stay short and point at files: the agent reads the project's own rules itself. Every
 * session starts with the standing rules of its role, then the same routine, and ends by writing
 * one contract file.
 */

const tag = (run: Run) => `[guard:${run.task} r${run.round}]`;
const p = () => config().prompts;

const SUPERVISED = (run: Run) =>
  `You are run by the sup supervisor on task ${run.task} (${run.title}). It reads only the contract files it names (under ${rel(run.task, "")}); chat text never moves the task. A turn that ends without the named file gets a reminder, and after ${config().limits.nudges} the run stops for the owner.`;

function rules(run: Run): string {
  return [
    `Scope (the task's original acceptance, not what the last round touched): ${run.scope}`,
    run.paths.length ? `Claimed paths (edit only these, plus ${run.task}'s run directory ${rel(run.task, "")}): ${run.paths.join(", ")}` : "",
    "Shared working tree: other agents may edit this checkout. Never stash, restore, reset, clean or commit unless this prompt says so.",
    `Work this one round only. ${p().finalChecks}`,
    p().issue,
    ...p().rules,
  ].filter(Boolean).join("\n");
}

const READ_ONLY = [
  "STRICTLY READ-ONLY: do not edit any repo file or change git state. The single exceptions are the one repro test file your prompt names (delete it before you finish) and your result file.",
  "Other agents edit this checkout at the same time; if the build breaks briefly in their areas, wait and retry.",
  "Evidence: no finding rests on reasoning alone. IMPORTANT needs the code path (file:line per step) and a repro that ran, with its output. A performance finding needs a measured number.",
].join("\n");

/** The standing rules of a role; they open every first prompt (Paseo's CLI has no system prompt). */
export function standing(role: string, run: Run): string {
  if (role === "engineer") return [SUPERVISED(run), rules(run)].join("\n");
  if (role === "architect") return [SUPERVISED(run), "You own the design step only: do not edit source code. Write the design note and the decision file your prompt names."].join("\n");
  return [SUPERVISED(run), READ_ONLY, `Scope of the task under review: ${run.scope}`].join("\n");
}

function startup(run: Run): string {
  return [
    "Start of session routine (do it before any change):",
    `1. Read ${[...p().read, `the brief ${run.brief}`].join(", ")}.`,
    `2. Read every file that exists among: ${rel(run.task, "handoff.md")}, ${rel(run.task, `r${run.round}-findings.md`)}, ${rel(run.task, "design.md")}.`,
    `3. Run \`git log --oneline -15${run.paths.length ? ` -- ${run.paths.join(" ")}` : ""}\` and \`git status --short\`.`,
    `4. ${p().buildCheck}`,
  ].join("\n");
}

function reportContract(run: Run): string {
  return [
    `End of session: write ${rel(run.task, `r${run.round}-report.json`)} and stop. The supervisor reads only this file; chat text does not count.`,
    "```json",
    `{"status": "done" | "blocked" | "handoff", "summary": "...", "claims": ["one per change, with test names"], "files": ["every file you changed"], "tests": ["test targets you ran and their result"], "failure_classes": ["failure classes you covered"], "blocked_reason": "only when blocked"}`,
    "```",
    "Use `blocked` when you need a decision you do not own (scope, architecture, a path another task holds); say who owns it.",
  ].join("\n");
}

const steerNotes = (run: Run) => (run.steer.length ? `\n\nOwner notes:\n${run.steer.map((s) => `- ${s}`).join("\n")}` : "");

export function engineerPrompt(run: Run, handoff: boolean): string {
  const head = run.round === 1 && !handoff
    ? `${tag(run)} You are the engineer for ${run.task}: ${run.title}. First round: ${p().firstRound}`
    : `${tag(run)} You are the engineer for ${run.task}: ${run.title}, round ${run.round}.${handoff ? " A previous engineer handed over; its notes are in handoff.md. Read the code yourself; the notes are facts, not decisions." : ""} Fix the findings at their root cause, each with a regression test that fails without the fix.`;
  return [standing("engineer", run), head, startup(run), reportContract(run)].join("\n\n") + steerNotes(run);
}

export function nextRoundPrompt(run: Run): string {
  return [
    `${tag(run)} Review round ${run.round - 1} failed. Read ${rel(run.task, `r${run.round}-findings.md`)}${run.lastDesignRound !== null ? ` and ${rel(run.task, "design.md")}` : ""}, then fix at the root cause, each with a regression test that fails without the fix.`,
    reportContract(run),
  ].join("\n\n") + steerNotes(run);
}

export function resumeEngineerPrompt(run: Run): string {
  return `${tag(run)} The owner resumed this round. Pick up the blocked work with the latest decisions below and write a fresh report.\n\n${reportContract(run)}${steerNotes(run)}`;
}

export function handoffPrompt(run: Run, why: string): string {
  return [
    `The supervisor is handing ${run.task} to a fresh engineer (${why}). Do not start new work.`,
    "1. Bring the files you changed to a compiling state.",
    `2. Write ${rel(run.task, "handoff.md")} in at most 120 lines (the next engineer reads the code itself): factual and file:line precise, no design opinions. Cover the tree state file by file and what is half-done; what each round decided; the tests and their status; coordination with other agents; the traps you hit.`,
    `3. Write ${rel(run.task, `r${run.round}-report.json`)} with "status": "handoff" (the other fields as far as they apply), then stop.`,
  ].join("\n");
}

export function commitPrompt(run: Run): string {
  const checks = p().commitChecks;
  return [
    `${tag(run)} Review of ${run.task} round ${run.round} passed. Commit it now:`,
    `1. ${checks.length ? `${checks.map((c) => `\`${c}\``).join(" and ")} must be green (fix only your own paths).` : "Run the project's formatter and linter; fix only your own paths."}`,
    `2. Commit only this task's files: the files it changed${run.paths.length ? ` inside its claimed paths` : ""}, and ${rel(run.task, "")}. Never \`git add -A\`; other agents may have uncommitted work in this tree.`,
    `3. Message: \`${run.task}: ${run.title}\` with a short body of what the task delivered.${p().commitTrailer ? ` End it with ${p().commitTrailer}` : ""}`,
    `4. Write ${rel(run.task, `r${run.round}-commit.json`)} as {"sha": "<the commit sha>"} and stop.`,
  ].join("\n");
}

export function huntPrompt(run: Run, provider: "codex" | "claude", file: string, claims: string[], files: string[], others: string[]): string {
  const repro = p().reproFile.replaceAll("{task}", run.task.toLowerCase()).replaceAll("{provider}", provider);
  return [
    standing(`hunt-${provider}`, run),
    `${tag(run)} You are an independent code reviewer. Repo: the current directory (${p().project}), uncommitted working tree.`,
    p().reviewBrief ? `Read ${p().reviewBrief} for the full brief rules; this prompt fills them in.` : "",
    `Write your repro test as ${repro}, run only that target, and delete it before you finish.`,
    `Other agents are editing ${others.length ? others.join(", ") : "other areas"}; failures there are not this round's.`,
    "IMPORTANT only for a real bug or performance problem inside the task's scope, with a repro that ran. Without a run repro it is at most PLAUSIBLE.",
    `Review ${run.task} round ${run.round}${run.round > 1 ? " (fix round after a prior review)" : " (first review)"}. Files: ${files.join(", ") || (run.paths.length ? `see the claimed paths ${run.paths.join(", ")}` : "see git status")}.`,
    `Claims:\n${claims.map((c, i) => `${i + 1}. ${c}`).join("\n") || "(none listed; review the files)"}`,
    p().reviewLook,
    `Result: write ${file} and stop:`,
    "```json",
    `{"verdict": "PASS" | "FAIL", "findings": [{"severity": "important" | "plausible" | "nit" | "out-of-scope", "class": "systemic" | "architectural" | "long-term" | "minor", "failure_class": "<a named class, or NEW:<name>>", "title": "...", "path": "file:line", "repro_ran": true, "repro_output": "pasted output", "detail": "code path and repro code"}]}`,
    "```",
    "Verdict is PASS when there is no IMPORTANT finding. Confirm the repro file is deleted.",
  ].filter(Boolean).join("\n\n");
}

export function verifyPrompt(run: Run, file: string, findings: Finding[], claims: string[], fresh: boolean): string {
  const detail = fresh
    ? `\n\nThe earlier findings in full (you did not write them; re-create the repros from these):\n\n${findings.map((f) => `### ${f.title}\n${f.detail}\nRepro output then:\n${f.repro_output}`).join("\n\n")}`
    : "";
  return [
    fresh ? standing("verify", run) : "",
    `${tag(run)} Verify-only pass for ${run.task} round ${run.round}. The fix agent reports:`,
    claims.map((c) => `- ${c}`).join("\n") || "- (no claims listed)",
    "For each of the earlier findings below: re-create the repro test, run it on the current tree, and answer FIXED / NOT_FIXED / CHANGED with the output. Do not look for new issues. Same read-only rules as before; delete the repro file.",
    findings.map((f) => `- ${f.title} (${f.path})`).join("\n"),
    `Result: write ${file} as {"results": [{"title": "<finding title>", "status": "FIXED" | "NOT_FIXED" | "CHANGED", "output": "..."}]} and stop.`,
  ].filter(Boolean).join("\n\n") + detail;
}

export function architectPrompt(run: Run, repeated: string[]): string {
  return [
    standing("architect", run),
    `[guard:${run.task}] Design step for ${run.task}: ${run.title}. Round ${run.round} repeated failure class(es) ${repeated.join(", ")} from round ${run.round - 1}, so another fix round of the same model is not allowed.`,
    `Read ${[p().architectRead, `the brief ${run.brief}`, `the findings files ${rel(run.task, "r*-findings.md")}`, "and the code"].filter(Boolean).join(", ")}. ${p().architectResearch}`,
    `Write ${rel(run.task, "design.md")}: one rule that closes the class, its single owner, what changes, and what the next round must test.${p().architectRecord ? ` Record the decision with ${p().architectRecord}.` : ""}`,
    `Then write ${rel(run.task, "design.json")} as {"decision": "<one line>", "continue": true | false, "reason": "<why, if the task should stop for the owner>"} and stop.`,
  ].join("\n\n");
}

export function findingsMarkdown(run: Run, round: number, m: Merged): string {
  const f = (x: Finding & { by: string }) => `- **${x.title}** (${x.by}; ${x.class}; ${x.failure_class || "no class"}) ${x.path}\n  ${x.detail.slice(0, 2500).replace(/\n/g, "\n  ")}\n  Repro output: ${x.repro_output.slice(0, 1500).replace(/\n/g, "\n  ")}`;
  return cap([
    `# ${run.task} findings for round ${round}`,
    `Merged from round ${round - 1}: ${m.important.length} important (repro ran), ${m.reopened.length} not fixed, ${m.plausible.length} plausible.`,
    "## Important (fix at the root cause)",
    m.important.map(f).join("\n") || "- none",
    "## Not fixed per the original reviewer",
    m.reopened.map((r) => `- **${r.title}** (${r.by}): ${r.status}\n  ${r.output.slice(0, 1500).replace(/\n/g, "\n  ")}`).join("\n") || "- none",
    "## Plausible (no run repro: first add it as a regression test and show it fails; drop it if it does not)",
    m.plausible.map(f).join("\n") || "- none",
  ].join("\n\n") + "\n", config().limits.findingsChars, `the review files ${rel(run.task, `r${round - 1}-review-*.json`)}`);
}
