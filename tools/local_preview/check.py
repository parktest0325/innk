"""B44. Start a clean copy of the Windows ZIP, never the developer's running preview."""
from contextlib import ExitStack
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time
from urllib.parse import urlencode
from xml.etree import ElementTree
import zipfile

if __package__:
    from .checkouts import resolve
else:
    from checkouts import resolve

HERE = Path(__file__).resolve().parent
TARGET = HERE.parents[1] / "target"
ARCHIVE = TARGET / "inn-local-windows-amd64.zip"
HOST = "127.0.0.1"


def verify_checkouts():
    # B43, B44. The same options select the sources for both scripts.
    with tempfile.TemporaryDirectory(prefix="B44 paths ") as tmp:
        parent = Path(tmp).resolve()
        root = parent / "innk"
        for base in (parent, parent / "inn"):
            editor = base / "im-not-notion"
            theme = base / "im-not-notion-theme"
            (editor / "src-tauri").mkdir(parents=True)
            (editor / "src-tauri/Cargo.toml").touch()
            theme.mkdir()
            (theme / "theme.toml").touch()
            sites = resolve(root)
            assert (sites.editor, sites.hugo_theme) == (editor, theme)
        overrides = resolve(root, parent / "im-not-notion", parent / "im-not-notion-theme")
        assert overrides.editor.parent == overrides.hugo_theme.parent == parent
        for option, paths in [("--editor", {"editor": root}), ("--hugo-theme", {"hugo_theme": root})]:
            try:
                resolve(root, **paths)
            except ValueError as error:
                assert option in str(error)
            else:
                raise AssertionError(f"Invalid explicit {option} was ignored")
    print("B43/B44 OK - adjacent, nested, explicit and missing checkouts")


def run(folder, action, *, failure=False):
    # A Windows descendant can inherit a pipe and keep communicate() waiting for
    # EOF until the server exits. Read the launcher's output from a file instead.
    with tempfile.TemporaryFile(dir=folder) as output:
        result = subprocess.run(
            ["powershell.exe", "-NoProfile", "-NonInteractive", "-File", folder / "servers.ps1",
             "-Action", action], cwd=TARGET, timeout=60, stdin=subprocess.DEVNULL,
            stdout=output, stderr=subprocess.STDOUT,
            env={**os.environ, "BLOG_GOOGLE_CLIENT_ID": "unset-in-preview", "HUGO_TITLE": "unused-test-title"})
        output.seek(0)
        log = output.read()
    if (result.returncode == 0) == failure:
        raise AssertionError((action, log))
    return log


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


def verify_site(port, hugo):
    feed = fetch(port, "/index.xml" if hugo else "/rss.xml")
    links = [item.text for item in ElementTree.fromstring(feed).findall("channel/item/link")]
    root = f"http://{HOST}:{port}"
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
        assert fetch(port, "/images/inn.png").startswith(b"\x89PNG")
        assert fetch(port, "/vendor/woff2/PretendardVariable.woff2").startswith(b"wOF2")
        assert b"Fuse" in fetch(port, "/vendor/fuse.min.js")
        assert "첫 글 편집하기" in fetch(port, "/index.json").decode()
        return
    assert b"data:image/png;base64," in article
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
    assert secret in fetch(port, path, 200, "P@ssw0rd").decode()
    assert secret not in fetch(port, path).decode()


def verify_reload(folder, hugo, innk):
    for port, other, source in [(hugo, innk, "hugo/content/blog/welcome.md"),
                                (innk, hugo, "innk/content/welcome.md")]:
        file = folder / source
        temporary = file.with_name(".inn-preview.tmp")
        marker = f"LOCAL-EDIT-{port}".encode()
        temporary.write_bytes(file.read_bytes() + b"\n\n" + marker + b"\n")
        temporary.replace(file)
        for _ in range(55):
            if marker in fetch(port, "/blog/welcome/"):
                break
            time.sleep(.15)
        else:
            raise AssertionError("Change was not reflected in " + source)
        assert marker not in fetch(other, "/blog/welcome/")


def configure(folder):
    # Each copy uses unrelated loopback ports, including for the management listener.
    with ExitStack() as stack:
        ports = []
        for _ in range(3):
            sock = stack.enter_context(socket.socket())
            sock.bind((HOST, 0))
            ports.append(sock.getsockname()[1])
        manifest = folder / "INN.local.json"
        data = json.loads(manifest.read_text(encoding="utf-8"))
        by_id = {site["id"]: site for site in data["sites"]}
        assert (by_id["hugo"]["port"], by_id["innk"]["port"]) == (1313, 8082)
        for index, name in enumerate(("hugo", "innk")):
            site = by_id[name]
            config = folder / site["root"] / site["config"]
            source = config.read_text(encoding="utf-8").replace(f":{site['port']}", f":{ports[index]}")
            if name == "innk":
                source = source.replace("management_port = 8092", f"management_port = {ports[2]}")
            config.write_text(source, encoding="utf-8")
            site["port"] = ports[index]
        manifest.write_text(json.dumps(data), encoding="utf-8")
    return ports


def verify(folder):
    with zipfile.ZipFile(ARCHIVE) as archive:
        assert archive.testzip() is None
        # B57. No saved accounts, installed scripts or private backup data in the ZIP.
        assert "INN.local.client.json" not in archive.namelist()
        catalog = {path for path in archive.namelist() if path.startswith("plugins/")}
        if catalog:
            expected = {f"plugins/{name}/{file}" for name, module in
                        [("verify-image-link", "links.py"), ("blog-backup", "innk_backup.py")]
                        for file in ("plugin.json", "main.py", module)}
            assert catalog == expected, catalog
            for item in catalog:
                if item.endswith("plugin.json"):
                    manifest = json.loads(archive.read(item))
                    assert manifest["local_manual"] and set(manifest["engines"]) == {"hugo", "innk"}
            print("B57 OK - two local plugin sources without client settings or backups")
        for item in archive.namelist():
            assert not item.startswith(("run/", "innk/data/", "INN.plugins/")), item
            assert ".inn_config" not in item and ".sqlite" not in item
        archive.extractall(folder)
    for name in ["INN.local.exe", "bin/innk.exe", "bin/hugo.exe", "start.cmd", "stop.cmd"]:
        assert (folder / name).is_file(), name
    hugo, innk, admin = configure(folder)
    try:
        with socket.socket() as occupied:
            occupied.bind((HOST, innk))
            occupied.listen()
            assert b"already in use" in run(folder, "Servers", failure=True)
            assert not list((folder / "run").glob("*.pid"))
        # A startup error in the second server must release the first one's port.
        config = folder / "innk/config.toml"
        clean = config.read_bytes()
        config.write_bytes(clean + b"\n[invalid-local-preview-setting]\n")
        run(folder, "Servers", failure=True)
        assert run(folder, "Status").count(b"stopped") == 2
        config.write_bytes(clean)
        run(folder, "Servers")
        status = run(folder, "Status")
        assert status.count(b"PID") == 2
        run(folder, "Servers")
        assert run(folder, "Status") == status, "launcher started duplicate servers"
        verify_site(hugo, True)
        verify_site(innk, False)
        assert "관리" in fetch(admin, "/").decode()
        print("B44 OK - isolated ports, two sites, drafts, feeds, images, offline resources and passwords")
        verify_reload(folder, hugo, innk)
        run(folder, "Stop")
        assert run(folder, "Status").count(b"stopped") == 2
        run(folder, "Servers")
        for port in (hugo, innk):
            assert f"LOCAL-EDIT-{port}".encode() in fetch(port, "/blog/welcome/")
        print("B44 OK - edits stay separate and survive stop/start")
    finally:
        run(folder, "Stop")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O so all checks are active.")
    verify_checkouts()
    with tempfile.TemporaryDirectory(prefix="B44 편집기 ", dir=TARGET) as tmp:
        disposable = Path(tmp).resolve()
        assert disposable.parent == TARGET.resolve() and disposable.name.startswith("B44 ")
        verify(disposable)
