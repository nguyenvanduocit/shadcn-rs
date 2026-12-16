"""Read and update the project's kanban board and cards (.kanban/) under a file lock; score.py reads it."""
import copy
import fcntl
import json
import re
import time
from contextlib import contextmanager
from pathlib import Path


COLUMNS = {"parked": "Backlog", "planned": "Todo", "active": "Doing", "done": "Done", "blocked": "Blocked"}
ENTRY = re.compile(r"^- \[(T-\d+)\]\((tasks/T-\d+-[a-z0-9-]+\.md)\) (.+) — (\S+)/(\S+)$")
FIELDS = ("status", "class", "date", "by", "task", "owner_milestone", "text")
ISSUE = re.compile(r"^- #(\d+) \((\w+), ([\w-]+)\) · (\S+) · (.*?) · from (.*?) · owner (.*?): (.*)$")
META = re.compile(r"^- (lane|wave|round|cap|cap_base|status|started|finished|cap_log|paths|note): (.*)$", re.M)
SCENARIO = re.compile(r"^```gherkin\nScenario: Issue #(\d+)\n  Given (.+)\n  When (.+)\n  Then (.+)\n```\n", re.M)


def grouped(rows):
    groups = {}
    for number, row in enumerate(rows, 1):
        groups.setdefault(row["owner_milestone"], {})[number] = row
    return groups


def atomic(path, body):
    tmp = path.with_suffix(path.suffix + ".pending")
    tmp.write_text(body)
    tmp.replace(path)


def replay(directory, journal):
    if journal.exists():
        for rel, body in json.loads(journal.read_text()).items():
            atomic(directory / rel, body)
        journal.unlink()


class Board:
    def __init__(self, directory):
        self.directory = directory
        self.index = (directory / "board.md").read_text()
        self.cards = {}
        self.data = json.loads((directory / "guard.json").read_text())
        tasks = self.data["tasks"] = {}
        issues = {}
        numbers = set()
        column = None
        for line in self.index.splitlines():
            if line.startswith("## "):
                column = line[3:]
            if not line.startswith("- "):
                continue
            match = ENTRY.fullmatch(line)
            if not match or column not in COLUMNS.values():
                raise ValueError(f"Invalid board entry: {line}")
            ident, rel, title, priority, effort = match.groups()
            owner = title.removeprefix("Issues assigned to ")
            if owner in self.cards or ident in numbers:
                raise ValueError(f"Duplicate card: {line}")
            numbers.add(ident)
            body = (directory / rel).read_text()
            header, notes = body.split("## Notes\n", 1)
            if not header.startswith(f"# {ident}: {title}\n"):
                raise ValueError(f"{rel}: card title differs from board")
            if title == owner:
                task = {"title": header.split("\n> ", 1)[1].split("\n", 1)[0]}
                for key, value in META.findall(notes):
                    task[key] = json.loads(value) if key in ("wave", "round", "cap", "cap_base", "cap_log", "paths") else value
                task["status"] = next(k for k, v in COLUMNS.items() if v == column)
                tasks[owner] = task
            self.cards[owner] = (ident, rel, title, priority, effort, body, line)
            criteria = {int(n): [given, when, then] for n, given, when, then in SCENARIO.findall(header)}
            for item in notes.splitlines():
                if not re.match(r"^- #\d+", item):
                    continue
                hit = ISSUE.fullmatch(item)
                if not hit:
                    raise ValueError(f"{rel}: malformed issue {item[:32]}")
                n, *values = hit.groups()
                row = dict(zip(FIELDS, values))
                if int(n) in issues or row["owner_milestone"] != owner:
                    raise ValueError(f"{rel}: duplicate or misplaced issue #{n}")
                issues[int(n)] = row
                if int(n) in criteria:
                    row["ac"] = criteria.pop(int(n))
            if criteria:
                raise ValueError(f"{rel}: acceptance criteria refer to absent issues {list(criteria)}")
        self.next_number = 1 + max((int(n[2:]) for n in numbers), default=0)
        self.data["issues"] = [issues[n] for n in range(1, len(issues) + 1)]

    def changes(self, before):
        changes = {}
        old_groups, groups = grouped(before["issues"]), grouped(self.data["issues"])
        board = self.index
        for owner in dict.fromkeys([*self.data["tasks"], *groups, *old_groups]):
            old = before["tasks"].get(owner)
            task = self.data["tasks"].get(owner)
            rows = groups.get(owner, {})
            if task == old and rows == old_groups.get(owner, {}):
                continue
            card = self.cards.get(owner)
            title = owner if task else f"Issues assigned to {owner}"
            if (not owner.strip() or owner.startswith("Issues assigned to ") or any(
                    marker in owner for marker in ("\n", "\r", ": ", " · "))):
                raise ValueError(f"Invalid guard identifier: {owner!r}")
            if task and any(c in task["title"] for c in "\r\n"):
                raise ValueError("A task title must fit on one line")
            if card:
                ident, rel, _, priority, effort, body, original = card
            else:
                ident = f"T-{self.next_number:03d}"
                self.next_number += 1
                slug = re.sub("[^a-z0-9]+", "-", title.lower()).strip("-")[:40].rstrip("-") or "task"
                rel = f"tasks/{ident}-{slug}.md"
                if (self.directory / rel).exists():
                    raise ValueError(f"Card already exists: {rel}")
                priority, effort, original = "medium", "M", ""
            if not card or (task and not old):
                desc = task["title"] if task else f"Resolve or rehome the findings assigned to {owner}."
                body = (f"# {ident}: {title}\n> {desc}\n\n- **priority**: {priority}\n- **effort**: {effort}\n"
                        f"\n## Criteria\n- [ ] {desc}\n\n## Notes\n")
            header, notes = body.split("## Notes\n", 1)
            if task != old:
                notes = META.sub("", notes)
                meta = []
                for key, value in task.items():
                    if key != "title":
                        value = json.dumps(value, ensure_ascii=False) if isinstance(value, list) else str(value)
                        if "\n" in value:
                            raise ValueError(f"{owner}: {key} must fit on one line")
                        meta.append(f"- {key}: {value}")
                notes = "\n" + "\n".join(meta) + "\n" + notes.lstrip("\n")
                if not old or task["status"] != old["status"]:
                    header = re.sub(r"^- \*\*completed\*\*: .*\n", "", header, flags=re.M)
                    done = task["status"] == "done"
                    if done:
                        header = header.replace(" **effort**: " + effort, " **effort**: " + effort +
                                                "\n- **completed**: " + task["finished"][:10], 1)
                    header = re.sub(r"^- \[[ x]\] " + re.escape(task["title"]) + "$",
                                    lambda _: f"- [{'x' if done else ' '}] {task['title']}", header, flags=re.M)
            if rows != old_groups.get(owner, {}) or (card and task and not old):
                header = SCENARIO.sub("", header).rstrip() + "\n\n"
                for n, row in rows.items():
                    if "ac" in row:
                        given, when, then = row["ac"]
                        header += (f"```gherkin\nScenario: Issue #{n}\n  Given {given}\n  When {when}\n"
                                   f"  Then {then}\n```\n\n")
                lines = [line for line in notes.splitlines() if not ISSUE.fullmatch(line)
                         and line not in ("### Open issues", "### Settled issues")]
                notes = "\n".join(lines).rstrip() + "\n"
                for opened, heading in ((True, "Open"), (False, "Settled")):
                    items = [f"- #{n} ({r['status']}, {r['class']}) · {r['date']} · {r['by']} · from "
                             f"{r['task']} · owner {owner}: {r['text']}" for n, r in rows.items()
                             if (r["status"] == "open") == opened]
                    if items:
                        notes += f"\n### {heading} issues\n\n" + "\n".join(items) + "\n"
            changes[rel] = header + "## Notes\n" + notes
            if not card or (task and (not old or old["status"] != task["status"])):
                if original:
                    board = board.replace(original + "\n", "", 1)
                col = COLUMNS[task["status"]] if task else "Backlog"
                entry = f"- [{ident}]({rel}) {title} — {priority}/{effort}"
                board = board.replace(f"## {col}\n", f"## {col}\n\n{entry}\n", 1)
        if board != self.index:
            changes["board.md"] = re.sub(r"<!-- Updated: .*? -->", time.strftime("<!-- Updated: %Y-%m-%d -->"),
                                         re.sub(r"\n{3,}", "\n\n", board))
        config = {k: v for k, v in self.data.items() if k not in ("tasks", "issues")}
        if any(v != before.get(k) for k, v in config.items()):
            changes["guard.json"] = json.dumps(config, indent=2, ensure_ascii=False) + "\n"
        return changes


@contextmanager
def transaction(root, write=False):
    directory = root / ".kanban"
    with (directory / ".guard-lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        journal = directory / ".guard-transaction.json"
        replay(directory, journal)
        board = Board(directory)
        before = copy.deepcopy(board.data) if write else None
        yield board.data
        if write:
            changes = board.changes(before)
            if changes:
                atomic(journal, json.dumps(changes))
                replay(directory, journal)
