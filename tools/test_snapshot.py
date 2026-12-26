"""B188. Open a real Wayback capture offline in Chromium, with no site credentials."""
import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from urllib.request import urlopen

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
PREFIX = "/_inn/snapshot/"
PASSWORD = "P@ssw0rd"  # Local test site only.


def archive(site, plugins, monolith):
    # Use the plugin's loopback HTTP fixture, then stop it before opening the capture.
    sys.path.insert(0, str(plugins / "tests"))
    from test_wayback import fixture

    with fixture() as url:
        data = dict(context=dict(base_path=str(site), engine="innk", content_dir="content",
                                 image_path="images"), url=url, category="test")
        result = subprocess.run(
            [sys.executable, "-X", "utf8", "-B", plugins / "wayback/main.py"], cwd=site,
            input=json.dumps(data) + "\n", text=True, encoding="utf8", capture_output=True,
            env=dict(os.environ, INN_PLUGIN_BIN=str(monolith.parent)), timeout=40, check=True)
        assert json.loads(result.stdout.splitlines()[-1])["success"], result.stdout
    path = site / "content/archive/test/testing-notes"
    assert "[보관본 열기](./snapshot.html)" in (path / "index.md").read_text(encoding="utf8")
    return url, (path / "snapshot.html").read_bytes()


@contextmanager
def serve(site, exe, theme):
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        address = f"127.0.0.1:{probe.getsockname()[1]}"
    base = f"http://{address}"
    shared = subprocess.check_output([exe, "hash-password", "--shared"],
                                     input=PASSWORD + "\n", text=True, cwd=site)
    config = (f'listen="{address}"\nbase_url="{base}"\nsite_title="B188"\n'
              f'content_dir="content"\nhot_reload=true\ntheme="{theme}"\n' + shared)
    (site / "config.toml").write_text(config, encoding="utf8")
    proc = subprocess.Popen([exe, "serve", "--config", "config.toml"], cwd=site)
    try:
        for _ in range(100):
            assert proc.poll() is None, "innk did not start"
            try:
                with urlopen(base + "/blog/", timeout=2):
                    break
            except OSError:
                time.sleep(0.1)
        else:
            raise AssertionError("innk timed out")
        yield base
    finally:
        if proc.poll() is None:
            proc.terminate()
        proc.wait(timeout=8)


def check(browser, base, source, saved):
    requests, downloads, outbound = [], [], []
    context = browser.new_context()
    context.on("page", lambda p: p.on("download", lambda file: downloads.append(file.suggested_filename)))

    def local_only(route):
        # Request events can also describe frames blocked by CSP before any network call.
        requests.append(route.request.url)
        if route.request.url.startswith(base + "/"):
            route.continue_()
        else:
            outbound.append(route.request.url)
            route.abort()

    context.route("**/*", local_only)
    page = context.new_page()
    page.set_default_timeout(5500)

    def open_capture(label, expected):
        link = page.get_by_role("link", name=label, exact=True)
        href = link.get_attribute("href")
        assert href.startswith(PREFIX) and link.get_attribute("target") == "_blank"
        assert link.get_attribute("download") is None
        assert base + href not in requests
        before = page.url
        with context.expect_page(timeout=6000) as new_tab:
            link.click()
        tab = new_tab.value
        tab.set_default_timeout(5500)
        tab.wait_for_load_state()
        assert not downloads and tab.url == base + href and page.url == before
        assert tab.evaluate("window.opener === null && self.origin === 'null'")
        assert tab.evaluate("document.contentType === 'text/html' && !document.referrer")
        assert tab.evaluate("() => { try { void document.cookie; return false } catch(e) { return e.name === 'SecurityError' } }")
        assert not tab.locator("script[src='/_reload.js']").count()
        response = context.request.get(tab.url)
        assert response.status == 200 and response.body() == expected
        assert response.headers["content-disposition"] == "inline"
        assert "sandbox" in response.headers["content-security-policy"]
        clean = browser.new_context()
        try:
            assert clean.request.get(tab.url).status == 404
        finally:
            clean.close()
        return tab

    article = base + "/blog/archive/test/testing-notes/"
    for path in ["/", "/blog/", "/blog/?q=Testing", "/rss.xml", "/sitemap.xml"]:
        body = context.request.get(base + path).text()
        assert PREFIX not in body and "testing-notes" not in body and source not in body
    assert page.goto(article).status == 200
    assert page.get_by_role("link", name="원문", exact=True).get_attribute("href") == source
    tab = open_capture("보관본 열기", saved)
    assert tab.locator("p").inner_text() == "Offline demo"
    assert tab.locator("p").evaluate("p => getComputedStyle(p).color") == "rgb(18, 52, 86)"
    assert tab.locator("img").evaluate("img => img.complete && img.naturalWidth === 1")
    tab.close()
    for slug, label in [("legacy", "Archived snapshot"), ("locked", "보관본 열기")]:
        url = base + "/blog/" + slug + "/"
        assert page.goto(url).status == 200
        if slug == "locked":
            assert PREFIX not in page.content()
            assert context.request.post(url, form={"password": "wrong"}).status == 403
            page.locator('input[name="password"]').fill(PASSWORD)
            with page.expect_navigation():
                page.locator('input[name="password"]').press("Enter")
        tab = open_capture(label, ISOLATED)
        assert tab.locator("p").inner_text() == "Stored text"
        assert tab.evaluate("!window.ran")
        assert base + "/unexpected" not in requests
        tab.close()
    assert not downloads and not outbound, (downloads, outbound)
    context.close()


# A marker alone does not grant active content access to the blog.
ISOLATED = (b'<!-- INN Wayback v3 -->\n<!doctype html><html><head><title>B188</title></head>'
            b'<body><p>Stored text</p><script>window.ran=true</script>'
            b'<img src="/unexpected"><iframe src="/unexpected"></iframe></body></html>')


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument("innk", type=Path)
    cli.add_argument("--plugins", type=Path, default=ROOT.parent / "inn/im-not-notion-plugins")
    cli.add_argument("--monolith", type=Path, required=True)
    cli.add_argument("--browser", type=Path)
    cli.add_argument("--theme", default="default", choices=["default", "sidewalk"])
    args = cli.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        site = Path(tmp).resolve()
        for theme in {"default", args.theme}:
            shutil.copytree(ROOT / "themes" / theme, site / "themes" / theme, ignore=shutil.ignore_patterns(".git"))
        source, saved = archive(site, args.plugins.resolve(), args.monolith.resolve(strict=True))
        for name, label in [("locked", "보관본 내려받기"), ("legacy", "Archived snapshot")]:
            folder = site / "content" / name
            folder.mkdir()
            lock = "protected: true" if name == "locked" else ""
            doc = f"---\ntitle: {name}\nvisibility: private\n{lock}\n---\n[{label}](./snapshot.html)"
            (folder / "index.md").write_text(doc, encoding="utf8")
            (folder / "snapshot.html").write_bytes(ISOLATED)
        with serve(site, args.innk.resolve(), args.theme) as base, sync_playwright() as pw:
            browser = pw.chromium.launch(executable_path=args.browser)
            try:
                check(browser, base, source, saved)
            finally:
                browser.close()
        print("B188 OK", args.theme, "3 new tabs, original bytes, CSS and image, sandbox, 0 downloads")


if __name__ == "__main__":
    main()
