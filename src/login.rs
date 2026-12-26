//! [B18 댓글 작성자 로그인](../docs/features.md#b18)
use axum::{
    Form, Router,
    extract::{Path, Query, Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use url::Url;
use uuid::Uuid;

// B25. 익명 작성 정보는 계정 권한과 구분하고 테마에는 이름만 전달한다.
const GUEST_SECONDS: u64 = 30 * 60;

#[derive(Clone)]
pub struct Guest {
    pub name: String,
    pub delete_hash: String,
}

#[derive(Clone, Serialize)]
pub struct Author {
    pub name: String,
    pub provider: &'static str,
    #[serde(skip)]
    pub subject: String,
}

struct Provider {
    key: &'static str,
    label: &'static str,
    authorize: &'static str,
    token: String,
    profile: String,
    scope: &'static str,
    client: String,
    secret: String,
}

impl Provider {
    fn configured(key: &'static str) -> Option<Self> {
        let prefix = format!("BLOG_{}", key.to_uppercase());
        let client = std::env::var(format!("{prefix}_CLIENT_ID")).ok()?;
        let secret = std::env::var(format!("{prefix}_CLIENT_SECRET")).ok()?;
        if client.trim().is_empty() || secret.trim().is_empty() {
            return None;
        }
        let (label, authorize, token, profile, scope) = match key {
            "google" => (
                "Google",
                "https://accounts.google.com/o/oauth2/v2/auth",
                "https://oauth2.googleapis.com/token",
                "https://openidconnect.googleapis.com/v1/userinfo",
                "openid profile",
            ),
            "github" => (
                "GitHub",
                "https://github.com/login/oauth/authorize",
                "https://github.com/login/oauth/access_token",
                "https://api.github.com/user",
                "",
            ),
            _ => return None,
        };
        Some(Self {
            key,
            label,
            authorize,
            token: token.into(),
            profile: profile.into(),
            scope,
            client,
            secret,
        })
    }

    async fn exchange(&self, code: &str, verifier: &str, callback: &str) -> Option<Author> {
        #[derive(Deserialize)]
        struct Token {
            access_token: String,
        }
        #[derive(Deserialize)]
        struct Google {
            sub: String,
            name: Option<String>,
        }
        #[derive(Deserialize)]
        struct GitHub {
            id: u64,
            login: String,
        }
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(env!("CARGO_PKG_NAME"))
            .build()
            .ok()?;
        let token: Token = http
            .post(&self.token)
            .header("Accept", "application/json")
            .form(&[
                ("grant_type", "authorization_code"),
                ("client_id", self.client.as_str()),
                ("client_secret", self.secret.as_str()),
                ("code", code),
                ("redirect_uri", callback),
                ("code_verifier", verifier),
            ])
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        let response = http
            .get(&self.profile)
            .bearer_auth(token.access_token)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        let (subject, name) = if self.key == "google" {
            let user: Google = response.json().await.ok()?;
            (
                user.sub,
                user.name.unwrap_or_else(|| "Google 사용자".into()),
            )
        } else {
            let user: GitHub = response.json().await.ok()?;
            (user.id.to_string(), user.login)
        };
        if subject.is_empty() || name.trim().is_empty() || name.chars().any(char::is_control) {
            return None;
        }
        Some(Author {
            provider: self.label,
            subject,
            name: name.trim().chars().take(60).collect(),
        })
    }
}

struct Flow {
    key: String,
    state: Uuid,
    verifier: String,
    next: String,
}

struct Tickets<T>(Mutex<HashMap<Uuid, (Instant, T)>>);
impl<T> Tickets<T> {
    fn new() -> Self {
        Self(Mutex::new(HashMap::new()))
    }
    fn insert(&self, value: T, seconds: u64) -> Uuid {
        let mut values = self.0.lock().unwrap();
        values.retain(|_, (expires, _)| *expires > Instant::now());
        let id = Uuid::new_v4();
        values.insert(id, (Instant::now() + Duration::from_secs(seconds), value));
        id
    }
    fn take(&self, id: Uuid) -> Option<T> {
        let (expires, value) = self.0.lock().unwrap().remove(&id)?;
        (expires > Instant::now()).then_some(value)
    }
    fn get(&self, id: Uuid) -> Option<T>
    where
        T: Clone,
    {
        let mut values = self.0.lock().unwrap();
        let (expires, value) = values.get(&id)?;
        if *expires <= Instant::now() {
            values.remove(&id);
            return None;
        }
        Some(value.clone())
    }

    fn refresh(&self, id: Uuid, seconds: u64) -> bool {
        let mut values = self.0.lock().unwrap();
        let Some((expires, _)) = values.get_mut(&id) else {
            return false;
        };
        let now = Instant::now();
        if *expires <= now {
            values.remove(&id);
            return false;
        }
        *expires = now + Duration::from_secs(seconds);
        true
    }
}

const FILE_SECONDS: u64 = 30 * 60;

// B188. The two attachment types use separate cookies and never unlock the article.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileScope {
    Images,
    Snapshot,
}

impl FileScope {
    fn name(self) -> &'static str {
        match self {
            Self::Images => "images",
            Self::Snapshot => "snapshot",
        }
    }

    fn path(self, key: &str) -> String {
        match self {
            Self::Images => format!("/images/{key}/"),
            Self::Snapshot => format!("{}{key}", crate::snapshot::PREFIX),
        }
    }
}

pub struct Accounts {
    base: String,
    blog_url: String,
    cookie_prefix: String,
    providers: Vec<Provider>,
    flows: Tickets<Flow>,
    sessions: Tickets<Author>,
    guests: Tickets<Guest>,
    shares: Tickets<i64>,
    attachments: Tickets<(String, [u8; 32], FileScope)>,
}

impl Accounts {
    #[cfg(test)]
    pub(crate) fn test_cookie(&self, author: Author) -> String {
        format!(
            "{}session={}",
            self.cookie_prefix,
            self.sessions.insert(author, 600)
        )
    }

    pub fn new(base: &str, blog_url: &str) -> Arc<Self> {
        let providers = ["google", "github"]
            .into_iter()
            .filter_map(Provider::configured)
            .collect();
        Arc::new(Self::build(base, blog_url, providers))
    }
    fn build(base: &str, blog_url: &str, providers: Vec<Provider>) -> Self {
        let port = Url::parse(base)
            .ok()
            .and_then(|u| u.port_or_known_default())
            .unwrap_or(0);
        Self {
            base: base.to_owned(),
            blog_url: blog_url.to_owned(),
            cookie_prefix: format!("blog_{port}_"),
            providers,
            flows: Tickets::new(),
            sessions: Tickets::new(),
            guests: Tickets::new(),
            shares: Tickets::new(),
            attachments: Tickets::new(),
        }
    }
    pub fn routes(self: &Arc<Self>) -> Router {
        let mut routes = Router::new().route("/auth/logout", post(logout));
        if !self.providers.is_empty() {
            routes = routes
                .route("/auth/{provider}/login", get(begin))
                .route("/auth/{provider}/callback", get(finish));
        }
        routes.with_state(self.clone())
    }
    fn callback(&self, key: &str) -> String {
        format!("{}/auth/{key}/callback", self.base)
    }
    fn cookie(&self, headers: &HeaderMap, key: &str) -> Option<Uuid> {
        let name = format!("{}{key}", self.cookie_prefix);
        headers
            .get(header::COOKIE)?
            .to_str()
            .ok()?
            .split(';')
            .find_map(|s| {
                let (k, v) = s.trim().split_once('=')?;
                if k == name { v.parse().ok() } else { None }
            })
    }
    fn set(&self, response: &mut Response, key: &str, id: Uuid, age: u64) {
        let secure = if self.base.starts_with("https://") {
            "; Secure"
        } else {
            ""
        };
        let cookie = format!(
            "{}{key}={id}; Path=/; Max-Age={age}; HttpOnly; SameSite=Lax{secure}",
            self.cookie_prefix
        );
        response
            .headers_mut()
            .append(header::SET_COOKIE, cookie.parse().unwrap());
    }
    // B82. Public reads carry a separate short-lived ticket, never the owner link or password.
    pub fn share_id(&self, headers: &HeaderMap) -> Option<i64> {
        self.shares.get(self.cookie(headers, "share")?)
    }

    // B87, B188. A grant is bound to one file scope and the current article revision.
    pub fn file_ticket(
        &self,
        headers: &HeaderMap,
        images: &crate::images::Collection,
        scope: FileScope,
    ) -> Option<Uuid> {
        let id = self.cookie(headers, scope.name())?;
        let (key, revision, kind) = self.attachments.get(id)?;
        (key == images.key && revision == images.revision && scope == kind).then_some(id)
    }

    // B94. Renew only after a successful read, never revive an expired grant.
    pub fn renew_file(
        &self,
        response: &mut Response,
        images: &crate::images::Collection,
        scope: FileScope,
        id: Uuid,
    ) -> bool {
        if !self.attachments.refresh(id, FILE_SECONDS) {
            return false;
        }
        self.file_cookie(response, images, scope, id);
        true
    }

    pub fn grant_file(
        &self,
        response: &mut Response,
        images: &crate::images::Collection,
        scope: FileScope,
    ) {
        let id = self
            .attachments
            .insert((images.key.clone(), images.revision, scope), FILE_SECONDS);
        self.file_cookie(response, images, scope, id);
    }

    fn file_cookie(
        &self,
        response: &mut Response,
        images: &crate::images::Collection,
        scope: FileScope,
        id: Uuid,
    ) {
        let secure = if self.base.starts_with("https://") {
            "; Secure"
        } else {
            ""
        };
        let cookie = format!(
            "{}{}={id}; Path={}; Max-Age={FILE_SECONDS}; HttpOnly; SameSite=Strict{secure}",
            self.cookie_prefix,
            scope.name(),
            scope.path(&images.key)
        );
        response
            .headers_mut()
            .append(header::SET_COOKIE, cookie.parse().unwrap());
    }

    pub fn set_share(&self, headers: &HeaderMap, response: &mut Response, link: Option<i64>) {
        if let Some(old) = self.cookie(headers, "share") {
            self.shares.take(old);
        }
        if let Some(link) = link {
            const AGE: u64 = 8 * 3600;
            self.set(response, "share", self.shares.insert(link, AGE), AGE);
        } else {
            self.set(response, "share", Uuid::nil(), 0);
        }
    }

    pub fn author(&self, headers: &HeaderMap) -> Option<Author> {
        self.sessions.get(self.cookie(headers, "session")?)
    }
    pub fn guest(&self, headers: &HeaderMap) -> Option<Guest> {
        self.guests.get(self.cookie(headers, "guest")?)
    }
    fn forget(&self, headers: &HeaderMap, response: &mut Response) {
        if let Some(id) = self.cookie(headers, "guest") {
            self.guests.take(id);
            self.set(response, "guest", Uuid::nil(), 0);
        }
    }
    pub fn view(
        &self,
        author: Option<&Author>,
        guest: Option<&Guest>,
        next: &str,
    ) -> minijinja::Value {
        let guest = guest.filter(|_| author.is_none()).map(|g| &g.name);
        let providers: Vec<_> = self
            .providers
            .iter()
            .map(|p| minijinja::context! {key=>p.key,label=>p.label})
            .collect();
        minijinja::context! {author,guest,providers,next,encoded=>utf8_percent_encode(next,NON_ALPHANUMERIC).to_string()}
    }
}

// B25. 성공한 페이지 이동과 작성에만 서버 만료 시각과 쿠키 수명을 함께 갱신한다.
pub async fn guest_activity(State(auth): App, req: Request, next: Next) -> Response {
    let id = auth.cookie(req.headers(), "guest");
    let page = matches!(*req.method(), Method::GET | Method::POST);
    let writing = req.method() == Method::POST;
    let mut response = next.run(req).await;
    if let Some(guest) = response.extensions_mut().remove::<Guest>() {
        if let Some(old) = id {
            auth.guests.take(old);
        }
        let ticket = auth.guests.insert(guest, GUEST_SECONDS);
        auth.set(&mut response, "guest", ticket, GUEST_SECONDS);
    } else if let Some(ticket) = id {
        let html = response
            .headers()
            .get(header::CONTENT_TYPE)
            .is_some_and(|v| v.as_bytes().starts_with(b"text/html"));
        if ((page && html && response.status().is_success())
            || (writing && response.status() == StatusCode::SEE_OTHER))
            && auth.guests.refresh(ticket, GUEST_SECONDS)
        {
            auth.set(&mut response, "guest", ticket, GUEST_SECONDS);
        }
    }
    response
}

#[derive(Deserialize)]
struct Return {
    next: String,
}
impl Return {
    fn local(self, blog_url: &str) -> String {
        if (self.next.starts_with(blog_url) || self.next == "/guestbook/")
            && self
                .next
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"/-._%".contains(&c))
        {
            self.next
        } else {
            blog_url.into()
        }
    }
}
type App = State<Arc<Accounts>>;
async fn begin(
    State(auth): App,
    Path(key): Path<String>,
    Query(target): Query<Return>,
) -> Response {
    let Some(p) = auth.providers.iter().find(|p| p.key == key) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let state = Uuid::new_v4();
    let verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let mut url = Url::parse(p.authorize).unwrap();
    url.query_pairs_mut()
        .append_pair("client_id", &p.client)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", &auth.callback(&key))
        .append_pair("scope", p.scope)
        .append_pair("state", &state.to_string())
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256");
    let ticket = auth.flows.insert(
        Flow {
            key,
            state,
            verifier,
            next: target.local(&auth.blog_url),
        },
        600,
    );
    let mut response = Redirect::to(url.as_str()).into_response();
    auth.set(&mut response, "flow", ticket, 600);
    response
}

#[derive(Deserialize)]
struct Callback {
    state: Option<Uuid>,
    code: Option<String>,
}
async fn finish(
    State(auth): App,
    Path(key): Path<String>,
    headers: HeaderMap,
    Query(query): Query<Callback>,
) -> Response {
    let Some(p) = auth.providers.iter().find(|p| p.key == key) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(flow) = auth
        .cookie(&headers, "flow")
        .and_then(|id| auth.flows.take(id))
        .filter(|flow| flow.key == key && Some(flow.state) == query.state)
    else {
        return (
            StatusCode::BAD_REQUEST,
            "로그인 요청이 만료되었거나 일치하지 않습니다.",
        )
            .into_response();
    };
    let Some(code) = query.code else {
        return Redirect::to(&flow.next).into_response();
    };
    let Some(author) = p
        .exchange(&code, &flow.verifier, &auth.callback(&key))
        .await
    else {
        return (
            StatusCode::BAD_GATEWAY,
            "로그인 정보를 확인하지 못했습니다. 다시 시도해 주세요.",
        )
            .into_response();
    };
    if let Some(old) = auth.cookie(&headers, "session") {
        auth.sessions.take(old);
    }
    let ticket = auth.sessions.insert(author, 43200);
    let mut response = Redirect::to(&flow.next).into_response();
    auth.set(&mut response, "flow", Uuid::nil(), 0);
    auth.set(&mut response, "session", ticket, 43200);
    auth.forget(&headers, &mut response);
    response
}
async fn logout(State(auth): App, headers: HeaderMap, Form(target): Form<Return>) -> Response {
    if let Some(id) = auth.cookie(&headers, "session") {
        auth.sessions.take(id);
    }
    let mut response = Redirect::to(&target.local(&auth.blog_url)).into_response();
    auth.set(&mut response, "session", Uuid::nil(), 0);
    auth.forget(&headers, &mut response);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    // B94. Check both deadlines without waiting for the real timer.
    #[test]
    fn b94_image_idle() {
        let auth = Accounts::build("https://example.org", "/blog/", vec![]);
        let images =
            crate::images::Collection::new(Some(Uuid::new_v4()), "guide", "body", true, false);
        let mut response = Response::new(Body::empty());
        auth.grant_file(&mut response, &images, FileScope::Images);
        let cookie = response.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, cookie.parse().unwrap());
        let ticket = auth
            .file_ticket(&headers, &images, FileScope::Images)
            .unwrap();
        let expire = |deadline| {
            auth.attachments
                .0
                .lock()
                .unwrap()
                .get_mut(&ticket)
                .unwrap()
                .0 = deadline
        };
        expire(Instant::now() + Duration::from_secs(5));
        assert!(auth.renew_file(&mut response, &images, FileScope::Images, ticket));
        assert!(
            auth.attachments.0.lock().unwrap()[&ticket].0
                > Instant::now() + Duration::from_secs(1790)
        );
        expire(Instant::now());
        assert!(!auth.renew_file(&mut response, &images, FileScope::Images, ticket));
        assert!(
            auth.file_ticket(&headers, &images, FileScope::Images)
                .is_none()
        );
    }

    // B25. 실제로 30분을 기다리지 않고 만료 직전과 만료 후의 요청을 비교한다.
    #[tokio::test]
    async fn guest_timeout() {
        let auth = Arc::new(Accounts::build("https://example.org", "/blog/", vec![]));
        let app = Router::new()
            .route("/", get(|| async { axum::response::Html("home") }))
            .layer(axum::middleware::from_fn_with_state(
                auth.clone(),
                guest_activity,
            ));
        let ticket = auth.guests.insert(
            Guest {
                name: "Reader".into(),
                delete_hash: "hash".into(),
            },
            10,
        );
        let visit = || {
            app.clone().oneshot(
                Request::get("/")
                    .header(header::COOKIE, format!("blog_443_guest={ticket}"))
                    .body(Body::empty())
                    .unwrap(),
            )
        };
        let before = Instant::now();
        let response = visit().await.unwrap();
        let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(cookie.contains("Max-Age=1800") && cookie.contains("Secure"));
        {
            let mut guests = auth.guests.0.lock().unwrap();
            let (expires, _) = guests.get_mut(&ticket).unwrap();
            assert!(*expires >= before + Duration::from_secs(1800));
            *expires = Instant::now();
        }
        assert!(
            !visit()
                .await
                .unwrap()
                .headers()
                .contains_key(header::SET_COOKIE)
        );
        assert!(auth.guests.get(ticket).is_none());
    }

    // B18. 로컬 응답만 사용하여 두 공급자의 코드 교환과 사용자 이름을 검증한다.
    #[tokio::test]
    async fn account_login() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mock = format!("http://{}", listener.local_addr().unwrap());
        let api = Router::new()
            .route(
                "/token",
                post(|Form(form): Form<HashMap<String, String>>| async move {
                    assert_eq!(form["code"], "test");
                    assert_eq!(form["code_verifier"].len(), 64);
                    r#"{"access_token":"mock"}"#
                }),
            )
            .route(
                "/github",
                get(|| async { r#"{"login":"GitUser","id":42}"# }),
            )
            .route(
                "/google",
                get(|| async { r#"{"name":"GoogleUser","sub":"abc"}"# }),
            );
        let server = tokio::spawn(async move { axum::serve(listener, api).await.unwrap() });
        for (key, label, display) in [
            ("github", "GitHub", "GitUser"),
            ("google", "Google", "GoogleUser"),
        ] {
            let provider = Provider {
                key,
                label,
                authorize: "https://example.org/auth",
                token: format!("{mock}/token"),
                profile: format!("{mock}/{key}"),
                scope: "",
                client: "test".into(),
                secret: "test".into(),
            };
            let auth = Arc::new(Accounts::build(
                "https://example.org",
                "/blog/",
                vec![provider],
            ));
            let routes = auth.routes();
            let login = Request::get(format!("/auth/{key}/login?next=%2Fblog%2Fone%2F"))
                .body(Body::empty())
                .unwrap();
            let result = routes.clone().oneshot(login).await.unwrap();
            let url = Url::parse(result.headers()[header::LOCATION].to_str().unwrap()).unwrap();
            let query: HashMap<_, _> = url.query_pairs().collect();
            assert_eq!(query["code_challenge_method"], "S256");
            let cookie = result.headers()[header::SET_COOKIE]
                .to_str()
                .unwrap()
                .split(';')
                .next()
                .unwrap();
            let guest = auth.guests.insert(
                Guest {
                    name: "Reader".into(),
                    delete_hash: "hash".into(),
                },
                GUEST_SECONDS,
            );
            let callback = || {
                Request::get(format!(
                    "/auth/{key}/callback?code=test&state={}",
                    query["state"]
                ))
                .header(header::COOKIE, format!("{cookie}; blog_443_guest={guest}"))
                .body(Body::empty())
                .unwrap()
            };
            let result = routes.clone().oneshot(callback()).await.unwrap();
            assert_eq!(result.status(), 303);
            assert!(auth.guests.get(guest).is_none());
            assert_eq!(result.headers()[header::LOCATION], "/blog/one/");
            let session = result
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .map(|v| v.to_str().unwrap())
                .find(|s| s.contains("_session="))
                .unwrap();
            assert!(session.contains("HttpOnly") && session.contains("Secure"));
            let mut headers = HeaderMap::new();
            headers.insert(
                header::COOKIE,
                session.split(';').next().unwrap().parse().unwrap(),
            );
            let author = auth.author(&headers).unwrap();
            assert_eq!(author.name, display);
            let store = crate::storage::Store::open(None, None).unwrap();
            let input = crate::storage::Submission {
                name: "Wrong".into(),
                message: "hello".into(),
                ..Default::default()
            };
            store.apply("one", &input, Some(&author), None).unwrap();
            let html=crate::theme::Theme::load(std::path::Path::new("themes/default")).unwrap().render(
                "messages.html",minijinja::context!{messages=>store.messages(Some("one"), Some(&author),None).unwrap(),login=>auth.view(Some(&author),None,"/guestbook/"),blocked=>false}).unwrap();
            assert!(html.contains(display) && html.contains(label) && !html.contains("Wrong"));
            assert_eq!(
                routes.clone().oneshot(callback()).await.unwrap().status(),
                400
            );
            logout(
                State(auth.clone()),
                headers.clone(),
                Form(Return {
                    next: "/blog/".into(),
                }),
            )
            .await;
            assert!(auth.author(&headers).is_none());
        }
        server.abort();
    }
}
