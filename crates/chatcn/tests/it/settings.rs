//! Scenarios for the settings surfaces.
use crate::support::{click, mount, texts};
use chatcn::settings::*;

fn visible(s: &gui::Scenario, words: &str) {
    assert!(texts(s).iter().any(|line| line.contains(words)), "missing {words:?}");
}

#[test]
fn settings_panel_shows_active_pane() {
    let s = mount(|| {
        settings_panel(SettingsPanelProps::default().sections(vec![
                SettingsPane::default()
                    .value("general".into())
                    .title("General".into())
                    .groups(vec![SettingsGroup::default().title("Chat".into()).rows(
                        vec![SettingsRow::default().label("Send with Enter".into()).checked(Some(true))],
                    )]),
            ]))
    });
    visible(&s, "Send with Enter");
}

#[test]
fn memory_chip_reveals_saved_text() {
    let mut s = mount(|| {
        memory_chip(
            MemoryChipProps::default()
                .memories(vec![
                    MemoryChipEntry::default()
                        .id("editor".into())
                        .text("Prefers Vim key bindings.".into()),
                ])
                .on_undo(|| {}),
        )
    });
    click(&mut s, "memory-chip-view");
    visible(&s, "Prefers Vim key bindings.");
}

#[test]
fn memory_manager_offers_undo_after_delete() {
    let mut s = mount(|| {
        memory_manager(
            MemoryManagerProps::default()
                .memories(vec![
                    Memory::default()
                        .id("m1".into())
                        .text("Prefers concise meeting notes.".into()),
                ])
                .on_delete(|_| {}),
        )
    });
    click(&mut s, "memory-manager-delete");
    visible(&s, "Memory deleted");
}

#[test]
fn temporary_chat_toggles_with_a_press() {
    let mut s = mount(|| temporary_chat(TemporaryChatProps::default().variant(TemporaryChatToggleVariant::Label)));
    click(&mut s, "temporary-chat-toggle");
    visible(&s, "Temporary chat");
}

#[test]
fn custom_instructions_marks_suggestion_as_unsaved() {
    let mut s = mount(|| {
        custom_instructions(
            CustomInstructionsProps::default()
                .suggestions(vec!["Lead with the answer.".into()])
                .on_save(|_| {}),
        )
    });
    click(&mut s, "custom-instructions-suggestion");
    visible(&s, "Unsaved changes");
}

#[test]
fn connectors_shows_connected_account() {
    let s = mount(|| {
        connectors(ConnectorsProps::default().connectors(vec![
                Connector::default()
                    .id("files".into())
                    .name("Project files".into())
                    .status(ConnectorStatus::Connected)
                    .account(Some("Workspace account".into())),
            ]))
    });
    visible(&s, "Workspace account");
}

#[test]
fn knowledge_base_shows_ready_token_count() {
    let s = mount(|| {
        knowledge_base(KnowledgeBaseProps::default().files(vec![
                KnowledgeFile::default()
                    .id("f1".into())
                    .name("Roadmap.md".into())
                    .status(KnowledgeFileStatus::Ready)
                    .tokens(Some(1200)),
            ]))
    });
    visible(&s, "Ready · 1200 tokens");
}

#[test]
fn knowledge_base_checks_file_metadata_before_adding() {
    let mut s = mount(|| {
        knowledge_base(
            KnowledgeBaseProps::default()
                .accept(vec![".md".into()])
                .max_size(Some(50))
                .on_pick(|reply| {
                    reply.call(vec![
                        KnowledgeUpload::new("notes.MD", 10),
                        KnowledgeUpload::new("large.md", 51),
                        KnowledgeUpload::new("image.png", 10),
                    ]);
                })
                .on_add(|paths| assert_eq!(paths, ["notes.MD"])),
        )
    });
    click(&mut s, "knowledge-base-add");
    visible(&s, "Files refused: large.md, image.png");
}

#[test]
fn usage_meter_warns_before_reaching_limit() {
    let s = mount(|| {
        usage_meter(UsageMeterProps::default().plan("Team".into()).items(vec![
                UsageMeterItem::default()
                    .label("Messages".into())
                    .used(48.0)
                    .limit(50.0)
                    .unit(Some("messages".into())),
            ]))
    });
    visible(&s, "Near limit");
}

#[test]
fn rate_limit_banner_names_reached_model() {
    let s = mount(|| {
        rate_limit_banner(
            RateLimitBannerProps::default()
                .state(RateLimitState::Reached)
                .model(Some("Atlas".into()))
                .fallback_model(Some("Atlas Mini".into()))
                .on_switch_model(|| {}),
        )
    });
    visible(&s, "Atlas limit reached");
}

#[test]
fn cost_display_opens_token_breakdown() {
    let mut s = mount(|| {
        cost_display(CostDisplayProps::default().breakdown(
            vec![CostLine::default().key("input".into()).label("Input".into()).cost(0.042).tokens(Some(8420))],
        ))
    });
    click(&mut s, "cost-display-details");
    visible(&s, "Cost breakdown");
}

#[test]
fn model_status_shows_degraded_model() {
    let s = mount(|| {
        model_status(
            ModelStatusProps::default()
                .status(ModelHealth::Degraded)
                .model("Atlas".into())
                .message(Some("Responses may take longer.".into())),
        )
    });
    visible(&s, "Atlas · Degraded");
}

#[test]
fn share_dialog_opens_snapshot() {
    let mut s = mount(|| {
        share_dialog(
            ShareDialogProps::default()
                .chat_title("Project planning".into())
                .message_count(Some(4))
                .on_create_link(|_| {}),
        )
    });
    click(&mut s, "share-dialog-trigger");
    visible(&s, "Snapshot · 4 messages");
}

#[test]
fn safety_notice_reveals_sensitive_text() {
    let mut s = mount(|| {
        safety_notice(
            SafetyNoticeProps::default()
                .kind(SafetyNoticeKind::Sensitive)
                .title("Sensitive content".into())
                .content("The archived note is visible.".into()),
        )
    });
    click(&mut s, "safety-notice-reveal");
    visible(&s, "The archived note is visible.");
}

#[test]
fn tool_memory_labels_save_tool() {
    let s = mount(|| tool_memory(ToolMemoryProps::default().memory("Prefers a concise summary.".into())));
    visible(&s, "Save memory");
}

#[test]
fn agent_permissions_matrix_cycles_ask_to_deny() {
    let mut s = mount(|| {
        agent_permissions_matrix(
            AgentPermissionsMatrixProps::default()
                .tools(vec![MatrixTool::default().id("read".into()).name("Read files".into())])
                .columns(vec![
                    MatrixColumn::default().id("agent".into()).label("Researcher".into()),
                ])
                .on_save(|_| {}),
        )
    });
    click(&mut s, "agent-permissions-matrix-cell");
    visible(&s, "Deny");
}

#[test]
fn api_keys_opens_create_form() {
    let mut s = mount(|| {
        api_keys(
            ApiKeysProps::default()
                .keys(vec![
                    ApiKeyRecord::default()
                        .id("k1".into())
                        .name("Development".into())
                        .last_four("1234".into()),
                ])
                .on_create(|_| {}),
        )
    });
    click(&mut s, "api-keys-create");
    visible(&s, "Create key");
}

#[test]
fn key_reveal_once_confirms_uncopied_close() {
    let mut s = mount(|| {
        key_reveal_once(
            KeyRevealOnceProps::default()
                .name("Local development".into())
                .secret("example-only".into())
                .env_name(Some("DEMO_KEY".into())),
        )
    });
    click(&mut s, "key-reveal-once-done");
    visible(&s, "Close without copying the key?");
}

#[test]
fn billing_overview_announces_payment_failure() {
    let s = mount(|| {
        billing_overview(
            BillingOverviewProps::default().plan(
                BillingPlan::default()
                    .name("Team".into())
                    .price("$30".into())
                    .per("per seat".into())
                    .status(BillingPlanStatus::PastDue),
            ),
        )
    });
    visible(&s, "Payment past due");
}

#[test]
fn invoice_table_keeps_past_due_invoice_when_filtered() {
    let mut s = mount(|| {
        invoice_table(InvoiceTableProps::default().invoices(vec![
                Invoice::default()
                    .id("i1".into())
                    .number("INV-001".into())
                    .date("2026-12-01".into())
                    .amount(30.0)
                    .status(InvoiceStatus::PastDue),
            ]))
    });
    click(&mut s, "invoice-table-filter");
    visible(&s, "Past due");
}

#[test]
fn usage_breakdown_drills_into_model() {
    let mut s = mount(|| {
        usage_breakdown(UsageBreakdownProps::default().now(Some("2026-12-07".into())).records(
            vec![UsageRecord::default().day("2026-12-07".into()).member("Sam".into()).model("Atlas".into()).cost(16.0)],
        ))
    });
    click(&mut s, "usage-breakdown-row");
    visible(&s, "Atlas");
}

#[test]
fn seat_manager_shows_seat_count() {
    let s = mount(|| {
        seat_manager(SeatManagerProps::default().seats(3).members(
            vec![SeatMember::default().id("m1".into()).email("sam@example.test".into()).role("Member".into())],
        ))
    });
    visible(&s, "1 / 3 seats");
}

#[test]
fn spend_limits_warns_when_caps_exceed_budget() {
    let s =
        mount(|| {
            spend_limits(SpendLimitsProps::default().budget(Some(100.0)).limits(
                vec![SpendLimit::default().id("teal".into()).name("Teal".into()).spent(112.0).cap(Some(120.0))],
            ))
        });
    visible(&s, "Limits add up");
}

#[test]
fn model_policy_shows_provider_terms() {
    let s = mount(|| {
        model_policy(
            ModelPolicyProps::default()
                .providers(vec![
                    PolicyProvider::default()
                        .id("local".into())
                        .name("Local provider".into())
                        .retention(Some("Zero data retention".into())),
                ])
                .models(vec![chatcn::composer::ModelOption::new("atlas", "Atlas", "local")]),
        )
    });
    visible(&s, "Zero data retention");
}

#[test]
fn default_models_flags_blocked_default() {
    let s = mount(|| {
        default_models(
            DefaultModelsProps::default()
                .tasks(vec![
                    ModelTask::default()
                        .id("chat".into())
                        .label("Chat".into())
                        .description("New conversations".into()),
                ])
                .models(vec![chatcn::composer::ModelOption::new("atlas", "Atlas", "local")])
                .allowed(Some(Vec::new()))
                .value(std::collections::BTreeMap::from([("chat".into(), "atlas".into())])),
        )
    });
    visible(&s, "Choose another default");
}

#[test]
fn audit_log_expands_changes() {
    let mut s = mount(|| {
        audit_log(AuditLogProps::default().events(vec![
                AuditEvent::default()
                    .id("e1".into())
                    .at("2026-12-07".into())
                    .actor(AuditActor::default().name("Sam".into()))
                    .summary("changed a model default".into())
                    .changes(vec![
                        AuditChange::default()
                            .field("Chat default".into())
                            .from("Atlas".into())
                            .to("Atlas Mini".into()),
                    ]),
            ]))
    });
    click(&mut s, "audit-log-event");
    visible(&s, "Chat default");
}

#[test]
fn status_page_reports_degraded_component() {
    let s = mount(|| {
        status_page(StatusPageProps::default().components(vec![
                StatusComponent::default()
                    .id("api".into())
                    .name("API".into())
                    .status(chatcn::settings::ModelHealth::Degraded),
            ]))
    });
    visible(&s, "Some systems need attention");
}
