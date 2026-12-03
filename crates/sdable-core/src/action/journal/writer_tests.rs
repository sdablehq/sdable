#![cfg(test)]
use super::*;

#[test]
fn journal_prune_and_read_respect_another_writer_lease() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("actions.jsonl");
    fs::write(&path, b"").unwrap();
    let owner = WriterLease::try_acquire(&path).unwrap();
    let journal = ActionJournal::new(path.clone());
    let change = ChangeId::from("change:fixture".to_string());
    assert!(journal.prune_change(&change, &BTreeSet::new()).is_err());
    assert!(ActionJournal::read(&path).is_err());
    drop(owner);
    journal.prune_change(&change, &BTreeSet::new()).unwrap();
    assert!(ActionJournal::read(&path).unwrap().is_empty());
}

#[test]
fn journal_io_and_decode_failures_retain_causes_without_changing_records() {
    use crate::error::ErrorScope;
    let folder = tempfile::tempdir().unwrap();
    let parent_file = folder.path().join("file");
    fs::write(&parent_file, b"kept").unwrap();
    let error = ActionJournal::new(parent_file.join("actions.jsonl"))
        .append(&crate::action::test_support::sample_execution())
        .unwrap_err();
    assert!(error.find_source::<std::io::Error>().is_some());
    assert_eq!(fs::read(&parent_file).unwrap(), b"kept");

    let path = folder.path().join("actions.jsonl");
    fs::write(&path, b"{broken\n").unwrap();
    let error = ActionJournal::read(&path).unwrap_err();
    assert!(error.find_source::<serde_json::Error>().is_some());
    let projected = ErrorScope::named("projectPreparation").capture(error);
    let data = projected.diagnostic_data();
    assert!(
        data["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| source["message"] == "invalid action journal line 1")
    );
    assert_eq!(fs::read(&path).unwrap(), b"{broken\n");

    fs::write(&path, b"").unwrap();
    let execution = crate::action::test_support::sample_execution();
    ActionJournal::new(path.clone()).append(&execution).unwrap();
    assert_eq!(
        ActionJournal::read(&path).unwrap(),
        vec![ActionJournalRecord::from(&execution)]
    );
}
