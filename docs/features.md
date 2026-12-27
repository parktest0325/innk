# 블로그 기능 목록

[사용법](../README.md) · [서버 진입점](../src/main.rs) · [전체 HTTP 경로](../src/web.rs) · [요청 및 응답 테스트](../src/tests.rs)

[구현 문서 미리보기 방법](../README.md#구현-문서를-블로그로-열기) · [이전 서버 기능 검토](legacy-review.md)

앞으로 진행할 작업은 [Hugo·innk 호환 계획](plan/README.md)에서 관리합니다. 아래 표에는 구현이 끝난 기능을 기록합니다.

| ID | 기능별 구현 설명 | 구현 | 검증할 테스트 |
| --- | --- | --- | --- |
| [B01](#b01) | [Markdown 저장소와 목록·본문](implementation/b01.md) | [Catalog](../src/posts.rs), [Catalog::page](../src/posts/listing.rs), [render](../src/markdown.rs), [index와 article](../src/web.rs) | [markdown_and_links](../src/tests.rs) |
| [B02](#b02) | [테마 분리](implementation/b02.md) | [Theme](../src/theme.rs), [기본 테마](../themes/default), [설정](../config.example.toml) | [separate_theme](../src/tests.rs) |
| [B03](#b03) | [공개·비공개 판정](implementation/b03.md) | [Visibility와 parse](../src/posts.rs), [article](../src/web.rs) | [private_by_direct_link_only](../src/tests.rs), [publication_changes_on_next_request](../src/tests.rs) |
| [B04](#b04) | [글별 비밀번호](implementation/b04.md) | [Protection](../src/auth.rs), [Post::read](../src/posts.rs), [unlock](../src/web.rs), [해시 생성 명령](../src/main.rs) | [password_only_opens_one_response](../src/tests.rs) |
| [B05](#b05) | [RSS 구독](implementation/b05.md) | [rss](../src/feed.rs), [RSS 템플릿](../src/rss.xml), [경로 등록](../src/web.rs) | [rss_and_only_requested_routes](../src/tests.rs) |
| [B06](#b06) | [카테고리 메뉴와 테마별 깊이](implementation/b06.md) | [Label::categories와 Menu::new](../src/navigation.rs), [Order::build](../src/posts/listing.rs), [Theme::load](../src/theme.rs), [메뉴](../themes/default/navigation.html) | [category_tree_and_theme_depth](../src/tests.rs) |
| [B07](#b07) | [태그와 글 필터](implementation/b07.md) | [Label::tags와 Filter::select](../src/navigation.rs), [Order::select](../src/posts/listing.rs), [parse](../src/posts.rs), [태그 링크](../themes/default/labels.html) | [tag_filter_and_visibility](../src/tests.rs) |
| [B08](#b08) | [글 작성일](implementation/b08.md) | [Metadata](../src/posts.rs), [Order::build와 Catalog::entries](../src/posts/listing.rs), [written](../themes/default/labels.html), [rss](../src/feed.rs) | [written_date](../src/tests.rs) |
| [B09](#b09) | [글별 댓글](implementation/b09.md) | [comment와 article](../src/web.rs), [Store::apply](../src/storage/messages.rs), [댓글 폼](../themes/default/messages.html) | [comment_permissions](../src/tests.rs) |
| [B10](#b10) | [방명록과 메시지 관리](implementation/b10.md) | [guestbook, sign, delete_message](../src/web.rs), [방명록](../themes/default/guestbook.html) | [guestbook_and_moderation](../src/tests.rs) |
| [B11](#b11) | [IP 기반 지역별 조회 수](implementation/b11.md) | [count_view와 dashboard](../src/web.rs), [Store::location과 record](../src/storage/visits.rs), [관리 화면](../src/management.html) | [regional_views](../src/tests.rs) |
| [B12](#b12) | [개인 프로젝트 소개](implementation/b12.md) | [Catalog::collection](../src/posts/listing.rs), [collection](../src/web.rs), [카드](../themes/default/collection.html) | [project_visibility](../src/tests.rs) |
| [B13](#b13) | [상단 메뉴와 홈·블로그 분리](implementation/b13.md) | [home, index와 article](../src/web.rs), [공통 메뉴](../themes/default/base.html), [홈](../themes/default/home.html) | [section_navigation](../src/tests.rs) |
| [B14](#b14) | [긴 글과 카테고리 폴더 접기](implementation/b14.md) | [Theme::load](../src/theme.rs), [카테고리 트리](../themes/default/navigation.html), [스타일](../themes/default/style.css) | [category_folding](../src/tests.rs) |
| [B15](#b15) | [블로그 글 주소와 파일 경로](implementation/b15.md) | [parse와 Catalog::legacy_post](../src/posts.rs), [article](../src/web.rs), [resolve](../src/markdown.rs) | [blog_post_urls](../src/tests.rs) |
| [B16](#b16) | [고유 ID 자동 발급과 댓글 연결](implementation/b16.md) | [insert_id와 Catalog::scan](../src/posts.rs), [article과 dashboard](../src/web.rs), [Store::migrate_comments](../src/storage.rs) | [post_identity, comments_follow_post_id, legacy_comment_migration](../src/tests.rs) |
| [B17](#b17) | [로컬 핫리로드](implementation/b17.md) | [start, inject와 change](../src/reload.rs), [브라우저 갱신](../src/reload.js), [routers](../src/web.rs) | [hot_reload](../src/tests.rs) |
| [B18](#b18) | [익명·닉네임·계정 작성](implementation/b18.md) | [Accounts와 finish](../src/login.rs), [Store::apply](../src/storage/messages.rs), [작성 폼](../themes/default/messages.html) | [anonymous_messages](../src/tests.rs), [account_login](../src/login.rs) |
| [B19](#b19) | [글별 이미지 폴더](implementation/b19.md) | [Image::resolve](../src/images.rs), [render](../src/markdown.rs), [Post::read](../src/posts.rs) | [images_and_toc](../src/tests.rs) |
| [B20](#b20) | [시리즈와 읽기 순서](implementation/b20.md) | [parse](../src/posts.rs), [Order::build와 Catalog::series](../src/posts/listing.rs), [목록](../themes/default/posts.html) | [series_order_and_visibility](../src/tests.rs) |
| [B21](#b21) | [테마용 목차](implementation/b21.md) | [Headings::enter](../src/markdown.rs), [article](../src/web.rs), [본문](../themes/default/post.html) | [images_and_toc](../src/tests.rs) |
| [B22](#b22) | [비공개 글 직접 열기](implementation/b22.md) | [Catalog::unlisted](../src/posts.rs), [article](../src/web.rs) | [private_by_direct_link_only](../src/tests.rs) |
| [B23](#b23) | [작성자 수정·삭제](implementation/b23.md) | [Store::apply와 messages](../src/storage/messages.rs), [article과 sign](../src/web.rs), [작성자 폼](../themes/default/messages.html) | [anonymous_deletion, author_and_admin_permissions](../src/tests.rs) |
| [B24](#b24) | [계정별 차단·해제와 일괄 삭제](implementation/b24.md) | [dashboard와 moderate_account](../src/web.rs), [Store::accounts와 moderate](../src/storage/messages.rs), [관리 화면](../src/management.html) | [author_and_admin_permissions, comment_permissions](../src/tests.rs) |
| [B25](#b25) | [익명 작성 정보 기억과 30분 만료](implementation/b25.md) | [guest_activity와 Accounts](../src/login.rs), [article과 sign](../src/web.rs), [Store::apply](../src/storage/messages.rs), [작성 폼](../themes/default/messages.html) | [guest_writing](../src/tests.rs), [guest_timeout과 account_login](../src/login.rs) |
| [B26](#b26) | [블로그 글 검색](implementation/b26.md) | [index](../src/web.rs), [Filter](../src/navigation.rs), [Post::search와 Catalog::page](../src/posts/listing.rs), [search_text](../src/markdown.rs), [검색창](../themes/default/base.html), [결과](../themes/default/index.html), [본문 발췌](../themes/default/posts.html) | [blog_search, search_visibility](../src/tests.rs) |
| [B27](#b27) | [기억한 삭제 비밀번호로 삭제](implementation/b27.md) | [Store::messages와 apply](../src/storage/messages.rs), [article과 guestbook](../src/web.rs), [삭제 확인 폼](../themes/default/messages.html) | [remembered_deletion, guest_writing](../src/tests.rs) |
| [B28](#b28) | [시리즈 이전 글·다음 글 이동](implementation/b28.md) | [article](../src/web.rs), [Order::build와 Catalog::series](../src/posts/listing.rs), [본문 하단](../themes/default/post.html), [현재 분류](../themes/default/navigation.html), [스타일](../themes/default/style.css) | [series_navigation, category_tree_and_theme_depth](../src/tests.rs) |
| [B29](#b29) | [글 목록 페이지 나누기](implementation/b29.md) | [index](../src/web.rs), [Filter::paginate와 page_url](../src/navigation.rs), [Catalog::page](../src/posts/listing.rs), [Theme::load](../src/theme.rs), [목록](../themes/default/index.html) | [pagination, documentation_preview](../src/tests.rs) |
| [B30](#b30) | [사이드바 태그 접기](implementation/b30.md) | [Theme::load](../src/theme.rs), [Menu::new](../src/navigation.rs), [태그 메뉴](../themes/default/navigation.html), [스타일](../themes/default/style.css) | [tag_folding](../src/tests.rs) |
| [B31](#b31) | [코드 구문 강조](implementation/b31.md) | [render](../src/markdown.rs), [Highlighter::write_highlighted](../src/markdown/highlight.rs), [색상](../themes/default/style.css) | [article_tools](../src/tests.rs) |
| [B32](#b32) | [코드 복사](implementation/b32.md) | [Theme::load](../src/theme.rs), [article_js](../src/web.rs), [복사 버튼](../themes/default/article.js) | [article_tools](../src/tests.rs) |
| [B33](#b33) | [본문 이미지 확대](implementation/b33.md) | [render](../src/markdown.rs), [이미지 대화상자](../themes/default/article.js), [스타일](../themes/default/style.css) | [article_tools](../src/tests.rs) |
| [B34](#b34) | [검색엔진 메타데이터와 사이트맵](implementation/b34.md) | [Blog::meta, robots, sitemap](../src/web.rs), [요약](../src/markdown.rs), [메타 태그](../themes/default/base.html) | [discovery_and_sharing](../src/tests.rs) |
| [B35](#b35) | [Open Graph 미리보기](implementation/b35.md) | [parse](../src/posts.rs), [Blog::meta와 share_image](../src/web.rs), [공유 태그](../themes/default/base.html) | [discovery_and_sharing](../src/tests.rs) |
| [B36](#b36) | [댓글·방명록 도배 제한](implementation/b36.md) | [Blog::check_submission](../src/web.rs), [Limiter::allow](../src/spam.rs), [작성 폼](../themes/default/messages.html) | [message_spam_limit](../src/tests.rs), [spam_window](../src/spam.rs) |
| [B37](#b37) | [댓글에 답글 달기](implementation/b37.md) | [Store::open](../src/storage.rs), [Store::apply와 messages](../src/storage/messages.rs), [답글 폼](../themes/default/messages.html) | [comment_replies](../src/tests.rs) |
| [B38](#b38) | [글별 조회 수 집계](implementation/b38.md) | [article과 dashboard](../src/web.rs), [Store::with_post_views](../src/storage.rs), [Catalog::public_views](../src/posts.rs), [표시](../themes/default/labels.html), [관리](../src/management.html) | [post_views_follow_id, post_views_visibility, post_views_rollback](../src/tests.rs) |
| [B39](#b39) | [이미지 너비와 최대 너비](implementation/b39.md) | [편집기 inlineImages](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/inlineImages.ts), [image_width와 ArticleHtml](../src/markdown.rs), [이미지 스타일](../themes/default/style.css), [브라우저 호환 처리](../themes/default/article.js) | [image_widths, images_and_toc](../src/tests.rs), [편집기 너비](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs) |
| [B40](#b40) | [글 목록·메뉴·검색 캐시와 성능 측정](implementation/b40.md) | [CatalogCache::current](../src/reload.rs), [with_posts](../src/web.rs), [Catalog::menu](../src/posts.rs), [Order::build·Catalog::page·Post::search](../src/posts/listing.rs) | [catalog_cache, publication_changes_on_next_request](../src/tests.rs), [listing_order_and_search_scope, listing_skips_protected_bodies](../src/posts/listing/tests.rs), [측정 도구](../tools/benchmark.py) |
| [B41](#b41) | [배포 전 검사와 릴리스 묶음](implementation/b41.md) | [Config::check](../src/main.rs), [Catalog::check](../src/posts.rs), [Theme::check_pages](../src/theme.rs), [패키징](../tools/package.py), [운영 예시](../deploy/config.production.example.toml) | [deployment_check](../src/tests.rs) |
| [B42](#b42) | [공통·개별 보호 비밀번호](implementation/b42.md) | [Config::load와 hash-password](../src/main.rs), [parse와 Catalog::check](../src/posts.rs), [Protection::allows](../src/auth.rs), [article](../src/web.rs) | [shared_post_password, shared_password_config](../src/tests.rs) |
| [B43](#b43) | [im-not-notion 서버별 편집](implementation/b43.md) | [작업 명령 workspace_open_server](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/commands/workspace_command.rs), [서버 연결 open_server](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/workspace_service.rs), [Workspace::create·save](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/mod.rs), [첨부·미리보기 image_file](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/assets.rs), [글 이동 move_post](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/move_post.rs), [링크 변환 rewrite_images](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/links.rs), [Hugo 이동 move_content](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/file_service.rs), [참조 갱신 sync_images_on_move](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/file_service/images.rs), [이미지 표시 loadPreview·buildImageDecorations](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/inlineImageView.ts), [이미지 삽입 imageChange](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/frontmatter.ts), [Catalog::scan·parse](../src/posts.rs) | [innk_editor_workspace](../src/tests.rs), [두 엔진 렌더링](../tools/check_workspace.py), [Hugo 링크와 코드 예제 테스트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/file_service/images.rs), [편집기 테스트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [SFTP](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/loopback_sftp.py), [Windows 이미지 줄 위치](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py), [머리말 보존](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs) |
| [B44](#b44) | [Hugo·innk 로컬 테스트 환경](implementation/b44.md) | [입력 경로 resolve](../tools/local_preview/checkouts.py), [package와 sources](../tools/local_preview/package.py), [Start-PreviewProcess와 Stop-PreviewProcess](../tools/local_preview/template/servers.ps1), [Manifest::into_client](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/local_preview.rs), [연결 메뉴](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/ConnectionMenu.svelte) | [verify_checkouts·실행·재시작](../tools/local_preview/check.py), [verify_site](../tools/local_preview/sites.py), [테스트 설정과 사이트 분리](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/local_preview.rs), [문서 검사](../src/tests.rs) |
| [B45](#b45) | [편집기 연결 메뉴와 자동 로그인](implementation/b45.md) | [연결 시작 connect](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/WorkspaceHost.svelte), [메뉴 chooseConnection](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/connections.ts), [설정 saveServer](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/SettingsPopup.svelte), [연결 open_server](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/workspace_service.rs), [최근 기록 remember_workspace](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/config_service.rs) | [메뉴 선택](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/connections.test.mjs), [일반·패키지 재실행](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/loopback_sftp.py), [Windows 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py) |
| [B46](#b46) | [편집기 본문 검색과 태그 필터](implementation/b46.md) | [검색 doSearch·refreshTagFilter](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/FileControlSection.svelte), [파일별 강조 groupByFile](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/searchResults.ts), [검색 결과 SearchResults](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/SearchResults.svelte), [본문과 머리말 Workspace::search](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/search.rs), [공유 검색 Filter::collect](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/src/search.rs), [태그 경로 filterTree](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts), [위치 scrollToHighlight](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte) | [로컬 본문·태그](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [폴더 필터](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/content-tree.test.mjs), [SFTP](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/sftp.rs), [Windows 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py) |
| [B47](#b47) | [편집기 파일 트리와 드래그앤드롭](implementation/b47.md) | [공통 트리 createContentTree](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts), [끌기 onNodePointerDown](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/treeDrag.ts), [이름 변경 handleEdit](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/TreeNode.svelte), [폴더 move_directory·remove_entry](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/entries.rs), [탭 renameOpenTabs](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/stores.ts) | [탭·이동](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/content-tree.test.mjs), [폴더·첨부](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [SFTP](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/sftp.rs), [Windows 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py) |
| [B48](#b48) | [편집기에서 현재 글의 사이트 주소 열기](implementation/b48.md) | [사이트 open_server](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/workspace_service.rs), [문서 Workspace::document](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/mod.rs), [주소 page_url](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile.rs), [브라우저 openPage](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/TopBar.svelte) | [주소 규칙](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [실제 사이트](../tools/check_workspace.py), [탭·이동·숨김](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py) |
| [B49](#b49) | [편집기 글 속성과 저장 상태](implementation/b49.md) | [작업 위치 TopBar](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/TopBar.svelte), [편집 toggleProperties·handlePreviewDblClick·handlePaste·saveContent](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [하단 StatusBar](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/component/StatusBar.svelte) | [Windows 앱 check_editor](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py), [문서 미리보기](../src/tests.rs) |
| [B50](#b50) | [INN 편집기의 VS Code 스타일 테마](implementation/b50.md) | [테마 cycleTheme·darkTheme](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/theme.ts), [화면 색상](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/styles.css), [사이드바 selectView](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/Sidebar.svelte), [탭 alignTabs](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/TabBar.svelte), [편집 markdownExtensions](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/markdownEditor.ts), [커서 updateCursor](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte) | [Windows 앱 check_theme·check_editor](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py), [문서 미리보기](../src/tests.rs) |
| [B51](#b51) | [현재 글 찾기와 바꾸기](implementation/b51.md) | [패널 등록 createFindPanel·openReplacePanel](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/markdownEditor.ts), [검색과 선택 change·refresh](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/FindPanel.svelte), [이미지 검색 buildImageDecorations](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/inlineImageView.ts) | [Windows 앱 check_find_and_images](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py), [문서 미리보기](../src/tests.rs) |
| [B52](#b52) | [커서가 있는 코드 블록 편집](implementation/b52.md) | [구분자와 위치 보정 codeFences·fenceLayout·foldedOffset·dispatchWithFences](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/codeFences.ts), [등록 markdownExtensions](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/markdownEditor.ts), [읽기·편집 toPreviewBlocks·createEditorView](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte) | [구분자와 선택](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [Windows 앱 check_code_fences](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py), [문서 미리보기](../src/tests.rs) |
| [B53](#b53) | [INN 원문 캐시와 원격 변경분 저장](implementation/b53.md) | [변경 구간 encodeChanges](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/documentChanges.ts), [Workspace::read·save_edits](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/mod.rs), [Cache::remember](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/cache.rs), [Agent::connect·patch](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/agent.rs), [서버 patch·search·tree](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/src/main.rs), [이미지 copy_one](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/src/images.rs) | [변경 범위](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [전송량·충돌](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/loopback_agent.py), [Linux 바이너리](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/agent_binary.py), [Windows 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_agent.py), [문서 미리보기](../src/tests.rs) |
| [B54](#b54) | [INN 엔진·저장소 분리와 연결별 도구](implementation/b54.md) | [BlogEngine·Layout::capabilities](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile.rs), [Storage·Store::update](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/store.rs), [ContentTree·with_tree](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/tree_service.rs), [with_tool](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/commands/workspace_command.rs), [serverTools](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/serverTools.ts) | [엔진](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [트리·연결](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/content-tree.test.mjs), [속성](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [Windows 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_capabilities.py), [문서](../src/tests.rs) |
| [B55](#b55) | [INN 플러그인과 서버 예약](implementation/b55.md) | [PluginSite·parse_manifest](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service/site.rs), [설치·실행·훅](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service.rs), [CronScheduler](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service/scheduler.rs), [예약 편집](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service/scheduler.py), [실행기](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service/run_job.py), [예약 화면](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/PluginPanel.svelte), [검사](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/verify-image-link/links.py)·[백업](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/blog-backup/innk_backup.py) | [예약](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/plugin_scheduler.py), [Windows](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_plugins.py), [호환](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/tests/test_compatibility.py), [복원](../tools/check_workspace.py) |
| [B56](#b56) | [테마 공개 범위와 시리즈 링크](implementation/b56.md) | [Catalog::series](../src/posts/listing.rs), [article](../src/web.rs), [기본 테마](../themes/default/post.html), [Hugo 공개 목록](https://git.dongkim.dev/blog/im-not-notion-theme/-/blob/master/layouts/partials/catalog.html)·[검색](https://git.dongkim.dev/blog/im-not-notion-theme/-/blob/master/layouts/_default/index.json) | [theme_public_data·theme_series_compatibility·series_navigation](../src/tests.rs), [Hugo](https://git.dongkim.dev/blog/im-not-notion-theme/-/blob/master/tests/check_catalog.py), [두 엔진](../tools/check_workspace.py) |
| [B57](#b57) | [로컬 Hugo·innk 플러그인 즉시 실행](implementation/b57.md) | [PluginSite::from_local](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service/site.rs), [LocalPlugins::run·copy_result](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service/local.rs), [실행 화면](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/PluginPanel.svelte), [verify_site](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/verify-image-link/links.py), [create](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/blog-backup/main.py), [plugin_sources](../tools/local_preview/package.py) | [Windows 실제 실행](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_local_plugins.py), [호환성](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/tests/test_compatibility.py), [두 엔진 복원](../tools/check_workspace.py), [ZIP](../tools/local_preview/check.py), [문서 미리보기](../src/tests.rs) |
| [B58](#b58) | [Hugo 글별 첨부와 이동](implementation/b58.md) | [ImageLayout::link·Workspace::attach](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/assets.rs), [HugoMove::add·commit](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/move_hugo.rs), [move_post](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/move_post.rs)·[move_directory](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/entries.rs), [SSH sync_images_on_move](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/file_service/images.rs) | [경로·충돌](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [SSH](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/loopback_sftp.py), [Windows check_hugo](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_inserts.py), [렌더링](../tools/check_workspace.py) |
| [B59](#b59) | [이미지 크기·정렬·설명·교체와 제거](implementation/b59.md) | [inlineImages·imageMarkdown](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/inlineImages.ts), [imageView](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/inlineImageView.ts), [이미지 버튼 스타일](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/markdownEditor.ts), [ImageTools](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/ImageTools.svelte), [applyImage](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [ArticleHtml](../src/markdown.rs), [기본 스타일](../themes/default/style.css), [Hugo render-image](https://git.dongkim.dev/blog/im-not-notion-theme/-/blob/master/layouts/_default/_markup/render-image.html), [검사 references](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/verify-image-link/links.py)·[수정 rewrite·정리 unmentioned_attachments](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/fix-image-link/refs.py) | [image_widths·images_and_toc](../src/tests.rs), [Markdown](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [check_image_tools](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_inserts.py), [Hugo](https://git.dongkim.dev/blog/im-not-notion-theme/-/blob/master/tests/check_catalog.py), [플러그인](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/tests/test_compatibility.py) |
| [B60](#b60) | [INN 이모지와 특수문자 입력](implementation/b60.md) | [단축키](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/shortcut.ts), [상태 표시줄](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/component/StatusBar.svelte), [openPalette·pickCharacter](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [검색과 선택](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/CharacterPalette.svelte), [searchCharacters·rememberCharacter·toggleFavorite](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/characters.ts), [shortcodeAt·characterCompletions](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/characterCompletion.ts) | [검색과 코드 예외](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [check_characters·check_favorites](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_inserts.py), [두 엔진](../tools/check_workspace.py), [문서](../src/tests.rs) |
| [B61](#b61) | [INN 읽기·편집 본문 미니맵](implementation/b61.md) | [화면 연결](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [observe·draw·move](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/Minimap.svelte), [minimapLayout·thumbTop·scrollAt](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/minimap.ts), [paintMinimap](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/paintMinimap.ts) | [좌표](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [check_navigation·check_layout](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_minimap.py), [문서 응답](../src/tests.rs) |
| [B62](#b62) | [SSH 테스트 배포와 원격 편집 검사](implementation/b62.md) | [package·deploy·verify](../tools/remote_preview/deploy.py), [server·check·wait_for_editor](../tools/remote_preview/check_sites.py), [포트 전달 미리보기](../tools/remote_preview/preview.py), [공통 HTTP 검사](../tools/local_preview/sites.py) | [Windows 원격 편집과 충돌](../tools/remote_preview/check_editor.py), [배포 실패와 기존 폴더 보호](../tools/remote_preview/test_deploy.py), [문서 응답](../src/tests.rs) |
| [B63](#b63) | [한 SSH 계정의 여러 사이트 연결](implementation/b63.md) | [ConnectionFields](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/ConnectionFields.svelte), [ServerEntry](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/types/config/server_entry.rs), [relative_site_dir·site_directory·save_site](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/config_service.rs), [ServerConfig](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/types/config/server_config.rs) | [경로 검사](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/config_service.rs), [Windows 연결·재시작](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_multisite.py), [문서 응답](../src/tests.rs) |
| [B64](#b64) | [이모지와 특수문자를 커서 아래에 표시](implementation/b64.md) | [openPalette·pickCharacter](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [reveal·place](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/CharacterPalette.svelte), [insertCharacter](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/characterCompletion.ts) | [palette·좌표 및 포커스](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_dialogs.py), [문자 입력과 실행 취소](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_inserts.py), [문서 응답](../src/tests.rs) |
| [B65](#b65) | [INN의 저장·삭제 확인창과 도구 창](implementation/b65.md) | [Popup](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/component/Popup.svelte), [present·positionMenu](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/component/dialogs.ts), [ConfirmModal](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/component/ConfirmModal.svelte), [confirmLeave·finishDecision·cancelDecision](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [confirmDelete](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/FileControlSection.svelte), [창 닫기](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/App.svelte), [closeTab](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/TabBar.svelte), [공통 스타일](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/styles.css) | [decisions·conflict·delete](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_dialogs.py), [서버 도구](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_capabilities.py), [플러그인](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_local_plugins.py), [원격 충돌](../tools/remote_preview/check_editor.py), [문서 응답](../src/tests.rs) |
| [B66](#b66) | [이모지 미리보기와 시작 탭](implementation/b66.md) | [initialCharacterCategory·characterHistory](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/characters.ts), [searchItems·select·anchor](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/CharacterPalette.svelte), [previewCharacter·characterPreview·insertCharacter](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/characterCompletion.ts), [pickCharacter](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte) | [여러 커서와 실행 취소](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [check_preview·check_favorites](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_inserts.py), [late_image](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_dialogs.py), [문서 응답](../src/tests.rs) |
| [B67](#b67) | [작업 탭과 밝은 화면·어두운 화면](implementation/b67.md) | [createToolTabs](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/toolTabs.ts), [activate·closeTab](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/TabBar.svelte), [ToolPanels](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/ToolPanels.svelte), [terminalColors](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/TerminalPane.svelte), [색상](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/styles.css) | [탭 전환·PTY 종료](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_capabilities.py), [밝기와 하단 색상](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py), [플러그인 재개](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_plugins.py), [문서 응답](../src/tests.rs) |
| [B68](#b68) | [연결을 유지하는 원격 사이트 설정](implementation/b68.md) | [switchEditTab·saveServer](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/SettingsPopup.svelte), [inspect_site·save_config](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/commands/config_command.rs), [inspect·save](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/config_service/preview.rs) | [inspect_without_detaching](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_multisite.py), [계정별 저장](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/sftp.rs), [문서 응답](../src/tests.rs) |
| [B69](#b69) | [숨기기 버튼과 글 목록의 공개 상태](implementation/b69.md) | [toggleHidden](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/TopBar.svelte), [saveMetadata·saveContent](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [editor_entries](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/mod.rs), [publication](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/src/frontmatter.rs), [목록 표시](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/TreeNode.svelte) | [실제 공개 응답](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visibility.py), [YAML 보존](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [검색과 저장](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [원격 전송](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_agent.py), [문서 응답](../src/tests.rs) |
| [B70](#b70) | [선택한 블로그 서버만 재시작하기](implementation/b70.md) | [control·launcher](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/server_service.rs), [preview·managed·unmanaged](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/server_control.py), [handleReboot](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/RebootPopup.svelte), [PreviewServers](../tools/remote_preview/preview.py), [Find-PreviewProcess](../tools/local_preview/template/servers.ps1) | [INN 버튼](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_restart.py), [SSH 대상](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/server_control.py), [Windows 실행기](../tools/local_preview/check.py), [Linux 실행기](../tools/remote_preview/test_restart.py), [문서 응답](../src/tests.rs) |
| [B71](#b71) | [플러그인 원본과 설치본 동기화](implementation/b71.md) | [prepareSync·synchronize](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/PluginPanel.svelte), [compute_local_hash·key](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service/sync.rs), [digest](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service/digest.py), [install_plugin·pull_plugin](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service.rs) | [변경 중단·양방향 복사](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_plugins.py), [원격 실서버 검증](../tools/remote_preview/check_sync.py), [로컬 실행](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_local_plugins.py), [문서 응답](../src/tests.rs) |
| [B72](#b72) | [사이트별 테마 배포와 복구](implementation/b72.md) | [PluginSite::from_settings](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service/site.rs), [deploy · apply](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/deploy-theme/main.py), [sources](../tools/local_preview/package.py) | [Windows 양쪽 엔진](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_deploy_theme.py), [배포 실패와 Git](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/tests/test_deploy_theme.py), [번들 검증](../tools/local_preview/check.py), [INN 원격 검사](../tools/remote_preview/check_plugins.py), [문서 응답](../src/tests.rs) |
| [B73](#b73) | [Wayback 페이지 보관과 관리](implementation/b73.md) | [archive_url · manage](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/wayback/main.py), [Snapshot::open](../src/snapshot.rs), [plugin_sources](../tools/local_preview/package.py) | [Windows 실행](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_wayback.py), [두 엔진의 보관과 관리](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/tests/test_wayback.py), [b73_wayback_link_is_scoped_to_the_article](../src/tests/wayback.rs), [INN 원격 검사](../tools/remote_preview/check_plugins.py), [문서 응답](../src/tests.rs) |
| [B74](#b74) | [INN에서 방문 지도와 IP별 기록 보기](implementation/b74.md) | [count_view · article](../src/web.rs), [Store::record_with_location](../src/storage/visits.rs), [visitor_report](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/commands/ssh_command.rs), [read_report](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_report.py), [VisitorPanel](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/VisitorPanel.svelte) | [통계 화면](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visits.py), [읽기 전용 집계](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/test_visits.py), [b74_stored_visit_details · b74_migration_preserves_all_rows_and_indexes](../src/tests.rs), [verify_visit_history](../tools/local_preview/check.py), [INN 원격 검사](../tools/remote_preview/check_plugins.py), [문서 응답](../src/tests.rs) |
| [B75](#b75) | [방문 지도에서 접속지와 서버 사이의 경로 보기](implementation/b75.md) | [visit_map::start · external_ip](../src/visit_map.rs), [Store::set_destination](../src/storage/visits.rs), [VisitMap.wheel](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/VisitMap.svelte), [MapDestination.save](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/MapDestination.svelte), [drawTrails](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/trails.ts) | [서버 위치 분리](../src/tests.rs), [응답 형식](../src/visit_map.rs), [지도 좌표](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/visit-map.test.mjs), [실제 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visits.py), [배포 파일](../tools/remote_preview/test_deploy.py) |
| [B76](#b76) | [INN 디버그 독립 실행과 아이콘](implementation/b76.md) | [build:debug](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/package.json), [standalone-debug](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/Cargo.toml), [build.rs · main](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/build.rs), [main · set_default_window_icon](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/main.rs), [아이콘 생성](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tools/debug-icon.mjs) | [내장 화면과 아이콘](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_icons.py), [문서 미리보기](../src/tests.rs) |
| [B77](#b77) | [INN 탐색기에서 폴더 펼치기와 접기](implementation/b77.md) | [TreeNode.onFileClick](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/TreeNode.svelte), [createContentTree.selectNode](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts) | [펼침 상태와 목록 요청](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/content-tree.test.mjs), [Windows에서 폴더 선택](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py), [문서 미리보기](../src/tests.rs) |
| [B78](#b78) | [INN 왼쪽 도구 버튼에서 열린 탭 확인하기](implementation/b78.md) | [createToolTabs · select와 close](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/toolTabs.ts), [Buttons · inBackground](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/Buttons.svelte), [작업 표시줄 색상](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/styles.css) | [check_tool_markers · Windows 화면](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_capabilities.py), [문서 미리보기](../src/tests.rs) |
| [B79](#b79) | [INN 자물쇠와 보호 글 표시](implementation/b79.md) | [PostProtection · toggle, submit](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/PostProtection.svelte), [setProtection](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/frontmatter.ts), [hash_post_password](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile/innk.rs), [post_state](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/src/frontmatter.rs), [TreeNode](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/TreeNode.svelte) | [글 속성](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [비밀번호 저장](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [앱과 서버](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visibility.py), [에이전트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_agent.py) |
| [B80](#b80) | [INN에서 공개·숨김·초안 전환](implementation/b80.md) | [PostVisibility · choose](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/PostVisibility.svelte), [togglePublication](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/frontmatter.ts), [saveMetadata · mergeSavedHeader](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte) | [YAML 전환](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [Windows 화면과 실제 응답](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visibility.py) |
| [B81](#b81) | [공개 글에서 비공개·초안 링크 제외](implementation/b81.md) | [Catalog · visible_absolute](../src/posts.rs), [resolve · render · search_text](../src/markdown.rs), [article](../src/web.rs), [CatalogCache · for_site](../src/reload.rs) | [public_links_follow_visibility_without_title_or_url_leaks](../src/tests.rs) |
| [B82](#b82) | [지원서용 보호 글 공유 링크](implementation/b82.md) | [issue · redeem · revoke](../src/web/sharing.rs), [issue_share · share_keys](../src/storage/shares.rs), [matching_protected · shared_pages](../src/posts.rs), [set_share](../src/login.rs), [발급 화면](../src/web/shares.html), [열람 시작](../src/web/join.js), [공유 목록](../themes/default/index.html) | [shared_read_is_scoped_and_revocable](../src/tests.rs), [만료](../src/storage/shares.rs) |
| [B83](#b83) | [INN 공개 범위 순환과 잠금 종류 선택](implementation/b83.md) | [PostAction · show, key](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/PostAction.svelte), [PostVisibility · choose](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/PostVisibility.svelte), [PostProtection · choose](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/PostProtection.svelte), [PostLabel](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/PostLabel.svelte), [PostLock · of](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/mod.rs), [search](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/search.rs) | [상태 갱신](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/content-tree.test.mjs), [목록과 검색](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [Windows 앱·innk](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visibility.py), [원격 에이전트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/agent_binary.py) |
| [B84](#b84) | [큰 Wayback 보관본 전송](implementation/b84.md) | [Post::read](../src/posts.rs), [render](../src/markdown.rs), [Snapshot::open · response](../src/snapshot.rs), [article · collection](../src/web.rs), [inject](../src/reload.rs) | [b84_large_snapshot_stream · b84_project_snapshots_follow_their_own_links](../src/tests/wayback.rs), [documentation_preview](../src/tests.rs) |
| [B85](#b85) | [Windows INN의 SSH 키 교환 호환성](implementation/b85.md) | [MSVC 빌드 설정](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/.cargo/config.toml), [open_session](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/ssh_service.rs) | [b85_windows_ssh_supports_ecdh](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/ssh_service.rs), [두 사이트 연결](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_multisite.py), [문서 확인](../src/tests.rs) |
| [B86](#b86) | [글과 프로젝트에서 카테고리로 연결](implementation/b86.md) | [resolve · search_text](../src/markdown.rs), [Catalog::has_category](../src/posts/listing.rs), [visible_absolute](../src/posts.rs) | [b86_markdown_category_links_follow_public_menu](../src/tests.rs) |
| [B87](#b87) | [이미지 파일 요청과 열람 권한](implementation/b87.md) | [Image::resolve · response](../src/images.rs), [image · article](../src/web.rs), [grant_file](../src/login.rs), [for_image](../src/reload.rs) | [b87_file_images_follow_the_current_article · shared_read_is_scoped_and_revocable](../src/tests.rs), [로컬과 SSH](../tools/local_preview/sites.py) |
| [B88](#b88) | [INN에서 이미지 붙여넣기와 이동·삭제](implementation/b88.md) | [handlePaste · attach](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [imageChange](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/frontmatter.ts), [image_changes · finish_images · discard_images](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/assets.rs), [move_post](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/move_post.rs), [remove_entry](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/entries.rs) | [b88_upload_move_replace_undo_and_delete](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [삽입 위치](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [Windows 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_attachments.py), [문서 미리보기](../src/tests.rs) |
| [B89](#b89) | [INN SSH 비밀번호 재입력](implementation/b89.md) | [decrypt_password · prepare_for_save](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/types/config/ssh_config.rs), [connect](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/WorkspaceHost.svelte), [saveServer](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/SettingsPopup.svelte), [update_entries](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/config_service.rs) | [b89_unreadable_password_is_isolated](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/config_service.rs), [Windows](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_password.py), [미리보기](../src/tests.rs) |
| [B90](#b90) | [INN 탐색기 다중 선택과 일괄 이동·삭제](implementation/b90.md) | [pick · marquee · owner](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/treeSelection.ts), [treeKeys · confirmDelete](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/FileControlSection.svelte), [roots · batch](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts), [onNodePointerDown](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/treeDrag.ts) | [모델](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/content-tree.test.mjs), [Windows 다중 선택](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_selection.py), [미리보기](../src/tests.rs) |
| [B91](#b91) | [Linux에서 innk 백그라운드 실행과 자동 복구](implementation/b91.md) | [main · serve](../src/main.rs), [command · supervise · Site::spawn · Control::bind](../src/daemon.rs), [INN control](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/server_control.py) | [Linux 실행·복구](../tools/test_daemon.py), [INN 제어](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/server_control.py), [문서 미리보기](../src/tests.rs) |
| [B92](#b92) | [INN 블로그·프로젝트 탐색기 분리](implementation/b92.md) | [createContentTree · sectionOf · expandAll](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts), [toggleSection · createInSection](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/FileControlSection.svelte), [submit](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/PathDialog.svelte) | [Windows 탐색기](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_community.py), [문서](../src/tests.rs) |
| [B93](#b93) | [INN 댓글·방명록과 작성 계정 관리](implementation/b93.md) | [community · admin_messages](../src/web.rs), [community_settings](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/visits.rs), [manage](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/community.py), [run · accountAction](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/community/CommunityPanel.svelte) | [community_management_json](../src/tests.rs), [Windows 관리 탭](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_community.py) |
| [B94](#b94) | [이미지 검증·캐시·프로젝트 UUID와 경로 충돌 방지](implementation/b94.md) | [Verification · Image::response](../src/images.rs), [Stamp](../src/reload.rs), [image](../src/web.rs), [renew_file](../src/login.rs), [parse · blog_id](../src/posts.rs), [Workspace::create](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/mod.rs), [draft · prepare_save](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile/innk.rs) | [b94_project_revalidation](../src/tests.rs), [b94_image_idle](../src/login.rs), [b94_overlapping_verification](../src/images.rs), [b94_project_assets](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs) |
| [B95](#b95) | [INN 이미지 미리보기 캐시](implementation/b95.md) | [previewCache · source](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/previewCache.ts), [loadPreview · inlineImagePlugin](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/inlineImageView.ts), [getFileContent · handleFileCleared](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte) | [동시 요청과 용량](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [check_find_and_images](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py), [late_image](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_dialogs.py), [문서](../src/tests.rs) |
| [B96](#b96) | [테마 템플릿과 정적 에셋](implementation/b96.md) | [Theme::load · load_templates](../src/theme.rs), [serve](../src/theme/assets.rs), [validator · stream_body](../src/files.rs), [theme_policy](../src/web.rs), [scan](../src/reload.rs) | [b96_theme_assets](../src/tests.rs) |
| [B97](#b97) | [실시간 월드와 방별 상태 저장](implementation/b97.md) | [World::connect · session](../src/world.rs), [Engine::run](../src/world/runtime.rs), [Room::tick · act](../src/world/legacy.rs), [Database::load · Writer::submit](../src/world/persistence.rs) | [b97_room_state](../src/world/legacy/tests.rs), [정상 종료 응답](../tools/test_atmosphere.py), [WebSocket](../tools/test_world.py), [동시 접속과 전송량 측정](../tools/benchmark_world.py) |
| [B98](#b98) | [테마별 Lua 상호작용 규칙](implementation/b98.md) | [Script::load · effect](../src/world/legacy/rules.rs), [Script::command · tick](../src/world/scripted/lua.rs), [world.lua](../themes/courtyard/server/world.lua) | [b98_theme_rules](../src/world/legacy/rules.rs) |
| [B99](#b99) | [비 오는 옥상 예제](implementation/b99.md) | [설정](../examples/world/config.toml), [홈](../themes/courtyard/templates/home.html), [connect · update](../themes/courtyard/assets/garden.js), [world.toml](../themes/courtyard/world.toml), [scene](../themes/courtyard/assets/scene.js) | [b99_courtyard](../src/tests.rs), [두 창과 재시작](../tools/test_world.py) |
| [B100](#b100) | [월드 전송 최적화와 블로그 저장 분리](implementation/b100.md) | [릴리스 설정](../Cargo.toml), [Pending::begin](../src/world.rs), [Input::binary · Room::tick](../src/world/legacy.rs), [Room::welcome · publish](../src/world/legacy/wire.rs), [Database::open · Writer::start](../src/world/persistence.rs), [copy_world_state](../src/storage.rs), [gardenCodec · advanceWorld](../themes/courtyard/assets/world.js) | [b100_motion · b100_storage · b100_slow_receiver](../src/world/legacy/tests.rs), [잠금과 재시작](../tools/test_world.py), [서버 계측](../src/tests/world_meter.rs), [부하 비교](../tools/benchmark_world.py) |
| [B101](#b101) | [테마별 월드 패킷과 게임 규칙](implementation/b101.md) | [Settings::prepare · client](../src/world.rs), [Schema::parse · command](../src/world/schema.rs), [Room::advance](../src/world/scripted.rs), [limit · Script::invoke](../src/world/scripted/lua.rs), [State::finish · snapshot](../src/world/scripted/state.rs), [frame](../src/world/scripted/wire.rs), [WorldCodec](../src/world/client.js), [옥상 규칙](../themes/courtyard/server/world.lua) | [b101_input_and_sparse_delta · b101_sidewalk_idle_rejoin](../src/world/scripted/tests.rs), [3차원 테마 교차 검증](../tools/test_world_schema.py), [브라우저](../tools/test_world.py), [계측](../tools/benchmark_world.py) |
| [B102](#b102) | [사거리에서 시작하는 2.5D 마을 테마](implementation/b102.md) | [설정](../examples/sidewalk/config.toml), [홈](../themes/sidewalk/templates/home.html), [제목 스타일](../themes/sidewalk/assets/site.css), [world.toml](../themes/sidewalk/world.toml), [lot · command · tick](../themes/sidewalk/server/world.lua), [connect · walk](../themes/sidewalk/assets/town.js), [createScene · draw](../themes/sidewalk/assets/scene.js), [walker](../themes/sidewalk/assets/walker.js) | [b102_sidewalk · check_world_blog](../src/tests.rs), [장시간 대기 후 재입장](../src/world/scripted/tests.rs), [check_heading · idle_rejoin · 제목과 두 방문자의 충돌·접속 검증](../tools/test_sidewalk.py) |
| [B103](#b103) | [한빛동 건물 출입과 실내 이동](implementation/b103.md) | [building · furnish · surface · inside](../themes/sidewalk/server/world.lua), [layoutOf · route](../themes/sidewalk/assets/streets.js), [nextStep · arrived](../themes/sidewalk/assets/town.js), [prepareInterior · drawInteriorFloor](../themes/sidewalk/assets/interior.js), [createScene](../themes/sidewalk/assets/scene.js) | [building · all_entrances](../tools/test_town.py), [check_world_blog](../src/tests.rs) |
| [B104](#b104) | [차량 탑승과 운전](implementation/b104.md) | [차량과 명령](../themes/sidewalk/world.toml), [seat · integrate · roadClear · dismount](../themes/sidewalk/server/world.lua), [steer · use](../themes/sidewalk/assets/town.js), [advanceCar · drawCar](../themes/sidewalk/assets/vehicle.js) | [driving · touch · all_entrances](../tools/test_town.py), [check_world_blog](../src/tests.rs) |
| [B105](#b105) | [미니맵과 전체 지도](implementation/b105.md) | [홈](../themes/sidewalk/templates/home.html), [toggleMap](../themes/sidewalk/assets/town.js), [createMinimap · base](../themes/sidewalk/assets/minimap.js), [draw](../themes/sidewalk/assets/scene.js), [표시 규칙](../themes/sidewalk/assets/town.css) | [map_view · building · touch](../tools/test_town.py), [check_world_blog](../src/tests.rs) |
| [B106](#b106) | [걸음과 달리기 애니메이션](implementation/b106.md) | [command · movementSpeed · place · tick](../themes/sidewalk/server/world.lua), [reset · walk · nextStep](../themes/sidewalk/assets/town.js), [stature · animateWalker · stride · transferWeight · skeleton](../themes/sidewalk/assets/gait.js), [pose · walker](../themes/sidewalk/assets/walker.js), [draw](../themes/sidewalk/assets/scene.js) | [b106_sidewalk_momentum](../src/world/scripted/tests.rs), [STATURE · STRIDES · movement · momentum · tap_and_observe](../tools/test_walk.py), [건물과 차량 진입](../tools/test_town.py) |
| [B107](#b107) | [마을 실시간 채팅](implementation/b107.md) | [Layout::read_text · Schema::command](../src/world/schema.rs), [fields · api](../src/world/scripted/lua.rs), [WorldCodec](../src/world/client.js), [say · chat](../themes/sidewalk/world.toml), [command](../themes/sidewalk/server/world.lua), [채팅 영역](../themes/sidewalk/templates/home.html), [send · 키 입력](../themes/sidewalk/assets/town.js), [createChat · activate · post · deactivate · receive · paint](../themes/sidewalk/assets/chat.js), [표시 규칙](../themes/sidewalk/assets/hud.css) | [b107_bounded_text_layout · b107_sidewalk_chat](../src/world/scripted/tests.rs), [check_chat · wire_chat · CHAT_BURST](../tools/test_atmosphere.py), [100명 채팅과 퇴장](../tools/test_sidewalk.py), [board_red](../tools/test_town.py) |
| [B108](#b108) | [같은 거리에서 건물 내부 보기](implementation/b108.md) | [door · doorway](../themes/sidewalk/server/breach.lua), [camera · draw](../themes/sidewalk/assets/scene.js), [prepareInterior · drawInteriorFloor](../themes/sidewalk/assets/interior.js), [shelter](../themes/sidewalk/assets/air.js) | [check_inside](../tools/test_atmosphere.py), [building · all_entrances](../tools/test_town.py) |
| [B109](#b109) | [마을 시계와 낮밤 조명](implementation/b109.md) | [updateSky · join · tick](../themes/sidewalk/server/world.lua), [entity.sky](../themes/sidewalk/world.toml), [createSky · sampleSky · clockLabel](../themes/sidewalk/assets/sky.js), [nextClock](../themes/sidewalk/assets/scene.js), [nightGround · drawObject · wash](../themes/sidewalk/assets/lighting.js), [render](../themes/sidewalk/assets/town.js) | [b109_b110_sidewalk_sky](../src/world/scripted/tests.rs), [CLOCK · check_day · transition](../tools/test_atmosphere.py), [idle_rejoin](../tools/test_sidewalk.py) |
| [B110](#b110) | [날씨 강도와 비·눈의 지면 효과](implementation/b110.md) | [forecast · updateSky](../themes/sidewalk/server/world.lua), [sampleSky](../themes/sidewalk/assets/sky.js), [groundWeather](../themes/sidewalk/assets/surfaces.js), [createAir · flash](../themes/sidewalk/assets/air.js), [frostedSprite](../themes/sidewalk/assets/lighting.js), [drawCar](../themes/sidewalk/assets/vehicle.js), [render](../themes/sidewalk/assets/town.js), [paintAir](../themes/sidewalk/assets/scene.js) | [b109_b110_sidewalk_sky](../src/world/scripted/tests.rs), [check_day · check_inside · check_precipitation · AIR_MOTION · transition · EFFECTS](../tools/test_atmosphere.py), [발자국 좌표](../tools/test_walk.py) |
| [B111](#b111) | [물자 줍기와 가방 공유](implementation/b111.md) | [supply · take · drop · equip · upkeep](../themes/sidewalk/server/world.lua), [paintSupply · countOf](../themes/sidewalk/assets/survival/items.js), [prompt · run](../themes/sidewalk/assets/survival/field.js), [bag](../themes/sidewalk/assets/survival/hud.js) | [b111_shared_goods_and_restock · b111_drop_pool_backpressure](../src/world/scripted/tests/survival.rs), [inventory · consumables](../tools/test_survival.py), [partners](../tools/test_gameplay.py), [street_plans · follow · all_entrances](../tools/test_town.py) |
| [B112](#b112) | [좀비의 추적과 근접 공격](implementation/b112.md) | [spawn · think · pursue · bite · survival.drive](../themes/sidewalk/server/world.lua), [enemy · step](../themes/sidewalk/assets/survival/field.js), [drawInfected · collapsed](../themes/sidewalk/assets/survival/infected.js) | [b112_b113_melee_and_sleep · b112_crowd_around_radio · b112_vehicle_contact_spares_people](../src/world/scripted/tests/survival.rs), [combat](../tools/test_survival.py), [encounter](../tools/test_gameplay.py) |
| [B113](#b113) | [맨손과 방망이 공격, 서로 밀치기](implementation/b113.md) | [choose · fight · contact](../themes/sidewalk/server/encounter.lua), [reaches · recoil · wound](../themes/sidewalk/server/world.lua), [aim](../themes/sidewalk/assets/scene.js), [hold · fight · applyImpact](../themes/sidewalk/assets/survival/field.js), [walker](../themes/sidewalk/assets/walker.js), [impact](../themes/sidewalk/assets/survival/effects.js) | [b113_push_wall_and_immunity](../src/world/scripted/tests/survival.rs), [combat · inventory](../tools/test_survival.py), [partners · encounter · inputs](../tools/test_gameplay.py) |
| [B114](#b114) | [체력과 기력, 동료 구조와 재시작](implementation/b114.md) | [energy · consume · hurt · aid · recover](../themes/sidewalk/server/world.lua), [targetOf · applyField](../themes/sidewalk/assets/survival/field.js), [rescue · update](../themes/sidewalk/assets/survival/hud.js) | [b114_down_aid_and_recover](../src/world/scripted/tests/survival.rs), [consumables](../tools/test_survival.py), [rescue](../tools/test_gameplay.py) |
| [B115](#b115) | [비상방송 부품 수집과 송신기 방어](implementation/b115.md) | [syncRadio · signal · wave · broadcast · finishWave · survival.pause](../themes/sidewalk/server/world.lua), [radio · plan](../themes/sidewalk/assets/survival/field.js), [report](../themes/sidewalk/assets/survival/hud.js), [paintRelay](../themes/sidewalk/assets/survival/items.js) | [b115_vacant_during_wave · b115_public_mission_retry_and_reset](../src/world/scripted/tests/survival.rs), [mission](../tools/test_gameplay.py) |
| [B116](#b116) | [생존 화면과 효과음, 마을 성능 검증](implementation/b116.md) | [render · nextStep · rest](../themes/sidewalk/assets/town.js), [createScene · draw](../themes/sidewalk/assets/scene.js), [createHud](../themes/sidewalk/assets/survival/hud.js), [createEffects](../themes/sidewalk/assets/survival/effects.js), [soundBoard](../themes/sidewalk/assets/survival/sound.js), [markers](../themes/sidewalk/assets/survival/field.js), [indexCar · survival.tick](../themes/sidewalk/server/world.lua) | [b101_sidewalk_idle_rejoin](../src/world/scripted/tests.rs), [b116_hundred_visitors_control_bursts](../src/world/scripted/tests/survival.rs), [layout · inputs · rejoin · reading](../tools/test_gameplay.py), [run](../tools/test_survival_load.py), [benchmark · measured_server](../tools/benchmark_sidewalk.py), [b97_traffic](../src/tests/world_meter.rs), [inspect](../tools/benchmark_sidewalk_browser.py) |
| [B117](#b117) | [공구함으로 수리하거나 철사 덫 설치하기](implementation/b117.md) | [repair · scatter · trigger · removeSlot](../themes/sidewalk/server/world.lua), [paintSupply](../themes/sidewalk/assets/survival/items.js), [bag](../themes/sidewalk/assets/survival/hud.js), [applyField](../themes/sidewalk/assets/survival/field.js) | [b117_repair_or_set_wire](../src/world/scripted/tests/survival.rs), [mission](../tools/test_gameplay.py) |
| [B118](#b118) | [조용히 걷기와 소리로 유인하기](implementation/b118.md) | [closest · vehicleSound](../themes/sidewalk/server/hunt.lua), [movementSpeed · honk · survival.tick](../themes/sidewalk/server/world.lua), [skeleton](../themes/sidewalk/assets/gait.js), [toggleStep · honk](../themes/sidewalk/assets/survival/field.js), [nextStep](../themes/sidewalk/assets/town.js) | [b118_footsteps_and_weather](../src/world/scripted/tests/survival.rs), [consumables](../tools/test_survival.py), [diversion · inputs](../tools/test_gameplay.py) |
| [B119](#b119) | [마을 내 집결 핀과 동료 찾아가기](implementation/b119.md) | [rally · survival.command](../themes/sidewalk/server/world.lua), [createRally · receive · expire · paint](../themes/sidewalk/assets/survival/rally.js), [append](../themes/sidewalk/assets/chat.js), [targetOf · plan](../themes/sidewalk/assets/survival/field.js) | [rally](../tools/test_survival.py), [rally](../tools/test_gameplay.py), [run](../tools/test_survival_load.py) |
| [B120](#b120) | [가방에서 부족한 물자 찾기](implementation/b120.md) | [bag · navigate](../themes/sidewalk/assets/survival/hud.js), [search · plan](../themes/sidewalk/assets/survival/field.js), [route · findPath](../themes/sidewalk/assets/streets.js), [choose](../themes/sidewalk/assets/scene.js), [nextStep · connect](../themes/sidewalk/assets/town.js) | [scout](../tools/test_gameplay.py), [all_entrances](../tools/test_town.py) |
| [B121](#b121) | [비상방송 성공 후 보급 경로 순환](implementation/b121.md) | [lot · deliver · broadcast](../themes/sidewalk/server/world.lua), [sync · targetOf](../themes/sidewalk/assets/survival/field.js), [destination](../themes/sidewalk/assets/survival/hud.js) | [b115_public_mission_retry_and_reset](../src/world/scripted/tests/survival.rs), [gather · defend · tour](../tools/test_radio_routes.py) |
| [B122](#b122) | [한빛동 양손 방망이와 타격 판정](implementation/b122.md) | [combatMotion · weaponRig · solve](../themes/sidewalk/assets/combat.js), [pose](../themes/sidewalk/assets/walker.js), [fight · contact](../themes/sidewalk/server/encounter.lua) | [b122_delayed_hit_rechecks_range_and_spares_bat](../src/world/scripted/tests/survival/outbreak.rs), [rig](../tools/test_outbreak.py) |
| [B123](#b123) | [한빛동 부위별 부상과 상처 치료](implementation/b123.md) | [injure · chart · dress · tick](../themes/sidewalk/server/wounds.lua), [healthPanel](../themes/sidewalk/assets/survival/health.js), [stride](../themes/sidewalk/assets/gait.js) | [b123_anatomy_bleeding_dress_and_body_recovery](../src/world/scripted/tests/survival/outbreak.rs), [health · rest · driving](../tools/test_outbreak.py) |
| [B124](#b124) | [한빛동 좀비 감염과 백신 운반자](implementation/b124.md) | [spawn · wound · scatter · aid](../themes/sidewalk/server/world.lua), [injure · cure · sync](../themes/sidewalk/server/wounds.lua), [search · plan](../themes/sidewalk/assets/survival/field.js) | [b124_probability_pickup_and_vaccine_does_not_clean_wounds](../src/world/scripted/tests/survival/outbreak.rs), [b123_b124_infection_boundaries_and_injury_penalties](../src/world/scripted/tests/survival/outbreak.rs), [health · driving](../tools/test_outbreak.py) |
| [B125](#b125) | [한빛동 창문 파손과 실내 추격](implementation/b125.md) | [cross · indoor · jump · land](../themes/sidewalk/server/breach.lua), [think](../themes/sidewalk/server/world.lua), [updatePane · paintWindow](../themes/sidewalk/assets/survival/breach.js) | [b125_all_window_approaches_and_interior_routes](../src/world/scripted/tests/survival/outbreak.rs), [breach · fence](../tools/test_outbreak.py) |
| [B126](#b126) | [한빛동 공격 속도와 밀치기, 균형과 일어서기](implementation/b126.md) | [commit · contact · topple · shove · tick](../themes/sidewalk/server/encounter.lua), [movementSpeed · recoil](../themes/sidewalk/server/world.lua), [combatMotion](../themes/sidewalk/assets/combat.js), [fallPose · collapsed · markCollapse](../themes/sidewalk/assets/survival/infected.js), [survivorPalette](../themes/sidewalk/assets/walker.js) | [b126_stride_and_eight_directions · b126_push_trips_and_rises · b126_infected_retains_pursuit_until_balance_fails](../src/world/scripted/tests/survival/realism.rs), [trips · pace](../tools/test_realism.py), [rig](../tools/test_outbreak.py) |
| [B127](#b127) | [한빛동 좀비의 손아귀에서 벗어나기와 물림](implementation/b127.md) | [attack · grab · hold · release](../themes/sidewalk/server/encounter.lua), [injure](../themes/sidewalk/server/wounds.lua), [run · sync](../themes/sidewalk/assets/survival/field.js), [stance · key](../themes/sidewalk/assets/survival/hud.js) | [b127_grip_escapes_and_no_attack · b127_scratch_grip_pause_and_bite · b127_ally_can_break_hold · b127_ally_rescue_cannot_replay_a_cancelled_swing · b127_grip_keeps_thinking_after_hearing_expires](../src/world/scripted/tests/survival/realism.rs), [grip · nails](../tools/test_realism.py) |
| [B128](#b128) | [한빛동 좀비가 기억하는 추격 대상](implementation/b128.md) | [remember · valid · closest · free](../themes/sidewalk/server/hunt.lua), [think · pursue · wake · provoke](../themes/sidewalk/server/world.lua) | [b128_memory_is_not_hearing · b128_first_contact_without_a_footstep · b128_shoving_without_footsteps_draws_pursuit](../src/world/scripted/tests/survival/realism.rs), [diversion](../tools/test_gameplay.py) |
| [B129](#b129) | [한빛동 낮은 담과 울타리 넘기, 창문 깨고 통과하기](implementation/b129.md) | [nearWindow · railLanding · crossPlayer · finish](../themes/sidewalk/server/breach.lua), [crossingAt](../themes/sidewalk/assets/survival/passage.js), [closeMotion · tuckLegs](../themes/sidewalk/assets/combat.js) | [b129_fence_both_sides_and_blocked_landing · b129_every_window_smash_enter_and_leave · b129_bare_hands_and_window_traffic](../src/world/scripted/tests/survival/realism.rs), [crossing](../tools/test_realism.py) |
| [B130](#b130) | [한빛동 감염 사망과 좀비로 변한 생존자](implementation/b130.md) | [collapse · recover](../themes/sidewalk/server/world.lua), [turn · sweep · retire](../themes/sidewalk/server/hunt.lua), [enemy · remains](../themes/sidewalk/assets/survival/field.js), [drawInfected](../themes/sidewalk/assets/survival/infected.js), [world.max_entities](../src/world/scripted/lua.rs) | [b130_own_body_survives_restart_and_stalks · b130_last_departure_in_full_pursuit · b130_full_room_replaces_and_expires_only_turned_bodies](../src/world/scripted/tests/survival/realism.rs), [turn](../tools/test_realism.py), [--turns](../tools/test_survival_load.py) |
| [B131](#b131) | [한빛동에서 좀비에게 붙잡힌 채 움직이기](implementation/b131.md) | [grab · hold · release](../themes/sidewalk/server/encounter.lua), [movementSpeed · tick · survival.drag](../themes/sidewalk/server/world.lua), [interrupt · walk](../themes/sidewalk/assets/town.js) | [b131_drag_does_not_break_grip](../src/world/scripted/tests/survival/realism.rs), [grip](../tools/test_realism.py) |
| [B132](#b132) | [한빛동 기본 달리기와 전력질주](implementation/b132.md) | [sprint · walk · steer](../themes/sidewalk/assets/town.js), [movementSpeed · energy · exert · tick](../themes/sidewalk/server/world.lua), [animateWalker](../themes/sidewalk/assets/gait.js), [update](../themes/sidewalk/assets/survival/hud.js) | [b132_sprint_spends_and_requires_release](../src/world/scripted/tests/survival/realism.rs), [sprint · pace](../tools/test_realism.py), [thumb](../tools/test_street.py), [movement](../tools/test_walk.py) |
| [B133](#b133) | [한빛동 좀비의 배회와 시간 동기화](implementation/b133.md) | [plan · sample · pursue](../themes/sidewalk/server/hunt.lua), [updateSky · think · publish](../themes/sidewalk/server/world.lua), [enemy · wanderOffset · step](../themes/sidewalk/assets/survival/field.js), [idleInterval](../themes/sidewalk/assets/scene.js) | [b133_wandering_matches_the_clock_wrap · b133_starting_lanes_have_clear_shoulders](../src/world/scripted/tests/survival/realism.rs), [wander](../tools/test_street.py), [inspect](../tools/benchmark_sidewalk_browser.py) |
| [B134](#b134) | [한빛동 문 열기와 닫기, 거리에 이어진 건물](implementation/b134.md) | [door · doorway · giveWay · cross](../themes/sidewalk/server/breach.lua), [surface · reaches · tick](../themes/sidewalk/server/world.lua), [route · acrossDoor](../themes/sidewalk/assets/streets.js), [drawDoor · sightline](../themes/sidewalk/assets/doors.js), [draw · hit](../themes/sidewalk/assets/scene.js), [nextStep · use](../themes/sidewalk/assets/town.js), [paint · shelter](../themes/sidewalk/assets/air.js) | [b134_](../src/world/scripted/tests/survival/realism.rs), [doors · pointer · cancel · forced_entry](../tools/test_street.py), [door_crowd](../tools/test_survival.py), [all_entrances](../tools/test_town.py), [breach](../tools/test_outbreak.py), [check_inside](../tools/test_atmosphere.py) |
| [B135](#b135) | [한빛동 창문과 출입구 배치](implementation/b135.md) | [layoutOf](../themes/sidewalk/assets/streets.js), [paneOf · paintWindow](../themes/sidewalk/assets/survival/breach.js), [elevations](../themes/sidewalk/assets/facade.js), [building · storefront](../themes/sidewalk/assets/buildings.js), [windows](../themes/sidewalk/assets/lighting.js), [drawCutWall](../themes/sidewalk/assets/interior.js), [advanceDoor · drawThreshold](../themes/sidewalk/assets/doors.js) | [check · crowded](../tools/test_depth.py), [testDepth](../tools/test_depth.js), [watchCrowd · doorBetween](../tools/test_depth_crowd.js), [doors](../tools/test_street.py), [breach](../tools/test_outbreak.py) |
| [B136](#b136) | [한빛동에서 겹쳐 보이는 물체와 클릭 순서](implementation/b136.md) | [draw · hit](../themes/sidewalk/assets/scene.js), [span · depthAt · overlapsCorner · depthPass](../themes/sidewalk/assets/depth.js), [prepareInterior](../themes/sidewalk/assets/interior.js), [hitDoor](../themes/sidewalk/assets/doors.js), [coversCar · hitCar](../themes/sidewalk/assets/vehicle.js), [composite](../themes/sidewalk/assets/projection.js), [leadMarker](../themes/sidewalk/assets/walker.js), [hit](../themes/sidewalk/assets/survival/field.js) | [check](../tools/test_depth.py), [testDepth](../tools/test_depth.js), [pointer](../tools/test_street.py), [building · driving](../tools/test_town.py), [브라우저 부하 검사](../tools/benchmark_sidewalk_browser.py) |
| [B137](#b137) | [좀비가 정면의 생존자를 발견하는 조건](implementation/b137.md) | [think · halt](../themes/sidewalk/server/world.lua), [closest · sees · gaze](../themes/sidewalk/server/hunt.lua), [visible · opening · intersects](../themes/sidewalk/server/breach.lua), [step](../themes/sidewalk/assets/survival/field.js) | [b137](../src/world/scripted/tests/survival/predation.rs), [sight](../tools/test_predation.py), [radio_trip](../src/world/scripted/tests/survival.rs), [mission](../tools/test_gameplay.py), [부하 검사](../tools/test_survival_load.py) |
| [B138](#b138) | [손톱에 의한 감염과 상처 구분](implementation/b138.md) | [attack · hold](../themes/sidewalk/server/encounter.lua), [hurt](../themes/sidewalk/server/world.lua), [injure · sync · cure](../themes/sidewalk/server/wounds.lua), [applyField](../themes/sidewalk/assets/survival/field.js) | [b138](../src/world/scripted/tests/survival/predation.rs), [transmission](../tools/test_predation.py), [nails](../tools/test_realism.py), [health](../tools/test_outbreak.py) |
| [B139](#b139) | [넘어진 좀비의 자세와 클릭 범위](implementation/b139.md) | [shove](../themes/sidewalk/server/encounter.lua), [sweep](../themes/sidewalk/server/hunt.lua), [markCollapse · fallPose · floorHit](../themes/sidewalk/assets/survival/fall.js), [collapsed · drawHead](../themes/sidewalk/assets/survival/infected.js), [enemy · hit](../themes/sidewalk/assets/survival/field.js), [addActor](../themes/sidewalk/assets/depth.js) | [verifyFloor](../tools/test_predation.js), [finish](../tools/test_predation.py), [testDepth](../tools/test_depth.js), [rig](../tools/test_outbreak.py) |
| [B140](#b140) | [누운 좀비 밟기와 양손 내려치기](implementation/b140.md) | [fight · low · contact](../themes/sidewalk/server/encounter.lua), [wound](../themes/sidewalk/server/world.lua), [wind · applyImpact](../themes/sidewalk/assets/survival/field.js), [combatMotion · weaponRig](../themes/sidewalk/assets/combat.js), [skeleton](../themes/sidewalk/assets/gait.js), [walker · paintContact](../themes/sidewalk/assets/walker.js), [draw](../themes/sidewalk/assets/scene.js), [impact](../themes/sidewalk/assets/survival/effects.js), [play](../themes/sidewalk/assets/survival/sound.js) | [b140](../src/world/scripted/tests/survival/predation.rs), [finish · poses](../tools/test_predation.py), [verifyFloor](../tools/test_predation.js), [testDepth](../tools/test_depth.js) |
| [B141](#b141) | [뒤쪽을 향해 돌아서며 공격하기](implementation/b141.md) | [fight · wind · applyImpact](../themes/sidewalk/assets/survival/field.js), [prepareStrike · steerStrike · pivotFeet · animateWalker](../themes/sidewalk/assets/gait.js), [weaponRig](../themes/sidewalk/assets/combat.js), [walker · crowdTile](../themes/sidewalk/assets/walker.js) | [senses](../tools/test_senses.js), [run](../tools/test_senses.py), [rig](../tools/test_outbreak.py) |
| [B142](#b142) | [해와 가로등에 따라 달라지는 그림자](implementation/b142.md) | [draw](../themes/sidewalk/assets/scene.js), [streetShadows · sunCast · castBody](../themes/sidewalk/assets/shadows.js), [lamp](../themes/sidewalk/assets/lighting.js), [contactShade](../themes/sidewalk/assets/projection.js), [carShadow](../themes/sidewalk/assets/vehicle.js), [shadow](../themes/sidewalk/assets/terrain.js) | [senses](../tools/test_senses.js), [check · crowded](../tools/test_depth.py), [inspect](../tools/benchmark_sidewalk_browser.py) |
| [B143](#b143) | [거리와 문에 따라 들리는 좀비와 타격음](implementation/b143.md) | [soundBoard](../themes/sidewalk/assets/survival/sound.js), [synthesize · throat](../themes/sidewalk/assets/survival/foley.js), [acoustics · locate · update](../themes/sidewalk/assets/survival/acoustics.js), [cue · swish · applyImpact · frame](../themes/sidewalk/assets/survival/field.js), [updatePane](../themes/sidewalk/assets/survival/breach.js) | [run](../tools/test_senses.py), [testSpatial](../tools/test_senses.js), [partners · reading](../tools/test_gameplay.py) |
| [B144](#b144) | [좀비가 타격과 유리 파손 소리를 좇는 조건](implementation/b144.md) | [fight · contact](../themes/sidewalk/server/encounter.lua), [glassHit · finish · doorway · cross](../themes/sidewalk/server/breach.lua), [sound · listen · closest](../themes/sidewalk/server/hunt.lua), [contactSound · think · survival.tick](../themes/sidewalk/server/world.lua) | [b144_impact_not_windup_and_origin_before_recoil 외 5건](../src/world/scripted/tests/survival/senses.rs), [b118_footsteps_and_weather](../src/world/scripted/tests/survival.rs), [run](../tools/test_senses.py), [run](../tools/test_survival_load.py) |
| [B145](#b145) | [역방향 프록시 뒤의 방문자 IP와 지도](implementation/b145.md) | [Config::load](../src/main.rs), [count_view](../src/web.rs), [Settings::validate · client_ip · forwarded](../src/visit_proxy.rs), [geoip::open · snapshot](../src/storage/geoip.rs), [Store::record_with_location](../src/storage/visits.rs) | [주소 판별과 HTTP·SQLite 검증](../src/tests/visit_proxy.rs), [Linux 위치 DB 검사](../src/storage/geoip.rs) |
| [B146](#b146) | [최근 24시간의 국가별 지도와 접속지 상세](implementation/b146.md) | [VisitorPanel.load](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/VisitorPanel.svelte), [read_report](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_report.py), [VisitMap.center](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/VisitMap.svelte), [countryView · clusterPoints · visibleArc](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/visitGeometry.ts), [network · drawTrails](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/trails.ts), [visit_map::start](../src/visit_map.rs) | [조회와 대표점](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/test_visits.py), [지도 경계와 경로](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/visit-map.test.mjs), [실행 화면](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visits.py) |
| [B147](#b147) | [방문 직전 사이트와 유입 경로별 기록](implementation/b147.md) | [count_view](../src/web.rs), [Referral::classify](../src/activity.rs), [initialize · Store::record_with_location](../src/storage/visits.rs), [read_report](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_report.py), [VisitTable](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/VisitTable.svelte) | [HTTP와 저장 범위](../src/tests/referrer.rs), [구버전과 필터](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/test_visits.py), [유입 경로 선택](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visits.py) |
| [B148](#b148) | [텔레그램으로 보호 글 열람 알림 받기](implementation/b148.md) | [Config::check](../src/main.rs), [routers_with_accounts · article](../src/web.rs), [Notifications::open · Notifications::record](../src/notifications.rs), [Sender::run](../src/notifications/delivery.rs) | [설정과 모의 Telegram 서버](../src/tests/community/telegram.rs) |
| [B149](#b149) | [한빛동 홈의 서버 접속 버튼](implementation/b149.md) | [home.html](../themes/sidewalk/templates/home.html), [mount · lobby](../themes/sidewalk/assets/join.js), [enter · connect · backToLobby](../themes/sidewalk/assets/town.js), [미리보기](../themes/sidewalk/assets/site.css) | [b102_sidewalk](../src/tests.rs), [b149_manual_join](../tools/test_sidewalk.py), [읽기 화면 분리](../tools/test_gameplay.py) |
| [B150](#b150) | [대한민국 시군구와 읍·면·동 방문 지도](implementation/b150.md) | INN 방문 통계 → 대한민국 · [VisitMap.zoomDistrict · loadTowns](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/VisitMap.svelte), [detailLevel · townsInView · mapNames](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/korea.ts), [KoreaCredit](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/KoreaCredit.svelte), [build](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tools/visit_korea.py) | [전국 도형과 확대](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/visit-map.test.mjs), [b150_korean_map](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visits.py) |
| [B151](#b151) | [INN에서 텔레그램과 웹훅 알림 설정하기](implementation/b151.md) | INN 알림 설정 → [submit · run](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/notifications/NotificationPanel.svelte), [manage](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/owner_request.py) → [POST /notifications/{request}](../src/web.rs), [Notifications::apply](../src/notifications/manage.rs), [save](../src/notifications/store.rs), [Fields::body](../src/notifications/template.rs), [Sender::deliver](../src/notifications/delivery.rs) | [설정과 전송](../src/tests/community/notifications.rs), [테스트 전송과 실제 방문](../src/tests/community/notifications/activity.rs), [양식](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/notifications.test.mjs), [Windows 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_notifications.py) |
| [B152](#b152) | [방문 조건으로 텔레그램과 웹훅 알림 만들기](implementation/b152.md) | INN 알림 설정 → [RuleEditor](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/notifications/RuleEditor.svelte), [Notifications::apply](../src/notifications/manage.rs), [Rule::matches](../src/notifications/rules.rs), [Notifications::record](../src/notifications.rs), [Fields::from_read](../src/notifications/template.rs) | [채널별 필터와 모의 수신기](../src/tests/community/notifications/activity.rs), [양식 검사](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/notifications.test.mjs), [규칙 저장](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_notifications.py) |
| [B153](#b153) | [INN의 사이트 보기로 연 방문 구분하기](implementation/b153.md) | [openPage](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/TopBar.svelte), [prepare_visit](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_service.rs) → POST `/open-page/{request}`, GET `/_inn/open/{ticket}` → [owner::take](../src/owner.rs), [issue · activate · Openings::finish](../src/web/opener.rs), [Referral::classify](../src/activity.rs) | [단일 사용과 보호 글](../src/tests/community/notifications/activity.rs), [만료](../src/web/opener.rs), [INN과 Chrome](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_activity.py) |
| [B154](#b154) | [방문 활동과 비밀번호 실패 기록 좁혀 보기](implementation/b154.md) | [article · count_view](../src/web.rs) → [Activity](../src/activity.rs), [initialize · Store::record_with_location](../src/storage/visits.rs) → INN 방문 통계 [activity_filters · read_report](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_report.py), [ActivityTable](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/ActivityTable.svelte), [ActivityControls.transfer](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/ActivityControls.svelte) | [실제 HTTP와 DB 이관](../src/tests/community/notifications/activity.rs), [필터와 집계](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/test_visits.py), [앱 연동](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_activity.py) |
| [B155](#b155) | [알림에 접속 IP와 추정 지역 표시](implementation/b155.md) | INN 알림 설정 → [draft · preview](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/notifications/model.ts) → [POST /notifications/{id} · merge](../src/notifications/manage.rs), [count_view](../src/web.rs) → [Store::record_with_location](../src/storage/visits.rs) → [Notifications::record](../src/notifications.rs) → [Fields::body](../src/notifications/template.rs) | [IP와 프록시](../src/tests/community/notifications/ip.rs), [지역 단위와 통계](../src/tests/community/notifications/location.rs), [미리보기](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/notifications.test.mjs), [Windows 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_notifications.py) |
| [B156](#b156) | [설정으로 콘텐츠 영역과 INN 탐색기 구성](implementation/b156.md) | [Sections::try_from · for_path](../src/sections.rs), [parse](../src/posts.rs), [Order::build · Catalog::collection](../src/posts/listing.rs), [collection · article](../src/web.rs), [Theme::collection_template](../src/theme.rs), [INN sections::read](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile/innk/sections.rs), [createContentTree](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts) | [설정·공개 범위·테마](../src/tests/content_sections.rs), [두 엔진의 실제 응답](../tools/check_workspace.py), [Windows 로컬·SSH](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_sections.py) |
| [B157](#b157) | [자동화 추정 프로그램별 방문 조회](implementation/b157.md) | INN 방문 통계 → 방문 기록 · [count_view](../src/web.rs) → [client · Client::program](../src/activity/agent.rs) → [initialize · Store::record_with_location](../src/storage/visits.rs), [activity_filters · read_report](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_report.py) → [ActivityTable.describeClient](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/ActivityTable.svelte) | [분류와 한도](../src/activity/agent/tests.rs), [HTTP와 이전 DB](../src/tests/community/notifications/activity.rs), [프로그램별 집계](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/test_visits.py), [Windows 화면](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_activity.py) |
| [B158](#b158) | [접속 유형에 마우스를 올려 User-Agent 확인](implementation/b158.md) | INN 방문 통계 → 방문 기록 · [count_view](../src/web.rs) → [UserAgentLog::recorded](../src/activity/agent.rs) → [initialize · Store::record_with_location](../src/storage/visits.rs) → [read_report](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_report.py) → [ActivityTable](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/ActivityTable.svelte) · [userAgentHint](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/visitHint.ts) | [헤더 유효성](../src/activity/agent/tests.rs), [저장 범위와 알림 분리](../src/tests/community/notifications/activity.rs), [보고서](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/test_visits.py), [실제 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_activity.py) |
| [B159](#b159) | [유입 주소 확인과 도메인 필터](implementation/b159.md) | INN 방문 통계 → 방문 기록·유입 경로 · [count_view](../src/web.rs), [Referral::classify](../src/activity.rs), [ReferrerLog::recorded · mask_query](../src/activity/referrer.rs), [Store::record_with_location](../src/storage/visits.rs), [read_report · referrer_domain](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_report.py), [referrerHint · latestReferrerHint](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/visitHint.ts) | [주소 보관](../src/tests/referrer.rs), [알림 분리](../src/tests/community/notifications/activity.rs), [보고서](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/test_visits.py), [실제 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_activity.py) |
| [B160](#b160) | [방문 기록 포함·제외 필터](implementation/b160.md) | INN 방문 통계 → 방문 기록·IP별·페이지별·지역별·유입 경로·지도 옆 목록 · [filterAction · excludeValue · changeFilters](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/visitFilters.ts), [VisitFilterMenu](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/VisitFilterMenu.svelte), [VisitorPanel.choose · load](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/VisitorPanel.svelte), [validate_query · report](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_service.rs), [exclude_visits · read_report](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_report.py) | [조건 전환](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/visit-filters.test.mjs), [DB와 지도](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/test_visits.py), [실제 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visit_filters.py) |
| [B161](#b161) | [폴더 목록과 정렬](implementation/b161.md) | `content/**/_index.md`, `/blog/?folder=경로` · [read · Index::build · resolve_aliases](../src/posts/folders.rs), [Order::build · Catalog::page](../src/posts/listing.rs), [Filter::resolve_folder · Menu::new](../src/navigation.rs), [index](../src/web.rs), [트리](../themes/default/navigation.html), [하위 폴더](../themes/default/index.html) | [정렬·검색·별칭·페이징](../src/tests/folders.rs), [Sidewalk 예제](../examples/sidewalk/content/rust/_index.md) |
| [B162](#b162) | [폴더 공개 범위 상속](implementation/b162.md) | `_index.md`의 `visibility`, 글 직접 주소, `/rss.xml`, `/sitemap.xml`, `/images/` · [Catalog::scan · parse](../src/posts.rs), [scan · CatalogCache::for_image](../src/reload.rs), [index · rss · sitemap](../src/web.rs), [resolve](../src/markdown.rs) | [비공개·보호·초안·이미지 권한](../src/tests/folders.rs) |
| [B163](#b163) | [INN 폴더 속성](implementation/b163.md) | INN 탐색기 → 폴더 우클릭 → 폴더 속성 · [FolderProperties](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/FolderProperties.svelte), [saveFolderValues](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/folderProperties.ts), [Workspace::folder · save_folder](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/folders.rs), [replace_policy](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/sftp_file.rs) | [앱과 서버·백업 복원](../tools/check_workspace.py), [로컬](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [SFTP](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/sftp.rs), [실제 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_folders.py) |
| [B164](#b164) | [Sidewalk 홈의 프로젝트 카드](implementation/b164.md) | `/` → `/projects/`, `/projects/이름/` · [home](../src/web.rs), [Catalog::collection_preview · Post::preview](../src/posts/listing.rs), [introduction](../src/markdown.rs), [홈](../themes/sidewalk/templates/home.html), [cover](../themes/sidewalk/templates/project-art.html), [스타일](../themes/sidewalk/assets/site.css) | [목록·권한·요약](../src/tests/content_sections.rs), [b164_project_cards](../tools/test_sidewalk.py) |
| [B165](#b165) | [카드 대표 이미지와 GIF](implementation/b165.md) | `/`, `/images/…`, INN 글 속성 · [card_preview](../src/markdown.rs), [Image::resolve](../src/images.rs), [cover](../themes/sidewalk/templates/project-art.html), [showCover](../themes/sidewalk/assets/header.js), [coverOptions](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/inlineImages.ts) | [b165_attachment_covers_respect_article_access](../src/tests/content_sections.rs), [b165_project_images](../tools/test_sidewalk.py), [편집기](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_project_cards.py) |
| [B166](#b166) | [글 고정과 홈 프로젝트 선택](implementation/b166.md) | `/`, INN 글 속성 · [Metadata · Entry](../src/posts.rs), [Order::build · Catalog::collection_preview](../src/posts/listing.rs), [home](../src/web.rs), [Sidewalk 홈](../themes/sidewalk/templates/home.html), [fields](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile/innk.rs), [Properties](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/Properties.svelte) | [b166_pins_are_optional_and_theme_scoped](../src/tests/content_sections.rs), [머리말](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [로컬과 SSH](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_project_cards.py) |
| [B167](#b167) | [Sidewalk의 접힌 폴더 메뉴](implementation/b167.md) | `/blog/`, `/blog/?folder=경로`, 글 주소 · [설정](../themes/sidewalk/theme.toml), [Theme::load](../src/theme.rs), [index · article](../src/web.rs), [경로와 접기](../themes/default/navigation.html), [폴더 아이콘](../themes/sidewalk/assets/site.css) | [초기 상태와 경로](../src/tests/folders.rs), [b167_folder_menu](../tools/test_sidewalk.py) |
| [B168](#b168) | [INN 블로그 폴더 정렬](implementation/b168.md) | `_index.md` → INN 탐색기 · [Index::build](../src/posts/folders.rs), [Workspace::order_menu_folders](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/folders.rs), [folder::sort](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/src/folder.rs), [saveFolder](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts) | [로컬](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [SSH](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/loopback_agent.py), [실제 앱](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_folders.py) |
| [B169](#b169) | [방문 통계에서 글과 외부 조회 열기](implementation/b169.md) | INN 방문 통계 · [googleSearch · ipLookup](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/visitLinks.ts), [createVisitAction](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/visitAction.ts), [filterAction](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/visitFilters.ts), [visitor_post](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/commands/ssh_command.rs), [resolve_post · read_report](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_report.py) | [주소 검사](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/visit-filters.test.mjs), [로컬과 SSH](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visit_actions.py), [지도](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visits.py) |
| [B170](#b170) | [방문 필터를 연결별로 기억하기](implementation/b170.md) | INN 방문 통계 → 클라이언트 설정 · [VisitorPanel.start · remember](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/visits/VisitorPanel.svelte), [visitor_filters](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/commands/ssh_command.rs), [preferences](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_service.rs), [ClientConfig::visit_filters](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/types/config/client_config.rs) | [검증과 복원](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/visitor_service.rs), [앱 재실행과 초기화](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visit_preferences.py), [SSH](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_visit_actions.py) |
| [B171](#b171) | [INN 코드 블록 간격과 줄 번호 고정](implementation/b171.md) | INN 읽기·편집 · [toPreviewBlocks · handlePreviewDblClick](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [fenceDecorations · sourceRow](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/codeFences.ts), [innTheme](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/markdownEditor.ts), [paintMinimap](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/paintMinimap.ts) | [화면 좌표와 줄 바꿈](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_code_blocks.py), [경계](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/frontmatter.test.mjs), [커서 왕복](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py), [미니맵](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_minimap.py), [문서 서버](../src/tests.rs) |
| [B172](#b172) | [INN 편집 상태에 따른 Ctrl+F 검색](implementation/b172.md) | INN 읽기·편집 · [handleShortcutEvent](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/shortcut.ts), [App.find](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/App.svelte), [openSearch](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/Sidebar.svelte), [focusSearch](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/FileControlSection.svelte), [findInDocument](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte) | [check_find_scope · Editor.find](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_editor.py), [문서 서버](../src/tests.rs) |
| [B173](#b173) | [INN Vim 모드와 저장 명령](implementation/b173.md) | INN 본문·상태바 · [vimExtensions](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/vimEditor.ts), [runFileCommand · saveContent](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [loadVim](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/vimSettings.ts) | [check_vim · check_pending_save · check_discard_images](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_vim.py), [문서 서버](../src/tests.rs) |
| [B174](#b174) | [INN과 Vim의 단축키 우선순위](implementation/b174.md) | INN 상태바 → Vim 모드 설정 · [record · choose · apply](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/VimSettings.svelte), [defaultOwner · readSettings](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/vimSettings.ts), [routeKey](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/vimEditor.ts) | [단위 테스트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/vim.test.mjs), [check_priorities · check_restart](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_vim.py), [문서 서버](../src/tests.rs) |
| [B175](#b175) | [Ctrl+W로 현재 탭 닫기](implementation/b175.md) | INN 글·도구 탭 · [handleShortcutEvent](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/shortcut.ts), [App](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/App.svelte), [closeTab](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/TabBar.svelte), [focusDocument](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte) | [check_tabs · check_shortcuts](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_vim.py), [터미널 닫기](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_capabilities.py), [문서 서버](../src/tests.rs) |
| [B176](#b176) | [Vim에서 줄 번호로 이동](implementation/b176.md) | INN 읽기·편집 · [firstKey · move](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/vimEditor.ts), [buildCodeBlockDecorations](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/markdownEditor.ts), [inCodeFence](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/codeFences.ts) | [check_line_numbers · check_restart](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_vim.py), [코드 블록](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_code_blocks.py), [문서 서버](../src/tests.rs) |
| [B177](#b177) | [INN Vim 읽기 커서](implementation/b177.md) | INN 읽기 본문·상태바 · [vimReader · renderedRow](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/vimReader.ts), [focusLoadedPreview · editFromCursor · exitEditMode](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [StatusBar](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/component/StatusBar.svelte) | [check_body · check_media · check_layout](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_vim_reader.py), [문서 서버](../src/tests.rs) |
| [B178](#b178) | [INN Vim 범위 복사와 블록 선택](implementation/b178.md) | INN 읽기·편집 본문 · [keydown · put](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/vimReader.ts), [motionRange · visualPut](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/vimReadSelection.ts), [yankBlock · blockPut](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/vimBlock.ts), [selectionKey · applyEdit](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/vimEditorSelection.ts) | [단위 테스트](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/vim.test.mjs), [Vim 실측 비교](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_vim_selection.py), [문서 서버](../src/tests.rs) |
| [B179](#b179) | [INN Vim 모드 스위치와 상태 표시](implementation/b179.md) | INN 하단 상태바 · [toggleVim](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/component/StatusBar.svelte), [applyVimSettings](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/vimSettings.ts), [apply](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/VimSettings.svelte), [setVim](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte) | [Windows 전환·저장·표시 검사](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_vim_switch.py), [문서 서버](../src/tests.rs) |
| [B180](#b180) | [폴더를 INN 탐색기 섹션으로 표시하기](implementation/b180.md) | INN 연결 관리 → 사이트 · [ExplorerSections](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/ExplorerSections.svelte), [ServerConfig::encode](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/types/config/server_config.rs), [open_server](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/workspace_service.rs), [createContentTree · sectionOf · project](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts) | [폴더와 이동](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/content-tree.test.mjs), [로컬·SSH 화면](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_archives.py), [문서 응답](../src/tests.rs) |
| [B181](#b181) | [웹 보관본과 이미지를 글 폴더에 저장하기](implementation/b181.md) | wayback → Archive URL · [archive_url · manage](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/wayback/main.py), [collect · original_copy](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/wayback/web_images.py), [is_snapshot · remove_entry](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/entries.rs), [Snapshot::open](../src/snapshot.rs) | [이미지와 삭제](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/tests/test_wayback.py), [묶음 글 이동](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [두 엔진](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_wayback.py), [b181_wayback_bundle_follows_the_visibility_of_its_article](../src/tests/wayback.rs) |
| [B182](#b182) | [Git 원본을 한 SSH 저장소에 폴더별로 보관하기](implementation/b182.md) | wayback → Git 보관 설정 · [settings · register · refresh](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/wayback/git_archive.py), [Vault.open · transfer](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/wayback/git_transport.py), [run_job.run](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service/run_job.py) | [실제 SSH와 임시 Git](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/tests/test_git_archive.py), [INN으로 Git 전송](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_git_archive.py), [INN 화면](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_archives.py), [문서 응답](../src/tests.rs) |
| [B183](#b183) | [SSH 사이트로 PC에서 수집한 웹페이지 보내기](implementation/b183.md) | INN → Archive URL → 이 PC에서 수집 · [openManualInput](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/PluginPanel.svelte), [execute_plugin](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service.rs), [local::prepare](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service/local.rs), [prepare_web · archive_url](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/wayback/main.py) | [수집과 오프라인 게시](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/tests/test_wayback.py), [작업 검증](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/plugin_service/site.rs), [패키지](../tools/local_preview/check.py), [문서 응답](../src/tests.rs) |
| [B184](#b184) | [로그인한 웹페이지 보관하기](implementation/b184.md) | INN → Archive URL → 로그인 정보 (선택) · [groupFields · executePlugin](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/PluginInputPopup.svelte), [credentials](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/wayback/session_headers.py), [Capture.document · asset](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/wayback/session_capture.py), [prepare_web · archive_url](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/wayback/main.py) | [인증 범위와 공개 확인](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/tests/test_wayback_session.py), [실제 INN 및 HTTP](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_wayback.py), [패키지](../tools/local_preview/check.py), [문서 응답](../src/tests.rs) |
| [B185](#b185) | [글 탭 제목과 읽던 위치 복원](implementation/b185.md) | INN → 열린 글 목록 · [document_title](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/mod.rs), [documentLabels](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/tabLabels.ts), [switchToFile · getFileContent](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte), [readingPosition · restoreReadingPosition](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/readingPosition.ts) | [탭 구분과 이동](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/content-tree.test.mjs), [WebView2 및 SSH](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_tabs.py), [문서 응답](../src/tests.rs) |
| [B186](#b186) | [INN 탐색기에서 모든 섹션 설정하기](implementation/b186.md) | INN 연결 관리 → 사이트 → 탐색기 섹션 · [readSections · applySections](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/SettingsPopup.svelte), [inspect_explorer](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/workspace_service.rs), [folderSections · hugoSections · splitLayout](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/explorerSections.ts), [createContentTree](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts) | [순서와 실제 경로](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/content-tree.test.mjs), [설정 저장과 재접속](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_explorer.py), [문서 응답](../src/tests.rs) |
| [B187](#b187) | [실제 글 폴더와 공개 주소 분리](implementation/b187.md) | `content/blog/` · `content/projects/` · `content/archive/` · [Sections::for_path · article](../src/sections.rs), [Catalog::scan · parse](../src/posts.rs), [collection](../src/web.rs), [INN의 InnkEngine::route](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile/innk.rs), [folderSections](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/explorerSections.ts) | [폴더별 주소·이전 주소 차단·공개 범위](../src/tests/content_sections/paths.rs), [파일과 방문 기록](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [Windows 로컬·SSH](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_section_paths.py), [문서 미리보기](../src/tests.rs) |
| [B188](#b188) | [Wayback 보관본을 새 탭에서 열기](implementation/b188.md) | `GET /_inn/snapshot/{key}` · [markdown](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/wayback/main.py), [render · links_snapshot](../src/markdown.rs), [snapshot · attachment](../src/web.rs), [Post::snapshot](../src/posts.rs), [Snapshot::open · response](../src/snapshot.rs), [file_ticket · renew_file](../src/login.rs) | [브라우저 테스트](../tools/test_snapshot.py), [권한과 스트리밍](../src/tests/wayback.rs), [공유 취소와 문서](../src/tests.rs), [INN 실행](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_wayback.py) |
| [B189](#b189) | [INN에서 폴더 파일 열기와 속성 편집](implementation/b189.md) | `content/**/_index.md` · [FolderSpec · BlogEngine](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile.rs), [folder_snapshot · save_folder · update_policy](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/folders.rs), [createContentTree · refreshFolder](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts) | [Windows](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_folders.py), [작업공간](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [SSH](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/loopback_agent.py), [문서](../src/tests.rs) |
| [B190](#b190) | [INN 폴더를 선택해 원문 열기와 목록 정렬](implementation/b190.md) | `content/**/_index.md` · [ExplorerGroup::of · Workspace::entries](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/mod.rs), [build_file_tree · sort_tree](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/file_service.rs), [selectNode · refreshList](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts), [onFileClick](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/sidebar/TreeNode.svelte) | [정렬](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs), [지연 응답](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/content-tree.test.mjs), [Windows](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_folders.py), [SSH](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_agent.py), [문서](../src/tests.rs) |
| [B191](#b191) | [밑줄로 시작하는 콘텐츠 폴더](implementation/b191.md) | `content/blog/_memo/` · [folders::content_entry](../src/posts/folders.rs) · [Catalog::scan](../src/posts.rs) · [reload::scan](../src/reload.rs) · [valid_folder](../src/sections.rs) · [INN validate_path](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/profile/innk.rs) · [inn-agent walk](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/src/main.rs) | [b191 서버](../src/tests/content_sections/paths.rs) · [탐색기](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs) · [원격 검색](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_agent.py) |
| [B192](#b192) | [INN 폴더와 글 파일의 공개 범위별 개수](implementation/b192.md) | `content/…/` · [FolderSummary](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/FolderSummary.svelte) · [workspace_folder_stats](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/commands/workspace_command.rs) · [FolderStats::count](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/folder_stats.rs) · [Scan::step](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/inn-agent/src/inventory.rs) | [집계](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/folder_stats.rs) · [화면](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_folder_stats.py) · [원격](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/loopback_agent.py) |
| [B193](#b193) | [INN 새 글의 폴더 경로와 선택 제목](implementation/b193.md) | `content/…/글.md` · [PathDialog.promptPath·submit](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/PathDialog.svelte) · [FolderPrefix](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/FolderPrefix.svelte) · [newPost](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/newPost.ts) · [Workspace::create](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/mod.rs) | [조합](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/content-tree.test.mjs) · [창과 저장](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_new_post.py) · [영역](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_sections.py) |
| [B194](#b194) | [INN 새 폴더의 _index.md 자동 생성](implementation/b194.md) | `content/…/_index.md` · [create_directory](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/entries.rs) · [initialize_folder·publish_folder](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/workspace/folders.rs) · [Sections::create](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/services/tree_service.rs) | [로컬](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/tests/workspace.rs) · [SFTP](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/loopback_sftp.py) · [화면](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_section_paths.py) |
| [B195](#b195) | [INN 하단 저장 상태와 자동저장 간격](implementation/b195.md) | `~/.inn_config.json` · `INN.local.client.json` · [StatusBar](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/component/StatusBar.svelte) · [apply](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/AutoSaveSettings.svelte) · [rescheduleAutoSave](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte) · [ClientConfig::save_settings](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/types/config/client_config.rs) | [설정 파일](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/types/config/client_config.rs) · [타이머·재시작](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_autosave.py) |
| [B196](#b196) | [INN 탭별 편집 상태와 자동저장](implementation/b196.md) | `content/…/글.md` · [DocumentTab](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/stores.ts) · [switchToFile·autoSaveBatch·persist](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte) · [TabDocument.change·save](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/tabDocument.ts) · [write·saveFolder](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/workspace/contentTree.ts) | [변경분·경로](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/content-tree.test.mjs) · [실제 탭](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_tab_saves.py) · [SSH](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_tabs.py) |
| [B197](#b197) | [INN 닫을 때 자동 저장](implementation/b197.md) | `~/.inn_config.json` · `INN.local.client.json` · [apply](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/AutoSaveSettings.svelte) · [ClientConfig::save_settings_at](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/types/config/client_config.rs) · [confirmLeave·closeChanges](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/content/MainContent.svelte) · [allowLeave](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/App.svelte) · [closeTab](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src/topbar/TabBar.svelte) | [설정 파일](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/src-tauri/src/types/config/client_config.rs) · [탭·연결·종료](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_tab_saves.py) · [취소·충돌](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_dialogs.py) |
| [B198](#b198) | [INN Windows 디버그 런처와 버전 정리](implementation/b198.md) | [build:debug](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tools/build-debug.mjs) · [lock_build·publish·prune](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tools/debug-app/src/bin/inn-debug-build.rs) · [current_app](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tools/debug-app/src/lib.rs) · [launch](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tools/debug-app/src/bin/inn-debug-launcher.rs) | [빌드 실패·잠금·보존](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tools/debug-app/src/bin/inn-debug-build.rs) · [실행 중 재빌드](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_debug_launcher.py) · [아이콘](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/tests/windows_icons.py) · [문서 미리보기](../src/tests.rs) |
| [B199](#b199) | [Sidewalk의 INN 픽셀 로고와 파비콘](implementation/b199.md) | `/`, `/blog/…`, `/projects/…`, `/guestbook/`, `/favicon.svg` · [홈 링크](../themes/sidewalk/templates/base.html) · [자세 전환](../themes/sidewalk/assets/site.css) · [restMark](../themes/sidewalk/assets/header.js) · [파비콘](../themes/sidewalk/favicon.svg) · [Theme::load](../src/theme.rs) · [favicon](../src/web.rs) | [b199_inn_mark](../tools/test_sidewalk.py) · [b102_sidewalk · documentation_preview](../src/tests.rs) |

## B01

`GET /blog/`은 날짜 내림차순 목록입니다. 같은 날짜라면 주소순입니다. `GET /blog/글경로/`는 글 하나를 엽니다. 서버는 요청마다 `content_dir`의 파일 정보를 확인하고 변경이 있으면 [목록을 다시 만듭니다](#b40). 같은 주소의 공개 글이 둘이면 중복 오류를 반환합니다.

본문은 Comrak으로 변환하며 표, 취소선, 체크리스트와 자동 링크를 지원합니다. 원문 HTML은 실행하지 않습니다. 사이트 안의 글 링크는 공개 목록에서 찾습니다. 같은 폴더의 이미지도 본문 접근이 허용된 뒤 읽습니다. 작성자가 공개 본문에 직접 적은 텍스트나 외부 링크는 그대로 공개되므로 주의하세요.

## B02

`themes/<theme>/` 아래의 MiniJinja HTML 템플릿, CSS, 선택 사항인 [theme.toml](../themes/default/theme.toml)을 교체합니다. 화면마다 `site_title`과 `section`을 받습니다. 블로그에서는 `menu`와 `filter`도 사용합니다. 글 정보에는 `title`, `url`, `date`, `protected`, `category`, `tags`가 들어 있습니다.

| 파일 | 전달 값 및 역할 |
| --- | --- |
| [home.html](../themes/default/home.html) | 홈에 최근 글 세 편 표시. 블로그와 [posts.html](../themes/default/posts.html) 공유 |
| [index.html](../themes/default/index.html) | `posts`에 현재 페이지의 글, `heading`에 선택 이름, `pagination`에 건수와 이동 링크 전달. `shared_pages`에 [공유](#b82)로 열리는 제목·주소 전달 |
| [navigation.html](../themes/default/navigation.html) | `menu.total`, `menu.categories`, `menu.tags`와 현재 `filter`로 메뉴 출력 |
| [labels.html](../themes/default/labels.html) | 목록과 본문에 공통으로 쓰는 카테고리 경로와 태그 링크 |
| [unlock.html](../themes/default/unlock.html) | `post`와 실패 여부 `failed`. `post.url`로 `password`를 POST하는 폼 |
| [post.html](../themes/default/post.html) | `post`, 읽기 허용된 HTML `body`, `toc`, `series_posts`, `login`과 댓글, 공유로 연 경우 `through_link`. 본문에만 `safe` 적용 |
| [base.html](../themes/default/base.html) | 공통 상단 메뉴와 블로그 전용 사이드바, RSS 자동 발견 태그 |
| [style.css](../themes/default/style.css) | `GET /style.css`에서 제공하는 스타일시트 |
| [article.js](../themes/default/article.js) | `GET /article.js`에서 제공하는 코드 복사와 이미지 확대 스크립트 |
| [share.png](../themes/default/share.png) | `GET /share.png`에서 제공하는 공유 카드의 기본 이미지 |

템플릿은 서버가 읽습니다. HTML 파일이나 콘텐츠 디렉터리를 웹 경로로 연결하지 않습니다. 테마에는 공개 기능의 활성화 여부를 `features`로 전달합니다. 비밀번호, 해시, DB 경로와 지역별 방문 통계는 전달하지 않습니다. 비공개 글은 해당 상세 화면에만 전달합니다.

## B03

`visibility: public`인 글만 목록과 RSS에 넣습니다. `private`은 [직접 주소](#b22)로만 열립니다. `draft` 또는 표시 속성을 생략한 글은 직접 접속해도 404입니다. 변경 사항은 다음 요청부터 반영됩니다.

## B04

`hash-password` 명령으로 만든 Argon2id 해시를 `password_hash`에 넣습니다. 개별 해시가 없으면 [공통 보호 설정](#b42)을 따릅니다. 빈 값과 해시 형식 오류는 일반 글로 처리하지 않습니다.

[공유 링크](#b82)의 열람 권한이 없으면 보호 글의 GET은 입력 폼을 반환합니다. 같은 주소로 보낸 POST에서 비밀번호가 틀리면 403과 입력 폼을, 맞으면 본문을 반환합니다. 동시에 두 건까지 검증하고 초과 요청에는 429를 반환합니다. 일반 비밀번호 제출은 글을 다시 여는 권한을 저장하지 않습니다. [이미지 전용 쿠키](#b87)는 해당 첨부만 허용합니다. 응답은 `Cache-Control: private, no-store`를 사용합니다.

## B05

`GET /rss.xml`은 RSS 2.0입니다. 항목마다 제목, 절대 주소, 주소 기반 식별자와 날짜가 있다면 발행일을 제공합니다. 날짜는 UTC 자정으로 기록합니다. 공개된 보호 글도 포함합니다. 요약, 본문, 태그, 첨부파일과 해시는 포함하지 않습니다. 별도 JSON 목록은 없습니다.

## B06

`GET /blog/?category=개발/Rust`는 해당 분류와 하위 분류를 포함합니다. 폴더에서 유도한 기본 경로를 글의 `category`로 변경할 수 있습니다. 테마의 `category_depth`는 메뉴에 표시할 최대 깊이입니다. 0이면 전체입니다. 글을 열면 현재 분류 경로에서 보이는 가장 깊은 항목을 선택 색상으로 표시합니다.

## B07

`GET /blog/?tag=Rust`는 대소문자까지 일치하는 태그를 가진 글을 보여줍니다. 분류 선택은 한 번에 하나만 허용합니다. 공개 결과가 없는 필터는 404입니다. 비공개 글과 보호 글은 카테고리와 태그 집계에서 제외합니다.

## B08

`date: YYYY-MM-DD`를 작성일로 사용합니다. 목록, 본문, 보호 글 입력 화면에서 같은 날짜를 표시합니다. 날짜를 생략하면 날짜 표기와 RSS 발행일을 생략합니다.

## B09

`POST /comments/blog/{글 경로}/`에서 글별 댓글을 받고 [고유 ID](#b16)로 연결합니다. 공개와 보호 상태의 댓글은 별도로 보관하며 글 읽기 허용 이후에만 조회하고 등록합니다.

## B10

`GET /guestbook/`과 `POST /guestbook/`에서 공개 방명록을 처리합니다. 댓글과 방명록은 로컬 관리 포트에서 삭제할 수 있습니다.

## B11

연결 상대 IP 또는 [신뢰한 프록시](#b145)가 전달한 IP를 기준으로 국가와 도시별 HTML 조회 수를 집계합니다. 기본값은 IP 원문을 저장하지 않으며 누적치는 로컬 관리 화면의 `GET /`에서 확인합니다. [B74](#b74)에서 상세 기록을 별도로 켤 수 있습니다.

## B12

기본 설정에서 `GET /projects/`는 콘텐츠 폴더의 `projects/` 아래 공개 문서를 프로젝트로 소개합니다. 일반 글과 RSS에서는 제외합니다.

## B13

기본 상단 메뉴는 홈, 블로그, 프로젝트, 방명록 순입니다. [콘텐츠 영역](implementation/b156.md)에서 홈과 방명록 사이의 메뉴를 구성합니다. 블로그 목록과 글 화면에서만 [사이드바](../themes/default/navigation.html)를 보여주며, 카테고리와 태그 아래에 RSS 구독 링크를 둡니다. [기본 스타일](../themes/default/style.css)은 스크롤바 자리를 유지해 메뉴의 가로 이동을 막습니다.

## B14

`/blog/`와 글 화면에서 폴더 이름은 목록 링크이고 왼쪽 아이콘은 하위 메뉴를 접고 펼칩니다. 테마의 `category_collapsible`과 `category_default_open`은 각각 접기 사용과 초기 펼침을 제어합니다. 생략하면 둘 다 `true`입니다. [Sidewalk](#b167)는 현재 경로만 펼칩니다. 긴 메뉴는 본문과 별도로 스크롤됩니다.

## B15

일반 글과 보호 글의 주소는 `/blog/글경로/`입니다. 프로젝트는 `/projects/`를 유지합니다. 공개 상태인 글의 이전 주소로 들어오면 새 주소로 308 응답을 보냅니다. 파일을 옮기면 주소도 바뀝니다.

## B16

서버가 처음 읽는 블로그 글에 `id`가 없으면 UUID v4를 Markdown에 기록합니다. 파일을 옮기거나 이름을 바꿔도 같은 ID의 댓글이 유지됩니다. 기존 경로 기반 댓글은 최초 실행 시 한 번 이전합니다. 프로젝트와 방명록에는 적용하지 않습니다.

## B17

루프백 서버에서 `hot_reload = true`로 설정하면 현재 테마와 콘텐츠 폴더의 변경을 감지합니다. `GET /_reload.js`와 `GET /_reload`는 이때만 활성화됩니다. 화면에 보이는 탭만 버전을 확인하고 서버는 즉시 응답합니다. 여러 탭에서 카테고리를 이동할 때도 변경 확인 요청이 연결을 오래 점유하지 않습니다. CSS는 화면을 유지하며 교체하고 Markdown, 이미지, HTML과 테마 설정을 바꾸면 페이지를 다시 엽니다. 입력 중에는 갱신을 미루고 비밀번호 제출 응답과 관리 화면은 제외합니다.

## B18

댓글과 방명록은 닉네임을 생략하면 익명으로 등록합니다. 환경 변수로 설정된 Google·GitHub의 `/auth/{provider}/login`과 `/auth/{provider}/callback`에서 로그인하고 `POST /auth/logout`으로 로그아웃합니다.

## B19

`index.md` 옆이나 `images/` 아래에 이미지를 넣습니다. 단일 파일은 `글이름.assets/`를 사용합니다. 본문의 상대 경로를 [이미지 요청 주소](#b87)로 바꿉니다.

## B20

`GET /blog/?series=이름`에서 공개 일반 글을 `series_order`와 작성일 순서로 읽습니다. 카테고리와 독립적으로 묶이며 상세 화면에도 같은 순서로 표시합니다.

## B21

열람 가능한 글의 제목마다 고유한 앵커를 만들고 테마에 `toc` 목록으로 제목, 단계와 ID를 전달합니다. 기본 위치는 본문 위입니다.

## B22

비공개 글은 목록, 메뉴, 태그, 시리즈, RSS와 링크 변환에서 제외합니다. 정확한 `/blog/글경로/`로 접근하면 일반 글과 같은 템플릿을 사용합니다. 비밀번호가 있으면 같은 주소에서 검증합니다.

## B23

`POST /comments/blog/{글 경로}/`와 `POST /guestbook/`에서 작성자 계정으로 수정·삭제합니다. 익명·닉네임 사용자는 작성 시 설정한 삭제 비밀번호를 직접 입력하거나 [기억한 정보](#b27)로 삭제할 수 있습니다. 보호 글에 댓글을 쓰려면 공유 링크로 읽는 중에도 글 비밀번호를 확인합니다.

## B24

관리 포트에서 `POST /delete/{id}`로 등록된 댓글과 방명록을 개별 삭제합니다. `POST /accounts`는 공급자와 계정 ID를 기준으로 차단, 해제 또는 전체 삭제를 처리합니다. 일괄 삭제는 확인이 필요합니다. 차단 시 신규 작성과 수정을 막고 본인 삭제를 허용합니다.

## B25

`POST /comments/blog/{글 경로}/` 또는 `POST /guestbook/`에서 삭제 비밀번호를 설정하면 같은 브라우저에서 다음 등록에 이름과 삭제 비밀번호를 재사용합니다. 페이지 이동이나 작성에 성공할 때마다 30분씩 갱신합니다. `POST /auth/logout`의 **기억 해제**로 종료할 수 있습니다.

## B26

`GET /blog/?q=검색어`는 공개 글의 제목·태그·본문에서 검색어를 모두 포함한 글을 찾습니다. 공개 보호 글은 제목만 검색합니다. 비공개 글, 초안과 프로젝트는 제외합니다. 카테고리·태그·시리즈 중 하나를 먼저 선택해 범위를 좁힐 수 있습니다.

## B27

같은 익명 세션에서 등록한 댓글과 방명록은 `POST /comments/blog/{글 경로}/`와 `POST /guestbook/`에서 삭제 비밀번호를 다시 입력하지 않고 삭제할 수 있습니다. 만료되거나 기억을 해제하면 다시 입력합니다. 보호 글 비밀번호 확인과 계정의 수정 권한은 유지합니다.

## B28

`GET /blog/{글 경로}/`의 본문과 댓글 사이에 같은 시리즈의 이전 글과 다음 글을 표시합니다. 이동할 수 있는 방향만 표시하며, 시리즈가 없거나 한 편뿐이면 생략합니다. 글 하단과 보호 글 입력 화면의 전체 목록 링크를 제거했습니다.

## B29

`GET /blog/?page=2`에서 두 번째 페이지를 엽니다. 분류와 검색을 적용한 뒤 기본 테마는 한 페이지에 글 10개를 표시합니다. [테마 설정](../themes/default/theme.toml)의 `posts_per_page`가 0이면 한 페이지에 모두 표시합니다.

## B30

블로그 목록과 글 화면에서 기본 테마는 사이드바에 태그 8개를 먼저 표시합니다. 더보기와 접기로 나머지를 열고 닫으며 선택한 태그는 보이는 영역에 둡니다. [테마 설정](../themes/default/theme.toml)의 `tag_limit`이 0이면 접지 않습니다.

## B31

본문을 읽을 때 Markdown 코드 블록에 지정한 언어를 Syntect로 분석합니다. 글자 색상은 테마에서 정의하며 언어가 없거나 분석에 실패하면 원문을 일반 텍스트로 표시합니다.

## B32

`GET /article.js`로 기본 테마의 코드 복사 버튼을 추가합니다. 클립보드를 사용할 수 없으면 코드 영역을 선택합니다.

## B33

기본 테마에서 본문 이미지를 클릭하거나 Enter 또는 Space를 누르면 대화상자에 크게 표시합니다. 원본 링크가 있는 이미지는 이동 동작을 유지합니다.

## B34

공개 페이지에 대표 주소와 설명을 넣습니다. `GET /robots.txt`에서 `GET /sitemap.xml`을 안내합니다. 비공개 글, 초안과 보호 글은 사이트맵에서 제외합니다.

## B35

공개 페이지의 제목, 주소, 설명과 이미지 정보를 Open Graph 태그로 제공합니다. 글의 `og_image` 값이 없거나 유효하지 않으면 테마의 `/share.png`를 사용합니다.

## B36

`POST /comments/blog/{글 경로}/`와 `POST /guestbook/`의 작성과 수정 요청을 같은 연결 IP 기준 60초에 12회로 제한합니다. 자동 등록 확인 필드에 값이 있으면 거절합니다.

## B37

`POST /comments/blog/{글 경로}/`에서 `parent_id`로 같은 글의 원댓글에 답글을 등록합니다. 한 단계까지 허용합니다. 원댓글이 삭제되면 답글은 남겨 두고 삭제 사실을 표시합니다.

## B38

`visits = true`일 때 `/blog/{글 경로}/`에서 본문을 열 때마다 글 ID별로 1회 집계합니다. 보호 글은 비밀번호 확인에 성공한 경우에만 집계하고 표시합니다. 홈과 목록에는 공개 일반 글의 조회 수만 표시합니다. 로컬 관리 화면의 `/#post-views`에서 비공개·보호 글을 포함한 집계를 확인할 수 있습니다.

## B39

`/blog/{글 경로}/` 본문에서 `![그림](images/pic.png){width=80% max-width=480px}`처럼 이미지마다 너비와 최대 너비를 지정합니다. 기본 테마는 원본 비율을 유지하며 본문 폭을 넘지 않도록 합니다. [이미지 편집](#b59)에서 정렬과 설명도 지정합니다.

## B40

`/blog/`, 글 상세, 검색, RSS 등에서 콘텐츠 변경을 검사한 후 정렬된 목록, 카테고리·태그·시리즈별 글 순서, 메뉴와 검색용 텍스트를 재사용합니다. 검색 결과 본문은 현재 페이지에 실리는 글만 발췌합니다. `python tools/benchmark.py`로 독립된 임시 저장소에서 성능을 측정합니다.

## B41

`innk check [--production] [--config 경로]`로 설정, 테마와 글을 변경 없이 검사합니다. `python tools/package.py`는 현재 OS용 실행 파일, 기본 테마와 예시 설정을 ZIP으로 묶습니다.

## B42

`innk hash-password --shared`로 생성한 `post_password_hash`를 서버 설정에 넣습니다. `protected: true`인 글과 프로젝트는 공통 비밀번호를 확인합니다. `password_hash`가 있으면 개별 비밀번호만 사용합니다. 공통 해시가 없을 때도 공통 보호 글은 잠겨 있습니다. `POST /blog/{글 경로}/`와 `POST /projects/{프로젝트 경로}/`에서 검증합니다.

## B43

연결한 서버의 설정이 글 형식을 결정합니다. innk는 `content_dir`의 Markdown을 읽고 일반 글의 UUID를 유지합니다. 편집기는 로컬 또는 SFTP에서 글과 이미지를 관리합니다. 서버 목록은 PC에, 사이트 설정은 서버 홈에 저장합니다. 공개 HTTP 편집 경로는 없습니다. 첨부와 이동은 [B58](#b58), 이미지 편집은 [B59](#b59)에서 확인합니다. [서버별 파일 규약](plan/profiles.md)에 입력 예시가 있습니다.

## B44

Windows에서 `start.cmd`를 실행하면 [Hugo](http://127.0.0.1:1313/)와 [innk](http://127.0.0.1:8082/)가 준비된 뒤 `INN.local.exe`가 열립니다. [예제 설정](../tools/local_preview/template/INN.local.json)은 두 서버의 시작과 최초 연결 등록에 사용합니다. [사용 방법](../tools/local_preview/template/README.md)에서 글 위치, 테스트용 비밀번호와 종료 방법을 확인할 수 있습니다. `stop.cmd`는 포함된 두 서버만 종료합니다.

## B45

왼쪽 위 연결 메뉴에서 SSH 서버와 로컬 폴더를 함께 추가·수정·선택·삭제합니다. 앱은 마지막으로 연 곳에 자동으로 로그인하거나 폴더를 복원합니다. 일반 앱은 `~/.inn_config.json`, 패키지는 `INN.local.client.json`을 사용합니다. [연결 방법](https://git.dongkim.dev/blog/im-not-notion/-/blob/main/docs/guide/WORKSPACES.md)

## B46

편집기 왼쪽의 돋보기로 현재 연결의 Markdown을 검색하고 일치한 부분을 강조합니다. 파일별 결과를 접거나 펼쳐 해당 줄로 이동합니다. 태그 필터는 OR와 AND를 지원하며 상위 폴더도 유지합니다. 공개 블로그 검색의 노출 규칙은 그대로입니다.

## B47

같은 파일 트리에서 글·폴더를 만들고 여러 단계로 펼치거나 접습니다. 드래그앤드롭, 우클릭 메뉴와 F2로 옮기거나 이름을 바꾸면 첨부와 열린 탭을 갱신합니다. 삭제는 경로 확인 후 처리합니다. SSH 도구와 Hugo 전용 도구의 사용 여부는 실제 연결이 결정합니다.

## B48

탭 오른쪽 **사이트 보기**는 현재 글의 주소를 엽니다. 글을 옮기거나 탭을 바꾸면 대상도 바뀝니다. 열린 글이 없으면 사이트 홈을 엽니다.

## B49

탭 오른쪽 **글 속성**으로 제목·날짜 등을 수정합니다. 연결에 따라 공개 범위·보호·사이트 보기 아이콘도 표시됩니다. 본문 더블 클릭으로 편집하고 이미지는 붙여넣습니다. 변경 내용은 [설정한 간격](implementation/b195.md)으로 자동 저장되며 `Ctrl+S`로 직접 저장할 수 있습니다. 하단 상태바에서 저장 상태를 확인하고 코드 줄 바꿈을 전환합니다.

## B50

INN 편집기의 왼쪽 아이콘 막대에서 탐색기, 검색, 서버 도구, 테마와 연결 관리를 사용합니다. 줄 번호, 현재 줄, 수정한 탭과 하단 커서 위치를 표시합니다. 시스템·밝게·어둡게 중 선택한 테마를 유지합니다.

## B51

본문을 편집할 때 `Ctrl+F`로 현재 글을 찾고 `Ctrl+H`로 바꾸기를 엽니다. 일치하는 위치와 전체 개수를 확인하며 대소문자, 단어 단위, 정규식 조건을 바꿀 수 있습니다. `Esc`로 찾기 창을 닫으면 편집을 계속할 수 있습니다.

## B52

INN에서 코드를 두 번 클릭하거나 편집 중에 커서를 옮기면 해당 코드 블록의 구분자와 언어 이름만 나타납니다. 다른 블록은 코드만 표시합니다. 줄 번호는 원문을 따릅니다. 클릭이나 방향키로 블록 위아래를 반복해서 드나들어도 구분자 때문에 스크롤이 한 줄씩 밀리지 않습니다.

## B53

INN이 작업 폴더마다 원문과 SHA-256을 보관합니다. SSH 사이트의 실행 폴더에 `inn-agent`를 두고 옵션을 켜면 같은 글을 다시 열 때 해시를 확인하고 변경한 구간만 저장합니다. 원격 본문·태그 검색, Hugo 섹션 목록과 같은 사이트 이미지 복사도 처리합니다. 연결할 때 실행할 수 없으면 일반 SFTP로 엽니다.

## B54

INN에서 Markdown·Hugo·innk 글 규칙과 로컬·SFTP 저장소를 독립적으로 선택합니다. 모든 연결에서 같은 명령으로 글과 폴더를 관리합니다. 글 속성은 문서마다, 서버 도구는 연결마다 지원하는 범위로 표시합니다. 로컬에서는 [플러그인 즉시 실행](#b57)을, SSH에서는 터미널, 원격 탐색기와 [서버 플러그인](#b55)을 제공합니다. [재시작](#b70)은 Windows 예제와 SSH의 Hugo·innk에서, [방문 통계](#b74)는 innk에서 사용할 수 있습니다. 연결을 전환하면 이전 작업의 요청은 새 서버에서 실행되지 않습니다.

## B55

INN의 SSH 연결에서 Hugo와 innk에 맞는 플러그인을 설치하고 수동·파일 훅·서버 cron으로 실행합니다. 동기화할 때는 PC와 서버의 숨김 파일을 각각 보존합니다. 예약 도구가 없어도 수동 실행과 훅은 사용할 수 있습니다. innk에서는 이미지 링크 검사와 설정·글·테마·SQLite 백업을 지원합니다.

## B56

`GET /blog/{글 경로}/`에서 서버가 읽기를 허용한 뒤 시리즈의 이전·다음 글을 계산하고 테마는 링크를 배치합니다. Hugo는 빌드 시 같은 공개 목록으로 홈, 검색 JSON, RSS, 사이트맵과 관련 글을 생성합니다.

## B57

INN의 로컬 Hugo와 innk에서 `verify-image-link`, `blog-backup`, [테마 배포](#b72)와 [Wayback](#b73)을 사이트별로 설치하고 직접 실행합니다. `INN.plugins/` 아래에서 실행 파일과 백업을 분리합니다. 이 작업은 블로그 HTTP 경로를 추가하지 않습니다. 로컬에서는 예약과 파일 훅을 실행하지 않습니다.

## B58

INN에서 새 Hugo 이미지를 `/글경로.md/파일명`으로 첨부합니다. 로컬 설정의 `staticDir`과 SSH 설정의 `image_path`를 존중하고 기존 공유 링크를 계속 읽습니다. 글 이동 시 해당 글의 이미지 링크를 갱신합니다. innk의 `.assets`와 `images` 규칙은 그대로 유지합니다.

## B59

INN 편집 모드에서 이미지에 마우스를 올리고 원문 버튼 옆 **이미지 속성 편집**을 누르면 해당 위치의 대체 문구, 설명, 너비, 최대 너비와 정렬을 편집하고 파일을 교체하거나 본문에서 제거할 수 있습니다. `/blog/{글 경로}/`와 `/projects/{프로젝트 경로}/`는 열람을 허용한 경우에만 이미지를 렌더링합니다. Hugo 테마와 이미지 플러그인도 설명과 배치 문법을 인식합니다. SSH Hugo의 미사용 이미지 정리는 기본값이 꺼져 있으며 글 전용 폴더로 한정합니다.

## B60

INN 편집 화면에서 Ctrl+. 또는 상태 표시줄로 문자를 검색해 넣습니다. 최근 사용과 즐겨찾기를 로컬에 보관합니다. `:rocket:` 등의 이름은 본문에서만 자동완성하고 저장할 때 실제 유니코드 문자를 사용합니다.

## B61

INN에서 글을 열면 오른쪽에 전체 글의 축소판과 현재 화면 범위를 표시합니다. 클릭, 드래그, 휠, 키보드로 글의 위치를 이동합니다. 읽기와 편집에서 모두 작동하며 글 영역의 너비가 480px 미만이면 기본 스크롤바를 씁니다. 방문자 화면과 글 저장 형식은 유지합니다.

## B62

전용 SSH 계정의 새 폴더에 Hugo·innk와 각 사이트의 `inn-agent`를 올립니다. SHA-256과 서버 내부의 HTTP 응답을 검사하고 성공하면 지정한 이름으로 확정합니다. `--check`로 같은 배포를 재검사할 수 있습니다. `--editor`를 붙이면 Windows INN으로 두 엔진의 에이전트·SFTP 저장, 검색, 이미지 이동과 충돌 처리를 확인합니다. 자동 검사 후 서버를 종료합니다. `preview.py`로 직접 실행하면 innk 8080과 Hugo 8081에서 외부 주소가 반영된 미리보기를 제공합니다.

## B63

같은 SSH 계정에 블로그가 여러 개 있으면 연결별로 **사이트 설정 폴더**를 지정합니다. 폴더마다 `.inn_server_config.json`에 엔진과 실행 경로, 단축키와 에이전트 설정을 저장합니다. 비워 두면 기존 SFTP 홈 설정을 유지합니다. `INN.local.exe`의 연결 목록과 마지막으로 연 사이트는 실행 파일 옆의 `INN.local.client.json`에 남습니다.

## B64

편집 중 Ctrl+. 또는 상태 표시줄의 웃는 얼굴로 커서 바로 아래에서 문자를 고릅니다. 창 크기와 커서 위치에 따라 왼쪽이나 위로 옮깁니다. 선택 영역을 그대로 사용하고 취소하면 본문에 포커스를 돌려줍니다.

## B65

저장·삭제와 도구 창은 편집기 테마, 제목 표시줄, 버튼과 키보드 동작을 공유합니다. 글을 바꾸면 [탭별 편집 상태](#b196)가 유지됩니다. 닫기 전에 저장 여부를 물을 때는 자동저장을 멈춥니다. 삭제는 대상 경로를 보여주고 처음에 취소 버튼을 선택합니다. 저장 충돌 시 편집본을 유지합니다.

## B66

이모지 창은 즐겨찾기 → 최근 → 전체 순으로 항목이 있는 첫 탭을 엽니다. 방향키, 마우스 이동, 검색으로 고른 문자를 입력할 위치에 파란색으로 강조합니다. Enter 또는 클릭으로 확정합니다. 미리보기는 자동 저장, 최근 사용과 실행 취소 기록에 남지 않습니다.

## B67

터미널, 원격 파일 탐색기, 플러그인이 글 옆의 탭으로 열립니다. 다른 탭으로 가도 글, 터미널 세션과 원격 폴더가 유지됩니다. 작업 표시줄과 하단 상태 표시줄에는 현재 테마의 회색을 사용합니다.

## B68

연결 관리에서 다른 서버의 사이트 설정이나 단축키를 읽어도 작업 중인 글과 SSH 연결을 유지합니다. 설정을 읽지 못하면 해당 입력 화면에 이유를 표시합니다.

## B69

innk는 [공개 범위 메뉴](#b80)에서 YAML의 `visibility`를 바꾸고, 등록한 Hugo는 눈 버튼으로 지정한 숨김 폴더와 원래 위치를 오갑니다. 글 목록의 숨김·초안과 [비밀번호 보호](#b79)는 함께 표시할 수 있습니다.

## B70

왼쪽 전원 버튼에서 현재 연결의 innk 또는 Hugo만 재시작합니다. Windows 예제와 원격 미리보기는 기존 포트와 실행 옵션을 유지합니다. 서버 파일과 다른 사이트의 프로세스를 보존합니다.

## B71

플러그인 탭에서 원본과 설치본을 비교합니다. 양방향 전송 전에 덮어쓸 대상을 확인하고 두 폴더를 다시 대조합니다. 한쪽에서 삭제한 일반 파일은 동기화하고 숨김 파일과 사용 설정은 각 위치에 남깁니다.

## B72

플러그인 탭에서 Deploy Theme를 실행하면 열린 사이트의 테마를 같은 엔진으로 검증하고 교체한다. Git으로 관리하는 테마는 원래 커밋을 안내하고 일반 테마는 사이트 밖에 보관한다. Hugo에서는 다음 글 저장과 전체 빌드가 겹치지 않도록 배포 후 진행 창을 표시한다.

## B73

플러그인에서 공개 URL을 단일 HTML로 보관한다. Hugo는 기존 보관함과 정적 페이지로, innk는 비공개 묶음 글로 생성한다. 선택한 글과 보관본만 삭제한다.

## B74

innk에서 왼쪽 방문 통계 버튼을 누르면 접속 국가와 도시 지도, 고유 IP 수, 페이지·본문 조회 수와 방문 기록을 확인합니다. 처음에는 최근 24시간을 표시하며 전체 기간과 과거 글별·지역별 누적치도 볼 수 있습니다. IP와 경로 수집은 기본으로 꺼져 있고 켜면 서버의 SQLite에 만료 없이 남습니다.

## B75

INN의 방문 통계 지도에서 저장된 도시 좌표와 서버의 외부 IP로 추정한 위치 사이를 빛의 궤적으로 표시합니다. 도착 위치를 이 기기에서 연결별로 보정하거나 자동 위치로 복원할 수 있습니다. 지도에서 휠로 확대·축소한 뒤 드래그로 이동할 수 있습니다. 공개 블로그에는 통계 경로가 없습니다.

## B76

Windows에서 `npm run build:debug`로 만든 `src-tauri/target/standalone-debug/im_not_notion.exe`는 개발 서버 없이 열립니다. `cargo test`를 실행해도 이 경로는 유지됩니다. [실행 중 다시 빌드](#b198)해도 같은 바로가기를 사용합니다. 디버그 로고 오른쪽 아래에는 예전 폴더의 빨간 몬스터가 표시됩니다. 실행 파일과 창에 같은 배지를 사용합니다. 릴리스 빌드는 파일명을 `INN.local.exe`로 바꿔도 기존 흑백 아이콘을 유지합니다.

## B77

INN 왼쪽 탐색기에서 폴더 이름이나 아이콘을 누르면 선택한 폴더가 펼쳐집니다. 선택한 폴더를 다시 누르면 현재 글을 유지한 채 접습니다. Hugo와 innk에서 [폴더 파일 표시](implementation/b189.md)가 켜져 있고 해당 폴더에 `_index.md`가 있으면 [원문 탭](implementation/b190.md)도 엽니다. 왼쪽 화살표로 글을 바꾸지 않고 접고 펼칠 수 있습니다.

## B78

INN 왼쪽에서 터미널, 원격 파일 탐색기, 플러그인, 방문 통계 버튼 옆의 세로선으로 탭 상태를 확인합니다. 현재 보고 있는 도구는 파란색, 열어 둔 다른 도구는 회색입니다. 탭을 닫으면 선이 사라집니다.

## B79

innk의 탭 오른쪽 자물쇠로 공통 비밀번호를 적용하거나 해제합니다. 공통 설정이 없으면 개별 비밀번호를 입력합니다. 글 속성에서도 개별 비밀번호를 설정·변경할 수 있습니다. 왼쪽 탐색기와 검색 결과에는 [공용과 개인 잠금](#b83)을 구분해 표시합니다.

## B80

innk의 공개 범위 아이콘은 한 번 누를 때마다 **공개 → 숨김 → 초안 → 공개** 순서로 바뀝니다. [우클릭](#b83)하면 중간 단계를 거치지 않고 선택한 값만 저장합니다. 파일 위치와 보호 설정은 유지합니다. 숨긴 글은 직접 주소로 접근할 수 있고 초안은 404로 응답합니다.

## B81

공개 글에서 같은 사이트의 숨긴 글이나 초안을 가리키는 Markdown 링크와 그 링크 문구를 본문, 검색 색인, 요약과 목차에서 제외합니다. 처음엔 공개였어도 저장 후 새 요청에 현재 상태를 적용합니다. 검색엔진이 이미 수집한 사본과 공개 글에 일반 문장으로 쓴 내용은 별도 관리가 필요합니다.

## B82

로컬 관리의 `/shares/`에서 비밀번호가 같은 공개 보호 글과 공개 보호 프로젝트를 묶어 한시적으로 공유합니다. `/_share/`가 발급 코드를 별도 열람 쿠키로 교환합니다. 발급 후 새로 쓴 글, 비공개 글과 초안은 제외합니다. 관리자는 링크별로 취소할 수 있고 방문자는 `POST /_share/end`로 열람을 끝낼 수 있습니다.

## B83

innk 글에서 공개 범위와 자물쇠 아이콘을 우클릭하거나 `Shift+F10`으로 열어 상태를 직접 선택합니다. 왼쪽 목록과 검색 결과에는 초안은 청록색 연필, 공용 잠금은 보라색 자물쇠, 개인 잠금은 분홍색 열쇠 구멍이 있는 자물쇠로 표시합니다. 글 하나에 공개 범위와 잠금 표시가 함께 나옵니다.

## B84

글과 프로젝트의 보관본 링크를 열면 서버가 권한을 확인한 후 HTML을 최대 64 KiB씩 전송합니다. 12 MiB가 넘는 기존 보관본도 지원합니다.

## B85

Windows용 INN이 SSH 연결을 시작할 때 서버와 ECDH 방식으로 키를 교환할 수 있습니다. 기존에 저장한 서버 정보와 글 관리 방식은 유지됩니다.

## B86

글과 프로젝트의 Markdown에서 `/blog/?category=개발%2FRust`처럼 도메인 없이 카테고리로 연결합니다. 공개된 일반 글이 없는 분류로 연결된 링크와 문구는 화면과 검색 본문에서 제외합니다.

## B87

본문에는 이미지 주소만 넣습니다. `GET /images/{글별 키}/{파일명}`은 현재 글이 참조하는 파일만 내려줍니다. 비공개·보호 글의 이미지는 해당 글을 열람한 브라우저에서만 볼 수 있습니다. 초안과 권한 없는 요청은 404입니다. 기본 테마 아이콘은 `/favicon.svg`에서 받습니다.

## B88

INN에서 innk 글에 붙여넣은 이미지는 `글이름.assets/` 또는 `index.md` 옆의 `images/`에 저장합니다. 글을 옮기거나 이름을 바꾸면 전용 폴더와 본문 링크도 따라갑니다. 교체·제거 후 저장할 때 마지막 참조가 사라진 첨부를 정리하며 같은 편집 화면에서 실행 취소하면 복원할 수 있습니다. 글을 삭제할 때는 전용 폴더에 다른 글이나 알 수 없는 파일이 없는지 먼저 확인합니다.

## B89

다른 PC에서 저장한 SSH 비밀번호를 읽을 수 없어도 INN 연결 목록을 열 수 있습니다. 해당 서버를 선택하면 연결 수정 화면에서 비밀번호를 다시 입력할 수 있습니다.

## B90

INN 탐색기에서 Ctrl·Shift 또는 박스로 글과 폴더를 선택해 한 번에 옮기거나 삭제합니다. 왼쪽 들여쓰기와 파일명 오른쪽 여백에서 박스 선택을 시작할 수 있습니다. 폴더를 선택하면 나중에 펼친 하위 항목도 함께 표시하며 작업은 상위 폴더에 한 번만 적용합니다.

## B91

Linux에서 사이트 폴더별로 `innk start`, `status`, `restart`, `stop`을 사용합니다. 중복 실행을 막고 재시작 전 설정을 검증하며 비정상 종료한 웹 서버를 자동 복구합니다. INN은 사이트 내부의 `.innk.sock`으로 상태 확인과 재시작을 요청합니다.

## B92

기본 설정에서 INN 탐색기는 `project/`를 블로그 카테고리로, `projects/`를 프로젝트 소개 영역으로 표시합니다. [탐색기 설정](implementation/b186.md)에서 이름과 순서를 바꿀 수 있습니다. 공개 메뉴와 주소는 [콘텐츠 영역](implementation/b156.md)을 따릅니다.

## B93

innk 사이트를 열고 사이드바의 댓글·방명록 버튼을 누르면 관리 탭에서 목록 조회, 개별 삭제, 계정 차단·해제와 작성 내역 전체 삭제를 할 수 있습니다. 보호 댓글은 내용을 전달하지 않습니다.

## B94

글과 프로젝트의 UUID로 이미지 주소를 유지합니다. 공개 이미지에만 ETag 재검증을 적용하고 비공개·보호 이미지 전용 쿠키는 마지막 정상 요청부터 30분간 유효합니다. INN에서 새 글의 첨부 경로가 기존 파일이나 폴더와 겹치면 생성을 중단합니다.

## B95

INN은 현재 글의 첨부 미리보기를 메모리에 보관합니다. 동일한 파일을 여러 번 삽입하거나 원문을 펼치거나 읽기와 편집을 전환할 때 같은 결과를 사용합니다. 다른 글로 전환하거나 다시 읽으면 비웁니다.

## B96

`templates/` 안의 화면과 부분 템플릿, `theme.toml`의 options를 지원합니다. 선택한 테마의 공개 폴더만 `/assets/`로 제공하며 ETag와 gzip을 사용합니다.

## B97

`[world]`를 켜면 허용한 방의 `/_world/{room}`에서 익명 접속과 안전한 종료, 입력량과 정원 제한, 틱 진행과 테마별 상태 저장을 담당합니다. 정상적으로 나갈 때는 접속 자리를 비우고 종료 코드와 사유를 돌려줍니다. `world.toml`이 없는 테마에는 기존 이동·공격·체력·부활·배치를 제공합니다. `tools/benchmark_world.py`로 방 수와 인원에 따른 서버 송수신량과 글 응답 시간을 측정합니다.

## B98

운영자가 `allow_scripts`를 켜면 테마의 `server/world.lua`를 읽습니다. 기존 테마는 피해량과 흔적 종류·수명을 반환하고, [B101](#b101) 테마는 입장·입력·시간 경과·퇴장 규칙을 등록합니다.

## B99

`examples/world/config.toml`로 예제 홈을 실행합니다. 두 방문자가 옥상에서 움직이고 꽃을 심거나 서로 물을 튀길 수 있습니다. 글 화면은 기본 테마를 사용합니다.

## B100

월드 소켓을 전용 스레드에서 처리하고, 변경된 방의 최신 상태를 블로그 DB 옆 `.world.sqlite3` 파일에 모아서 저장합니다. `world.toml`이 없는 테마는 `innk.world.v1`과 JSON을 같은 방에서 사용할 수 있습니다. 옥상의 이동 목표와 도착, 위치 보정 방식은 [B101](#b101)에서도 유지합니다.

## B101

테마가 `world.toml`에 객체·명령·이벤트 필드를 선언하면 `/_world/{room}`에서 `innk.world.v2`로 형식표를 한 번 전달합니다. 이후 `/_world/client.js`와 서버가 같은 번호·자료형으로 명령과 변경분을 주고받습니다. 새 게임은 테마의 선언, Lua 규칙, 화면을 교체하고 서버를 재시작해 적용합니다. 방별 Lua 실행 한도는 대기 중에도 매 호출에 적용하며, 한도를 갱신하는 과정에서 Lua 임시 객체가 쌓이지 않도록 관리합니다.

## B102

`sidewalk` 테마는 홈 `/`에서만 `/_world/town`에 접속합니다. 방문자는 도로, 주택과 상점이 있는 마을을 키보드, 클릭, 터치로 돌아다닙니다. 서버는 한 배치 정보로 부지와 충돌을 관리하고 브라우저는 카메라, 가림과 걷는 동작을 그립니다. 홈의 최근 글과 목록 화면의 제목은 앞에 기호를 붙이지 않고 본문과 왼쪽을 맞춥니다. 글과 RSS, 프로젝트, 방명록은 기존 콘텐츠 엔진을 사용합니다. [구현 및 지도 편집 방법](implementation/b102.md)

## B103

한빛동에서 건물을 누르면 입구까지 길을 찾아 들어갑니다. 문 가까이에서 E로 열고 닫을 수 있으며 이동은 `/_world/town`에서 보폭마다 검사합니다. [출입문과 추격](implementation/b134.md)

## B104

홈에서 주차된 차를 누르거나 차 옆에서 E를 눌러 운전합니다. W와 S는 전후진, A와 D는 조향, 스페이스는 제동, E는 하차입니다. 터치 운전도 지원합니다. `/_world/town`에서 차마다 운전자 한 명을 배정하고 위치를 공유합니다. 운전자가 연결을 끊으면 차는 그 자리에 멈춥니다.

## B105

미니맵은 `/_world/town`의 도로와 차량을 표시하고 열린 출입구에 다가가면 평면도를 거리 위에 겹칩니다. M이나 지도 터치로 전체 지도를 엽니다.

## B106

홈의 캐릭터는 마을 축척으로 키가 약 1.78m입니다. 실내외 모두 달리기로 출발하며 Shift를 누르면 전력질주합니다. 브라우저가 `/_world/town`에서 받은 위치와 속도로 발을 지면에 고정하고 반대쪽 팔을 흔듭니다. 동작 줄이기 설정에서도 팔다리가 움직입니다.

## B107

홈 왼쪽 아래에 반투명 대화 내역과 입력칸을 고정합니다. Enter나 터치로 입력을 시작하고, Enter 또는 전송 버튼으로 보내면 바로 게임 조작으로 돌아갑니다. `/_world/town`이 접속 번호를 붙이고 최대 240바이트의 메시지를 초당 한 번까지 전달합니다. 메시지는 서버에 저장하지 않습니다.

## B108

`/_world/town`에서 열린 문을 확인하고 입구를 향해 접근하면 외관을 투명하게 하고 그 자리에 1층을 그립니다. 주변 거리와 확대 배율을 유지하고, 입구에서 멀어지면 지붕과 외벽을 다시 그립니다.

## B109

홈 시계는 `/_world/town`에서 받은 기준 시각과 배속으로 진행합니다. 기본 하루는 실제 24분입니다. 시계는 실제 5초마다 게임 시각을 5분 단위로 표시하고 조명은 계속 변합니다. 해가 지면 가로등과 상점, 집 창문과 차 전조등이 밝아집니다.

## B110

서버가 맑음·흐림·비·뇌우·눈과 강도 0~100%를 정합니다. `/_world/town`에 입장하거나 날씨가 바뀔 때 받은 상태를 바탕으로 브라우저가 빗물과 웅덩이, 번개, 쌓이는 눈, 발자국과 바퀴 자국을 그립니다. 멈춰 서 있어도 브라우저 시간에 맞춰 비와 눈이 계속 내립니다. 동작 줄이기에서는 번개 섬광을 생략합니다.

## B111

사거리에서 G로 물자를 줍고 I로 가방을 엽니다. 놓은 물자는 같은 공간에 있는 다른 사람이 주울 수 있습니다. 한 물건을 동시에 주우면 먼저 처리한 한 사람만 얻습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b111.md)

## B112

마을에 배치된 좀비 네 종류와 감염으로 변한 생존자가 활동 중인 방문자를 따라갑니다. 공격 예고 없이 가까이서 긁거나 붙잡습니다. 충분히 빠른 차량은 좀비를 칠 수 있습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b112.md)

## B113

J로 좀비를 공격하고 Space로 가까운 좀비나 동료를 밀칩니다. 특정 상대는 우클릭으로 고릅니다. 다른 방문자는 밀려나도 체력이 줄지 않고 잠시 연속 밀치기를 피합니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b113.md)

## B114

1은 상처 처치, 2는 기력 회복, 5는 백신 사용입니다. 쓰러진 동료가 보이면 구조 안내로 구급상자와 동료를 찾고 G로 일으킵니다. 감염이 없으면 3초 뒤 R로 다시 시작할 수도 있습니다. 감염으로 사망하면 동료 구조가 불가능합니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b114.md)

## B115

한빛슈퍼, 우리약국과 동쪽 정비소에서 부품을 모아 한빛사거리 송신기를 켭니다. 두 무리를 30초간 막아 내면 90초 동안 송신기 주변이 안전해집니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b115.md)

## B116

홈에서만 상태 표시, 미니맵, 터치 조작과 선택형 효과음을 사용합니다. 글을 읽는 동안 조작을 멈추고 서버는 바뀐 상태를 공유합니다. 글 요청과 마을 전송량을 함께 측정합니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b116.md)

## B117

공구함 하나로 방망이 내구도를 최대 6 회복하거나 야외에 철사 덫 하나를 설치합니다. 덫은 한 번만 작동하고 주변 좀비 최대 네 마리를 저지합니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b117.md)

## B118

C로 발소리를 줄이거나 3으로 자명종을 설치합니다. 운전자는 Q로 경적을 울릴 수 있습니다. 밤에는 발소리가 더 멀리 퍼지고 빗속에서는 덜 퍼집니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b118.md)

## B119

V 또는 채팅 옆 핀으로 마을 안의 위치를 10초간 표시합니다. 동료가 알림을 눌렀을 때만 경로를 찾습니다. 게임 좌표만 사용하며 접속이 끝나면 핀은 사라집니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b119.md)

## B120

가방에서 없는 물자를 선택하면 같은 바닥이나 거리에서 갈 수 있는 건물로 이동해 줍습니다. 다른 방문자가 먼저 집으면 멈춥니다. 실내에서는 자동으로 밖에 나가지 않습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b120.md)

## B121

방송에 성공하고 안전 시간이 끝나면 사거리, 상가 골목, 북쪽 외곽, 남쪽 외곽 순서로 부품 세 개의 위치를 바꿉니다. 실패하면 기존 부품이 유지됩니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b121.md)

## B122

방망이를 두 손으로 쥐고 준비, 체중 이동, 타격, 복귀를 이어 갑니다. 타격 직전에 상대가 멀어지면 피해와 내구도 소모가 없습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b122.md)

## B123

H나 체력 표시를 눌러 머리, 몸통, 양팔과 양다리의 물림·열상·찰과상을 확인합니다. 부위를 골라 구급상자로 치료하거나 1을 눌러 우선 처치합니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b123.md)

## B124

감염된 뒤 120초 안에 백신을 써야 합니다. 백신 좀비를 쓰러뜨리면 절반의 확률로 백신을 떨어뜨립니다. G로 줍고 5로 사용합니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b124.md)

## B125

추격 중인 좀비가 낮은 담과 울타리를 넘습니다. 출입문과 창문 상태에 따라 열린 문을 지나거나 닫힌 문과 유리를 부수고 가구를 피해 따라옵니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b125.md)

## B126

맨손, 방망이, 밀치기의 준비와 복귀 시간이 다릅니다. 연달아 밀리면 좀비와 방문자가 넘어질 수 있습니다. 휘두르는 동안만 보폭을 줄이고 동작이 끝나면 [달리기](implementation/b132.md)를 이어 갑니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b126.md)

## B127

좀비의 다음 공격 시점은 화면에 표시하지 않습니다. 붙잡히면 천천히 움직일 수 있습니다. Space, 우클릭, 밀치기 버튼을 여러 번 눌러 벗어납니다. 물리면 반드시 감염되고, 손톱 공격은 5% 확률로 감염을 일으킵니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b127.md)

## B128

C로 조용히 걸으면 들키기 어렵습니다. 이미 따라오는 좀비는 같은 생존자가 28m보다 멀어질 때까지 추격합니다. 자명종으로 잠시 유인할 수 있습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b128.md)

## B129

B나 가까운 장애물의 버튼으로 담을 넘거나 창을 깹니다. 맨손으로 유리를 깨면 오른팔을 다칩니다. 깨진 창으로는 양쪽에서 드나들 수 있습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b129.md)

## B130

감염된 채 체력이 다하거나 2분이 지나면 캐릭터가 좀비로 변합니다. 4초 뒤 R로 다시 시작해도 이전 몸은 별도 좀비로 남습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b130.md)

## B131

좀비에게 붙잡혀도 방향키나 드래그로 천천히 버틸 수 있습니다. 잡은 좀비도 함께 움직입니다. 물리기 전에 여러 번 밀쳐 떼어 내세요. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b131.md)

## B132

이동을 시작하면 실내외 모두 바로 달립니다. Shift나 긴 터치 드래그로 기력을 써서 전력질주하고 C로 조용히 걷습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b132.md)

## B133

주변에 표적이 없을 때도 좀비가 조금씩 움직입니다. 같은 시작점과 경로를 공유하고 마을 시각에 따라 각 화면에서 위치와 보행 자세를 계산합니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b133.md)

## B134

입구에서 E나 문짝을 누르면 그 자리에서 문이 열리거나 닫힙니다. 문을 열고 직접 걸어 들어갈 수 있습니다. 좀비도 같은 문을 통과하고, 추격 중 닫힌 문을 부술 수 있습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b134.md)

## B135

건물마다 창문, 출입문, 진열대가 겹치지 않게 배치합니다. 밤에 불이 켜지거나 지붕이 걷히고 유리가 깨져도 같은 자리에 창틀이 남습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b135.md)

## B136

사람과 좀비의 발, 돌아가는 차량과 문짝, 건물과 선반의 실제 위치를 기준으로 겹친 부분을 그립니다. 실외에서 발과 앞벽의 깊이가 정확히 같으면 사람을 벽 앞에 그립니다. 건물 모서리에서 발 중심이 그림 밖으로 나가도 몸통이 겹치면 바닥과 벽을 기준으로 순서를 정합니다. 열린 문 앞뒤에 사람이 몰려도 가게 안과 길가의 경계를 유지하고, 화면에서 앞에 보이는 대상부터 클릭과 조준을 판정합니다. [한빛동 홈](http://127.0.0.1:8086/) · `/assets/depth.js` · [구현 및 검증](implementation/b136.md)

## 변경 기록 방법

기능을 추가할 때 다음 번호를 부여하고 `implementation/b번호.md`에 입력, 처리 과정, 실패 시 동작과 확인 방법을 적습니다. 이 파일을 미리보기 서버에서 읽을 수 있도록 제목과 `visibility: public`을 지정합니다. 기능 목록과 구현 문서는 `cargo test --locked documentation_preview`로 확인합니다.

같은 변경에 목록 행, 동작 설명, 구현 링크와 테스트를 포함합니다. 해당 모듈과 테스트에 같은 ID를 적습니다. 동작이 바뀌면 기존 ID의 문서와 테스트를 함께 수정합니다. 사용법이 바뀌면 README의 예제도 갱신합니다.

## B137

좀비 앞을 지날 때는 발소리가 작아도 눈에 띕니다. 반경 6m, 정면 120도 안에서 보이고 웅크리면 거리가 4.2m로 줄어듭니다. 유리창 너머가 보이고, 닫힌 문과 벽 뒤는 보이지 않습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b137.md)

## B138

좀비 손톱으로 찰과상이나 열상을 입으면 매번 5% 확률로 감염됩니다. 물리면 반드시 감염되고, 깨진 유리로 입은 상처에는 감염 판정이 없습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b138.md)

## B139

넘어지는 방향과 일어나는 단계에 맞춰 얼굴과 복장, 손발 위치가 바뀝니다. 바닥에 누운 좀비의 머리나 발을 눌러도 해당 좀비를 선택합니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b139.md)

## B140

기존 공격 조작으로 바닥의 좀비를 공격합니다. 맨손 상태에서는 발로 밟고 방망이를 들면 두 손으로 내려칩니다. 일어서거나 사거리에서 벗어나면 빗나갈 수 있습니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b140.md)

## B141

공격 전에 발을 바꿔 디디고 몸과 양손을 목표 쪽으로 돌립니다. 공격 버튼을 누르고 있을 때는 거리가 비슷하면 기존 상대를 우선합니다. 타격을 마치면 현재 이동 방향으로 돌아옵니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b141.md)

## B142

낮에는 건물과 사람의 그림자 길이와 방향이 함께 바뀝니다. 밤에는 가로등과 상점 조명 가까이에서 사람과 좀비의 그림자가 생깁니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b142.md)

## B143

스피커를 켜면 좀비가 가까워질수록 그르렁거림이 커집니다. 맨손 공격, 방망이 타격, 밀치기, 밟기를 소리로 구분하고 유리에 금이 갈 때와 깨질 때도 서로 다른 소리가 납니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b143.md)

## B144

서버가 실제 타격과 헛스윙, 문과 창문 파손을 구분합니다. 소리를 들은 좀비는 발생 지점을 살핍니다. 추격을 시작한 뒤에는 원래 목표를 우선합니다. [한빛동 홈](http://127.0.0.1:8086/) · `/_world/town` · [구현 및 검증](implementation/b144.md)

## B145

`GET /`, `GET /blog/`, 글과 프로젝트 등 성공한 HTML 조회와 보호 글의 잠금 해제에서 방문 IP를 결정합니다. `[visit_proxy]`를 설정하면 신뢰하는 프록시가 전달한 주소로 지역 통계와 INN의 상세 지도를 채웁니다. [설정과 검증](implementation/b145.md)

## B146

INN의 **방문 통계**는 최근 24시간을 엽니다. 세계 지도에서 국가당 대표점과 경로를 하나씩 보여 줍니다. 국가를 누르면 행정구역과 개별 접속지를 확대하고, 지역을 우클릭해 필터를 추가하면 표도 함께 좁혀집니다. [구현 및 검증](implementation/b146.md)

## B147

상세 수집을 켜면 외부 `Referer`에서 기본적으로 사이트만 저장합니다. [주소 저장 범위](implementation/b159.md)를 별도로 지정할 수 있습니다. INN의 **유입 경로**에서 사이트별 활동을 보고 방문 기록, IP, 지역과 함께 필터링할 수 있습니다. [구현 및 검증](implementation/b147.md)

## B148

`[telegram]`에 `protected_read`, `private_read`를 등록하면 보호 글과 비공개 글 본문을 열었을 때 알립니다. 잠금 화면과 실패를 따로 선택할 수 있습니다. [구현 및 검증](implementation/b148.md)

## B149

[한빛동 홈](http://127.0.0.1:8086/)의 **서버 접속**을 누를 때 마을 코드와 스타일을 불러오고 `/_world/town`을 엽니다. 글만 읽는 방문자는 방의 접속 인원에 포함되지 않습니다. [구현 및 검증](implementation/b149.md)

## B150

INN **방문 통계 → 대한민국**에서 지도를 확대하면 시군구와 읍·면·동의 경계가 보입니다. 구역에 마우스를 올리면 전체 지명이 나타납니다. 지도 배경을 확대해도 방문 집계와 서버가 기록한 위치는 유지됩니다. [구현 및 검증](implementation/b150.md)

## B151

innk에 연결한 INN의 **알림 설정**에서 텔레그램 대화나 HTTPS 웹훅을 등록하고 보호 글과 비공개 글의 열람 메시지를 직접 작성합니다. 창 아래에서 방문 알림의 저장 상태를 확인합니다. 테스트는 꺼진 채널에서도 가능하며, 켜고 저장하면 다음 방문부터 재시작 없이 알립니다. [구현 및 검증](implementation/b151.md)

## B152

INN에서 활동, 글 범위, 유입, 접속 유형과 경로 시작을 조합합니다. 한 채널에 여러 규칙이 일치해도 한 번만 보냅니다. [구현 및 검증](implementation/b152.md)

## B153

INN의 **사이트 보기**로 연 글과 그 글의 비밀번호 재시도를 유입 **INN**으로 구분합니다. 원래 글 주소와 공개 범위를 유지합니다. [구현 및 검증](implementation/b153.md)

## B154

INN **방문 통계**에서 잠금 화면, 비밀번호 실패, 비밀번호·공유 권한·비공개·일반 글 열람과 페이지 방문을 구분합니다. 필터를 표와 지도에 함께 적용하고 알림 조건으로 가져옵니다. [구현 및 검증](implementation/b154.md)

## B155

텔레그램과 웹훅 채널마다 접속 IP와 추정 지역을 따로 켭니다. 국가, 시·도, 도시를 각각 지정하거나 한 줄로 받습니다. 방문 기록에 쓰는 지역 정보를 추가 조회 없이 재사용합니다. [구현 및 검증](implementation/b155.md)

## B156

`config.toml`의 `sections`가 공개 메뉴와 [처음 표시할 섹션](implementation/b186.md)의 순서, 콘텐츠 영역을 정합니다. [폴더와 주소](implementation/b187.md)를 따로 지정할 수 있습니다. 기본값은 블로그와 프로젝트입니다. 제목 목록 또는 소개 카드를 선택할 수 있으며 비공개 글은 직접 주소에서만 열립니다. [설정 예시와 검증](implementation/b156.md)

## B157

**방문 통계 → 방문 기록**에서 자동화로 추정한 프로그램 이름을 우클릭해 **필터 추가**를 선택하면 같은 프로그램의 기록만 볼 수 있습니다. 이름을 모르면 **자동화 추정**만 표시합니다. [저장 범위와 검증](implementation/b157.md)

## B158

**방문 통계 → 방문 기록**에서 접속 유형이나 프로그램 이름에 마우스를 올리거나 키보드로 포커스를 옮기면 저장된 User-Agent를 표시합니다. `visit_user_agent`로 저장 범위를 정합니다. 원문이 없으면 툴팁이 열리지 않습니다. [설정과 검증](implementation/b158.md)

## B159

**방문 통계 → 방문 기록**은 외부 도메인만 표시합니다. 마우스를 올리면 해당 방문의 유입 주소, **유입 경로** 표에서는 최근 방문의 주소가 보입니다. 클릭하면 도메인과 경로를 Google에서 검색합니다. 우클릭으로 같은 호스트의 기록을 모아 볼 수 있습니다. `visit_referrer`로 저장 범위를 정합니다. [설정과 검증](implementation/b159.md)

## B160

**방문 통계**의 표, 지도, 지역 목록이나 비밀번호 실패 건수에서 값을 우클릭해 **필터 추가** 또는 **필터 제외**를 선택합니다. 프로그램 이름을 제외하면 해당 프로그램만, 접속 유형을 제외하면 그 유형 전체가 빠집니다. IP, 도메인, 지역 등 여러 조건을 조합할 수 있습니다. [사용법과 검증](implementation/b160.md)

## B161

[Sidewalk의 블로그 폴더](implementation/b161.md)는 실제 글 경로로 묶습니다. `_index.md`의 `title`, `weight`와 `description`으로 이름, 순서와 설명을 정합니다. 하위 폴더와 직속 글을 나눠 표시하고 폴더 검색에는 하위 글을 포함합니다. 예전 카테고리 주소는 `aliases`로 연결할 수 있습니다.

## B162

[폴더에 설정한 공개 범위](implementation/b162.md)는 모든 하위 글에 적용됩니다. `private`이면 공개 메뉴, 목록, RSS 등에서 빠지고 직접 주소는 열립니다. `draft`이면 직접 주소도 404입니다. 글에서 더 엄격하게 지정한 공개 범위와 비밀번호 보호는 유지합니다.

## B163

INN의 [폴더 속성](implementation/b163.md)에서 표시 이름, 순서, 설명과 공개 범위를 관리합니다. 상위 폴더에서 적용되는 제한을 안내하고 편집 중에 외부 변경이 있으면 저장을 멈춥니다. 폴더를 옮기면 설정이 따라갑니다.

## B164

[Sidewalk 홈](implementation/b164.md)에서 최근 글 5개 아래에 선택한 공개 프로젝트를 보여 줍니다. 선택한 프로젝트가 없으면 최대 3개를 자동으로 표시합니다. 제목, 소개와 태그가 있는 카드를 누르면 해당 프로젝트가 열립니다. **전체 프로젝트 보기**는 프로젝트 목록을 엽니다. 보여 줄 프로젝트가 없으면 이 영역을 생략합니다.

## B165

[프로젝트 카드의 대표 이미지](implementation/b165.md)는 `cover_image`로 선택한 본문 첨부 또는 첫 번째 유효한 첨부입니다. GIF는 카드가 화면에 들어오면 원본을 재생합니다. 이미지가 없으면 태그에 맞는 그림이 나타납니다.

## B166

INN의 [글 속성에서 고정](implementation/b166.md)을 켜거나 끄면 `pinned: true` 또는 `pinned: false`가 머리말에 저장됩니다. Sidewalk는 홈에 고정한 공개 프로젝트를 모두 표시합니다. 전체 프로젝트 목록의 순서와 공개 범위는 바뀌지 않습니다.

## B167

[Sidewalk 왼쪽 메뉴](implementation/b167.md)는 블로그 첫 화면에서 모든 폴더를 접고 폴더나 글을 열면 현재 경로만 펼칩니다. 폴더 그림은 열림과 닫힘 두 가지입니다. 하위 폴더가 있을 때 그림을 누르면 읽던 화면에서 메뉴만 바뀌고, 이름을 누르면 폴더 목록으로 이동합니다.

## B168

폴더 메뉴를 사용하는 innk 사이트에서는 [INN 블로그 탐색기](implementation/b168.md)도 형제 폴더를 `weight`, 표시 이름, 실제 경로 순으로 정렬합니다. 순서를 바꾸면 해당 단계의 목록을 갱신하고 처음 설정 파일을 만들면 그 폴더에도 새 행을 표시합니다. 비공개와 초안 폴더도 계속 관리할 수 있습니다.

## B169

**방문 통계**에서 글을 클릭하면 INN 편집기에서 엽니다. 외부 유입 도메인은 쿼리를 제외한 호스트와 경로로 Google을 검색하고, IP는 IPinfo에서 조회합니다. 지도 클릭은 확대만 합니다. 값의 포함·제외는 우클릭 또는 `Shift+F10`으로 선택합니다. [클릭 동작과 검증](implementation/b169.md)

## B170

방문 통계에서 적용한 포함·제외 조건과 검색어는 INN이 이 기기의 연결별 설정에 저장합니다. 다음에 같은 연결로 열면 최근 24시간부터 복원합니다. **필터 초기화**로 해당 연결의 저장값도 지웁니다. [저장 범위와 검증](implementation/b170.md)

## B171

INN에서 코드 블록은 직사각형 배경으로 표시되고 위아래에는 반 줄씩 간격이 생깁니다. 가로로 스크롤해도 줄 번호는 배경 바깥 왼쪽에 남습니다. 읽기와 편집을 전환해도 원문과 줄 번호는 유지됩니다. [화면 예시와 검증](implementation/b171.md)

## B172

읽기 화면이나 글을 열기 전에는 `Ctrl+F`로 [전체 글 검색](#b46)을 열고 제목이나 본문 일부를 찾습니다. 편집 중에는 같은 키로 저장 전 내용까지 포함해 [현재 글 안에서 검색](#b51)합니다. [동작과 검증](implementation/b172.md)

## B173

상태바에서 Vim을 켜면 `i`로 입력하고 `Esc`로 일반 모드에 돌아갑니다. `:w`는 저장 후 읽기 화면으로, `:wq`는 저장 후 탭 닫기로 이어집니다. [명령과 저장 실패 처리](implementation/b173.md)

## B174

Vim 설정창에서 키 조합을 누르거나 기능을 검색한 뒤 INN과 Vim 중 먼저 처리할 쪽을 선택합니다. 이 기기의 모든 연결에서 설정을 공유합니다. [우선순위와 기본값](implementation/b174.md)

## B175

`Ctrl+W`로 활성 글 또는 도구 탭을 닫습니다. 미저장 글에는 [닫을 때 자동 저장](#b197) 설정을 적용하고, 닫은 글은 `Ctrl+Shift+T`로 다시 엽니다. [닫기와 복원](implementation/b175.md)

## B176

Vim 모드에서 `:42`를 입력하고 `Enter`를 누르면 원문 42번째 줄로 이동합니다. 코드 블록의 구분선을 포함해 줄을 세며 `Ctrl+O`로 이전 위치에 돌아갑니다. [줄 번호와 화면 배치](implementation/b176.md)

## B177

Vim을 켜면 읽기 화면에 블록 커서와 원문의 줄·열이 보입니다. 클릭이나 `h j k l`로 이동하고 `i`로 글자 앞에, `a`로 뒤에 입력합니다. `:w`로 저장하면 읽던 위치에 커서가 남습니다. [읽기 커서와 입력 위치](implementation/b177.md)

## B178

2행에서 `3` → `y` → `↓`를 누르면 2~5행이 복사됩니다. `v`, `Shift+V`, `Ctrl+V`로 글자·줄·직사각형을 선택한 뒤 `y`로 복사합니다. 읽기 화면에서 `p`나 `P`로 붙여넣으면 편집기가 열립니다. [범위와 붙여넣기 규칙](implementation/b178.md)

## B179

상태바의 **일반 모드** 스위치를 누르면 파란 **VIM** 옆에 `READ`, `INSERT` 등 현재 동작이 표시됩니다. 다시 누르면 일반 모드로 돌아갑니다. 톱니바퀴에서 정한 단축키 우선순위는 그대로 유지됩니다. [모드별 표시와 전환 방법](implementation/b179.md)

## B180

**연결 관리 → 수정 → 사이트 → 섹션 추가**에서 글 폴더의 상대 경로와 표시 이름을 지정합니다. `archive`를 아카이브로, `archive/git`을 소스 코드로 나눠도 공개 메뉴와 글 주소는 유지됩니다. [섹션 저장과 조회](implementation/b180.md)

## B181

**Archive URL**은 원문 링크와 오프라인 HTML을 만들고, 이미지 파일을 함께 저장합니다. innk의 비공개 글은 직접 주소로 열립니다. Hugo의 정적 보관본은 공개됩니다. **Manage Archives**는 삭제 전에 수집한 원본 이미지와 사용자 수정본을 구분합니다. [파일 구성과 삭제](implementation/b181.md)

## B182

**Git 보관 설정**에 SSH 주소를 한 번 입력하고 **Git 저장소 보관**에서 원본마다 폴더를 지정합니다. 개별·일괄 실행과 서버 예약을 지원하며 대상 폴더를 직접 수정하면 갱신을 중단합니다. [원본 등록과 갱신](implementation/b182.md)

## B183

**이 PC에서 수집**을 선택하면 PC의 monolith가 페이지를 수집하고 연결한 SSH 서버가 글과 파일을 만듭니다. INN은 양쪽의 플러그인 원본과 활성 상태를 확인합니다. [수집 위치와 전달 데이터](implementation/b183.md)

## B184

**로그인 정보 (선택)**을 펼치면 이번 웹 수집에만 사용할 쿠키나 요청 헤더를 입력할 수 있습니다. innk에서는 직접 링크로 읽을 수 있는 비공개 상태로 저장하고, Hugo에서는 공개 확인 후 글과 첨부를 저장합니다. [로그인과 공개 범위](implementation/b184.md)

## B185

글 탭과 **열린 글 목록**에서 저장된 제목을 보여 줍니다. 같은 제목의 글에는 구분에 필요한 경로를 덧붙입니다. 탭으로 돌아오면 읽던 줄과 Vim 커서를 복원하고, 검색으로 열면 선택한 줄로 이동합니다. [탭 표시와 위치 복원](implementation/b185.md)

## B186

INN에서 **연결 관리 → 수정 → 사이트 → 탐색기 섹션**을 열면 선택한 폴더가 표시됩니다. 나머지 글을 모으는 기본 폴더는 선택 사항입니다. 섹션을 재정렬하거나 이름을 바꾸고 목록에서 빼도 사이트 메뉴와 글 주소는 유지됩니다. [설정 위치와 확인 방법](implementation/b186.md)

## B187

`sections`의 `folder`와 `url`로 글을 저장할 위치와 공개 주소를 정하고, `menu`로 상단 메뉴 표시를 고릅니다. 글 주소는 영역 안의 실제 폴더 경로를 따릅니다. 전용 폴더 예제는 하위 폴더의 이전 주소를 등록하지 않습니다. INN은 기본 폴더 없이 선택한 섹션만 표시할 수 있습니다. [일반 글 보관 폴더와 Wayback 보관함 구분하기](implementation/b187.md)

## B188

Wayback 글의 **보관본 열기**를 누르면 저장 당시의 페이지가 새 탭에 표시됩니다. 기존 글도 사용할 수 있습니다. 서버는 클릭할 때 글의 권한을 확인하고 HTML을 전송합니다. [사용법과 검증](implementation/b188.md)

## B189

Hugo와 innk의 탐색기에 `_index.md`를 표시합니다. 파일을 누르면 원문 탭을, 폴더를 우클릭하면 해당 영역에 맞는 속성 창을 열 수 있습니다. 섹션 제목의 **폴더 설정 파일 표시**는 이 기기에서 모든 연결에 적용됩니다. [프로그램별 동작과 저장 검증](implementation/b189.md)

## B190

INN은 하위 폴더 → 일반 글 → 폴더 파일 순으로 표시합니다. Hugo와 innk에서 폴더 이름이나 아이콘을 누르면 해당 폴더의 `_index.md`가 열립니다. 왼쪽 화살표로는 탭을 바꾸지 않고 목록만 접고 펼칩니다. [정렬과 폴더 선택 동작](implementation/b190.md)

## B191

innk는 `_memo/`와 `__notes/`를 일반 폴더로 처리합니다. INN에서 만들고 옮기거나 검색할 수 있습니다. `content/blog/_memo/day.md`의 주소는 블로그 폴더가 `blog`이면 `/blog/_memo/day/`입니다. 숨기려면 `_index.md`에 `visibility`를 지정합니다. [이름 규칙과 검증](implementation/b191.md)

## B192

INN의 폴더 속성에서 하위 폴더 수, 글 파일 수와 공개·비공개·초안별 개수를 봅니다. **하위 포함**을 끄면 한 단계만 셉니다. innk에서는 글 설정과 폴더 제한을 적용한 결과가 다를 때 두 행으로 보여 줍니다. [집계 기준과 원격 동작](implementation/b192.md)

## B193

새 글 창에서 파일명만 입력하면 `.md`를 붙이고 제목을 비웠을 때 파일명에서 확장자를 뺀 값을 사용합니다. 폴더는 흐린 색으로 표시합니다. 경로 위에 마우스를 올리면 강조되고 누르면 수정할 수 있습니다. [경로 편집과 기본 제목](implementation/b193.md)

## B194

탐색기에서 새 폴더를 만들면 innk와 Hugo는 `_index.md`를 함께 생성합니다. 기존 폴더나 일반 Markdown 연결에는 파일을 추가하지 않습니다. 상위 폴더의 공개 제한은 유지됩니다. [연결별 초기값과 실패 처리](implementation/b194.md)

## B195

글 하단의 **저장됨**이나 **변경 사항 있음**을 눌러 자동저장 간격을 1~3600초로 지정합니다. 기본은 5초입니다. 이 PC의 INN 설정 파일에 저장하며 연결을 바꾸거나 앱을 다시 시작해도 유지됩니다. [저장 위치와 타이머](implementation/b195.md)

## B196

다른 글을 열어도 편집 중인 글과 커서, 스크롤, 실행 취소 기록을 탭마다 유지합니다. 타이머 한 개가 열린 글에서 수정된 내용만 순서대로 저장합니다. [탭 전환과 변경분 처리](implementation/b196.md)

## B197

하단 자동저장 설정의 **닫을 때 자동 저장** 하나로 탭 닫기, 연결 변경, 앱 종료에 적용합니다. `save_on_exit`의 기본값은 `false`입니다. 이때 여러 탭이 바뀌었다면 경로를 한 번에 확인합니다. [닫기 처리와 예외](implementation/b197.md)

## B198

Windows에서 `npm run build:debug`는 앱을 켜 둔 채로 실행할 수 있습니다. `src-tauri/target/standalone-debug/im_not_notion.exe`는 같은 폴더의 `current.txt`가 가리키는 앱을 엽니다. 현재 버전과 직전 버전을 보관하고, 더 오래된 버전이 사용 중이면 종료 후 다음 빌드에서 정리합니다. [런처와 버전별 실행 파일](implementation/b198.md)

## B199

Sidewalk 상단의 [INN 픽셀 로고](implementation/b199.md)는 사이트 이름과 함께 홈으로 연결됩니다. 마우스를 올리거나 키보드로 포커스를 옮기거나 화면을 터치하면 팔을 듭니다. 브라우저 탭에는 기본 자세가 표시됩니다.
