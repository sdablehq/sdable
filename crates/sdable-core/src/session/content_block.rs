use serde::{Deserialize, Serialize};

use super::tool_data::SessionToolContent;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SessionContentBlock {
    Image {
        source: String,
    },
    Audio,
    ResourceLink {
        name: String,
        uri: String,
    },
    Resource {
        uri: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mime_type: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        image: Option<String>,
    },
}

impl From<SessionContentBlock> for SessionToolContent {
    fn from(block: SessionContentBlock) -> Self {
        match block {
            SessionContentBlock::Image { source } => Self::Image { source },
            SessionContentBlock::Audio => Self::Audio,
            SessionContentBlock::ResourceLink { name, uri } => Self::ResourceLink { name, uri },
            SessionContentBlock::Resource {
                uri,
                mime_type,
                text,
                image,
            } => Self::Resource {
                uri,
                mime_type,
                text,
                image,
            },
        }
    }
}
