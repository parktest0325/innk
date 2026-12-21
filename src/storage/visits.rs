//! B11 · B74. Region totals and opt-in visit details for the INN workspace.
use super::Store;
use crate::activity::{Activity, Client};
use anyhow::Result;
use maxminddb::geoip2;
use rusqlite::{Connection, params};
use std::net::IpAddr;

// Carried inside the request handler only. Never serialized into HTML or HTTP headers.
#[derive(Clone)]
pub struct Visit {
    pub path: String,
    pub post_id: Option<uuid::Uuid>,
    pub title: String,
    // B152–B154. More precise than the legacy page kind. No raw request headers.
    pub activity: Activity,
    pub private: bool,
    pub source: &'static str,
    pub client: Client,
    // B147. A normalized origin or a classification. NULL is reserved for older history.
    pub referrer: Option<String>,
}

#[derive(Default)]
pub(crate) struct Location<'a> {
    pub(crate) country: &'a str,
    country_code: Option<&'a str>,
    pub(crate) region: Option<&'a str>,
    pub(crate) city: &'a str,
    latitude: Option<f64>,
    longitude: Option<f64>,
}

pub(super) fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS visit_log (
            id INTEGER PRIMARY KEY,
            visited_at INTEGER NOT NULL,
            ip TEXT NOT NULL,
            country TEXT NOT NULL,
            country_code TEXT,
            region TEXT,
            city TEXT NOT NULL,
            latitude REAL,
            longitude REAL,
            path TEXT NOT NULL,
            post_id TEXT,
            title TEXT NOT NULL,
            kind TEXT NOT NULL CHECK(kind IN ('page','post','locked','unlock')),
            referrer TEXT,
            activity TEXT,
            is_private INTEGER,
            source_kind TEXT,
            client TEXT,
            client_name TEXT,
            user_agent TEXT,
            referrer_url TEXT
         );
         CREATE INDEX IF NOT EXISTS visit_time ON visit_log(visited_at,id);
         CREATE INDEX IF NOT EXISTS visit_ip ON visit_log(ip,visited_at);
         CREATE INDEX IF NOT EXISTS visit_post ON visit_log(post_id,visited_at);
         CREATE TABLE IF NOT EXISTS visit_destination (
            id INTEGER PRIMARY KEY CHECK(id=1),
            latitude REAL NOT NULL CHECK(latitude BETWEEN -90 AND 90),
            longitude REAL NOT NULL CHECK(longitude BETWEEN -180 AND 180),
            city TEXT NOT NULL
         );",
    )?;
    // B74. Preserve every surviving row, including those past the old cutoff.
    if db.column_exists(None, "visit_log", "expires_at")? {
        let tx = db.unchecked_transaction()?;
        tx.execute_batch(
            "DROP INDEX IF EXISTS visit_expiry;
             ALTER TABLE visit_log DROP COLUMN expires_at;",
        )?;
        tx.commit()?;
    }
    // B147. Adding a nullable column does not rewrite old visit records.
    if !db.column_exists(None, "visit_log", "referrer")? {
        db.execute("ALTER TABLE visit_log ADD COLUMN referrer TEXT", [])?;
    }
    // B154. Additive migration. NULL retains the distinction between unknown
    // historical facts and a site or agent actually classified on this request.
    let tx = db.unchecked_transaction()?;
    for (name, ty) in [
        ("activity", "TEXT"),
        ("is_private", "INTEGER"),
        ("source_kind", "TEXT"),
        ("client", "TEXT"),
        // B157. Unidentified automation and historical visits have no program name.
        ("client_name", "TEXT"),
        // B158. No backfill or inferred values.
        ("user_agent", "TEXT"),
        // B159. Never reconstruct paths from an earlier origin.
        ("referrer_url", "TEXT"),
    ] {
        if !tx.column_exists(None, "visit_log", name)? {
            tx.execute(&format!("ALTER TABLE visit_log ADD COLUMN {name} {ty}"), [])?;
        }
    }
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS visit_activity ON visit_log(activity,visited_at)",
    )?;
    tx.commit()?;
    Ok(())
}

impl Store {
    fn location(&self, ip: IpAddr) -> Location<'_> {
        if ip.is_loopback()
            || match ip {
                IpAddr::V4(v) => v.is_private() || v.is_link_local(),
                IpAddr::V6(v) => v.is_unique_local() || v.is_unicast_link_local(),
            }
        {
            return Location {
                country: "로컬",
                city: "내부 네트워크",
                ..Location::default()
            };
        }
        let record = self
            .cities
            .as_ref()
            .and_then(|reader| reader.lookup(ip).ok())
            .and_then(|result| result.decode::<geoip2::City>().ok().flatten());
        let Some(record) = record else {
            return Location {
                country: "미확인",
                city: "미확인",
                ..Location::default()
            };
        };
        Location {
            country: record
                .country
                .names
                .english
                .or(record.country.iso_code)
                .unwrap_or("미확인"),
            country_code: record.country.iso_code,
            region: record
                .subdivisions
                .first()
                .and_then(|r| r.names.english.or(r.iso_code)),
            city: record.city.names.english.unwrap_or("미확인"),
            latitude: record.location.latitude,
            longitude: record.location.longitude,
        }
    }

    // B75. The server location is a single estimate, never a visitor or an IP history.
    pub fn set_destination(&self, ip: Option<IpAddr>) -> Result<bool> {
        let place = ip
            .map(|addr| self.location(addr.to_canonical()))
            .unwrap_or_default();
        if let (Some(lat), Some(lon)) = (place.latitude, place.longitude)
            && (-90.0..=90.0).contains(&lat)
            && (-180.0..=180.0).contains(&lon)
        {
            self.db()?.execute(
                "INSERT OR REPLACE INTO visit_destination(id,latitude,longitude,city) VALUES(1,?1,?2,?3)",
                params![lat, lon, place.city],
            )?;
            Ok(true)
        } else {
            self.db()?.execute("DELETE FROM visit_destination", [])?;
            Ok(false)
        }
    }

    #[cfg(test)]
    pub fn record(&self, ip: IpAddr, visit: Option<Visit>) -> Result<()> {
        self.record_with_location(ip, visit.as_ref(), None, None, |_| {})
    }

    // B155. The callback borrows the exact lookup used for the row. Invoke it
    // before taking SQLite's lock so alerts are independent of write failures.
    pub(crate) fn record_with_location(
        &self,
        ip: IpAddr,
        visit: Option<&Visit>,
        user_agent: Option<&str>,
        referrer_url: Option<&str>,
        observe: impl FnOnce(&Location<'_>),
    ) -> Result<()> {
        let ip = ip.to_canonical();
        let place = self.location(ip);
        observe(&place);
        let mut db = self.db()?;
        let tx = db.transaction()?;
        // B11 still counts HTML GETs, including the password form, and never a POST.
        if visit.is_none_or(|v| {
            !matches!(
                v.activity,
                Activity::PasswordRead | Activity::SharedRead | Activity::PasswordFailed
            )
        }) {
            tx.execute(
                "INSERT INTO region_views VALUES (?1,?2,1)
                 ON CONFLICT(country,city) DO UPDATE SET views=views+1",
                params![place.country, place.city],
            )?;
        }
        if let Some(visit) = visit {
            tx.execute(
                "INSERT INTO visit_log
                 (visited_at,ip,country,country_code,region,city,latitude,longitude,path,post_id,title,kind,referrer,activity,is_private,source_kind,client,client_name,user_agent,referrer_url)
                 VALUES(unixepoch(),?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)",
                params![ip.to_string(), place.country, place.country_code, place.region, place.city,
                    place.latitude, place.longitude, visit.path, visit.post_id.map(|id| id.to_string()),
                    visit.title, visit.activity.kind(), visit.referrer, visit.activity.key(),
                    (visit.activity != Activity::PageView).then_some(visit.private),
                    visit.source, visit.client.key(), visit.client.program(), user_agent, referrer_url],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
