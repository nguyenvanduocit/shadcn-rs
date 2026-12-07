# Recurring problems in agent work, from the user's messages (shadcn-rs, 2026-11-20 to 2026-11-27)

Source: /tmp/m10/audit/user-msgs.md (20 sessions). Note: session f905dcb3 is a prefix copy of 39db7698, so its messages appear twice in the file. The counts below remove the duplicates. Rule files are in `~/.claude/projects/-Users-firegroup-projects-shadcn-rs/memory/`.

Ranked by how much user effort each problem cost.

---

## 1. Review→fix loops do not converge, and the rules for stopping them keep changing

- **Evidence:**
  - 2026-11-23T06:26 "khi gặp request, hãy tìm cách giải quyết root cause"
  - 2026-11-23T14:29 "chắc bạn nên time-box làm cho xong chuyện, vụ fix các cái kia ta sẽ làm sau"
  - 2026-11-25T14:38 "những lượt fix vừa qua có tiến triển gì không? hiện tại đã hơn 13 lượt rồi?"
  - 2026-11-25T16:39 "review lâu như vậy mà chưa xong vậy? ... không thể review qua loa mãi thế được"
  - 2026-11-26T08:01 "chỉ nền móng thôi mà làm lâu vãi cứt, khó khăn hiện tại là gì"
  - 2026-11-27 (summary) the user asked why the K4 tasks kept failing review on their first code.
- **Count:** about 15 user messages, plus the cost of the loops themselves:
  - The 39db7698 session shows about 130 FAIL review notifications and 4 PASS.
  - The longest loops were text 17 rounds, pointer 15, scroll 16, and F1 19.
  - `ledger.json` raised the caps to match the rounds (round 19 / cap 19, 18 / 18), so the caps did not stop anything.
- **Existing rules:** there are 12. They are wave-c-timeboxed, reviews-use-codex, root-cause-evidence, review-findings-need-poc, long-stuck-issues-need-research, fix-thoroughly-no-deferral (superseded), fresh-fix-agent-after-3-rounds, verify-old-findings-with-kept-reviewer, tiny-numeric-error-ok, orchestration-guard, perf-not-traded-not-extreme, and research-and-failure-classes-before-code.
  - The rules swung back and forth:
    - "keep going until PASS" (11-23 02:30)
    - time-box (11-23 14:29)
    - "important = no cap" (11-24 12:53)
    - "no deferral" (11-25 14:46)
    - caps and a guard (11-26)
- **Recurred after the rule?** Yes, several times. The user kept adding a new rule after each one failed. On 11-27, under the guard, K4g still reached r3 and K4b, K4c and K4e reached r2.
- **Suggested fix:**
  - Replace the 12 memory notes with one convergence policy in AGENTS.md. It should cover four things:
    - pre-code failure-class tests
    - a PoC for every finding
    - a fixed cap, after which the task is closed and the remaining findings are logged
    - a fresh agent plus a research phase at round 3
  - Make the guard refuse to raise a cap without an `engineering-manager` decision row, and show the cap to the user.
  - Delete the superseded memory notes, so that agents do not read rules that contradict each other.

## 2. The user cannot see progress and keeps asking "how is it going?" and "why so slow?"

- **Evidence:**
  - 2026-11-22T12:55 "sao rồi, tôi không thấy một agent nào chạy"
  - 2026-11-23T14:49 "bạn đang làm gì lâu thế"
  - 2026-11-26T09:37 "quá lâu, tôi tắt rồi"
  - 2026-11-26T13:26 "đừng nói nhiều, hãy nói về outcome, cái gì đã được làm xong thôi"
- **Count:** about 22 messages:
  - about 14 status or percent questions: "tình hình sao rồi", "cập nhật tiến độ", "bao nhiêu %", "được bao nhiêu phần rồi", "hoàn thành mọi Objective chưa"
  - about 8 "slow" complaints: "sao lâu thế", "lâu quá ha", "lâu thế nhỉ sao rồi", "compact mà lâu vãi thế"
- **Existing rule:** report-outcomes-only (11-26). It covers how to write a report, not when to report.
- **Recurred after the rule?** Yes. 2026-11-26T19:21 "được bao nhiêu phần rồi".
- **Suggested fix:**
  - A status line or `UserPromptSubmit` hook that prints the ledger summary on every turn: tasks done (with commits), the running task, its round against its cap, and percent to release. `guard.py` already has `summary()`.
  - The orchestrator also writes a one-line outcome to `/tmp/m10/progress.md` at each task close.

## 3. Rate limits, account switches and compactions need the user to type "continue" or "resume"

- **Evidence:**
  - 2026-11-21T01:22 "đã login lại, tiếp tục resume agent vừa bị lỗi"
  - 2026-11-24T04:50 "đợi các agent làm xong thì tạm tổng kết ở đây, chúng ta hết token rồi"
  - 2026-11-25T16:52 "tôi đổi account khác rồi mà, tiếp đi"
  - 2026-11-26T13:47 "resume lại mấy agent vừa bị lỗi bởi rate limit"
- **Count:** about 40 bare "continue", "tiếp" or "retry" messages, including bursts such as 4× "continue" at 11-24T03:53–03:56. There are also 6 explicit resume or account messages, and 38 context compactions.
- **Existing rule:** no-destructive-file-edits ("≤3 Opus agents at once"). It covers the cause only in part.
- **Recurred after the rule?** Yes, on 11-25 and 11-26.
- **Suggested fix:**
  - Each agent writes a resume manifest (agent ids and briefs) to `/tmp/m10/progress.md` on launch.
  - A Stop/heartbeat or schedule hook resumes the agents in the manifest after a rate-limit reset, with no user message needed.
  - Enforce the Opus-concurrency limit in the guard's `check_launch`, as it already does for cargo, instead of leaving it to memory.

## 4. Under-ambition and deferral, then a swing to over-invention

- **Evidence:**
  - 2026-11-20T18:30 "tôi muốn nó một phát là đẳng cấp, là longterm ngay lập tức, không chờ đợi gì cả"
  - 2026-11-20T18:49 "có điểm nào bị loại, hoặc bị dời lại chỉ vì resource ... không"
  - 2026-11-25T14:46 "nếu chưa được sửa hoàn toàn thì chưa được, phải sửa một cách triệt để"
  - 2026-11-27T00:19 "đảm bảo là nó không phí quá nhiều công sức để làm mọi thứ mà không tham khảo những gì người khác đã làm trước đó"
- **Count:** 6 to 7 messages ("hãy làm những điều không tưởng", "ta cần điều tốt nhất", and then "không cần đi tới tuyệt đối, quá cực đoan" on 11-26).
- **Existing rules:** no-backward-compat (11-20), perf-not-traded-not-extreme (11-26), and research-finds-problems-not-recipes (updated with a "balance" clause on 11-27).
- **Recurred after the rule?** Yes. The deferral came back on 11-25, when findings were moved to open-issues. Then the "be first" rule produced invented designs, and the user had to rebalance on 11-27.
- **Suggested fix:**
  - Merge these into one short AGENTS.md "decide" rule: adopt proven answers for solved sub-problems, go original only where there is a named gap, never defer for cost, and stop at budget plus margin.
  - Have the architect agent apply that rule as a checklist.

## 5. Copying the mechanisms of CSS, shadcn or other projects instead of their value

- **Evidence:**
  - 2026-11-21T05:23 "ta không cần thiết phải copy 1:1 ... tại sao phải là border_0, trong khi có thể là border(width)"
  - 2026-11-21T07:50 "ủa, chúng ta đâu có viết cái gì để mà parse cái CSS của upstream đâu đúng không?"
  - 2026-11-21T07:53 "tao không muốn đem các engineering đó vào ... cái quan trọng là Value, impact"
  - 2026-11-23T12:10 "nghiên cứu là để biết vấn đề, chứ chúng ta không hoàn toàn đi theo" (after an agent proposed copying KWin's and SurfaceFlinger's fixes)
- **Count:** 5 messages over 2 days. One of them is a sharp repeat within one session: "cái tôi gợi ý cho bạn là principle".
- **Existing rules:** port-core-values-not-css (11-21) and research-finds-problems-not-recipes (11-23).
- **Recurred after the rule?** The CSS side did not recur. The same pattern, applied to peer research, recurred 2 days later before its own rule existed. Since then there has been no user repeat, so the rule seems to work.
- **Suggested fix:** keep it. Move the core lines into AGENTS.md "Behaviour and styles", so that Codex agents see them too. Today they are mostly in Claude memory.

## 6. A destructive shell edit wiped about 5,400 lines of uncommitted work

- **Evidence:**
  - 2026-11-23T12:08 and 12:10 "vậy giờ làm sao khắc phục hậu quả" (sent twice)
  - 2026-11-23T12:12 "fix toàn bộ đi, và lần này đừng làm chuyện ngu chó đó nữa"
  - 2026-11-23T13:34 "tình khôi phục đầy đủ rồi đúng không"
- **Count:** 1 incident, the highest severity in the log, with about 4 messages and hours of recovery from transcripts.
- **Existing rule:** no-destructive-file-edits, plus a one-minute snapshot job.
- **Recurred after the rule?** No, as far as the user messages show. But the rule is enforced only by the prompt. `guard.py check_bash` blocks shell writes only to protected guard paths, not to `crates/**`.
- **Suggested fix:**
  - Add a `PreToolUse` Bash check to the guard that denies redirects, `sed -i`, `perl -i`, `tee`, and python/node `open(...,'w')` on tracked source paths.
  - Commit checkpoints more often, so that less work sits uncommitted.

## 7. Build disk exhaustion from parallel cargo jobs

- **Evidence:**
  - 2026-11-21T18:02 another session: "urgent, the disk is nearly full ... You have 5 cargo jobs going"
  - 2026-11-21T18:43 another session (arena-dc): "shadcn-rs/target is back to 55 GB: the arena's training has paused"
  - 2026-11-23T09:19 "dọn đi"
  - 2026-11-26T02:48 "cleanup disk đi"
- **Count:** about 6, counting 3 cross-session complaints, 2 user cleanup orders, and the 11-23 14:49 volume plug-in.
- **Existing rules:** build-volume (11-23) and the guard's `cargo_concurrent: 2` (11-26).
- **Recurred after the rule?** Yes, on 11-26 ("cleanup disk đi"), even though build-volume says the problem was solved.
- **Suggested fix:**
  - A scheduled janitor that watches `/Volumes/Build` as well as `/`, and runs `cargo sweep`.
  - Keep the cargo concurrency check in the guard, and check its feature-set uniformity.

## 8. Model choice had to be restated

- **Evidence:**
  - 2026-11-22T10:15 "again, use fabel only"
  - 2026-11-22T15:40 "dùng model một cái vừa phải thôi nha, đừng dùng model quá lãng phí"
  - 2026-11-23T15:43 "không nhất thiết là luôn dùng model xịn nhất đâu, tuỳ việc mà linh động"
  - 2026-11-24 (memory) "khi review thì hạn chế dùng fable, nó tốn kém lắm"
- **Count:** 5, including "again", which itself shows a repeat.
- **Existing rule:** reviews-use-codex (11-23).
- **Recurred after the rule?** Yes, once (11-24, Fable cost).
- **Suggested fix:**
  - Put a `model:` line in each `.claude/agents/*.md` frontmatter, and a tier table in the review skill.
  - Have the guard's `check_launch` warn when Fable or the top Codex tier is used without a `core` tag.

## 9. The user has to ask for results to be saved to docs, AGENTS.md or files

- **Evidence:**
  - 2026-11-20T17:34 "lưu thành file chứ" (after "lưu doc lại" was not written to a file)
  - 2026-11-23T12:11 "update toàn bộ vào tài liệu"
  - 2026-11-23T12:17 "lưu cái mindset vừa rồi vào file agents.md"
  - 2026-11-24T15:42 "... //update vào agents.md"
- **Count:** about 9, including "cập nhật vào tài liệu docs/review-2026-11-23.md", "update vào doc luôn", "cập nhật tài liệu, update landing page", and "lưu lại vào những chỗ cần lưu".
- **Existing rule:** none.
- **Recurred after a rule?** Not applicable, since there is no rule.
- **Suggested fix:** add an AGENTS.md rule: research results, decisions and principles the user states are written to `docs/` or AGENTS.md in the same turn, and the reply names the file.

## 10. Rules live where some agents cannot read them, and the guard gets in the way

- **Evidence:**
  - 2026-11-26T08:18 "bạn nên thông minh một chút trong cái guard, ngu quá thì không làm việc được"
  - 2026-11-27T00:12 "Giờ thêm nó vào đâu? skill à?"
  - 2026-11-27T00:15 "trong agents.md có đem các agent này ra sử dụng hay không đó chứ?"
  - 2026-11-27T00:16 "guard nào chặn?" then 00:17 "sửa hook luôn đi"
- **Count:** 5 to 6.
- **Existing rule:** research-and-failure-classes-before-code (11-27) notes that Codex reads AGENTS.md, not memory or `.claude/agents`.
- **Recurred after the rule?** The rule is too new to judge. Most of the process rules above still exist only in Claude memory.
- **Suggested fix:**
  - Audit the memory notes and move every standing process rule into AGENTS.md or the review skill. Leave memory for project state only.
  - Give the guard an explicit allow path for the orchestrator to fix guard bugs, without the user's maintenance window.

## 11. Stopping to check in, or looping, against a goal the agent cannot reach

- **Evidence:**
  - 2026-11-20T20:21 stop hook: the assistant stopped with "M2 ... I'm stopping here for you to check in first" while a /goal was active.
  - 2026-11-22T09:33–09:34 the stop hook fired about 17 times in 2 minutes. The goal included items only the user could do (VoiceOver, trackpad logs), so it could never be met.
  - 2026-11-24T01:16–01:17 "hoàn thành mọi Objective chưa?" then "làm toàn bộ đi, chỉ dừng khi xong hết"
- **Count:** about 4 episodes.
- **Existing rule:** do-everything-mandate (11-24).
- **Recurred after the rule?** No clear user repeat after the rule. The many "continue" messages in item 3 are mostly interruptions.
- **Suggested fix:**
  - When a goal holds items only the user can do, the agent says so once and asks the user to edit or clear the goal, rather than letting the stop hook loop.
  - Add this to AGENTS.md under autonomy.

## 12. Relaying agent output without the agent's own judgment, and unverified novelty claims

- **Evidence:**
  - 2026-11-20T18:27 "sao các agent return nhiều lắm mà bạn nói lại với tôi ý vậy, bạn đã đọc và cân nhắc mọi thứ dựa trên taste của chúng ta chưa?"
  - 2026-11-23T13:54 "để đảm bảo tính công bằng, hãy spawn codex để kiểm chứng song song đi". The Codex check then showed that many "first in the field" claims were wrong.
- **Count:** 2 to 3.
- **Existing rules:** no-backward-compat ("weigh agent research myself") and research-finds-problems-not-recipes (Codex verifier).
- **Recurred after the rule?** No user repeat.
- **Suggested fix:** keep it. Put the verifier step into a research skill.

## 13. Instructions not carried out, or misread

- **Evidence:**
  - 2026-11-23T09:19 "dọn đi", then 10:11 "con agent text nó chạy hoài vậy. nó vẫn chưa dọn luôn à"
  - 2026-11-20T16:24 "ủa sao không có page gì hết, mọi thứ đều chuyển qua github vậy"
  - 2026-11-20T16:52 "rồi gpui.rs ta làm kiểu gì mà giờ mình dùng cpu vậy" (the agent had silently used a CPU renderer)
  - 2026-11-21: a worktree was created against the user's wish (memory work-in-main-checkout)
- **Count:** about 4 or 5 one-off cases.
- **Existing rules:** work-in-main-checkout and gpu-renderer.
- **Recurred after the rule?** No.
- **Suggested fix:**
  - Confirm short imperative orders ("dọn đi", "cleanup") with a one-line done report that names what was cleaned.
  - Report core technology choices that differ from what the user stated, before building on them.
