//! [B05](../docs/features.md#b05)
use crate::posts::Entry;
use minijinja::{AutoEscape, Environment, context};

pub fn rss(title: &str, base_url: &str, posts: &[&Entry]) -> anyhow::Result<String> {
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| AutoEscape::Html);
    let items: Vec<_> = posts
        .iter()
        .map(|post| {
            let published = post
                .date
                .map(|day| day.format("%a, %d %b %Y 00:00:00 +0000").to_string());
            context! { title => post.title, link => format!("{base_url}{}", post.url), published }
        })
        .collect();
    Ok(env.render_str(include_str!("rss.xml"), context! {title, base_url, items})?)
}
