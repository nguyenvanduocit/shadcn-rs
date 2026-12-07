import { findRoot, loadConfig } from "./config.ts";
import { duration, parseArgs } from "./logic.ts";
import { cliPaseo } from "./paseo.ts";
import { allRuns, config, loadRun, readText, rel, useConfig, withLock } from "./state.ts";
import { halt, Supervisor } from "./supervisor.ts";

const HELP = `sup: supervise one task at a time through Paseo agents, with file contracts and two-family review.

  sup start <TASK> <brief.md> [tier=core|ordinary|small] [paths=a,b] [scope=...] [title=...] [cap=N]
  sup wait [TASK...] [every=30s] [timeout=<duration>]
        watch until all selected runs are done or explicitly stopped
        keeps watching blocked and capped runs so resume takes effect automatically
        exit 0 done, 2 stopped, 3 timeout, 4 nothing to wait on
  sup tick                    one pass: poll the agents, move the runs on
  sup status
  sup log <TASK> [lines]
  sup steer <TASK> <note...>  goes into the engineer's next prompt
  sup stop <TASK>   sup resume <TASK>
  sup halt   sup unhalt       while <runs>/STOP exists nothing new starts

Project settings: sup.json at the project root (runs dir, optional guard, models, limits, prompts).`;

function tierOf(v: string | undefined): "core" | "ordinary" | "small" {
  const t = v ?? "core";
  if (t !== "core" && t !== "ordinary" && t !== "small") throw new Error("tier must be core, ordinary or small");
  return t;
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function wait(sup: Supervisor, tasks: string[], every: number, timeout?: number): Promise<number> {
  const targets = tasks.length ? tasks : allRuns().filter((r) => r.phase !== "done" && r.phase !== "stopped").map((r) => r.task);
  if (!targets.length) {
    console.log("Nothing to wait on: no unfinished run.");
    return 4;
  }
  const missing = targets.filter((task) => !loadRun(task));
  if (missing.length) throw new Error(`No run for ${missing.join(", ")}.`);
  if (every <= 0) throw new Error("The watch interval must be positive.");
  const seen = new Map(targets.map((t) => [t, (readText(rel(t, "log.md")) ?? "").length]));
  const until = timeout === undefined ? Infinity : Date.now() + timeout;
  console.log(`Watching ${targets.join(", ")}. Blocked or capped runs stay under watch.\n${sup.status()}`);
  for (;;) {
    await withLock(() => sup.tick());
    for (const t of targets) {
      const log = readText(rel(t, "log.md")) ?? "";
      const from = seen.get(t) ?? 0;
      if (log.length > from) process.stdout.write(log.slice(from).replace(/^- /gm, `${t} `));
      seen.set(t, log.length);
    }
    const runs = targets.map((t) => loadRun(t));
    if (runs.every((r) => r?.phase === "done" || r?.phase === "stopped")) {
      console.log(`\n${sup.status()}`);
      return runs.every((r) => r?.phase === "done") ? 0 : 2;
    }
    if (Date.now() >= until) {
      console.log(`\nWatch timed out. Run status:\n${sup.status()}`);
      return 3;
    }
    await sleep(Math.min(every, until - Date.now()));
  }
}

async function main(argv: string[]): Promise<number> {
  const { cmd, pos, opts } = parseArgs(argv);
  if (cmd === "help" || cmd === "--help" || cmd === "-h") {
    console.log(HELP);
    return 0;
  }
  useConfig(loadConfig(findRoot(process.cwd())));
  const sup = new Supervisor(cliPaseo);
  const locked = <T>(fn: () => Promise<T>) => withLock(fn);
  switch (cmd) {
    case "status":
      console.log(sup.status());
      return 0;
    case "start": {
      const [task, brief] = pos;
      if (!task || !brief) break;
      console.log(await locked(() => sup.start({
        task, brief, tier: tierOf(opts.tier), paths: opts.paths ? opts.paths.split(",").filter(Boolean) : [],
        scope: opts.scope, title: opts.title, cap: opts.cap ? Number(opts.cap) : undefined,
      })));
      return 0;
    }
    case "tick":
      await locked(() => sup.tick());
      console.log(sup.status());
      return 0;
    case "wait":
      return wait(sup, pos, duration(opts.every ?? "30s"), opts.timeout === undefined ? undefined : duration(opts.timeout));
    case "log": {
      if (!pos[0]) break;
      const lines = (readText(rel(pos[0], "log.md")) ?? "").trimEnd().split("\n");
      console.log(lines.slice(-Number(pos[1] ?? 30)).join("\n"));
      return 0;
    }
    case "steer":
      if (pos.length < 2) break;
      console.log(await locked(() => sup.steer(pos[0], argv.slice(2).join(" "))));
      return 0;
    case "stop":
      if (!pos[0]) break;
      console.log(await locked(() => sup.stop(pos[0])));
      return 0;
    case "resume":
      if (!pos[0]) break;
      console.log(await locked(() => sup.resume(pos[0])));
      return 0;
    case "halt":
    case "unhalt":
      console.log(halt(cmd === "halt"));
      return 0;
    case "root":
      console.log(`${config().root} (runs in ${config().runs})`);
      return 0;
  }
  console.error(HELP);
  return 1;
}

main(process.argv.slice(2)).then(
  (code) => { process.exitCode = code; },
  (e: Error) => {
    console.error(`sup: ${e.message}`);
    process.exit(1);
  },
);
