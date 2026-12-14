"""B70. Linux integration test with an extracted, throwaway B62 sample bundle."""
import argparse
from pathlib import Path
import subprocess
import sys
import time
from urllib.request import urlopen


def run(root):
    if (root / ".preview.sock").exists() or (root / "innk/preview.toml").exists():
        raise RuntimeError("Use a fresh disposable bundle")
    cmd = [sys.executable, "-B", "preview.py"]

    def control(action, engine=None, fail=False):
        result = subprocess.run([*cmd, "--" + action, *([engine] if engine else [])],
                                cwd=root, capture_output=True, text=True, timeout=55)
        assert bool(result.returncode) == fail, (action, engine, result.stderr)
        return result.stderr.strip() if fail else result.stdout.strip()

    def health():
        result = {}
        for name, port in (("innk", 8080), ("hugo", 8081)):
            with urlopen(f"http://127.0.0.1:{port}/", timeout=5) as response:
                assert response.status == 200
            status = control("status", name)
            assert status.startswith("running ")
            result[name] = int(status.split()[1])
        return result

    with subprocess.Popen([*cmd, "--innk", "http://127.0.0.1:8080", "--hugo", "http://127.0.0.1:8081"],
                          cwd=root, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
        proc.stdin.write("\n")
        proc.stdin.close()
        try:
            for _ in range(200):
                if proc.poll() is not None:
                    raise RuntimeError("preview failed")
                if (root / ".preview.sock").exists():
                    break
                time.sleep(.1)
            assert control("status", "innk").startswith("running ")
            before = health()
            saved = root / "hugo/public/keep"
            saved.parent.mkdir(exist_ok=True)
            saved.write_text("saved")
            for name, other in (("innk", "hugo"), ("hugo", "innk")):
                control("restart", name)
                after = health()
                assert after[name] != before[name] and after[other] == before[other]
                assert saved.read_text() == "saved"
                before = after
            config = root / "innk/preview.toml"
            source = config.read_bytes()
            try:
                config.write_bytes(source + b"\n[invalid]\n")
                assert "validation_failed" in control("restart", "innk", fail=True)
                assert health() == before
            finally:
                config.write_bytes(source)
            print("B70 OK - Linux supervisor scopes PID changes and preserves invalid restarts")
        finally:
            if proc.poll() is None:
                if (root / ".preview.sock").exists():
                    control("stop")
                else:
                    proc.terminate()
                proc.wait(timeout=15)
    assert not (root / ".preview.sock").exists()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    run(parser.parse_args().root.resolve())
