"""B44/B62. Check the same loopback-only site fixtures on Windows and Linux."""
from http.client import HTTPConnection
from urllib.parse import urlencode
from xml.etree import ElementTree

HOST = "127.0.0.1"


def fetch(port, path, status=200, password=None):
    client = HTTPConnection(HOST, port, timeout=5)
    try:
        if password is None:
            client.request("GET", path)
        else:
            client.request("POST", path, urlencode({"password": password}),
                           {"Content-Type": "application/x-www-form-urlencoded"})
        response = client.getresponse()
        assert response.status == status, (port, path, response.status, status)
        return response.read()
    finally:
        client.close()


def verify_site(port, hugo, password, origin=None):
    feed = fetch(port, "/index.xml" if hugo else "/rss.xml")
    links = [item.text for item in ElementTree.fromstring(feed).findall("channel/item/link")]
    root = origin or f"http://{HOST}:{port}"
    assert root + "/blog/welcome/" in links and root + "/blog/notes/images/" in links
    assert all(link.startswith(root + "/") for link in links)
    public = feed.decode() + "".join(fetch(port, path).decode() for path in ["/", "/blog/", "/sitemap.xml"])
    assert "첫 글 편집하기" in public and "초안 연습" not in public
    assert "unused-test-title" not in public and "cdn.jsdelivr.net" not in public
    assert "저장한 결과" in fetch(port, "/blog/welcome/").decode()
    assert "im-not-notion" in fetch(port, "/projects/editor/").decode()
    fetch(port, "/blog/draft/", 404)
    article = fetch(port, "/blog/notes/images/")
    # B58..B60. These are the real pages served by the packaged binaries.
    assert "💡" in article.decode() and "INN에서 블로그 연결하기" in article.decode()
    if hugo:
        assert b'class="img-center" style="max-width:min(100%,620px);"' in article
        assert b"/blog/notes/images.md/inn.png" in article
        assert fetch(port, "/blog/notes/images.md/inn.png").startswith(b"\x89PNG")
        assert fetch(port, "/images/editor-cover.png").startswith(b"\x89PNG")
        assert fetch(port, "/vendor/woff2/PretendardVariable.woff2").startswith(b"wOF2")
        assert b"Fuse" in fetch(port, "/vendor/fuse.min.js")
        assert "첫 글 편집하기" in fetch(port, "/index.json").decode()
        return
    # B87. Check the actual file served by the preview binary.
    assert b"data:image/" not in article
    image = article.split(b'<img src="', 1)[1].split(b'"', 1)[0].decode()
    assert image.startswith("/images/") and fetch(port, image).startswith(b"\x89PNG")
    assert b'data-max-width="620px" data-align="center"' in article
    assert root + "/blog/locked/" in links
    private = fetch(port, "/blog/private/").decode()
    assert "비공개 예제 본문" in private
    secret = "보호된 예제의 본문"
    search = fetch(port, "/blog/?" + urlencode({"q": "예제"})).decode()
    for term in ["비공개 예제 본문", "innk 비공개 연습 노트", "/blog/private/", secret, "$argon2id$"]:
        assert term not in public + search, term
    path = "/blog/locked/"
    for locked in (fetch(port, path), fetch(port, path, 403, "wrong")):
        assert secret not in locked.decode() and b"$argon2id$" not in locked
    assert secret in fetch(port, path, 200, password).decode()
    assert secret not in fetch(port, path).decode()
