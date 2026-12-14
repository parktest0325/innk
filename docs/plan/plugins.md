# 플러그인 호환 작업표

[전체 계획](README.md) · [기존 플러그인 규약](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/docs/internal/PLUGIN.md) · [실행부](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service.rs)

기존 Python `plugin.json`과 NDJSON 통신, OS cron을 유지한다. 9개 플러그인에 수동 트리거 13개와 예약 트리거 5개가 있으며 등록된 파일 훅은 없다. innk 서버에 스케줄러를 넣지 않는다.

[inn-agent와 기능 분담](agent.md)에서 파일 처리와 플러그인 실행 경계를 확인한다. B53에서 같은 서버의 이미지 복사와 링크 변경분 저장을 처리한다. 기존 이미지 검사·일괄 수정 플러그인은 별도 도구로 유지한다.

## 공통 규칙

- [ ] **PLG-01 · 실행 대상** — 선택 필드 `engines`가 없는 기존 매니페스트는 Hugo 전용으로 해석한다. 빈 목록과 모르는 값으로 다른 엔진을 허용하지 않는다. 실제 실행 시 설치된 매니페스트를 다시 확인한다.
- [ ] **PLG-02 · 인수** — 수동·훅·예약 동작에 `engine`, 사이트 식별자, 루트와 콘텐츠 경로를 넘긴다. 기존 Hugo 입력은 유지한다. 공통 비밀번호 해시와 접속 정보는 전달하지 않는다.
- [ ] **PLG-03 · 실패 처리** — 사이트와 동작별 중복 실행을 방지한다. 예약 실행에서 사용자 입력을 요청하면 실패로 종료한다. 실패한 저장에는 훅을 보내지 않는다.
- [ ] **PLG-04 · 첫 검증** — 이미지 링크 검사에서 정상, 누락, 한글·공백, 너비 속성, 외부 URL을 분류한다. 임시 사이트의 파일 내용이 실행 전후 동일해야 한다.
- [ ] **PLG-05 · 백업** — 콘텐츠·테마·설정과 SQLite 백업을 별도 폴더에 복원해 글 ID, 첨부, 댓글, 조회 수를 확인한다. 운영 cron에는 등록하지 않는다.

## 각 플러그인의 순서

| 작업 | 호환 범위와 조건 |
| --- | --- |
| [verify-image-link](../../../inn/im-not-notion-plugins/verify-image-link/main.py) | 처음 이식할 읽기 전용 작업. 엔진별 이미지 규칙을 검증한다. |
| [blog-backup](../../../inn/im-not-notion-plugins/blog-backup/main.py) | 복원 검증이 끝난 후 innk에 허용한다. |
| [fix-image-link](../../../inn/im-not-notion-plugins/fix-image-link/main.py) | 검사 결과와 변경 미리보기가 일치한 뒤 검토한다. |
| [git-autopush](../../../inn/im-not-notion-plugins/git-autopush/main.py) | 콘텐츠 저장소 범위를 명시하고 설정·DB가 포함되지 않는지 확인한다. |
| [git-autosquash](../../../inn/im-not-notion-plugins/git-autosquash/main.py) | 이력 변경은 별도 테스트 저장소에서만 검토한다. |
| [deploy-theme](../../../inn/im-not-notion-plugins/deploy-theme/main.py) | 엔진마다 다른 설치·검증과 복구 절차가 필요하다. |
| [goatcounter-setup](../../../inn/im-not-notion-plugins/goatcounter-setup/main.py), [remark42-setup](../../../inn/im-not-notion-plugins/remark42-setup/main.py), [wayback](../../../inn/im-not-notion-plugins/wayback/main.py) | 기존 Hugo 전용으로 둔다. innk의 기본 통계·댓글이나 글 형식을 변경하지 않는다. |
