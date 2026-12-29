use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PointsReply {
    pub points: Vec<PointRecord>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PointRecord {
    pub body: String,
    pub sources: Vec<Citation>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Citation {
    pub message_id: usize,
    pub quote: String,
}

impl StructuredReply for PointsReply {
    fn schema() -> Value {
        let source = json!({
            "type":"object","additionalProperties":false,
            "required":["messageId","quote"],
            "properties":{"messageId":{"type":"integer"},"quote":{"type":"string"}}
        });
        let point = json!({
            "type":"object","additionalProperties":false,"required":["body","sources"],
            "properties":{"body":{"type":"string"},"sources":{"type":"array","items":source}}
        });
        json!({
            "type":"object","additionalProperties":false,"required":["points"],
            "properties":{"points":{"type":"array","items":point}}
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TopicReply {
    #[serde(deserialize_with = "serde::Deserialize::deserialize")]
    pub action: Option<Group>,
}

#[derive(Deserialize)]
#[serde(untagged, rename_all_fields = "camelCase", deny_unknown_fields)]
pub(super) enum Group {
    Topic {
        title: String,
        summary: String,
        members: Vec<usize>,
    },
    Membership {
        topic_id: usize,
        members: Vec<usize>,
    },
}

impl StructuredReply for TopicReply {
    fn schema() -> Value {
        let members = json!({"type":"array","items":{"type":"integer"}});
        json!({
            "type":"object","additionalProperties":false,"required":["action"],
            "properties":{"action":{"anyOf":[
                {"type":"null"},
                {"type":"object","additionalProperties":false,
                 "required":["title","summary","members"],
                 "properties":{"title":{"type":"string"},"summary":{"type":"string"},"members":members}},
                {"type":"object","additionalProperties":false,
                 "required":["topicId","members"],
                 "properties":{"topicId":{"type":"integer"},"members":members}}
            ]}}
        })
    }
}
