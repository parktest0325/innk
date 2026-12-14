# 편집기와 사이트의 파일 규약

[전체 계획](README.md) · [편집기](im-not-notion.md) · [innk](innk.md)

## 작업 폴더와 프로필

| 항목 | Markdown | Hugo | innk |
| --- | --- | --- | --- |
| 사이트 기준 | Markdown 폴더 | 사이트 루트 | 서버 실행 디렉터리 |
| 글 기준 경로 | 선택한 위치 | 기본 `content/` 또는 TOML의 `contentDir` | TOML의 `content_dir` |
| 새 일반 글 | 본문 | YAML의 `title`, `date`, `draft: true` | YAML의 `id`, `title`, `date`, `visibility: draft` |
| 첨부 | 상대경로 | [`staticDir/글경로.md/`](../implementation/b58.md) 또는 SSH의 `image_path/글경로.md/`, 사이트 루트 기준 URL | `글.assets/` 또는 묶음의 `images/` |
| 공개 상태 | 없음 | 사이트의 `draft` 및 테마 규칙 | `draft`, `private`, `public` |
| 글 식별 | 경로 | 기존 필드와 경로 | 일반 글의 영구 UUID. URL은 이동하면 바뀐다. |

## 서버에 연결하는 방식

1. [공통 연결 메뉴](../implementation/b45.md)는 PC의 `~/.inn_config.json`에서 서버와 로컬 폴더 목록, 마지막 성공 ID를 읽는다. 테스트 패키지는 같은 형식으로 `INN.local.client.json`을 사용한다. 로컬 항목의 `local`에는 루트, 선택적 설정 경로·포트와 단축키를 보관한다.
2. 연결하면 선택한 사이트 설정 폴더(기본값은 SFTP 홈)의 `.inn_server_config.json`에서 `cms_config`를 읽는다. 엔진을 생략한 구형 설정은 Hugo로 유지하고 모르는 엔진은 거부한다.
3. 기존 Hugo 서버는 같은 편집기에서 `hugo_config`로 기존 섹션과 전용 도구를 연다. innk 서버는 `innk_config.base_path` 기준으로 `config_path`의 TOML을 열고 실제 `content_dir`을 결정한다. 글을 열 때 형식을 선택하지 않는다.
4. 로컬 미리보기는 지정한 TOML 또는 루트의 설정으로 판별한다. 설정이 없는 일반 폴더는 Markdown으로 연다. 여러 사이트 설정이 있으면 파일을 지정한다.

서버는 연결 ID마다 사이트 하나를 연다. 같은 SSH 계정의 여러 블로그는 [B63 설정 폴더](../implementation/b63.md)로 구분한다. SSH 정보만 저장할 때는 PC의 목록만 갱신한다. 사이트 또는 단축키를 저장할 때는 연결된 서버의 기존 파일과 비교한 뒤 변경한다.

서버에 저장되는 innk 사이트 설정의 예다. 접속 정보, 공통 비밀번호와 실제 서버 설정 값은 이 객체에 복사하지 않는다.

```json
{
  "cms_config": {
    "engine": "innk",
    "innk_config": { "base_path": "/srv/innk", "config_path": "config.toml" }
  }
}
```

설정의 상대경로는 선택한 사이트 루트 기준이다. 편집기는 지원하지 않는 경로를 임의로 기본 폴더에 대입하지 않는다. 설정 파일과 숨김 경로를 그대로 공개 정보에 복사하지 않는다. 기존 Hugo 섹션, 숨김 경로, archetype과 단축키는 계속 기존 설정을 사용한다.

## 같은 주제의 서로 다른 글

Hugo의 `content/blog/rust.md` 예시다. 기존 사용자 정의 필드와 주석을 보존한다. `bookHidden`은 테마에 따라 메뉴에서 숨기는 데 쓰인다. 이 값을 접근 제어로 해석하지 않는다.

```yaml
---
title: Rust의 소유권
date: 2026-12-13
draft: true
tags: [rust]
bookHidden: true
---
```

innk의 `content/rust.md` 예시다. [실제 파서](../../src/posts.rs)의 필드만 쓴다. 날짜는 연·월·일이며 시리즈 순서는 1부터 시작한다.

```yaml
---
id: 31faf210-9070-494c-94c9-76b07d254338
title: Rust의 소유권
date: 2026-12-13
visibility: draft
tags: [rust]
category: 언어/Rust
series: Rust 입문
series_order: 1
---
```

- `content/rust.md`와 `content/rust/index.md`는 같은 `/blog/rust/`를 만든다. 동시에 두지 않는다. `content/projects/이름.md`는 프로젝트다.
- `private`은 직접 주소로 열 수 있다. 본문을 잠그려면 `protected: true`와 공통 설정을 사용하거나 `password_hash`를 둔다. 개별 해시가 우선한다. 평문 비밀번호를 Markdown에 기록하지 않는다.
- 기존 ID를 편집·이동 중 바꾸지 않는다. 복사본을 새 글로 만드는 경우에만 새 ID가 필요하다. 외부 수정은 저장 직전에 확인하고 사용자에게 알린다.
- Markdown 원문을 기준으로 삼는다. 지원하지 않는 Hugo 메타데이터 형식은 원문으로 편집하고 자동 변환하지 않는다.

## 이미지 편집과 문자

[이미지 도구](../implementation/b59.md)는 `image_syntax`에 따라 innk의 속성, Hugo의 URL 조각, 일반 Markdown의 대체 문구와 제목을 사용한다. [문자 팔레트](../implementation/b60.md)는 모든 사이트에 같은 유니코드 문자를 넣는다.

## 호환 검증

[통합 검사](../../tools/check_workspace.py)에서 임시 폴더 두 곳에 엔진별로 구분되는 제목으로 새 글을 만든다. 원문, 첨부와 ID를 먼저 대조한다. 이어 Hugo를 임시 출력 폴더에 빌드하고 innk에서 `check`와 HTTP 검증을 실행한다. 에디터에서 파일을 읽을 수 있는 것과 서버에서 올바르게 표시되는 것을 각각 확인한다.
