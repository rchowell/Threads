use std::time::Duration;

use rusqlite::{Connection, TransactionBehavior};

use crate::error::{Error, Result};

const MIGRATIONS: &[&str] = &[include_str!("migrations/0001_initial.sql")];
pub const SCHEMA_VERSION: usize = MIGRATIONS.len();
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Connection settings from §7: foreign keys, WAL, and a 5 s busy timeout.
pub fn configure(conn: &Connection) -> Result<()> {
    conn.busy_timeout(BUSY_TIMEOUT)?;
    conn.pragma_update(None, "foreign_keys", true)?;
    conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
    Ok(())
}

/// Brings the schema up to `SCHEMA_VERSION`; takes a write lock only when behind.
pub fn migrate(conn: &mut Connection) -> Result<()> {
    if load_version(conn)? == SCHEMA_VERSION {
        return Ok(());
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version = load_version(&tx)?;
    for (target, migration) in (1_u32..).zip(MIGRATIONS).skip(version) {
        tx.execute_batch(migration)?;
        tx.pragma_update(None, "user_version", target)?;
    }
    tx.commit()?;
    Ok(())
}

fn load_version(conn: &Connection) -> Result<usize> {
    let version: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let version = usize::try_from(version).unwrap_or(usize::MAX);
    check_version(version)?;
    Ok(version)
}

const fn check_version(version: usize) -> Result<()> {
    if version > SCHEMA_VERSION {
        return Err(Error::SchemaTooNew {
            found: version,
            supported: SCHEMA_VERSION,
        });
    }
    Ok(())
}
