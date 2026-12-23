pub use preview_integration_protocol::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_core_path_exchanges_v1_messages_with_the_integration_protocol() {
        let request = PreviewIntegrationRequest {
            protocol_version: PREVIEW_INTEGRATION_PROTOCOL_VERSION,
            project_root: "/example".into(),
            working_directory: "ui".into(),
        };
        let wire = serde_json::to_vec(&request).unwrap();
        let decoded: preview_integration_protocol::PreviewIntegrationRequest =
            serde_json::from_slice(&wire).unwrap();
        assert_eq!(decoded.working_directory, "ui");
        let response = preview_integration_protocol::PreviewIntegrationResponse {
            protocol_version: decoded.protocol_version,
            plan: PreviewIntegrationPlan {
                status: "ready".into(),
                revision: "r1".into(),
                additions: Vec::new(),
                changes: Vec::new(),
                reason: None,
            },
            mutations: Vec::new(),
        };
        let wire = serde_json::to_vec(&response).unwrap();
        let decoded: PreviewIntegrationResponse = serde_json::from_slice(&wire).unwrap();
        assert_eq!(decoded.protocol_version, 1);
        assert_eq!(decoded.plan.revision, "r1");
    }
}
