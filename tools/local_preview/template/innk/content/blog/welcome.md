---
id: 0c34613e-d4f4-4210-b997-ce072bfc2c71
title: "innk에서 첫 글 편집하기"
date: 2026-12-10
visibility: public
category: 개발/Rust
tags: [innk, Markdown]
description: "저장, 미리보기, 초안과 공개 범위를 확인합니다."
---

## 저장한 결과 확인하기

INN에서 **innk**를 열고 `blog/welcome.md`를 선택하세요. 본문을 두 번 클릭해 수정하고 `Ctrl+S`로 저장하면 로컬 블로그가 갱신됩니다.

## 공개 범위 바꾸기

새 글은 초안으로 시작합니다. `blog/notes/start.md`를 만든 뒤 글 속성에서 **공개**를 선택하면 `/blog/notes/start/`에서 읽을 수 있습니다.

```rust
fn main() {
    println!("Hello, innk!");
}
```

[블로그 목록](/blog/) · [보호 글](/blog/locked/) · [RSS](/rss.xml)
