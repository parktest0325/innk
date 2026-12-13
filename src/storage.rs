//! [B09 댓글](../docs/features.md#b09) · [B10 방명록](../docs/features.md#b10) · [B11 방문 통계](../docs/features.md#b11)
use std::{
    fs,
    net::IpAddr,
    path::Path,
    sync::{Mutex, MutexGuard},
};

use anyhow::{Context, Result};
use maxminddb::{Reader, geoip2};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub const GUESTBOOK: &str = "/guestbook/";
pub const LOCKED: &str = "locked:";

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Features {
    pub comments: bool,
    pub guestbook: bool,
    pub visits: bool,
}

mod messages;
pub use messages::{Moderation, Outcome, Submission};

#[derive(Serialize)]
pub struct Region {
    pub country: String,
    pub city: String,
    pub views: i64,
}

pub struct Store {
    db: Mutex<Connection>,
    cities: Option<Reader<Vec<u8>>>,
}

impl Store {
    pub fn open(database: Option<&Path>, geoip: Option<&Path>) -> Result<Self> {
        let db = match database {
            Some(path) => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                Connection::open(path).with_context(|| path.display().to_string())?
            }
            None => Connection::open_in_memory()?,
        };
        db.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                topic TEXT NOT NULL,
                name TEXT NOT NULL,
                message TEXT NOT NULL,
                created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            );
            CREATE INDEX IF NOT EXISTS by_topic ON messages(topic, id);
            CREATE TABLE IF NOT EXISTS region_views (
                country TEXT NOT NULL,
                city TEXT NOT NULL,
                views INTEGER NOT NULL,
                PRIMARY KEY(country, city)
            );
            CREATE TABLE IF NOT EXISTS post_views (
                post_id TEXT PRIMARY KEY NOT NULL,
                views INTEGER NOT NULL
            );
        ",
        )?;
        // B18. 구버전 댓글과 방명록의 작성자는 기존 닉네임을 유지한다.
        if !db.column_exists(None, "messages", "provider")? {
            db.execute_batch(
                "BEGIN; ALTER TABLE messages ADD COLUMN provider TEXT;
                ALTER TABLE messages ADD COLUMN subject TEXT; COMMIT;",
            )?;
        }
        // B23, B24. 이전 댓글은 삭제 비밀번호를 소급해서 설정하지 않는다.
        if !db.column_exists(None, "messages", "delete_hash")? {
            db.execute_batch("ALTER TABLE messages ADD COLUMN delete_hash TEXT;")?;
        }
        // B37. 기존 메시지는 최상위 댓글로 유지한다.
        if !db.column_exists(None, "messages", "parent_id")? {
            db.execute_batch("ALTER TABLE messages ADD COLUMN parent_id INTEGER;")?;
        }
        db.execute_batch(
            "
            CREATE INDEX IF NOT EXISTS by_author ON messages(provider,subject);
            CREATE TABLE IF NOT EXISTS blocked_accounts (
                provider TEXT NOT NULL,
                subject TEXT NOT NULL,
                name TEXT NOT NULL,
                PRIMARY KEY(provider,subject)
            );",
        )?;
        let cities = geoip.map(Reader::open_readfile).transpose()?;
        Ok(Self {
            db: Mutex::new(db),
            cities,
        })
    }

    fn db(&self) -> Result<MutexGuard<'_, Connection>> {
        self.db
            .lock()
            .map_err(|_| anyhow::anyhow!("저장소 잠금 오류"))
    }

    // B16. 처음 한 번만 이전 경로를 대조한다. 삭제된 글의 댓글을 새 글에 붙이지 않는다.
    pub fn migrate_comments(
        &self,
        ids: &std::collections::BTreeMap<uuid::Uuid, String>,
    ) -> Result<()> {
        let mut db = self.db()?;
        let tx = db.transaction()?;
        let version: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version == 0 {
            let mut paths = std::collections::HashMap::new();
            for (id, path) in ids {
                paths
                    .entry(path)
                    .and_modify(|id| *id = None)
                    .or_insert(Some(id));
            }
            for (path, id) in paths {
                let Some(id) = id else { continue };
                for prefix in ["", LOCKED] {
                    tx.execute(
                        "UPDATE messages SET topic = ?1 WHERE topic = ?2",
                        params![format!("{prefix}{id}"), format!("{prefix}{path}")],
                    )?;
                }
            }
            tx.pragma_update(None, "user_version", 1)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.db()?
            .execute("DELETE FROM messages WHERE id=?1", [id])?;
        Ok(())
    }

    // IP는 조회에만 쓰며 URL, IP, 사용자 에이전트는 저장하지 않는다.
    fn location(&self, ip: IpAddr) -> (&str, &str) {
        let ip = ip.to_canonical();
        if ip.is_loopback()
            || match ip {
                IpAddr::V4(v) => v.is_private() || v.is_link_local(),
                IpAddr::V6(v) => v.is_unique_local() || v.is_unicast_link_local(),
            }
        {
            return ("로컬", "내부 네트워크");
        }
        let record = self
            .cities
            .as_ref()
            .and_then(|reader| reader.lookup(ip).ok())
            .and_then(|result| result.decode::<geoip2::City>().ok().flatten());
        if let Some(record) = record {
            return (
                record
                    .country
                    .names
                    .english
                    .or(record.country.iso_code)
                    .unwrap_or("미확인"),
                record.city.names.english.unwrap_or("미확인"),
            );
        }
        ("미확인", "미확인")
    }

    pub fn record(&self, ip: IpAddr) -> Result<()> {
        let (country, city) = self.location(ip);
        self.db()?.execute(
            "INSERT INTO region_views VALUES (?1,?2,1)
            ON CONFLICT(country,city) DO UPDATE SET views=views+1",
            params![country, city],
        )?;
        Ok(())
    }

    // B38. 출력할 새 값을 한 번에 받아 오고 렌더링 실패 시 해당 증가분을 취소한다.
    pub fn with_post_views(
        &self,
        id: uuid::Uuid,
        increment: bool,
        render: impl FnOnce(Option<i64>) -> Result<String>,
    ) -> Result<String> {
        let id = id.to_string();
        if !increment {
            let count = self
                .db()?
                .query_row(
                    "SELECT views FROM post_views WHERE post_id=?1",
                    [id],
                    |row| row.get(0),
                )
                .optional()?
                .unwrap_or(0);
            return render(Some(count));
        }
        let mut db = self.db()?;
        let tx = db.transaction()?;
        let count = tx.query_row(
            "INSERT INTO post_views(post_id,views) VALUES(?1,1)
             ON CONFLICT(post_id) DO UPDATE SET views=views+1 RETURNING views",
            [id],
            |row| row.get(0),
        )?;
        let html = render(Some(count))?;
        tx.commit()?;
        Ok(html)
    }

    pub fn post_counts(&self) -> Result<std::collections::HashMap<String, i64>> {
        let db = self.db()?;
        let mut stmt = db.prepare("SELECT post_id,views FROM post_views")?;
        Ok(stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn regions(&self) -> Result<Vec<Region>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT country,city,views FROM region_views ORDER BY views DESC,country,city",
        )?;
        Ok(stmt
            .query_map([], |row| {
                Ok(Region {
                    country: row.get(0)?,
                    city: row.get(1)?,
                    views: row.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
}
