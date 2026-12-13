"""B40. 임시 콘텐츠와 DB에서 로컬 HTTP 응답 시간을 측정한다."""
import argparse
import concurrent.futures
import http.client
import math
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile
import time
import uuid


ROOT = Path(__file__).resolve().parents[1]
ROUTES = [
    ("/blog/", b"Demo"),
    ("/blog/?category=dev%2Fgroup0", b"Demo"),
    ("/blog/dev/group0/0/", b"needle0"),
    ("/blog/?q=needle0", b"needle0"),
]


def fixture(directory, count):
    shutil.copytree(ROOT / "themes/default", directory / "themes/default")
    (directory / "config.toml").write_text(
        '''listen = "127.0.0.1:0"
site_title = "Benchmark"
base_url = "http://127.0.0.1"
theme = "default"
content_dir = "content"
database = "stats.sqlite3"
[features]
visits = true
comments = true
''', encoding="utf-8")
    for i in range(count):
        file = directory / f"content/dev/group{i % 10}/{i}.md"
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(f"""---
id: {uuid.UUID(int=i + 1, version=4)}
title: Demo {i}
date: 2026-12-{1 + i % 28:02}
visibility: public
tags: [Rust, tag{i % 20}]
---
## Markdown

Text for needle{i} and **technical notes**.

""" + "A paragraph with `code` and [links](/blog/).\n\n" * 30, encoding="utf-8")


def run(directory, exe, rounds):
    env = {k: v for k, v in os.environ.items() if not k.startswith("BLOG_")}
    with subprocess.Popen([exe, "serve"], cwd=directory, stderr=subprocess.PIPE,
                          env=env, text=True, encoding="utf-8") as server:
        try:
            address = server.stderr.readline().strip()
            if not address.startswith("http://127.0.0.1:"):
                raise RuntimeError(f"server startup failed: {address}")
            port = int(address.rsplit(":", 1)[1])

            def request(route):
                url, marker = route
                conn = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
                try:
                    start = time.perf_counter()
                    conn.request("GET", url)
                    response = conn.getresponse()
                    body = response.read()
                    elapsed = (time.perf_counter() - start) * 1000
                    if response.status != 200 or marker not in body:
                        raise RuntimeError(f"unexpected response for {url}: {response.status}")
                    return elapsed
                finally:
                    conn.close()

            for route in ROUTES:
                request(route)
                values = sorted(request(route) for _ in range(rounds))
                p95 = values[math.ceil(rounds * 0.95) - 1]
                print(f"{route[0]:36} median={statistics.median(values):7.2f} ms  p95={p95:7.2f} ms")
            with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
                start = time.perf_counter()
                values = list(pool.map(request, ROUTES * rounds))
                rate = len(values) / (time.perf_counter() - start)
                print(f"4 clients, mixed requests: {rate:.1f} req/s")
        finally:
            if server.poll() is None:
                server.terminate()
                server.wait(timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=ROOT / ("target/release/innk.exe" if os.name == "nt" else "target/release/innk"))
    parser.add_argument("--posts", type=int, default=1000)
    parser.add_argument("--rounds", type=int, default=20)
    args = parser.parse_args()
    if args.posts < 1 or args.rounds < 1:
        parser.error("posts and rounds must be positive")
    with tempfile.TemporaryDirectory(prefix="innk-bench-") as tmp:
        fixture(Path(tmp), args.posts)
        run(tmp, args.exe.resolve(), args.rounds)
