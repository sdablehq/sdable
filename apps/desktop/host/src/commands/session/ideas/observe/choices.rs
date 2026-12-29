use super::*;
use sdable_core::session::IdeaSource;
use std::collections::BTreeSet;

// Short numbers are local to a single request. Never look them up against a
// refreshed library, or a change in ordering could silently retarget a write.
pub(super) fn capture_input(batch: &Value) -> Value {
    let messages: Vec<_> = batch["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, m)| json!({"messageId":i+1,"speaker":m["speaker"],"text":m["text"]}))
        .collect();
    json!({"messages":messages,"background":batch["background"]})
}

pub(super) fn extract(
    reply: PointsReply,
    batch: &Value,
    events: &Events,
) -> Result<Vec<IdeaDraft>, ErrorInput> {
    let source = |s: replies::Citation| -> Option<IdeaSource> {
        let msg = batch["messages"]
            .as_array()?
            .get(s.message_id.checked_sub(1)?)?;
        let event = msg["event"].as_str()?;
        let revision = msg["revision"].as_i64()?;
        if !events.iter().any(|(id, r)| id == event && *r == revision)
            || s.quote.trim().is_empty()
            || !msg["text"].as_str()?.contains(&s.quote)
        {
            return None;
        }
        Some(IdeaSource {
            event: event.to_owned(),
            revision,
            quote: s.quote,
        })
    };
    if reply.points.len() > 64 {
        return Err("Observe returned too many points".into());
    }
    reply
        .points
        .into_iter()
        .map(|point| {
            if !(1..=8).contains(&point.sources.len()) {
                return Err("Observe returned an invalid source count".into());
            }
            let sources = point
                .sources
                .into_iter()
                .map(source)
                .collect::<Option<Vec<_>>>()
                .ok_or("Observe returned an unverified source")?;
            Ok(IdeaDraft {
                body: point.body,
                sources,
                topics: vec![],
                related: vec![],
            })
        })
        .collect()
}

pub(super) struct Candidates<'a> {
    pub input: Value,
    points: Vec<&'a str>,
    topics: Vec<&'a str>,
}

impl<'a> Candidates<'a> {
    pub fn new(data: &'a Value) -> Option<Self> {
        let discrete: BTreeSet<_> = data["discrete"]
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let mut points = Vec::new();
        let mut topics = Vec::new();
        let mut point_ids = Vec::new();
        let mut topic_ids = Vec::new();
        let mut bytes = 0;
        for p in data["points"].as_array()? {
            let id = p["id"].as_str()?;
            if !discrete.contains(id) {
                continue;
            }
            let item = json!({"pointId":points.len()+1,"body":p["body"]});
            bytes += item.to_string().len() + 1;
            if bytes > 76_000 {
                break;
            }
            point_ids.push(id);
            points.push(item);
        }
        if points.is_empty() {
            return None;
        }
        // Use disjoint ranges so a point number cannot also identify a topic.
        let mut bytes = 0;
        for t in data["topics"].as_array()? {
            let item = json!({"topicId":points.len()+topics.len()+1,"title":t["title"],"summary":t["summary"]});
            bytes += item.to_string().len() + 1;
            if bytes > 50_000 {
                break;
            }
            topic_ids.push(t["id"].as_str()?);
            topics.push(item);
        }
        Some(Self {
            input: json!({"points":points,"topics":topics}),
            points: point_ids,
            topics: topic_ids,
        })
    }

    pub fn resolve(&self, answer: TopicReply) -> Option<IdeaAction> {
        let members = |ids: Vec<usize>| -> Option<Vec<String>> {
            if !(1..=128).contains(&ids.len()) {
                return None;
            }
            let mut seen = BTreeSet::new();
            ids.into_iter()
                .filter(|id| seen.insert(*id))
                .map(|id| Some((*self.points.get(id.checked_sub(1)?)?).to_owned()))
                .collect()
        };
        Some(match answer.action? {
            Group::Topic {
                title,
                summary,
                members: ids,
            } => {
                if self.input["topics"]
                    .as_array()?
                    .iter()
                    .any(|t| t["title"] == title.trim())
                {
                    return None;
                }
                IdeaAction::Topic {
                    title,
                    summary,
                    members: members(ids)?,
                }
            }
            Group::Membership {
                topic_id,
                members: ids,
            } => {
                let idx = topic_id.checked_sub(self.points.len() + 1)?;
                IdeaAction::Membership {
                    topic: self.topics.get(idx)?.to_string(),
                    members: members(ids)?,
                    linked: true,
                }
            }
        })
    }
}
