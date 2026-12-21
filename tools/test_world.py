"""B96–B101. Browser interop, schema deltas, persistence and concurrent sockets."""
import argparse
import contextlib
import os
from pathlib import Path
import socket
import sqlite3
import subprocess
import tempfile
import time
import urllib.request

from playwright.sync_api import sync_playwright, expect


@contextlib.contextmanager
def server(binary, config, origin, cwd=None):
    with subprocess.Popen([binary, "serve", "--config", config], cwd=cwd,
                          creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0)) as process:
        try:
            for _ in range(100):
                if process.poll() is not None:
                    raise RuntimeError("world server exited")
                try:
                    with urllib.request.urlopen(origin, timeout=1) as response:
                        assert response.status == 200
                    break
                except OSError:
                    time.sleep(.1)
            else:
                raise TimeoutError(origin)
            yield
        finally:
            process.terminate()
            process.wait(timeout=5)


def wait(page, expression, timeout=7000):
    deadline = time.monotonic() + timeout / 1000
    while not page.evaluate(expression):
        if time.monotonic() >= deadline:
            raise TimeoutError(expression)
        page.wait_for_timeout(50)


def visit(browser, origin):
    page = browser.new_page(viewport={"width": 1140, "height": 880})
    page.set_default_timeout(7000)
    page.on("pageerror", lambda error: print("WebView error", error))
    page.add_init_script("""window.packets=[];
        const Native=WebSocket;
        window.WebSocket=class extends Native{
          constructor(...args){
            super(...args);
            window.testSocket=this;
            if (!window.capture) {
              window.capture=this;
              this.addEventListener('message',e=>{
                const msg=window.decodeWorld?window.decodeWorld(e.data):e.data;
                if(msg)window.packets.push(msg);
              });
            }
          }
        };""")
    page.goto(origin)
    page.evaluate("""async () => {
        const {gardenCodec}=await import('/assets/world.js');
        const {WorldCodec}=await import('/_world/client.js');
        window.WorldCodec=WorldCodec;
        window.decodeWorld=gardenCodec(new WorldCodec()).decode;
        window.packets=window.packets.map(decodeWorld).filter(Boolean);
    }""")
    wait(page, "window.packets.some(p=>p.type==='welcome')")
    assert page.evaluate("testSocket.protocol==='innk.world.v2'")
    return page


def demo(browser, origin, screenshot, database):
    first = visit(browser, origin)
    second = visit(browser, origin)
    assert first.evaluate("""async () => {
        const {advanceWorld}=await import('/assets/world.js');
        const p={x:10,y:30,hp:100,goalX:110,goalY:30,receivedAt:0};
        const people=new Map([[1,p]]);
        advanceWorld(people,100);
        if (p.x!==34) return false;
        advanceWorld(people,1000);
        return p.x===110 && p.y===30;
    }""")
    expect(first.locator("#status")).to_contain_text("2명")
    second.locator("#attack").click()
    wait(first, "packets.some(p=>p.hits?.length)")
    assert first.evaluate("packets.some(p=>p.players?.some(a=>a.hp===75))")
    first.locator("#garden").click(position={"x": 220, "y": 415})
    wait(second, "packets.some(p=>p.players?.some(a=>a.x<240))")
    # B100. Hold the World lock for longer than a save interval. The blog must
    # still return a page and record the view while both players keep moving.
    marks = database.with_suffix(database.suffix + ".world.sqlite3")
    assert marks.is_file()
    with contextlib.closing(sqlite3.connect(marks)) as busy, \
            contextlib.closing(sqlite3.connect(database)) as visits:
        busy.execute("BEGIN IMMEDIATE")
        first.locator("#place").click()
        wait(second, "packets.some(p=>p.added?.some(o=>o.kind==='flower'))")
        assert second.evaluate("""() => {
            const splash=packets.flatMap(p=>p.added??[]).find(o=>o.kind==='splash');
            return splash && packets.some(p=>p.removed?.includes(splash.id));
        }""")
        flower = second.evaluate("packets.flatMap(p=>p.added??[]).find(o=>o.kind==='flower').id")
        first.wait_for_timeout(1250)
        before = visits.execute("SELECT sum(views) FROM region_views").fetchone()[0]
        with urllib.request.urlopen(origin + "/blog/", timeout=2) as response:
            assert response.status == 200
        after = visits.execute("SELECT sum(views) FROM region_views").fetchone()[0]
        assert after > before
        second.evaluate("window.packets=[]")
        first.keyboard.press("ArrowRight")
        wait(second, "packets.some(p=>p.players.some(a=>a.x===a.goalX && a.y===a.goalY))",
             timeout=2000)
        busy.rollback()
    if screenshot:
        second.screenshot(path=screenshot)
    first.close()
    expect(second.locator("#status")).to_contain_text("1명")
    second.close()
    time.sleep(1.3)
    return flower


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="target/release/innk.exe" if os.name == "nt" else "target/release/innk")
    parser.add_argument("--channel", default="chrome")
    parser.add_argument("--screenshot")
    parser.add_argument("--players", type=int, default=0)
    args = parser.parse_args()
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    origin = f"http://127.0.0.1:{port}"
    with tempfile.TemporaryDirectory() as temp, sync_playwright() as pw:
        config = Path(temp) / "world.toml"
        settings = Path("examples/world/config.toml").read_text(encoding="utf8")
        database = Path(temp) / "world.db"
        settings = settings.replace(":8083", f":{port}").replace(
            "data/courtyard.sqlite3", database.as_posix())
        settings = settings.replace("max_entities = 256", "max_entities = 1")
        settings += "\n[features]\nvisits = true\n"
        config.write_text(settings, encoding="utf8")
        browser = pw.chromium.launch(channel=args.channel, headless=True)
        with server(args.binary, config, origin):
            flower = demo(browser, origin, args.screenshot, database)
        with server(args.binary, config, origin):
            page = visit(browser, origin)
            assert page.evaluate("packets[0].objects.length===1 && packets[0].objects[0].kind==='flower'")
            assert page.evaluate("packets[0].objects[0].id") == flower
            assert page.evaluate("packets[0].players.length===1")
            if args.players:
                page.evaluate("""n=>{
                    window.sockets=[];
                    for(let i=1;i<n;i++){
                        const s=new WebSocket('ws://'+location.host+'/_world/garden','innk.world.v2');
                        s.binaryType='arraybuffer';
                        s.codec=new WorldCodec();
                        sockets.push(s);
                        s.onmessage=e=>{
                            const msg=s.codec.decode(e.data);
                            if(msg.type==='welcome')s.id=msg.id;
                        };
                    }
                }""", args.players)
                wait(page, "sockets.every(s=>s.id)", timeout=20000)
                page.evaluate("""()=>{
                    window.goals=new Map();
                    window.packets=[];
                    sockets.forEach((s,i)=>{
                        const x=i*9+1;
                        goals.set(s.id,x);
                        s.send(s.codec.encode({type:'move',x,y:1}));
                    });
                }""")
                wait(page, """new Set(packets.flatMap(p=>p.players.filter(
                    a=>a.y===1 && goals.get(a.id)===a.x).map(a=>a.id))).size===goals.size""",
                     timeout=20000)
                assert page.evaluate("sockets.every(s=>s.readyState===1)")
                print(f"{args.players} WebSockets: 1 observer received {args.players - 1} arrivals at destination")
            browser.close()
    print("B96-B101 OK: movement, attack, object, visit while World locked, departure, persistence")


if __name__ == "__main__":
    main()
