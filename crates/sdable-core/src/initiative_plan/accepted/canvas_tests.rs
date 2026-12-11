#![cfg(test)]
use super::*;

#[test]
fn canvas_save_rejects_a_concurrent_graph_change_and_replays_the_original_save() {
    let fixture = Fixture::new("initiative-canvas");
    let original = fixture.confirmed("canvas");
    let b = fixture.change("b", "B");
    let d = fixture.change("d", "D");
    let e = fixture.change("e", "E");
    let repository = fixture.repository();
    let initial = repository
        .update_initiative(InitiativeUpdate {
            basis: None,
            command_id: "initial",
            initiative_id: &original.initiative_id,
            title: &original.title,
            description: &original.description,
            members: &[
                accepted(b.as_str(), &[]),
                accepted(d.as_str(), &[b.as_str()]),
                accepted(e.as_str(), &[]),
            ],
        })
        .unwrap();
    let basis = InitiativeEditBasis {
        title: initial.title.clone(),
        description: initial.description.clone(),
        members: initial.members.clone(),
        member_stages: None,
    };
    let candidate = [
        accepted(d.as_str(), &[e.as_str()]),
        accepted(e.as_str(), &[]),
    ];
    let (source, check) = repository
        .resolve_check_candidate(&original.initiative_id, &candidate)
        .unwrap();
    assert_eq!(source, initial.source);
    assert_eq!(
        check
            .iter()
            .find(|member| member.member.key() == d.as_str())
            .unwrap()
            .depends_on,
        vec![e.as_str()]
    );
    assert_eq!(
        repository
            .read_initiative(&original.initiative_id)
            .unwrap()
            .members,
        initial.members
    );
    let save = |command_id, members| {
        repository.update_initiative(InitiativeUpdate {
            basis: Some(&basis),
            command_id,
            initiative_id: &original.initiative_id,
            title: &original.title,
            description: &original.description,
            members,
        })
    };
    let saved = save("save", &candidate).unwrap();
    assert_eq!(save("save", &candidate).unwrap(), saved);
    let error = save("competing-save", &initial.members).unwrap_err();
    assert!(format!("{error}").contains("changed after editing began"));
    assert_eq!(
        repository
            .read_initiative(&original.initiative_id)
            .unwrap()
            .members,
        saved.members
    );
    let cards = AuthorityRepository::open_project(&fixture.database, &fixture.project)
        .unwrap()
        .read_change_cards(&fixture.project, &[b, d, e])
        .unwrap();
    assert!(cards.items[0].initiative.is_none());
    let first = serde_json::to_value(&cards.items[1]).unwrap();
    let second = serde_json::to_value(&cards.items[2]).unwrap();
    assert_eq!(first["initiative"], second["initiative"]);
    assert_eq!(first["initiative"]["number"], original.creation_sequence);
}
