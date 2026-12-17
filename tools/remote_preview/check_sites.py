"""B62. Run only inside the private Linux sample bundle. No service or scheduler is installed."""
from contextlib import ExitStack, contextmanager
import hashlib
import json
import os
from pathlib import Path
import secrets
import select
import signal
import socket
import subprocess
import sys
import tempfile
import time

from sites import HOST, fetch, verify_site

ROOT = Path(__file__).resolve().parent


def ports():
    with ExitStack() as opened:
        listeners = [opened.enter_context(socket.socket()) for _ in range(3)]
        for sock in listeners:
            sock.bind((HOST, 0))
        return [s.getsockname()[1] for s in listeners]


@contextmanager
def server(engine, command, port):
    site = ROOT / engine
    env = {"PATH": os.defpath, "HOME": str(ROOT), "LANG": "C.UTF-8",
           "HUGO_CACHEDIR": str(ROOT / "cache")}
    with tempfile.TemporaryFile() as log:
        proc = subprocess.Popen(command, cwd=site, env=env, stdin=subprocess.DEVNULL,
                                stdout=log, stderr=subprocess.STDOUT)
        try:
            for _ in range(150):
                if proc.poll() is not None:
                    log.seek(0)
                    raise RuntimeError(engine + " exited: " + log.read().decode(errors="replace")[-1200:])
                try:
                    fetch(port, "/")
                    break
                except OSError:
                    time.sleep(.1)
            else:
                raise TimeoutError(engine + " did not start")
            yield proc
            if proc.poll() is not None:
                raise RuntimeError(engine + " stopped unexpectedly")
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()


def password_hash(password):
    return subprocess.check_output(["./innk", "hash-password", "--shared"], cwd=ROOT / "innk",
                                   input=password + "\n", text=True).strip()


def hugo_command(host, port, origin):
    return ["./hugo", "server", "--bind", host, "--port", str(port), "--baseURL", origin + "/",
            "--appendPort=false", "--renderToMemory", "--disableLiveReload", "--disableFastRender",
            "--noHTTPCache", "--noBuildLock"]


def wait_for_editor(hugo, innk):
    # Only loopback HTTP reads. A closed SSH channel or an idle client ends both children.
    while select.select([sys.stdin], [], [], 300)[0]:
        line = sys.stdin.readline()
        if not line or line.strip() == "stop":
            return
        query = json.loads(line)
        port = {"innk": innk, "hugo": hugo}[query["engine"]]
        for _ in range(60):
            try:
                body = fetch(port, query["path"])
                if "sha256" in query:
                    if hashlib.sha256(body).hexdigest() == query["sha256"]:
                        break
                elif all(marker.encode() in body for marker in query["contains"]):
                    if "image" in query:
                        assert b"data:image/" not in body
                        image = body.split(b'<img src="', 1)[1].split(b'"', 1)[0].decode()
                        assert image.startswith("/images/")
                        assert hashlib.sha256(fetch(port, image)).hexdigest() == query["image"]
                    break
            except (AssertionError, OSError):
                pass
            time.sleep(.15)
        else:
            raise RuntimeError("Editor changes not reflected in " + query["path"])
        print("OK", flush=True)


def interrupted(signum, _frame):
    raise SystemExit(128 + signum)


def check():
    if not __debug__:
        raise RuntimeError("Run the HTTP assertions without -O")
    if sys.argv[1:] not in ([], ["--editor"]):
        raise SystemExit("Usage: python3 -B check_sites.py [--editor]")
    signal.signal(signal.SIGHUP, interrupted)
    signal.signal(signal.SIGTERM, interrupted)
    os.umask(0o077)
    hugo, innk, admin = ports()
    for engine in ("hugo", "innk"):
        version = subprocess.check_output(["./inn-agent", "--version"], cwd=ROOT / engine)
        if b"protocol 1" not in version:
            raise RuntimeError("Unexpected inn-agent version")
    # The login password is never part of a fixture. Generate a fresh article password.
    password = secrets.token_urlsafe(24)
    hashed = password_hash(password)
    config = (ROOT / "innk/config.template.toml").read_text(encoding="utf8")
    config = config.replace(":8082", f":{innk}").replace("management_port = 8092", f"management_port = {admin}")
    config = config.replace("[features]", hashed + "\n\n[features]")
    with tempfile.TemporaryDirectory(dir=ROOT / "innk", prefix="test-") as tmp:
        name = Path(tmp).name + "/config.toml"
        config = config.replace('database = "data/blog.sqlite3"', f'database = "{Path(tmp).name}/blog.sqlite3"')
        (ROOT / "innk" / name).write_text(config, encoding="utf8")
        subprocess.run(["./innk", "check", "--config", name], cwd=ROOT / "innk",
                       stdout=subprocess.DEVNULL, check=True)
        cmd = hugo_command(HOST, hugo, f"http://{HOST}:{hugo}")
        with server("hugo", cmd, hugo), server("innk", ["./innk", "serve", "--config", name], innk):
            verify_site(hugo, True, None)
            verify_site(innk, False, password)
            assert "관리" in fetch(admin, "/").decode()
            print(json.dumps({"hugo": hugo, "innk": innk, "config": name}), flush=True)
            if sys.argv[1:] == ["--editor"]:
                wait_for_editor(hugo, innk)
    print("B62 OK - Hugo, innk, both agents, feeds, drafts, images, protected and private posts. Servers stopped.")


if __name__ == "__main__":
    check()
