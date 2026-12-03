#![cfg(test)]
use super::*;
#[test]
fn enum_mapping_keeps_wire_identity_and_rejects_unknown_browser_tools() {
    for tool in SdableTool::ALL {
        assert_eq!(ToolName::from(*tool).as_str(), tool.as_str());
    }
    for tool in crate::preview_browser::tools() {
        assert_eq!(
            ToolName::preview_browser(&tool.name).unwrap().as_str(),
            tool.name
        );
    }
    assert!(ToolName::preview_browser("browser_unknown").is_err());
    assert!(ToolName::preview_browser("sdable_new_tool").is_err());
}
