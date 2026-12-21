# im-not-notion 편집기 작업표

[전체 계획](README.md) · [서버별 파일 규약](profiles.md) · [앱 사용법](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/docs/guide/WORKSPACES.md) · [내부 구조](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/docs/internal/WORKSPACES.md)

## 구현한 구조

[편집기](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/WorkspaceHost.svelte)가 마지막 연결 ID를 넘기고, [Rust 연결 서비스](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/workspace_service.rs)가 해당 폴더나 SFTP 서버의 설정으로 작업을 연다. 추가와 변경은 왼쪽 위 메뉴에서 처리한다.

| 작업 | 공통 코드 | 엔진별 차이 |
| --- | --- | --- |
| 서버 선택 | [설정 서비스](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/config_service.rs)의 `connect_saved_server` | 서버 홈의 `cms_config.engine`을 따른다. 생략된 기존 설정은 Hugo다. |
| 파일 작업 | [Workspace](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/mod.rs)와 [Store](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/store.rs) | [프로필](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile.rs)이 [Hugo](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile/hugo.rs) 또는 [innk](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile/innk.rs)에 경로와 저장 검사를 맡긴다. |
| 편집 | [세션](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/session.ts), [공통 편집기](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [글 속성](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/frontmatter.ts) | 본문과 저장 절차를 공유한다. 등록된 Hugo 사이트에는 기존 섹션 트리와 설치·실행·숨김이 연결된다. SSH 사이트는 엔진별 플러그인을 지원한다. |
| 첨부와 이동 | [첨부 처리](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/assets.rs) | innk는 글에 귀속된 파일을 옮긴다. Hugo의 새 첨부는 글별 정적 경로로 통일하고 기존 공유 링크를 유지한다. |

## 확인한 작업

- [x] **CMS-01 · 기존 설정** — [설정 회귀 테스트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/types/config/cms_config.rs)로 단일 `content_path`, 복수 `content_paths`, 엔진 생략과 미지원 엔진 처리를 확인했다. 변경 전 앱은 Rust 테스트가 없었고 Svelte 검사에서 오류 4개와 경고 5개가 나왔다.
- [x] **CMS-02 · 파일 처리** — [폴더 테스트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs)에서 선택한 루트 안의 Markdown만 다루고 기존 파일과 겹치는 새 경로를 거부했다.
- [x] **CMS-03 · 사이트 규칙** — 등록한 서버의 설정을 적용했다. 로컬은 TOML을 한 번 읽고 판별하며 모호한 설정은 사용자가 파일을 지정하도록 안내한다.
- [x] **CMS-04 · 앱 진입과 전환** — Windows 앱에서 최근 서버 자동 연결, 서버 전환과 로컬 열기를 확인했다. [작업 ID 검사](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/commands/workspace_command.rs)와 [공통 파일 트리](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts)로 이전 응답을 구별한다.
- [x] **CMS-05 · 원격 편집** — [임시 SFTP 테스트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/loopback_sftp.py)에서 두 서버의 같은 상대경로를 열고, 서버 목록 편집과 사이트 저장을 구분했다. 원격 사이트의 추가 필드와 다른 서버의 설정을 보존했다.
- [x] **CMS-06 · 글 편집** — [폼 테스트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs)로 프로필별 필드, YAML 주석, 사용자 정의 값, CRLF를 확인했다. innk 일반 글에는 UUID를 한 번만 붙인다.
- [x] **CMS-07 · 충돌** — 파일 변경·삭제 후 저장, 이동, 첨부를 거부한다. SFTP v3의 교체 실패와 원본 복구를 [원격 테스트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/sftp.rs)에서 확인했다.
- [x] **CMS-08 · 첨부와 이동** — 단일 글과 묶음 글을 옮겨 이미지와 ID를 확인했다. [임시 글 생성](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/render_sites.rs) 후 [실제 두 엔진의 출력](../../tools/check_workspace.py)을 검사한다.

- [x] **CMS-11 · 로컬 테스트 패키지** — [INN.local.exe의 전용 설정](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/local_preview.rs)과 [시작·종료](../../tools/local_preview/template/servers.ps1)를 추가했다. [B44](../implementation/b44.md)와 [검사](../../tools/local_preview/check.py)에서 서버·글 분리, 포트 충돌과 재시작을 확인했다.

- [x] **CMS-12 · [연결 관리](../implementation/b45.md)**에서 SSH, 로컬 블로그, Markdown 폴더를 같은 메뉴에 등록하고 최근 성공 항목을 복원한다.
- [x] **CMS-13 · [검색과 태그](../implementation/b46.md)**에서 본문 일치 줄 이동과 OR·AND 필터를 지원한다.
- [x] **CMS-14 · [파일 트리](../implementation/b47.md)**에서 글과 폴더의 드래그앤드롭, 전체 펼침·접기, 우클릭과 탭 갱신을 공통으로 처리한다.
- [x] **CMS-15 · [현재 글 열기](../implementation/b48.md)**에서 활성 탭의 경로와 저장한 글 속성으로 실제 사이트 주소를 구한다.
- [x] **CMS-16 · [글 속성과 저장 상태](../implementation/b49.md)**에서 탭의 글 작업 버튼은 글 속성만 남기고 하단에 저장 상태와 코드 줄 바꿈을 표시한다.
- [x] **CMS-17 · [편집기 테마](../implementation/b50.md)**에서 탐색기와 검색을 전환하고 탭, 줄 번호, 글 속성, 상태바와 서버 도구에 밝은 색과 어두운 색을 적용한다.
- [x] **CMS-18 · [현재 글 찾기와 바꾸기](../implementation/b51.md)**에서 CodeMirror 검색 패널을 편집기 테마에 맞추고 파일별 검색 결과와 이미지 표시 위치를 검증한다.
- [x] **CMS-19 · [코드 블록 편집](../implementation/b52.md)**에서 커서가 있는 블록만 구분자를 표시하고 긴 글에서 편집을 시작할 때 클릭한 줄의 위치를 유지한다.
- [x] **CMS-20 · [원문 캐시와 원격 변경분 저장](../implementation/b53.md)**에서 해시 확인, 변경 구간 적용, 원격 검색, Hugo 목록과 이미지 복사를 구현한다. [테마·플러그인과 기능 분담](agent.md)에 이관 근거와 보류 항목을 기록한다.
- [x] **CMS-21 · [엔진과 저장소 분리](../implementation/b54.md)**에서 `BlogEngine`, `Storage`와 `ContentTree`를 분리한다. [내부 명령](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/docs/internal/IPC_API.md)을 통일하고 [Windows 전환 테스트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_capabilities.py)로 문서별 필드와 연결별 도구를 검증한다.

- [x] **CMS-09 · 플러그인 연동** — [지원 엔진과 입력](plugins.md)을 확인하고 이미지 검사와 백업을 innk에도 연결했다.
- [x] **CMS-22 · [SSH 플러그인과 서버 예약](../implementation/b55.md)**에서 사이트별 실행 정보, 수동·파일 훅·서버 cron, 고정 예약 ID와 설치 교체를 구현했다.
- [x] **CMS-23 · [로컬 즉시 실행](../implementation/b57.md)**에서 같은 패널로 두 엔진에 설치하고 PC의 Python으로 실행해 백업과 이미지 보고서를 확인했다.
- [x] **CMS-24 · [글별 첨부](../implementation/b58.md)** 로컬과 SSH Hugo의 새 경로를 맞추고 단일 글, 묶음과 폴더 이동을 검사했다.
- [x] **CMS-25 · [이미지 편집](../implementation/b59.md)** 한 화면에서 크기·정렬·설명·교체·제거를 적용하고 [두 엔진의 출력](../../tools/check_workspace.py)을 확인했다.
- [x] **CMS-26 · [문자 팔레트](../implementation/b60.md)** 검색, 최근 사용, 즐겨찾기, 코드 밖 자동완성과 실제 저장 내용을 [Windows 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_inserts.py)에서 검증했다.
- [x] **CMS-27 · [본문 미니맵](../implementation/b61.md)** 읽기와 편집에서 전체 축소판, 현재 구간, 클릭과 드래그 이동을 [실제 Windows 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_minimap.py)으로 확인했다.
- [x] **CMS-28 · [실제 SSH 편집](../implementation/b62.md)** [Windows INN](../../tools/remote_preview/check_editor.py)에서 두 엔진과 `inn-agent`·SFTP 각각의 저장, 이미지 이동, 검색과 버전 충돌을 확인했다.
- [x] **CMS-29 · [원격 사이트 설정 폴더](../implementation/b63.md)** 같은 계정에 등록된 Hugo와 innk의 연결을 분리하고 [앱 재시작](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_multisite.py), 로컬 및 원격 전환과 각 글의 URL을 확인했다.
- [x] **CMS-30 · [커서 아래 이모지와 특수문자](../implementation/b64.md)** 선택 영역, 스크롤, 창 크기와 포커스 복귀를 확인했다.
- [x] **CMS-31 · [INN 확인창과 도구 창](../implementation/b65.md)** 저장·삭제, 파일과 연결 전환, 테마, 플러그인과 서버 도구에 같은 창을 적용하고 [Windows 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_dialogs.py)에서 검증했다.
- [x] **CMS-32 · [이모지 미리보기와 시작 탭](../implementation/b66.md)** 즐겨찾기와 최근 사용의 우선순위, 본문에서의 미리보기, 취소, 실행 취소와 자동 저장을 [Windows 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_inserts.py)에서 확인했다.
- [x] **CMS-33 · [작업 탭과 밝은 화면·어두운 화면](../implementation/b67.md)** 터미널, 원격 파일 탐색기, 플러그인이 글 옆의 탭으로 열립니다. 다른 탭으로 가도 글, 터미널 세션과 원격 폴더가 유지됩니다. 작업 표시줄과 하단 상태 표시줄에는 현재 테마의 회색을 사용합니다. [탭 전환·PTY 종료](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_capabilities.py)
- [x] **CMS-34 · [연결을 유지하는 원격 사이트 설정](../implementation/b68.md)** 연결 관리에서 다른 서버의 사이트 설정이나 단축키를 읽어도 작업 중인 글과 SSH 연결을 유지합니다. 설정을 읽지 못하면 해당 입력 화면에 이유를 표시합니다. [inspect_without_detaching](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_multisite.py)
- [x] **CMS-35 · [숨기기 버튼과 글 목록의 공개 상태](../implementation/b69.md)** 공개 글과 숨긴 글은 같은 버튼으로 전환합니다. innk는 YAML의 visibility를 바꾸고 Hugo는 지정한 숨김 폴더로 이동합니다. 글 목록에 숨김·초안을 표시하고 초안 공개는 글 속성에서만 선택합니다. [실제 공개 응답](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visibility.py)
- [x] **CMS-36 · [선택한 블로그 서버만 재시작하기](../implementation/b70.md)** 왼쪽 전원 버튼에서 현재 연결의 innk 또는 Hugo만 재시작합니다. Windows 예제와 원격 미리보기는 기존 포트와 실행 옵션을 유지합니다. 서버 파일과 다른 사이트의 프로세스를 보존합니다. [INN 버튼](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_restart.py)
- [x] **CMS-37 · [플러그인 원본과 설치본 동기화](../implementation/b71.md)** 플러그인 탭에서 원본과 설치본을 비교합니다. 양방향 전송 전에 덮어쓸 대상을 확인하고 두 폴더를 다시 대조합니다. 한쪽에서 삭제한 일반 파일은 동기화하고 숨김 파일과 사용 설정은 각 위치에 남깁니다. [변경 중단·양방향 복사](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_plugins.py)
- [x] **CMS-38 · [사이트별 테마 배포와 복구](../implementation/b72.md)** 플러그인 탭에서 Deploy Theme를 실행하면 열린 사이트의 테마를 같은 엔진으로 검증하고 교체한다. Git 관리 여부를 확인하고 기존 파일은 사이트 밖에 보관한다. [Windows 양쪽 엔진](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_deploy_theme.py)
- [x] **CMS-39 · [Wayback 페이지 보관과 관리](../implementation/b73.md)** 플러그인에서 공개 URL을 단일 HTML로 보관한다. Hugo는 기존 보관함과 정적 페이지로, innk는 비공개 묶음 글로 생성한다. 선택한 글과 보관본만 삭제한다. [Windows 실행](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_wayback.py)
- [x] **CMS-40 · [INN에서 방문 지도와 IP별 기록 보기](../implementation/b74.md)** innk에서 왼쪽 방문 통계 버튼을 누르면 접속 국가와 도시 지도, 고유 IP 수, 페이지·본문 조회 수와 방문 기록을 확인합니다. IP와 경로 보관은 기본으로 꺼져 있으며 과거 글별·지역별 누적치도 볼 수 있습니다. [통계 화면](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visits.py)
- [x] **CMS-41 · [방문 지도에서 접속지와 서버 사이의 경로 보기](../implementation/b75.md)** 최근 24시간 표시와 기한 없는 보관을 분리했습니다. 서버 외부 IP 추정, 기기별 좌표 보정, 경로 재생, 휠 확대·축소와 이동을 지원합니다. [지도 검사](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/visit-map.test.mjs)
- [x] **CMS-42 · [INN 디버그 빌드 아이콘](../implementation/b76.md)** Windows 디버그 빌드의 실행 파일과 창에만 빨간 폴더 몬스터를 표시합니다. [두 빌드 비교](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_icons.py)
- [x] **CMS-43 · [INN 탐색기에서 폴더 펼치기와 접기](../implementation/b77.md)** 폴더를 선택하면 펼치고 같은 폴더를 다시 누르면 접습니다. 화살표는 선택을 바꾸지 않습니다. [실제 편집기 검사](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py)
- [x] **CMS-44 · [INN 왼쪽 도구 버튼에서 열린 탭 확인하기](../implementation/b78.md)** 도구 버튼 옆에 현재 탭은 파란 선, 열려 있는 다른 탭은 회색 선을 표시합니다. [테마와 탭 전환 검사](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_capabilities.py)
- [x] **CMS-45 · [INN 자물쇠와 보호 글 표시](../implementation/b79.md)** 공통·개별 비밀번호 설정과 해제, 탐색기와 검색 결과의 보호 표시, [변경분 전송 확인](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_agent.py)
- [x] **CMS-46 · [공개·숨김·초안 바로 선택](../implementation/b80.md)** 하나의 아이콘으로 원하는 상태를 직접 선택합니다. [원격 저장과 공개 응답](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visibility.py)
- [x] **CMS-47 · [상태 순환과 잠금 종류 선택](../implementation/b83.md)** 왼쪽 클릭으로 공개 범위를 바꾸고 우클릭으로 공개 범위나 잠금 종류를 고릅니다. [탐색기·검색 결과](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/PostLabel.svelte)와 [실제 앱 검사](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visibility.py)

## 후속 판단

- [ ] **CMS-10 · Hugo 전용 작업 정리** — 공통 편집기에 중복되던 읽기·저장·이미지 첨부 명령은 제거했다. 구형 Hugo 섹션 생성, 숨김, 이동, 이미지 참조 동기화는 실제 사용자 사이트에서 호환성을 확인하기 전까지 유지한다.

Windows 앱과 임시 로컬 사이트·루프백 SSH에서 검증했다. Linux 실행 파일은 WSL x86-64와 QEMU ARM64에서 별도로 확인했다. 전용 SSH 테스트 계정에서 두 엔진의 이미지 검사 플러그인도 수동으로 실행했다. 운영 서버 변경, 설치 마법사와 cron 등록은 이번 검증 범위에서 제외했다.
