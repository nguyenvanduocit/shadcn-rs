# PORT-form round 2 verification

**PASS.** All four round-1 repros delivered exactly one change request to the owner per keypress in both plain and cold runs.

| Controlled transition | Verdict | Owner callback sequence |
|---|---|---|
| Checkbox turned off with Space | FIXED | `[false]`, then `[false, true]` after a second Space |
| Switch turned off with Space | FIXED | `[false]`, then `[false, true]` after a second Space |
| Toggle turned off with Space | FIXED | `[false]`, then `[false, true]` after a second Space |
| Native select moved from Paid to the empty option with ArrowUp | FIXED | `[""]`, then `["", "paid"]` after ArrowDown |

I reran the permanent public-API repros with `cargo test --locked -p shadcn --test flow_form caller_controlled_` and again with `GUI_COLD_CHECK=1`. Both runs passed all four tests. The scenarios record every callback before writing the requested value back to the displayed signal.

I also checked the production value paths for radio group, toggle group, slider, select, combobox, tags input, number field, OTP, PIN, text input, textarea, autocomplete and date/time controls. The model-backed paths read the caller's model. The calendar's separately supplied value path reads the current prop before emitting. Command's public model setter replaces its empty action-mode default. I found no additional caller-controlled form path comparing a requested change with a fixed placeholder. This broader check was by source inspection.
