"""B101. Run the same release against an unrelated 3-D schema in a temporary site."""
import argparse
import contextlib
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import time

from playwright.sync_api import sync_playwright
from websockets.sync.client import connect

from test_world import server
from world_codec import WorldCodec


ROOT = Path(__file__).resolve().parents[1]


def site(directory):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    origin = f"http://127.0.0.1:{port}"
    shutil.copytree(ROOT / "themes/default", directory / "themes/default")
    shutil.copytree(ROOT / "examples/world/content", directory / "content")
    theme = directory / "themes/flight"
    shutil.copytree(ROOT / "tools/fixtures/world-v2", theme)
    (theme / "theme.toml").write_text("extends_default = true\n", encoding="utf8")
    config = directory / "config.toml"
    config.write_text(f"""
listen = "127.0.0.1:{port}"
base_url = "{origin}"
site_title = "B101"
content_dir = "content"
database = "test.sqlite3"
theme = "flight"
hot_reload = false
[world]
enabled = true
allow_scripts = true
rooms = ["sky", "sea"]
max_players = 4
tick_rate = 15
max_entities = 10
""", encoding="utf8")
    return config, origin


def receive(sock, codec, predicate):
    deadline = time.monotonic() + 6
    while True:
        packet = codec.read(sock.recv(timeout=max(0, deadline - time.monotonic())))
        if predicate(packet):
            return packet


@contextlib.contextmanager
def peer(origin, room):
    with connect(origin.replace("http:", "ws:") + "/_world/" + room, origin=origin,
                 subprotocols=["innk.world.v2"], compression=None, proxy=None, close_timeout=1) as sock:
        codec = WorldCodec(sock.recv(timeout=4))
        assert codec.schema["tick_rate"] == 7
        assert [item["name"] for item in codec.schema["commands"]] == ["fly", "reset", "signal", "toggle"]
        welcome = codec.read(sock.recv(timeout=4))
        yield sock, codec, welcome


def exercise(page, origin):
    page.goto(origin)
    return page.evaluate("""async () => {
        const {WorldCodec,protocol}=await import('/_world/client.js');
        const socket=new WebSocket('ws://'+location.host+'/_world/sky',protocol);
        window.flight=socket;
        socket.binaryType='arraybuffer';
        const codec=new WorldCodec();
        const packets=[];
        let actor;
        const result=await new Promise((resolve,reject)=>{
            const timeout=setTimeout(()=>reject(new Error('no schema update')),6000);
            socket.onmessage=e=>{
                try {
                    const p=codec.decode(e.data);
                    if(p.type==='schema')return;
                    packets.push(p);
                    if(p.type==='welcome'){
                        actor=p.id;
                        for(const bad of [
                            {type:'fly',x:1,y:2}, {type:'fly',x:1,y:2,z:65536},
                            {type:'toggle',ready:1}, {type:'reset',id:123}, {type:'unknown'},
                            {type:'signal',power:1,altitude:0,heading:Infinity,offset:0}
                        ]){
                            let ok=false;
                            try{codec.encode(bad);}catch(_){ok=true;}
                            if(!ok)throw new Error('accepted an invalid command');
                        }
                        const move=codec.encode({type:'fly',x:3,y:620,z:65535});
                        if(move.byteLength!==7)throw new Error('3d size');
                        socket.send(move);
                    } else {
                        const self=p.entities.find(r=>r.id===actor);
                        if(self?.z===65535 && !self.ready){
                            self.z=0; // The renderer must not mutate the decoder baseline.
                            socket.send(codec.encode({type:'toggle',ready:true}));
                        }else if(self?.ready && self.energy===12){
                            if(self.z!==65535 || e.data.byteLength!==11)throw new Error('bad one-field delta');
                            socket.send(codec.encode({type:'signal',power:-8,altitude:-700,heading:0.25,offset:-140000}));
                        }
                        if(p.removed.length){
                            clearTimeout(timeout);
                            resolve({actor,packets});
                        }
                    }
                }catch(error){clearTimeout(timeout);reject(error);}
            };
        });
        return result;
    }""")


def wait_for_save(directory, expected):
    # The writer runs separately from the tick loop and coalesces snapshots.
    with contextlib.closing(sqlite3.connect(directory / "test.sqlite3.world.sqlite3")) as db:
        for _ in range(60):
            row = db.execute("SELECT objects FROM world_state WHERE room='sky'").fetchone()
            if row and json.loads(row[0]) == expected:
                return
            time.sleep(.05)
    raise TimeoutError("unexpected stored objects")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release" /
                        ("innk.exe" if os.name == "nt" else "innk"))
    parser.add_argument("--channel", default="chrome")
    binary_args = parser.parse_args()
    binary = binary_args.binary.resolve()
    with tempfile.TemporaryDirectory(prefix="innk-schema-") as tmp, sync_playwright() as pw:
        directory = Path(tmp)
        config, origin = site(directory)
        subprocess.run([binary, "check"], cwd=directory, check=True)
        assert not (directory / "test.sqlite3").exists()
        browser = pw.chromium.launch(channel=binary_args.channel, headless=True)
        with server(binary, config, origin, directory), peer(origin, "sky") as (sock, codec, first), \
                peer(origin, "sea") as (other, isolated, second):
            assert len(first["entities"]) == len(second["entities"]) == 1
            page = browser.new_page()
            demo = exercise(page, origin)
            actor = demo["actor"]
            evt = [{"type": "light", "by": actor, "level": -8}]
            assert any(p["events"] == evt for p in demo["packets"])
            update = receive(sock, codec, lambda p: bool(p["events"]))
            assert update["events"] == evt
            mark = next(r for r in update["entities"] if r["kind"] == "beacon")
            drone = next(r for r in update["entities"] if r["kind"] == "drone")
            assert (mark["power"], mark["altitude"], mark["heading"], mark["offset"]) == (-8, -700, .25, -140000)
            assert drone["owner"] == actor
            receive(sock, codec, lambda p: drone["id"] in p["removed"])
            assert codec.state[actor]["energy"] == 11 and codec.state[actor]["z"] == 65535
            other.send(isolated.encode("fly", x=5, y=6, z=7))
            receive(other, isolated, lambda p: isolated.state[second["id"]]["z"] == 7)
            assert list(isolated.state) == [second["id"]]
            page.close()
            receive(sock, codec, lambda p: actor in p["removed"])
            stored = {**mark, "id": mark["uid"]}
            del stored["uid"]
            wait_for_save(directory, [stored])
        browser.close()
        with server(binary, config, origin, directory), peer(origin, "sky") as (sock, codec, first):
            marks = [row for row in first["entities"] if row["kind"] == "beacon"]
            assert len(marks) == 1 and marks[0] == {**mark, "id": marks[0]["id"]}
            assert len(first["entities"]) == 2
            assert len(codec.encode("reset")) == 1
            sock.send(codec.encode("reset"))
            receive(sock, codec, lambda p: marks[0]["id"] in p["removed"])
            assert all(r["kind"] == "player" for r in codec.state.values())
            wait_for_save(directory, [])
        print("B101 OK: new 3D layout, 7-byte move, sparse update, signed data, NPC ticks, room isolation, persistence")


if __name__ == "__main__":
    main()
