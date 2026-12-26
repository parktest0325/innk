//! [B82](../../docs/features.md#b82) · Issue and revoke on the loopback router. Redeem on the public site.
use super::*;
use crate::posts::SharedPages;
use axum::routing::post;

impl Blog {
    pub(super) fn shared_pages<'a>(
        &self,
        posts: &'a Catalog,
        headers: &HeaderMap,
    ) -> anyhow::Result<SharedPages<'a>> {
        let Some(id) = self.accounts.share_id(headers) else {
            return Ok(SharedPages::new());
        };
        let keys = self.store.share_keys(id)?;
        Ok(posts.shared_pages(&keys, self.config.post_password_hash.as_deref()))
    }
}

pub(super) fn management() -> Router<Arc<Blog>> {
    Router::new()
        .route("/shares/", get(manage).post(issue))
        .route("/shares/{id}/revoke", post(revoke))
}

pub(super) fn public() -> Router<Arc<Blog>> {
    Router::new()
        .route("/_share/", get(landing).post(redeem))
        .route("/_share/start.js", get(start_script))
        .route("/_share/end", post(leave))
}

fn render(
    blog: &Blog,
    link: Option<&str>,
    titles: &[&str],
    error: Option<&str>,
) -> anyhow::Result<Response> {
    let mut env = minijinja::Environment::new();
    env.add_template("shares.html", include_str!("shares.html"))?;
    let page = env.get_template("shares.html")?.render(context! {
        site_title => blog.config.site_title, links => blog.store.share_links()?,
        persistent => blog.config.database.is_some(), link, titles, error,
    })?;
    let status = if error.is_some() {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    };
    Ok((status, Html(page)).into_response())
}

async fn manage(State(blog): App) -> Response {
    with_posts(blog, |blog, _| render(blog, None, &[], None)).await
}

#[derive(Deserialize)]
struct Issue {
    label: String,
    password: String,
    days: u16,
}

async fn issue(State(blog): App, Form(input): Form<Issue>) -> Response {
    with_posts(blog, move |blog, posts| {
        let label = input.label.trim();
        if label.is_empty() || label.chars().count() > 64 || !(1..=365).contains(&input.days) {
            return render(
                blog,
                None,
                &[],
                Some("이름은 1~64자, 유효 기간은 1~365일로 입력하세요."),
            );
        }
        if input.password.is_empty() {
            return render(blog, None, &[], Some("글 비밀번호를 입력하세요."));
        }
        let Ok(_permit) = blog.checks.try_acquire() else {
            return Ok(StatusCode::TOO_MANY_REQUESTS.into_response());
        };
        let items =
            posts.matching_protected(&input.password, blog.config.post_password_hash.as_deref());
        if items.is_empty() {
            return render(
                blog,
                None,
                &[],
                Some("이 비밀번호가 맞는 공개 보호 글이 없습니다."),
            );
        }
        let token = blog.store.issue_share(label, input.days, &items)?;
        let link = format!("{}/_share/#{token}", blog.config.base_url);
        let titles: Vec<_> = items.iter().map(|(title, _)| *title).collect();
        render(blog, Some(&link), &titles, None)
    })
    .await
}

async fn revoke(State(blog): App, Path(id): Path<i64>) -> Response {
    with_posts(blog, move |blog, _| {
        if !blog.store.revoke_share(id)? {
            return Ok(StatusCode::NOT_FOUND.into_response());
        }
        Ok(Redirect::to("/shares/").into_response())
    })
    .await
}

// This page does not load a theme, analytics, fonts, images or any third-party script.
async fn landing() -> Html<&'static str> {
    Html(include_str!("join.html"))
}

async fn start_script() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        include_str!("join.js"),
    )
}

#[derive(Deserialize)]
struct Redeem {
    token: String,
}

async fn redeem(State(blog): App, headers: HeaderMap, Form(input): Form<Redeem>) -> Response {
    with_posts(blog, move |blog, _| {
        let Some(link) = blog.store.redeem_share(&input.token)? else {
            return Ok((
                StatusCode::FORBIDDEN,
                "유효하지 않거나 만료된 공유 링크입니다.",
            )
                .into_response());
        };
        let mut response = Redirect::to(&blog.config.sections.blog().url).into_response();
        blog.accounts.set_share(&headers, &mut response, Some(link));
        Ok(response)
    })
    .await
}

async fn leave(State(blog): App, headers: HeaderMap) -> Response {
    let mut response = Redirect::to(&blog.config.sections.blog().url).into_response();
    blog.accounts.set_share(&headers, &mut response, None);
    response
}
