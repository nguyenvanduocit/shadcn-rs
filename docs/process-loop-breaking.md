# Breaking a loop: notice a stuck process and fix its cause

Owner decision (the user, 2026-12-12): "lưu lại bài học, và lưu lại cách làm, để lần sau khi nhận ra một process nào đã
đi vào bế tắc, luẩn quẩn thì phải tự biết để mà cải thiện, dùng các mental model, và các nghiên cứu fresh."

Every role, and the orchestrator above all, watches for loops and starts this procedure itself. No one needs to ask
for it.

## 1. Signs of a loop

The round cap covers loops inside one task. Most loops span tasks, so look across them. Any one of these is enough:

- **A rule rewritten again and again.** A gate, count, threshold or constant changes three or more times, or one
  decision is superseded within a day (layout counts: D084–D087, D094, D095, D397, D398 → D402).
- **A chain of partial fixes.** Each task closes part of an issue and files the rest, and the next task does the same
  (steady list: 909 → STEADY-INSTR → D333 → STEADY-LIST-HOOK).
- **The same area keeps producing new findings.** Each fix in one area turns up new findings of the same kind (1027,
  1031, 1033, 1084, 1085).
- **The same class in round 2.** Round 2 finds the class round 1 found, or a task reaches r3 with new IMPORTANT findings.
- **Bouncing issues.** An issue is re-homed twice or more, or stays open across several milestones (#33, #35).
- **A referee that agrees with the bug** (class 35). The test's model used the engine's rule or fields and passed a
  wrong result.
- **A budget no task meets.** A bench or budget stays red across tasks that each claim progress.

Check for these signs when you close any task, when you triage issues, and whenever the user asks how things stand.

## 2. Procedure

1. **Stop the fix rounds.** Pause the area's next fix task. Do not grant another round.
2. **Start a fresh researcher.** Use an architect agent with a new context; the agents in the loop anchor on their own
   design. The researcher does research and design only: no source edits, no decision rows, no test suites. Its brief
   states the history plainly: the decisions, tasks and issues in the loop, and which files to read.
3. **Model the system first.** Write five whys and a system model that name the *structural* cause, not the symptoms.
   Ask: which property of the API, protocol or ownership makes this bug class possible?
4. **Apply mental models explicitly.** Write one sentence per model saying what it changes in the design. Use at least:
   - **First principles:** what does the consumer minimally need to know, and when?
   - **Inversion:** what design makes the bug unrepresentable, instead of detected?
   - **Chesterton's fence:** why does the current rule exist, and what must the replacement keep?
   - **Second-order effects:** what happens to app authors (DX), performance and other subsystems?
   - **Theory of constraints:** where is the real bottleneck?
   - Add these where they fit:
     - **single source of truth:** who owns this value?
     - **separation of concerns:** two concepts folded into one, such as extent vs permission;
     - **make invalid states unrepresentable;**
     - **independent oracle.**
5. **Gather fresh peer evidence.** Read at least two or three peers in `references/` (refx first), and read every
   other peer there that solves the same contract (the user, 2026-12-12). A stuck loop is worth the extra reading.
   Read to *understand*, not to copy: how each peer models the problem, why its rule exists, its known bugs, and where
   it still pays extra. Cite `file:line`. Then record the gap no peer closes, and design our own answer from what we
   understood (see [research finds problems, not recipes]). A peer's fix is one data point, never the recommendation.
   This wider reading is for breaking a loop. Ordinary engine-lane research stays targeted (AGENTS.md "Keep research
   targeted").
6. **Design the fix to close the class.** Say what the design removes (rules, waivers, exemptions, calibrated
   constants), what it costs, how existing code migrates, and which evidence would prove it wrong.
7. **Write the referee lesson.** Explain how the next referee stays independent: it is derived from the spec, Chrome
   goldens or the test's own data model, never from engine fields or rules. Add a meta-test so every model term is
   pinned by a golden.
8. **Route the result.**
   - The owning role records its `Dnnn` rows. Write an ADR (status proposed) when a contract changes.
   - Split the work into tasks, one writer at a time. Hard tasks get the strongest engineer model.
   - Park or supersede the tasks the design replaces, and re-home their issues with a reason a reviewer can check.
   - Record it all in the issue-burn queue.
9. **Report to the user.** For each area, give the cause, the models used, the peers and the design.

## 3. Root causes seen so far (2026-12-12)

| Loop | Structural cause | Fix |
|---|---|---|
| Layout bridge counts | The question counts come from a protocol we inherited from Taffy, so each rule tried to predict it. The referee shared the engine's keys. | ADR-0055 IMA (D416–D421): every bound holds by construction, and a model derived from the tree replaces the constants. [note](research-2026-12-12-layout-bridge-root.md) |
| Steady list cost | A hook that can read untracked state makes every skip unsound, and the engine visits every handle every frame. | ADR-0054 (D411–D415): lists publish tracked outputs, the engine owns `Stick`, and a dirty worklist. [note](research-2026-12-12-steady-list-root.md) |
| Layout extent (class 63, 2026-12-13) | The guarantee sat on producers, an open set where any expression whose result crosses counts. The three channels (question, answer, placement) are a closed set but carry plain f32. The generator never drew negative, auto or near-E inputs. D447 → D449 → D460 rewrote the rule in a day. | D462/D463: one `admit` at the three channels, enforced by the `Asked`/`Sealed`/`Published` newtypes; entry clamps; hostile-magnitude referee with exhaustive destructuring; a membrane-only sufficiency build. [note](research-2026-12-13-layout-extent-root.md) |
| Scroll overflow range | In-flow bounds are rebuilt from final boxes after the fact; scroll permission is read from the range's size. The referee repeated the engine. | D405–D409: bounds are emitted where the child is placed, the origin is the algorithm's output, `user_range`/`program_range`, and the referee is Chrome-first. [note](research-2026-12-12-scroll-range-root.md) |

What they share:
- **The referee shared the engine's rule.** From round 1, every brief requires a referee derived independently.
- **An API admits state the engine cannot see.** Treat such an API as a design defect, not a performance problem.
- **Two concepts folded into one.** Look for a value doing two jobs.
- **Something is rebuilt after the fact instead of recorded at its source.**
