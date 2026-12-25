# T-443: VERDICT-REST
> The Nova, Rhea and Luma demos below their target, and the old floors.

- **priority**: low
- **effort**: S

## Criteria
- [ ] The Nova, Rhea and Luma demos below their target, and the old floors.

## Notes

- lane: normal
- status: parked
- round: 0
- note: Demos under 99: Nova 97 of 389, Rhea 38 of 389, Luma 63 of 389, Maia 85 of 389, Lyra 98 of 389.
- note: Scores are the floors committed on 2026-12-12; no run since.

### Open issues

- #313 (open, minor) · 2026-12-03 · engineer · from STY-NOVA · owner VERDICT-REST: InputGroupWithDropdown in Nova: correcting the scoped 16px radius keeps its React reference PNG identical and improves absolute grayscale error on all 792 changed native pixels (zero worsened). The mismatch mask still contains 917 pixels. Comparison::new in crates/shadcn/examples/docs/verdict.rs counts the union of non-background ink; the corrected corners shrink that denominator from 13236 to 12928. Consequently the score falls 93.1 to 92.9 while the rendered result is strictly closer to the reference. | 2026-12-26 triage: re-homed POST-RELEASE->VERDICT-REST; the committed score floor of 2026-12-12 still shows it, no run since
- #468 (open, minor) · 2026-12-04 · engineer · from STY-LUMA · owner VERDICT-REST: Luma AvatarDemo 98.8 on the round-3 light reference, with equal 264×32 ink bounds. The difference mask concentrates on the +3 group count. React paints muted text; the native count looks like foreground text even though avatar_group requests MutedForeground. Inspect the installed content style and grayscale layer at that count before changing the token. Repro: target/shadcn-verdict/luma/round3-control/avatar/AvatarDemo. | 2026-12-26 triage: re-homed POST-RELEASE->VERDICT-REST; the committed score floor of 2026-12-12 still shows it, no run since
- #469 (open, minor) · 2026-12-04 · engineer · from STY-LUMA · owner VERDICT-REST: Luma ComboboxTimezoneDemo 89.7 on the round-3 light reference, with equal 200×48 ink bounds. The Vue fallback's custom trigger differs at both label baselines and the trailing ChevronDown. The two-row trigger reproduces separately from the single-line intrinsic width in issue 392. Inspect the text line boxes and icon placement in the gallery fixture. Repro: target/shadcn-verdict/luma/round3/combobox/ComboboxTimezoneDemo. | 2026-12-26 triage: re-homed POST-RELEASE->VERDICT-REST; the committed score floor of 2026-12-12 still shows it, no run since
- #492 (open, minor) · 2026-12-04 · orchestrator · from STY-RHEA · owner VERDICT-REST: Pinned Rhea React adds duration-200 to cn-input-otp-slot and cn-sidebar-menu-button. The other seven sheets use the 150 ms default on both hooks. The native OTP slot and sidebar menu button set transition properties in their own readers (input_otp.rs::otp_slot and sidebar.rs::menu_button), outside FieldLook and the slider thumb. Wire their Rhea timing and verify their respective color/shadow and width/height/padding transitions. The settled D185 capture does not measure this timing. | 2026-12-26 triage: re-homed POST-RELEASE->VERDICT-REST; kept open, needs a run or a closer read to confirm
- #499 (open, minor) · 2026-12-04 · orchestrator · from STY-RHEA · owner VERDICT-REST: Established-style control on Rhea's shared FieldLook and slider readers judged 172 demos on 32 affected pages per preset. Forty-four previously recorded per-demo floors miss (Vega 6, Nova 2, Maia 7, Lyra 29); Mira and Luma meet every scoped floor. The same pinned reference images judged against the pre-timing binary give identical native PNG bytes and scores for all 44 rows. The Lyra form-adapter pages account for most of the misses; other entries include the known Maia InputOTPFormDemo and Vega questionnaire drops. Keep the existing floors. Evidence: target/shadcn-verdict/rhea/regression/<style>-before-timing/comparison.json and <style>/floor-results.txt. | 2026-12-04 owner: 567095bf: actionless description uses all 408 px; three textarea adapter demos now score 100 | Reopened: the preceding adapter note was attached to the wrong guard row. The historical floor discrepancies remain open. | 2026-12-26 triage: re-homed POST-RELEASE->VERDICT-REST; the committed score floor of 2026-12-12 still shows it, no run since
- #510 (open, minor) · 2026-12-05 · orchestrator · from STY-RHEA · owner VERDICT-REST: D185 Rhea standalone SpinnerDemo.vue scores 98.6/100 with 1.40% differing ink. Native ink bounds are 284 x 16 px and the pinned React spinner-demo.tsx bounds are 284 x 15 px. The cause of the one-pixel height difference and paint mismatch remains open. Saved evidence: target/shadcn-verdict/sty-rhea-r3/rhea/verdict.json, spinner/SpinnerDemo.vue, default light checkpoint at React pin 45bbf9ba; report SHA-256 0acebf4e4a269ea69db40681789d8e913647b71f42b06b38f645f4e5cc126796. | 2026-12-26 triage: re-homed POST-RELEASE->VERDICT-REST; the committed score floor of 2026-12-12 still shows it, no run since
