# INN에서 inn-agent로 옮길 처리

2026-12-14 · [전체 계획](README.md) · [B53 구현·설정·측정](../implementation/b53.md) · [INN 프로토콜](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/README.md) · [기존 플러그인](plugins.md) · [테마 검증](themes.md)

판단 기준은 **편집기가 닫혀 있어도 실행돼야 하는지**, **작업할 파일이 어디에 있는지**, **원본을 바꾸기 전에 어떤 검증과 복구가 필요한지**다. 한 번의 편집 요청으로 끝나고 같은 블로그 폴더 안에서 처리할 수 있는 파일 작업을 에이전트가 맡는다. 운영 중인 SSH 서버나 기존 Hugo 테마·플러그인에는 이번 작업을 배포하지 않았다.

## 이번에 옮긴 작업

| 기존 처리와 확인한 비용 | B53의 처리 | 유지한 경계 |
| --- | --- | --- |
| [글 읽기와 저장](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/mod.rs)에서 저장할 때 원본을 다시 받고 새 원문 전체를 전송했다. [SFTP 교체](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/sftp_file.rs)에서 한 번 더 원문을 검사했다. | 원문과 SHA-256을 연결별로 보관한다. [hash·patch](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/src/main.rs)가 원본과 결과를 확인한다. | INN의 [글 속성 검증](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile/innk.rs), 충돌 안내와 미저장 입력 보존. 일반 SFTP와 폴더는 직접 교체 절차 유지. |
| SSH innk는 검색할 때 글마다 전송이 발생했다. 등록한 Hugo의 [search_content](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/ssh_service.rs)는 `find`, `awk`, `grep`, `xargs`를 조합했다. | [Filter::collect](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/src/search.rs)를 로컬·에이전트에서 공유하고 일치한 줄과 경로만 받는다. | INN이 검색 결과 강조·접기와 선택한 줄 이동을 맡는다. 일반 SSH Hugo는 기존 명령과 SFTP 대체 경로를 유지한다. |
| Hugo [fetch_files_and_weights](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/file_service.rs)가 파일 경로와 `weight`, `date`를 따로 수집했다. | `tree`가 등록된 섹션과 숨김 경로를 탐색해 [머리말 정렬 키](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/src/frontmatter.rs)만 붙인다. | 에이전트가 보낸 경로를 INN에서 검증하고 기존 방식으로 숨김 폴더 병합·정렬을 수행한다. |
| [copy_file_checked](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/file_service/images.rs)가 서버의 이미지를 PC로 받고 같은 서버에 다시 올렸다. | `copy_images`가 중복을 제외한 경로 목록을 받아 [서버 안에서 복사](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/src/images.rs)한다. 다른 이미지의 이름이 같으면 내용 해시를 파일명으로 쓴다. | [image_spans](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/links.rs)와 `sync_refs`가 코드 예제를 제외하고 원문 링크의 정확한 구간만 바꾼다. 미리보기·새 첨부·외부 URL은 별도 처리한다. |
| [플러그인 조회](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service.rs)가 단축키 등록과 저장 훅 확인 때에도 모든 플러그인 파일을 읽고 해시를 계산했다. | INN의 `plugin_listing`이 실제 동기화 비교에만 해시 계산을 요청한다. 시작할 때 글과 플러그인 목록을 순서대로 읽는다. | 플러그인은 사이트 폴더 밖에 있을 수 있다. 훅과 매니페스트는 [INN](../implementation/b55.md), 예약은 서버의 cron이 처리한다. inn-agent를 켜지 않아도 사용할 수 있다. |

## 다음 후보와 선행 조건

아래 항목은 검토 결과이며 이번 버전에 추가한 기능은 아니다.

| 우선순위 | 후보와 근거 | 이관 조건 |
| --- | --- | --- |
| 1 | [verify-image-link](../../../inn/im-not-notion-plugins/verify-image-link/main.py)와 [fix-image-link](../../../inn/im-not-notion-plugins/fix-image-link/main.py)의 `parse_all_image_refs`, `find_md_files`가 INN의 참조 분석·재귀 탐색과 겹친다. | 먼저 읽기 전용 검사에서 누락·외부 URL·코드 예제·너비 속성·한글 경로의 판정이 맞는지 비교한다. 자동 수정은 파일별 기준 해시, 미리보기와 사용자 선택이 필요하다. |
| 2 | [sync_images_on_move](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/file_service/images.rs)가 등록된 Hugo 폴더를 옮기며 하위 Markdown을 SFTP로 순회하고, 실패 시 역순으로 복구한다. | 폴더 전체의 변경 계획과 버전 목록을 확인한 뒤 일부 실패, 응답 유실, 다른 편집자의 새 변경을 모두 복구 테스트한다. 지금은 서버 내부 이미지 복사만 에이전트가 맡고 여러 글의 교체는 기존 절차를 쓴다. |
| 3 | [createContentTree](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts)의 innk 전체 펼치기는 열린 폴더를 차례로 읽는다. | 실제 대형 사이트에서 왕복 횟수를 측정한다. 일괄 조회를 추가한다면 평소에 닫힌 폴더를 읽지 않는 동작과 기존 필터를 유지한다. |

## 에이전트 밖에서 유지할 기능

| 기존 구현 | 담당과 이유 |
| --- | --- |
| Hugo [index.json](../../../inn/im-not-notion-theme/layouts/_default/index.json)과 [Fuse.js 검색](../../../inn/im-not-notion-theme/layouts/partials/search.html) | Hugo의 공개용 색인은 `showMenu` 또는 `showList`를 기준으로 `.Plain`을 담는다. innk는 [공개 검색](../implementation/b26.md), [RSS](../implementation/b05.md), [보호글](../implementation/b42.md)의 노출 규칙을 서버에서 적용한다. 비공개·보호·초안 원문까지 읽는 관리용 검색 결과는 방문자에게 전달하지 않는다. |
| [Remark42 댓글](../../../inn/im-not-notion-theme/layouts/blog/single.html), [방명록](../../../inn/im-not-notion-theme/layouts/guestbook/list.html), [최근 댓글](../../../inn/im-not-notion-theme/layouts/index.html), [GoatCounter 통계](../../../inn/im-not-notion-theme/layouts/_default/baseof.html) | 방문자는 INN이 꺼져 있을 때도 이용한다. 기존 Hugo 연동은 유지한다. innk의 [댓글](../implementation/b09.md)·[방명록](../implementation/b10.md)·[지역 통계](../implementation/b11.md)·[조회 수](../implementation/b38.md)는 innk와 저장소가 관리한다. |
| [이미지 조각 식별자](../../../inn/im-not-notion-theme/layouts/_default/_markup/render-image.html), [사이드바](../../../inn/im-not-notion-theme/layouts/partials/blog/sidebar.html), [목차](../../../inn/im-not-notion-theme/layouts/partials/blog/toc.html) | `#center-w70` 같은 기존 Hugo 표시 속성을 복사 과정에서 보존한다. innk는 [너비](../implementation/b39.md)·[카테고리](../implementation/b06.md)·[목차](../implementation/b21.md)를 해석하고 테마가 배치한다. |
| [Wayback](../../../inn/im-not-notion-plugins/wayback/main.py), [아카이브 화면](../../../inn/im-not-notion-theme/layouts/archive/single.html), [백업·Git·배포 플러그인](plugins.md) | 외부 URL 접속, 외부 서비스 관리, 예약 실행, 저장소 이력 변경과 배포는 기존 관리 도구와 OS의 책임이다. 블로그 폴더의 글 편집 도우미에 임의 명령 실행이나 예약 기능을 넣지 않는다. |
