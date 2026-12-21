"""B131–B134. Check synchronized movement and shared streets in Chrome."""

import argparse
import math
import os
from contextlib import contextmanager
from functools import partial
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright
from test_gameplay import screen, session, snap
from test_realism import go, quiet
from test_sidewalk import ROOT, site
from test_survival import village
from test_world import server, wait


@contextmanager
def observed(binary):
    # Inspect the renderer only in this temporary test copy. A real socket
    # still supplies every position and every decision to both clients.
    with TemporaryDirectory() as tmp:
        folder = Path(tmp)
        config, origin = site(folder)
        src = folder / "themes/sidewalk/assets/survival/field.js"
        text = src.read_text("utf8")
        hook = "const state = step(z, t, dt, view, still, clock);"
        assert text.count(hook) == 1
        src.write_text(
            text.replace(hook, hook + "\n      (window.walkers ??= {})[z.id]=[z.x,z.y,clock];"),
            encoding="utf8",
        )
        with server(binary, config, origin, cwd=folder):
            yield origin


def wander(binary, browser, output):
    """B133. Two different arrival times, no per-tick motion packets."""
    with session(binary, browser, observed) as join:
        p = join()
        first = p.evaluate("enemies().find(z=>z.y===-860).id")

        def pos(page):
            return page.evaluate(f"walkers[{first}]")

        start = pos(p)
        assert p.evaluate("enemies().length===24&&enemies().every(z=>z.mode===0&&z.wander)")
        p.evaluate("window.n=0;ws.addEventListener('message',()=>n++);window.startDraws=scenes;")
        snap(p, output, "amble-a")
        p.wait_for_timeout(2360)
        mid = pos(p)
        assert 0.15 < math.dist(start[:2], mid[:2]) < 1.28, (start, mid)
        assert p.evaluate("!outbox.length&&!n&&scenes-startDraws>10")
        snap(p, output, "amble-b")
        q = join(True)
        p.wait_for_timeout(330)
        delta = []
        for _ in range(14):
            a, b = pos(p), pos(q)
            delta.append(math.dist(a[:2], b[:2]))
            assert not p.evaluate("outbox.length")
            p.wait_for_timeout(135)
        assert max(delta) < 0.16, delta
        p.evaluate("go(-60,-440)")
        wait(p, f"worldRows[{first}].mode===1&&!worldRows[{first}].wander")
        wait(q, f"worldRows[{first}].mode===1&&!worldRows[{first}].wander")
        assert not q.evaluate("outbox.length")
        assert not p.evaluate("denied.length")
        print(
            "B133: 24 idle paths, zero motion packets, late phone, max gap",
            round(max(delta) * 100, 2),
            "cm, both chase",
        )


def doors(binary, browser, output):
    """B134. Both sides of one door, no map load, no teleport or auto-close."""
    with session(binary, browser, quiet) as join:
        p = join()
        actor = p.evaluate("me")
        go(p, -770, -380)
        go(p, -770, -531)
        room = p.evaluate("rows('building').find(r=>r.model===1).id")
        door = f"worldRows[{room}]"
        button = p.locator("#interact")
        expect(button).to_contain_text("문 열기")
        p.wait_for_timeout(450)
        snap(p, output, "door-shut")
        p.keyboard.press("e")
        wait(p, door + ".open")
        expect(button).to_contain_text("문 닫기")
        p.wait_for_timeout(490)
        assert p.evaluate("selfRow().y===-531 && !selfRow().room && atRest()")
        snap(p, output, "door-open")
        q = join(True)
        assert q.evaluate(door + ".open")
        p.evaluate("""()=>{window.steps=[];ws.addEventListener('message',()=>{
          const {x,y,vy,room}=selfRow();steps.push([x,y,vy,room]);
        })}""")
        go(p, -770, -692)
        assert p.evaluate(f"steps.some(([x,y,v,r])=>x===-770 && y>-692 && r==={room} && v<0)")
        wait(q, f"visitors[{actor}].room==={room}")
        p.keyboard.press("e")
        wait(q, "!" + door + ".open")
        p.wait_for_timeout(425)
        snap(p, output, "door-latched")
        p.evaluate("go(-770,-531)")
        p.wait_for_timeout(490)
        assert p.evaluate(f"atRest() && selfRow().room==={room} && selfRow().y<=-636")
        go(q, -770, -380)
        go(q, -770, -531)
        expect(q.locator("#interact")).to_contain_text("문 열기")
        q.locator("#interact").tap()
        wait(p, door + ".open")
        p.wait_for_timeout(420)
        go(p, -770, -609)
        p.keyboard.press("e")
        wait(p, "denied.includes(27)")
        assert p.evaluate(door + ".open && !selfRow().room")
        go(p, -770, -700)
        q.locator("#interact").tap()
        wait(p, "!" + door + ".open")
        p.wait_for_timeout(400)
        p.keyboard.press("e")
        wait(q, door + ".open")
        p.wait_for_timeout(430)
        # Drag neither side. A held direction travels straight through.
        p.keyboard.down("s")
        p.keyboard.down("a")
        try:
            wait(p, "!selfRow().room && selfRow().y>-610")
        finally:
            p.keyboard.up("a")
            p.keyboard.up("s")
        wait(p, "atRest()")
        assert p.evaluate("denied.length===1"), p.evaluate("denied")
        assert q.evaluate("!denied.length")
        print("B134: E, tap, late join, physical crossing in both directions, obstruction and close races")


def pointer(binary, browser, output):
    """B134. The physical panel is interactive. Walk across an open floor with clicks."""
    with session(binary, browser, quiet) as join:
        p = join()
        go(p, -770, -380)
        go(p, -770, -531)
        p.wait_for_timeout(620)
        room = p.evaluate("rows('building').find(r=>r.model===1).id")
        door = f"worldRows[{room}]"

        def click(x, y, lift=0):
            px, py = p.evaluate("[selfRow().x,selfRow().y]")
            p.mouse.click(*screen(p, x - px, y - py, lift))

        click(-770, -610, 22)
        wait(p, door + ".open && selfRow().y===-531 && atRest()")
        p.wait_for_timeout(470)
        # No spawn, world transfer or roof interaction needed.
        click(-770, -893)
        wait(p, f"atRest() && selfRow().room==={room} && selfRow().y<-810")
        p.wait_for_timeout(650)
        click(-770, -420)
        wait(p, "atRest() && !selfRow().room && selfRow().y>-480")
        assert p.evaluate("!denied.length && connections===1")
        snap(p, output, "door-walk")
        print("B134: click leaf, click through visible shop, click street, one socket")


def cancel(binary, browser, output):
    # B134. Chat and Escape must interrupt the last part of a roof click,
    # including the server-guided stride that starts after the latch opens.
    for key in ("Enter", "Escape"):
        with session(binary, browser, quiet) as join:
            p = join()
            room = p.evaluate("rows('building').find(r=>r.model===1).id")
            p.keyboard.press("c")
            wait(p, "(selfRow().gear&8)!==0")
            box = p.locator("#streets").bounding_box()
            p.mouse.click(box["x"] + box["width"] * 0.435, box["y"] + box["height"] * 0.19)
            wait(p, f"worldRows[{room}].open && selfRow().vy<0", 14500)
            p.keyboard.press(key)
            wait(p, "atRest()")
            p.wait_for_timeout(1320)
            assert p.evaluate("!selfRow().room && selfRow().y>-610 && atRest() && !denied.length")
    print("B134: chat and Escape interrupt a roof click after the door swings open")


def thumb(binary, browser, output):
    """B132. A longer drag crosses the two sprint thresholds only once."""
    with session(binary, browser, quiet) as join:
        p = join(True)
        channel = p.context.new_cdp_session(p)
        box = p.locator("#streets").bounding_box()

        def move(dx, kind="touchMove"):
            pts = [{"id": 1, "x": box["x"] + box["width"] * 0.42 + dx, "y": box["y"] + 0.52 * box["height"]}]
            channel.send(
                "Input.dispatchTouchEvent", {"type": kind, "touchPoints": [] if kind == "touchEnd" else pts}
            )

        move(0, "touchStart")
        move(37)
        wait(p, "selfRow().vx===325")
        move(104)
        wait(p, "selfRow().vx===481&&selfRow().effort>128")
        snap(p, output, "thumb-fast")
        move(77)
        p.wait_for_timeout(150)
        assert p.evaluate("selfRow().vx===481")
        move(47)
        wait(p, "selfRow().vx===325&&selfRow().effort<128")
        move(0, "touchEnd")
        wait(p, "atRest()")
        assert p.evaluate("outbox.filter(n=>n===2).length===2 && !denied.length")
        print("B132: touch run, long drag, hysteresis, return, release, two sprint flags")


def forced_entry(binary, browser, output):
    """B134. Witness a pursuer and the latch on both sides of the threshold."""
    setup = partial(
        village,
        seed=2,
        scene="""
        if p.slot==0 then
            for _,r in pairs(rooms) do
                if r.model==1 then
                    local a=r.entrance.street
                    place(p.id,p,a.x,a.y,0)
                    local z=pack[1]
                    z.x,z.y,z.wander,z.wait=r.gx,r.gy+4,0,2.4
                    hunt.index(z)
                    world.set(z.id,{x=cm(z.x),y=cm(z.y),wander=0})
                    hunt.remember(z,p,now)
                    wake(p,now)
                    break
                end
            end
            for i=2,#pack do pack[i].wait=60 end
        end
    """,
    )
    for close in (False, True):
        with session(binary, browser, setup) as join:
            p, q = join(), join(True)
            room = p.evaluate("rows('building').find(r=>r.model===1).id")
            z = p.evaluate("enemies().find(z=>z.x===-770).id")
            door = f"worldRows[{room}]"
            p.keyboard.press("e")
            wait(p, door + ".open")
            go(p, -770, -692)
            if close:
                p.keyboard.press("e")
                wait(p, "!" + door + ".open")
            go(p, -770, -869)
            if close:
                wait(p, door + ".wood===3", 13500)
                wait(q, door + ".wood===3")
                assert p.evaluate(f"worldRows[{z}].mode===14 && !worldRows[{z}].room")
                snap(p, output, "door-bash")
                wait(p, door + ".wood===0 && " + door + ".open", 8200)
                snap(p, output, "door-splinter")
            for page in (p, q):
                wait(page, f"worldRows[{z}].room==={room}", 12000)
                assert page.evaluate(f"{door}.open && {door}.glass===3 && {door}.wood==={0 if close else 5}")
            snap(p, output, "invade-" + str(close))
            assert p.evaluate("!denied.length && !attackTells")
    print("B134: open and shut pursuit, door impacts, fallen latch, glass intact, two observers")


cases = [wander, doors, pointer, cancel, thumb, forced_entry]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    parser.add_argument("--case", choices=[c.__name__ for c in cases])
    parser.add_argument("--channel", default="chrome")
    parser.add_argument("--screenshots", type=Path)
    args = parser.parse_args()
    if args.screenshots:
        args.screenshots.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=args.channel, headless=True)
        try:
            for c in cases:
                if not args.case or args.case == c.__name__:
                    c(args.binary.resolve(), browser, args.screenshots)
        finally:
            browser.close()


if __name__ == "__main__":
    main()
