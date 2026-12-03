#![cfg(test)]
use super::*;
#[test]
fn event_identity_collision_never_overwrites() {
    let mut db = super::super::tests::database();
    let tx = db.transaction().unwrap();
    let p = ProjectId::from("p".to_string());
    let c = ChangeId::from("c".to_string());
    let fact = super::super::tests::fact("one");
    let summary = append(&tx, &p, &c, &[fact.clone()]).unwrap().remove(0);
    insert_record(&tx, &summary, &fact.data).unwrap();
    assert!(insert_record(&tx, &summary, &super::super::tests::fact("two").data).is_err());
    assert_eq!(
        query::summary_by_id(&tx, &p, &c, &summary.event_id)
            .unwrap()
            .sequence,
        1
    );
}
