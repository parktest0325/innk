"""B97, B100, B101. Isolated loopback benchmark. Requires Python 3.11+, psutil and websockets 15."""
import argparse
import asyncio
import contextlib
import http.client
import json
import math
import os
from pathlib import Path
import shutil
import sqlite3
import struct
import subprocess
import tempfile
from time import perf_counter as clock

import psutil
from websockets.asyncio.client import connect

from benchmark import ROOT, fixture
from world_codec import WorldCodec


def metered_binary():
    # Cargo's JSON output identifies the right test binary even after dependency changes.
    result = subprocess.run([
        "cargo", "test", "--locked", "--release", "--bin", "innk", "--no-run",
        "--message-format=json-render-diagnostics",
    ], cwd=ROOT, check=True, text=True, encoding="utf8", stdout=subprocess.PIPE)
    for line in result.stdout.splitlines():
        event = json.loads(line)
        if (event["reason"] == "compiler-artifact" and event["target"]["name"] == "innk"
                and event["profile"]["test"] and event["executable"]):
            return Path(event["executable"])
    raise RuntimeError("cargo did not produce the innk test binary")


def counters(proc):
    # Read successful writes/reads directly from the test process, not client estimates.
    if proc.stdin is None:
        return None
    proc.stdin.write("\n")
    proc.stdin.flush()
    line = proc.stderr.readline()
    try:
        tx, rx, accepted = map(int, line.split())
    except ValueError as exc:
        raise RuntimeError(f"invalid server counters: {line}") from exc
    return tx, rx, accepted


@contextlib.contextmanager
def server(args, directory, mode):
    # Only generated articles, a fresh SQLite database and the two shipped themes.
    fixture(directory, args.posts)
    garden = directory / "themes/courtyard"
    schema = args.protocol == "schema"
    shutil.copytree(ROOT / "themes/courtyard", garden,
                    ignore=None if schema else shutil.ignore_patterns("world.toml"))
    if schema:
        # Test the requested caps in both the operator and theme configurations.
        manifest = garden / "world.toml"
        limits = manifest.read_text(encoding="utf8").replace("max_players = 100", f"max_players = {args.players}")
        manifest.write_text(limits.replace("tick_rate = 10", f"tick_rate = {args.hz}"), encoding="utf8")
    else:
        # B98 callback contract for pre-schema themes.
        (garden / "server/world.lua").write_text("""
local action, hp, distance = ...
if action == "place" then return 0, "flower", 0 end
local damage = distance <= 80 and 25 or 15
return damage, hp <= damage and "bloom" or "splash", 600
""", encoding="utf8")
    config = directory / "config.toml"
    text = config.read_text(encoding="utf8").replace('theme = "default"', 'theme = "courtyard"')
    rooms = [f"room{i}" for i in range(args.rooms)]
    config.write_text(text + f"""
[world]
enabled = {json.dumps(mode != "off")}
rooms = {json.dumps(rooms)}
max_players = {args.players}
tick_rate = {args.hz}
max_entities = 256
allow_scripts = true
""", encoding="utf8")
    env = {k: v for k, v in os.environ.items() if not k.startswith("BLOG_")}
    if args.exe:
        command = [args.exe.resolve(), "serve"]
    else:
        env["INNK_WORLD_BENCHMARK"] = "1"
        command = [args.meter, "--exact", "tests::world_meter::b97_traffic", "--ignored", "--nocapture"]
    with subprocess.Popen(command, cwd=directory, env=env,
                          stdin=None if args.exe else subprocess.PIPE, stdout=subprocess.DEVNULL,
                          creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                          stderr=subprocess.PIPE, text=True, encoding="utf8") as proc:
        try:
            address = proc.stderr.readline().strip()
            if not address.startswith("http://127.0.0.1:"):
                raise RuntimeError(f"startup failed: {address}")
            yield proc, int(address.rsplit(":", 1)[1]), rooms
        finally:
            if proc.poll() is None:
                proc.terminate()
            proc.wait(timeout=10)


def article(port):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    try:
        start = clock()
        conn.request("GET", "/blog/dev/group0/0/")
        res = conn.getresponse()
        if res.status != 200 or b"needle0" not in res.read():
            raise RuntimeError(f"unexpected article response {res.status}")
        return (clock() - start) * 1000
    finally:
        conn.close()


def percentile(values, p):
    if values:
        return round(sorted(values)[math.ceil(len(values) * p / 100) - 1], 2)
    return None


def cpu(proc):
    times = proc.cpu_times()
    return times.user + times.system


def move_frame(compact, x):
    return struct.pack("<BHH", 1, x, 280) if compact else f'{{"type":"move","x":{x},"y":280}}'


def read_delta(data):
    if data.startswith(b"{"):
        msg = json.loads(data)
        return [(a["id"], a["x"]) for a in msg["players"]], len(msg["hits"]), len(msg["added"])
    # B97. Verify the observed compact frames without running any theme scripts.
    if data[0] != 2:
        raise ValueError("expected a delta")
    pos = 1

    def count():
        nonlocal pos
        n, = struct.unpack_from("<H", data, pos)
        pos += 2
        return n

    n = count()
    end = pos + n * 13
    players = [(i, x) for i, x in struct.iter_unpack("<IH7x", data[pos:end])]
    pos = end
    hits = added = 0
    if pos < len(data):
        left = count()
        pos += left * 4
        hits = count()
        pos += hits * 8
        added = count()
        for _ in range(added):
            pos += 29 + data[pos + 28]
        removed = count()
        pos += removed * 16
    if pos != len(data):
        raise ValueError("unexpected frame size")
    return players, hits, added


class Sample:
    def __init__(self):
        self.start = self.end = math.inf
        self.rx = self.messages = self.hits = self.added = 0
        self.gaps, self.delays, self.http = [], [], []
        self.pending = None

    async def read(self, sock, monitor, probe_id, codec):
        # Count each recipient, but decode just one stream per room for event totals.
        previous = None
        while True:
            data = await sock.recv(decode=False)
            t = clock()
            # A sparse update may depend on state received during warmup.
            decoded = codec.read(data) if monitor and codec else None
            if not self.start <= t < self.end:
                continue
            self.messages += 1
            self.rx += len(data)
            if monitor:
                if decoded is None:
                    players, hits, added = read_delta(data)
                else:
                    players = [(a["id"], a["x"]) for a in decoded["entities"] if a["kind"] == "player"]
                    hits = sum(e["type"] == "hit" for e in decoded["events"])
                    added = len(decoded["entities"]) - len(players)
                self.hits += hits
                self.added += added
                if previous:
                    self.gaps.append((t - previous) * 1000)
                previous = t
                if self.pending and probe_id:
                    x, when = self.pending
                    if (probe_id, x) in players:
                        self.delays.append((t - when) * 1000)
                        self.pending = None


async def periodic(interval, operation):
    deadline = clock()
    i = 0
    while True:
        await operation(i)
        i += 1
        deadline += interval
        await asyncio.sleep(max(0, deadline - clock()))


async def measure(args, mode, server_proc, port, rooms, stack):
    proc = psutil.Process(server_proc.pid)
    compact = args.protocol == "compact"
    protocol = {"schema": "innk.world.v2", "compact": "innk.world.v1"}.get(args.protocol)
    codec = None
    sample = Sample()
    clients, tasks = [], []
    players = 0 if mode in ("off", "http") else args.players
    moving = 0 if mode in ("idle", "http", "off") else (
        max(2, players // 10) if mode == "light" else players)
    for i in range(players):
        room = rooms[i % len(rooms)]
        sock = await stack.enter_async_context(connect(
            f"ws://127.0.0.1:{port}/_world/{room}", origin="http://127.0.0.1",
            subprotocols=[protocol] if protocol else None,
            compression=None, proxy=None, ping_interval=None, close_timeout=1))
        welcome = await asyncio.wait_for(sock.recv(), timeout=5)
        if args.protocol == "schema":
            if sock.subprotocol != protocol:
                raise RuntimeError("missing v2 protocol")
            codec = WorldCodec(welcome)
            if codec.schema["tick_rate"] != args.hz:
                raise RuntimeError("mismatched tick rate")
            player_id = codec.read(await asyncio.wait_for(sock.recv(), timeout=5))["id"]
        elif compact:
            if sock.subprotocol != protocol or welcome[0] != 1:
                raise RuntimeError("missing compact welcome")
            player_id, = struct.unpack_from("<I", welcome, 1)
        else:
            player_id = json.loads(welcome)["id"]
        clients.append((sock, player_id))
        # Last client in each room is the observer, separate from the probe sender.
        monitor = i >= players - len(rooms)
        probe_id = clients[0][1] if i % len(rooms) == 0 else None
        tasks.append(asyncio.create_task(sample.read(sock, monitor, probe_id, codec)))
    def move(x):
        return codec.encode("move", x=x, y=280) if codec else move_frame(compact, x)

    await asyncio.to_thread(article, port)
    if moving:
        for sock, _ in clients[:moving]:
            await sock.send(move(500))
        await asyncio.sleep(2.7)  # reach the centre before sampling

    async def moves(i):
        # In fights stay within 120 units so respawning players can rejoin.
        if mode == "turn":
            x = 950 if i % 2 == 0 else 50
        elif mode == "fight":
            x = 560 if (i // 3) % 2 == 0 else 440
        else:
            x = 1000 if (i // 6) % 2 == 0 else 0
        frame = move(x)
        for sock, _ in clients[1:moving]:
            await sock.send(frame)

    async def interact(i):
        for j, (sock, _) in enumerate(clients[1:], 1):
            if mode == "place":
                await sock.send(codec.encode('place') if codec else bytes([3]) if compact else '{"type":"place"}')
            else:
                # Attack in the same room. Never target the latency probe.
                target = j + args.rooms if j + args.rooms < players else j - args.rooms
                if target > 0:
                    enemy = clients[target][1]
                    await sock.send(codec.encode("attack", target=enemy) if codec else
                                    struct.pack("<BI", 2, enemy) if compact
                                    else f'{{"type":"attack","target":{enemy}}}')

    async def probe(i):
        # One outstanding short move. The period sweeps across tick boundaries.
        if sample.pending:
            if clock() - sample.pending[1] > 3:
                raise RuntimeError("observer missed a move for 3 s")
            return
        x = 501 if len(sample.delays) % 2 == 0 else 500
        sample.pending = (x, clock())
        await clients[0][0].send(move(x))

    async def http(i):
        elapsed = await asyncio.to_thread(article, port)
        if sample.start <= clock() < sample.end:
            sample.http.append(elapsed)

    if moving:
        tasks.append(asyncio.create_task(periodic(.2, moves)))
    if mode in ("place", "fight"):
        tasks.append(asyncio.create_task(periodic(1, interact)))
    if args.http_rate:
        tasks.append(asyncio.create_task(periodic(1 / args.http_rate, http)))

    try:
        await asyncio.sleep(3)
        before = counters(server_proc)
        start_cpu = cpu(proc)
        sample.start = clock()
        sample.end = sample.start + args.seconds
        if moving:
            tasks.append(asyncio.create_task(periodic(.317, probe)))
        rss = 0
        while clock() < sample.end:
            for task in tasks:
                if task.done():
                    task.result()
            rss = max(rss, proc.memory_info().rss)
            await asyncio.sleep(min(.2, max(0, sample.end - clock())))
        after = counters(server_proc)
        used = cpu(proc) - start_cpu
        duration = clock() - sample.start
        for task in tasks:
            if task.done():
                task.result()
        if (moving and not sample.delays) or (args.http_rate and not sample.http):
            raise RuntimeError("missing responses")
        traffic = {}
        if before and after:
            tx, rx, accepted = (b - a for a, b in zip(before, after))
            traffic = dict(server_tx_mbps=round(tx * 8 / duration / 1e6, 5),
                           server_rx_mbps=round(rx * 8 / duration / 1e6, 5),
                           server_tx_bytes=tx, server_rx_bytes=rx, accepted=accepted)
        return dict(mode=mode, protocol=args.protocol, players=players, movers=moving, rooms=len(rooms),
                    hz=args.hz, seconds=args.seconds, http_count=len(sample.http),
                    cpu_core_pct=round(used * 100 / duration, 2),
                    peak_rss_mib=round(rss / 2**20, 2),
                    **traffic, ws_payload_mbps=round(sample.rx * 8 / args.seconds / 1e6, 5),
                    messages=sample.messages, hits=sample.hits, objects=sample.added,
                    samples=len(sample.delays), move_p50=percentile(sample.delays, 50),
                    move_p95=percentile(sample.delays, 95), move_max=percentile(sample.delays, 100),
                    gap_p95=percentile(sample.gaps, 95), gap_max=percentile(sample.gaps, 100),
                    http_p50=percentile(sample.http, 50),
                    http_p95=percentile(sample.http, 95), http_max=percentile(sample.http, 100))
    finally:
        for task in tasks:
            task.cancel()
        await asyncio.gather(*tasks, return_exceptions=True)
        await asyncio.gather(*(sock.close() for sock, _ in clients))


async def run(args, mode):
    with tempfile.TemporaryDirectory(prefix="innk-world-") as tmp:
        directory = Path(tmp)
        with server(args, directory, mode) as (proc, port, rooms):
            async with contextlib.AsyncExitStack() as stack:
                result = await measure(args, mode, proc, port, rooms, stack)
            if mode in ("fight", "place"):
                await asyncio.sleep(.4)
                path = directory / "stats.sqlite3.world.sqlite3"
                if not path.exists():
                    path = directory / "stats.sqlite3"
                with contextlib.closing(sqlite3.connect(path)) as db:
                    rows = db.execute("SELECT objects FROM world_state").fetchall()
                    if not result["objects"] or not any(json.loads(row[0]) for row in rows):
                        raise RuntimeError("no persisted objects")
            return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    binary = parser.add_mutually_exclusive_group()
    binary.add_argument("--exe", type=Path, help="use an existing regular binary without socket counters")
    binary.add_argument("--meter", type=Path, help="use an existing release test binary with socket counters")
    parser.add_argument("--protocol", choices=["schema", "compact", "json"], default="schema")
    parser.add_argument("--players", type=int, default=100, help="total WebSocket clients (100)")
    parser.add_argument("--rooms", type=int, default=1, help="evenly split players into rooms (1)")
    parser.add_argument("--hz", type=int, default=10, help="server tick rate (10)")
    parser.add_argument("--seconds", type=int, default=15, help="seconds per mode, excluding warmup (15)")
    parser.add_argument("--posts", type=int, default=300, help="generated articles (300)")
    parser.add_argument("--http-rate", type=int, default=0, help="target article reads per second (0)")
    parser.add_argument("--modes", nargs="+", choices=["off", "http", "idle", "light", "move", "turn", "place", "fight"],
                        default=["idle", "light", "move", "place", "fight"],
                        help="off: disabled, http: enabled with no clients, idle: no moves, light: 10%% moving, "
                             "move: all moving, turn: change direction 5 times per second, "
                             "place/fight: also interact once per second")
    args = parser.parse_args()
    if not (2 <= args.players <= 256 and 1 <= args.rooms <= min(16, args.players // 2)
            and 5 <= args.hz <= 30 and 5 <= args.seconds and args.posts >= 1
            and 0 <= args.http_rate <= 100):
        parser.error("check players (2..256), rooms (at least two clients/room), Hz, seconds, posts or request rate")
    if {"off", "http"}.intersection(args.modes) and not args.http_rate:
        parser.error("off and http modes require --http-rate")
    if "fight" in args.modes and args.players < 3:
        parser.error("fight requires at least two fighters and one latency probe")
    if not args.exe:
        args.meter = args.meter.resolve() if args.meter else metered_binary()
    for mode in args.modes:
        print(json.dumps(asyncio.run(run(args, mode))), flush=True)
