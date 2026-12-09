# CHATCN B34–B52 API sweep

Scope covers the untracked batch sources, gallery pages, and integration scenarios.
Verification used local API source inspection and Rust syntax parsing with rustfmt. Cargo and runtime scenarios were not run.

## Changed files

| File | Checklist rules |
| --- | --- |
| `crates/chatcn/src/adapters/adapters.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/adapters/ag_ui.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/adapters/assistant_ui.rs` | 5 (keyed view data and key traits), 11 (public API docs and unused imports) |
| `crates/chatcn/src/audio/chapter_waveform.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/blocks/agent_ops.rs` | 5 (keyed view data and key traits) |
| `crates/chatcn/src/blocks/chatbot.rs` | 9 (owned view closure captures), 11 (public API docs and unused imports) |
| `crates/chatcn/src/blocks/research_agent.rs` | 5 (keyed view data and key traits) |
| `crates/chatcn/src/effects/ascii_video.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/braille_progress.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/denoise_placeholder.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/dissolve_transition.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/dither_image.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/dither_progress_placeholder.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/dither_reveal.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/dither_video.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/halftone_image.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/led_matrix.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/line_draw_reveal.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/number_flow.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/particle_image.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/pixel_grid_loader.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/pixel_image.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/scanline_loader.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/threshold_reveal.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/tile_flip_loader.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/effects/tile_reveal.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/frames/annotated_screenshot.rs` | 3 (overflow and color opacity) |
| `crates/chatcn/src/frames/app_window.rs` | 5 (keyed view data and key traits), 11 (public API docs and unused imports) |
| `crates/chatcn/src/frames/browser_frame.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/frames/device_stack.rs` | 3 (overflow and color opacity) |
| `crates/chatcn/src/frames/editor_window.rs` | 3 (overflow and color opacity) |
| `crates/chatcn/src/frames/exploded_screen.rs` | 3 (overflow and color opacity) |
| `crates/chatcn/src/frames/fold_frame.rs` | 3 (overflow and color opacity) |
| `crates/chatcn/src/frames/home_widgets.rs` | 5 (keyed view data and key traits) |
| `crates/chatcn/src/frames/issue_thread.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/frames/keyboard.rs` | 5 (keyed view data and key traits), 11 (public API docs and unused imports) |
| `crates/chatcn/src/frames/laptop_frame.rs` | 3 (overflow and color opacity) |
| `crates/chatcn/src/frames/meeting_grid.rs` | 3 (overflow and color opacity) |
| `crates/chatcn/src/frames/menubar_popover.rs` | 3 (overflow and color opacity) |
| `crates/chatcn/src/frames/paper_frame.rs` | 3 (overflow and color opacity) |
| `crates/chatcn/src/frames/phone_frame.rs` | 3 (overflow and color opacity), 11 (public API docs and unused imports) |
| `crates/chatcn/src/frames/phone_keyboard.rs` | 10 (component-owned timers) |
| `crates/chatcn/src/frames/plain_screen.rs` | 3 (overflow and color opacity), 11 (public API docs and unused imports) |
| `crates/chatcn/src/frames/search_page.rs` | 3 (overflow and color opacity) |
| `crates/chatcn/src/gallery/adapters/ag_ui.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/adapters/mod.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/audio/mod.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/blocks/agent_ops.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/blocks/ai_pricing.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/blocks/app_builder.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/blocks/chatbot.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/blocks/coding_agent.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/blocks/research_agent.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/effects/mod.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/image_studio/b38_samples.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/microinteractions/acting_tab_bar.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/microinteractions/cart_fly.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/microinteractions/cell_fill_wave.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/microinteractions/dither_upload.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/microinteractions/mod.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/templates/ai_product_site.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/templates/ai_saas_starter.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/templates/eval_platform_app.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/templates/image_studio_app.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/templates/knowledge_workspace_app.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/templates/mod.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/templates/observability_app.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/templates/tts_studio_app.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/templates/video_studio_app.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/templates/voice_agent_console.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/gallery/video/mod.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/background_remover.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/batch_stepper.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/camera_angle_gizmo.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/character_sheet.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/click_segment.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/collection_board.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/describe_image.rs` | 6 (untracked reads), 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/edit_history_strip.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/generation_feed.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/generation_lightbox.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/generation_metadata.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/generation_parts.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/image_export_dialog.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/image_model_picker.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/imagine_bar.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/inpaint_brush.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/layer_stack.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/mask_overlay.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/moderation_blur_gate.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/moodboard.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/node_canvas.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/outpaint_canvas.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/palette_extract.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/preference_pair.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/prompt_builder.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/prompt_history.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/provenance_badge.rs` | 4 (popover function path), 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/quad_grid_select.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/realtime_canvas.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/reference_tray.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/relight_sphere.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/remix_lineage.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/sketch_pad.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/studio_parts.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/text_in_image_edit.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/upscale_compare.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/image_studio/variation_actions.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/media/image_generation.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/media/image_loader.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/microinteractions/context_pour.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/microinteractions/length_drag.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/microinteractions/matrix_code.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/microinteractions/model_coin.rs` | 5 (keyed view data and key traits) |
| `crates/chatcn/src/microinteractions/password_decrypt.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/microinteractions/remember_flight.rs` | 5 (keyed view data and key traits) |
| `crates/chatcn/src/microinteractions/run_check.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/microinteractions/send_morph.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/microinteractions/share_fold.rs` | 12 (scenario mounting, field values, and accessibility assertions) |
| `crates/chatcn/src/microinteractions/suggestion_fly.rs` | 5 (keyed view data and key traits) |
| `crates/chatcn/src/microinteractions/swipe_reply.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/microinteractions/trace_outline.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/microinteractions/upload_resolve.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/microinteractions/wave_to_text.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/templates/ai_product_site.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/templates/ai_saas_starter.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/templates/credits.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/templates/eval_platform_app.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/templates/image_studio_app.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/templates/knowledge_workspace_app.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/templates/observability_app.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/templates/parts.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/templates/tts_studio_app.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/templates/video_studio_app.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/templates/voice_agent_console.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/asset_viewer_3d.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/audio_lanes.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/camera_motion_picker.rs` | 1 (callback results and pure derivation), 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/caption_editor.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/clip_timeline.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/duration_picker.rs` | 1 (callback results and pure derivation), 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/extend_clip.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/frame_scrubber.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/generation_queue.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/keyframe_strip.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/lipsync_panel.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/loop_card.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/motion_brush.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/motion_path.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/parts.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/reference_elements.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/render_filmstrip.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/shot_sequencer.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/shot_storyboard.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/timecode.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/video_compare.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/video_player_pro.rs` | 11 (public API docs and unused imports) |
| `crates/chatcn/src/video/video_prompt_bar.rs` | 1 (callback results and pure derivation), 11 (public API docs and unused imports) |
| `crates/chatcn/tests/it/blocks.rs` | 12 (scenario mounting, field values, and accessibility assertions) |
| `crates/chatcn/tests/it/frames.rs` | 12 (scenario mounting, field values, and accessibility assertions) |
| `crates/chatcn/tests/it/microinteractions_b50.rs` | 12 (scenario mounting, field values, and accessibility assertions) |
| `crates/chatcn/tests/it/microinteractions.rs` | 12 (scenario mounting, field values, and accessibility assertions) |
