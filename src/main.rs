//! [B02 설정](../docs/features.md#b02) · [B04 비밀번호](../docs/features.md#b04)
mod activity;
mod auth;
#[cfg(target_os = "linux")]
mod daemon;
mod feed;
mod files;
mod images;
mod login;
mod markdown;
mod navigation;
mod notifications;
mod owner;
mod posts;
mod reload;
mod sections;
mod snapshot;
mod spam;
mod storage;
mod theme;
mod visit_map;
mod visit_proxy;
mod web;
mod world;

#[cfg(test)]
mod tests;

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{
    fs,
    io::{self, IsTerminal},
    net::SocketAddr,
    path::PathBuf,
};
use url::Url;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    // B151. Only the loader supplies this path. TOML and the webview cannot select it.
    #[serde(skip)]
    source: Option<PathBuf>,
    listen: String,
    site_title: String,
    base_url: String,
    content_dir: PathBuf,
    // B156. Omission retains the original blog and projects layout.
    #[serde(default)]
    sections: sections::Sections,
    theme: String,
    #[serde(default)]
    world: world::Settings,
    // B42. 글에 개별 해시가 없고 protected가 true인 경우에만 사용한다.
    post_password_hash: Option<String>,
    #[serde(default)]
    hot_reload: bool,
    database: Option<PathBuf>,
    geoip_db: Option<PathBuf>,
    // B74. Detailed recording and outbound server location lookup are both opt-in.
    visit_details: Option<bool>,
    visit_details_days: Option<u16>,
    // B158. Header retention requires a separate opt-in and detailed visits.
    #[serde(default)]
    visit_user_agent: activity::UserAgentLog,
    // B159. Detailed external source addresses are independent of User-Agent retention.
    #[serde(default)]
    visit_referrer: activity::ReferrerLog,
    #[serde(default)]
    visit_map_auto: bool,
    // B145. Trust applies exclusively to the visit counters.
    visit_proxy: Option<visit_proxy::Settings>,
    // B148. No subscription and no outbound traffic unless explicitly configured.
    telegram: Option<notifications::Settings>,
    management_port: Option<u16>,
    #[serde(default)]
    features: storage::Features,
}

impl Config {
    // B74. A previous positive day count means detailed collection was enabled.
    fn records_visits(&self) -> bool {
        self.visit_details
            .unwrap_or(self.visit_details_days.is_some_and(|days| days > 0))
    }

    // B41. 포트 바인딩, SQLite 초기화, 원본에 ID를 쓰는 동작 없이 검사한다.
    fn check(&self, production: bool) -> Result<usize> {
        let addr = self
            .listen
            .parse::<SocketAddr>()
            .context("listen에 IP와 포트를 지정하세요")?;
        ensure!(
            !self.hot_reload || addr.ip().is_loopback(),
            "hot_reload는 로컬 주소에서만 사용할 수 있습니다"
        );
        ensure!(
            !(addr.ip().is_ipv4()
                && (addr.ip().is_unspecified() || addr.ip().is_loopback())
                && self.management_port == Some(addr.port())),
            "관리 포트가 공개 서버 포트와 겹칩니다"
        );
        if production {
            ensure!(!self.hot_reload, "운영 환경에서는 hot_reload를 끄세요");
            ensure!(
                self.base_url.starts_with("https://"),
                "운영 base_url에는 HTTPS 주소가 필요합니다"
            );
            ensure!(addr.port() != 0, "운영 포트를 지정하세요");
        }
        if let Some(db) = &self.database {
            ensure!(
                !db.as_os_str().is_empty() && db.file_name().is_some(),
                "database 파일명을 지정하세요"
            );
            if db.try_exists()? {
                ensure!(db.is_file(), "database 경로가 파일이 아닙니다");
            } else if let Some(parent) = db.ancestors().skip(1).find(|p| p.exists()) {
                ensure!(parent.is_dir(), "database 상위 경로가 폴더가 아닙니다");
            }
        }
        if self.features.visits
            && let Some(path) = &self.geoip_db
        {
            storage::geoip::open(path).context("지역 DB를 읽을 수 없습니다")?;
        }
        if self.features.comments || self.features.guestbook {
            for provider in ["GOOGLE", "GITHUB"] {
                let present = |field| {
                    std::env::var(format!("BLOG_{provider}_CLIENT_{field}"))
                        .is_ok_and(|value| !value.trim().is_empty())
                };
                ensure!(
                    present("ID") == present("SECRET"),
                    "{provider} 로그인 설정은 ID와 SECRET을 함께 지정하세요"
                );
            }
        }
        notifications::check(self)?;
        let theme = theme::Theme::load(&PathBuf::from("themes").join(&self.theme))?;
        self.world.check(self.database.as_deref(), &theme.dir)?;
        theme.check_pages(self.features.guestbook, &self.sections)?;
        posts::Catalog::check(
            &self.content_dir,
            self.post_password_hash.is_some(),
            &self.sections,
        )
    }

    fn load(path: &str) -> Result<Self> {
        let mut config: Self =
            toml::from_str(&fs::read_to_string(path).with_context(|| path.to_owned())?)?;
        config.source = Some(fs::canonicalize(path)?);
        ensure!(
            config.visit_details_days.is_none() || config.visit_details.is_none(),
            "visit_details_days 대신 visit_details 하나만 지정하세요"
        );
        let url = Url::parse(&config.base_url)?;
        ensure!(
            matches!(url.scheme(), "http" | "https")
                && url.path() == "/"
                && url.query().is_none()
                && url.fragment().is_none()
                && url.username().is_empty()
                && url.password().is_none(),
            "base_url에는 사이트의 루트 주소를 지정하세요"
        );
        config.base_url = url.origin().ascii_serialization();
        if let Some(proxy) = &mut config.visit_proxy {
            proxy.validate()?;
        }
        if let Some(hash) = &config.post_password_hash {
            ensure!(
                auth::valid_hash(hash),
                "post_password_hash에 올바른 Argon2id 해시를 지정하세요"
            );
        }
        ensure!(
            config.database.is_some()
                || !(config.features.comments
                    || config.features.guestbook
                    || config.features.visits),
            "댓글, 방명록 또는 방문 통계를 켜려면 database 경로가 필요합니다"
        );
        ensure!(config.management_port != Some(0), "관리 포트를 지정하세요");
        ensure!(
            !config.theme.is_empty()
                && config
                    .theme
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')),
            "테마 이름 오류"
        );
        Ok(config)
    }
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let default_config = || {
        if std::path::Path::new("config.toml").exists() {
            "config.toml"
        } else {
            "config.example.toml"
        }
    };
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "check"
    {
        let production = rest.first().is_some_and(|arg| arg == "--production");
        let path = match &rest[usize::from(production)..] {
            [] => default_config(),
            [flag, path] if flag == "--config" => path,
            _ => bail!("사용법: innk check [--production] [--config 경로]"),
        };
        let count = Config::load(path)?.check(production)?;
        println!("설정과 테마 검사 통과 · 초안을 제외한 문서 {count}개");
        return Ok(());
    }
    // B91. Control commands do not open the database or bind HTTP ports.
    if let [cmd, rest @ ..] = args.as_slice()
        && matches!(
            cmd.as_str(),
            "start" | "stop" | "status" | "restart" | "__supervise"
        )
    {
        #[cfg(target_os = "linux")]
        return daemon::command(cmd, rest, default_config());
        #[cfg(not(target_os = "linux"))]
        {
            let _ = rest;
            bail!("백그라운드 관리는 Linux에서 지원합니다. 여기서는 innk serve를 사용하세요.");
        }
    }
    let config = match args.as_slice() {
        [cmd, rest @ ..] if cmd == "hash-password" => {
            let shared = match rest {
                [] => false,
                [flag] if flag == "--shared" => true,
                _ => bail!("사용법: innk hash-password [--shared]"),
            };
            let password = if io::stdin().is_terminal() {
                rpassword::prompt_password("비밀번호 입력: ")?
            } else {
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                line.trim_end_matches(['\r', '\n']).to_owned()
            };
            let hash = auth::hash_password(&password)?;
            if shared {
                println!("post_password_hash = \"{hash}\"");
            } else {
                println!("password_hash: \"{hash}\"");
            }
            return Ok(());
        }
        [] => default_config(),
        [cmd] if cmd == "serve" => default_config(),
        [flag, path] if flag == "--config" => path,
        [cmd, flag, path] if cmd == "serve" && flag == "--config" => path,
        _ => bail!(
            "사용법: innk [serve] [--config 경로], Linux: innk start [--config 경로], innk restart|stop|status, innk check [--production] [--config 경로] 또는 innk hash-password [--shared]"
        ),
    };
    serve(config)
}

#[tokio::main]
async fn serve(config: &str) -> Result<()> {
    let config = Config::load(config)?;
    let theme = theme::Theme::load(&PathBuf::from("themes").join(&config.theme))?;
    let listener = tokio::net::TcpListener::bind(&config.listen).await?;
    let management_port = config.management_port;
    let (public, management) = web::routers(config, theme)?;
    eprintln!("http://{}", listener.local_addr()?);
    let server = axum::serve(
        listener,
        public.into_make_service_with_connect_info::<SocketAddr>(),
    );
    let local = match management_port {
        Some(port) => Some(tokio::net::TcpListener::bind(("127.0.0.1", port)).await?),
        None => None,
    };
    // B91. Signal readiness only after binding both ports and loading the site.
    #[cfg(target_os = "linux")]
    if std::env::var_os("INNK_SUPERVISED").is_some() {
        use std::io::Write;
        writeln!(io::stdout(), "running {}", std::process::id())?;
    }
    if let Some(local) = local {
        eprintln!("로컬 관리 http://{}", local.local_addr()?);
        tokio::try_join!(async { server.await }, async {
            axum::serve(local, management).await
        })?;
    } else {
        server.await?;
    }
    Ok(())
}
