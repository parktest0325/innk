//! [B23 작성자 권한](../../docs/features.md#b23) · [B24 계정 관리](../../docs/features.md#b24)
use super::Store;
use crate::{
    auth,
    login::{Author, Guest},
};
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    #[default]
    Add,
    Edit,
    Delete,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Submission {
    pub name: String,
    pub message: String,
    pub password: Option<String>,
    pub delete_password: String,
    pub guest_name: Option<String>,
    pub action: Action,
    pub id: Option<i64>,
    pub parent_id: Option<i64>,
    pub website: String,
}

impl Submission {
    pub fn writes_text(&self) -> bool {
        self.action != Action::Delete
    }
}

pub enum Outcome {
    Saved(Option<Guest>),
    GuestChanged,
    InvalidParent,
    Invalid,
    Forbidden,
    Blocked,
}

#[derive(Serialize)]
pub struct Message {
    pub id: i64,
    #[serde(skip)]
    pub topic: String,
    #[serde(skip)]
    pub admin_subject: Option<String>,
    name: String,
    message: String,
    pub created: String,
    provider: Option<String>,
    owned: bool,
    password_delete: bool,
    remembered_delete: bool,
    pub parent_id: Option<i64>,
    missing_parent: bool,
}

#[derive(Serialize)]
pub struct Account {
    provider: String,
    subject: String,
    name: String,
    total: i64,
    blocked: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Operation {
    Block,
    Unblock,
    Purge,
}

#[derive(Deserialize)]
pub struct Moderation {
    provider: String,
    subject: String,
    operation: Operation,
    confirm: Option<String>,
}

fn blocked(db: &Connection, author: &Author) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM blocked_accounts WHERE provider=?1 AND subject=?2)",
        params![author.provider, author.subject],
        |row| row.get(0),
    )?)
}

impl Store {
    pub fn is_blocked(&self, author: Option<&Author>) -> Result<bool> {
        let Some(author) = author else {
            return Ok(false);
        };
        let db = self.db()?;
        blocked(&db, author)
    }

    // B23. 글과 작성자는 웹 요청의 경로와 서버가 확인한 로그인 정보로 결정한다.
    pub fn apply(
        &self,
        topic: &str,
        input: &Submission,
        author: Option<&Author>,
        guest: Option<&Guest>,
    ) -> Result<Outcome> {
        if input.action != Action::Add && input.id.is_none() {
            return Ok(Outcome::Invalid);
        }
        // B37. 답글은 같은 댓글 목록의 최상위 댓글에만 허용한다.
        if input.parent_id.is_some() && (input.action != Action::Add || topic == super::GUESTBOOK) {
            return Ok(Outcome::InvalidParent);
        }
        let message = input.message.trim();
        if input.action != Action::Delete
            && (!(1..=1000).contains(&message.chars().count()) || message.contains('\0'))
        {
            return Ok(Outcome::Invalid);
        }
        // B25. 만료되거나 다른 탭에서 바뀐 작성자로 예전 폼을 등록하지 않는다.
        let reuse = guest.filter(|_| {
            input.action == Action::Add
                && author.is_none()
                && input.name.is_empty()
                && input.delete_password.is_empty()
        });
        if input.action == Action::Add
            && let Some(expected) = &input.guest_name
            && reuse.map(|g| &g.name) != Some(expected)
        {
            return Ok(Outcome::GuestChanged);
        }
        let name = author
            .map(|a| a.name.as_str())
            .or_else(|| reuse.map(|g| g.name.as_str()))
            .unwrap_or(input.name.trim());
        let name = if name.is_empty() { "익명" } else { name };
        if input.action == Action::Add
            && ((author.is_none() && name.chars().count() > 30)
                || name.chars().any(char::is_control))
        {
            return Ok(Outcome::Invalid);
        }

        // 비밀번호 연산 중에는 SQLite 잠금을 잡지 않는다.
        let new_guest =
            if input.action == Action::Add && author.is_none() && !input.delete_password.is_empty()
            {
                if input.delete_password.trim().is_empty() {
                    return Ok(Outcome::Invalid);
                }
                Some(Guest {
                    name: name.to_owned(),
                    delete_hash: auth::hash_password(&input.delete_password)?,
                })
            } else {
                None
            };

        // B27. 같은 익명 세션에서 저장한 해시만 재사용한다. 직접 입력하면 항상 검증한다.
        if input.action == Action::Delete && (author.is_none() || !input.delete_password.is_empty())
        {
            let hash = if input.delete_password.is_empty() {
                let Some(guest) = guest else {
                    return Ok(Outcome::Forbidden);
                };
                guest.delete_hash.clone()
            } else {
                let hash: Option<String> = self
                    .db()?
                    .query_row(
                        "SELECT delete_hash FROM messages WHERE id=?1 AND topic=?2
                        AND provider IS NULL AND subject IS NULL AND delete_hash IS NOT NULL",
                        params![input.id, topic],
                        |row| row.get(0),
                    )
                    .optional()?;
                let Some(hash) = hash else {
                    return Ok(Outcome::Forbidden);
                };
                if !auth::verify_password(&hash, &input.delete_password) {
                    return Ok(Outcome::Forbidden);
                }
                hash
            };
            let deleted = self.db()?.execute(
                "DELETE FROM messages WHERE id=?1 AND topic=?2 AND provider IS NULL
                 AND subject IS NULL AND delete_hash=?3",
                params![input.id, topic, hash],
            )?;
            return Ok(if deleted == 1 {
                Outcome::Saved(None)
            } else {
                Outcome::Forbidden
            });
        }

        let db = self.db()?;
        if input.action != Action::Delete
            && let Some(user) = author
            && blocked(&db, user)?
        {
            return Ok(Outcome::Blocked);
        }
        if input.action == Action::Add {
            if let Some(parent) = input.parent_id
                && !db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM messages
                    WHERE id=?1 AND topic=?2 AND parent_id IS NULL)",
                    params![parent, topic],
                    |row| row.get::<_, bool>(0),
                )?
            {
                return Ok(Outcome::InvalidParent);
            }
            // 같은 폼이 빠르게 중복 제출된 경우 한 번만 저장한다.
            let inserted = db.execute(
                "INSERT INTO messages(topic,name,message,provider,subject,delete_hash,parent_id)
                 SELECT ?1,?2,?3,?4,?5,?6,?7 WHERE NOT EXISTS (
                     SELECT 1 FROM messages WHERE topic=?1 AND name=?2 AND message=?3
                     AND parent_id IS ?7
                     AND provider IS ?4 AND subject IS ?5 AND (delete_hash IS NULL)=(?6 IS NULL)
                     AND created >= datetime('now','-1 minute')
                 )",
                params![
                    topic,
                    name,
                    message,
                    author.map(|a| a.provider),
                    author.map(|a| &a.subject),
                    new_guest.as_ref().or(reuse).map(|g| &g.delete_hash),
                    input.parent_id
                ],
            )?;
            return Ok(Outcome::Saved(new_guest.filter(|_| inserted == 1)));
        }
        let Some(user) = author else {
            return Ok(Outcome::Forbidden);
        };
        let changed = if input.action == Action::Edit {
            db.execute("UPDATE messages SET message=?5 WHERE id=?1 AND topic=?2 AND provider=?3 AND subject=?4",
                params![input.id, topic, user.provider, user.subject, message])?
        } else {
            db.execute(
                "DELETE FROM messages WHERE id=?1 AND topic=?2 AND provider=?3 AND subject=?4",
                params![input.id, topic, user.provider, user.subject],
            )?
        };
        Ok(if changed == 1 {
            Outcome::Saved(None)
        } else {
            Outcome::Forbidden
        })
    }

    pub fn messages(
        &self,
        topic: Option<&str>,
        viewer: Option<&Author>,
        guest: Option<&Guest>,
    ) -> Result<Vec<Message>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id,topic,name,message,strftime('%Y-%m-%d %H:%M',created,'+9 hours'),provider,
             COALESCE(provider=?2 AND subject=?3,0), delete_hash IS NOT NULL,
             CASE WHEN ?1 IS NULL THEN subject END,
             COALESCE(provider IS NULL AND subject IS NULL AND delete_hash=?4,0),
             parent_id, parent_id IS NOT NULL AND NOT EXISTS (
                SELECT 1 FROM messages parent WHERE parent.id=messages.parent_id AND parent.topic=messages.topic
             )
             FROM messages WHERE ?1 IS NULL OR topic=?1
             ORDER BY CASE WHEN ?1 IS NULL THEN id ELSE COALESCE(parent_id,id) END DESC, id",
        )?;
        Ok(stmt
            .query_map(
                params![
                    topic,
                    viewer.map(|a| a.provider),
                    viewer.map(|a| &a.subject),
                    guest.filter(|_| viewer.is_none()).map(|g| &g.delete_hash)
                ],
                |row| {
                    Ok(Message {
                        id: row.get(0)?,
                        topic: row.get(1)?,
                        name: row.get(2)?,
                        message: row.get(3)?,
                        created: row.get(4)?,
                        provider: row.get(5)?,
                        owned: row.get(6)?,
                        password_delete: row.get(7)?,
                        admin_subject: row.get(8)?,
                        remembered_delete: row.get(9)?,
                        parent_id: row.get(10)?,
                        missing_parent: row.get(11)?,
                    })
                },
            )?
            .collect::<rusqlite::Result<_>>()?)
    }

    // B24. 계정별 집계와 계정 ID는 로컬 관리 화면에만 전달한다.
    pub fn accounts(&self) -> Result<Vec<Account>> {
        let db = self.db()?;
        let mut stmt=db.prepare(
            "WITH authors AS (
                SELECT provider,subject FROM messages WHERE provider IS NOT NULL AND subject IS NOT NULL
                UNION SELECT provider,subject FROM blocked_accounts
             )
             SELECT a.provider,a.subject,
                COALESCE((SELECT name FROM messages WHERE provider=a.provider AND subject=a.subject ORDER BY id DESC LIMIT 1),b.name),
                (SELECT COUNT(*) FROM messages WHERE provider=a.provider AND subject=a.subject),
                b.subject IS NOT NULL
             FROM authors a LEFT JOIN blocked_accounts b USING(provider,subject)
             ORDER BY 5 DESC,3,1,2")?;
        Ok(stmt
            .query_map([], |r| {
                Ok(Account {
                    provider: r.get(0)?,
                    subject: r.get(1)?,
                    name: r.get(2)?,
                    total: r.get(3)?,
                    blocked: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn moderate(&self, input: Moderation) -> Result<bool> {
        let db = self.db()?;
        let args = params![input.provider, input.subject];
        match input.operation {
            Operation::Block => {
                db.execute("INSERT OR IGNORE INTO blocked_accounts(provider,subject,name)
                    SELECT provider,subject,name FROM messages WHERE provider=?1 AND subject=?2 ORDER BY id DESC LIMIT 1",args)?;
            }
            Operation::Unblock => {
                db.execute(
                    "DELETE FROM blocked_accounts WHERE provider=?1 AND subject=?2",
                    args,
                )?;
            }
            Operation::Purge => {
                if input.confirm.as_deref() != Some("yes") {
                    return Ok(false);
                }
                db.execute(
                    "DELETE FROM messages WHERE provider=?1 AND subject=?2",
                    args,
                )?;
            }
        }
        Ok(true)
    }
}
