use super::tool_contract::SdableTool;
use sdable_core::error::ErrorInput;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ToolName(String);

impl From<SdableTool> for ToolName {
    fn from(tool: SdableTool) -> Self {
        Self(tool.as_str().into())
    }
}
impl ToolName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
    pub(crate) fn preview_browser(name: &str) -> Result<Self, ErrorInput> {
        if !name.starts_with("browser_")
            || !crate::preview_browser::tools()
                .iter()
                .any(|tool| tool.name == name)
        {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Unregistered Preview browser tool: {name}"
            )));
        }
        Ok(Self(name.into()))
    }
    pub(crate) fn preview_native(name: &str) -> Result<Self, ErrorInput> {
        if !crate::native_preview::capabilities::tools()
            .iter()
            .any(|tool| tool.name == name)
        {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Unregistered Preview native tool: {name}"
            )));
        }
        Ok(Self(name.into()))
    }
    #[cfg(test)]
    pub(crate) fn test(name: impl Into<String>) -> Self {
        Self(name.into())
    }
}
impl std::fmt::Display for ToolName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests;
