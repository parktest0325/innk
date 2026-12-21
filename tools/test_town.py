"""B103–B105, B111. Real home page, browser inputs and authoritative town snapshots."""
import argparse
import asyncio
import os
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from test_sidewalk import ROOT, site, visit
from test_survival import village
from test_world import server, wait
from websockets.asyncio.client import connect
from world_codec import WorldCodec


def snap(page, folder, name):
    if folder:
        page.screenshot(path=folder / f"sidewalk-{name}.png")


def street_plans(page):
    """Build all approach routes with the actual modules served by innk."""
    return page.evaluate("""async () => {
        const {layoutOf,route}=await import('/assets/streets.js');
        const {updateCar}=await import('/assets/vehicle.js');
        const rows=Object.values(worldRows);
        const town=layoutOf(rows), cars=new Map();
        for(const v of rows) if(v.kind==='vehicle') updateCar(cars,v,performance.now());
        const origin={x:0,y:0,room:0};
        const goods=rows.filter(v=>v.kind==='supply');
        const fetch=goods.filter(v=>!v.room).map(s=>{
            const plan=route(town,origin,cars,null,{x:s.x/100,y:s.y/100});
            if(!plan?.steps.length) throw Error('No street route to supply '+s.id);
            return {id:s.id,kind:'supply',steps:plan.steps,pickups:[s.id]};
        });
        const visits=[...town.buildings.values(),...cars.values()].map(t=>{
            const plan=route(town,origin,cars,t);
            if(!plan?.steps.length || plan.use.target!==t.id) throw Error('No route to '+t.id);
            const interior=[];
            if(t.kind==='building'){
                // Visit the farthest open part of each floor, then route back
                // using the same guided action as a click on the roof.
                const entry={...t.landing(-.82), room:t.id};
                let far, distance=0;
                for(let x=.55; x<t.w-.46; x+=.25) for(let y=.55; y<t.d-.46; y+=.25) {
                    if(t.items.some(i=>x>i.x-.38 && x<i.x+i.w+.38 &&
                                       y>i.y-.38 && y<i.y+i.d+.38)) continue;
                    const d=Math.hypot(t.x+x-entry.x,t.y+y-entry.y);
                    if(d>distance) {
                        far={x:t.x+x,y:t.y+y};
                        distance=d;
                    }
                }
                if(distance<2) throw Error('No usable floor in '+t.id);
                const inside=route(town,entry,cars,null,far);
                const back=route(town,{...inside.steps.at(-1),room:t.id},cars,t);
                interior.push(...inside.steps,...back.steps);
            }
            const pickups=goods.filter(v=>v.room===t.id).map(v=>v.id);
            return {id:t.id, kind:t.kind, steps:plan.steps, interior, pickups};
        });
        return [...visits,...fetch];
    }""")


def map_view(page, folder):
    """B105. No movement or map request on an idle player's map toggle."""
    button = page.locator("#town-map")
    name = button.locator(".location")
    expect(name).to_have_text("한빛사거리")
    before = page.evaluate("outbox.length")
    page.keyboard.press("m")
    expect(button).to_have_attribute("aria-expanded", "true")
    expect(name).to_contain_text("전체 지도")
    expect(page.locator(".legend")).to_be_visible()
    snap(page, folder, "map")
    page.keyboard.press("Escape")
    expect(button).to_have_attribute("aria-expanded", "false")
    expect(name).to_have_text("한빛사거리")
    assert page.evaluate("outbox.length") == before
    assert page.evaluate("connections") == 1


def building(browser, origin, folder):
    """B103. A click walks through the door, walls and shelves remain solid."""
    errors = []
    page = visit(browser, origin, errors)
    plans = street_plans(page)
    assert sum(p["kind"] == "building" for p in plans) == 35
    assert sum(p["kind"] == "vehicle" for p in plans) == 10
    assert sum(p["kind"] == "supply" for p in plans) == 19
    assert len({item for p in plans for item in p["pickups"]}) == 57
    assert page.evaluate("Object.values(worldRows).filter(r=>r.kind==='fixture').length") == 215
    map_view(page, folder)
    me = page.evaluate("me")
    mart = page.evaluate("Object.values(worldRows).find(r=>r.kind==='building' && r.model===1).id")
    page.evaluate(f"command({{type:'use',target:{mart},leave:false}})")
    wait(page, "denied.includes(1)")
    assert not page.evaluate("visitors[me].room")
    observer = visit(browser, origin, errors)
    box = page.locator("#streets").bounding_box()
    page.mouse.click(box["width"] * .435, box["y"] + box["height"] * .19)
    wait(page, f"visitors[me].room==={mart}")
    wait(observer, f"visitors[{me}].room==={mart}")
    expect(page.locator("#place")).to_contain_text("한빛슈퍼")
    expect(page.locator("#town")).to_have_attribute("data-mode", "inside")
    expect(page.locator("#town-map .location")).to_have_text("한빛슈퍼")
    page.wait_for_timeout(1120)
    snap(page, folder, "interior")
    page.locator("#town-map").click()
    expect(page.locator("#town-map .location")).to_contain_text("전체 지도")
    page.locator("#town-map").click()
    expect(page.locator("#town-map .location")).to_have_text("한빛슈퍼")
    page.evaluate("go(-770,-976)")
    wait(page, "atRest() && visitors[me].y===-976")
    page.evaluate("go(-1500,-976)")
    wait(page, "atRest() && visitors[me].x < -825")
    x = page.evaluate("visitors[me].x")
    assert -898 <= x < -825, x
    # B134. Walk back to the still-open door and pass through it.
    for x,y in ((-770,-976), (-770,-531)):
        page.evaluate(f"go({x},{y})")
        wait(page, f"atRest() && visitors[me].x==={x} && visitors[me].y==={y}")
    wait(observer, f"!visitors[{me}].room")
    expect(page.locator("#town")).to_have_attribute("data-mode", "walking")
    expect(page.locator("#interact")).to_contain_text("문 닫기")
    page.keyboard.press("e")
    expect(page.locator("#interact")).to_contain_text("문 열기")
    assert page.evaluate("staticUpdates===0 && denied.length===1")
    assert observer.evaluate("staticUpdates===0")
    observer.close()
    page.close()
    assert not errors, errors
    print("B103 and B105: entrance, shelf collision, exit, observer, map and floor plan")
    return plans


def board_red(page, mobile=False):
    red = page.evaluate("Object.values(worldRows).find(r=>r.kind==='vehicle' && r.tone===3).id")
    box = page.locator("#streets").bounding_box()
    # Project the red car in the starting camera, using the actual canvas zoom.
    width = int(page.locator("#streets").get_attribute("width"))
    scale = box["width"] / width
    x = box["width"] * .5 - 11.12 * 16 * scale
    y = box["y"] + box["height"] * .565 + (6.58 * 8 - 12) * scale
    if mobile:
        # B107. On a phone the red car is behind the inactive chat log.
        # The transparent area should pass a tap straight to the street.
        assert page.evaluate("([x,y])=>document.elementFromPoint(x,y).id", [x, y]) == "streets"
        page.touchscreen.tap(x, y)
    else:
        page.mouse.click(x, y)
    wait(page, f"worldRows[{red}].driver===me")
    expect(page.locator("#town")).to_have_attribute("data-mode", "driving")
    expect(page.locator("#speed")).to_be_visible()
    expect(page.locator("#interact")).to_contain_text("내리기")
    return red


def driving(browser, origin, folder):
    """B104. Ownership, shared motion, brakes, safe dismount and disconnect."""
    errors = []
    page = visit(browser, origin, errors)
    me = page.evaluate("me")
    red = board_red(page)
    sent = page.evaluate("outbox.length")
    page.keyboard.press("m")
    expect(page.locator("#town-map")).to_have_attribute("aria-expanded", "true")
    page.keyboard.press("m")
    assert page.evaluate("outbox.length") == sent
    other = visit(browser, origin, errors)
    # A visitor arriving after boarding must see the driver in the snapshot.
    assert other.evaluate(f"worldRows[{red}].driver==={me}")
    other.evaluate(f"command({{type:'use',target:{red},leave:false}})")
    wait(other, "denied.includes(2)")
    other.evaluate("command({type:'drive',throttle:1,steer:1,brake:false})")
    page.wait_for_timeout(250)
    assert page.evaluate(f"worldRows[{red}].speed===0")
    before = page.evaluate("visitors[me]")
    # Stand on the centreline. The car's front must stop before the walker.
    other.evaluate("go(-227,0)")
    wait(other, "atRest() && visitors[me].x===-227")
    page.keyboard.down("w")
    wait(other, f"worldRows[{red}].speed>510 && worldRows[{red}].y<665")
    expect(page.locator("#gear")).to_have_text("D")
    snap(page, folder, "drive")
    wait(other, f"worldRows[{red}].speed===0 && worldRows[{red}].y<300")
    page.keyboard.up("w")
    assert other.evaluate(f"worldRows[{red}].y>=226 && visitors[me].y===0")
    other.evaluate("go(230,0)")
    wait(other, "atRest() && visitors[me].x===230")
    # A single drive packet with no key-up or heartbeat must end in a stop.
    page.evaluate("command({type:'drive',throttle:1,steer:0,brake:false})")
    wait(other, f"worldRows[{red}].speed>0")
    wait(other, f"worldRows[{red}].speed===0 && worldRows[{red}].y<0")
    assert other.evaluate(f"worldRows[{red}].y > -500")
    page.keyboard.down("w")
    page.keyboard.down("d")
    wait(other, f"worldRows[{red}].turn>0 && worldRows[{red}].heading>-1410")
    page.keyboard.up("d")
    page.keyboard.up("w")
    page.keyboard.down("Space")
    wait(other, f"!worldRows[{red}].speed")
    page.keyboard.up("Space")
    # B104, B112. Keep the pedestrian record and HP stationary in the
    # seat, while accounting for infected actually hit on the road.
    after = page.evaluate("visitors[me]")
    assert after["kills"] == before["kills"] + page.evaluate("vehicleKills")
    assert after == {**before, "kills": after["kills"]}, (before, after)
    wait(other, f"visitors[{me}].kills==={after['kills']}")
    assert page.evaluate("outbox.includes(4) && outbox.includes(6)")
    parked = other.evaluate(f"worldRows[{red}]")
    page.keyboard.press("e")
    wait(other, f"worldRows[{red}].driver===0 && visitors[{me}].y!=={before['y']}")
    expect(page.locator("#speed")).to_be_hidden()
    expect(page.locator("#interact")).to_contain_text("탑승")
    assert other.evaluate(f"worldRows[{red}].y") == parked["y"]
    page.keyboard.press("e")
    wait(other, f"worldRows[{red}].driver==={me}")
    expect(page.locator("#town")).to_have_attribute("data-mode", "driving")
    page.keyboard.down("s")
    wait(other, f"worldRows[{red}].speed<0")
    expect(page.locator("#gear")).to_have_text("R")
    page.evaluate("ws.close()")
    wait(other, f"!visitors[{me}] && !worldRows[{red}].driver && !worldRows[{red}].speed")
    assert other.evaluate("staticUpdates===0")
    page.close()
    other.close()
    assert not errors, errors
    print("B104: one driver, collision, input timeout, steering, brakes, reboarding, reverse and disconnect")


def touch(browser, origin, folder):
    """B104, B105. Use two simultaneous fingers and get out while rolling."""
    errors = []
    page = visit(browser, origin, errors, mobile=True)
    button = page.locator("#town-map")
    button.tap()
    expect(button).to_have_attribute("aria-expanded", "true")
    button.tap()
    expect(button).to_have_attribute("aria-expanded", "false")
    red = board_red(page, mobile=True)
    client = page.context.new_cdp_session(page)

    def finger(key, number):
        control = page.locator(f'[data-key="{key}"]')
        expect(control).to_be_visible()
        box = control.bounding_box()
        return {"id": number, "x": box["x"] + box["width"] / 2,
                "y": box["y"] + box["height"] / 2}

    fingers = [finger("KeyW", 1), finger("KeyA", 2)]
    client.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": fingers})
    wait(page, f"worldRows[{red}].speed>320 && worldRows[{red}].turn<0")
    snap(page, folder, "touch")
    client.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
    page.locator("#interact").tap()
    wait(page, f"!worldRows[{red}].driver && !worldRows[{red}].speed")
    expect(page.locator("#town")).to_have_attribute("data-mode", "walking")
    assert page.evaluate("!denied.length && staticUpdates===0")
    page.close()
    assert not errors, errors
    print("B104 and B105: mobile map, two-finger driving and automatic braking")


async def follow(origin, plan):
    """B103, B104, B111. Independently replay a route over the v2 socket."""
    async with connect(origin.replace("http:", "ws:") + "/_world/town", origin=origin,
                       subprotocols=["innk.world.v2"], proxy=None, close_timeout=1) as socket:
        codec = WorldCodec(await socket.recv())
        me = codec.read(await socket.recv())["id"]
        target = plan["id"]

        async def walk(x, y):
            p = codec.state[me]
            if abs(p["x"] - x) + abs(p["y"] - y) < 3:
                return
            await socket.send(codec.encode("go", x=x, y=y))
            # A join notification may still be queued at the initial position.
            started = False
            while True:
                msg = codec.read(await asyncio.wait_for(socket.recv(), 3))
                p = codec.state[me]
                if not any(e["id"] == me for e in msg["entities"]):
                    continue
                if p["vx"] or p["vy"]:
                    started = True
                    continue
                remaining = abs(p["x"] - x) + abs(p["y"] - y)
                if not started and remaining > 5:
                    continue
                assert remaining <= 5, (target, p, x, y)
                return

        async def use(leave):
            await socket.send(codec.encode("use", target=target, leave=leave))
            while True:
                msg = codec.read(await asyncio.wait_for(socket.recv(), 3))
                assert not any(e["type"] == "denied" and e["player"] == me for e in msg["events"]), (target, msg["events"])
                if plan["kind"] == "vehicle":
                    taken = codec.state[target]["driver"] == me
                else:
                    # Crossing the threshold precedes arrival at the landing.
                    p = codec.state[me]
                    if p["vx"] or p["vy"]:
                        continue
                    taken = p["room"] == target
                if taken != leave:
                    return

        async def collect(item):
            # B111. Require our own pickup acknowledgement, not just a cell
            # disappearing in a crowd of peers.
            await socket.send(codec.encode("take", target=item))
            while True:
                msg = codec.read(await asyncio.wait_for(socket.recv(), 3))
                for e in msg["events"]:
                    if e["type"] == "denied" and e["player"] == me:
                        raise AssertionError((e, codec.state[me], codec.state[item]))
                    if (e["type"] == "field" and e["actor"] == me and
                            e["code"] == 1 and e["target"] == item):
                        assert not codec.state[item]["amount"]
                        return

        await walk(0, 0)
        for point in plan["steps"]:
            await walk(round(point["x"] * 100), round(point["y"] * 100))
        enter = plan["kind"] != "supply"
        if enter:
            await use(False)
        for i, item in enumerate(plan["pickups"]):
            if i:
                await asyncio.sleep(.25)
            await collect(item)
        if enter:
            for point in plan["interior"]:
                await walk(round(point["x"] * 100), round(point["y"] * 100))
            await use(True)
        return len(plan["pickups"])


async def all_entrances(origin, plans):
    async with asyncio.timeout(50):
        picked = await asyncio.gather(*(follow(origin, p) for p in plans))
    assert sum(picked) == 57
    print("B103, B104, B111: entered 35 buildings, boarded 10 cars and collected all 57 supplies")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release" /
                        ("innk.exe" if os.name == "nt" else "innk"))
    parser.add_argument("--channel", default="chrome")
    parser.add_argument("--screenshots", type=Path)
    args = parser.parse_args()
    if args.screenshots:
        args.screenshots.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        config, origin = site(root)
        binary = args.binary.resolve()
        with server(binary, config, origin, cwd=root), sync_playwright() as pw:
            browser = pw.chromium.launch(channel=args.channel, headless=True)
            plans = building(browser, origin, args.screenshots)
            driving(browser, origin, args.screenshots)
            browser.close()
        # B137. The route sweep drives independent sockets with no
        # combat input. Give just those walkers spawn protection through
        # the 50 s deadline. Real encounters and pursuit use the original
        # rules in test_predation, test_survival and test_gameplay.
        with village(binary, scene="p.protected=now+51") as route_origin:
            asyncio.run(all_entrances(route_origin, plans))
        # Use a fresh unmodified town for the mobile controls.
        with server(binary, config, origin, cwd=root), sync_playwright() as pw:
            browser = pw.chromium.launch(channel=args.channel, headless=True)
            touch(browser, origin, args.screenshots)
            browser.close()


if __name__ == "__main__":
    main()
