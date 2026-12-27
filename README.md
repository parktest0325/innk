# innk · Rust 마크다운 블로그

`content/`에 글을 저장하면 Rust 서버가 목록, 본문과 RSS를 만듭니다. 글을 열 수 있는지는 서버가 결정합니다. [기능 목록과 구현 위치](docs/features.md)에서 각 기능의 코드와 테스트를 찾을 수 있습니다.

[Hugo와 innk를 함께 관리하기 위한 개발 계획](docs/plan/README.md)에서 im-not-notion, 서버, 플러그인, 테마와 콘텐츠 이전 작업을 추적합니다.

## 실행

프로젝트 루트에서 실행합니다. 빌드한 실행 파일은 `innk`입니다. 기존 `blog` 실행 명령은 `innk serve`로 바꾸세요. 글 주소 `/blog/`, 환경 변수 `BLOG_*`와 SQLite 경로는 그대로 사용합니다.

```powershell
cargo run --locked
```

[홈](http://127.0.0.1:8080/) · [블로그](http://127.0.0.1:8080/blog/) · [프로젝트](http://127.0.0.1:8080/projects/) · [방명록](http://127.0.0.1:8080/guestbook/)

홈에는 최근 글 세 편을 보여줍니다. 블로그 목록과 글 화면에는 왼쪽 글 메뉴가 표시됩니다. [RSS 구독 링크](http://127.0.0.1:8080/rss.xml)는 메뉴의 태그 아래에 있습니다. [메뉴 구현과 테마 수정 방법](docs/implementation/b13.md)을 참고하세요.

`config.toml`이 없으면 [config.example.toml](config.example.toml)을 사용합니다. 설정을 따로 지정하려면 `cargo run --locked -- --config 경로`를 사용하세요. 상대 경로는 실행 디렉터리 기준입니다.

Linux에서 [내장 실행기](docs/implementation/b91.md)를 사용할 때는 사이트 폴더에서 `./innk start --config config.toml`을 실행합니다. 같은 폴더에서 `./innk status`, `./innk restart`, `./innk stop`을 사용하세요. 웹 서버가 비정상 종료되면 자동으로 복구합니다. 로그는 `innk.log`에 기록됩니다. 컨테이너 재시작 시에는 시작 명령을 다시 호출해야 합니다. systemd에서 관리하는 경우 기존 `innk serve`를 유지합니다.

저장소에는 빈 `content/` 폴더와 [테스트용 예제](tools/local_preview/template/innk/content/)를 포함합니다. 기본 경로의 실제 글·첨부, `config.toml`, `data/`는 Git에서 제외됩니다. 글 백업은 별도로 관리하세요.

## im-not-notion에서 편집하기

**두 엔진을 함께 시험하려면** Windows x64에서 `local-test\start.cmd`를 실행합니다. [Hugo](http://127.0.0.1:1313/)와 [innk](http://127.0.0.1:8082/)가 준비되면 테스트 편집기가 열립니다. `stop.cmd`는 두 서버만 종료합니다. [테스트 패키지 사용법](tools/local_preview/template/README.md) · [실행 구조와 검증](docs/implementation/b44.md)

테스트 폴더가 없는 개발 환경에서는 다음 명령으로 새 패키지를 만듭니다. Rust, Node.js, Python 3.11 이상, Windows용 Hugo Extended가 필요합니다. `im-not-notion`과 `im-not-notion-theme` 저장소는 `../inn/` 아래에 두거나 innk와 나란히 두세요. 두 위치에 모두 있으면 `../inn/`을 먼저 사용합니다. 다른 폴더라면 패키지 생성과 `tools/check_workspace.py`에 각각 `--editor 경로 --hugo-theme 경로`를 붙입니다.

```powershell
python tools/local_preview/package.py --plugins ../inn/im-not-notion-plugins --install local-test
python tools/local_preview/check.py
```

`--plugins`에는 [플러그인 저장소](https://git.dongkim.dev/blog/im-not-notion-plugins)의 경로를 지정합니다. 생략하면 소스를 묶지 않고 나중에 INN에서 직접 선택할 수 있습니다. [로컬 즉시 실행](docs/implementation/b57.md)은 각 사이트의 **플러그인**에서 설치 후 **Verify Image Links**, **Backup Now**, [**Deploy Theme**](docs/implementation/b72.md), [**Wayback**](docs/implementation/b73.md) 중 원하는 기능을 누릅니다. PC의 Python 3.11 이상을 권장합니다. Wayback의 웹 수집에는 별도의 monolith 실행 파일이, Git 보관에는 Git과 OpenSSH가 필요합니다. 테스트 편집기의 백업은 `local-test/INN.plugins/<엔진>-<사이트 ID>/data/blog-backup/`에 저장됩니다.

이미 빌드한 두 릴리스를 사용하려면 첫 명령에 `--built`를 붙입니다. 생성한 `target/inn-local-windows-amd64.zip`에는 실행에 필요한 두 테마와 예제가 포함됩니다. 기존 폴더는 덮어쓰지 않습니다.

패키지에 들어가는 `INN.local.exe`는 흑백 아이콘의 릴리스입니다. [빨간 몬스터가 붙은 디버그 빌드](docs/implementation/b76.md)는 `im-not-notion` 저장소에서 `npm run build:debug`로 만듭니다. 개발 서버 없이 쓰려면 `src-tauri/target/standalone-debug/im_not_notion.exe`에 바로가기를 연결하세요. Windows에서는 [앱을 켜 둔 채 다시 빌드](docs/implementation/b198.md)하고 기존 창을 닫은 뒤 같은 바로가기로 새 버전을 엽니다.

[관리 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/docs/guide/WORKSPACES.md) 왼쪽 위에서 **연결 메뉴 → 연결 추가 → SSH 서버**를 엽니다. **사이트** 탭에서 `innk`를 선택하고 실행 폴더(예를 들어 `/srv/innk`)와 설정 경로를 저장하세요. 앱을 다시 실행하면 마지막으로 연결한 항목을 자동으로 엽니다. 기존 Hugo 등록도 사용할 수 있습니다. 같은 SSH 계정에 두 블로그가 있다면 [사이트 설정 폴더](docs/implementation/b63.md)를 연결마다 다르게 지정하세요.

로컬에서는 같은 메뉴에서 **로컬 폴더**를 골라 이 프로젝트 폴더를 등록합니다. 문서 블로그는 **사이트 → 설정 파일**에 `docs/preview.toml`을 지정하세요. 설정이 없는 폴더는 일반 Markdown으로 엽니다. [편집과 저장](docs/implementation/b43.md) · [연결과 자동 로그인](docs/implementation/b45.md) · [검색과 태그](docs/implementation/b46.md) · [폴더 펼치기와 접기](docs/implementation/b77.md) · [드래그앤드롭](docs/implementation/b47.md) · [서버별 설정 예시](docs/plan/profiles.md)

INN 탐색기의 [새 글](docs/implementation/b193.md) 창에는 파일명만 입력해도 됩니다. 왼쪽 폴더 경로를 누르면 위치를 수정할 수 있고 제목을 비우면 확장자 `.md`를 뺀 파일명을 씁니다. [새 폴더](docs/implementation/b194.md)로 만든 innk·Hugo 폴더에는 `_index.md`가 함께 생깁니다.

탭 오른쪽의 [사이트 보기](docs/implementation/b48.md)는 현재 글 주소를 엽니다. 글이 없을 때만 홈으로 이동합니다. 오른쪽에 [글 속성](docs/implementation/b49.md), 공개 범위, 비밀번호 보호와 사이트 보기를 아이콘으로 표시합니다. 마우스를 올리거나 Tab으로 이동하면 설명이 나옵니다. 본문을 더블 클릭해 편집하고 이미지는 붙여넣습니다. 다른 글을 열 때는 [탭마다 편집 상태](docs/implementation/b196.md)를 유지합니다. 기본 5초 간격으로 변경된 글만 저장합니다. 하단 [저장 상태](docs/implementation/b195.md)를 눌러 간격과 [닫을 때 자동 저장](docs/implementation/b197.md)을 설정합니다. `Ctrl+S`로 [저장 창](docs/implementation/b65.md)을 열면 결정을 기다리는 동안 자동 저장이 멈춥니다. 기본 설정에서는 탭을 닫거나 연결을 바꾸거나 앱을 종료할 때 남은 변경 사항을 한 번에 확인합니다.

이미지를 누르면 [정렬, 너비, 대체 문구와 설명](docs/implementation/b59.md)을 편집하거나 파일을 교체할 수 있습니다. innk에서는 [붙여넣은 파일](docs/implementation/b88.md)을 `글이름.assets/` 또는 `index.md` 옆의 `images/`에 저장합니다. 글을 옮기거나 이름을 바꾸면 첨부도 함께 이동합니다. 교체하거나 **본문에서 제거**한 뒤 저장하면 마지막 참조가 사라진 전용 첨부 파일도 지웁니다. [이미지 경로와 캐시](docs/implementation/b94.md)는 글과 프로젝트 모두 문서 UUID를 사용합니다. 첨부 경로가 이미 있으면 INN에서 새 글 이름을 바꿔 주세요. 공개 이미지는 브라우저가 매번 재검증하며 보호·비공개 이미지 권한은 마지막 이미지 열람 후 30분에 만료됩니다. INN의 [첨부 미리보기 캐시](docs/implementation/b95.md)는 현재 글에서만 유지됩니다. 새 Hugo 이미지는 [글별 정적 폴더](docs/implementation/b58.md)에 저장합니다. Hugo의 정적 파일은 공개되므로 보호할 이미지는 innk 글에 첨부하세요.

편집 중 **Ctrl+.** 또는 **⌘+.**나 하단의 웃는 얼굴로 [커서 아래](docs/implementation/b64.md)에서 [이모지와 특수문자](docs/implementation/b60.md)를 검색합니다. 즐겨찾기 → 최근 → 전체 순으로 항목이 있는 탭이 먼저 열립니다. 방향키나 마우스로 고르면 [본문에서 미리 볼 수 있습니다](docs/implementation/b66.md). Enter로 확정하고 Esc로 취소합니다. `:rocket:`은 🚀로 입력됩니다. 코드 블록과 인라인 코드에서는 짧은 이름이 그대로 유지됩니다.

INN에서는 [터미널·원격 파일 탐색기·플러그인 탭](docs/implementation/b67.md)과 글을 오갈 수 있습니다. [왼쪽 도구 버튼의 세로선](docs/implementation/b78.md)은 현재 탭이면 파란색, 열어 둔 다른 탭이면 회색입니다. [다른 사이트의 설정](docs/implementation/b68.md)을 읽는 동안에도 작업 중인 연결이 유지됩니다.

[공개 범위 아이콘](docs/implementation/b80.md)을 누르면 **공개 → 숨김 → 초안 → 공개** 순으로 한 단계씩 저장합니다. [우클릭](docs/implementation/b83.md)으로 상태를 직접 선택할 수 있습니다. 목록과 검색에서 청록색 연필은 초안, 보라색 자물쇠는 공용 비밀번호, 분홍색 자물쇠는 개인 비밀번호를 나타냅니다. 숨김은 주소를 알면 열리고 초안은 주소로도 열리지 않습니다. [검색 노출과 기존 사본](docs/implementation/b81.md)도 확인하세요.

[서버 재시작](docs/implementation/b70.md)은 선택한 innk 또는 Hugo만 대상으로 합니다. INN 미리보기에서는 추가 설정 없이 사용할 수 있습니다. systemd 사용자 서비스 이름은 INN의 해당 원격 사이트 설정에 입력합니다.

INN의 [플러그인 탭](docs/implementation/b71.md)에서 PC와 서버 사이에 원본을 동기화합니다. 원본에 없는 파일은 수신 측에서도 제거되므로 전송 방향을 확인하세요.

[INN 편집기 테마](docs/implementation/b50.md)는 왼쪽 아래 모니터·해·달 아이콘으로 시스템, 밝게, 어둡게를 전환합니다. 파일 아이콘은 탐색기, 돋보기는 연결한 폴더 전체 검색입니다. [`Ctrl+F`의 검색 범위](docs/implementation/b172.md)는 읽을 때는 전체 글, 편집할 때는 현재 글입니다. 편집 중 `Ctrl+H`로 [바꾸기](docs/implementation/b51.md)를 엽니다. 이 설정은 방문자용 블로그에 적용되지 않습니다.

[열린 글 탭](docs/implementation/b185.md)은 제목을 보여 줍니다. 제목이 겹치면 폴더나 파일명이 함께 표시되고 제목이 없으면 파일명이 보입니다. 다른 탭에서 돌아오면 읽던 줄이 다시 보입니다.

읽거나 편집하는 긴 글은 [오른쪽 미니맵](docs/implementation/b61.md)에서 원하는 문단을 클릭하거나 현재 구간을 끌어 이동합니다. 글 영역이 480px 미만으로 좁아지면 기본 스크롤바로 전환합니다.

INN에서 [`Ctrl+W`로 현재 탭을 닫습니다](docs/implementation/b175.md). 하단 상태바의 [일반 모드 스위치](docs/implementation/b179.md)를 누르면 파란 **VIM** 옆에 현재 동작이 표시되고 본문에 [읽기 커서](docs/implementation/b177.md)가 나타납니다. 클릭이나 `h j k l`로 커서를 이동하고 `i`로 글자 앞에, `a`로 뒤에 입력합니다. `Esc`를 누르면 [Vim 일반 모드](docs/implementation/b173.md)인 `NORMAL`로 돌아갑니다. [`:42`로 원문 42번째 줄에 이동](docs/implementation/b176.md)하고 `:w`로 저장 후 읽기 화면으로 돌아갑니다. `:wq`로 저장하고 탭을 닫습니다. [단축키 우선순위](docs/implementation/b174.md)는 이 기기의 앱에 저장됩니다.

읽기 화면에서도 [글자·줄·직사각형을 선택해 복사](docs/implementation/b178.md)할 수 있습니다. `v`, `Shift+V`, `Ctrl+V`로 범위를 정한 뒤 `y`로 복사하세요. 2행에서 `3` → `y` → `↓`를 누르면 2~5행을 복사합니다. `p`와 `P`로 붙여넣는 순간 편집기가 열립니다. 입력 모드의 `Ctrl+V`는 클립보드 붙여넣기입니다.

[코드 블록 편집](docs/implementation/b52.md) 중에는 커서가 있는 블록의 구분자와 언어 이름만 보입니다. 다른 블록은 코드만 보여 줍니다. 읽기 화면에서는 코드를 두 번 클릭해 바로 편집할 수 있습니다. [코드 블록 위아래의 간격](docs/implementation/b171.md)은 반 줄이며, 가로로 스크롤해도 줄 번호는 왼쪽에 남습니다.

[INN의 연결별 도구](docs/implementation/b54.md)는 블로그 종류와 접속 방식에 따라 달라집니다. SSH로 연결하면 터미널과 원격 파일 탐색기를 사용할 수 있습니다. Windows 예제와 SSH에서는 현재 사이트의 innk 또는 Hugo를 재시작할 수 있습니다. [방문 통계](docs/implementation/b74.md)는 innk에서만 열립니다.

[플러그인과 예약](docs/implementation/b55.md)은 SSH의 Hugo·innk에서 공통으로 관리합니다. INN의 **플러그인**에서 [플러그인 저장소](https://git.dongkim.dev/blog/im-not-notion-plugins)의 경로를 입력하고 **폴더 읽기**를 누른 뒤 사이트에 맞는 작업을 설치합니다. 두 엔진 모두 이미지 링크 검사, 백업, 테마 배포와 공개 페이지 보관을 지원합니다. 예약은 서버 계정의 cron이 담당합니다. `crontab`, `flock`과 Python 3.8 이상이 필요하며 innk 백업은 Python 3.11 이상 또는 `tomli`가 필요합니다. 편집기와 블로그를 닫아도 등록한 예약은 남습니다.

[테마 규약](docs/implementation/b56.md)에 따라 `post.html`에서 서버가 보낸 `series_previous`와 `series_next`로 이동 링크를 배치합니다. 공개 범위와 비밀번호 확인은 서버에서 처리합니다.

원격에서 큰 글을 자주 수정할 때는 [INN 원문 캐시와 변경분 저장](docs/implementation/b53.md)을 사용할 수 있습니다. [inn-agent](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/README.md)를 블로그 실행 폴더 바로 아래에 두고 INN **연결 관리 → 사이트**에서 켭니다. 기본 SSH 연결은 SFTP로 동작합니다. 블로그 서버의 HTTP 경로나 설정은 그대로입니다.

## 로컬 핫리로드

`config.toml`의 `[features]` 위에 `hot_reload = true`를 넣고 서버를 한 번 재시작하세요. 루프백 주소에서만 사용할 수 있으며 기본값은 `false`입니다. [문서 미리보기](docs/preview.toml)는 켜져 있습니다.

Markdown, 이미지, 현재 테마의 HTML 및 `theme.toml`을 저장하면 페이지가 자동 갱신됩니다. CSS는 화면 위치를 유지하며 교체합니다. 폼을 작성 중이면 페이지 갱신을 미루고 비밀번호를 제출해 연 글은 자동으로 갱신하지 않습니다. 서버 설정을 바꾸면 재시작이 필요합니다. [동작과 테스트](docs/implementation/b17.md)

## 글 쓰기

`content/일상/산책.md`를 UTF-8로 저장하면 [글 주소](docs/implementation/b15.md)는 `/blog/일상/산책/`입니다. `content/일상/산책/index.md`도 같은 주소가 되므로 한 가지 형식만 쓰세요.

```markdown
---
title: 아침 산책
date: 2026-12-12
visibility: public
tags: [산책, 일상]
---

오늘은 **걸어서** 출근했다.
```

- `title`은 필수입니다. [작성일](docs/implementation/b08.md)은 `date: 2026-12-12`처럼 연-월-일로 입력합니다. 목록과 본문, 보호 글 입력 화면에 표시되고 RSS 발행일로도 쓰입니다. 생략하면 날짜 없이 목록 아래에 표시됩니다.
- `visibility: public`은 목록에 표시하며 `private`은 링크로만 공유합니다. 아직 열 수 없게 하려면 `draft`를 쓰거나 표시 속성을 생략하세요.
- 글을 저장하면 다음 요청부터 반영됩니다. 핫리로드를 켜면 브라우저도 자동 갱신합니다. [`_memo`처럼 밑줄로 시작하는 폴더](docs/implementation/b191.md)도 일반 폴더입니다. `.`로 시작하는 파일과 폴더, `_`로 시작하는 글 파일은 건너뜁니다. `_index.md`는 폴더 설정으로 읽습니다.
- **업데이트 전** 기존 `_` 폴더 안의 글을 확인하세요. 밑줄은 공개를 막지 않습니다. 목록에서만 숨기려면 폴더의 `_index.md`에 `visibility: private`를, 직접 접근까지 막으려면 `visibility: draft`를 지정하세요.
- 다른 글은 `[산책](../일상/산책.md)` 같은 상대 경로로 연결합니다. 비공개이거나 존재하지 않는 글로 향하는 상대 링크는 표시하지 않습니다.
- [이미지](docs/implementation/b19.md)가 많은 글은 `산책/index.md`와 `산책/images/walk.png`를 함께 두고 `![풍경](images/walk.png)`로 연결하세요. 기존처럼 `index.md` 옆에 두어도 됩니다. 단일 `산책.md`는 `![풍경](산책.assets/walk.png)`를 사용합니다. 브라우저는 PNG, JPEG, GIF, WebP, SVG를 [별도 파일 주소](docs/implementation/b87.md)로 요청합니다. 비공개·보호 글의 파일은 글을 열람한 브라우저에서만 열립니다. 외부 HTTPS 이미지는 원래 서버의 공개 범위를 따릅니다.
- [이미지 너비](docs/implementation/b39.md)는 `![풍경](images/walk.png "산책길"){width=80% max-width=480px align=right}`처럼 지정합니다. `align`은 `left`, `center`, `right` 중 하나이며 기본 테마는 단독 이미지의 설명을 아래에 표시합니다. `width`와 `max-width`는 따로 쓸 수 있습니다. 기본 테마는 이미지 비율을 유지하고 본문 폭을 넘지 않게 표시합니다.
- Markdown 제목으로 [목차](docs/implementation/b21.md)를 자동 생성합니다. 테마의 `post.html`에서 `toc`의 `level`, `title`, `id`를 이용해 원하는 위치에 배치하세요.
- [wayback 4.1의 웹 보관](docs/implementation/b181.md)은 공개 URL을 요청해 원문 링크와 HTML을 저장합니다. 글 폴더의 `images/`에도 지원하는 이미지를 저장합니다. innk에서는 직접 링크로 열리는 비공개 글로 시작합니다. 서버의 외부 연결이 제한되면 [이 PC에서 수집](docs/implementation/b183.md)을 선택하세요.
- [회원 전용 페이지](docs/implementation/b184.md)는 **Archive URL → 로그인 정보 (선택)**에 본인의 쿠키나 요청 헤더를 한 번 입력합니다. innk는 직접 링크로 읽을 수 있는 비공개 글로 저장합니다. Hugo는 정적 파일까지 공개되므로 로그인한 글을 저장하기 전에 확인합니다.
- [Git 보관](docs/implementation/b182.md)은 INN의 **Git 보관 설정**에 보관용 SSH 주소를 한 번 입력하고 원본마다 하위 폴더를 지정합니다. 서버 SSH 키와 Git을 사용합니다. **Git 보관 관리**에서 수동 갱신할 수 있고, SSH 예약은 직접 켜면 서버 시각으로 매일 03시 17분에 실행합니다.
- [Wayback 보관본](docs/implementation/b188.md)은 글에서 **보관본 열기**를 누르면 새 탭에 표시됩니다. Wayback 4.2는 `index.md`에 `[보관본 열기](./snapshot.html)`을 쓰고 같은 폴더에 저장된 HTML을 연결합니다. 이미 보관한 INN Wayback v3 파일도 그대로 열립니다. 비공개 글은 글 주소로 먼저 들어가고, 보호 글은 열람 권한이 필요합니다. [큰 파일](docs/implementation/b84.md)도 링크를 열 때만 전송합니다.

## 시리즈

폴더가 달라도 YAML에 같은 `series` 이름을 적으면 [시리즈](docs/implementation/b20.md)로 묶입니다. `series_order`는 선택 항목입니다. 편 번호가 있는 글부터 정렬하고 나머지는 작성일 순으로 표시합니다.

```yaml
series: 기술 글 작성하기
series_order: 1
```

목록과 본문의 시리즈 이름을 클릭해 전체 순서를 확인할 수 있습니다. 본문 아래, 댓글 위에서 같은 시리즈의 [이전 글과 다음 글](docs/implementation/b28.md)로 이동할 수 있습니다. 비공개 글, 보호 글, 프로젝트는 제외됩니다.

## 폴더별 목록과 공개 범위

[Sidewalk](themes/sidewalk/theme.toml)는 [폴더 메뉴](docs/implementation/b167.md)를 처음에 접고 현재 글이나 선택한 폴더의 경로만 펼칩니다. 하위 폴더가 있는 항목에서 폴더 그림을 누르면 접거나 펼치고, 이름을 누르면 글 목록을 엽니다. 기본 테마에서도 `theme.toml`에 `folder_navigation = true`를 설정하면 폴더 단위로 탐색할 수 있습니다.

INN 탐색기에서 **폴더 우클릭 → [폴더 속성](docs/implementation/b163.md)**으로 저장할 수 있습니다. [폴더·글 파일 수와 공개 범위별 개수](docs/implementation/b192.md)도 여기서 확인합니다. **하위 포함**을 끄면 바로 아래 항목만 집계합니다. 폴더 메뉴를 쓰는 사이트에서는 [INN의 블로그 폴더 순서](docs/implementation/b168.md)도 메뉴와 같습니다. 순서나 표시 이름을 저장하면 해당 단계의 탐색기 목록이 바로 갱신됩니다. Hugo와 innk 모두 [폴더 → 일반 글 → 폴더 파일](docs/implementation/b190.md) 순으로 표시합니다. 폴더 이름을 누르면 해당 폴더의 [`_index.md` 원문](docs/implementation/b189.md)이 탭으로 열립니다. 왼쪽 화살표로는 목록만 접고 펼칠 수 있습니다. **섹션 제목 우클릭 → 폴더 설정 파일 표시**를 끄면 이 기기에서 파일 표시와 자동 열기가 함께 꺼집니다. innk 폴더 원문은 직접 저장할 때만 반영합니다. `content/os/_index.md`의 예시는 다음과 같습니다. `index.md`는 기존대로 글입니다.

```yaml
---
title: 운영체제
description: 커널과 사용자 영역에 관한 글
weight: 2
visibility: public
---
```

- [폴더 이름과 순서](docs/implementation/b161.md)는 같은 깊이의 형제끼리 정합니다. `weight`가 작은 폴더가 앞에 오고, 0이거나 생략한 폴더는 뒤에 옵니다. 같은 값이면 표시 이름순입니다. 설정이 없으면 디렉터리 이름을 씁니다.
- `/blog/?folder=os`에서 하위 폴더와 바로 아래 글을 봅니다. 글은 최신순입니다. 전체 글과 폴더 내 검색은 하위 글도 포함합니다. 폴더 메뉴에서는 글마다 `category`를 적을 필요가 없습니다.
- `visibility: private`로 저장하면 [하위 폴더와 글 전체](docs/implementation/b162.md)가 메뉴, 목록, 검색, RSS와 사이트맵에서 빠집니다. 주소를 아는 사람은 글을 열 수 있고, 보호 글에는 비밀번호가 필요합니다. `draft`는 하위 글의 주소로 들어와도 404입니다.
- 폴더 설정을 생략하면 `public`입니다. 상위 폴더와 글 중 가장 제한적인 설정이 적용되며 하위 파일은 바뀌지 않습니다. `_index.md`가 잘못되면 해당 폴더는 초안처럼 처리됩니다. `innk check --config config.toml`로 오류를 확인하세요.

## 카테고리와 태그

`folder_navigation`이 꺼진 테마의 기본 카테고리는 폴더 경로입니다. `content/개발/Rust/소유권.md`와 `content/개발/Rust/소유권/index.md`는 모두 개발 → Rust 메뉴에 표시됩니다. 글의 주소를 바꾸지 않고 분류만 지정하려면 YAML에 다음처럼 적으세요.

```yaml
category: 개발/Rust/메모리
tags: [Rust, 소유권, "C++"]
```

상위 카테고리를 선택하면 하위 글도 표시됩니다. 태그를 선택하면 폴더에 관계없이 같은 태그가 있는 글을 모아 봅니다. 카테고리와 태그는 한 번에 하나씩 선택합니다. 모바일에서는 **카테고리와 태그**를 눌러 메뉴를 여세요.

프로젝트나 글 본문에 `[관련 글](/blog/?category=개발%2FRust)`를 쓰면 도메인을 바꿔도 [카테고리 목록](docs/implementation/b86.md)으로 연결됩니다. 해당 분류에 공개된 일반 글이 없으면 링크와 문구를 표시하지 않습니다.

[테마 설정](themes/default/theme.toml)에서 `category_depth = 3`을 바꾸세요. 핫리로드가 꺼져 있으면 서버를 재시작합니다. `1`은 최상위만, `2`는 두 단계까지, `0`은 전체 깊이를 보여줍니다. 글 위의 전체 경로와 하위 글 수에는 영향을 주지 않습니다.

같은 파일에서 [폴더 접기](docs/implementation/b14.md)를 설정할 수 있습니다. 두 옵션의 기본값은 모두 `true`입니다. 아래처럼 설정하면 현재 글이나 선택한 카테고리의 경로만 펼쳐집니다.

```toml
category_collapsible = true   # false이면 접기 기능 없이 항상 펼침
category_default_open = false # true이면 처음부터 모두 펼침
```

글을 열면 메뉴에서 현재 카테고리를 강조합니다. 표시 깊이를 넘으면 보이는 가장 가까운 상위 카테고리를 강조합니다. 비공개 글은 메뉴와 집계에서 제외합니다. 보호 글은 전체 글 수에는 포함하지만 카테고리와 태그에는 포함하지 않습니다.

## 글 목록 페이지와 태그 더보기

[테마 설정](themes/default/theme.toml)에서 한 페이지에 표시할 글 수와 사이드바에 처음 보여 줄 태그 수를 정합니다. 각 값을 0으로 두거나 생략하면 모두 표시합니다.

```toml
posts_per_page = 10
tag_limit = 8
```

[목록 페이지](docs/implementation/b29.md)를 넘기면 현재 카테고리·태그·시리즈와 검색어가 유지됩니다. [태그 더보기](docs/implementation/b30.md)에서 선택한 태그는 접힌 상태에서도 보입니다.

## 글 검색

[블로그](http://127.0.0.1:8080/blog/) 검색창에 단어를 입력하고 Enter를 누르세요. 예를 들어 `Rust 댓글`은 제목, 태그, 본문에 두 단어가 모두 있는 글을 찾습니다. 카테고리, 태그 또는 시리즈를 먼저 선택하면 해당 목록 안에서 검색합니다. **검색 지우기**를 누르면 선택했던 목록으로 돌아갑니다.

공개 보호 글은 제목만 검색합니다. 비공개 글, 초안과 프로젝트는 검색 대상에서 제외합니다. 별도 설정 없이 사용할 수 있습니다. [검색 동작과 테마 연동](docs/implementation/b26.md)

## 보호 글 비밀번호 설정

INN에서 공통 비밀번호를 쓰려면 글의 자물쇠를 누릅니다. 공통 설정이 없으면 개별 비밀번호를 묻습니다. [자물쇠](docs/implementation/b79.md)를 우클릭해 **공용 비밀번호** 또는 **개인 비밀번호**를 고릅니다. **글 속성 → 개인 비밀번호 설정**에서도 글마다 다른 비밀번호를 지정할 수 있습니다. 비밀번호는 공개 범위와 별개입니다.

지원서에 링크 하나를 넣으려면 **로컬 관리 → 보호 글 공유**에서 관리용 이름, 글 비밀번호, 유효 기간을 입력하고 발급한 주소를 복사합니다. [공유 링크](docs/implementation/b82.md)는 발급 당시 비밀번호가 같은 공개 보호 글과 프로젝트에만 적용됩니다. 주소에 비밀번호를 입력하지 마세요. 방문자는 공유받은 글을 최대 8시간 열람하고, 관리자는 링크별로 취소할 수 있습니다. 기본 관리 주소는 `http://127.0.0.1:8090/shares/`, [문서 테스트](http://127.0.0.1:8091/shares/)는 8091번, [INN 로컬 테스트](http://127.0.0.1:8092/shares/)는 8092번입니다.

### 명령줄에서 설정하기

여러 글을 같은 비밀번호로 보호하려면 서버에서 한 번만 공통 비밀번호를 설정하세요.

```powershell
cargo run --locked -- hash-password --shared
```

출력된 `post_password_hash = "…"` 한 줄을 `config.toml`의 `[features]` 위에 넣고 서버를 재시작합니다. 공통 비밀번호를 사용할 글에는 다음처럼 적습니다.

```yaml
---
title: 개발 노트
visibility: public
protected: true
---
```

글 하나에만 별도 비밀번호를 쓰려면 기존 명령을 사용하세요.

```powershell
cargo run --locked -- hash-password
```

출력된 `password_hash: "…"` 한 줄을 해당 글의 YAML에 넣습니다. **개별 해시가 있는 글에는 개별 비밀번호만 유효합니다.** 공통 비밀번호로 바꾸려면 `protected: true`를 지정하고 개별 해시를 제거하세요. 비밀번호 원문은 파일에 적지 마세요.

공통 설정이 없으면 공통 보호 글은 계속 잠겨 있고 `innk check`에서 오류를 보고합니다. [공통·개별 비밀번호 사용법](docs/implementation/b42.md)을 참고하세요.

| 표시 설정 | 비밀번호 보호 | 목록과 RSS | 글 주소 |
| --- | --- | --- | --- |
| public | 없음 | 제목과 링크 | 본문 |
| public | 있음 | 제목과 링크 | 입력 폼. 올바른 비밀번호로 제출한 응답 또는 유효한 공유 세션에서 본문 표시 |
| private | 없음 | 제외 | 주소를 아는 누구나 열 수 있음 |
| private | 있음 | 제외 | 입력 폼. 비밀번호 확인 후 열림 |
| draft 또는 생략 | 무관 | 제외 | 404 |

글 상단에는 `title`, `date`, `visibility`, `protected`, `password_hash`, `category`, `tags`, `series`, `series_order`, `description`, `og_image`를 사용할 수 있습니다. 서버가 [고유 ID](docs/implementation/b16.md)를 `id` 필드로 추가합니다. 알 수 없는 필드나 형식 오류가 있는 문서는 제외하고 서버 터미널에 경로를 표시합니다. 이전 글을 가져올 때는 먼저 `visibility: draft`로 지정하고 [이전 서버 기능 검토](docs/legacy-review.md)를 참고하세요.

새 글에 `id`를 직접 입력할 필요는 없습니다. 서버가 처음 읽을 때 Markdown에 한 줄을 추가하므로 파일과 폴더에 쓰기 권한이 필요합니다. 발급된 ID를 파일과 함께 저장하세요. 파일을 옮기거나 이름을 바꿀 때는 ID를 유지해야 댓글이 따라갑니다. **기존 글을 복사해 새 글을 만들 때는 복사본의 `id` 줄을 지우세요.** 중복 ID가 있으면 목록 생성이 중단됩니다.

## 기술 글 읽기와 공유

코드 블록의 시작 줄에 언어 이름을 쓰면 서버가 [구문을 강조](docs/implementation/b31.md)합니다. 기본 테마에서 [복사](docs/implementation/b32.md)를 누르면 줄바꿈과 들여쓰기를 유지한 채 코드만 복사합니다. [본문 이미지](docs/implementation/b33.md)는 클릭하거나 키보드로 선택해 확대하고 Esc로 닫습니다.

```rust
fn main() {
    println!("Hello, Rust!");
}
```

배포 시 `base_url`을 외부에서 열 수 있는 주소로 설정하세요. [검색엔진용 정보](docs/implementation/b34.md)와 [Open Graph](docs/implementation/b35.md)는 이 주소를 사용합니다. `/robots.txt`에서 `/sitemap.xml`을 안내합니다. 비공개 글과 보호 글은 사이트맵과 공유 태그에서 제외합니다.

글 맨 위 YAML에 다음 두 줄을 선택적으로 추가할 수 있습니다. 생략하면 첫 문단에서 최대 160자와 테마의 `share.png`를 사용합니다. `og_image`는 외부에서 공개적으로 열리는 HTTPS 주소를 사용합니다.

```yaml
description: 한글과 코드를 함께 쓰는 Markdown 예제입니다.
og_image: https://example.org/cover.png
```

## 댓글, 방명록, 방문 통계

블로그 원댓글에서 **답글 쓰기**를 누르면 [한 단계 답글](docs/implementation/b37.md)을 남길 수 있습니다. 원댓글을 삭제해도 다른 작성자의 답글은 남습니다. 방명록에는 답글이 없습니다.

[스팸 방지](docs/implementation/b36.md)는 같은 연결 IP에서 댓글, 답글, 방명록 작성·수정을 합쳐 최근 60초간 12회까지 허용합니다. 초과 시 429를 반환하며 삭제에는 적용하지 않습니다. 프록시 뒤의 여러 방문자가 같은 한도를 공유할 수 있습니다.

[설정 예시](config.example.toml)에서 기능별로 켜고 끌 수 있습니다. 설정을 변경한 뒤 서버를 재시작하세요. 상단 경로와 포트는 `[features]` 위에 둡니다.

```toml
database = "data/blog.sqlite3"
management_port = 8090
# geoip_db = "data/city.mmdb"
visit_details = false # true이면 상세 방문 기록을 만료 없이 보관
visit_user_agent = "off" # 상세 수집 시 off, bots, all 중 선택
visit_referrer = "origin" # 외부 주소는 origin, path, full 중 선택
visit_map_auto = false # true이면 상세 수집 및 geoip_db 사용 시 서버 외부 IP로 지도 도착점 추정

[features]
comments = true
guestbook = true
visits = true
```

| 기능 | 동작 |
| --- | --- |
| [댓글](docs/implementation/b09.md) | 일반 글에는 즉시 공개합니다. 보호 글에서는 읽기와 등록 시 비밀번호를 확인하고 보호 댓글을 별도 보관합니다. |
| [방명록](http://127.0.0.1:8080/guestbook/) | 내용을 입력하면 바로 공개됩니다. 닉네임은 선택 사항입니다. |
| [글별 조회 수](docs/implementation/b38.md) | `visits = true`로 지역별 통계와 함께 켭니다. 본문을 열 때마다 새로고침을 포함해 1회 집계합니다. 보호 글은 잠금을 풀어야 조회 수가 표시됩니다. |
| [INN 방문 통계](docs/implementation/b74.md) | innk 연결 후 왼쪽 막대그래프 버튼을 누르면 지도와 IP별·페이지별·지역별 내역을 확인합니다. 로컬 PC 또는 SSH 서버의 Python 3과 sqlite3 모듈을 사용합니다. |
| INN의 [댓글·방명록 탭](docs/implementation/b93.md)에서도 관리할 수 있습니다. innk 실행 호스트에 Python 3이 필요하며 `management_port`와 사이트 내부의 상대 경로 `database`를 설정합니다. 원격은 SSH로 접속하므로 관리 포트를 외부에 공개할 필요가 없습니다.

[로컬 관리](http://127.0.0.1:8090/) | 댓글·방명록 삭제와 국가·도시별 및 글별 누적 조회 수 확인. 미리보기용 [별도 관리 화면](http://127.0.0.1:8091/)과 DB를 분리합니다. |

관리는 별도 로그인 없이 같은 컴퓨터에서 접근할 수 있습니다. 관리 포트를 프록시나 터널로 외부에 노출하지 마세요. `management_port`를 생략하면 관리 화면이 열리지 않습니다. 글을 옮길 때 `id`를 유지하면 댓글과 조회 수도 따라갑니다.

INN은 **최근 24시간**부터 보여 줍니다. 기간 메뉴의 **전체 기간**에서 더 오래된 기록을 볼 수 있습니다. 서버의 SQLite에 저장한 기록에는 만료일이 없습니다. 원격 연결에서는 서버에서 조건별 집계를 실행하고 INN은 합계, 지도 지점과 현재 페이지의 상세 기록을 받습니다.

기본값은 IP를 보관하지 않고 누적치만 남깁니다. `visit_details = true`이면 IP 원문, 추정 위치, 시각, 방문 경로, 글 ID와 제목, 요청 시점의 공개 여부, 유입 분류·사이트, 접속 유형과 [활동](docs/implementation/b154.md)을 저장합니다. 비밀번호 실패도 기록하지만 조회 수에 포함하지 않습니다. Windows·Linux 테스트 예제는 상세 수집을 켭니다. 비공개 글의 경로도 들어가므로 DB와 백업의 접근 권한을 관리하세요. 블로그에 직접 입력한 검색어·비밀번호와 쿠키는 통계에 포함되지 않습니다. 이전 누적치로 IP를 복원할 수 없으며 고유 IP 수는 실제 인원과 다를 수 있습니다.

**방문 통계 → 방문 기록 → 접속 유형 → 자동화 추정**에서 [프로그램 이름](docs/implementation/b157.md)을 우클릭해 **필터 추가**를 고르면 해당 프로그램의 기록만 보입니다. 이 이름은 User-Agent를 바탕으로 추정합니다. 이름을 확인할 수 없으면 **자동화 추정**만 표시합니다. [User-Agent 툴팁](docs/implementation/b158.md)을 쓰려면 상세 수집을 켠 사이트에서 `visit_user_agent = "bots"`로 자동화 요청만 저장하거나 `"all"`로 모든 접속 유형을 저장하세요. 기본값 `"off"`에서는 원문을 저장하지 않습니다. 설정 후 서버를 재시작하세요. 원문은 OS·브라우저 버전이나 앱 식별자를 포함할 수 있고 방문 기록과 함께 만료 없이 남습니다.

[국가별 지도와 지역 상세](docs/implementation/b146.md)는 세계 지도에 국가당 한 점을 표시합니다. 국가나 오른쪽 목록을 누르면 행정구역과 실제 방문 좌표별 경로를 볼 수 있습니다. [유입 경로](docs/implementation/b147.md)에서 방문 직전 사이트를 우클릭해 필터로 추가하면 지도와 기록을 함께 좁힐 수 있습니다. 외부 도메인에 마우스를 올리면 [저장된 유입 주소](docs/implementation/b159.md)를 볼 수 있습니다. 도메인을 우클릭해 **필터 추가**를 고르면 같은 호스트의 HTTP·HTTPS 방문이 포트나 경로와 관계없이 함께 표시됩니다.

[방문 기록의 글](docs/implementation/b169.md)을 클릭하면 INN에서 해당 파일을 엽니다. 외부 유입 도메인을 클릭하면 도메인과 경로만 Google에서 검색합니다. IP를 클릭하면 기본 브라우저에서 IPinfo로 그 주소를 조회합니다. 이 두 외부 서비스에는 클릭할 때만 해당 값이 전달됩니다.

[적용한 조건과 검색어](docs/implementation/b170.md)는 INN이 이 기기의 연결별 설정에 저장합니다. 다음에 열면 최근 24시간으로 시작합니다. IP나 글 경로를 필터로 지정하면 설정 파일에 평문으로 남습니다. **필터 초기화**는 해당 연결에 저장한 조건도 지웁니다.

INN 방문 통계의 표, 지도, 지역 목록이나 비밀번호 실패 건수에서 우클릭하거나 `Shift+F10`을 누르면 [포함·제외 필터](docs/implementation/b160.md)를 선택할 수 있습니다. 프로그램 이름, IP, 유입 도메인 등을 제외하면 선택한 기간의 수치와 지도도 함께 갱신됩니다. 설정 변경이나 서버 재시작은 필요하지 않습니다.

상세 수집 시 `visit_referrer = "origin"`은 외부 출처만 보관합니다. `"path"`는 경로까지, `"full"`은 일반 쿼리까지 남깁니다. 알려진 비밀번호와 토큰 매개변수는 가리지만 주소에 검색어와 개인 정보가 남을 수 있습니다. 설정 변경 후 재시작해야 하며 기존 기록에는 경로를 채워 넣지 않습니다.

[INN의 알림 설정](docs/implementation/b151.md)에서 텔레그램이나 HTTPS 웹훅을 추가하고 [알림 규칙](docs/implementation/b152.md)과 문구를 직접 작성합니다. 웹훅은 JSON 본문과 선택적 Bearer 인증을 지원합니다. 새 채널은 기본으로 꺼져 있습니다. 테스트 전송은 꺼진 상태에서도 가능합니다. **방문 알림**을 켜고 저장해야 다음 방문부터 알림이 옵니다. 설정은 서버의 `data/notifications.json`에 저장되며 `config.toml`은 유지됩니다. 이 파일에는 토큰과 수신처가 들어 있으므로 소스 저장소와 배포 파일에서 제외하세요.

**알림 설정**에서 채널별로 [접속 IP와 추정 지역](docs/implementation/b155.md)을 따로 켤 수 있습니다. 기본값은 둘 다 꺼짐입니다. `{{ip}}`는 접속 IP, `{{location}}`은 국가·시도·도시 한 줄, `{{country}}`, `{{region}}`, `{{city}}`는 개별 단위입니다. 지역은 방문 통계에 쓰는 조회 결과만 재사용합니다. 위치를 확인할 수 없으면 `미확인`으로 표시합니다.

**방문 통계 → 방문 기록**에서 잠금 화면, 비밀번호 실패, 비밀번호·공유 권한 열람, 잠금이 없는 비공개·일반 글과 페이지 방문을 나눠 봅니다. **본문 열람 전체 → 비공개 글 → INN 제외**는 [INN에서 직접 연 방문](docs/implementation/b153.md)을 제외하고 잠긴 비공개 글의 열람까지 보여 줍니다. **조건으로 알림 만들기**로 같은 조건을 편집기에 가져오세요. 서버의 `config.toml` 옆 `data` 폴더와 루프백 관리 포트를 사용합니다. 과거에 기록하지 않은 정보는 소급해서 채우지 않습니다. 실패 건수와 페이지 수를 따로 보려면 INN도 함께 업데이트하세요.

INN에서 채널을 저장하거나 삭제하기 전에는 [서버의 텔레그램 설정](docs/implementation/b148.md)을 사용해도 됩니다. `[telegram]` 표에 `events = ["protected_read"]`를 지정하고 `credentials_file = "data/telegram.toml"`에 봇 인증 파일 위치를 적습니다. 파일에는 `bot_token`과 숫자 문자열 `chat_id`를 둡니다. Unix에서는 권한을 `600`으로 제한하세요. 파일 설정을 생략하면 `INNK_TELEGRAM_BOT_TOKEN`과 `INNK_TELEGRAM_CHAT_ID`를 사용합니다. `innk check` 후 재시작하면 비밀번호나 공유 권한으로 보호 본문을 연 경우에만 알림을 보냅니다. 상세 통계 수집을 꺼도 사용할 수 있습니다.

기존 설치를 업데이트하기 전 SQLite를 백업하세요. 이전 `visit_details_days`의 양수는 수집 켬, 0은 끔으로 읽습니다. 두 설정을 동시에 적을 수 없습니다. 처음 시작할 때 남아 있는 기록의 만료 조건을 제거합니다. [이관과 집계 기준](docs/implementation/b74.md)을 참고하세요.

[방문 지도](docs/implementation/b75.md)에서 휠로 확대·축소하고 점이나 국가를 클릭해 지도만 확대할 수 있습니다. 도시 추정에는 운영자가 [DB-IP City Lite](https://db-ip.com/db/download/ip-to-city-lite) MMDB를 직접 받아 `geoip_db`를 지정해야 합니다. INN과 innk에는 위치 DB를 포함하지 않습니다. [지역 집계 방식](docs/implementation/b11.md)을 참고하세요.

[대한민국 상세 지도](docs/implementation/b150.md)는 INN에 포함됩니다. **방문 통계 → 대한민국**에서 도시를 선택하고 구역을 누르거나 휠로 확대하면 읍·면·동 경계가 보입니다. 구역에 마우스를 올리면 전체 지명이 나타납니다. 지도가 표시하는 동 이름은 IP로 추정한 접속지의 정확도를 보장하지 않습니다.

[역방향 프록시를 거친 방문 통계](docs/implementation/b145.md)는 기본으로 TCP 연결 주소를 사용합니다. 프록시가 공개 `Host`와 `X-Forwarded-Proto`를 설정하고 `X-Forwarded-For` 오른쪽에 연결 상대를 추가하는 환경에서는 다음 표를 설정 파일 끝에 추가하세요. `trusted_ips`에는 실제 프록시의 IP만 적습니다.

```toml
[visit_proxy]
trusted_ips = ["127.0.0.1"]
header = "x-forwarded-for"
```

외부에서 백엔드 포트로 직접 접속할 수 없게 제한하세요. 같은 게이트웨이가 프록시와 직접 연결을 모두 중계한다면 프록시에서 전용 헤더를 덮어쓰고 [토큰 검증](docs/implementation/b145.md)을 켤 수 있습니다. 설정을 바꾼 뒤 `innk check --production --config config.toml`로 확인하고 재시작하세요.

`visit_map_auto = true`이면 상세 수집과 MMDB가 켜진 innk가 [ipify](https://www.ipify.org/)로 자기 외부 IP를 확인합니다. 방문자 IP를 외부로 보내지 않습니다. 지도는 추정한 접속지에서 서버로 향하는 경로를 재생합니다. 통신사 위치로 잡히면 지도 아래 **도착 위치**에서 위도·경도를 보정할 수 있습니다. 직접 지정한 값은 해당 기기의 INN에 연결별로 저장됩니다.

## 댓글과 방명록 로그인

닉네임을 생략하면 익명으로 작성됩니다. 삭제 비밀번호를 설정하면 [익명 작성 정보](docs/implementation/b25.md)를 기억해 같은 브라우저에서 댓글과 방명록에 내용만 입력할 수 있습니다. 페이지 이동이나 작성·삭제에 성공할 때마다 30분이 다시 시작됩니다. 기억 중에는 [같은 세션에서 작성한 글을 삭제](docs/implementation/b27.md)할 때도 삭제 비밀번호 입력을 생략합니다. 공용 기기에서는 **기억 해제**를 누르세요.

[계정 로그인 설정](docs/implementation/b18.md)에서 공급자별 콜백 주소를 확인하세요. 아래 환경 변수 쌍을 설정하고 서버를 재시작하면 해당 로그인 버튼이 표시됩니다.

| 공급자 | 서버 환경 변수 | 콜백 경로 |
| --- | --- | --- |
| Google | `BLOG_GOOGLE_CLIENT_ID`, `BLOG_GOOGLE_CLIENT_SECRET` | `/auth/google/callback` |
| GitHub | `BLOG_GITHUB_CLIENT_ID`, `BLOG_GITHUB_CLIENT_SECRET` | `/auth/github/callback` |

### 작성자 수정과 삭제

댓글과 방명록에서 [작성자 권한](docs/implementation/b23.md)은 등록할 때 결정됩니다.

| 작성 방식 | 수정 | 삭제 |
| --- | --- | --- |
| Google 또는 GitHub | 작성한 계정으로 로그인 | 작성한 계정으로 로그인 |
| 삭제 비밀번호를 설정한 익명·닉네임 작성자 | 불가 | 같은 세션에서는 삭제 확인만 누르고, 만료·해제 후에는 삭제 비밀번호 입력 |
| 삭제 비밀번호 없이 익명으로 작성한 기존·신규 글 | 불가 | 관리자에게 요청 |

삭제 비밀번호는 선택 사항입니다. 보호 글의 댓글은 수정·삭제할 때 글 비밀번호도 입력합니다.

### 관리자 작업

[로컬 관리](http://127.0.0.1:8090/)에서 비공개 글을 포함한 모든 댓글과 방명록을 개별 삭제할 수 있습니다. 보호 댓글은 관리 화면에서도 내용이 숨겨집니다. 로그인 계정의 작성 내역이나 차단 기록이 있으면 [작성 계정 관리](docs/implementation/b24.md)가 표시됩니다.

- 차단은 해당 계정의 신규 등록과 수정을 막습니다. 본인 삭제는 계속 허용하며 익명 작성에는 적용되지 않습니다.
- 일괄 삭제는 확인한 계정의 모든 댓글과 방명록을 지웁니다. 보호 글도 포함하며 차단 여부는 변경하지 않습니다.
- 서버를 재시작해도 차단 상태가 유지됩니다. 해제하려면 관리 화면에서 **차단 해제**를 누르세요.

## 프로젝트

기본 설정에서 [INN 탐색기](docs/implementation/b92.md)의 **프로젝트**에는 `content/projects/`가 표시됩니다. 단수형 `content/project/`는 블로그 섹션에 남습니다.

[프로젝트 소개](http://127.0.0.1:8080/projects/)를 추가하려면 [예시](tools/local_preview/template/innk/content/projects/editor.md)처럼 `content/projects/이름.md`를 작성하세요. 제목, 기술 스택(`tags`), Markdown 본문을 카드로 표시합니다. 공개·보호 설정은 글과 같습니다. 프로젝트는 일반 글 목록, 분류와 RSS에 포함되지 않습니다.

[Sidewalk의 홈 카드](docs/implementation/b164.md)는 최근 글 아래에 [`pinned: true`로 고정한 프로젝트](docs/implementation/b166.md)만 목록 순서대로 보여 줍니다. 표시 가능한 핀이 없으면 공개 프로젝트 중 앞에서 최대 3개를 사용합니다. 비공개·초안·보호 프로젝트는 제외합니다.

INN의 **글 속성**에서 **고정**과 **대표 이미지**를 설정할 수 있습니다. [카드 이미지](docs/implementation/b165.md)는 기본으로 본문 첫 첨부 이미지를 사용하며, `cover_image`로 다른 첨부를 선택할 수 있습니다. GIF는 카드가 보이면 원본을 불러와 재생합니다. 소개는 `description`을 우선 사용하며 생략하면 첫 문단에서 가져옵니다.

## 콘텐츠 영역 추가

INN의 **연결 관리 → 수정 → 사이트 → 탐색기 섹션**에서 폴더 경로와 표시 이름, 순서를 정합니다. `blog`, `projects`, `archive` 세 경로를 등록하고 **나머지 글을 기본 폴더에 표시**를 끄면 이 세 섹션만 보입니다. 켜면 따로 구분하지 않은 글이 `.`에 모입니다. [탐색기 설정](docs/implementation/b186.md)은 파일이나 공개 주소를 옮기지 않습니다.

서버에서는 `config.toml` 최상위에 `sections`를 지정합니다. 다음 [전용 폴더 예시](docs/implementation/b187.md)는 일반 글을 `content/blog/`에 모으고 폴더 경로를 그대로 주소에 반영합니다. `content/blog/archive/`에는 자주 읽지 않는 일반 글을 두고, Wayback 플러그인은 `content/archive/`에 저장합니다.

```toml
sections = [
  { id = "blog", label = "블로그", folder = "blog", url = "/blog/" },
  { id = "projects", label = "프로젝트", folder = "projects", heading = "개인 프로젝트", layout = "cards" },
  { id = "archive", label = "아카이브", folder = "archive", url = "/blog/archive/", layout = "blog", menu = false },
]
```

- `folder`는 `content_dir` 기준 상대 경로입니다. `url`은 사이트 경로로 시작과 끝에 `/`를 붙입니다. 위 설정에서 `blog/archive/log/first.md`의 주소는 `/blog/archive/log/first/`입니다. 글을 다른 하위 폴더로 옮기면 기존 주소는 404가 됩니다. 글에 직접 넣은 내부 링크도 새 경로로 수정하세요.
- `menu = false`는 상단 메뉴 표시만 제어합니다. [공개 범위](docs/implementation/b162.md)는 글과 실제 상위 폴더의 `_index.md`에 지정하세요. 비공개 글은 주소를 알면 읽을 수 있습니다.
- `layout = "blog"`인 추가 폴더는 블로그 주소 아래에서 기존 글 화면과 댓글, 검색, RSS 규칙을 사용합니다. `list`는 제목과 작성일, `cards`는 공개 소개까지 표시합니다. [연구·발표 목록 예시](docs/implementation/b156.md)도 참고하세요.
- 설정을 생략하면 기존 블로그와 프로젝트 구성을 유지합니다. `blog.folder`를 생략하거나 `"."`로 지정하면 별도 영역 밖의 글도 블로그에서 읽습니다. 전용 폴더를 지정하면 어느 영역에도 속하지 않는 글은 검사 오류입니다.
- 서버가 파일을 자동 이동하지 않습니다. INN을 먼저 업데이트한 뒤 복사본에서 첨부와 `_index.md`를 포함해 글을 옮기고 `innk check --config config.toml`로 검사하세요. 적용 후 서버를 재시작하고 INN에서 다시 연결하세요.

## 테마 교체

[기본 테마](themes/default)를 `themes/paper` 등으로 복사하고 `config.toml`에서 `theme = "paper"`로 변경한 뒤 서버를 재시작하세요. 이후 HTML과 CSS는 핫리로드로 갱신할 수 있습니다. [템플릿에 전달되는 값](docs/features.md#b02)을 참고하세요.

기본 테마의 `article.js`가 코드 복사와 이미지 확대를 처리합니다. `share.png`는 공유 카드의 기본 이미지입니다. 두 파일 모두 선택 사항이며 변경 시 핫리로드가 적용됩니다.

## 실시간 테마 실행

기존 글과 RSS, 공개 범위는 콘텐츠 엔진이 관리합니다. [테마 엔진](docs/implementation/b96.md)은 HTML과 공개 에셋을 제공하고 [월드 엔진](docs/implementation/b97.md)은 같은 방의 접속자와 오브젝트를 동기화합니다. 월드를 끄면 전용 스레드나 저장 파일이 생기지 않습니다.

월드를 켜면 블로그 DB 경로에 `.world.sqlite3`를 덧붙여 흔적을 저장합니다. 예를 들어 `database = "data/blog.sqlite3"`이면 흔적 파일은 `data/blog.sqlite3.world.sqlite3`입니다. 첫 실행 시 기존 DB의 월드 흔적을 복사합니다. 백업과 이전에는 두 파일을 모두 포함하세요. [전송 형식과 저장 방식](docs/implementation/b100.md)

### 한빛동 마을 탐색과 협동 생존

저장소 루트에서 [마을 예제](examples/sidewalk/config.toml)를 실행합니다. `themes/sidewalk`와 상속 대상인 `themes/default`가 함께 필요합니다. 글과 DB는 예제 전용 폴더와 파일을 사용합니다.

상단의 [INN 픽셀 로고](docs/implementation/b199.md)와 사이트 이름을 누르면 홈이 열립니다. 로고는 마우스, 키보드 포커스와 터치에 반응합니다.

```sh
cargo run --locked -- check --config examples/sidewalk/config.toml
cargo run --locked -- serve --config examples/sidewalk/config.toml
```

[마을 홈](http://127.0.0.1:8086/)을 두 창에서 열고 각각 [서버 접속](docs/implementation/b149.md)을 누르면 같은 마을에 들어갑니다. 홈에서 글만 읽을 때는 게임 서버에 접속하지 않습니다. 사거리 중앙에 가만히 있으면 새로 발각되지 않습니다. 이미 붙은 좀비는 중앙까지 따라옵니다. 처음 들어간 사람은 G로 야구방망이를 줍고 상단 **비상방송 복구**를 누르세요. 한빛슈퍼, 우리약국, 동쪽 정비소의 **길 찾기**를 선택하고 실내에서 G로 부품을 모읍니다. 사거리로 돌아와 송신기 옆에서 G를 누르고 30초를 지키면 90초간 주변이 안전해집니다. [방송 진행과 재도전](docs/implementation/b115.md)

방망이가 이미 사라졌다면 **I → 야구방망이 → 찾으러 가기**를 누르세요. 역할을 나눠 동시에 부품을 모을 수 있습니다. 방송에 성공하면 다음 작전에서는 다른 골목을 탐색합니다. [네 가지 방송 경로](docs/implementation/b121.md)

| 조작 | 동작 |
| --- | --- |
| WASD, 방향키, 드래그 | 실내와 실외 모두 바로 달립니다. [전력질주](docs/implementation/b132.md)는 방향키와 Shift를 함께 누르거나 손가락을 멀리 끌면 됩니다. |
| Enter 또는 입력칸 터치 | 마을 채팅 입력 시작. Enter나 전송 버튼으로 보내면 바로 조작에 복귀. Esc로 입력 중단 |
| 바닥, 건물, 차량 클릭 또는 터치 | 바닥을 찍으면 열린 문을 지나 이동합니다. 건물 지붕을 누르면 길을 찾아 문을 열고 들어갑니다. 차량을 누르면 탑승합니다. |
| E 또는 화면 안내 버튼 | 가까운 [문 열기·닫기](docs/implementation/b134.md), 차량 옆에서 승차, 운전 중 하차. 문짝을 직접 눌러도 됩니다. |
| B 또는 화면 안내 버튼 | [낮은 담과 울타리 넘기, 창 깨기와 창 넘기](docs/implementation/b129.md). 방망이는 두 번, 맨손은 세 번에 유리가 깨집니다. 맨손으로 깨면 오른팔을 다칩니다. |
| G, 물자 선택 | [물자 줍기](docs/implementation/b111.md), [동료 구조](docs/implementation/b114.md), 방송 시작 |
| J, 공격 버튼 | 가까운 [좀비](docs/implementation/b112.md)에게 [맨손 또는 양손 방망이 공격](docs/implementation/b122.md). [누운 좀비](docs/implementation/b139.md)는 [발로 밟거나 내려치기](docs/implementation/b140.md). 길게 누르면 사거리 안에서 반복 |
| Space 또는 우클릭 | [좀비나 동료 밀치기](docs/implementation/b113.md). [붙잡힌 동안](docs/implementation/b131.md)은 방향키나 드래그로 천천히 움직일 수 있습니다. 물리기 전에 키를 뗐다가 다시 눌러 두세 차례 떼어 냅니다. |
| I, 가방 버튼 | [없는 물자 찾기](docs/implementation/b120.md), 물자 사용, 바닥에 놓아 건네기, 방망이 수리, 작전과 조작법 보기 |
| H, 체력 표시 | [신체도](docs/implementation/b123.md)에서 다친 부위 선택, 지혈, 구급상자와 백신 찾기 |
| 1 · 2 · 3 · 4 · 5 | 심한 상처부터 치료 · 기력 회복 · 자명종 설치 · [철사 덫 설치](docs/implementation/b117.md) · [백신 사용](docs/implementation/b124.md) |
| C · Q | [조용히 걷기 전환 · 운전 중 경적으로 유인](docs/implementation/b118.md) |
| V, 채팅 옆 핀 | [10초간 게임 위치 알리기](docs/implementation/b119.md). 채팅의 알림을 누르면 동료가 표시한 곳으로 이동 |
| R | 쓰러진 지 3초 뒤 사거리에서 다시 시작. [감염 사망](docs/implementation/b130.md)은 4초 뒤에 가능합니다. 감염되지 않았다면 동료에게 구조받아 가방과 처치 수를 유지할 수 있습니다. |
| W·S / A·D / Space | 차량 전후진 / 조향 / 제동. 휴대폰에서는 화면 버튼을 함께 누를 수 있습니다. |
| M 또는 미니맵 | 동네 전체 지도 열기와 닫기 |
| +·− / F | 확대·축소 / 전체 화면 전환 |

소리는 기본으로 꺼져 있습니다. 오른쪽 아래 스피커 버튼으로 [거리와 방향을 반영하는 효과음](docs/implementation/b143.md)을 켭니다. 좀비가 가까워질수록 그르렁거림이 커지고 문을 닫으면 소리가 작아집니다. 음소거해도 좀비는 [타격과 유리 파손 소리](docs/implementation/b144.md)를 듣습니다. 맑은 낮의 같은 공간에서 밀치기 6m, 맨손 8m, 방망이 13m, 깨진 창문 21m가 기준입니다. 소리를 낸 뒤에는 정면 시야를 피해서 자리를 옮기세요.

뒤에 있는 좀비를 공격할 때는 [발을 바꿔 디디며](docs/implementation/b141.md) 목표 쪽으로 돌아섭니다. 공격 키를 계속 누르면 거리가 비슷한 좀비끼리는 직전 상대를 우선합니다. 키를 놓았다가 다시 누르면 가장 가까운 상대를 새로 고릅니다. [그림자](docs/implementation/b142.md)는 낮에는 햇빛을, 밤에는 근처 가로등과 상점의 불빛을 따릅니다.

휴대폰에서는 화면을 끌며 다른 손가락으로 공격할 수 있습니다. 이동이나 행동을 시작하면 좀비가 반응합니다. 글 목록으로 내려가면 입력과 추적, 출혈과 감염 타이머를 멈춥니다. 글을 열거나 새로 고치면 연결이 끝나고, 다음 입장 시 빈 가방으로 시작합니다. 부품과 방송은 같은 마을에 공유하며 서버 재시작 때 초기화합니다. 가방·전투·집결 위치는 DB에 저장하지 않습니다.

**들키기 전**에는 C로 소리를 줄일 수 있습니다. [이미 쫓아오는 좀비](docs/implementation/b128.md)를 떼어 내려면 28m 넘게 거리를 벌리세요. 자명종이나 차량 소리로 잠시 유인할 수도 있습니다.

**근접전**에서 밀치면 상대가 짧게 밀려납니다. 연달아 밀면 좀비와 동료 모두 균형을 잃고 넘어질 수 있습니다. 방문자끼리 체력 피해는 없습니다. [공격과 밀치기](docs/implementation/b126.md)를 하는 동안만 속도를 줄이고 동작이 끝나면 곧바로 달립니다.

**은신** 중에도 [좀비의 시야](docs/implementation/b137.md)에 들면 발각됩니다. 정면 120도 안에서 6m까지 보이고 몸을 낮추면 4.2m까지 보입니다. 벽과 닫힌 문은 시선을 가리고 출입할 수 있는 창문은 유리가 남아 있어도 보입니다.

**긁힘과 물림**은 H로 확인합니다. 긁히거나 베인 상처는 출혈이나 염증이 생길 수 있습니다. 물리면 반드시 감염되고 [좀비 손톱 공격](docs/implementation/b138.md)은 5% 확률로 감염을 일으킵니다. 맨손으로 창을 깨다 다친 상처는 제외합니다. 구급상자는 한 곳의 출혈과 염증을 멈춥니다. 좀비 감염은 2분 안에 백신을 써야 합니다. 청록색 십자가를 단 백신 좀비는 처치 시 50% 확률로 백신을 남깁니다. 감염 사망 후에는 구조할 수 없습니다. 다시 시작해도 원래 몸은 좀비로 남습니다.

좀비는 [평소에도 배회합니다](docs/implementation/b133.md). 열린 문을 따라오고, 추격 중 닫은 문은 두드려 부술 수 있습니다. 입구를 지나 한 발 더 옮긴 뒤 문을 닫으세요. 사람이 문턱에 서 있으면 닫히지 않습니다. [창문](docs/implementation/b125.md)도 세 번 충격을 받으면 깨집니다. 창이나 낮은 담을 넘은 좀비는 착지할 때 잠시 비틀거립니다.

한빛동 건물 35채의 1층과 차량 10대를 이용할 수 있습니다. 한 차는 한 사람이 운전합니다. 운전자가 나가면 차가 멈추고 서버를 다시 시작하면 초기 배치로 돌아갑니다. `max_entities`는 마을 예제처럼 612로 설정합니다. 감염으로 변한 좀비는 최대 100마리, 180초까지 남습니다. [마을 배치](docs/implementation/b102.md) · [실내와 길 찾기](docs/implementation/b103.md) · [차량](docs/implementation/b104.md) · [미니맵](docs/implementation/b105.md)

캐릭터의 키는 마을 축척으로 약 1.78m입니다. [보폭과 자세](docs/implementation/b106.md)는 실제 속도에 맞춰 바뀝니다. 열린 문 앞에 서면 외벽과 지붕이 걷히며 거리와 이어진 [건물 내부](docs/implementation/b108.md)가 보입니다. 왼쪽 아래 [마을 채팅](docs/implementation/b107.md)은 반투명하게 고정됩니다. 접속자끼리 한 번에 UTF-8 240바이트까지 주고받을 수 있습니다. 대화는 서버에 저장하지 않습니다.

[시계와 조명](docs/implementation/b109.md)은 오전 9시부터 시작하고 기본 하루는 실제 24분입니다. 시계는 실제 5초마다 `12:00 → 12:05`처럼 5분씩 바뀝니다. [날씨](docs/implementation/b110.md)는 `themes/sidewalk/server/world.lua`에서 `forecast`의 각 행에 종류, 강도 0~100%, 지속 시간(초)을 지정합니다. 맑음, 흐림, 비, 뇌우와 눈을 지원합니다. 브라우저가 비와 눈을 계속 움직이고 웅덩이, 적설과 발자국을 계산합니다. 동작 줄이기를 켜도 눈비는 계속 내리고 번개 섬광은 꺼집니다. `startMinute`, `clockRate`나 `forecast`를 바꾸면 설정을 검사하고 서버를 다시 실행합니다.

`themes/sidewalk/world.toml`에 선언된 `wounds`, `breach`, `encounter`와 `hunt`는 `server/world.lua`와 함께 실행합니다. 바이너리와 테마를 함께 갱신하고 재시작하세요. `python tools/test_outbreak.py`는 양손 동작, 신체도, 백신 획득, 창문과 담 넘기를 실제 브라우저로 확인합니다.

[창문과 문 위치](docs/implementation/b135.md)는 건물 평면도에 맞춥니다. [사람과 차량이 겹치는 순서](docs/implementation/b136.md)와 클릭 판정은 브라우저에서 처리합니다. 릴리스 빌드 후 `python tools/test_depth.py --screenshots target/sidewalk-depth`를 실행하면 낮과 밤, 실내와 실외, 차량 앞뒤를 비교할 수 있는 화면을 저장합니다. `python tools/test_predation.py --screenshots target/sidewalk-predation`은 시야, 감염, 밟기와 내려치기를 검사합니다. `python tools/test_senses.py`는 뒤돌기, 그림자, 소리의 거리감과 두 브라우저에서의 추적을 확인합니다. `cargo test --locked b144`는 서버의 청각 판정을 검사합니다.

`python tools/test_street.py`로 문짝과 바닥 클릭, 터치 전력질주, 두 화면의 배회 좌표와 좀비 침입을 확인합니다. `python tools/test_sidewalk.py --players 100`으로 보행과 동시 접속을, `python tools/test_town.py --screenshots target`으로 [출입·운전·지도](tools/test_town.py)를 임시 서버에서 검사할 수 있습니다. `python tools/test_walk.py`로 보행을, `python tools/test_atmosphere.py --screenshots target`으로 실시간 채팅·실내 전환·시각·날씨를 검증합니다. 장시간 접속 후에도 새 방문자가 입장하는지 확인하려면 [대기 후 재접속 검사](docs/implementation/b102.md#장시간-접속-검사)를 참고하세요.

[생존 규칙과 부하 검증](docs/implementation/b116.md)은 예제의 복사본을 임시 포트에서 실행합니다. Python 3.11 이상, Playwright, Chrome과 websockets를 사용합니다. 서버 성능 측정 도구는 psutil도 필요합니다.

```sh
cargo build --locked --release
cargo test --locked world::scripted::tests::survival
python tools/test_survival.py
python tools/test_gameplay.py --screenshots target
python tools/test_radio_routes.py --screenshots target
python tools/test_survival_load.py --players 100 --seconds 300 --broadcast
python tools/benchmark_sidewalk.py --players 100 --seconds 22
python tools/benchmark_sidewalk_browser.py --players 100 --seconds 11
```

### 옥상 예제

저장소 루트에서 [비 오는 옥상 예제](themes/courtyard/)를 실행하세요. 기본 블로그와 별도의 글 폴더와 DB를 사용합니다.

```sh
cargo run --locked -- check --config examples/world/config.toml
cargo run --locked -- serve --config examples/world/config.toml
```

[예제 홈](http://127.0.0.1:8083/)을 두 창에서 열고 이동한 뒤 꽃 심기와 물 튀기기를 눌러 보세요. `base_url`과 브라우저 주소가 일치해야 합니다. [옥상 설정](examples/world/config.toml)과 [마을 설정](examples/sidewalk/config.toml)에서 [서버 Lua 규칙](docs/implementation/b98.md)을 켰습니다. 운영에서는 직접 확인한 테마에만 허용하세요. NAS의 역방향 프록시는 `/_world/`의 WebSocket 업그레이드와 `Sec-WebSocket-Protocol` 헤더를 전달해야 합니다. [조작 및 테스트 방법](docs/implementation/b99.md)

### 같은 실행 파일에 다른 월드 연결하기

1. 테마 루트의 [world.toml](themes/courtyard/world.toml)에 플레이어와 객체, 입력 명령, 이벤트의 필드와 자료형을 정합니다. [사이트 설정](config.example.toml)의 `max_players`, `tick_rate`, `max_entities`가 상한입니다. 테마에서 각각 더 낮출 수 있습니다.
2. [server/world.lua](themes/courtyard/server/world.lua)에 방별 규칙을 작성합니다. `[world]`에서 `enabled = true`, `allow_scripts = true`로 설정합니다. `database` 경로가 필요합니다.
3. 브라우저에서 `/_world/client.js`의 `WorldCodec`을 가져와 `innk.world.v2`로 접속합니다. 접속할 때 받은 필드 순서와 자료형으로 이후 이진 메시지를 처리합니다. 옥상은 2축 이동에 5바이트, [3축 테스트 테마](tools/fixtures/world-v2/world.toml)는 7바이트를 사용합니다.
4. `innk check --config config.toml`로 확인한 뒤 서버를 재시작합니다. 게임 규칙과 패킷 선언 변경에는 서버 재빌드가 필요 없습니다. 형식표와 Lua는 시작 시 읽습니다. `world.toml`이 없는 기존 테마는 JSON과 `innk.world.v1`을 계속 사용합니다.

[패킷 예시, Lua API, 저장 형식과 검증](docs/implementation/b101.md) · [브라우저 테스트](tools/test_world.py) · [서로 다른 테마의 호환성 검사](tools/test_world_schema.py)

## 성능 측정과 배포 준비

프로젝트 루트에서 실행합니다. [성능 측정](docs/implementation/b40.md)과 [배포 파일 생성](docs/implementation/b41.md)에는 Python 3가 필요합니다.

```text
cargo build --release --locked
python tools/benchmark.py --posts 1000 --rounds 20
cargo run --locked -- check --config docs/preview.toml
cargo run --locked -- check --production --config deploy/config.production.example.toml
python tools/package.py
```

측정 도구는 임시 글과 DB를 사용합니다. 검사 명령은 서버를 시작하거나 글과 DB를 변경하지 않습니다. 운영 검사는 HTTPS 주소, 고정 포트와 핫리로드 비활성화도 확인합니다.

실시간 월드의 [부하 측정 방법](docs/implementation/b100.md)과 [현재 v2 결과](docs/implementation/b101.md)를 확인하세요. Python 3.11 이상 가상 환경에서 아래 명령을 실행하면 Cargo가 계측용 릴리스 빌드를 만들고 임시 로컬 서버의 송수신량과 글 응답 시간을 측정합니다.

```sh
python -m pip install "websockets>=15,<16" "psutil>=6,<8"
python tools/benchmark_world.py --players 100 --seconds 32 --http-rate 5 --modes http move place
```

릴리스 ZIP은 `target/`에 생성됩니다. 현재 플랫폼의 실행 파일과 기본 테마, 빈 콘텐츠 폴더, [운영 설정](deploy/config.production.example.toml), [systemd](deploy/innk.service.example), [Caddy](deploy/Caddyfile.example) 예시가 들어갑니다. 기존 설정과 콘텐츠는 포함되지 않습니다. Linux 서버에는 호환되는 Linux 환경에서 만든 묶음을 사용하세요.

## SSH 테스트 배포

[원격 배포와 편집기 검사](docs/implementation/b62.md)는 전용 Linux 계정에서 Hugo와 innk 예제만 실행합니다. [Windows 테스트 ZIP](docs/implementation/b44.md), 호환되는 Linux용 `innk`·`inn-agent`·`hugo`, Python 3.10 이상과 Paramiko가 필요합니다. 호스트 키를 확인하고 아래 주소와 계정을 바꾸세요.

```text
python -B tools/remote_preview/deploy.py --host preview.example.org --user preview --linux target/linux
python -B tools/remote_preview/deploy.py --host preview.example.org --user preview --check
```

기본값은 `~/inn-remote-test`입니다. 기존 폴더를 교체하지 않습니다. Windows에서 `--editor ../inn/im-not-notion`을 붙이면 Playwright로 실제 앱과 서버 사이의 편집도 검사합니다. 검사가 끝나면 서버를 종료합니다.

[원격 플러그인 검사](docs/implementation/b62.md)는 별도 임시 사이트 두 개에서 테마 교체·백업, Wayback 저장·삭제와 innk 통계를 확인합니다. `--plugins`로 만든 ZIP과 Linux용 monolith도 준비하세요.

다른 PC에서 보려면 서버의 배포 폴더에서 `python3 -B preview.py --innk http://preview.example.org:41880 --hugo http://preview.example.org:41881`을 실행합니다. 내부 8080은 innk, 8081은 Hugo입니다. `python3 -B preview.py --stop`으로 같은 폴더의 미리보기를 종료합니다.

## 배포 전 확인

- `base_url`을 실제 사이트의 루트 주소로 바꾸세요. RSS의 링크와 글 식별자에 사용합니다. 외부 서비스에서는 HTTPS로 접속하도록 구성하세요.
- 파일의 크기와 시간 정보를 보존하는 방식으로 콘텐츠를 교체했다면 서버를 재시작해 글 목록과 검색 캐시를 갱신하세요.
- Markdown 원본에는 본문이 그대로 있습니다. 원본 저장소와 백업은 비공개로 보관하고, 웹에서는 Rust 서버의 응답만 제공하세요. 프로젝트 폴더를 정적 파일 서버로 열지 마세요.
- 이미 독자가 내려받은 본문이나 구독기에 저장된 과거 항목은 공개 설정을 바꿔도 회수할 수 없습니다.

## 구현 문서를 블로그로 열기

[기능별 구현 문서](docs/implementation)를 테스트용 콘텐츠로 사용합니다. 프로젝트 루트에서 다음 명령을 실행하세요.

```powershell
cargo run --locked -- serve --config docs/preview.toml
```

[문서 블로그](http://127.0.0.1:8081/) · [공통 비밀번호 예시](http://127.0.0.1:8081/blog/examples/shared/) · [개별 비밀번호 예시](http://127.0.0.1:8081/blog/examples/locked/) · [RSS](http://127.0.0.1:8081/rss.xml)

예시 비밀번호는 `P@ssw0rd`입니다. [비공개 예시](http://127.0.0.1:8081/blog/examples/private/)는 주소로 직접 열 수 있습니다. [테스트 설정](docs/preview.toml)은 일반 블로그와 포트 및 글 폴더를 분리합니다. 문서를 저장하면 미리보기가 자동으로 갱신됩니다. 서버를 종료할 때는 실행한 터미널에서 Ctrl+C를 누르세요.

## 검증

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

두 엔진의 편집·표시를 함께 확인하려면 `python tools/check_workspace.py`를 실행합니다. Python 3.11 이상, Hugo, Rust 빌드 환경과 두 이웃 저장소가 필요합니다. 위치가 다르면 `--editor 경로 --hugo-theme 경로`로 지정합니다. 임시 사이트에만 글을 쓰고 검사 후 테스트 서버를 종료합니다. `--plugins ../inn/im-not-notion-plugins`를 추가하면 두 엔진에서 실제 플러그인을 수동 실행하고 백업으로 복원한 사이트를 검사합니다.
