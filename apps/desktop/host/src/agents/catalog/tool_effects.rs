use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ToolEffects {
    #[serde(rename = "readOnlyHint")]
    read_only: bool,
    #[serde(rename = "destructiveHint", skip_serializing_if = "Option::is_none")]
    destructive: Option<bool>,
    #[serde(rename = "idempotentHint", skip_serializing_if = "Option::is_none")]
    idempotent: Option<bool>,
    #[serde(rename = "openWorldHint", skip_serializing_if = "Option::is_none")]
    open_world: Option<bool>,
}

impl ToolEffects {
    pub const fn new(
        read_only: bool,
        destructive: Option<bool>,
        idempotent: Option<bool>,
        open_world: Option<bool>,
    ) -> Self {
        Self {
            read_only,
            destructive: if read_only { Some(false) } else { destructive },
            idempotent: if read_only { Some(true) } else { idempotent },
            open_world,
        }
    }

    pub const fn unknown() -> Self {
        Self::new(false, None, None, None)
    }

    pub const fn read_only(open_world: Option<bool>) -> Self {
        Self::new(true, Some(false), Some(true), open_world)
    }

    pub const fn is_read_only(self) -> bool {
        self.read_only
    }

    pub fn annotations(self) -> Value {
        serde_json::to_value(self).expect("ToolEffects contains only booleans")
    }
}

impl Default for ToolEffects {
    fn default() -> Self {
        Self::unknown()
    }
}

#[cfg(test)]
mod tests;
