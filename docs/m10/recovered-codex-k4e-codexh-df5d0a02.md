

===== notif 2026-11-26T23:46:21.903Z =====
<paseo-system version="1" kind="agent-notification" source-agent-id="df5d0a02-b067-49a3-9bef-338e1a0ff1d2" message-id="f1c87580-5254-4a6e-b15a-41e01b442c4a" source-server-id="srv_7ZHy-bfZgD3s" source-agent-title="[guard:K4e r2] Codex fresh hunt" event="finished">
Agent df5d0a02-b067-49a3-9bef-338e1a0ff1d2 ([guard:K4e r2] Codex fresh hunt) finished.

Server: srv_7ZHy-bfZgD3s

&lt;agent-response&gt;
---

The cold check accepted a frame in which two differently keyed deferred layers exchanged IDs. Both frames passed `check_cold(true)`. A separate assertion tracking the same key across frames caught the swap.

Four other findings reproduced: component replacement can transfer a descendant’s ID, partial reveal can discard descendant IDs even after panic recovery, hiding a declaring ancestor can remint its layer’s ID, and parking N hidden siblings scans N(N−1)/2 prior entries.

The [full report and exact repro fixtures](/tmp/m10/k4e-codexh-r2.md) record the code paths and observed output. The probes used the cached GUI library because concurrent mailbox edits blocked a fresh build. The temporary test source was removed.

**Verdict: FAIL**
&lt;/agent-response&gt;
</paseo-system>