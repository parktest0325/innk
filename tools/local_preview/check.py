"""B44. Start a clean copy of the Windows ZIP, never the developer's running preview."""
from contextlib import ExitStack, closing
import json
import os
from pathlib import Path
import re
import socket
import sqlite3
import subprocess
import tempfile
import time
import zipfile

if __package__:
    from .checkouts import resolve
    from .sites import HOST, fetch, verify_site
else:
    from checkouts import resolve
    from sites import HOST, fetch, verify_site

HERE = Path(__file__).resolve().parent
TARGET = HERE.parents[1] / "target"
ARCHIVE = TARGET / "inn-local-windows-amd64.zip"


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


def run(folder, action, *, failure=False, target=None):
    # A Windows descendant can inherit a pipe and keep communicate() waiting for
    # EOF until the server exits. Read the launcher's output from a file instead.
    with tempfile.TemporaryFile(dir=folder) as output:
        result = subprocess.run(
            ["powershell.exe", "-NoProfile", "-NonInteractive", "-File", folder / "servers.ps1",
             "-Action", action, *(["-Target", target] if target else [])], cwd=TARGET, timeout=60, stdin=subprocess.DEVNULL,
            stdout=output, stderr=subprocess.STDOUT,
            env={**os.environ, "BLOG_GOOGLE_CLIENT_ID": "unset-in-preview", "HUGO_TITLE": "unused-test-title"})
        output.seek(0)
        log = output.read()
    if (result.returncode == 0) == failure:
        raise AssertionError((action, log))
    return log


def verify_reload(folder, hugo, innk):
    for port, other, source in [(hugo, innk, "hugo/content/blog/welcome.md"),
                                (innk, hugo, "innk/content/blog/welcome.md")]:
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


def verify_visit_history(folder, port):
    # B74. Compare persisted metadata to real HTTP requests before running any editor simulation.
    db = folder / "innk/data/blog.sqlite3"
    with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True)) as con:
        kinds = {row[0] for row in con.execute("SELECT DISTINCT kind FROM visit_log")}
        assert kinds == {"page", "post", "locked", "unlock"}, kinds
        assert "expires_at" not in {row[1] for row in con.execute("PRAGMA table_info(visit_log)")}
        assert con.execute("SELECT DISTINCT ip,city FROM visit_log").fetchall() == [("127.0.0.1", "내부 네트워크")]
        assert not con.execute("SELECT 1 FROM visit_log WHERE instr(path, '?') OR path = '/rss.xml'").fetchone()
        assert con.execute("SELECT count(*) FROM visit_log WHERE kind='unlock'").fetchone()[0] == 1
    for path in ("/visits", "/visit_log", "/data/blog.sqlite3", "/data/city.mmdb"):
        fetch(port, path, 404)
    print("B74 OK - persisted peer and paths, no expiration, denied direct database access")


def verify(folder):
    with zipfile.ZipFile(ARCHIVE) as archive:
        assert archive.testzip() is None
        # B57. No saved accounts, installed scripts or private backup data in the ZIP.
        assert "INN.local.client.json" not in archive.namelist()
        # B180/B186/B187. The residual view is optional on named roots.
        sample = json.loads(archive.read("INN.local.json"))
        layouts = {}
        for site in sample["sites"]:
            root = site.get("explorer_root")
            rows = [(item["folder"], item["label"]) for item in site["explorer_sections"]]
            if root:
                rows.insert(root["position"], (".", root["label"]))
            else:
                assert site["explorer_folders_only"] is True
            layouts[site["id"]] = rows
        shared = [("projects", "프로젝트"), ("archive", "아카이브")]
        assert layouts["innk"] == [("blog", "블로그"), *shared]
        assert {"innk/content/blog/archive/_index.md", "innk/content/archive/_index.md"} <= set(archive.namelist())
        assert layouts["hugo"] == [("blog", "블로그"), *shared, (".", "기타 글")]
        catalog = {path for path in archive.namelist() if path.startswith("plugins/")}
        if catalog:
            expected = {f"plugins/{name}/{file}" for name, module in
                        [("verify-image-link", "links.py"), ("blog-backup", "innk_backup.py")]
                        for file in ("plugin.json", "main.py", module)}
            # B73. The webpage archive plugin uses the user-installed monolith tool.
            # B181–B184. No captured pages, Git caches, ssh material or site preferences.
            expected.update("plugins/wayback/" + item for item in (
                "main.py", "plugin.json", "archive_common.py", "web_images.py", "git_archive.py", "git_transport.py",
                "session_headers.py", "session_capture.py"))
            actions = json.loads(archive.read("plugins/wayback/plugin.json"))["triggers"]
            assert [t["content"]["id"] for t in actions if t["content"].get("prepare_on_pc")] == ["web"]
            assert [t["content"]["id"] for t in actions if t["type"] == "cron"] == ["archive-git"]
            # B184. No saved login values, no login fields on scheduled jobs.
            web, = (t["content"] for t in actions if t["content"].get("id") == "web")
            login, = (f for f in web["input"] if f["name"] == "document_cookie")
            assert login["type"] == "password" and login["multiline"] and login["group"] and not login.get("default")
            assert not any(t["content"].get("input") for t in actions if t["type"] == "cron")
            # B72. The two bundled themes and Hugo demo come from the exact same offline inputs.
            expected.update({"plugins/deploy-theme/main.py", "plugins/deploy-theme/plugin.json"})
            for source in archive.namelist():
                if source.startswith(("innk/themes/", "hugo/themes/")):
                    dest = "plugins/deploy-theme/" + source.split("/", 1)[1]
                elif source == "hugo/hugo.toml" or source.startswith("hugo/content/"):
                    dest = "plugins/deploy-theme/themes/im-not-notion-theme/exampleSite/" + source[5:]
                else:
                    continue
                assert archive.read(source) == archive.read(dest), source
                expected.add(dest)
            assert catalog == expected, catalog ^ expected
            for item in catalog:
                if item.count("/") == 2 and item.endswith("/plugin.json"):
                    manifest = json.loads(archive.read(item))
                    assert manifest["local_manual"] and set(manifest["engines"]) == {"hugo", "innk"}
            print("B57 B72 B73 B180–B184 OK - bundled themes and local plugin sources without client settings or backups")
        for item in archive.namelist():
            assert not item.startswith(("run/", "innk/data/", "INN.plugins/")), item
            assert ".inn_config" not in item and ".sqlite" not in item
            # B75. City databases belong to the installation, even with bundled themes.
            assert ".mmdb" not in item.lower() and "dbip-city" not in item.lower(), item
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
        # B187. Exercise the shipped config with a nested post in this disposable copy.
        entry = folder / "innk/content/blog/archive/log/first.md"
        entry.parent.mkdir(exist_ok=True)
        entry.write_text("---\ntitle: Archive check\nvisibility: public\n---\nB187 nested post\n", encoding="utf-8")
        run(folder, "Servers")
        status = run(folder, "Status")
        assert status.count(b"PID") == 2
        run(folder, "Servers")
        assert run(folder, "Status") == status, "launcher started duplicate servers"
        verify_site(hugo, True, None)
        # B44/B62. Exercise the sample password advertised in this ZIP, independent of SSH.
        readme = (folder / "README.md").read_text(encoding="utf8")
        example = re.search(r"/blog/locked/\)[^`\n]*`([^`\n]+)`", readme)
        assert example, "Missing sample post password in README.md"
        verify_site(innk, False, example[1])
        assert "관리" in fetch(admin, "/").decode()
        verify_visit_history(folder, innk)
        assert b"B187 nested post" in fetch(innk, "/blog/archive/log/first/")
        fetch(innk, "/blog/log/first/", 404)
        fetch(innk, "/blog/?folder=log", 404)
        for url in ("/rss.xml", "/sitemap.xml", "/blog/?folder=archive%2Flog"):
            page = fetch(innk, url).replace(b"&#x2f;", b"/")
            assert b"/blog/archive/log/first/" in page and b"/blog/log/first/" not in page
        print("B187 OK - sample blog follows the archived post's physical folder")
        print("B44 OK - isolated ports, two sites, drafts, feeds, images, offline resources and passwords")
        # B70. Restart just one server with the saved launch options, and never delete output.
        def records():
            return {name: (folder / f"run/{name}.pid").read_bytes() for name in ("hugo", "innk")}
        marker = folder / "hugo/public/user-data.txt"
        marker.parent.mkdir(exist_ok=True)
        marker.write_text("keep", encoding="utf-8")
        for target, other in (("hugo", "innk"), ("innk", "hugo")):
            before = records()
            run(folder, "Restart", target=target)
            run(folder, "Check", target=target)
            after = records()
            assert after[target] != before[target] and after[other] == before[other]
            assert marker.read_text(encoding="utf-8") == "keep"
            verify_site(hugo, True, None)
            verify_site(innk, False, example[1])
        before = records()
        config.write_bytes(clean + b"\n[invalid-local-preview-setting]\n")
        run(folder, "Restart", target="innk", failure=True)
        config.write_bytes(clean)
        assert records() == before
        run(folder, "Check", target="innk")
        print("B70 OK - restarts keep the other PID, public files and the old instance on invalid config")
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
