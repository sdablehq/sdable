use rusqlite::{Connection, Transaction, TransactionBehavior};
use std::ops::Deref;

pub(crate) enum ReadTransaction<'a> {
    Owned(Transaction<'a>),
    Borrowed(&'a Connection),
}

pub(crate) fn read_transaction(db: &Connection) -> rusqlite::Result<ReadTransaction<'_>> {
    if db.is_autocommit() {
        Transaction::new_unchecked(db, TransactionBehavior::Deferred).map(ReadTransaction::Owned)
    } else {
        Ok(ReadTransaction::Borrowed(db))
    }
}

impl Deref for ReadTransaction<'_> {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        match self {
            Self::Owned(transaction) => transaction,
            Self::Borrowed(db) => db,
        }
    }
}

impl ReadTransaction<'_> {
    pub(crate) fn commit(self) -> rusqlite::Result<()> {
        match self {
            Self::Owned(transaction) => transaction.commit(),
            Self::Borrowed(_) => Ok(()),
        }
    }
}
