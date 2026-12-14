# 두 엔진의 테마 검증 작업표

[전체 계획](README.md) · [편집 파일 규약](profiles.md)

Hugo의 Go 템플릿과 innk의 MiniJinja 템플릿은 각 사이트에서 유지한다. 공통 편집기는 Markdown과 메타데이터를 저장한다. 메뉴 깊이, 접기, 목차 위치와 본문 배치는 테마가 결정한다.

[기능 분담 검토](agent.md)에서 방문자 검색·댓글·통계와 편집기용 원문 처리를 구분한다. 테마가 SSH 에이전트나 관리용 검색 결과에 의존하지 않도록 한다.

- [x] **THEME-01 · 기준 자료** — [기존 설정](../../../inn/hugo-blog2/hugo.toml), [별도 설정](../../../inn/hugo.toml), [테마 예시](../../../inn/im-not-notion-theme/exampleSite/hugo.toml)를 구분한다. 구형 콘텐츠의 `bookHidden`과 새 테마의 `showMenu`·`showList`가 같다고 가정하지 않는다.
- [x] **THEME-02 · 새 글** — 두 프로필에서 만든 글로 제목, 날짜, Markdown 본문, 이미지 링크와 새 주소를 실제 출력에서 확인한다. innk의 [공개 범위 검증](innk.md)을 함께 수행한다.
- [x] **THEME-05 · [B56 공개 범위와 테마 역할](../implementation/b56.md)** — innk의 `Catalog::series`에서 이전·다음 글을 결정하고 기본 테마는 위치와 모양을 담당한다. Hugo는 [공개 카탈로그](https://git.dongkim.dev/blog/im-not-notion-theme/-/blob/master/layouts/partials/catalog.html)를 캐시해 목록, 검색, 피드, 메뉴와 프로젝트에서 재사용한다. [정적 파일 검사](https://git.dongkim.dev/blog/im-not-notion-theme/-/blob/master/tests/check_catalog.py)와 [교체 테마 검사](../../src/tests.rs)로 확인한다.
- [x] **THEME-06 · [B59 이미지 정렬과 설명](../implementation/b59.md)** 두 엔진의 표시 규칙, 기존 플로팅 이미지와 일반 URL 조각을 [Hugo 빌드](https://git.dongkim.dev/blog/im-not-notion-theme/-/blob/master/tests/check_catalog.py)와 [실제 페이지](../../tools/check_workspace.py)에서 검사했다.
- [ ] **THEME-03 · 이전 후보** — [복사본](migration.md)에서 코드 블록, 탭, 접기, 이미지 너비, 섹션과 프로젝트 설명을 대조한다. 표현이 달라진 부분은 원문과 함께 기록한다.
- [ ] **THEME-04 · 선택적 이식** — 실제로 필요한 디자인만 별도 결정한다. 이번 호환 작업에서 두 사이트의 외관을 일괄 변경하지 않는다.

[테마 통합 검사](../../tools/check_workspace.py)는 [앱이 작성한 글](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/render_sites.rs)을 임시 사이트에 저장한다. Hugo에는 별도 테마의 실제 `layouts`, `assets`, `static`을 복사하고 innk에는 기본 테마를 쓴다. 두 페이지의 `datetime`을 원문 작성일과 대조한다. 기존 사이트를 빌드하거나 배포하지 않는다.

| 화면 | Hugo | innk | 검증 관점 |
| --- | --- | --- | --- |
| 홈과 메뉴 | [홈](../../../inn/im-not-notion-theme/layouts/index.html) · [사이드바](../../../inn/im-not-notion-theme/layouts/partials/blog/sidebar.html) | [홈](../../themes/default/home.html) · [분류](../../themes/default/navigation.html) | 메뉴 숨김과 비공개를 분리한다. |
| 목록과 본문 | [목록](../../../inn/im-not-notion-theme/layouts/blog/list.html) · [본문](../../../inn/im-not-notion-theme/layouts/blog/single.html) | [목록](../../themes/default/posts.html) · [본문](../../themes/default/post.html) · [잠금](../../themes/default/unlock.html) | 잠긴 글의 본문, 목차, 첨부, 댓글이 응답에 없는지 확인한다. |
| 이미지 | [렌더 훅](../../../inn/im-not-notion-theme/layouts/_default/_markup/render-image.html) | [렌더러](../../src/markdown.rs) | 너비, 경로와 한글 이름을 비교한다. |
| 프로젝트 | [카드](../../../inn/im-not-notion-theme/layouts/partials/projects/card.html) | [카드](../../themes/default/projects.html) | 기존 전용 필드는 변환 전에 보존 방법을 정한다. |
| 검색·RSS | [JSON](../../../inn/im-not-notion-theme/layouts/_default/index.json) · [RSS](../../../inn/im-not-notion-theme/layouts/_default/rss.xml) | [검색](../../src/web.rs) · [RSS](../../src/feed.rs) | 이전의 전체 본문 색인을 innk에 복사하지 않는다. |
