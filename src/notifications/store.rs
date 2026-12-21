//! B151. Private files are scoped to the selected config, never the content or a theme.
use super::{Channel, MAX_CHANNELS};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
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

struct Location {
    directory: PathBuf,
    config: String,
}

impl Location {
    fn new(path: &Path) -> Result<Self> {
        let directory = path
            .parent()
            .context("설정 경로를 확인하세요.")?
            .join("data");
        let config = path
            .file_name()
            .and_then(|s| s.to_str())
            .context("사이트 설정 파일명을 확인하세요.")?
            .to_owned();
        Ok(Self { directory, config })
    }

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

    fn private(&self, path: &Path, limit: u64) -> Result<Vec<u8>> {
        ensure!(
            self.directory.symlink_metadata()?.is_dir() && path.symlink_metadata()?.is_file(),
            "알림 설정에는 실제 파일과 폴더가 필요합니다."
        );
        let mut options = fs::OpenOptions::new();
        options.read(true);
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        let file = options.open(path)?;
        let meta = file.metadata()?;
        ensure!(
            meta.is_file() && meta.len() <= limit,
            "알림 설정 파일을 확인하세요."
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            ensure!(
                meta.mode() & 0o077 == 0 && meta.nlink() == 1,
                "알림 설정 권한을 600으로 제한하세요."
            );
            #[cfg(target_os = "linux")]
            // SAFETY: geteuid takes no pointers and returns the current effective user.
            ensure!(
                meta.uid() == unsafe { libc::geteuid() },
                "알림 설정은 서버 계정으로 관리하세요."
            );
        }
        let mut data = Vec::new();
        file.take(limit + 1).read_to_end(&mut data)?;
        ensure!(data.len() as u64 <= limit, "알림 설정 크기를 줄여 주세요.");
        Ok(data)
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
            .set_permissions(fs::Permissions::from_mode(0o600))?;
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    config: String,
    action: super::manage::Action,
}

// The only HTTP parameter is a one-use random id. A loopback connection alone cannot
// change a destination. The local/SSH user must also write this site's private request.
pub(super) fn take(config: &crate::Config, id: Uuid) -> Result<super::manage::Action> {
    let dir = Location::new(
        config
            .source
            .as_deref()
            .context("사이트 경로가 없습니다.")?,
    )?;
    let path = dir
        .directory
        .join(format!(".innk-notify-{}.tmp", id.simple()));
    let data = dir.private(&path, 64 * 1024)?;
    let request: Request =
        serde_json::from_slice(&data).map_err(|_| anyhow::anyhow!("알림 요청을 확인하세요."))?;
    ensure!(request.config == dir.config, "선택된 사이트가 다릅니다.");
    // Claim exactly once. If the paired client timed out, continuing a write is unsafe.
    fs::remove_file(path)?;
    Ok(request.action)
}
