"""B91. Linux-only lifecycle test with a private site and ephemeral loopback ports."""
import os
from pathlib import Path
import signal
import socket
import subprocess
import sys
import tempfile
import time
from urllib.request import urlopen


def check(exe, themes):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp) / "innk"
        root.mkdir()
        (root / "content").mkdir()
        (root / "themes").symlink_to(themes)
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            port = probe.getsockname()[1]
        address = f"127.0.0.1:{port}"
        config = root / "site.toml"
        good = (f'listen="{address}"\nbase_url="http://{address}"\nsite_title="B91"\n'
                'theme="default"\ncontent_dir="content"\n')
        config.write_text(good, encoding="utf8")

        def cli(*args, success=True):
            proc = subprocess.run([exe, *args], cwd=root, capture_output=True, text=True, timeout=48)
            assert (proc.returncode == 0) == success, (args, proc.stderr, proc.stdout)
            return proc.stdout.strip()

        def web():
            with urlopen(f"http://{address}/", timeout=4) as response:
                assert response.status == 200

        def native(op):
            with socket.socket(socket.AF_UNIX) as client:
                client.settimeout(45)
                client.connect(str(root / ".innk.sock"))
                client.sendall((op + " innk").encode())
                return client.recv(96).decode()

        cli("status", success=False)
        try:
            first = cli("start", "--config", "site.toml")
            assert first == cli("status") == cli("start") == native("status")
            assert not (root.parent / ".preview.sock").exists()
            assert (root / ".innk.sock").stat().st_mode & 0o777 == 0o600
            web()
            config.write_text("invalid", encoding="utf8")
            cli("restart", success=False)
            assert native("restart") == "validation_failed" and first == cli("status")
            web()
            config.write_text(good, encoding="utf8")
            second = cli("restart")
            assert first != second and second == cli("status")
            third = native("restart")
            assert third != second and third == cli("status")
            web()
            pid = int(third.split()[1])
            assert Path(f"/proc/{pid}/cwd").resolve() == root
            os.kill(pid, signal.SIGKILL)
            time.sleep(0.4)
            assert third != cli("status")
            web()
        finally:
            cli("stop")
        assert not (root / ".innk.sock").exists()
        assert not (root.parent / ".preview.sock").exists()
        assert cli("stop") == "stopped"
        cli("status", success=False)
        with socket.socket() as blocker:
            blocker.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            blocker.bind(("127.0.0.1", port))
            blocker.listen()
            cli("start", "--config", "site.toml", success=False)
        assert not (root / ".innk.sock").exists()
        print("B91 OK: start, validation, HTTP, restart, B70, recovery, stop, port conflict")


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve(), Path(sys.argv[2] if len(sys.argv) > 2 else "themes").resolve())
