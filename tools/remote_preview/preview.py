"""B62. Explicit forwarded preview of the two sample sites. Linux only, no service installation."""
import argparse
from contextlib import ExitStack, contextmanager
import getpass
import os
import subprocess
import secrets
import signal
import socket
import sys
from urllib.parse import urlsplit

from check_sites import ROOT, hugo_command, interrupted, password_hash, server
from sites import verify_site

CONTROL = str(ROOT / ".preview.sock")


def origin(value):
    url = urlsplit(value)
    if (url.scheme not in ("http", "https") or not url.hostname or url.username is not None
            or url.path not in ("", "/") or url.query or url.fragment or url.port == 0
            or any(char.isspace() for char in value)):
        raise argparse.ArgumentTypeError("Enter a full public site URL with no path or login.")
    return f"{url.scheme}://{url.netloc}"


@contextmanager
def settings(url, password):
    file = ROOT / "innk/preview.toml"
    template = (ROOT / "innk/config.template.toml").read_text(encoding="utf8")
    config = template.replace('listen = "127.0.0.1:8082"', 'listen = "0.0.0.0:8080"')
    config = config.replace("http://127.0.0.1:8082", url)
    config = config.replace("hot_reload = true", "hot_reload = false")
    config = config.replace("data/blog.sqlite3", "data/preview.sqlite3")
    config = config.replace("management_port = 8092", password_hash(password))
    with file.open("x", encoding="utf8") as out:
        out.write(config)
    try:
        yield file.name
    finally:
        if file.is_file() and file.read_text(encoding="utf8") == config:
            file.unlink()


class PreviewServers:
    """B70. Own exactly two child processes and reuse their original launch options."""

    def __init__(self, config, hugo):
        self.targets = {
            "innk": (["./innk", "serve", "--config", config], 8080),
            "hugo": (hugo_command("0.0.0.0", 8081, hugo) + ["--disableBrowserError"], 8081),
        }
        self.stacks = {key: ExitStack() for key in self.targets}
        self.running = {}

    def start(self, engine):
        cmd, port = self.targets[engine]
        self.running[engine] = self.stacks[engine].enter_context(server(engine, cmd, port))

    def respond(self, request):
        parts = request.split()
        if len(parts) != 2 or parts[0] not in ("status", "restart") or parts[1] not in self.targets:
            return "invalid"
        operation, engine = parts
        if operation == "restart":
            cmd, _ = self.targets[engine]
            # Reject invalid content before interrupting a running preview.
            validate = ([cmd[0], "check", "--config", cmd[-1]] if engine == "innk"
                        else [cmd[0], "--renderToMemory", "--noBuildLock"])
            try:
                subprocess.run(validate, cwd=ROOT / engine, check=True, timeout=20,
                               env={"PATH": os.defpath, "HOME": str(ROOT), "LANG": "C.UTF-8",
                                    "HUGO_CACHEDIR": str(ROOT / "cache")},
                               stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            except (OSError, subprocess.SubprocessError):
                return "validation_failed"
            try:
                self.stacks[engine].close()
                self.running.pop(engine, None)
                self.start(engine)
            except (RuntimeError, OSError):
                return "failed"
        proc = self.running.get(engine)
        return f"running {proc.pid}" if proc and proc.poll() is None else "stopped"


def serve(innk, hugo, password):
    os.umask(0o077)
    signal.signal(signal.SIGTERM, interrupted)
    signal.signal(signal.SIGHUP, interrupted)
    with socket.socket(socket.AF_UNIX) as control:
        control.bind(CONTROL)
        try:
            control.listen(4)
            control.settimeout(1)
            with settings(innk, password) as name, ExitStack() as cleanup:
                sites = PreviewServers(name, hugo)
                for engine in sites.targets:
                    cleanup.callback(sites.stacks[engine].close)
                    sites.start(engine)
                verify_site(8080, False, password, innk)
                verify_site(8081, True, None, hugo)
                print(f"B62 ready - innk {innk}/, Hugo {hugo}/", flush=True)
                while True:
                    try:
                        conn, _ = control.accept()
                    except TimeoutError:
                        continue
                    with conn:
                        conn.settimeout(3)
                        try:
                            command = conn.recv(64).decode("ascii").strip()
                            if command == "stop":
                                return
                            conn.sendall(sites.respond(command).encode("ascii"))
                        except (OSError, UnicodeError):
                            continue
        finally:
            os.unlink(CONTROL)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--innk", type=origin, help="Forwarded URL for port 8080")
    parser.add_argument("--hugo", type=origin, help="Forwarded URL for port 8081")
    controls = parser.add_mutually_exclusive_group()
    controls.add_argument("--restart", choices=("hugo", "innk"))
    controls.add_argument("--status", choices=("hugo", "innk"))
    controls.add_argument("--stop", action="store_true", help="Stop only this directory's preview")
    args = parser.parse_args()
    if args.stop or args.restart or args.status:
        with socket.socket(socket.AF_UNIX) as client:
            client.settimeout(50)
            client.connect(CONTROL)
            if args.stop:
                client.sendall(b"stop")
            else:
                command = "restart " + args.restart if args.restart else "status " + args.status
                client.sendall(command.encode("ascii"))
                result = client.recv(80).decode()
                if not result.startswith("running "):
                    raise SystemExit(result or "Preview needs an update")
                print(result)
        return
    if not __debug__ or not args.innk or not args.hugo or args.innk == args.hugo:
        parser.error("Provide separate --innk and --hugo public URLs and run without -O.")
    if sys.stdin.isatty():
        password = getpass.getpass("Sample post password, blank for random (never use the SSH password)> ")
    else:
        password = sys.stdin.readline().rstrip("\r\n")
    serve(args.innk, args.hugo, password or secrets.token_urlsafe(24))


if __name__ == "__main__":
    main()
