#![cfg(test)]
use super::super::tests::stream_part;
use super::*;

#[test]
fn every_page_retains_the_complete_same_generation_anchor_basis() {
    let cache = HistoryCache::default();
    for index in 0..5 {
        cache
            .set_final_assistant(
                "session",
                &format!("assistant:{index}"),
                "body".into(),
                vec![stream_part(0, "tool result")],
            )
            .unwrap();
    }
    let (latest, source) = cache.page_with_messages("session", None, 2).unwrap();
    assert_eq!(latest.messages.len(), 2);
    assert_eq!(source.len(), 5);
    assert_eq!(source[0].event_id, "assistant:0");
    let (earlier, same_source) = cache
        .page_with_messages("session", latest.before_cursor.as_deref(), 2)
        .unwrap();
    assert_eq!(
        earlier.history_snapshot_generation,
        latest.history_snapshot_generation
    );
    assert_eq!(source, same_source);
    assert_eq!(
        cache.page("session", None, 2).unwrap().messages,
        latest.messages
    );
    assert!(cache.page_with_messages("session", Some("0:3"), 2).is_err());
}
