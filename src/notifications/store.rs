//! B151. Private files are scoped to the selected config, never the content or a theme.
use super::{Channel, MAX_CHANNELS};
use crate::owner::Location;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{io::Write, path::PathBuf};
use uuid::Uuid;

const LIMIT: u64 = 512 * 1024;

#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub(super) struct Document {
    pub revision: Uuid,
    pub channels: Vec<Channel>,
    #[serde(skip)]
    pub persisted: bool,
}

impl Location {
    fn file(&self) -> PathBuf {
        if self.config == "config.toml" {
            self.directory.join("notifications.json")
        } else {
            self.directory
                .join(format!("{}.notifications.json", self.config))
        }
    }

    fn current(&self) -> Result<Option<Document>> {
        match self.file().symlink_metadata() {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err.into()),
            Ok(_) => {}
        }
        let raw = self.private(&self.file(), LIMIT)?;
        let mut doc: Document = serde_json::from_slice(&raw)
            .map_err(|_| anyhow::anyhow!("알림 설정 파일의 JSON 형식을 확인하세요."))?;
        ensure!(
            !doc.revision.is_nil()
                && doc.channels.len() <= MAX_CHANNELS
                && doc
                    .channels
                    .iter()
                    .enumerate()
                    .all(|(i, c)| !doc.channels[..i].iter().any(|p| p.id == c.id)),
            "알림 채널 수와 식별자를 확인하세요."
        );
        doc.persisted = true;
        Ok(Some(doc))
    }
}

pub(super) fn load(config: &crate::Config) -> Result<Document> {
    if let Some(path) = config.source.as_ref()
        && let Some(doc) = Location::new(path)?.current()?
    {
        return Ok(doc);
    }
    let channels = config
        .telegram
        .as_ref()
        .and_then(super::Settings::channel)
        .into_iter()
        .collect();
    Ok(Document {
        revision: Uuid::new_v4(),
        channels,
        persisted: false,
    })
}

pub(super) fn save(config: &crate::Config, previous: &Document, next: &mut Document) -> Result<()> {
    let dir = Location::new(
        config
            .source
            .as_deref()
            .context("사이트 경로가 없습니다.")?,
    )?;
    let disk = dir.current()?;
    ensure!(
        disk.as_ref().map(|d| d.revision) == previous.persisted.then_some(previous.revision),
        "다른 곳에서 알림 파일을 변경했습니다. 서버 설정을 다시 불러오세요."
    );
    next.revision = Uuid::new_v4();
    next.persisted = true;
    let raw = serde_json::to_vec_pretty(next)?;
    ensure!(raw.len() as u64 <= LIMIT, "알림 설정 크기를 줄여 주세요.");
    let mut file = tempfile::NamedTempFile::new_in(&dir.directory)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(&raw)?;
    file.as_file().sync_all()?;
    if disk.is_some() {
        file.persist(dir.file())?;
    } else {
        file.persist_noclobber(dir.file())?;
    }
    Ok(())
}
