"""B72/B73/B74. Windows INN against two disposable Linux sites on a dedicated SSH test account."""
import argparse
from contextlib import contextmanager
import getpass
import hashlib
import json
import os
from pathlib import Path
import secrets
import shlex
import sys
import zipfile

from playwright.sync_api import expect, sync_playwright

from check_editor import exists, put_new, read, running, server_config
from check_sync import login, site_id
from deploy import ZIP, connection, deploy, execute

THEMES = {"innk": "default", "hugo": "im-not-notion-theme"}
PLUGINS = ("deploy-theme", "wayback")


def catalog(folder, nonce):
    # Never update, disable or remove an installation from another run or a real profile.
    aliases = {key: f"qa-{nonce}-{key}" for key in PLUGINS}
    with zipfile.ZipFile(ZIP) as bundle:
        for path in bundle.namelist():
            if path.startswith(tuple("plugins/" + key + "/" for key in aliases)):
                bundle.extract(path, folder)
    for key, alias in aliases.items():
        original = folder / "plugins" / key
        config = original / "plugin.json"
        data = json.loads(config.read_bytes())
        data["name"] = alias
        config.write_text(json.dumps(data, ensure_ascii=False), encoding="utf8")
        original.rename(folder / "plugins" / alias)
    # The marker is rendered, so stale or unchanged deployments cannot pass the HTTP check.
    themes = folder / "plugins" / aliases["deploy-theme"] / "themes"
    for engine, part, anchor in (("innk", "post.html", "<h1>"), ("hugo", "layouts/_default/baseof.html", "<main ")):
        path = themes / THEMES[engine] / part
        text = path.read_text(encoding="utf8")
        assert text.count(anchor) == 1
        path.write_text(text.replace(anchor, f"<span>QA-{nonce}</span>" + anchor), encoding="utf8")
    return aliases


# Cleanup is limited to this run's root, exact aliases and previously absent site IDs.
CLEANUP = r"""
from pathlib import Path
import json, re, shutil, sys
home = Path.home()
nonce, folders = sys.argv[1:]
assert re.fullmatch('[a-f0-9]{12}', nonce)
names = {'inn-remote-test-qa-' + nonce, '.inn_plugins/qa-' + nonce + '-deploy-theme',
         '.inn_plugins/qa-' + nonce + '-wayback'}
for name in json.loads(folders):
    assert name in names or re.fullmatch(r'[.]inn_plugins/(jobs|sites)[.]d/[a-f0-9]{64}', name)
    path = home / name
    assert path.resolve() == path
    if path.is_dir():
        shutil.rmtree(path)
"""


@contextmanager
def preview(ssh, sftp, linux, nonce, aliases):
    home = sftp.normalize(".")
    name = "inn-remote-test-qa-" + nonce
    folders = [".inn_plugins/" + alias for alias in aliases.values()]
    for entry in folders:
        assert not exists(sftp, home + "/" + entry)
    binary = linux / "monolith"
    with binary.open("rb") as file:
        assert file.read(4) == b"\x7fELF"
    root = deploy(ssh, linux, name)
    folders.append(name)
    try:
        sftp.mkdir(root + "/bin", 0o700)
        target = root + "/bin/monolith"
        sftp.put(str(binary), target)
        digest = execute(ssh, "sha256sum " + shlex.quote(target)).split()[0]
        assert digest == hashlib.sha256(binary.read_bytes()).hexdigest()
        sftp.chmod(target, 0o700)
        with running(ssh, root) as (ports, served):
            jobs = {}
            for engine in THEMES:
                config = ports["config"] if engine == "innk" else ""
                key = site_id(engine, root + "/" + engine, config)
                for prefix in (["jobs", "sites"] if engine == "innk" else ["jobs"]):
                    entry = f".inn_plugins/{prefix}.d/{key}"
                    assert not exists(sftp, home + "/" + entry)
                    folders.append(entry)
                jobs[engine] = home + "/.inn_plugins/jobs.d/" + key
            yield name, root, ports, served, jobs
        # Check a full reload too. Hugo does not guarantee a watch event for a directory swap.
        with running(ssh, root) as (_, served):
            for engine in THEMES:
                served(engine, "/blog/welcome/", "QA-" + nonce)
                print("B72 OK - updated theme rendered over HTTP", engine)
    finally:
        execute(ssh, "python3 -B -c " + shlex.quote(CLEANUP) + " " + nonce + " " + shlex.quote(json.dumps(folders)))


@contextmanager
def installed(ui, alias):
    from windows_local_plugins import card, install

    install(ui, alias)
    item = card(ui, alias)
    yield item
    item.get_by_role("button", name="제거", exact=True).click()
    dialog = ui.page.get_by_role("dialog", name="플러그인 제거")
    dialog.get_by_role("button", name="제거", exact=True).click()
    expect(item.get_by_role("button", name="설치", exact=True)).to_be_visible()


def exercise(ui, engine, site, sftp, ports, served, jobs, aliases):
    from windows_wayback import close_result

    if engine == "innk":
        ui.button("방문 통계").click()
        expect(ui.page.get_by_label("통계 기간")).to_have_value("1")
        expect(ui.page.get_by_test_id("unique-visitors")).to_have_text("1")
        expect(ui.page.get_by_role("tabpanel", name="방문 통계")).to_contain_text("내부 네트워크")
        ui.button("방문 통계 탭 닫기").click()
        print("B74 OK - SSH report for the running nested configuration")
    else:
        expect(ui.button("방문 통계")).to_have_count(0)
    ui.button("플러그인").click()
    theme = "themes/" + THEMES[engine]
    marker = "/" + theme + "/qa-marker.txt"
    put_new(sftp, site + marker, b"previous theme")
    with installed(ui, aliases["deploy-theme"]) as item:
        item.get_by_role("button", name="Deploy Theme", exact=True).click()
        ui.button("실행").click()
        if engine == "hugo":
            expect(ui.page.get_by_text("Hugo 테마 배포", exact=True)).to_be_visible(timeout=45000)
        close_result(ui, theme)
        assert not exists(sftp, site + marker)
        backups = jobs[engine] + "/data/deploy-theme"
        previous, = sftp.listdir(backups)
        assert read(sftp, backups + "/" + previous + marker) == b"previous theme"
        print("B72 OK - INN over SSH replaced and backed up the selected theme", engine)

    with installed(ui, aliases["wayback"]) as item:
        item.get_by_role("button", name="Archive URL", exact=True).click()
        ui.page.locator("#url").fill(f"http://127.0.0.1:{ports['innk']}/blog/welcome/")
        ui.page.locator("#title").fill("Remote example")
        ui.page.locator("#category").fill("notes")
        ui.button("실행").click()
        close_result(ui, "Remote example")
        path = "/archive/notes/remote-example"
        stem = site + "/content" + path
        if engine == "hugo":
            doc = stem + ".md"
            snapshot = site + "/static/snapshot/notes/remote-example/index.html"
            served(engine, path + "/", "/snapshot/notes/remote-example/")
            served(engine, "/snapshot/notes/remote-example/", "INN Wayback")
        else:
            doc, snapshot = stem + "/index.md", stem + "/snapshot.html"
            served(engine, "/blog" + path + "/", 'href="/_inn/snapshot/', 'target="_blank"', "보관본 열기")
        assert read(sftp, snapshot).startswith(b"<!-- INN Wayback")
        item.get_by_role("button", name="Manage Archives", exact=True).click()
        dialog = ui.page.get_by_role("dialog", name="보관본 관리")
        dialog.get_by_role("checkbox").check()
        dialog.get_by_role("button", name="제출").click()
        ui.page.get_by_role("dialog", name="보관본 1개 삭제").get_by_role("button", name="확인").click()
        close_result(ui, "notes/remote-example")
        assert not exists(sftp, doc) and not exists(sftp, snapshot)
        print("B73 OK - SSH archive, HTTP verification and removal", engine)
    ui.button("플러그인 탭 닫기").click()


def check(args, password):
    sys.path.insert(0, str(args.editor.resolve() / "tests"))
    from windows_editor import editor, seed, test_workspace

    expect.set_options(timeout=18000)
    nonce = secrets.token_hex(6)
    with test_workspace() as folder, sync_playwright() as pw:
        seed(folder)
        aliases = catalog(folder, nonce)
        with connection(args.host, args.port, args.user, password, args.host_key_alias) as ssh, ssh.open_sftp() as sftp:
            with preview(ssh, sftp, args.linux, nonce, aliases) as (name, root, ports, served, jobs):
                with editor(pw, folder) as ui:
                    ui.page.set_default_timeout(18000)
                    ui.connected("innk")
                    for engine in THEMES:
                        site = root + "/" + engine
                        with server_config(sftp, site, root, ports, engine, True):
                            login(ui, args, password, engine, name)
                            exercise(ui, engine, site, sftp, ports, served, jobs, aliases)
            assert not exists(sftp, root)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host", required=True)
    parser.add_argument("--port", type=int, default=22)
    parser.add_argument("--user", required=True)
    parser.add_argument("--host-key-alias")
    parser.add_argument("--editor", type=Path, required=True)
    parser.add_argument("--linux", type=Path, required=True, help="Linux hugo, innk, inn-agent and monolith")
    args = parser.parse_args()
    if not __debug__ or not sys.stdin.isatty() or os.name != "nt" or not 1 <= args.port <= 65535:
        parser.error("Run interactively on Windows without -O and select a valid SSH port.")
    check(args, getpass.getpass("SSH login> "))


if __name__ == "__main__":
    main()
