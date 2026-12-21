"""B43. Exercise the real im-not-notion writer, Hugo and innk against disposable sites."""
import argparse
from html import unescape
import http.client
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from urllib.parse import urlencode, urlsplit
from xml.etree import ElementTree

if __package__:
    from .local_preview.checkouts import parse_sites
    from .local_preview.package import plugin_sources
else:
    from local_preview.checkouts import parse_sites
    from local_preview.package import plugin_sources

ROOT = Path(__file__).resolve().parents[1]
PASSWORD = "P@ssw0rd"  # docs/preview.toml test fixture only


def check(condition, message):
    if not condition:
        raise RuntimeError(message)


def generate(folder, editor, theme):
    innk, hugo = folder / "innk", folder / "hugo"
    (innk / "articles").mkdir(parents=True)
    (hugo / "content").mkdir(parents=True)
    shutil.copytree(ROOT / "themes/default", innk / "themes/default")
    for child in ["assets", "layouts", "static"]:
        shutil.copytree(theme / child, hugo / "themes/im-not-notion-theme" / child)
    with (ROOT / "docs/preview.toml").open("rb") as file:
        shared = tomllib.load(file)["post_password_hash"]
    (innk / "config.toml").write_text(
        'listen = "127.0.0.1:0"\nsite_title = "Editor test"\nbase_url = "http://127.0.0.1"\n'
        'content_dir = "articles"\ntheme = "default"\n'
        # B156. Both programs independently load this ordered section definition.
        'sections = [{id="blog",label="기술 일지"}, {id="projects",label="프로젝트",layout="cards"}, '
        '{id="research",label="연구 기록",layout="list"}]\n'
        f'post_password_hash = "{shared}"\n', encoding="utf-8")
    (hugo / "hugo.toml").write_text(
        'title = "Editor test"\nbaseURL = "http://localhost/"\ntheme = "im-not-notion-theme"\n'
        'languageCode = "ko-kr"\nenableRobotsTXT = true\n[outputs]\nhome = ["HTML","RSS","JSON"]\n'
        '[params]\nprivateRoot = "hidden"\nprivateListing = ["/blog/"]\n', encoding="utf-8")
    subprocess.run(["cargo", "test", "--locked", "--manifest-path", "src-tauri/Cargo.toml",
                    "--test", "render_sites", "--", "--ignored"],
                   cwd=editor, env={**os.environ, "INN_EDITOR_FIXTURES": str(folder)}, check=True)
    for site in [innk, hugo]:
        check(any(site.rglob("guide.md")), "Editor did not produce a guide for " + site.name)
    return innk, hugo


def post_date(path):
    match = re.search(r"^date: (\d{4}-\d\d-\d\d)$", path.read_text(encoding="utf-8"), re.M)
    check(match, "missing editor date in " + str(path))
    return match[1]


def check_hugo(site):
    # B56. A menu-only article and a hidden path must never reach the static search index.
    for name, fields in [("blog/menu-only", "showMenu: true"),
                         ("blog/unlisted", "showList: true\nvisibility: private"),
                         ("hidden/blog/removed", "showList: true")]:
        path = site / ("content/" + name + ".md")
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_text(f"---\ntitle: EXCLUDED-HUGO\n{fields}\n---\nNOT-FOR-INDEX", encoding="utf-8")
    # B59. Legacy floating images and unrelated fragments must still work.
    with (site / "content/blog/menu-only.md").open("a", encoding="utf-8") as legacy:
        legacy.write("\n\n![old](/old.png#float-left-w60)\n\n![bad](/old.png#center-w101)\n\n"
                     "![block](/x.png#left-size320px-w80)\n\n![other](/old.png?v=3#symbol)\n")
    subprocess.run(["hugo", "--quiet", "--destination", "result"], cwd=site, check=True)
    result = site / "result"
    page = (result / "blog/guide/index.html").read_text(encoding="utf-8")
    check("Hugo title" in page and "HUGO-BODY" in page, "Hugo post missing")
    written = post_date(site / "content/blog/guide.md")
    check(f'datetime="{written}"' in page, "Hugo date changed")
    # B58..B60. Check published markup, not just paths in an INN document.
    image = re.search(r'<img [^>]*src="(/blog/guide\.md/[0-9a-f-]+\.png)"', page)
    check('class="img-right" style="width:75%;max-width:min(100%,480px);"' in page
          and 'title="Guide &amp; diagram"' in page and '<figcaption>Guide &amp; diagram</figcaption>' in page
          and '🚀 └─' in page, "Hugo layout, caption or Unicode missing")
    legacy = (result / "blog/menu-only/index.html").read_text(encoding="utf-8")
    check('class="img-float-left" style="max-width:60%;"' in legacy and "max-width:101%" not in legacy
          and 'class="img-left" style="width:320px;max-width:80%;"' in legacy
          and 'src="/old.png?v=3#symbol"' in legacy, "Hugo legacy or unrecognized fragment changed")
    check(image and (result / image[1].lstrip("/")).is_file(), "Hugo image missing")
    check(not (result / "blog/draft").exists(), "Hugo draft published")
    check(not (result / "blog/start").exists(), "Hugo old URL still present")
    index = json.loads((result / "index.json").read_text(encoding="utf-8"))
    check([item["title"] for item in index] == ["Hugo title"] and "HUGO-BODY" in index[0]["content"],
          "Unexpected Hugo search contents")
    for path in ["index.html", "index.xml", "index.json", "blog/index.html", "blog/index.xml",
                 "blog/guide/index.html", "robots.txt", "sitemap.xml"]:
        text = (result / path).read_text(encoding="utf-8")
        for token in ["EXCLUDED-HUGO", "NOT-FOR-INDEX", "/blog/menu-only/", "/hidden/",
                      "/blog/unlisted/", "HUGO-DRAFT"]:
            check(token not in text, f"Unlisted Hugo content in {path}")
        check("/blog/guide/" in text, f"Visible article missing from {path}")
    check("NOT-FOR-INDEX" in (result / "blog/menu-only/index.html").read_text(encoding="utf-8"),
          "Unlisted Hugo post must remain directly accessible")
    print("Hugo OK - post, date, image, draft, move, listing, related links, JSON, RSS, sitemap, robots")


def responses(port, written):
    def fetch(path, password=None, status=200):
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
        try:
            if password is None:
                conn.request("GET", path)
            else:
                conn.request("POST", path, urlencode({"password": password}),
                             {"Content-Type": "application/x-www-form-urlencoded"})
            response = conn.getresponse()
            check(response.status == status, f"{path} returned {response.status}, expected {status}")
            return response.read().decode("utf-8")
        finally:
            conn.close()

    links = [node.text for node in ElementTree.fromstring(fetch("/rss.xml")).findall("channel/item/link")]
    check(sorted(links) == ["http://127.0.0.1/blog/notes/guide/", "http://127.0.0.1/blog/protected/"],
          "unexpected RSS post URLs")
    for path in ["/blog/", "/rss.xml"]:
        page = fetch(path)
        check("Innk title" in page and "Innk protected" in page, "missing headline at " + path)
    for path in ["/", "/blog/", "/rss.xml", "/blog/?q=BODY", "/sitemap.xml", "/projects/"]:
        page = unescape(fetch(path))
        for term in ["Unlisted title", "Unlisted protected", "/unlisted/", "/combined/",
                     "Unlisted by parent", "Private subtree", "/concealed/", "FOLDER-PRIVATE-BODY",
                     "HIDDEN-BODY", "UNLISTED-BODY", "COMBINED-BODY", "INNK-DRAFT", "$argon2id$"]:
            check(term not in page, "unexpected content at " + path)
    # B156. The URL returned to INN must be exactly the one published by innk.
    research = unescape(fetch("/research/"))
    check("연구 기록" in research and "Innk research" in research
          and 'href="/research/sample/"' in research and "RESEARCH-BODY" not in research,
          "custom list layout or route missing")
    for path in ["/", "/blog/", "/projects/", "/rss.xml", "/blog/?q=research"]:
        check("Innk research" not in fetch(path), "collection entered blog or other section")
    fetch("/blog/research/sample/", status=404)
    image = '<img src="/images/'
    public = fetch("/blog/notes/guide/")
    check("data:image/" not in public, "post images must use separate files")
    check(f'datetime="{written}"' in public, "innk date changed")
    search = fetch("/blog/?q=BODY")
    check("Innk title" in search and "Innk protected" not in search, "unexpected body search results")
    check("INNK-BODY 🚀 └─" in public and image in public
          and 'data-width="480px" data-max-width="60%" data-align="right"' in public
          and '<span class="image-caption">Guide &amp; diagram</span>' in public,
          "moved innk post, image layout, caption or Unicode missing")
    for path, marker in [("/blog/unlisted/", "UNLISTED-BODY"), ("/projects/one/", "PROJECT-BODY"),
                         ("/research/sample/", "RESEARCH-BODY")]:
        page = fetch(path)
        check(marker in page and image in page, "direct address or image unavailable at " + path)
    # B161–B163. Exercise both sides of the INN folder API, even after plugin restore.
    check("Folder notes" in fetch("/blog/?folder=notes"), "INN folder title not applied")
    fetch("/blog/?folder=concealed", status=404)
    fetch("/blog/?folder=concealed%2Fchild", status=404)
    direct = fetch("/blog/concealed/child/note/")
    check("FOLDER-PRIVATE-BODY" in direct and "noindex" in direct, "inherited privacy changed")
    fetch("/blog/draft/", status=404)
    for slug, marker in [("protected", "HIDDEN-BODY"), ("combined", "COMBINED-BODY")]:
        path = f"/blog/{slug}/"
        for page in [fetch(path), fetch(path, "wrong", 403)]:
            check(marker not in page and image not in page, "protected content before unlock")
        page = fetch(path, PASSWORD)
        check(marker in page and image in page, "protected content missing after unlock")
        fresh = fetch(path)
        check(marker not in fresh and image not in fresh, "unlock carried across requests")


def manual_backup(site, plugins):
    """B57. Install the portable catalog and run both manual entries, then the download action."""
    hugo = site.name == "hugo"
    home = site.parent / f"local-{site.name}"
    for source, name in plugin_sources(plugins):
        target = home / name
        target.parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(source, target)
    context = dict(engine=site.name, site_id=("b" if hugo else "a") * 64, base_path=str(site),
                   content_dir="content" if hugo else "articles", config_path="hugo.toml" if hugo else "config.toml",
                   content_paths=[], image_path="static" if hugo else "", hidden_path="")

    def invoke(name, **fields):
        request = dict(type="input", trigger="manual", context=context, **fields)
        output = subprocess.run([sys.executable, "-E", "-B", "-u", "-X", "utf8", "main.py"],
                                cwd=home / "plugins" / name,
                                input=json.dumps(request) + "\n", capture_output=True, encoding="utf-8",
                                env={**os.environ, "HOME": str(home), "USERPROFILE": str(home),
                                     "INN_PLUGIN_DATA": str(home / "data" / name)},
                                check=True, timeout=30)
        reply = json.loads(output.stdout)
        check(reply["success"], f"{site.name} {name} failed: {reply.get('error')}")
        return reply

    # B156. The additional research article carries its own attachment.
    image_count = 1 if hugo else 6
    result = invoke("verify-image-link", verbose=True)
    if not hugo:
        check(result["message"].startswith("8 files · "), "Folder metadata counted as articles")
    check(f"ok {image_count} · missing 0 · unsupported 0" in result["message"],
          f"Unexpected {site.name} attachment report: {result['message']}")
    fields = {"include_themes": True, "keep": "0"}
    if hugo:
        fields["include_git"] = False
    result = invoke("blog-backup", **fields)
    action, = result["actions"]
    check(action["type"] == "download_files" and invoke("blog-backup")["actions"] == [action],
          "Backup listing did not match the newly created archive")
    item, = action["content"]["items"]
    archive = Path(item["path"])
    check(archive.resolve().parent == (home / "data/blog-backup").resolve(), "Unexpected backup folder")
    restored = home / "restored"
    with tarfile.open(archive) as backup:
        backup.extractall(restored, filter="data")
    if hugo:
        restored = restored / site.name
    for source in site.rglob("*"):
        if source.is_file() and source.relative_to(site).parts[0] != "data":
            check((restored / source.relative_to(site)).read_bytes() == source.read_bytes(),
                  f"Backup changed {source.relative_to(site)}")
    print(f"B57 {site.name} OK - {result['message']}, manual image scan, backup, download list and restore")
    return restored


def plugin_backup(site, plugins, port, exe):
    """B55, B57. Back up a running, disposable innk database."""
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    try:
        conn.request("POST", "/comments/blog/notes/guide/",
                     urlencode({"name": "Fixture", "message": "RESTORE-THIS-COMMENT"}),
                     {"Content-Type": "application/x-www-form-urlencoded"})
        check(conn.getresponse().status == 303, "Unable to write the test comment")
    finally:
        conn.close()
    restored = manual_backup(site, plugins)
    query = ("SELECT messages.topic, post_views.views FROM messages JOIN post_views "
             "ON post_views.post_id=messages.topic WHERE messages.message='RESTORE-THIS-COMMENT'")
    original, saved = (sqlite3.connect(root / "data/blog.sqlite3") for root in (site, restored))
    try:
        row = original.execute(query).fetchone()
        check(row and row[1] >= 1 and saved.execute(query).fetchone() == row,
              "The post ID, comment or view count did not survive backup")
    finally:
        original.close()
        saved.close()
    print("B55 innk OK - plugin image verification, live backup, restored IDs, comments and views")
    check_innk(restored, exe, restored=True)


def check_innk(site, exe, plugins=None, restored=False):
    if plugins:
        with (site / "config.toml").open("a", encoding="utf-8") as config:
            config.write('database = "data/blog.sqlite3"\n[features]\ncomments = true\nvisits = true\n')
    env = {k: v for k, v in os.environ.items() if not k.startswith("BLOG_")}
    before = {p: p.read_bytes() for p in (site / "articles").rglob("*.md")}
    subprocess.run([exe, "check"], cwd=site, env=env, check=True)
    with subprocess.Popen([exe, "serve"], cwd=site, env=env, stderr=subprocess.PIPE,
                          text=True, encoding="utf-8") as proc:
        try:
            url = urlsplit(proc.stderr.readline().strip())
            check(url.hostname == "127.0.0.1" and url.port, "innk did not start on loopback")
            responses(url.port, post_date(site / "articles/notes/guide.md"))
            if plugins:
                plugin_backup(site, plugins, url.port, exe)
            if restored:
                conn = http.client.HTTPConnection("127.0.0.1", url.port, timeout=10)
                try:
                    conn.request("GET", "/blog/notes/guide/")
                    check(b"RESTORE-THIS-COMMENT" in conn.getresponse().read(), "Restored comment not rendered")
                finally:
                    conn.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)
    check(before == {p: p.read_bytes() for p in (site / "articles").rglob("*.md")},
          "the server changed a post written by im-not-notion")
    print("innk OK - ID, date, attachments, project, visibility, passwords, HTML, search, sitemap, RSS")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plugins", type=Path, help="Also test a trusted im-not-notion-plugins checkout")
    args, sites = parse_sites(parser, ROOT)
    subprocess.run(["cargo", "build", "--locked", "--target-dir", ROOT / "target"], cwd=ROOT, check=True)
    exe = ROOT / "target/debug" / ("innk.exe" if os.name == "nt" else "innk")
    with tempfile.TemporaryDirectory(prefix="innk-workspace-") as tmp:
        innk, hugo = generate(Path(tmp), sites.editor, sites.hugo_theme)
        plugins = args.plugins.resolve() if args.plugins else None
        if plugins:
            check_hugo(manual_backup(hugo, plugins))
        check_hugo(hugo)
        check_innk(innk, exe, plugins)


if __name__ == "__main__":
    main()
