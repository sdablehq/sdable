macro_rules! sdable_tools {
    ($($variant:ident => $name:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum SdableTool { $($variant),+ }
        impl SdableTool {
            pub const ALL: &[Self] = &[$(Self::$variant),+];
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $name),+ }
            }
        }
        impl std::fmt::Display for SdableTool {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

sdable_tools! {
    ListCapabilities => "sdable_list_capabilities",
    SetWorkRelation => "sdable_set_work_relation",
    ReadExploration => "sdable_read_exploration",
    ExperimentStart => "sdable_experiment_start",
    ExperimentUpdate => "sdable_experiment_update",
    ArtifactExtract => "sdable_artifact_extract",
    ExperimentFinish => "sdable_experiment_finish",
    CreateWorkspace => "sdable_create_workspace",
    ReadWorkspace => "sdable_read_workspace",
    ReadIdeas => "sdable_read_ideas",
    CapturePoints => "sdable_capture_points",
    OrganizeIdeas => "sdable_organize_ideas",
    RecordInsight => "sdable_record_insight",
    CreateSpace => "sdable_create_space",
    ContinueSpace => "sdable_continue_space",
    ConsultProfile => "sdable_consult_profile",
    AnswerConsultation => "sdable_answer_consultation",
    OpenSpace => "sdable_open_space",
    RequestUserInput => "sdable_request_user_input",
    ReadContextBatch => "sdable_read_context_batch",
    ReadContext => "sdable_read_context",
    CreateDefinitionPlan => "sdable_create_definition_plan",
    EditDefinitionPlan => "sdable_edit_definition_plan",
    ListDefinitionPlans => "sdable_list_definition_plans",
    CreateInitiativePlan => "sdable_create_initiative_plan",
    LinkInitiativePlanMember => "sdable_link_initiative_plan_member",
    SubmitInitiativePlan => "sdable_submit_initiative_plan",
    GetOpenspecDefinitionInstructions => "sdable_get_openspec_definition_instructions",
    CreateChange => "sdable_create_change",
    CreatePrinciple => "sdable_create_principle",
    ListProjectServices => "sdable_list_project_services",
    CreateProjectService => "sdable_create_project_service",
    UpdateProjectService => "sdable_update_project_service",
    DeleteProjectService => "sdable_delete_project_service",
    ConnectProjectServiceDependency => "sdable_connect_project_service_dependency",
    DisconnectProjectServiceDependency => "sdable_disconnect_project_service_dependency",
    ReadAgentSettings => "sdable_read_agent_settings",
    UpdateAgentIntents => "sdable_update_agent_intents",
    ReadPrinciples => "sdable_read_principles",
    UpdatePrinciple => "sdable_update_principle",
    DeletePrinciple => "sdable_delete_principle",
    ReadGuides => "sdable_read_guides",
    CreateGuide => "sdable_create_guide",
    UpdateGuide => "sdable_update_guide",
    DeleteGuide => "sdable_delete_guide",
    RecordGuide => "sdable_record_guide",
    PreviewComputer => "sdable_preview_computer",
    PreviewCapture => "sdable_preview_capture",
    PrepareTerminalCapture => "sdable_prepare_terminal_capture",
    SubmitEvidence => "sdable_submit_evidence",
    SubmitEvidenceReview => "sdable_submit_evidence_review",
    BindEvidence => "sdable_bind_evidence",
    VerifyCandidate => "sdable_verify_candidate",
    ReadReadyReceipt => "sdable_read_ready_receipt",
    SubmitReadyRequest => "sdable_submit_ready_request",
    ReportBlocker => "sdable_report_blocker",
    ReadPreviewRuntime => "sdable_read_preview_runtime",
    StartPreviewRuntime => "sdable_start_preview_runtime",
    StopPreviewRuntime => "sdable_stop_preview_runtime",
    ReadPreviewServices => "sdable_read_preview_services",
    ConnectPreview => "sdable_connect_preview",
    DisconnectPreview => "sdable_disconnect_preview",
    GetWorkspaceEnvironment => "sdable_get_workspace_environment",
    SetWorkspaceTargets => "sdable_set_workspace_targets",
    ProposeDefinitionRevision => "sdable_propose_definition_revision",
    RequestForm => "sdable_request_form",
    RequestUrl => "sdable_request_url",
    CreateSubagent => "sdable_create_subagent",
    ListSubagents => "sdable_list_subagents",
    MessageSubagent => "sdable_message_subagent",
    FollowupSubagent => "sdable_followup_subagent",
    WaitSubagents => "sdable_wait_subagents",
    StopSubagent => "sdable_stop_subagent",
    MessageParent => "sdable_message_parent",
}

#[allow(dead_code)]
pub fn typescript() -> String {
    let mut result = String::from("export const sdableToolNames = [\n");
    let mut names = std::collections::BTreeSet::new();
    for tool in SdableTool::ALL {
        assert!(
            names.insert(tool.as_str()),
            "Duplicate Sdable tool identity"
        );
        result.push_str(&format!("  {:?},\n", tool.as_str()));
    }
    result
        .push_str("] as const;\nexport type SdableToolName = (typeof sdableToolNames)[number];\n");
    result
}
