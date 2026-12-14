"""B62. Exercise a temporary real INN profile against an isolated test deployment."""
import base64
from contextlib import contextmanager
import hashlib
import json
import os
import secrets
import shlex
import stat
import sys
import uuid


def exists(sftp, path):
    try:
        sftp.lstat(path)
        return True
    except FileNotFoundError:
        return False


def put_new(sftp, path, data):
    with sftp.open(path, "wx") as file:
        file.chmod(0o600)
        file.set_pipelined(True)
        file.write(data)


def read(sftp, path):
    with sftp.open(path, "rb") as file:
        file.prefetch(file_size=file.stat().st_size)
        return file.read()


@contextmanager
def server_config(sftp, home, root, ports, engine, agent):
    name = home + "/.inn_server_config.json"
    site = {
        "engine": engine, "use_agent": agent,
        "innk_config": {"base_path": root + "/innk", "config_path": ports["config"]},
        "hugo_config": {"base_path": root + "/hugo", "url": f'http://127.0.0.1:{ports["hugo"]}/',
                        "hugo_cmd_path": root + "/hugo/hugo", "content_paths": ["blog"],
                        "hidden_path": "unlisted", "image_path": "static"},
    }
    data = json.dumps({"cms_config": site, "shortcuts": {}}).encode()
    put_new(sftp, name, data)
    try:
        yield
    finally:
        if exists(sftp, name):
            meta = sftp.lstat(name)
            if not stat.S_ISREG(meta.st_mode) or meta.st_size != len(data) or read(sftp, name) != data:
                raise RuntimeError("Server config has changed. Preserved it.")
            sftp.remove(name)


@contextmanager
def running(client, root):
    cmd = "cd " + shlex.quote(root) + " && python3 -B -u check_sites.py --editor"
    stdin, out, err = client.exec_command(cmd, timeout=110)
    try:
        ready = out.readline()
        if not ready:
            raise RuntimeError("HTTP checks failed")

        def served(engine, path, *markers, binary=None):
            query = dict(engine=engine, path=path, contains=markers)
            if binary is not None:
                query["sha256"] = hashlib.sha256(binary).hexdigest()
            stdin.write(json.dumps(query) + "\n")
            stdin.flush()
            if out.readline().strip() != "OK":
                raise RuntimeError("Live article failed: " + path)

        yield json.loads(ready), served
    finally:
        if not out.channel.closed:
            stdin.write("stop\n")
            stdin.flush()
            stdin.channel.shutdown_write()
        result = out.read().decode(errors="replace")
        error = err.read().decode(errors="replace")
        if out.channel.recv_exit_status() != 0:
            raise RuntimeError(error[-1200:] or "Site check exited with an error")
        print(result.strip())


def post(slug, engine):
    status = "draft: false" if engine == "hugo" else "visibility: public"
    header = (f"---\nid: {uuid.uuid4()}\ntitle: {slug}\ndate: 2026-01-01\n"
              f"{status}\ntags: [Rust, INN]\n---\n")
    body = "".join(f"\n## Rust section {i}\n\n" + "원격 편집 테스트 Rust Markdown 🚀 " * 10 + "\n" for i in range(220))
    return (header + body).encode()


def paths(root, engine, slug, moved):
    prefix = ("blog/" if engine == "hugo" else "") + ("notes/" if moved else "")
    rel = prefix + slug + ".md"
    path = root + "/" + engine + "/content/" + rel
    assets = root + "/hugo/static/" + rel if engine == "hugo" else path[:-3] + ".assets"
    return rel, path, assets


@contextmanager
def article(sftp, root, engine, sample):
    slug = "qa-" + secrets.token_hex(6)
    before, after = [paths(root, engine, slug, moved) for moved in (False, True)]
    for _, path, assets in (before, after):
        if exists(sftp, path) or exists(sftp, assets):
            raise FileExistsError(slug)
    data = post(slug, engine)
    put_new(sftp, before[1], data)
    try:
        yield slug, before, after, data
    finally:
        for _, path, assets in (before, after):
            if exists(sftp, path):
                assert stat.S_ISREG(sftp.lstat(path).st_mode)
                if read(sftp, path).startswith(data):
                    sftp.remove(path)
                else:
                    raise RuntimeError("Preserved an unexpected article: " + path)
            if exists(sftp, assets):
                assert stat.S_ISDIR(sftp.lstat(assets).st_mode)
                for file in sftp.listdir_attr(assets):
                    child = assets + "/" + file.filename
                    if (stat.S_ISREG(file.st_mode) and file.filename.endswith(".png") and
                            file.st_size == sample.stat().st_size and read(sftp, child) == sample.read_bytes()):
                        sftp.remove(child)
                sftp.rmdir(assets)  # Fails if an unexpected file appeared.


def connect(ui, args, password):
    ui.connected("innk")
    ui.choose("연결 추가")
    for field, value in [("연결 이름", "B62"), ("호스트", args.host), ("포트", str(args.port)), ("사용자 이름", args.user)]:
        ui.field(field).fill(value)
    try:
        ui.field("비밀번호").fill(password)
    except Exception:
        raise RuntimeError("Cannot enter test login") from None
    ui.button("연결 정보만 저장").click()
    ui.page.get_by_title("B62 연결", exact=True).click()


def exercise(ui, sftp, engine, agent, ports, served, post_info, sample):
    from playwright.sync_api import expect
    from windows_inserts import paste_image, save
    from windows_minimap import wait_for_position

    page = ui.page
    ui.connected("B62")
    transport = "inn-agent" if agent else "SFTP"
    expect(page.locator(".transport")).to_have_text(transport)
    slug, (src, path, assets), (dst, new_path, new_assets), data = post_info
    print(engine, transport, "connected;", slug, len(data), "bytes")
    page.evaluate("""() => {
        window.sizes = [];
        const original = window.fetch.bind(window);
        window.fetch = async (resource, init) => {
            const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
            const response = await original(resource, init);
            if (url.hostname === 'ipc.localhost' && url.pathname === '/workspace_save') {
                const reply = await response.clone().text();
                window.sizes.push([new Blob([init.body]).size, new Blob([reply]).size]);
            }
            return response;
        };
    }""")
    if engine == "hugo" and not ui.item(src).is_visible() and ui.item("blog").is_visible():
        ui.item("blog").click()
    ui.item(src).click()
    preview = page.locator(".preview-body")
    code = page.locator(".cm-content")
    expect(preview).to_contain_text("Rust section 219")
    base = f"http://127.0.0.1:{ports[engine]}/blog/"
    ui.check_site(base + slug + "/")
    bar = page.get_by_role("scrollbar", name="본문 미니맵")
    bar.click(position={"x": 12, "y": bar.bounding_box()["height"] - 2})
    wait_for_position(page, 100)
    bar.press("Home")
    wait_for_position(page, 0)
    preview.press("Enter")
    code.press("Control+End")
    marker = "saved" + slug[3:]
    addition = "원격 저장 " + marker
    code.press("Enter")
    code.press("Enter")
    page.keyboard.insert_text(addition)
    save(ui)
    sizes = page.evaluate("window.sizes")
    assert sizes and all(a < 500 and b < 500 for a, b in sizes), sizes
    actual = read(sftp, path)
    assert actual == data + b"\n\n" + addition.encode()
    served(engine, "/blog/" + slug + "/", marker)
    print("Text saved, exact bytes and live HTTP OK. IPC sizes", sizes)
    ui.item("blog/welcome.md" if engine == "hugo" else "welcome.md").click()
    expect(preview).to_contain_text("저장한 결과")
    ui.find(marker)
    expect(ui.selected).to_have_attribute("title", "/" + src)
    print("Search OK")
    preview.press("Enter")
    code.press("Control+End")
    code.press("Enter")
    paste_image(page, sample)
    image = code.locator(".cm-inline-img").last
    expect(image).to_have_js_property("naturalWidth", 1)
    image.press("Enter")
    ui.field("대체 문구").fill("B62 그림")
    ui.button("가운데 정렬").click()
    ui.field("최대 너비 단위").select_option("%")
    ui.field("최대 너비").fill("60")
    ui.button("적용").click()
    expect(code).to_be_focused()
    expect(image).to_have_attribute("alt", "B62 그림")
    code.press("Control+End")
    code.press("Enter")
    # Check what WebView2 actually accepted before attributing any failure to transport.
    page.keyboard.type(":rocket:", delay=30)
    expect(code.locator(".cm-line").last).to_have_text("🚀")
    save(ui)
    file, = sftp.listdir(assets)
    assert read(sftp, assets + "/" + file) == sample.read_bytes()
    saved = read(sftp, path).decode()
    assert saved.startswith(actual.decode()), "Original content changed during image save"
    assert "![B62 그림]" in saved and file in saved and saved.endswith("🚀")
    print("Image paste, style and save OK")
    ui.drag(src, dst.rsplit("/", 1)[0])
    expect(ui.selected).to_have_attribute("title", "/" + dst)
    ui.check_site(base + "notes/" + slug + "/")
    expect(page.locator(".preview-img")).to_have_js_property("naturalWidth", 1)
    assert not exists(sftp, path)
    assert read(sftp, new_assets + "/" + file) == sample.read_bytes()
    moved = read(sftp, new_path).decode()
    if engine == "hugo":
        assert moved == saved.replace("/blog/" + slug + ".md/", "/blog/notes/" + slug + ".md/")
        assert "/blog/notes/" + slug + ".md/" + file + "#center-w60" in moved
        image_url = "/blog/notes/" + slug + ".md/" + file
        served(engine, image_url, binary=sample.read_bytes())
        markers = (image_url, 'class="img-center" style="max-width:60%;"')
    else:
        assert moved == saved and slug + ".assets/" + file in moved
        encoded = base64.b64encode(sample.read_bytes()).decode()
        markers = ("data:image/png;base64," + encoded, 'data-max-width="60%"')
    served(engine, "/blog/notes/" + slug + "/", marker, "B62 그림", *markers)
    print(engine, transport, "move, relink and live HTTP OK")

    # Competing editor saved after we opened the file. A stale save must never replace it.
    external = "\n\nexternal" + slug[3:]
    with sftp.open(new_path, "ab") as file:
        file.write(external.encode())
    preview.press("Enter")
    code.press("Control+End")
    page.keyboard.insert_text("stale edits")
    code.press("Control+s")
    ui.button("Yes").click()
    reload = ui.button("파일 다시 읽기")
    expect(reload).to_be_visible()
    assert read(sftp, new_path) == (moved + external).encode()
    # A native OS modal is outside WebView2. Acknowledge only this test article's reload.
    page.evaluate("""() => {
        const request = window.fetch.bind(window);
        window.fetch = (resource, init) => {
            const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
            if (url.hostname === 'ipc.localhost' && decodeURIComponent(url.pathname) === '/plugin:dialog|ask'
                && JSON.parse(init.body).message === '편집한 내용을 버리고 저장된 파일을 다시 읽을까요?') {
                window.fetch = request;
                return Promise.resolve(new Response("true", {
                    headers: {"Content-Type": "application/json", "Tauri-Response": "ok"}
                }));
            }
            return request(resource, init);
        };
    }""")
    reload.click()
    expect(preview).to_contain_text(external.strip())
    expect(preview).not_to_contain_text("stale edits")
    print(engine, transport, "conflict and reload OK")


def prepare(args, password):
    tests = args.editor.resolve() / "tests"
    if os.name != "nt" or not (tests / "windows_editor.py").is_file():
        raise RuntimeError("--editor requires Windows and an im-not-notion checkout")
    sys.path.insert(0, str(tests))
    from windows_editor import BINARY, editor, test_workspace, seed, expect, sync_playwright
    if not BINARY.is_file():
        raise RuntimeError("Build the Windows release of im-not-notion first")
    expect.set_options(timeout=18000)

    def check(client, sftp, root):
        home = sftp.normalize(".")
        if exists(sftp, root + "/.preview.sock"):
            raise RuntimeError("Stop the forwarded preview before the editor test.")
        for filename in (".inn_server_config.json", ".inn_plugins"):
            if exists(sftp, home + "/" + filename):
                raise RuntimeError("Use a dedicated test account. Found " + filename)
        with test_workspace() as folder, sync_playwright() as pw, running(client, root) as (ports, served):
            seed(folder)
            sample = folder / "innk/content/figure.assets/box.png"
            first = True
            for engine in ("hugo", "innk"):
                for agent in (True, False):
                    with server_config(sftp, home, root, ports, engine, agent), article(sftp, root, engine, sample) as info:
                        with editor(pw, folder) as ui:
                            ui.page.set_default_timeout(18000)
                            ui.page.set_viewport_size({"width": 1240, "height": 760})
                            if first:
                                connect(ui, args, password)
                                first = False
                            exercise(ui, sftp, engine, agent, ports, served, info, sample)
        assert not exists(sftp, home + "/.inn_server_config.json")
        print("B62 OK. Client workspace and test account config cleaned up.")

    return check
