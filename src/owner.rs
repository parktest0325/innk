//! B151/B153. Owner-only handoff from the local or SSH workspace to innk.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub(crate) struct Location {
    pub(crate) directory: PathBuf,
    pub(crate) config: String,
}

impl Location {
    pub(crate) fn new(path: &Path) -> Result<Self> {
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

    pub(crate) fn private(&self, path: &Path, limit: u64) -> Result<Vec<u8>> {
        ensure!(
            self.directory.symlink_metadata()?.is_dir() && path.symlink_metadata()?.is_file(),
            "관리 요청에는 실제 파일과 폴더가 필요합니다."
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
            "관리 파일을 확인하세요."
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            ensure!(
                meta.mode() & 0o077 == 0 && meta.nlink() == 1,
                "관리 파일의 권한을 600으로 제한하세요."
            );
            #[cfg(target_os = "linux")]
            // SAFETY: geteuid takes no pointers and returns the current effective user.
            ensure!(
                meta.uid() == unsafe { libc::geteuid() },
                "관리 파일은 서버 계정으로 작성하세요."
            );
        }
        let mut data = Vec::new();
        file.take(limit + 1).read_to_end(&mut data)?;
        ensure!(
            data.len() as u64 <= limit,
            "관리 파일의 크기를 줄여 주세요."
        );
        Ok(data)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request<T> {
    config: String,
    action: T,
}

// The only HTTP parameter is a one-use random id. A loopback connection alone cannot
// change a destination. The local/SSH user must also write this site's private request.
pub(crate) fn take<T: serde::de::DeserializeOwned>(
    config: &crate::Config,
    id: Uuid,
    kind: &str,
) -> Result<T> {
    let dir = Location::new(
        config
            .source
            .as_deref()
            .context("사이트 경로가 없습니다.")?,
    )?;
    let path = dir
        .directory
        .join(format!(".innk-{kind}-{}.tmp", id.simple()));
    let data = dir.private(&path, 64 * 1024)?;
    let request: Request<T> =
        serde_json::from_slice(&data).map_err(|_| anyhow::anyhow!("관리 요청을 확인하세요."))?;
    ensure!(request.config == dir.config, "선택된 사이트가 다릅니다.");
    // Claim exactly once. If the paired client timed out, continuing a write is unsafe.
    fs::remove_file(path)?;
    Ok(request.action)
}
