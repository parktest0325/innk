"""B71. Use a disposable INN profile and a new test plugin on two existing B62 bindings."""
import argparse
import getpass
import hashlib
import json
from pathlib import Path
import sys
import uuid

from deploy import connection
from check_editor import exists, put_new, read
from playwright.sync_api import expect, sync_playwright


def login(ui, args, password, engine, root="inn-remote-test"):
    label = "INN QA " + engine
    ui.choose("연결 추가")
    for key, value in (("연결 이름", label), ("호스트", args.host), ("포트", str(args.port)),
                       ("사용자 이름", args.user), ("사이트 설정 폴더", root + "/" + engine)):
        ui.field(key).fill(value)
    try:
        ui.field("비밀번호").fill(password)
    except Exception:
        raise RuntimeError("Unable to enter test login") from None
    ui.button("연결 정보만 저장").click()
    ui.page.get_by_title(label + " 연결", exact=True).click()
    ui.connected(label)


def site_id(engine, site, config):
    packed = json.dumps([engine, site, config], ensure_ascii=False, separators=(",", ":"))
    return hashlib.sha256(packed.encode()).hexdigest()


def plugin_dir(sftp, engine):
    home = sftp.normalize(".")
    site = home + "/inn-remote-test/" + engine
    config = json.loads(read(sftp, site + "/.inn_server_config.json"))["cms_config"]
    assert config["engine"] == engine
    details = config[engine + "_config"]
    assert details["base_path"].rstrip("/") == site
    if engine == "hugo":
        return home + "/.inn_plugins"
    name = details.get("config_path", "") or "config.toml"
    key = site_id(engine, site, name)
    return home + "/.inn_plugins/sites.d/" + key


def sync_qa(ui, folder, sftp, engine):
    name = "test-sync-" + uuid.uuid4().hex[:12]
    dest = plugin_dir(sftp, engine) + "/" + name
    assert not exists(sftp, dest)
    local = folder / "plugins" / name
    local.mkdir(parents=True)
    manifest = {"name": name, "version": "1", "entry": "main.py", "description": "INN B71 test",
                "engines": ["hugo", "innk"], "triggers": []}
    (local / "plugin.json").write_text(json.dumps(manifest), encoding="utf8")
    (local / "main.py").write_bytes(b"# example\r\n")
    (local / "edge.bin").write_bytes(b"\0\xff\r\n")
    (local / "stale.txt").write_bytes(b"a")
    (local / ".pc").write_bytes(b"pc")
    ui.button("플러그인").click()
    field = ui.field("플러그인 원본 폴더")
    if field.input_value() != str(local.parent):
        field.fill(str(local.parent))
        field.blur()
    card = ui.page.locator(".plugin-card").filter(has_text=name)
    status = card.locator(".sync-status")
    try:
        card.get_by_role("button", name="설치", exact=True).click()
        expect(status).to_have_text("일치", timeout=15000)
        assert read(sftp, dest + "/edge.bin") == b"\0\xff\r\n" and not exists(sftp, dest + "/.pc")
        assert read(sftp, dest + "/main.py") == b"# example\n"
        put_new(sftp, dest + "/.remote", b"server")
        card.get_by_title("사용 중지", exact=True).click()
        expect(card.get_by_title("사용 설정", exact=True)).to_be_visible()
        (local / "stale.txt").unlink()
        (local / "edge.bin").write_bytes(b"\0\xff\n")
        card.get_by_title("서버에 업로드").click()
        dialog = ui.page.get_by_role("dialog", name="서버에 업로드")
        dialog.get_by_role("button", name="업데이트").click()
        expect(dialog).to_have_count(0, timeout=15000)
        expect(status).to_have_text("일치")
        assert read(sftp, dest + "/edge.bin") == b"\0\xff\n" and not exists(sftp, dest + "/stale.txt")
        assert read(sftp, dest + "/.remote") == b"server" and exists(sftp, dest + "/.disabled")
        put_new(sftp, dest + "/server.txt", b"server-version")
        card.get_by_title("서버에서 다운로드").click()
        dialog = ui.page.get_by_role("dialog", name="원본에 복사")
        dialog.get_by_role("button", name="복사", exact=True).click()
        expect(dialog).to_have_count(0, timeout=15000)
        expect(status).to_have_text("일치")
        assert (local / "server.txt").read_bytes() == b"server-version"
        assert (local / ".pc").exists() and not (local / ".remote").exists() and not (local / ".disabled").exists()
        card.get_by_role("button", name="제거", exact=True).click()
        ui.page.get_by_role("dialog", name="플러그인 제거").get_by_role("button", name="제거", exact=True).click()
        expect(card.get_by_role("button", name="설치", exact=True)).to_be_visible(timeout=12000)
        assert not exists(sftp, dest)
        print("B71 OK - install, binary update, stale removal, host-only files, pull, remove", engine)
    finally:
        if exists(sftp, dest) and read(sftp, dest + "/plugin.json") == json.dumps(manifest).encode():
            known = {"main.py", "plugin.json", "edge.bin", "stale.txt", "server.txt", ".remote", ".disabled"}
            names = sftp.listdir(dest)
            if set(names) <= known:
                for filename in names:
                    sftp.remove(dest + "/" + filename)
                sftp.rmdir(dest)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host", required=True)
    parser.add_argument("--port", type=int, default=22)
    parser.add_argument("--user", required=True)
    parser.add_argument("--host-key-alias")
    parser.add_argument("--editor", type=Path, required=True)
    args = parser.parse_args()
    if not __debug__ or not sys.stdin.isatty():
        parser.error("Run interactively without -O.")
    sys.path.insert(0, str(args.editor.resolve() / "tests"))
    from windows_editor import editor, seed, test_workspace

    password = getpass.getpass("SSH login> ")
    with connection(args.host, args.port, args.user, password, args.host_key_alias) as ssh, ssh.open_sftp() as sftp:
        with test_workspace() as folder, sync_playwright() as pw:
            seed(folder)
            (folder / "plugins").mkdir(exist_ok=True)
            with editor(pw, folder) as ui:
                ui.page.set_default_timeout(11000)
                ui.connected("innk")
                for engine in ("innk", "hugo"):
                    login(ui, args, password, engine)
                    sync_qa(ui, folder, sftp, engine)


if __name__ == "__main__":
    main()
