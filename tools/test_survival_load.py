"""B111–B130. Mixed play, fan-out and convergence on a throwaway loopback server."""

import argparse
import asyncio
import math
import os
from collections import Counter
from contextlib import AsyncExitStack
from pathlib import Path
from random import Random
from time import perf_counter

from test_sidewalk import ROOT
from test_survival import building_geometry, check_geometry, village
from websockets.asyncio.client import connect
from world_codec import WorldCodec


def beside(o, p):
    return not o["room"] and abs(o["x"] - p["x"]) < 134 and abs(o["y"] - p["y"]) < 134


def checked(codec, count):
    """Snapshot at a shared marker. Clock age is local to each welcome."""
    snapshot = {n: r for n, r in codec.state.items() if r["kind"] != "sky"}
    kinds = Counter(r["kind"] for r in snapshot.values())
    assert kinds["player"] == count and kinds["building"] == 35 and 29 <= kinds["infected"] <= 129
    assert len(snapshot) - count <= 611 and 57 <= kinds["supply"] <= 75
    for row in snapshot.values():
        k = row["kind"]
        if k == "player":
            gear = row["gear"]
            assert 0 <= row["hp"] <= 100 and gear >> 12 <= 12 and gear & 7 <= 4 and (gear >> 4) & 15 <= 4
            # B126–B130. No attack countdown or predicted target on the wire.
            assert 0 <= row["pose"] <= 7
            if row["pose"] == 1:
                holder = snapshot[row["link"]]
                assert holder["mode"] == 10 and holder["focus"] == row["id"]
            if row["pose"] == 7:
                assert not row["hp"] and row["virus"]
            # B123, B124. Only untreated wounds can carry local
            # inflammation. Systemic infection and vials are independent.
            assert row["body"] < 1 << 24 and row["vials"] <= 2 and (row["virus"] & 127) <= 121
            assert all(
                (row["body"] >> shift & 15) in (0, 1, 2, 3, 5, 6, 7, 9, 10, 11) for shift in range(0, 24, 4)
            )
        if k == "building":
            assert 0 <= row["glass"] <= 3 and (row["sill"] & 127)  # B125
            assert 0 <= row["wood"] <= 5 and (row["open"] or row["wood"])  # B134
        if k == "infected":
            assert row["hp"] <= (0, 60, 42, 105, 68, 60)[row["breed"]]
            assert 0 <= row["mode"] <= 13 and row["mode"] != 2
            assert (row["mode"] == 5) == (row["hp"] == 0)
    return snapshot


# B115, B121. Assemble the first broadcast on the same public socket.
# The other visitors stay passive until the defence starts, then everyone
# plays. No additional control port, test-only actions or patched maps.
async def prepare(observer, peer, send, connected):
    sock, uid = peer
    stock = {
        o["item"]: o["id"] for o in observer.state.values() if o["kind"] == "supply" and 5 <= o["item"] <= 7
    }

    async def until(ready):
        async with asyncio.timeout(10):
            while not ready():
                connected()
                assert observer.state[uid]["hp"], "collector fell"
                await asyncio.sleep(0.025)

    async def go(x, y):
        await send(sock, "go", x=x, y=y)

        def arrived():
            p = observer.state[uid]
            return not p["vx"] and not p["vy"] and (p["x"], p["y"]) == (x, y)

        try:
            await until(arrived)
        except TimeoutError as exc:
            raise AssertionError((x, y, observer.state[uid])) from exc

    # B128, B137. Keep the real collector outside the patrol's
    # forward cone and the hearing radius on both legs.
    await send(sock, "sneak", enabled=True)
    for item, points, door in [
        (5, [(-320, -367), (-770, -481)], (-770, -531)),
        (6, [(-410, 785)], (-556, 785)),
        (7, [(289, -362), (425, -600), (950, -600), (1985, -600)], (1985, -621)),
    ]:
        obj = stock[item]
        room = observer.state[obj]["room"]
        for point in points:
            await go(*point)
        await go(*door)
        await send(sock, "use", target=room, leave=False)

        def landed():
            p = observer.state[uid]
            return not p["vx"] and not p["vy"]

        await until(lambda room=room: observer.state[uid]["room"] == room and landed())
        await send(sock, "take", target=obj)
        await until(lambda obj=obj: not observer.state[obj]["amount"])
        await send(sock, "use", target=room, leave=True)
        await until(lambda: not observer.state[uid]["room"] and landed())
        for point in reversed(points):
            await go(*point)
        await go(0, 0)
    relay = next(o for o in observer.state.values() if o["kind"] == "relay")
    assert relay["parts"] == 7
    await go(relay["x"], relay["y"])
    print("B115: collected all three parts, starting broadcast", flush=True)


async def run(origin, count, duration, broadcast=False, turns=False):
    peers = []
    readers = []
    checkpoints = {}
    seen = Counter()
    traffic = Counter()
    sent = Counter()
    waiting = {}
    delays = []
    rnd = Random(111119)
    begin = "한빛동 출발"
    end = "한빛동 종료"

    async def read(sock, codec, which):
        homes = building_geometry(codec) if codec else {}
        while True:
            frame = await sock.recv()
            traffic["received"] += len(frame)
            traffic["messages"] += 1
            traffic["largest"] = max(traffic["largest"], len(frame))
            if codec is None:
                continue
            msg = codec.read(frame)
            check_geometry(homes, msg)
            for row in msg["entities"]:
                if row["kind"] == "infected":
                    assert row["mode"] != 2
                if not which and row["kind"] == "player" and row["pose"]:
                    seen["pose_" + str(row["pose"])] += 1
                if not which and row["kind"] == "relay":
                    seen["stage_" + str(row["stage"])] += 1
            for e in msg["events"]:
                # B119. Time an existing rally, not a separate ping. Use
                # the same observer and exclude its own looped-back calls.
                if which == count - 1 and e["type"] == "rally" and e["actor"] in waiting:
                    delays.append((perf_counter() - waiting.pop(e["actor"])) * 1000)
                if which == 0:
                    seen[e["type"]] += 1
                    if e["type"] == "impact":
                        seen["move_" + str(e["move"])] += 1
                    if e["type"] == "field":
                        seen["action_" + str(e["code"])] += 1
                if e["type"] == "chat" and e["message"] in {begin, end}:
                    checkpoints[which, e["message"]] = checked(codec, count)

    async with AsyncExitStack() as stack:
        for i in range(count):
            sock = await stack.enter_async_context(
                connect(
                    origin.replace("http:", "ws:") + "/_world/town",
                    origin=origin,
                    subprotocols=["innk.world.v2"],
                    proxy=None,
                    close_timeout=1,
                    max_queue=128,
                )
            )
            codec = WorldCodec(await asyncio.wait_for(sock.recv(), 6))
            uid = codec.read(await asyncio.wait_for(sock.recv(), 6))["id"]
            if i == 0:
                observer = codec
            peers.append((sock, uid))
            client = codec if i in {0, count - 1} else None
            readers.append(asyncio.create_task(read(sock, client, i)))

        def connected():
            for reader in readers:
                if reader.done():
                    reader.result()
                    raise AssertionError("unexpected disconnection")

        async def send(sock, name, **kwargs):
            frame = observer.encode(name, **kwargs)
            await sock.send(frame)
            sent[name] += 1
            traffic["sent"] += len(frame)

        async def checkpoint(label):
            await send(peers[0][0], "say", message=label)
            async with asyncio.timeout(6):
                while (0, label) not in checkpoints or (count - 1, label) not in checkpoints:
                    connected()
                    await asyncio.sleep(0.05)
            a = checkpoints[0, label]
            b = checkpoints[count - 1, label]
            assert a == b, [(n, a.get(n), b.get(n)) for n in a.keys() | b.keys() if a.get(n) != b.get(n)][:5]

        try:
            if turns:
                # B130. Let the actual two-minute infection run. A synthetic
                # start wound is the only fixture in this variant.
                print(f"B130: waiting for {count} infections", flush=True)
                async with asyncio.timeout(134):
                    while any(observer.state.get(uid, {}).get("pose") != 7 for _, uid in peers):
                        connected()
                        await asyncio.sleep(0.1)
                fallen = checked(observer, count)
                bodies = {fallen[uid]["link"] for _, uid in peers}
                assert len(bodies) == count and all(fallen[n]["breed"] == 5 for n in bodies)
                assert all(fallen[uid]["virus"] == 129 for _, uid in peers)
                await asyncio.sleep(4.3)
                for sock, _ in peers:
                    await send(sock, "recover")
                async with asyncio.timeout(6):
                    while any(not observer.state[uid]["hp"] for _, uid in peers):
                        connected()
                        await asyncio.sleep(0.05)
                assert all(observer.state[b]["hp"] == 60 and observer.state[b]["mode"] == 0 for b in bodies)
                print(
                    f"B130: {len(bodies)} AI and {count} restarted visitors, peak update {traffic['largest']} B",
                    flush=True,
                )
            if broadcast:
                await prepare(observer, peers[0], send, connected)
            await checkpoint(begin)
            start = perf_counter()
            next_report = start + 30
            traffic.clear()
            sent.clear()
            if broadcast:
                await send(peers[0][0], "signal")
                async with asyncio.timeout(3):
                    while not seen["stage_1"]:
                        connected()
                        await asyncio.sleep(0.025)
            turn = 0
            while perf_counter() - start < duration:
                connected()
                rows = observer.state
                things = [
                    o
                    for o in rows.values()
                    if o["kind"] == "supply" and o["amount"] and o["item"] not in (8, 10)
                ]
                for i, (sock, uid) in enumerate(peers):
                    if i % 2 != turn % 2:
                        continue
                    p = rows[uid]
                    if not p["hp"]:
                        if (turn - i) % 16 == 0:
                            await send(sock, "recover")
                        continue
                    if p["pose"] == 1 and i % 3:
                        await send(sock, "shove", target=0)
                        continue
                    # Epochs differ per visitor. Turn back near the edges of the main square.
                    if (turn - i) % 8 == 0 or turn < 2:
                        x = p["x"]
                        y = p["y"]
                        sx = x - y
                        sy = x + y
                        h = -int(math.copysign(1, sx)) if abs(sx) > 1850 else rnd.choice([-1, 0, 1])
                        v = -int(math.copysign(1, sy)) if abs(sy) > 1700 else rnd.choice([-1, 0, 1])
                        await send(sock, "walk", horizontal=h, vertical=v)
                    if (turn - i) % 100 == 16:
                        if i != count - 1:
                            assert uid not in waiting
                            waiting[uid] = perf_counter()
                        await send(sock, "rally")
                    if (turn - i) % 66 == 24:
                        await send(sock, "sneak", enabled=not p["gear"] & 8)
                    if (turn + i) % 4:
                        continue

                    gear = p["gear"]
                    near = next((o for o in things if beside(o, p)), None)
                    if gear & 7 and p["hp"] < 62:
                        await send(sock, "consume", item=1)
                    elif gear & 0x300:
                        await send(sock, "consume", item=3)
                    elif gear & 0xC00:
                        await send(sock, "consume", item=9)
                    elif gear & 0xF0:
                        await send(sock, rnd.choice(["consume", "drop"]), item=2)
                    elif near and rnd.random() < 0.8:
                        await send(sock, "take", target=near["id"])
                    else:
                        await send(sock, "strike" if rnd.random() < 0.65 else "shove", target=0)
                turn += 1
                if perf_counter() > next_report:
                    print(
                        f"B116: {turn} steps, {sum(sent.values())} commands, {seen['impact']} impacts",
                        flush=True,
                    )
                    next_report += 30
                await asyncio.sleep(0.19)
            elapsed = perf_counter() - start
            results = traffic.copy()
            commands = sum(sent.values())
            for sock, _ in peers:
                await send(sock, "rest")
            await asyncio.sleep(0.65)
            await checkpoint(end)
            connected()
            assert seen["rally"] and seen["impact"] and seen["move_1"]
            assert not waiting and delays
            delays.sort()
            print(
                f"B119: {len(delays)} calls to last peer, "
                f"p50 {delays[math.ceil(0.50 * len(delays)) - 1]:.2f} ms, "
                f"p95 {delays[math.ceil(0.95 * len(delays)) - 1]:.2f} ms, "
                f"p99 {delays[math.ceil(0.99 * len(delays)) - 1]:.2f} ms, "
                f"max {delays[-1]:.2f} ms"
            )
            assert not any(observer.state[uid]["vx"] or observer.state[uid]["vy"] for _, uid in peers)
            print(
                f"B111-B134: {count} peers for {elapsed:.1f}s, {commands} commands, "
                f"{results['received'] / elapsed:.0f} B/s aggregate game payload, two matching observers"
            )
            print(
                f"B116: inbound {results['sent'] / elapsed:.0f} B/s, "
                f"outbound {results['messages'] / elapsed / count:.2f} messages/s/peer, "
                f"largest update {results['largest']} B"
            )
            if broadcast:
                assert seen["stage_1"] and (seen["stage_2"] or seen["stage_3"])
            print("Events at first peer", dict(seen))
        finally:
            for reader in readers:
                reader.cancel()
            await asyncio.gather(*readers, return_exceptions=True)
            await asyncio.gather(*(s.close() for s, _ in peers), return_exceptions=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    parser.add_argument("--players", type=int, default=100, choices=range(2, 101), metavar="2..100")
    parser.add_argument("--seconds", type=int, default=30)
    parser.add_argument("--broadcast", action="store_true", help="Also play a 30-second radio defence")
    parser.add_argument(
        "--turns",
        action="store_true",
        help="Start bitten and wait for the full 120 s incubation before exercising the room",
    )
    args = parser.parse_args()
    if args.broadcast and args.turns:
        parser.error("choose one starting scenario")
    if args.broadcast and args.seconds < 35:
        parser.error("allow at least 35 seconds for a broadcast")
    if args.seconds < 5:
        parser.error("--seconds needs at least 5 seconds to exercise the input mix")
    with village(args.binary.resolve(), scene="care.injure(p,3,now)" if args.turns else None) as origin:
        asyncio.run(run(origin, args.players, args.seconds, args.broadcast, args.turns))


if __name__ == "__main__":
    main()
