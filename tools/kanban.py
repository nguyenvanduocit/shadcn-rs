"""Read the project's kanban board and cards (.kanban/). score.py reads them; run this file to check the board."""
import re
import sys
from pathlib import Path


COLUMNS = {"parked": "Backlog", "planned": "Todo", "active": "Doing", "done": "Done", "blocked": "Blocked"}
ENTRY = re.compile(r"^- \[(T-\d+)\]\((tasks/T-\d+-[a-z0-9-]+\.md)\) (.+) — (\S+)/(\S+)$")
FIELDS = ("status", "class", "date", "by", "task", "owner_milestone", "text")
ISSUE = re.compile(r"^- #(\d+) \((\w+), ([\w-]+)\) · (\S+) · (.*?) · from (.*?) · owner (.*?): (.*)$")
META = re.compile(r"^- (lane|round|status|started|finished): (.*)$", re.M)
LANES = ("normal", "critical")
STATUSES = ("open", "fixed", "closed", "wontfix", "superseded")
SCENARIO = re.compile(r"^ *Scenario: Issue #(\d+)$", re.M)


def read(root):
    """The tasks by name and the issues by number. A malformed line raises ValueError."""
    directory = root / ".kanban"
    tasks, issues, idents, linked = {}, {}, set(), set()
    column = None
    for line in (directory / "board.md").read_text().splitlines():
        if line.startswith("## "):
            column = line[3:]
        if not line.startswith("- "):
            continue
        match = ENTRY.fullmatch(line)
        if not match or column not in COLUMNS.values():
            raise ValueError(f"Invalid board entry: {line}")
        ident, rel, title, _, _ = match.groups()
        owner = title.removeprefix("Issues assigned to ")
        if owner in tasks or ident in idents:
            raise ValueError(f"Duplicate card: {line}")
        idents.add(ident)
        linked.add(rel)
        header, notes = (directory / rel).read_text().split("## Notes\n", 1)
        if not header.startswith(f"# {ident}: {title}\n"):
            raise ValueError(f"{rel}: card title differs from board")
        task = {"lane": "normal", "round": 0, **dict(META.findall(notes))}
        task["round"] = int(task["round"])
        if task["lane"] not in LANES:
            raise ValueError(f"{rel}: unknown lane {task['lane']}")
        status = next(k for k, v in COLUMNS.items() if v == column)
        if task.get("status", status) != status:
            raise ValueError(f"{rel}: status {task['status']} but the board has it in {column}")
        task["status"] = status
        tasks[owner] = task
        own = set()
        for item in notes.splitlines():
            if not re.match(r"\s*[-*] #\d+", item):
                continue
            hit = ISSUE.fullmatch(item)
            if not hit:
                raise ValueError(f"{rel}: malformed issue {item[:32]}")
            number, *values = hit.groups()
            row = dict(zip(FIELDS, values))
            if row["status"] not in STATUSES:
                raise ValueError(f"{rel}: issue #{number} has unknown status {row['status']}")
            if int(number) in issues or row["owner_milestone"] != owner:
                raise ValueError(f"{rel}: duplicate or misplaced issue #{number}")
            issues[int(number)] = row
            own.add(int(number))
        absent = {int(n) for n in SCENARIO.findall(header)} - own
        if absent:
            raise ValueError(f"{rel}: acceptance criteria refer to absent issues {sorted(absent)}")
    loose = {f"tasks/{p.name}" for p in (directory / "tasks").glob("*.md")} - linked
    if loose:
        raise ValueError(f"Cards the board does not list: {sorted(loose)}")
    return tasks, issues


if __name__ == "__main__":
    try:
        tasks, issues = read(Path(__file__).resolve().parent.parent)
    except ValueError as error:
        sys.exit(f"kanban: FAIL {error}")
    still_open = sum(row["status"] == "open" for row in issues.values())
    print(f"kanban: ok, {len(tasks)} cards, {still_open} open issues, next issue #{max(issues, default=0) + 1}")
