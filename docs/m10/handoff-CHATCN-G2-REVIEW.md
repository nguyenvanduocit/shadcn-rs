Status: CODED

The regression scenarios are ready for the verifier. Cargo was not run.
Paths below are relative to `crates/chatcn`.

| Finding | Files changed | Scenario | Failure before the fix |
| --- | --- | --- | --- |
| Payment token replacement | `src/apps_sdk/delegated_payment.rs`, `tests/it/apps_sdk_batch31.rs` | `delegated_payment_token_replacement_disarms_revoke` | The first press on the replacement token invokes revoke using the previous token's confirmation. The scenario expects a fresh confirmation. |
| Disposed API key attempt | `src/billing/api_key_setup.rs`, `tests/it/billing.rs` | `api_key_setup_ignores_success_from_a_disposed_instance` | Both mount tests used attempt 1. The old reply enables Save for the new key, and the scenario records an early submission. |
| Duplicate successful poll requests | `src/apps_sdk/poll_widget.rs`, `tests/it/apps_sdk.rs` | `poll_widget_success_blocks_duplicates_until_authoritative_update` | Successful replies permit repeat votes and repeat closes before the matching host props update. The scenario checks one call for each action and exercises the release after vote publication. |
| Media source replacement | `src/apps_sdk/media_widget.rs`, `tests/it/apps_sdk.rs` | `media_widget_source_replacement_resets_transport` | Seeking forward on the new source produces a playing command near 15 seconds. The scenario expects a paused command at 5 seconds. |
| Echoed microphone permission result | `src/voice/mic_permission_gate.rs`, `tests/it/voice_b33.rs` | `permission_gate_reports_a_controlled_reply_once` | Applying Granted to the bound status from the callback produces a second Granted report. |
| Voice speech on unmount | `src/marketing/hero_voice.rs`, `tests/it/marketing.rs` | `hero_voice_unmount_stops_host_speech` | Removing the hero mid-turn cancels its timer and leaves the host speaking flag set. |
| Hidden image generation | `src/marketing/hero_prompt_to_image.rs`, `tests/it/marketing.rs` | `hero_prompt_to_image_hidden_generate_waits_for_visibility` | The image is ready after the hidden click and clock advance. The scenario expects the empty plate until visibility opens and then checks the image's accessible label. |
| Midnight activity heading | `src/collaboration/team_activity.rs`, `tests/it/collaboration.rs` | `team_activity_default_day_heading_rolls_over_at_midnight` | The mounted feed keeps the Today heading after midnight. The scenario expects Yesterday. |
