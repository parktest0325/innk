"""B135, B136, B139. Verify wall geometry, pixel coverage and picking on an actual home canvas."""

import argparse
import base64
import os
import tempfile
from contextlib import ExitStack
from pathlib import Path

from playwright.sync_api import sync_playwright
from test_sidewalk import ROOT, site, visit
from test_survival import Peer
from test_world import server, wait

# B136, B139. A real room with two observers and 98 independent public
# WebSocket clients. The known door positions and random initial placements
# exist only in this throwaway copy. No new client command is accepted.
DISTRIBUTE = """
    local r=crossing[5]
    local inside=p.slot%4==1
    local room=inside and r.id or 0
    local x,y
    p.protected=now+90
    if p.slot==0 then x,y=r.gx,r.gy+.93
    elseif p.slot==1 then x,y=r.gx,r.gy-.95
    else
        for _=1,128 do
            local u,v
            if inside then
                u,v=r.x+.39+math.random()*(r.w-.78),r.y+.39+math.random()*(r.d-.78)
            elseif p.slot%4==2 then
                u,v=-18.5+math.random()*14,-6.8+math.random()*5.6
            elseif p.slot%4==3 then
                u,v=-21+math.random()*17,-14.6+math.random()*10.8
            else
                u,v=r.gx-3.8+math.random()*7.6,r.gy-2+math.random()*5.6
            end
            u,v=cm(u)/100,cm(v)/100
            if clear(room,u,v) and (u-r.gx)^2+(v-r.gy)^2>1.2 then
                local ok=true
                for _,b in pairs(people) do
                    if b~=p and (u-b.x)^2+(v-b.y)^2<.51^2 then ok=false break end
                end
                if ok then x,y=u,v break end
            end
        end
    end
    place(p.id,p,x,y,room)
"""


def crowded(root, binary, config, origin, browser, output, seed):
    path = root / "themes/sidewalk/server/world.lua"
    source = path.read_text("utf8")
    marker = "\n        reset(p,now)"
    assert source.count(marker) == 1
    path.write_bytes(
        (f"math.randomseed({seed})\n" + source.replace(marker, marker + "\n" + DISTRIBUTE)).encode()
    )
    with server(binary, config, origin, cwd=root), ExitStack() as clients:
        errors = []
        outside = visit(browser, origin, errors)
        inside = visit(browser, origin, errors)

        def capture(stage):
            if output:
                for side, page in (("street", outside), ("shop", inside)):
                    page.screenshot(path=output / f"sidewalk-crowd-{stage}{side}.png")

        room = inside.evaluate("visitors[me].room")
        assert room > 0 and not outside.evaluate("visitors[me].room")
        group = [clients.enter_context(Peer(origin)) for _ in range(98)]
        check = Path(__file__).with_name("test_depth_crowd.js").read_text("utf8")
        for page in (outside, inside):
            wait(page, "window.renderLab?.people.size===100")
            assert page.evaluate("Object.values(visitors).filter(p=>p.room).length") == 25
            assert page.evaluate("new Set(Object.values(visitors).map(p=>p.x+','+p.y)).size") == 100
            page.evaluate(f"({check}\n)", True)
        outside.wait_for_timeout(560)
        assert outside.evaluate("crowdWatch.visible") == 75
        assert inside.evaluate("crowdWatch.visible") == 100
        capture("closed-")
        outside.keyboard.press("e")
        for page in (outside, inside):
            wait(page, f"worldRows[{room}].open && crowdWatch.visible===100")
        outside.wait_for_timeout(370)
        capture("")
        for turn in range(4):
            for i, p in enumerate(group):
                p.send("walk", horizontal=(1 if (i + turn) % 2 else -1), vertical=(i + turn) % 3 - 1)
            outside.wait_for_timeout(380)
        for p in group:
            p.send("walk", horizontal=0, vertical=0)
        positions = []
        for page in (outside, inside):
            wait(page, "Object.values(visitors).every(p=>!p.vx&&!p.vy)")
            # Check the interpolated feet too. Network snapshots alone
            # do not catch a remote walker frozen between two steps.
            wait(
                page,
                """Object.values(visitors).every(({id,x,y})=>{
                const actor=renderLab.people.get(id);
                return actor && Math.round(actor.x*100)===x && Math.round(actor.y*100)===y;
            })""",
            )
            page.wait_for_timeout(120)
            stats = page.evaluate("crowdWatch")
            if stats["errors"] and output:
                (output / "trace-depth.json").write_text(page.evaluate("JSON.stringify(collision)"), "utf8")
            assert not stats["errors"], stats
            assert stats["frames"] >= 8 and stats["moving"] >= 4, stats
            assert page.evaluate("connections===1 && !staticUpdates")
            positions.append(page.evaluate("Object.values(visitors).map(p=>[p.id,p.x,p.y,p.room])"))
            print("B136/B139: 100 clients, market, side street, van and open door", stats)
        assert positions[0] == positions[1]
        capture("settled-")
        assert not errors, errors
        inside.close()
        outside.close()


def check(binary, channel, output, crowd=False, seed=36, packed=False):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        config, origin = site(root)
        # Expose one frame only on the disposable test site. The running
        # server, the network layout and the drawing functions are unchanged.
        scene = root / "themes/sidewalk/assets/scene.js"
        source = scene.read_text("utf8")
        entry = "function draw(t) {"
        assert source.count(entry) == 1
        probe = """
    window.renderLab={frame:t,player:self(),objects,field,people,vehicles,town,sky,me,hit,view,canvas,c,
      layers,draw,lock:p=>{camX=p.u;camY=p.v;scale=1}};"""
        scene.write_bytes(source.replace(entry, entry + probe).encode())
        if crowd:
            if output:
                output.mkdir(parents=True, exist_ok=True)
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel=channel, headless=True)
                crowded(root, binary, config, origin, browser, output, seed)
                browser.close()
            return
        script = Path(__file__).with_suffix(".js").read_text("utf8")
        with server(binary, config, origin, cwd=root), sync_playwright() as pw:
            browser = pw.chromium.launch(channel=channel, headless=True)
            errors = []
            page = visit(browser, origin, errors)
            wait(page, "window.renderLab?.field.visible.some(o=>o.kind==='infected')")
            helper = Path(__file__).with_name("test_depth_crowd.js").read_text("utf8")
            page.evaluate(f"({helper}\n)", False)
            report = page.evaluate(f"({script}\n)", [bool(output), seed, packed])
            if output:
                output.mkdir(parents=True, exist_ok=True)
                for name, url in report.pop("captures").items():
                    (output / f"sidewalk-{name}.png").write_bytes(base64.b64decode(url.split(",")[1]))
            assert not errors, errors
            assert page.evaluate("connections") == 1
            for line in report["checks"]:
                print(line)
            browser.close()


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    cli.add_argument("--channel", default="chrome")
    cli.add_argument("--screenshots", type=Path)
    cli.add_argument(
        "--crowd",
        action="store_true",
        help="Test the real street at capacity with two Chrome clients and 98 sockets",
    )
    cli.add_argument("--seed", type=int, default=36, help="Seed for repeatable street layouts")
    cli.add_argument("--packed", action="store_true", help="Resample every layout to 100 valid actors")
    args = cli.parse_args()
    if args.crowd and args.packed:
        cli.error("--crowd already uses the full room. Use --packed on the layout sweep.")
    check(args.binary.resolve(), args.channel, args.screenshots, args.crowd, args.seed, args.packed)


if __name__ == "__main__":
    main()
