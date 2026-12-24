#![cfg(test)]

use super::*;

#[test]
fn dropping_the_lease_unlocks_even_while_another_descriptor_is_open() {
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("operation");
    let lease = WriterLease::try_acquire(&target).unwrap();
    let duplicate = lease.file.try_clone().unwrap();
    assert!(matches!(
        WriterLease::try_acquire(&target),
        Err(LockError::Busy)
    ));
    drop(lease);
    let next = WriterLease::try_acquire(&target).unwrap();
    drop(duplicate);
    assert!(matches!(
        WriterLease::try_acquire(&target),
        Err(LockError::Busy)
    ));
    next.release().unwrap();
    WriterLease::try_acquire(&target).unwrap();
}
