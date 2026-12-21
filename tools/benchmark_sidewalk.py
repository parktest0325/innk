"""B116. Compare a local town and article under the same visitor load."""

import argparse
import asyncio
import json
import os
import subprocess
from contextlib import AsyncExitStack, contextmanager
from http.client import HTTPConnection
from math import ceil
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter
from urllib.parse import urlparse

import psutil
from benchmark_world import counters, metered_binary
from test_sidewalk import ROOT, site
from test_world import server
from websockets.asyncio.client import connect
from world_codec import WorldCodec


@contextmanager
def measured_server(executable, folder, config):
    # B116. b97_traffic wraps only the listener in the test executable.
    # Its ephemeral port is printed on startup; the example's origin stays
    # in config.toml and is sent in the client's Origin header.
    (folder / "config.toml").write_bytes(config.read_bytes())
    command = [executable, "--exact", "tests::world_meter::b97_traffic", "--ignored", "--nocapture"]
    env = {k: v for k, v in os.environ.items() if not k.startswith("BLOG_")}
    env["INNK_WORLD_BENCHMARK"] = "1"
    with psutil.Popen(
        command,
        cwd=folder,
        env=env,
        stdin=subprocess.PIPE,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf8",
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
    ) as proc:
        try:
            address = proc.stderr.readline().strip()
            if not address.startswith("http://127.0.0.1:"):
                raise RuntimeError(f"meter startup failed: {address}")
            yield address, proc
            proc.stdin.close()
            if proc.wait(timeout=10):
                raise RuntimeError("socket meter failed")
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=10)


def cpu(proc):
    sample = proc.cpu_times()
    return sample.user + sample.system


def get_article(port):
    conn = HTTPConnection("127.0.0.1", port, timeout=5)
    try:
        start = perf_counter()
        conn.request("GET", "/blog/rust/world/")
        res = conn.getresponse()
        body = res.read()
        assert res.status == 200 and b"Rust" in body
        assert b"/assets/town.js" not in body and b"/_world/" not in body
        return (perf_counter() - start) * 1000
    finally:
        conn.close()


async def benchmark(args, origin, proc, address=None):
    measured = address is not None
    address = address or origin
    port = urlparse(address).port
    payload, packets, sent = 0, 0, 0
    peers, readers = [], []
    report = {"players": args.players, "duration": args.seconds}

    async def drain(sock):
        nonlocal payload, packets
        async for pkt in sock:
            packets += 1
            payload += len(pkt)

    async def simulate(mode):
        nonlocal sent
        if not peers or mode == "idle":
            return
        count = 0
        while True:
            for i, (sock, codec) in enumerate(peers):
                # Same change of direction, obstacles and refresh rate in each run.
                direction = 1 if (count // 3 + i) % 2 == 0 else -1
                cmd = codec.encode(
                    "walk", horizontal=direction if i % 3 else 0, vertical=0 if i % 3 else direction
                )
                await sock.send(cmd)
                sent += len(cmd)
                if mode == "action" and "shove" in codec.commands and count % 3 == i % 3:
                    cmd = codec.encode("shove", target=0)
                    await sock.send(cmd)
                    sent += len(cmd)
            count += 1
            await asyncio.sleep(0.45)

    async def measure(mode):
        nonlocal payload, packets, sent
        latencies = []
        activity = asyncio.create_task(simulate(mode))
        try:
            await asyncio.sleep(1.2)
            payload = packets = sent = 0
            if measured:
                tx, rx, connections = counters(proc)
            before = cpu(proc)
            start = perf_counter()
            while perf_counter() - start < args.seconds:
                latencies.append(await asyncio.to_thread(get_article, port))
                await asyncio.sleep(0.1)
            sample = perf_counter() - start
            cost = cpu(proc) - before
            assert all(not reader.done() for reader in readers)
            latencies.sort()
            row = {
                "wall_s": round(sample, 2),
                "cpu_percent_of_one_core": round(cost * 100 / sample, 2),
                "rss_mib": round(proc.memory_info().rss / 1048576, 1),
                "article_p50_ms": round(latencies[len(latencies) // 2], 2),
                "article_p95_ms": round(latencies[ceil(0.95 * len(latencies)) - 1], 2),
                "http_samples": len(latencies),
                "tx_bytes_sec": round(payload / sample),
                "rx_bytes_sec": round(sent / sample),
                "updates_per_peer_sec": round(packets / max(1, len(peers)) / sample, 2),
            }
            if measured:
                written, received, accepted = counters(proc)
                assert accepted - connections == len(latencies), (accepted - connections, len(latencies))
                # Includes HTTP headers, bodies and WebSocket framing. Each
                # socket write is counted once, regardless of segmentation.
                row.update(
                    socket_tx_bytes_sec=round((written - tx) / sample),
                    socket_rx_bytes_sec=round((received - rx) / sample),
                )
            report[mode] = row
            print(mode, row, flush=True)
        finally:
            activity.cancel()
            await asyncio.gather(activity, return_exceptions=True)
            if not activity.cancelled():
                activity.result()

    await measure("blog")
    async with AsyncExitStack() as stack:
        for i in range(args.players):
            sock = await stack.enter_async_context(
                connect(
                    address.replace("http:", "ws:") + "/_world/town",
                    origin=origin,
                    subprotocols=["innk.world.v2"],
                    proxy=None,
                    close_timeout=1,
                    max_queue=64,
                )
            )
            descriptor = await asyncio.wait_for(sock.recv(), 5)
            codec = WorldCodec(descriptor)
            welcome = await asyncio.wait_for(sock.recv(), 5)
            decoded = codec.read(welcome)
            if i == 0:
                report["schema_bytes"] = len(descriptor.encode())
                report["welcome_bytes"] = len(welcome)
                report["entities"] = len(decoded["entities"]) - 1
                print("First visitor", report, flush=True)
            peers.append((sock, codec))
            readers.append(asyncio.create_task(drain(sock)))
        await measure("idle")
        await measure("moving")
        if "shove" in peers[0][1].commands:
            await measure("action")
        await asyncio.gather(*(sock.close() for sock, _ in peers))
        await asyncio.gather(*readers)
    if args.output:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


def main():
    parser = argparse.ArgumentParser()
    executable = parser.add_mutually_exclusive_group()
    executable.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    executable.add_argument(
        "--meter",
        nargs="?",
        const="",
        metavar="TEST_EXE",
        help="Count TCP stream bytes in a Rust release test binary. Build it if no path is given.",
    )
    parser.add_argument("--seconds", type=int, default=10)
    parser.add_argument("--players", type=int, choices=range(1, 101), default=100, metavar="1..100")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    assert args.seconds > 0
    with TemporaryDirectory() as temp:
        folder = Path(temp)
        config, origin = site(folder)
        if args.meter is not None:
            executable = Path(args.meter).resolve() if args.meter else metered_binary()
            with measured_server(executable, folder, config) as (address, proc):
                asyncio.run(benchmark(args, origin, proc, address))
        else:
            binary = args.binary.resolve()
            with server(binary, config, origin, cwd=folder):
                proc = next(p for p in psutil.Process().children() if Path(p.exe()).samefile(binary))
                asyncio.run(benchmark(args, origin, proc))


if __name__ == "__main__":
    main()
