use super::*;
use sdable_core::session::IdeaSource;
use std::collections::BTreeSet;

pub(super) fn history(batch: &mut Value, library: &Value) {
    let input = capture_input(batch);
    let mut remaining = 128_000usize
        .saturating_sub(input.to_string().len())
        .min(32_000);
    let mut recent = Vec::new();
    for point in library["points"].as_array().into_iter().flatten().take(128) {
        let cost = point["body"].to_string().len() + 100;
        if cost > remaining {
            break;
        }
        remaining -= cost;
        recent.push(point);
    }
    recent.sort_by_key(|p| {
        (
            p["position"].as_i64(),
            p["offset"].as_i64(),
            p["sequence"].as_i64(),
        )
    });
    let ids: Vec<_> = recent.iter().map(|p| p["id"].clone()).collect();
    let rows: Vec<_> = recent
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let speaker = p["sources"]
                .get(0)
                .map(|s| s["speaker"].as_str().unwrap_or("user"))
                .unwrap_or("user");
            let parent = ids.iter().position(|id| id == &p["parent"]).map(|j| j + 1);
            json!({"ref":i+1,"body":p["body"],"speaker":speaker,"after":parent})
        })
        .collect();
    batch["previous"] = json!(rows);
    batch["anchors"] = json!(ids);
}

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
    json!({"messages":messages,"background":batch["background"],"previous":batch.get("previous").cloned().unwrap_or_else(||json!([]))})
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
    fn convert(
        records: Vec<replies::PointRecord>,
        batch: &Value,
        source: &impl Fn(replies::Citation) -> Option<IdeaSource>,
        remaining: &mut usize,
        root: bool,
    ) -> Result<Vec<IdeaDraft>, ErrorInput> {
        *remaining = remaining
            .checked_sub(records.len())
            .ok_or("Observe returned too many points")?;
        records
            .into_iter()
            .map(|point| {
                if !(1..=8).contains(&point.sources.len()) {
                    return Err("Observe returned an invalid source count".into());
                }
                let speaker = |s: &replies::Citation| {
                    &batch["messages"][s.message_id.saturating_sub(1)]["speaker"]
                };
                if point
                    .sources
                    .iter()
                    .any(|s| speaker(s) != speaker(&point.sources[0]))
                {
                    return Err("Observe mixed speakers in one point".into());
                }
                let sources = point
                    .sources
                    .into_iter()
                    .map(source)
                    .collect::<Option<Vec<_>>>()
                    .ok_or("Observe returned an unverified source")?;
                let parent = point
                    .after
                    .filter(|_| root)
                    .and_then(|n| batch["anchors"].get(n.checked_sub(1)?)?.as_str())
                    .map(str::to_owned);
                let children = convert(point.children, batch, source, remaining, false)?;
                let draft = IdeaDraft {
                    body: point.body,
                    sources,
                    topics: vec![],
                    related: vec![],
                    parent,
                    children,
                };
                draft.validated_body().map_err(ErrorInput::source)?;
                Ok(draft)
            })
            .collect()
    }
    convert(reply.points, batch, &source, &mut 64, true)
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
