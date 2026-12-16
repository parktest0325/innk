//! [B82](../../docs/features.md#b82) · Only digests of owner-issued links and item grants persist.
use super::Store;
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use uuid::Uuid;

pub(super) fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS share_links (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            label TEXT NOT NULL,
            digest BLOB NOT NULL UNIQUE,
            expires INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS share_items (
            link INTEGER NOT NULL,
            item BLOB NOT NULL,
            PRIMARY KEY(link, item)
        );",
    )?;
    Ok(())
}

#[derive(Serialize)]
pub(crate) struct Link {
    id: i64,
    label: String,
    expires: String,
    count: i64,
}

impl Store {
    pub fn issue_share(
        &self,
        label: &str,
        days: u16,
        items: &[(&str, [u8; 32])],
    ) -> Result<String> {
        anyhow::ensure!(
            (1..=365).contains(&days) && !items.is_empty(),
            "공유 범위를 확인하세요."
        );
        let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let digest: [u8; 32] = Sha256::digest(token.as_bytes()).into();
        let mut db = self.db()?;
        let tx = db.transaction()?;
        tx.execute(
            "INSERT INTO share_links(label, digest, expires) VALUES (?1, ?2, unixepoch() + ?3 * 86400)",
            params![label, digest, days],
        )?;
        let id = tx.last_insert_rowid();
        {
            let mut insert = tx.prepare("INSERT INTO share_items(link, item) VALUES (?1, ?2)")?;
            for (_, item) in items {
                insert.execute(params![id, item])?;
            }
        }
        tx.commit()?;
        Ok(token)
    }

    pub fn share_links(&self) -> Result<Vec<Link>> {
        let db = self.db()?;
        let mut query = db.prepare(
            "SELECT l.id,l.label,datetime(l.expires,'unixepoch'),count(*) FROM share_links l
                JOIN share_items i ON l.id=i.link
                WHERE l.expires>unixepoch() GROUP BY l.id ORDER BY l.id DESC",
        )?;
        Ok(query
            .query_map([], |row| {
                Ok(Link {
                    id: row.get(0)?,
                    label: row.get(1)?,
                    expires: row.get(2)?,
                    count: row.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn revoke_share(&self, id: i64) -> Result<bool> {
        let mut db = self.db()?;
        let tx = db.transaction()?;
        tx.execute("DELETE FROM share_items WHERE link=?1", [id])?;
        let changed = tx.execute("DELETE FROM share_links WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(changed == 1)
    }

    pub fn redeem_share(&self, token: &str) -> Result<Option<i64>> {
        let digest: [u8; 32] = Sha256::digest(token.as_bytes()).into();
        Ok(self
            .db()?
            .query_row(
                "SELECT id FROM share_links WHERE digest=?1 AND expires>unixepoch()",
                [digest],
                |row| row.get(0),
            )
            .optional()?)
    }

    // Recheck expiry and revocation even when the browser already has a valid session cookie.
    pub fn share_keys(&self, id: i64) -> Result<BTreeSet<[u8; 32]>> {
        let db = self.db()?;
        let mut query = db.prepare(
            "SELECT i.item FROM share_items i JOIN share_links l ON l.id=i.link
                WHERE l.id=?1 AND l.expires>unixepoch()",
        )?;
        Ok(query
            .query_map([id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }
}

#[test]
fn b82_expired_links_stop_working_for_new_and_existing_visitors() -> Result<()> {
    let store = Store::open(None, None)?;
    let token = store.issue_share("sample", 1, &[("post", [3; 32])])?;
    let id = store.redeem_share(&token)?.unwrap();
    assert_eq!(store.share_keys(id)?.len(), 1);
    store
        .db()?
        .execute("UPDATE share_links SET expires=unixepoch()", [])?;
    assert_eq!(store.redeem_share(&token)?, None);
    assert!(store.share_keys(id)?.is_empty());
    assert!(store.share_links()?.is_empty());
    Ok(())
}
