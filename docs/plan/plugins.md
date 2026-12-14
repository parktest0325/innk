# 플러그인 호환 작업표

[전체 계획](README.md) · [기존 플러그인 규약](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/docs/internal/PLUGIN.md) · [실행부](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service.rs)

기존 Python `plugin.json`과 NDJSON 통신, OS cron을 유지한다. 9개 플러그인에 수동 트리거 13개와 예약 트리거 5개가 있으며 등록된 파일 훅은 없다. innk 서버에 스케줄러를 넣지 않는다.

[inn-agent와 기능 분담](agent.md)에서 파일 처리와 플러그인 실행 경계를 확인한다. B53에서 같은 서버의 이미지 복사와 링크 변경분 저장을 처리한다. 기존 이미지 검사·일괄 수정 플러그인은 별도 도구로 유지한다.

## B55 구현과 확인

[실행 순서와 검증](../implementation/b55.md) · [INN 구현](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/docs/internal/PLUGIN.md) · [Python 호환 목록](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/README.md)

INN의 사이트 설정과 설치본이 실행 범위를 정한다. 기존 예약 5개에는 표시 문구와 독립적인 ID를 부여했다. 서버 도구 유무, 예약 표 읽기 실패, 기존 두 항목 표식, 다른 사이트의 예약, 재등록, 교체 실패, 실행 중복과 사용자 입력 요청을 임시 환경에서 검증했다. 실제 예약을 등록하거나 운영 서버를 변경하지 않았다.

[B62](../implementation/b62.md)의 원격 테스트 계정에서 두 엔진의 `verify-image-link` 설치, 즉시 실행, 결과 조회와 제거를 별도로 확인했다. Hugo의 프로젝트 대표 이미지와 글 첨부가 이름만 같아 중복으로 집계되던 예제를 수정해 다시 검사했다.

## 공통 규칙

- [x] **PLG-01 · 실행 대상** — 선택 필드 `engines`가 없는 기존 매니페스트는 Hugo 전용으로 해석한다. 빈 목록과 모르는 값으로 다른 엔진을 허용하지 않는다. 실제 실행 시 설치된 매니페스트를 다시 확인한다.
- [x] **PLG-02 · 인수** — 수동·훅·예약 동작에 `engine`, 사이트 식별자, 루트와 콘텐츠 경로를 넘긴다. 기존 Hugo 입력은 유지한다. 공통 비밀번호 해시와 접속 정보는 전달하지 않는다.
- [x] **PLG-03 · 실패 처리** — 사이트와 동작별 중복 실행을 방지한다. 예약 실행에서 사용자 입력을 요청하면 실패로 종료한다. 실패한 저장에는 훅을 보내지 않는다.
- [x] **PLG-04 · 첫 검증** — 이미지 링크 검사에서 정상, 누락, 한글·공백, 너비 속성, 외부 URL을 분류한다. 임시 사이트의 파일 내용이 실행 전후 동일해야 한다.
- [x] **PLG-05 · 백업** — 콘텐츠·테마·설정과 SQLite 백업을 별도 폴더에 복원해 글 ID, 첨부, 댓글, 조회 수를 확인한다. 운영 cron에는 등록하지 않는다.

- [x] **PLG-06 · [로컬 즉시 실행](../implementation/b57.md)**에서 Hugo와 innk의 이미지 검사와 백업을 설치·실행하고 실제 앱에서 내려받은 파일을 복원했다. 로컬은 `local_manual`을 선언한 플러그인만 사용하며 예약과 파일 훅을 실행하지 않는다.
- [x] **PLG-07 · [B59 이미지 링크 호환](../implementation/b59.md)** [검사와 정리](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/tests/test_compatibility.py)에서 쿼리·정렬·이스케이프한 제목과 글 경로를 분리하고 참조 중인 파일을 보존했다.
- [x] **PLG-08 · [B71 설치본 동기화](../implementation/b71.md)** 원본과 설치본을 비교하고 양방향 복사, 변경 충돌, 숨김 상태 보존을 [실제 두 서버](../../tools/remote_preview/check_sync.py)에서 검증했다.
- [x] **PLG-09 · [B72 테마 배포](../implementation/b72.md)** 두 엔진의 사전 검증과 교체 실패 복구를 확인했다.
- [x] **PLG-10 · [B73 Wayback](../implementation/b73.md)** 두 엔진의 실제 HTML 보관과 삭제, innk 보호글의 접근 제한을 확인했다.

## 각 플러그인의 순서

| 작업 | 호환 범위와 조건 |
| --- | --- |
| [verify-image-link](../../../inn/im-not-notion-plugins/verify-image-link/main.py) | Hugo·innk에서 사용한다. 엔진별 이미지 규칙과 한글·공백 경로를 읽기 전용으로 검증했다. |
| [blog-backup](../../../inn/im-not-notion-plugins/blog-backup/main.py) | Hugo·innk에서 사용한다. [실행 중인 innk 백업과 복원](../../tools/check_workspace.py)으로 글 ID·첨부·댓글·조회 수를 확인했다. |
| [fix-image-link](../../../inn/im-not-notion-plugins/fix-image-link/main.py) | Hugo 전용. 현재 열린 사이트의 경로만 함께 사용한다. innk 파일 수정은 지원하지 않는다. |
| [git-autopush](../../../inn/im-not-notion-plugins/git-autopush/main.py) | 콘텐츠 저장소 범위를 명시하고 설정·DB가 포함되지 않는지 확인한다. |
| [git-autosquash](../../../inn/im-not-notion-plugins/git-autosquash/main.py) | 이력 변경은 별도 테스트 저장소에서만 검토한다. |
| [deploy-theme](../../../inn/im-not-notion-plugins/deploy-theme/main.py) | Hugo와 innk에서 테마를 개별 검증하고 이전 버전을 보관한다. |
| [goatcounter-setup](../../../inn/im-not-notion-plugins/goatcounter-setup/main.py), [remark42-setup](../../../inn/im-not-notion-plugins/remark42-setup/main.py) | 기존 Hugo 전용으로 둔다. innk의 기본 통계·댓글이나 글 형식을 변경하지 않는다. |
| [wayback](../../../inn/im-not-notion-plugins/wayback/main.py) | Hugo 정적 보관함과 innk 비공개 묶음 글을 지원한다. |
