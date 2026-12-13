# INN 로컬 테스트

**Windows x64에서 압축을 모두 풀고 `start.cmd`를 두 번 클릭하세요.** Hugo와 innk가 준비되면 테스트 편집기가 열립니다. Windows PowerShell과 WebView2 런타임을 사용합니다. Rust, Node, Python, SSH 계정은 실행할 때 필요하지 않습니다.

| 테스트 대상 | 브라우저 | 첫 글의 실제 파일 | 설정 |
| --- | --- | --- | --- |
| Hugo | [홈](http://127.0.0.1:1313/) · [첫 글](http://127.0.0.1:1313/blog/welcome/) · [RSS](http://127.0.0.1:1313/index.xml) | `hugo/content/blog/welcome.md` | `hugo/hugo.toml` |
| innk | [홈](http://127.0.0.1:8082/) · [첫 글](http://127.0.0.1:8082/blog/welcome/) · [RSS](http://127.0.0.1:8082/rss.xml) | `innk/content/welcome.md` | `innk/config.toml` |
| innk 관리 | [로컬 관리](http://127.0.0.1:8092/) | `innk/data/blog.sqlite3` | `innk/config.toml` |

## 처음 확인할 것

1. 편집기에서 **사이트 보기**로 블로그를 연 뒤 같은 서버의 **편집**을 누릅니다.
2. Hugo는 `blog/welcome.md`, innk는 `welcome.md`를 고릅니다. 본문을 바꾸고 **저장**을 누르면 해당 사이트에 반영됩니다. **서버·폴더 변경**으로 두 사이트를 오갈 수 있습니다.
3. **새 글**로 Hugo에 `blog/test.md`, innk에 `test.md`를 만들어 보세요. 두 글의 주소는 각 서버의 `/blog/test/`입니다. Hugo에서 **초안**을 해제하거나 innk에서 공개 범위를 **공개**로 바꾼 뒤 저장해야 브라우저에 나타납니다.
4. [Hugo 이미지](http://127.0.0.1:1313/blog/notes/images/)와 [innk 이미지](http://127.0.0.1:8082/blog/notes/images/)를 비교하세요. Hugo의 첨부는 `static/` 아래, innk의 단일 글 첨부는 `글이름.assets/`에 있습니다.
5. innk의 [보호 글](http://127.0.0.1:8082/blog/locked/)은 테스트 비밀번호 `P@ssw0rd`로 엽니다. [비공개 글](http://127.0.0.1:8082/blog/private/)은 직접 주소에서만 보이고 [초안](http://127.0.0.1:8082/blog/draft/)은 404가 정상입니다.

## 종료와 재실행

- `stop.cmd`는 이 폴더에서 시작한 두 서버만 종료합니다. 편집기는 저장을 마치고 직접 닫으세요. 글과 데이터베이스는 다음 실행에도 남습니다.
- `start.cmd`를 다시 실행하면 이미 실행 중인 서버는 그대로 사용합니다. 편집기만 닫았다면 `INN.local.exe`를 다시 열 수 있습니다.
- `INN.local.exe`는 옆의 `INN.local.json`을 읽습니다. **파일 이름을 유지하세요.** 일반 im-not-notion과 구분하는 이름입니다. 로컬 폴더에 직접 쓰므로 원격 셸, 배포와 플러그인은 이 환경에서 실행하지 않습니다.
- 포트가 사용 중이면 다른 프로그램을 종료하지 않고 중단합니다. 포트를 변경할 때는 서버를 먼저 끄고 `INN.local.json`의 `port`와 해당 사이트의 `baseURL` 또는 `listen`·`base_url`을 맞춰 바꾸세요. 관리 포트는 `management_port`입니다.
- PowerShell에서 `.\servers.ps1 Status`로 두 서버의 상태를 보거나 `.\servers.ps1 Servers`로 서버만 띄울 수 있습니다. 실행 로그와 프로세스 기록은 `run/`에 있습니다.
- 초기 예제가 다시 필요하면 새 폴더에 압축을 풀어 사용하세요. 이미 편집한 폴더 위에 새 ZIP을 덮어쓰면 같은 이름의 예제 파일이 바뀝니다.
