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

#[test]
fn empty_initiatives_reopens_the_101st_after_last_member_removal_and_reinclusion() {
    let fixture = Fixture::new("empty-101");
    let first_hundred: Vec<_> = (1..=100)
        .map(|index| fixture.confirmed(&format!("empty-{index}")).initiative_id)
        .collect();
    let last = fixture.confirmed("last");
    let hidden = fixture.confirmed("outside-board-window");
    let change = fixture.change("member", "Member Change");
    let other = fixture.change("other", "Filtered Change");
    let update = |command, initiative: &Initiative, members: &[InitiativeMember]| {
        fixture
            .repository()
            .update_initiative(InitiativeUpdate {
                basis: None,
                command_id: command,
                initiative_id: &initiative.initiative_id,
                title: &initiative.title,
                description: &initiative.description,
                members,
            })
            .unwrap();
    };
    update("hidden", &hidden, &[accepted(other.as_str(), &[])]);
    let member = accepted(change.as_str(), &[]);
    update("attach", &last, std::slice::from_ref(&member));
    let before = fixture.repository().empty_initiatives().unwrap();
    assert_eq!(
        before
            .iter()
            .map(|item| &item.initiative_id)
            .collect::<Vec<_>>(),
        first_hundred.iter().collect::<Vec<_>>()
    );
    let read_card = || {
        let batch = AuthorityRepository::open_project(&fixture.database, &fixture.project)
            .unwrap()
            .read_change_cards(&fixture.project, std::slice::from_ref(&change))
            .unwrap();
        assert_eq!(batch.items.len(), 1);
        assert_eq!(batch.items[0].change.stage, Stage::Draft);
        serde_json::to_value(&batch.items[0].initiative).unwrap()
    };
    let original = read_card();
    assert_eq!(original["initiativeId"], last.initiative_id);
    assert_eq!(original["number"], last.creation_sequence);
    update("detach", &last, &[]);
    let reopened = fixture.repository().empty_initiatives().unwrap();
    assert_eq!(reopened.len(), 101);
    assert_eq!(&reopened[..100], before.as_slice());
    assert_eq!(reopened[100].number, last.creation_sequence);
    assert_eq!(reopened[100].initiative_id, last.initiative_id);
    assert_eq!(reopened[100].title, last.title);
    let read = || {
        fixture
            .repository()
            .read_initiative_material(&last.initiative_id)
            .unwrap()
    };
    assert!(read().members.is_empty());
    assert!(read_card().is_null());
    update("reattach", &last, &[member]);
    assert_eq!(fixture.repository().empty_initiatives().unwrap(), before);
    assert_eq!(read().members[0].change_id, change.as_str());
    assert_eq!(read_card(), original);
}
