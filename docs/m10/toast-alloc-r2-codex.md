# TOAST-ALLOC round 2 Codex verification

**PASS. The round-one IMPORTANT finding is fixed.**

Burst 30 produced the following line in both release runs, ordinary and with `GUI_COLD_CHECK=1`. Both exited 0.

```text
costliest action 2146 allocations for `click "Burst 30"` (budget 2150)
```

The toast scene sets the 2,150 action budget in `crates/shadcn/examples/stress/scenes.rs`. The strict comparison at `crates/shadcn/examples/stress/main.rs:325` fails the scene when the measured action exceeds that budget with the command-line cold flag off. The round-two implementation report records the same click and assertion exiting 1 at 2,626 with the old announcer restored. I verified the green run locally and checked the reported red run against that branch. The debug scenarios below exercised the cold referee.

- **Speech.** The window-owned port calls `access::announce` and stores its handle by toast ID. Replacement, dismissal and limit eviction release the old handle (`crates/primitives/src/toast.rs:404` and `:511`). The two snapshots put background speech in the polite Log and foreground speech in the assertive Log. The adapter generator checks that only Log nodes are live and compares delivered messages and withdrawals to its model. The reading-order scenario verifies provider label, title, description and action alternative. Visible managed updates publish a fresh identity even for identical text, matching Reka's update-key watcher. Hover and layout changes do not call the speech port.
- **Window ownership.** A temporary two-window scenario started a promise for one window's toaster from the other window's turn and sent two results from a worker. After settling both windows, the owner's accessibility tree contained exactly one announcement, `Notification. Saved.`, and the caller's contained none. The check passed plain and cold. The first draft used raw pipeline draws, which do not deliver scenario mailbox input. The final check used normal scenario settlement. The temporary file was deleted.
- **Layout and focus.** The viewport uses a typed stack with a bottom-right overlay. The inner flex region keeps each keyed row mounted while its layout switches between gathered and expanded (`crates/shadcn/src/sonner.rs:447`). The implementation report explains why replacing the slot arrangement would discard the focused action. The hover scenario verified zero component setups and unmounts, zero keyed mounts and unmounts, and stable focus on Stop across both transitions. The unequal-height in-flow overlap scenario passed. The retained Vega verdict scored 100/100 with 0.00% difference on all three Sonner demos.

The narrow debug runs passed all 22 tests in each mode: four primitive toast unit tests, eleven primitive overlay toast scenarios, two Sonner layout scenarios, both overlay measurement tests and the three toast cases in `flow_menu`, `flow_overlay` and `initially_open`. The temporary two-window check was additional.
