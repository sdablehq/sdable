#![cfg(test)]
use super::*;
use crate::commands::candidate_gate::read_tests::Fixture;

#[test]
fn accept_reader_returns_complete_committed_facts_while_writers_wait() {
    let fixture = Fixture::new();
    let controller = fixture.controller.clone();
    let project = fixture.project.clone();
    let change = fixture.change.clone();
    let observed = fixture.while_writers_wait(move || {
        read_authority(&controller, &project, |authority| {
            authority
                .with_read_snapshot(|reader| {
                    let record = reader.change(&project, &change)?;
                    let (_, work) = reader.read_change_fixture(&project, &change)?;
                    drop(work);
                    Ok((record.title, record.description))
                })
                .map_err(ErrorInput::from)
        })
        .unwrap()
    });
    assert_eq!(observed, ("Before".into(), "Before description".into()));
    assert_eq!(
        read_authority(&fixture.controller, &fixture.project, |reader| {
            reader
                .change(&fixture.project, &fixture.change)
                .map_err(ErrorInput::from)
        })
        .unwrap()
        .title,
        "After"
    );
    let handle = fixture
        .controller
        .authority
        .reader(&fixture.project)
        .unwrap();
    let (_, permit) = fixture
        .controller
        .authority
        .write_owned_admitted(&fixture.project, |_| Ok(()))
        .unwrap();
    permit.set_phase_for_test("Quiescing");
    assert!(read_authority(&fixture.controller, &fixture.project, |_| Ok(())).is_err());
    assert!(handle.lock_continuation(&permit).is_ok());
    permit.revoke();
    assert!(handle.lock_continuation(&permit).is_err());
    handle.close();
    assert!(read_authority(&fixture.controller, &fixture.project, |_| Ok(())).is_err());
}
