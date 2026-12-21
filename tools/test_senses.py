"""B141–B144. Rear attacks, shadows, spatial sound and live AI hearing."""

import argparse
import os
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from test_sidewalk import ROOT, site, visit
from test_world import server, wait

# One batter and three stationary listeners. Use only normal commands after
# join. The observer sees the same world with their local audio switched off.
SCENE = """
        if id==1 then
            p.gear[4]=5
            equip(p)
            for i,z in ipairs(pack) do
                z.wait=now+120
                if i<=3 then
                    local x=({-1.14,-11,-21})[i]
                    z.x,z.y,z.wander,z.room,z.mode=x,0,0,0,0
                    if i>1 then z.wait=0 end
                    hunt.index(z)
                    world.set(z.id,{x=cm(x),y=0,wander=0,mode=0})
                end
            end
        else
            place(id,p,1.7,1.5,0)
        end
"""


def instrument(root, scene=SCENE):
    # Test-only access to Web Audio nodes. No identifiers, test packets,
    # exported game state or timing changes in the shipped theme.
    base = root / "themes/sidewalk/assets/survival"
    p = root / "themes/sidewalk/server/world.lua"
    marker = "\n        reset(p,now)"
    s = p.read_text("utf8")
    assert s.count(marker) == 1
    p.write_bytes(("math.randomseed(4)\n" + s.replace(marker, marker + scene)).encode())
    p = base / "sound.js"
    s = p.read_text("utf8")
    assert s.count("return play;") == 1
    p.write_bytes(
        s.replace(
            "return play;",
            """
    window.sounds={play,voices,ctx:()=>ctx,log:[],workers:[]};
    return play;""",
        ).encode()
    )
    p = base / "acoustics.js"
    s = p.read_text("utf8")
    assert s.count("voices.add(player);") == 1
    s = s.replace(
        "voices.add(player);",
        """voices.add(player);
    sounds.log.push({player,key,source,pan,amp,filter,at:ctx.currentTime+delay});""",
    )
    assert s.count("cache.set(id,") == 1
    p.write_bytes(s.replace("cache.set(id,", "sounds.workers.push([id,!!worker]); cache.set(id,").encode())


def run(binary, browser):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        config, origin = site(root)
        instrument(root)
        errors = []
        with server(binary, config, origin, cwd=root):
            a = visit(browser, origin, errors)
            b = visit(browser, origin, errors, mobile=True)
            try:
                a.bring_to_front()
                assert a.evaluate(
                    "!sounds.ctx() && !performance.getEntriesByType('resource').some(r=>/acoustics|foley/.test(r.name))"
                )
                probe = Path(__file__).with_suffix(".js").read_text("utf8")
                for report in a.evaluate(f"({probe})"):
                    print(report)
                for page in (a, b):
                    wait(page, "Object.values(worldRows).some(z=>z.kind==='infected'&&z.x===-1100)")
                    page.evaluate("""()=>{
                      window.listener=d=>Object.values(worldRows).find(z=>z.kind==='infected'&&z.x===d&&z.y===0).id;
                      window.nearbyId=listener(-1100);
                      window.distantId=listener(-2100);
                    }""")
                    assert page.evaluate("worldRows[nearbyId].mode===0")
                button = a.locator("#game-audio")
                button.click()
                expect(button).to_have_attribute("aria-pressed", "true")
                wait(a, "sounds.workers.length===52 && sounds.log.some(v=>v.key==='growl')", 8500)
                assert a.evaluate("sounds.workers.filter(([,worker])=>worker).length>=48")
                print("B143: opt-in only, all 52 PCM samples cached, live positional voice")
                a.keyboard.press("j")
                for page in (a, b):
                    wait(page, "worldRows[nearbyId].mode===6 && worldRows[nearbyId].vx>0", 3200)
                    assert page.evaluate("worldRows[distantId].mode===0 && !worldRows[nearbyId].focus")
                assert b.evaluate("!sounds.ctx() && sounds.log.length===0")
                wait(a, "sounds.log.some(v=>v.key==='hit')")
                a.wait_for_timeout(1110)
                a.keyboard.press("Space")
                wait(a, "sounds.log.some(v=>v.key==='shove')")
                assert a.evaluate("""()=>{
                  const keys=sounds.log.map(v=>v.key);
                  return keys.indexOf('swing')>=0&&keys.indexOf('swing')<keys.indexOf('hit')&&
                    keys.filter(k=>k==='hit').length===1&&keys.indexOf('hit')<keys.indexOf('shove');
                }""")
                print(
                    "B141/B143/B144: live swing, contact, push, two clients with identical investigation and distant idle"
                )
                button.click()
                expect(button).to_have_attribute("aria-pressed", "false")
                assert a.evaluate("sounds.voices.size===0&&sounds.ctx().state==='suspended'")
                for stat in a.evaluate("testSpatial()"):
                    print(stat)
                assert not errors, errors
            finally:
                a.close()
                b.close()
                if errors:
                    print("browser errors", errors[:4])


def target_choice(binary, browser, release=False, danger=False):
    """B141. Two opponents on opposite sides. First hit adds 19 cm of recoil."""
    # Only autonomous patrols are frozen here. Actual damage, recoil,
    # cooldown, commands and targeting all go over the normal connection.
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        config, origin = site(root)
        world = root / "themes/sidewalk/server/world.lua"
        marker = "\n        reset(p,now)"
        think = "local function think(z,now,dt)"
        pair = """
        p.gear[4]=5
        equip(p)
        for i,z in ipairs(pack) do
            z.wait=now+90
            if i<=2 then
                local x=i==1 and 1.10 or -1.23
                z.x,z.y,z.wander,z.room,z.mode,z.hp=x,0,0,0,0,60
                hunt.index(z)
                world.set(z.id,{x=cm(x),y=0,wander=0,mode=0,hp=60})
            end
        end"""
        s = world.read_text("utf8")
        assert s.count(marker) == s.count(think) == 1
        s = s.replace(marker, marker + pair).replace(
            think, think + "\n        if z==pack[1] or z==pack[2] then return end"
        )
        # The half-second upkeep normally plans a new patrol when the
        # stagger ends, independently of think(). Keep both dummies still.
        plan = "if sleeping then z.wander=0"
        assert s.count(plan) == 1
        s = s.replace(plan, "if sleeping or z==pack[1] or z==pack[2] then z.wander=0")
        if danger:
            # A real change of threat takes priority even with the key held.
            recoil = "z.x,z.y=recoil(p,z,knock)"
            assert s.count(recoil) == 1
            s = s.replace(
                recoil,
                recoil
                + """
            if z==pack[1] then
                pack[2].x=-.77
                hunt.index(pack[2])
                world.set(pack[2].id,{x=-77})
            end""",
            )
        world.write_bytes(("math.randomseed(4)\n" + s).encode())
        errors = []
        with server(binary, config, origin, cwd=root):
            page = visit(browser, origin, errors)
            try:
                wait(
                    page,
                    "Object.values(worldRows).filter(z=>z.kind==='infected' && z.hp===60 && z.y===0).length>=2",
                )
                left, right = page.evaluate("""()=> {
                  window.mySwings=()=>combatEvents.filter(e=>e.actor===me && e.type==='wind').map(e=>e.target);
                  return [-123,110].map(x=>Object.values(worldRows).find(z=>z.kind==='infected'&&z.x===x&&z.y===0).id)
                }""")
                page.keyboard.down("j")
                wait(page, "combatEvents.some(e=>e.actor===me&&e.type==='impact'&&e.damage>0)")
                wait(page, f"worldRows[{right}].x===129 && worldRows[{left}].x==={-77 if danger else -123}")
                if release:
                    page.keyboard.up("j")
                    page.wait_for_timeout(880)
                    page.keyboard.down("j")
                count = 2 if release or danger else 3
                wait(page, f"mySwings().length>={count}", 4800)
                page.keyboard.up("j")
                targets = page.evaluate("mySwings()")
                assert targets == ([right, left] if count == 2 else [right, right, left]), targets
                assert page.evaluate("denied.length===0") and not errors, errors
                print(f"B141: opposite sides, release={release} danger={danger}, confirmed targets {targets}")
            finally:
                page.close()


def break_glass(binary, browser):
    """B143/B144. Strike the shop twice. The second contact carries farther."""
    scene = """
        local w=crossing[5].window
        if id==1 then
            place(id,p,w.street.x,w.street.y,0)
            p.gear[4]=4
            equip(p)
            for i,z in ipairs(pack) do
                z.wait=now+90
                if i<=2 then
                    -- Clear road, about 11 m and 17 m from the window.
                    z.x,z.y,z.room,z.wander,z.mode,z.wait=0,i==1 and 1 or 8,0,0,0,0
                    hunt.index(z)
                    world.set(z.id,{x=0,y=cm(z.y),wander=0,mode=0})
                end
            end
        else
            place(id,p,w.floor.x,w.floor.y,w.floor.room)
        end"""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        config, origin = site(root)
        instrument(root, scene)
        errors = []
        with server(binary, config, origin, cwd=root):
            outside = visit(browser, origin, errors)
            inside = visit(browser, origin, errors, mobile=True)
            try:
                for page in (outside, inside):
                    page.evaluate("""()=> {
                      const rows=Object.values(worldRows);
                      window.mart=rows.find(r=>r.kind==='building'&&r.model===1).id;
                      window.watchers=[100,800].map(y=>rows.find(z=>z.kind==='infected'&&z.x===0&&z.y===y).id);
                      window.glassSounds=()=>sounds.log.filter(e=>e.key==='glass'||e.key==='shatter').map(e=>e.key);
                    }""")
                    page.locator("#game-audio").click()
                    wait(page, "sounds.workers.length===52")
                assert inside.evaluate("visitors[me].room===mart")
                assert outside.evaluate("!visitors[me].room")
                for index, glass in enumerate((1, 0)):
                    expect(outside.locator("#cross")).to_contain_text("창 깨기")
                    outside.keyboard.press("b")
                    for page in (outside, inside):
                        wait(page, f"worldRows[mart].glass==={glass} && glassSounds().length>={index + 1}")
                        wait(page, f"worldRows[watchers[{index}]].mode===6", 3200)
                        assert page.evaluate("glassSounds()") == ["glass", "shatter"][: index + 1]
                        if index == 0:
                            assert page.evaluate("worldRows[watchers[1]].mode===0")
                assert outside.evaluate(
                    "denied.length===0 && sounds.log.filter(e=>e.key==='swing').length===2"
                )
                assert not errors, errors
                print(
                    "B143/B144: window hit and shatter exactly once on each side, two investigation distances"
                )
            finally:
                outside.close()
                inside.close()


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    cli.add_argument("--channel", default="chrome")
    options = cli.parse_args()
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=options.channel, headless=True)
        try:
            binary = options.binary.resolve()
            run(binary, browser)
            target_choice(binary, browser)
            target_choice(binary, browser, release=True)
            target_choice(binary, browser, danger=True)
            break_glass(binary, browser)
        finally:
            browser.close()


if __name__ == "__main__":
    main()
