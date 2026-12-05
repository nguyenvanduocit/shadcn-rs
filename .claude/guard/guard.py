#!/usr/bin/env python3
"""shadcn-rs orchestration guard: roles, decisions, round caps, claims.

One script, two faces:
  * Claude Code hook (`--hook`, reads the hook JSON on stdin).
  * CLI:  python3 .claude/guard/guard.py <cmd> [--as ROLE] ...

Roles and what each may decide live in .claude/guard/roles.json. Task state lives in
.claude/guard/ledger.json; decisions in docs/decisions.tsv; findings in docs/issues.tsv.

Identity: a role subagent (.claude/agents/<role>.md) is verified by the hook from the subagent type.
The main thread and paseo agents may act as orchestrator, engineer or reviewer. The user is
`owner`: run with GUARD_USER=1 from your own shell (`! GUARD_USER=1 python3 ...`).
Maintenance of the guard itself: the user runs `! touch .claude/guard/.maint` (30 minutes).
"""
from __future__ import annotations

import fcntl
import json
import os
import re
import shlex
import subprocess
import sys
import time
from contextlib import contextmanager
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GUARD = ROOT / ".claude" / "guard"
LEDGER = GUARD / "ledger.json"
ROLES = GUARD / "roles.json"
LOG = GUARD / "log.tsv"
MAINT = GUARD / ".maint"
ISSUES = ROOT / "docs" / "issues.tsv"
DECISIONS = ROOT / "docs" / "decisions.tsv"
SCRIPT = ".claude/guard/guard.py"

TAG_RE = re.compile(r"\[guard:([A-Za-z0-9_\-]+)(?:\s+r(\d+))?\]")
ROUND_WORDS = re.compile(r"\b(review|round|fix|hunt|verify|vòng)\b", re.I)
CARGO_RE = re.compile(r"\bcargo\s+(\+\S+\s+)?(test|build|clippy|check|run|bench|nextest|doc)\b")
PROTECTED = (".claude/guard/", ".claude/agents/", ".claude/settings.json", ".claude/settings.local.json")
READ_ONLY_CMDS = {"cat", "ls", "head", "tail", "grep", "egrep", "rg", "wc", "less", "jq", "stat", "file", "sed",
                  "diff", "cut", "sort", "uniq", "find", "echo", "printf", "test", "[", "realpath", "readlink",
                  "basename", "dirname", "shasum", "md5", "column", "tr", "nl", "git"}
SCOPE_EXEMPT = ("docs/", ".claude/", "references/")


# ---------------------------------------------------------------- io
@contextmanager
def ledger(write: bool = False):
    with open(GUARD / ".lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        data = json.loads(LEDGER.read_text())
        yield data
        if write:
            tmp = LEDGER.with_suffix(".tmp")
            tmp.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")
            tmp.replace(LEDGER)


def roles() -> dict:
    return json.loads(ROLES.read_text())


def log(*fields) -> None:
    with open(LOG, "a") as f:
        f.write("\t".join([time.strftime("%Y-%m-%d %H:%M:%S"), *(str(x).replace("\t", " ") for x in fields)]) + "\n")


def tsv_append(path: Path, header: str, row: list[str]) -> None:
    new = not path.exists()
    with open(path, "a") as f:
        if new:
            f.write(header + "\n")
        f.write("\t".join(x.replace("\t", " ").replace("\n", " ") for x in row) + "\n")


def tsv_rows(path: Path) -> list[dict]:
    if not path.exists():
        return []
    lines = path.read_text().splitlines()
    head = lines[0].split("\t")
    return [dict(zip(head, l.split("\t"))) for l in lines[1:] if l.strip()]


def maint_open() -> bool:
    return MAINT.exists() and time.time() - MAINT.stat().st_mtime < 1800


def active(data) -> dict:
    return {k: t for k, t in data["tasks"].items() if t.get("status") == "active"}


def overlaps(a: str, b: str) -> bool:
    a, b = a.rstrip("/"), b.rstrip("/")
    return a == b or a.startswith(b + "/") or b.startswith(a + "/")


def owners(data, rel: str) -> list[str]:
    return [k for k, t in active(data).items() if any(overlaps(rel, p) for p in t.get("paths", []))]


def rel_of(path: str) -> str:
    return os.path.relpath(path, ROOT) if os.path.isabs(path) else path


def sh(*cmd) -> str:
    try:
        return subprocess.run(cmd, capture_output=True, text=True, timeout=10).stdout
    except Exception:
        return ""


def git_dirty() -> int:
    return sum(1 for l in sh("git", "-C", str(ROOT), "status", "--porcelain").splitlines() if l.strip())


def hours_since_commit() -> float:
    ts = sh("git", "-C", str(ROOT), "log", "-1", "--format=%ct").strip()
    return (time.time() - int(ts)) / 3600 if ts else -1


def running_cargo() -> int:
    """Cargo processes building THIS repo (cwd inside ROOT, or a manifest path into it).

    Other projects' builds on the same machine do not count against this repo's limit."""
    pids = sh("pgrep", "-x", "cargo").split()
    if not pids:
        return 0
    root = str(ROOT)
    cwd: dict[str, str] = {}
    pid = None
    for line in sh("lsof", "-a", "-d", "cwd", "-Fpn", "-p", ",".join(pids)).splitlines():
        if line.startswith("p"):
            pid = line[1:]
        elif line.startswith("n") and pid:
            cwd[pid] = line[1:]
    n = 0
    for p in pids:
        args = sh("ps", "-o", "command=", "-p", p)
        here = cwd.get(p, "")
        if here == root or here.startswith(root + "/") or root + "/" in args:
            n += 1
    return n


# ---------------------------------------------------------------- summaries
def pending_proposals() -> dict[str, int]:
    out: dict[str, int] = {}
    for r in tsv_rows(DECISIONS):
        if r.get("status") == "proposed":
            out[r.get("owner", "?")] = out.get(r.get("owner", "?"), 0) + 1
    return out


def warnings(data) -> list[str]:
    # The user, 2026-11-27: no per-prompt nagging (round cap, uncommitted paths, claims, proposals).
    return []


def summary(data, full: bool) -> str:
    tasks = data["tasks"]
    crit = [t for t in tasks.values() if t["lane"] == "critical"]
    lines = [f"GUARD (shadcn-rs) goal: {data['goal']}",
             f"Wave {data['wave']}. Critical path in ledger: {sum(t['status'] == 'done' for t in crit)}/{len(crit)} done."]
    act = active(data)
    if act:
        lines.append("Active: " + "; ".join(
            f"{k} r{t['round']}/{t['cap']} [{t['lane']}] {','.join(t.get('paths', [])) or 'UNCLAIMED'}"
            for k, t in act.items()))
    nxt = [k for k, t in tasks.items()
           if t["status"] == "planned" and t["wave"] <= data["wave"] and t["lane"] == "critical"]
    if nxt:
        lines.append("Next critical: " + ", ".join(nxt))
    lines.extend(warnings(data))
    if full:
        r = roles()
        lines.append("Roles (agents in .claude/agents; consult the owner of an area instead of deciding for it): "
                     + "; ".join(f"{k}: {', '.join(v['areas']) or '-'}" for k, v in r["roles"].items()))
        lines.append(r["principles"])
        lines.append(
            "Mechanics: a launch tagged [guard:<TASK> rN] is refused when N is above the task's round cap "
            "(untagged launches are not checked). If round 2 repeats round 1's failure class, send the task "
            "to the architect for a design step instead of another fix round. Commit each task when its "
            "review passes. Source files are edited only with Edit/Write (no shell rewrites, stash, "
            "restore, reset or clean).")
    return "\n".join(lines)


# ---------------------------------------------------------------- hook out
def emit(obj) -> None:
    print(json.dumps(obj, ensure_ascii=False))
    sys.exit(0)


def deny(reason: str, tool: str, who: str, task: str = "-") -> None:
    log("DENY", who, tool, task, reason[:300])
    emit({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
                                 "permissionDecisionReason": "GUARD: " + reason}})


def context(event: str, text: str) -> None:
    emit({"hookSpecificOutput": {"hookEventName": event, "additionalContext": text}})


# ---------------------------------------------------------------- hook checks
def caller(payload: dict) -> str:
    """Role the hook can vouch for: a role subagent's type, else 'main'."""
    at = payload.get("agent_type") or ""
    return at if at in roles()["roles"] else ("main" if not at else f"agent:{at}")


def check_launch(tool: str, tin: dict, who: str) -> None:
    # The user, 2026-11-27: only the round cap is enforced; tags, ledger status and claims are not required.
    m = TAG_RE.search(json.dumps(tin, ensure_ascii=False))
    if not m or m.group(1) == "adhoc":
        return
    task, rnd = m.group(1), m.group(2)
    with ledger(write=True) as data:
        t = data["tasks"].get(task)
        if t is None:
            return
        if rnd is not None:
            n = int(rnd)
            if n > t["cap"]:
                deny(f"{task} round {n} is above its cap {t['cap']}. Either close it (commit green, "
                     "`guard.py issue` each open finding with its owner milestone, `done` or `park`), or "
                     "consult the engineering-manager agent, who may grant up to base+2 rounds with a reason. "
                     "A loop that is not converging needs a different approach, not more rounds.", tool, who, task)
            t["round"] = max(t["round"], n)
        log("ALLOW", who, tool, task, f"r{rnd or '-'}")


SEPARATORS = {";", "&&", "||", "|", "&", "|&", "(", ")"}
REDIRECTS = {">", ">>", ">|", "&>", "&>>", "<>"}
READ_ONLY_GIT = {"diff", "log", "show", "status", "blame", "ls-files", "grep", "rev-parse", "cat-file"}
FIND_WRITES = {"-delete", "-exec", "-execdir", "-ok", "-okdir", "-fprint", "-fprintf", "-fls"}


def segments(cmd: str) -> list[list[str]] | None:
    """Split a shell command into simple commands, honouring quotes. None if it cannot be parsed.

    Each segment keeps its redirection operators as separate tokens. Command substitution and
    backticks are not parsed; a command using them is treated as unparseable."""
    if "`" in cmd or "$(" in cmd:
        return None
    try:
        lex = shlex.shlex(cmd, posix=True, punctuation_chars=";&|()<>")
        lex.whitespace_split = True
        lex.commenters = ""
        toks = list(lex)
    except ValueError:
        return None
    out: list[list[str]] = [[]]
    for t in toks:
        if t in SEPARATORS:
            out.append([])
        else:
            out[-1].append(t)
    return [s for s in out if s]


def words(seg: list[str]) -> list[str]:
    """The command words of a segment: no leading VAR=value, no redirections and their targets."""
    out, skip = [], False
    for t in seg:
        if skip:
            skip = False
            continue
        if t in REDIRECTS or t in ("<", "<<", "<<<"):
            skip = True
            continue
        if not out and re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", t):
            continue
        out.append(t)
    return out


def is_guard_call(seg: list[str]) -> bool:
    w = words(seg)
    return len(w) >= 2 and w[0] in ("python3", "python") and w[1].endswith("guard/guard.py")


def read_only(seg: list[str]) -> bool:
    """True if the segment only reads files (its redirections are judged separately)."""
    w = words(seg)
    if not w:
        return True
    head = os.path.basename(w[0])
    if head in ("sed", "perl", "ruby") and any(a == "-i" or a.startswith("-i") or a == "--in-place" for a in w[1:]):
        return False
    if head == "find":
        return not any(a in FIND_WRITES for a in w[1:])
    if head == "git":
        sub = next((a for a in w[1:] if not a.startswith("-")), "")
        return sub in READ_ONLY_GIT
    return head in READ_ONLY_CMDS


def protected_in(tok: str, where: str) -> bool:
    """Does this token name a protected path? `where` is the cd state: "" (repo or elsewhere),
    "claude" (inside .claude), "inside" (inside .claude/guard or .claude/agents)."""
    if any(p.rstrip("/") in tok for p in PROTECTED):
        return True
    if tok.startswith(("/", "-")) or not tok:
        return False
    if where == "inside":
        return True
    return where == "claude" and bool(re.match(r"^(\./)?(guard|agents|settings)", tok))


def cd_state(target: str) -> str:
    t = target.rstrip("/")
    if re.search(r"\.claude/(guard|agents)(/|$)", t):
        return "inside"
    return "claude" if t.endswith(".claude") else ""


def protected_write(cmd: str) -> bool:
    """True if the command may write a protected path.

    Reads (cat/grep/... with no write flag) and guard.py calls are allowed in any chain; a redirection,
    `tee`, or any other program whose arguments name a protected path is a write."""
    segs = segments(cmd)
    if segs is None:
        return any(p.rstrip("/") in cmd for p in PROTECTED)
    where = ""
    for seg in segs:
        w = words(seg)
        if w and w[0] in ("cd", "pushd"):
            where = cd_state(w[1] if len(w) > 1 else "")
            continue
        for i, t in enumerate(seg):
            if t in REDIRECTS and i + 1 < len(seg) and protected_in(seg[i + 1], where):
                return True
        names = any(protected_in(t, where) for t in w[1:])
        if not names:
            continue
        if is_guard_call(seg):
            continue
        if w and os.path.basename(w[0]) == "tee":
            return True
        if not read_only(seg):
            return True
    return False


def guard_roles_claimed(cmd: str) -> list[str]:
    """The --as roles of each guard.py call in the command."""
    out = []
    for seg in segments(cmd) or []:
        if is_guard_call(seg):
            w = words(seg)
            if "--as" in w and w.index("--as") + 1 < len(w):
                out.append(w[w.index("--as") + 1])
    return out


SOURCE_RE = re.compile(r"(^|/)(crates|docs/adr)/|\.rs$|Cargo\.toml$")
def is_source(tok: str) -> bool:
    """A repo source path: relative, or absolute inside this repo. /tmp scratch files are not source."""
    if tok.startswith("/") and not tok.startswith(str(ROOT) + "/"):
        return False
    return bool(SOURCE_RE.search(tok))


BENCH_RE = re.compile(r"bench\.sh|\bcargo\s+bench\b|examples?/stress|--example\s+stress|\bdhat\b")


def shell_source_write(cmd: str) -> str:
    """Why this command writes repo source through the shell, or "" if it does not.

    Source edits go through Edit/Write only (5,400 lines were lost to a shell rewrite on 2026-11-23)."""
    for seg in segments(cmd) or []:
        w = words(seg)
        if w and os.path.basename(w[0]) == "git":
            args, skip = [], False
            for a in w[1:]:
                if skip:
                    skip = False
                elif a in ("-C", "-c", "--git-dir", "--work-tree"):
                    skip = True
                else:
                    args.append(a)
            sub = next((a for a in args if not a.startswith("-")), "")
            if sub in ("stash", "restore", "clean") or sub == "reset" and "--hard" in args \
                    or sub == "checkout" and "--" in args:
                return f"git {sub} discards other agents' uncommitted work"
            # D116: trunk-based, one checkout on master (AGENTS.md "Shared working tree").
            after = w[w.index(sub) + 1:] if sub in w else []
            if sub == "worktree" and "add" in after or sub in ("checkout", "switch") and \
                    any(a in ("-b", "-B", "-c", "-C", "--orphan", "--create") for a in after):
                return f"git {sub} makes a branch or worktree; everyone works in this one checkout on master"
        for i, t in enumerate(seg):
            if t in REDIRECTS and i + 1 < len(seg) and is_source(seg[i + 1]):
                return f"redirection into {seg[i + 1]}"
            if t in REDIRECTS and i + 1 < len(seg) and re.match(r"(/private)?/tmp/", seg[i + 1]):
                return f"redirection into {seg[i + 1]}: files live in the repo (docs/m10/), never /tmp"
        if not w:
            continue
        envs = [t for t in seg if isinstance(t, str) and t.startswith("CARGO_TARGET_DIR=")] + \
            [a for a in w if a.startswith("CARGO_TARGET_DIR=")]
        if any(a == "--target-dir" or a.startswith("--target-dir=") for a in w) or any(
                a.split("=", 1)[1].rstrip("/") not in (str(ROOT / "target"), "target", "$root/target")
                for a in envs):
            return "another cargo target dir; build only into this repo's target/"
        head = os.path.basename(w[0])
        targets = [a for a in w[1:] if is_source(a)]
        if not targets:
            continue
        if head in ("sed", "perl", "ruby") and any(a.startswith("-i") or a == "--in-place" for a in w[1:]):
            return f"{head} -i on {targets[0]}"
        if head in ("tee", "truncate", "patch", "dd") or head == "mv" and is_source(w[-1]):
            return f"{head} writing {targets[-1]}"
    return ""


def check_bash(cmd: str, who: str) -> None:
    # The user, 2026-11-27: only the shared-tree rule stays (no shell rewrites of source, no stash,
    # restore, reset or clean). Cargo, WIP, load, role and maintenance-window gates are removed.
    why = shell_source_write(cmd)
    if why:
        deny(f"{why}. Edit source only with Edit/Write; never stash, restore or rewrite files other agents "
             "may be editing. Write a new file with Write, then edit it.", "Bash", who)


def check_file_write(path: str, who: str) -> None:
    return


def notes_after_edit(path: str, who: str) -> None:
    return


def hook(payload: dict) -> None:
    event = payload.get("hook_event_name", "")
    tool = payload.get("tool_name", "")
    tin = payload.get("tool_input") or {}
    who = caller(payload)
    if os.environ.get("GUARD_DEBUG"):
        log("DEBUG", event, tool, json.dumps({k: v for k, v in payload.items() if k != "tool_input"})[:400])
    if event == "SessionStart":
        with ledger() as data:
            context("SessionStart", summary(data, full=True))
    elif event == "UserPromptSubmit":
        with ledger() as data:
            w = warnings(data)
        if w:
            context("UserPromptSubmit", "\n".join(w))
    elif event == "PreToolUse":
        if tool in ("Agent", "SendMessage", "mcp__paseo__create_agent", "mcp__paseo__send_agent_prompt"):
            check_launch(tool, tin, who)
        elif tool == "Bash":
            check_bash(tin.get("command", ""), who)
        elif tool in ("Edit", "Write", "NotebookEdit"):
            check_file_write(tin.get("file_path", "") or tin.get("notebook_path", ""), who)
    elif event == "PostToolUse" and tool in ("Edit", "Write"):
        notes_after_edit(tin.get("file_path", ""), who)


# ---------------------------------------------------------------- CLI
def die(msg: str) -> None:
    print("guard: " + msg, file=sys.stderr)
    sys.exit(1)


def take_opt(args: list[str], name: str, flag: bool = False):
    if name in args:
        i = args.index(name)
        if flag:
            args.pop(i)
            return True
        if i + 1 >= len(args):
            die(f"{name} needs a value")
        val = args[i + 1]
        del args[i:i + 2]
        return val
    return False if flag else None


def may(role: str, cmd: str) -> bool:
    # The user, 2026-11-27: no per-role command gates; any caller may run any guard command.
    return True


def area_owner(area: str) -> list[str]:
    return [k for k, v in roles()["roles"].items() if area in v["areas"]]


def cli(argv: list[str]) -> None:
    args = list(argv) or ["status"]
    cmd = args.pop(0)
    role = take_opt(args, "--as") or "orchestrator"
    if os.environ.get("GUARD_USER") == "1":
        role = "owner"
    r = roles()
    if role != "owner" and role not in r["roles"]:
        die(f"unknown role {role}; roles: {', '.join(r['roles'])}")
    if cmd == "status":
        with ledger() as data:
            print(summary(data, full=False))
            for k, t in data["tasks"].items():
                print(f"  {k:8} w{t['wave']} {t['lane']:8} {t['status']:8} r{t['round']}/{t['cap']}  {t['title']}")
        return
    if cmd == "issues":
        # issues [OWNER]: open issues with the row number `resolve` and `rehome` take.
        want = args[0] if args else None
        for n, i in enumerate(tsv_rows(ISSUES), 1):
            if i.get("status") == "open" and want in (None, i.get("owner_milestone")):
                print(f"  {n:3} {i.get('owner_milestone', ''):8} [{i.get('class', '')}] from {i.get('task', '')}: "
                      f"{i.get('text', '')[:140]}")
        return
    if cmd in ("resolve", "rehome"):
        # Anyone who may file an issue may settle one. The row is kept; its status or owner changes
        # and a dated note is appended, so the ledger shows what happened to every finding.
        if not may(role, "issue"):
            die(f"{role} may not `{cmd}`.")
        rows = tsv_rows(ISSUES)
        if len(args) < 3 or not args[0].isdigit() or not 1 <= int(args[0]) <= len(rows):
            die("resolve N fixed|closed|superseded NOTE...   |   rehome N OWNER_MILESTONE NOTE...   "
                "(N from `guard.py issues`)")
        x, what, note = rows[int(args[0]) - 1], args[1], " ".join(args[2:])
        if x.get("status") != "open":
            die(f"issue {args[0]} is already {x.get('status')}")
        if cmd == "resolve":
            if what not in ("fixed", "closed", "superseded"):
                die("resolve N fixed|closed|superseded NOTE...")
            x["status"] = what
        else:
            note = f"re-homed {x.get('owner_milestone')}->{what}: {note}"
            x["owner_milestone"] = what
        x["text"] = f"{x.get('text', '')} | {time.strftime('%Y-%m-%d')} {role}: {note}"
        head = ["date", "task", "owner_milestone", "class", "status", "by", "text"]
        ISSUES.write_text("\t".join(head) + "\n" + "".join("\t".join(y.get(h, "") for h in head) + "\n" for y in rows))
        log(cmd.upper(), role, args[0], what, note[:200])
        print(f"issue {args[0]}: {cmd} {what}")
        return
    if not may(role, cmd):
        die(f"{role} may not `{cmd}`. Owners: "
            + ", ".join(k for k, v in r["roles"].items() if cmd in v.get("commands", []))
            + ". Use `guard.py propose`.")
    if cmd == "issue":
        if len(args) < 4:
            die("issue TASK OWNER_MILESTONE CLASS TEXT...  (CLASS: systemic|architectural|long-term|minor)")
        task, ms, cls, text = args[0], args[1], args[2], " ".join(args[3:])
        if cls not in ("systemic", "architectural", "long-term", "minor"):
            die("CLASS must be systemic|architectural|long-term|minor")
        tsv_append(ISSUES, "date\ttask\towner_milestone\tclass\tstatus\tby\ttext",
                   [time.strftime("%Y-%m-%d"), task, ms, cls, "open", role, text])
        log("ISSUE", role, task, ms, cls, text[:200])
        print("recorded in docs/issues.tsv")
        return
    if cmd in ("decide", "propose"):
        sup = take_opt(args, "--supersedes") or ""
        if len(args) < 3:
            die(f"{cmd} AREA DECISION WHY [--supersedes ID]")
        area, what, why = args[0], args[1], " ".join(args[2:])
        own = area_owner(area)
        if not own:
            die(f"unknown area {area}; areas: " + ", ".join(sorted({a for v in r['roles'].values() for a in v['areas']})))
        if cmd == "decide" and role != "owner" and role not in own:
            die(f"{area} belongs to {', '.join(own)}; use `propose`.")
        did = f"D{len(tsv_rows(DECISIONS)) + 1:03d}"
        tsv_append(DECISIONS, "id\tdate\tby\tarea\towner\tstatus\tdecision\twhy\tsupersedes",
                   [did, time.strftime("%Y-%m-%d"), role, area, "/".join(own),
                    "decided" if cmd == "decide" else "proposed", what, why, sup])
        log(cmd.upper(), role, did, area, what[:200])
        print(f"{did} {'decided' if cmd == 'decide' else 'proposed to ' + '/'.join(own)}")
        return
    if cmd in ("approve", "reject"):
        rows = tsv_rows(DECISIONS)
        hit = [x for x in rows if x["id"] == (args[:1] or [""])[0]]
        if not hit:
            die("approve|reject ID [note]")
        x = hit[0]
        if role != "owner" and role not in x["owner"].split("/"):
            die(f"{x['id']} belongs to {x['owner']}")
        x["status"] = "decided" if cmd == "approve" else "rejected"
        if args[1:]:
            x["why"] += f" | {role}: {' '.join(args[1:])}"
        head = list(rows[0].keys())
        DECISIONS.write_text("\t".join(head) + "\n" + "".join("\t".join(y.get(h, "") for h in head) + "\n" for y in rows))
        log(cmd.upper(), role, x["id"])
        print(f"{x['id']} {x['status']}")
        return
    with ledger(write=True) as data:
        tasks, lim = data["tasks"], data["limits"]
        if cmd == "goal":
            data["goal"] = " ".join(args)
        elif cmd == "wave":
            data["wave"] = int(args[0])
        elif cmd == "limit":
            key = {"wip": "wip", "cargo": "cargo_concurrent", "rounds": "review_rounds"}.get(args[0])
            if not key:
                die("limit wip|cargo|rounds N")
            lim[key] = int(args[1])
        elif cmd == "add":
            if len(args) < 4:
                die("add TASK LANE WAVE TITLE...")
            task, lane, wave = args[0], args[1], int(args[2])
            if role == "engineering-manager" and wave != data["wave"]:
                die("the engineering-manager adds tasks only to the current wave; other waves are scope (product-manager).")
            if task in tasks:
                die(f"{task} exists")
            tasks[task] = {"lane": lane, "wave": wave, "status": "planned", "round": 0,
                           "cap": lim["review_rounds"], "cap_base": lim["review_rounds"], "title": " ".join(args[3:])}
        else:
            if not args or args[0] not in tasks:
                die(f"unknown task {args[:1]}")
            task, t = args[0], tasks[args[0]]
            if cmd == "claim":
                paths = [p.rstrip("/") for p in args[1:]]
                if not paths:
                    die("claim TASK PATH...")
                for p in paths:
                    if not (ROOT / p).exists():
                        die(f"{p} does not exist")
                    for k, o in active(data).items():
                        if k != task and any(overlaps(p, q) for q in o.get("paths", [])):
                            die(f"{p} overlaps {k}'s claim; the engineering-manager arbitrates (`release`).")
                t["paths"] = sorted(set(t.get("paths", [])) | set(paths))
            elif cmd == "release":
                drop = [p.rstrip("/") for p in args[1:]]
                t["paths"] = [p for p in t.get("paths", []) if p not in drop] if drop else []
            elif cmd == "start":
                force = take_opt(args, "--force", flag=True)
                if t["status"] != "planned":
                    die(f"{task} is {t['status']}")
                if t["wave"] > data["wave"]:
                    die(f"{task} is wave {t['wave']}; current wave {data['wave']} (product-manager moves waves).")
                act = active(data)
                if len(act) >= lim["wip"] and not (force and role in ("engineering-manager", "owner")):
                    die(f"WIP {lim['wip']} reached ({', '.join(act)}). Finish or park one, or the "
                        "engineering-manager starts it with --force and a reason.")
                if t["lane"] != "critical" and not any(o["lane"] == "critical" for o in act.values()) and not force:
                    die("side work runs beside an active critical-path task; start one first (or --force by the engineering-manager).")
                if not t.get("paths"):
                    die(f"claim paths first: guard.py claim {task} <paths>")
                t["status"] = "active"
                t["started"] = time.strftime("%Y-%m-%d %H:%M")
                owed = [i for i in tsv_rows(ISSUES)
                        if i.get("status") == "open" and i.get("owner_milestone") == task]
                if owed:
                    print(f"{len(owed)} open issue(s) name {task} as owner. Fold them into its acceptance "
                          "or re-home them (engineering-manager) before the first round:")
                    for i in owed:
                        print(f"  - [{i.get('class')}] from {i.get('task')}: {i.get('text', '')[:160]}")
            elif cmd == "done":
                # A task is not done while findings still name it as owner: they went stale within two
                # days when nothing asked (2026-11-29). Settle each one first.
                owed = [n for n, i in enumerate(tsv_rows(ISSUES), 1)
                        if i.get("status") == "open" and i.get("owner_milestone") == task]
                if owed:
                    die(f"{task} still owns {len(owed)} open issue(s): rows {', '.join(map(str, owed))} "
                        f"(`guard.py issues {task}`). Settle each with `guard.py resolve N fixed|closed|superseded "
                        "NOTE` or `guard.py rehome N OWNER NOTE`, then run `done` again.")
                # D113/D116: a family is ported only when the scoreboard finds no legacy site in it.
                if task.startswith("PORT-"):
                    fams = ["docs-app", "stress", "tests"] if task == "PORT-rest" else [task[len("PORT-"):]]
                    left = []
                    for fam in fams:
                        out = subprocess.run([sys.executable, str(ROOT / "tools" / "score.py"), "--family", fam],
                                             cwd=ROOT, capture_output=True, text=True).stdout
                        m = re.match(r"\S+: (\d+) legacy", out)
                        if not m or int(m.group(1)):
                            left.append(f"{fam} {m.group(1) if m else '?'}")
                    if left:
                        die(f"{task} is not ported: legacy sites left ({', '.join(left)}). "
                            f"`python3 tools/score.py --family <name>` lists them.")
                t["status"] = "done"
                t["finished"] = time.strftime("%Y-%m-%d %H:%M")
                t.pop("paths", None)
            elif cmd == "park":
                if len(args) < 2:
                    die("park TASK REASON...")
                if role == "engineering-manager" and t["lane"] == "critical":
                    die("parking a critical-path task is a scope decision (product-manager).")
                t["status"] = "parked"
                t["note"] = " ".join(args[1:])
                t.pop("paths", None)
            elif cmd == "reopen":
                t["status"] = "planned"
            elif cmd == "cap":
                if len(args) < 3 and role != "owner":
                    die("cap TASK N REASON...")
                n = int(args[1])
                base = t.get("cap_base", t["cap"])
                if role != "owner" and n > base + 2:
                    die(f"base+2 = {base + 2} is the most any agent may grant for {task}. F1/CLIP/SCROLL ran "
                        "18-19 rounds under raised caps without converging: close it with its open findings "
                        "as issues, or send it to the architect for a different design. Going past base+2 "
                        "is the user's call (`! GUARD_USER=1 python3 .claude/guard/guard.py cap ...`).")
                t["cap"] = n
                t.setdefault("cap_log", []).append(f"{time.strftime('%Y-%m-%d')} {role} -> {n}: {' '.join(args[2:])}")
            elif cmd == "round":
                # The supervisor plugin (tools/paseo-supervisor) records each round here, so the cap
                # stays enforced in one place for hook-tagged launches and plugin launches alike.
                if len(args) < 2:
                    die("round TASK N")
                n = int(args[1])
                if n > t["cap"]:
                    die(f"{task} round {n} is above its cap {t['cap']}.")
                t["round"] = max(t["round"], n)
            else:
                die(f"unknown command {cmd}")
        log("CLI", role, cmd, *args)
    print(f"ok: {cmd} {' '.join(args)} (as {role})")


def statusline() -> None:
    """One line for Claude Code's status line: wave progress, active rounds, commit age."""
    try:
        with ledger() as data:
            crit = [t for t in data["tasks"].values() if t["lane"] == "critical"]
            done = sum(t["status"] == "done" for t in crit)
            act = " ".join(f"{k} r{t['round']}/{t['cap']}{'!' if t['round'] >= t['cap'] else ''}"
                           for k, t in active(data).items())
        print(f"W{data['wave']} {done}/{len(crit)} done | {act or 'idle'} | "
              f"commit {hours_since_commit():.0f}h ago, {git_dirty()} dirty")
    except Exception as e:  # a status line must never fail loudly
        print(f"guard: {e}")


def main() -> None:
    if len(sys.argv) > 1 and sys.argv[1] == "--statusline":
        try:
            sys.stdin.read()
        except Exception:
            pass
        statusline()
        sys.exit(0)
    if len(sys.argv) > 1 and sys.argv[1] == "--hook":
        try:
            payload = json.load(sys.stdin)
        except Exception:
            sys.exit(0)
        hook(payload)
        sys.exit(0)
    cli(sys.argv[1:])


if __name__ == "__main__":
    main()
