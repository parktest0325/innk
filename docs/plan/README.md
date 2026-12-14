# im-not-notion과 innk 개발 계획

2026-12-14 개정 · [현재 서버 기능](../features.md) · [파일 규약](profiles.md)

**목표는 im-not-notion 한 곳에서 Hugo 사이트와 innk 사이트를 각각 열고 글을 관리하는 것이다.** 기존 Hugo 글은 변환 없이 계속 편집한다. innk는 편집 앱이 없어도 Markdown만으로 실행된다. 두 사이트를 자동 동기화하지 않는다.

**연결한 사이트가 글 규칙을 결정한다.** 편집기에서 마지막으로 연 서버에 로그인하거나 폴더를 복원한다. 왼쪽 위 메뉴로 SSH 서버와 폴더를 함께 등록하고 관리한다.

## 무엇을 어디에서 바꾸는가

| 프로젝트 | 책임 | 계획 |
| --- | --- | --- |
| [im-not-notion](https://git.dongkim.dev/blog/im-not-notion) | 로컬·SFTP 파일 작업, 글 목록, 편집, 저장 충돌 처리. 프로필이 글 형식과 첨부 규칙을 제공한다. | [편집기](im-not-notion.md) |
| [inn-agent](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/README.md) | SSH로 요청받은 블로그 폴더 안에서 원문 검증과 파일 처리를 맡고 종료한다. | [구현과 역할 검토](agent.md) |
| [innk](../../) | Rust 바이너리, Markdown 해석, ID와 URL, 공개 범위, 검색·RSS, 댓글·조회 수, 렌더링 | [서버](innk.md) |
| [im-not-notion-plugins](../../../inn/im-not-notion-plugins/) | 사이트 단위 Python 작업, 수동 실행과 OS cron | [플러그인](plugins.md) |
| [Hugo 테마](../../../inn/im-not-notion-theme/)와 [innk 테마](../../themes/default/) | 메뉴, 본문, 모바일 화면과 엔진별 템플릿 | [테마](themes.md) |
| [hugo-blog2](../../../inn/hugo-blog2/) | 기존 사이트와 비교 기준. 원본을 유지한다. | [선택적 이전](migration.md) |

## 순서와 완료 기준

| 단계 | 확인할 결과 | 상태 |
| --- | --- | --- |
| 0. 기준선 | 기존 설정, 테스트와 콘텐츠 수량을 기록하고 원본을 보호한다. | 조사 완료 |
| 1. 이름과 규약 | `innk serve`, `innk check`, `innk hash-password`와 배포 예시를 확인한다. URL·DB·기존 설정은 유지한다. | 완료 · [검증](innk.md) |
| 2. 편집 기반 | 로컬과 SFTP를 분리하고 Markdown·Hugo·innk 프로필의 생성·읽기·저장·충돌 동작을 검사한다. | 완료 · [파일 테스트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs) |
| 3. 편집 화면 | 앱에서 서버를 전환하고 초안 작성 → 메타데이터 변경 → 이미지 첨부 → 저장 → 재열기 → 이동을 확인한다. | 완료 · [편집기 작업표](im-not-notion.md) |
| 4. 호환 검증 | 앱 코드가 만든 파일을 실제 Hugo와 innk로 읽고 주소, 본문, 이미지, 공개 범위를 검사한다. | 완료 · [통합 검사](../../tools/check_workspace.py) |
| 5. 원격 편집 | 글 버전 검사와 변경분 저장, 검색, Hugo 목록과 같은 서버 이미지 복사를 구현한다. | 완료 · [B53](../implementation/b53.md) · [기능 분담](agent.md) |
| 6. 편집기 구조 | 엔진과 저장소를 분리하고 트리 명령, 글 속성, 연결별 서버 도구를 검증한다. | 완료 · [B54](../implementation/b54.md) |
| 7. 플러그인 | [B55](../implementation/b55.md)로 서버 예약·수동·훅을 통일하고 innk 이미지 검사와 백업 복원을 검증한다. | 완료 |
| 8. 테마 | [B56](../implementation/b56.md)으로 공개 범위, 검색과 시리즈 순서를 검증한다. | 완료 |
| 9. 로컬 즉시 실행 | [B57](../implementation/b57.md)로 두 사이트의 설치와 수동 실행, 다운로드, 백업 복원을 확인한다. | 완료 |
| 10. 글 작성 | [글별 첨부](../implementation/b58.md), [이미지 배치와 설명](../implementation/b59.md), [유니코드 문자 입력](../implementation/b60.md)을 두 엔진과 Windows 앱에서 확인한다. | 완료 |
| 11. 글 탐색 | [B61 본문 미니맵](../implementation/b61.md)에서 글의 모양과 현재 위치를 확인하고 읽기와 편집에서 이동을 검증한다. | 완료 |
| 12. 원격 배포 검사 | [B62](../implementation/b62.md)에서 전용 SSH 계정으로 Linux 배포와 Windows INN의 Hugo·innk 편집을 검증한다. | 완료 |
| 13. 연결 저장 | [B63](../implementation/b63.md)으로 같은 SSH 계정의 두 사이트를 로컬 목록에 함께 저장하고 재시작을 확인한다. | 완료 |
| 14. 편집 도구와 확인창 | [커서 위치의 이모지 창](../implementation/b64.md), [저장·삭제 확인창](../implementation/b65.md)과 [본문에서의 이모지 미리보기](../implementation/b66.md)를 밝은 테마와 어두운 테마에서 검증한다. | 완료 |
| 15. 콘텐츠 이전 | 기존 글 이전은 별도 복사본에서 진행한다. | 후속 |

단계 1~4가 첫 사용 가능 범위다. 하위 작업표에서 구현과 검증 근거를 연결한다. `[x]`는 검증 완료, `[ ]`는 미완료를 뜻한다. 새 서버 기능은 [기능 목록](../features.md)과 구현 문서에도 별도로 기록한다. 기존 계획의 `BLOG` 항목은 [INNK 작업표](innk.md)에 대응한다.

## 바로 확인하기

- [B44 로컬 환경](../implementation/b44.md)은 같은 편집기에서 실제 Hugo와 innk를 테스트할 수 있는 Windows 패키지다. [시작과 종료](../../tools/local_preview/template/README.md) · [패키지 검사](../../tools/local_preview/check.py)
- [사용 방법](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/docs/guide/WORKSPACES.md) · [서버별 글 규칙](../implementation/b43.md) · [연결과 자동 로그인](../implementation/b45.md) · [편집기 검색](../implementation/b46.md) · [공통 파일 트리](../implementation/b47.md) · [현재 글 열기](../implementation/b48.md) · [글 속성과 저장 상태](../implementation/b49.md) · [편집기 테마](../implementation/b50.md) · [현재 글 찾기와 바꾸기](../implementation/b51.md) · [코드 블록 편집](../implementation/b52.md) · [원격 변경분 저장](../implementation/b53.md) · [엔진과 저장소](../implementation/b54.md)
- [관리 앱 구현](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/docs/internal/WORKSPACES.md)은 엔진을 추가할 때 필요한 코드와 기존 Hugo의 호환 범위를 설명한다.
- 블로그 루트에서 `python tools/check_workspace.py`를 실행하면 임시 파일 생성부터 실제 Hugo 출력과 innk HTTP 응답 검사까지 이어진다.

## 변경 경계

- 구형 서버 설정은 Hugo로 읽는다. 기존 설치·서버 실행·숨김 폴더는 등록한 Hugo에서 유지한다. SSH의 플러그인은 설치된 매니페스트에서 지원하는 엔진에만 표시한다.
- 파일 작업은 사용자가 선택한 사이트에 한정한다. 편집기에서 서버 설정 파일, 인증 값과 DB를 글로 노출하지 않는다. 공개 서버에 파일 수정 API를 추가하지 않는다.
- 설정과 글을 읽는 것만으로 원본을 고치지 않는다. 다른 사이트로 전환할 때 미저장 내용과 이전 작업의 응답을 구분한다.
- 테스트에 임시 사이트를 사용한다. 운영 설정 변경, 원본 일괄 이전, 실제 SSH 서버 변경, 배포와 cron 등록은 별도 결정으로 남긴다.

문서 간 상대 경로는 `D:\project\blog`와 `D:\project\inn`이 나란히 있는 현재 구성 기준이다. 저장소 디렉터리 이름을 바꿀 필요는 없다.
