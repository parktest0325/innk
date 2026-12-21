//! B04, B06, B07, B08, B12, B20, B26, B29, B40. 집계·검색·본문이 같은 공개 범위를 사용한다.
use super::*;
use std::fs;

fn catalog() -> Catalog {
    let dir = tempfile::tempdir().unwrap();
    for (path, title, meta) in [
        ("개발/Rust/z", "Z", "visibility: public\nseries_order: 1"),
        ("개발/Rust/a", "A", "visibility: public\nseries_order: 2"),
        ("개발/b", "B", "visibility: public"),
        ("개발/잠금", "Locked", "visibility: public\nprotected: true"),
        ("개발/숨김", "Private", "visibility: private"),
        ("개발/초안", "Draft", "visibility: draft"),
        ("projects/test", "Project", "visibility: public"),
    ] {
        let file = dir.path().join(format!("{path}.md"));
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let header = format!("title: {title}\ndate: 2026-01-01\ntags: [Rust, Rust]\nseries: Guide");
        fs::write(file, format!("---\n{header}\n{meta}\n---\n본문 {title}")).unwrap();
    }
    Catalog::load(dir.path()).unwrap()
}

fn filter(yaml: &str) -> Filter {
    serde_yaml_ng::from_str(yaml).unwrap()
}

fn titles<'a>(entries: &[&'a Entry]) -> Vec<&'a str> {
    entries.iter().map(|e| e.title.as_str()).collect()
}

#[test]
fn listing_order_and_search_scope() {
    let catalog = catalog();
    let list = |yaml| titles(&catalog.page(&filter(yaml), 0).unwrap().entries);
    assert_eq!(titles(&catalog.entries()), ["A", "Z", "B", "Locked"]);
    assert_eq!(list("category: 개발"), ["A", "Z", "B"]);
    assert_eq!(list("category: 개발/Rust"), ["A", "Z"]);
    assert_eq!(list("tag: Rust"), ["A", "Z", "B"]);
    assert_eq!(list("series: Guide"), ["Z", "A", "B"]);
    assert_eq!(
        titles(&catalog.series(catalog.entries()[0]).posts),
        list("series: Guide")
    );
    assert_eq!(
        catalog
            .collection("projects")
            .map(|p| &p.entry.title)
            .collect::<Vec<_>>(),
        ["Project"]
    );
    assert!(catalog.page(&filter("tag: unknown"), 2).is_none());
    assert!(
        catalog
            .page(&filter("tag: Rust\ncategory: 개발"), 2)
            .is_none()
    );
    assert!(list("category: 개발\nq: missing").is_empty());
    assert_eq!(
        titles(
            &catalog
                .page(&filter("category: 개발\npage: 2"), 2)
                .unwrap()
                .entries
        ),
        ["B"]
    );
    let page = catalog
        .page(&filter("series: Guide\nq: RUST 본문\npage: 2"), 1)
        .unwrap();
    assert_eq!(titles(&page.entries), ["A"]);
    assert_eq!(page.excerpts.len(), 1);
    assert!(page.excerpts[page.entries[0].url.as_str()].contains("본문 A"));
}

#[test]
fn listing_skips_protected_bodies() {
    let catalog = catalog();
    let tag = catalog.page(&filter("q: rust"), 0).unwrap();
    assert_eq!(titles(&tag.entries), ["A", "Z", "B"]);
    assert!(catalog.posts.iter().all(|p| p.search.body.get().is_none()));
    let title = catalog.page(&filter("q: LOCKED"), 0).unwrap();
    assert_eq!(titles(&title.entries), ["Locked"]);
    assert!(title.excerpts.is_empty());
    let body = catalog.page(&filter("q: 본문"), 0).unwrap();
    assert_eq!(titles(&body.entries), ["A", "Z", "B"]);
    assert!(
        catalog
            .get("blog/개발/잠금/")
            .unwrap()
            .search
            .body
            .get()
            .is_none()
    );
}
