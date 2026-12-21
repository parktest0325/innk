"""B111–B134. Public gameplay commands against an isolated stock village."""

import argparse
import math
import os
import tempfile
import time
from collections import Counter
from contextlib import ExitStack, contextmanager
from pathlib import Path

from test_sidewalk import ROOT, site
from test_world import server
from websockets.sync.client import connect
from world_codec import WorldCodec


@contextmanager
def village(binary, *, seed=None, scene=None):
    """Optional test setup runs once when a player joins the temporary copy.
    There are no fixture commands or debug flags in the shipped world.
    """
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        config, origin = site(folder)
        if seed is not None or scene:
            script = folder / "themes/sidewalk/server/world.lua"
            body = script.read_text(encoding="utf8")
            if scene:
                marker = "\n        reset(p,now)"
                assert body.count(marker) == 1
                body = body.replace(marker, marker + "\n        " + scene)
            if seed is not None:
                body = f"math.randomseed({int(seed)})\n" + body
            script.write_bytes(body.encode())
        with server(binary, config, origin, cwd=folder):
            yield origin


# B125, B134. Only pane and door status may change.
def building_geometry(codec):
    return {i: r for i, r in codec.state.items() if r["kind"] == "building"}


def check_geometry(homes, msg):
    for e in msg["entities"]:
        assert e["kind"] not in {"lot", "fixture"}
        if e["kind"] == "building":
            assert 0 <= e["glass"] <= 3
            assert 0 <= e["wood"] <= 5 and (e["open"] or e["wood"])
            assert e == dict(homes[e["id"]], glass=e["glass"], wood=e["wood"], open=e["open"])


class Peer:
    def __init__(self, origin):
        self.sock = connect(
            origin.replace("http:", "ws:") + "/_world/town",
            origin=origin,
            subprotocols=["innk.world.v2"],
            proxy=None,
            close_timeout=1,
            max_queue=256,
        )
        self.codec = WorldCodec(self.sock.recv(timeout=5))
        frame = self.sock.recv(timeout=5)
        self.size = len(frame)
        msg = self.codec.read(frame)
        assert not msg["events"]
        self.id = msg["id"]
        self.rows = self.codec.state
        self.homes = building_geometry(self.codec)

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.sock.close()

    @property
    def me(self):
        return self.rows[self.id]

    def of(self, kind):
        return [o for o in self.rows.values() if o["kind"] == kind]

    def send(self, name, **values):
        self.sock.send(self.codec.encode(name, **values))

    def recv(self, timeout=5):
        packet = self.sock.recv(timeout=timeout)
        msg = self.codec.read(packet)
        check_geometry(self.homes, msg)
        return msg

    def wait(self, check, timeout=6):
        end = time.monotonic() + timeout
        while not check():
            self.recv(max(0.01, end - time.monotonic()))
            if time.monotonic() > end:
                raise TimeoutError(self.me)

    def event(self, kind, timeout=5, **fields):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            for ev in self.recv(max(0.01, end - time.monotonic()))["events"]:
                if ev["type"] == kind and all(ev.get(k) == v for k, v in fields.items()):
                    return ev
        raise TimeoutError((kind, fields, self.me))

    def go(self, x, y, timeout=6):
        self.send("go", x=x, y=y)
        self.wait(
            lambda: (
                not self.me["vx"] and not self.me["vy"] and math.hypot(self.me["x"] - x, self.me["y"] - y) < 2
            ),
            timeout,
        )

    def denied(self, reason):
        return self.event("denied", player=self.id, reason=reason)


def distance(a, b):
    return math.hypot(a["x"] - b["x"], a["y"] - b["y"])


def inventory(binary):
    """B111, B113. Two people, one bat. A later join sees the same outcome."""
    with village(binary) as origin, Peer(origin) as a, Peer(origin) as b:
        a.wait(lambda: b.id in a.rows)
        counts = Counter(row["kind"] for row in a.rows.values())
        assert counts["infected"] == 29 and counts["supply"] == 57 and counts["relay"] == 1
        assert counts["fixture"] == 215 and counts["building"] == 35 and a.size < 8192
        assert len(a.codec.encode("shove", target=0)) == 5
        assert len(a.codec.encode("consume", item=1)) == 2
        with Peer(origin) as c:
            c.go(40, -40)
            start = distance(a.me, b.me)
            a.send("shove", target=b.id)
            hit = a.event("impact", actor=a.id, target=b.id, move=1)
            assert b.event("impact", actor=a.id) == hit
            assert hit["damage"] == 0 and 83 <= hit["energy"] <= 86
            assert a.rows[b.id] == b.me and b.me["hp"] == 100
            assert 36 < distance(a.me, b.me) - start < 40
            # B126. A third person is ready but the target is protected.
            old = b.me.copy()
            c.send("shove", target=b.id)
            c.denied(17)
            assert c.rows[b.id] == old
        b.go(0, 0)
        time.sleep(0.86)
        bat = min(a.of("supply"), key=lambda o: distance(a.me, o))["id"]
        assert a.rows[bat]["item"] == 4
        for p in (a, b):
            p.send("take", target=bat)
        success = a.event("field", code=1, target=bat)
        b.event("field", code=1, target=bat)
        winner, other = (a, b) if success["actor"] == a.id else (b, a)
        assert winner.me["gear"] == 12 << 12 and other.me["gear"] == 0
        assert a.rows[bat]["amount"] == b.rows[bat]["amount"] == 0
        with Peer(origin) as late:
            assert late.rows[bat]["amount"] == 0
            assert late.rows[winner.id]["gear"] == 12 << 12
        time.sleep(0.27)
        winner.send("drop", item=4)
        gift = other.event("field", actor=winner.id, code=2)["target"]
        assert other.rows[gift]["amount"] == 12 and other.rows[winner.id]["gear"] == 0
        other.send("take", target=gift)
        other.event("field", target=gift, code=1)
        assert gift not in other.rows and other.me["gear"] == 12 << 12
        remote = next(o for o in other.of("supply") if o["item"] == 5)
        time.sleep(0.24)
        other.send("take", target=remote["id"])
        other.denied(6)
        assert other.rows[remote["id"]]["amount"] == 1
        time.sleep(0.24)
        other.send("strike", target=winner.id)
        other.denied(6)
        assert other.rows[winner.id]["hp"] == 100
        print(f"B111/B113: {a.size} B, shared bat, race, late arrival, gift, shove, no PvP damage")


def combat(binary):
    """B112–B114. B126. Meet a pursuer, then use a found bat to repel a pursuer."""
    with village(binary) as origin, Peer(origin) as p, Peer(origin) as observer:
        bat = min(p.of("supply"), key=lambda o: distance(p.me, o))["id"]
        p.send("take", target=bat)
        p.event("field", code=1)
        z = next(z["id"] for z in p.of("infected") if z["x"] == -60 and z["y"] == -860)
        p.go(-60, -440)
        p.wait(lambda: p.rows[z]["mode"] == 1 and distance(p.me, p.rows[z]) <= 163)
        assert p.rows[z]["focus"] == 0
        d = distance(p.me, p.rows[z])
        p.send("shove", target=z)
        p.event("impact", target=z, move=1)
        assert p.rows[z]["mode"] not in (2, 4, 11) and d - 5 <= distance(p.me, p.rows[z]) <= d + 48
        observer.event("impact", target=z, move=1)
        assert p.rows[z] == observer.rows[z]
        time.sleep(0.83)
        assert p.me["hp"] == 100
        for remaining in (23, 0):
            p.send("strike", target=z)
            p.event("wind", actor=p.id, target=z, move=3)
            assert p.rows[z]["hp"] == (60 if remaining == 23 else 23)
            p.event("impact", target=z, move=3)
            assert p.rows[z]["hp"] == remaining
            if remaining:
                time.sleep(0.87)
        assert p.me["gear"] == 10 << 12 and p.me["kills"] == 1
        observer.wait(lambda: observer.rows[z]["mode"] == 5)
        assert observer.rows[p.id]["kills"] == 1
        assert len(p.of("supply")) == 58
        print("B112/B113/B114: chase, no tell, shove, two hits, durability, salvage, observer")


def consumables(binary):
    """B111, B112, B114, B138. One controlled claw after the alarm expires."""
    # Isolate the full recovery case from multiple bites during the escape.
    # b138_first_aid_caps_below_full_health also checks the 45 HP ceiling.
    with village(binary, seed=2) as origin, Peer(origin) as p:

        def item_at(n, x):
            return next(row["id"] for row in p.of("supply") if row["item"] == n and row["x"] == x)

        def take(n, x, y):
            p.go(x, y)
            p.send("take", target=item_at(n, x))
            p.event("field", actor=p.id, code=1, value=n)

        p.send("sneak", enabled=True)
        take(1, 275, 256)
        time.sleep(0.25)
        p.send("consume", item=1)
        p.denied(10)
        assert p.me["hp"] == 100 and p.me["gear"] == 9
        p.go(0, 0)
        take(2, -380, -107)
        p.go(0, 0)
        p.send("sneak", enabled=False)
        p.send("strike", target=0)
        miss = p.event("impact", move=2, actor=p.id, target=0)
        assert miss["energy"] == 93
        # A miss costs too little to need a drink after its cooldown. Push a
        # partner instead to exercise a real recovery while the bar is low.
        with Peer(origin) as visitor:
            p.wait(lambda: visitor.id in p.rows)
            time.sleep(0.99)
            p.send("shove", target=visitor.id)
            p.event("impact", move=1, actor=p.id, target=visitor.id)
            time.sleep(0.82)
            p.send("consume", item=2)
            assert 1 <= p.event("field", code=4, actor=p.id)["value"] <= 13
            assert p.me["gear"] == 1
        take(3, 205, -554)
        assert p.me["gear"] == 257
        time.sleep(0.25)
        p.send("consume", item=3)
        alarm = p.event("field", actor=p.id, code=5)["target"]
        assert p.rows[alarm]["item"] == 8
        assert p.me["gear"] == 1
        p.wait(lambda: any(z["mode"] == 6 for z in p.of("infected")))
        time.sleep(0.25)
        p.send("take", target=alarm)
        p.denied(5)
        p.go(0, 0)
        p.wait(lambda: alarm not in p.rows, timeout=9)
        # B128. A ringing clock diverts a known pursuer temporarily.
        p.wait(lambda: any(z["mode"] == 1 for z in p.of("infected")))
        p.wait(lambda: p.me["hp"] < 100, timeout=12)
        # B127. A second attacker can scratch while the first still has a
        # firm grip. One push suffices only if the holder already bit us.
        for _ in range(3):
            if p.me["pose"] != 1:
                break
            holder = p.me["link"]
            p.send("shove", target=0)
            p.event("impact", actor=p.id, target=holder, move=1)
            time.sleep(0.85)
        assert p.me["pose"] == 0 and p.me["hp"] > 0
        p.send("consume", item=1)
        heal = p.event("field", code=3, actor=p.id)
        assert 1 <= heal["value"] <= 45 and (p.me["hp"], p.me["gear"]) == (100, 0), (heal, p.me)
        time.sleep(0.25)
        p.send("consume", item=10)
        p.denied(9)
        print("B111/B112/B114: full, drink, 7 s lure, expiry, healing and invalid tool")


def moving_arrival(binary):
    """B102/B116. A late snapshot includes quiet steps, no extra global update."""
    with village(binary) as origin, Peer(origin) as walker:
        walker.send("go", x=0, y=-1820)
        walker.wait(lambda: walker.me["vy"] == -460)
        last = walker.me["y"]
        time.sleep(0.26)
        with Peer(origin) as newcomer:
            seen = newcomer.rows[walker.id]
            assert seen["vy"] == -460 and seen["y"] < last - 40, (seen, last)
            walker.wait(lambda: newcomer.id in walker.rows)
            assert walker.me["y"] == last
            walker.send("rest")
            walker.wait(lambda: walker.me["vy"] == 0)
            newcomer.wait(lambda: newcomer.rows[walker.id]["vy"] == 0)
            assert newcomer.rows[walker.id] == walker.me
            walker.wait(lambda: all(z["mode"] in (0, 5) for z in walker.of("infected")))
            print("B102/B116: precise mid-run welcome, no redundant broadcast, paused pursuit")


def rally(binary):
    """B119. No sender or location in the client command, and no history."""
    with village(binary) as origin, Peer(origin) as a, Peer(origin) as b:
        assert len(a.codec.encode("rally")) == 1
        a.send("rally")
        place = b.event("rally", actor=a.id)
        assert (place["x"], place["y"], place["room"], place["context"]) == (0, 0, 0, 0)
        a.send("rally")
        a.send("say", message="ok")
        seen = False
        while not seen:
            for e in b.recv()["events"]:
                assert e["type"] != "rally"
                if e["type"] == "chat" and e["speaker"] == a.id:
                    seen = True
        # No transient records should be replayed to a new visitor.
        with Peer(origin) as c:
            assert not c.of("rally")
            b.go(-60, -560)
            b.send("rally")
            point = c.event("rally", actor=b.id)
            assert (point["context"], point["x"], point["y"]) == (1, -60, -560)
        print("B119: single-byte signal, server position, danger, cooldown, chat and fresh welcome")


def door_crowd(binary):
    """B134. Simultaneous first actions, occupancy and every threshold at capacity."""
    # Only this throwaway copy puts newcomers by the 35 doors. Nobody
    # has sent walk/go yet. Link carries the assigned entrance for setup.
    setup = """
        for _,z in ipairs(pack) do z.wait=300 end
        local n=p.id%35
        for id,r in pairs(rooms) do
            if n==0 then
                local g=r.entrance.street
                p.x,p.y=g.x,g.y
                world.set(p.id,{link=id})
                break
            end
            n=n-1
        end"""
    with village(binary, seed=7, scene=setup) as origin, ExitStack() as stack:
        group = [stack.enter_context(Peer(origin)) for _ in range(100)]
        rooms = {p.id: p.me["link"] for p in group}
        assert Counter(Counter(rooms.values()).values()) == {3: 30, 2: 5}

        def request(name, **fields):
            for peer in group:
                peer.send(name, target=rooms[peer.id], **fields)

        def verify(opened, inside):
            for peer in group:
                peer.wait(
                    lambda p=peer: (
                        all(p.rows[r]["open"] == opened and p.rows[r]["wood"] == 5 for r in p.homes)
                        and all(
                            i in p.rows
                            and p.rows[i]["room"] == (r if inside else 0)
                            and not p.rows[i]["vy"]
                            and not p.rows[i]["vx"]
                            for i, r in rooms.items()
                        )
                    )
                )
            time.sleep(0.34)  # Wait for the latch before closing again.

        for leg in range(4):
            inside = bool(leg % 2)
            request("door", open=True)
            verify(True, inside)
            if leg == 0:
                first = group[0]
                door = rooms[first.id]
                other = next(p for p in group[1:] if rooms[p.id] == door)
                b = first.rows[door]
                first.go(
                    b["x"] + (b["w"] if b["side"] else b["door"]),
                    b["y"] + (b["door"] if b["side"] else b["d"]),
                )
                other.send("door", target=door, open=False)
                other.denied(27)
                assert other.rows[door]["open"]
            request("use", leave=inside)
            verify(True, not inside)
            request("door", open=False)
            verify(False, not inside)
        assert all(p.me["hp"] == 100 and not p.me["room"] for p in group)
        print("B134: 100 observers, 35 doors, 400 crossings, 800 latch intents, occupied threshold protected")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    parser.add_argument("--door-crowd", action="store_true", help="Run the B134 100-player door test only")
    args = parser.parse_args()
    binary = args.binary.resolve()
    if args.door_crowd:
        door_crowd(binary)
        return
    inventory(binary)
    combat(binary)
    consumables(binary)
    moving_arrival(binary)
    rally(binary)


if __name__ == "__main__":
    main()
