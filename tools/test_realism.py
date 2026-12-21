"""B126–B130. Real keyboard, pointer and touch inputs in an isolated Hanbit-dong.
Cohort fixtures seed the dice or hold distant attackers during geometry checks.
No debug route or clock override is part of the application.
"""

import argparse
import os
from functools import partial
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from test_gameplay import ROOT, session, snap, wait
from test_survival import village

predictable = partial(village, seed=1)
quiet = partial(village, seed=1, scene="for _,z in ipairs(pack) do z.wait=100 end")


def go(p, x, y):
    p.evaluate(f"go({x},{y})")
    wait(p, f"atRest() && selfRow().x==={x} && selfRow().y==={y}", 13500)


def observe(watch, actor, pose):
    wait(watch, f"visitors[{actor}]?.pose==={pose}")


def armed(p):
    p.keyboard.press("g")
    wait(p, "selfRow().gear===49152")


def check_wire(p):
    assert p.evaluate("""()=>!attackTells && combatEvents.every(e=>
       e.type!=='wind' || visitors[e.actor]?.kind==='player')""")
    assert p.evaluate("!denied.length"), p.evaluate("denied")


def grip(binary, browser, output):
    """B127. Same button position, no auto-escape, no strike, two distinct inputs."""
    for control in ["key", "pointer", "touch"]:
        mobile = control == "touch"
        with session(binary, browser, predictable) as join:
            p, watch = join(mobile), join()
            actor = p.evaluate("me")
            armed(p)
            button = p.locator("#shove")
            start = button.bounding_box()
            go(p, -60, -440)
            wait(p, "selfRow().pose===1")
            observe(watch, actor, 1)
            holder = p.evaluate("selfRow().link")
            assert watch.evaluate(f"worldRows[{holder}].focus==={actor} && worldRows[{holder}].mode===10")
            expect(p.locator("#strike")).to_be_disabled()
            expect(p.locator("#pack-toggle")).to_be_disabled()
            expect(p.locator("#physical-state")).to_contain_text("붙잡힘")
            expect(button).to_be_enabled()
            assert button.bounding_box() == start
            assert p.evaluate("""()=>{
              const b=document.querySelector('#shove').getBoundingClientRect();
              return document.elementFromPoint(b.x+b.width/2,b.y+b.height/2).closest('button').id==='shove';
            }""")
            p.keyboard.press("j")
            p.keyboard.press("i")
            if control == "key":
                # B131. The hold and its slow movement are visible to both peers.
                p.keyboard.down("d")
                wait(p, "Math.abs(Math.hypot(selfRow().vx,selfRow().vy)-38)<1")
                wait(watch, f"worldRows[{holder}].vx===visitors[{actor}].vx && worldRows[{holder}].vx>20")
                p.wait_for_timeout(240)
                p.keyboard.up("d")
                wait(p, "atRest() && selfRow().pose===1")
            snap(p, output, "held-" + control)
            if mobile:
                button.tap()
            else:
                p.keyboard.down("Space")
            wait(p, "combatEvents.some(e=>e.type==='impact'&&e.actor===me&&e.move===1)")
            assert p.evaluate("selfRow().pose===1 && selfRow().hp===100 && selfRow().gear===49152")
            # Repeated keydown events from a held Space do not count.
            if not mobile:
                for _ in range(4):
                    p.keyboard.down("Space")
                    p.wait_for_timeout(85)
            expect(button).to_have_attribute("data-ready", "true")
            if mobile:
                button.tap()
            else:
                p.keyboard.down("Space")
                p.wait_for_timeout(65)
                assert p.evaluate("combatEvents.filter(e=>e.actor===me&&e.type==='wind').length===1")
                p.keyboard.up("Space")
                if control == "pointer":
                    p.locator("#streets").click(button="right", position={"x": 260, "y": 240})
                else:
                    p.keyboard.press("Space")
            wait(p, "selfRow().pose===0", 1800)
            observe(watch, actor, 0)
            assert p.evaluate("selfRow().hp===100&&!selfRow().body&&!selfRow().virus")
            assert p.evaluate(
                "combatEvents.filter(e=>e.actor===me&&e.type==='impact'&&e.move===1).length===2"
            )
            assert p.evaluate("!combatEvents.some(e=>e.actor===me&&e.move!==1)")
            expect(p.locator("#strike")).to_be_enabled()
            assert button.bounding_box() == start
            check_wire(p)
            check_wire(watch)
            snap(p, output, "released-" + control)
    print("B127: keyboard, right click and touch hold, stable escape control, two pushes, no bite")


def nails(binary, browser, output):
    """B127, B138. Seed 2 covers a scratch without transmission."""
    with session(binary, browser, partial(village, seed=2)) as join:
        p = join()
        go(p, -60, -440)
        wait(p, "selfRow().hp===92")
        assert p.evaluate("selfRow().body && !selfRow().pose && !selfRow().virus")
        expect(p.locator("#town-tip")).to_contain_text("H로 확인")
        p.keyboard.press("h")
        expect(p.locator("#infection-phase")).to_have_text("감염 없음")
        expect(p.locator("#injuries")).to_contain_text("찰과상")
        snap(p, output, "claw")
        check_wire(p)
    print("B127: scratch damage and site, no infection or warning")


def turn(binary, browser, output):
    """B127, B130. Wait for real bites and death. Verify the AI after restart."""
    with session(binary, browser, predictable) as join:
        p, other = join(), join(True)
        actor = p.evaluate("me")
        armed(p)
        go(p, -60, -440)
        wait(p, "selfRow().pose===1")
        wait(p, "selfRow().body && selfRow().virus", 6500)
        assert p.evaluate("selfRow().hp===83 && selfRow().virus<=121")
        wait(other, f"visitors[{actor}].virus && visitors[{actor}].body===3<<12")
        snap(p, output, "bite")
        wait(p, "selfRow().pose===7", 32500)
        observe(other, actor, 7)
        body = p.evaluate("selfRow().link")
        assert p.evaluate(f"worldRows[{body}].breed===5 && worldRows[{body}].mode===13")
        assert p.evaluate("selfRow().virus===129 && !selfRow().hp")
        expect(p.locator("#down-title")).to_have_text("좀비로 변했어요")
        expect(p.locator("#health-alert")).to_have_text("감염 사망")
        expect(p.locator("#respawn")).to_be_disabled()
        expect(other.locator("#aid-route")).not_to_be_visible()
        p.wait_for_timeout(750)
        snap(p, output, "death")
        wait(other, f"worldRows[{body}].mode!==13", 5800)
        snap(p, output, "turned")
        expect(p.locator("#respawn")).to_be_enabled()
        p.keyboard.press("r")
        wait(p, "selfRow().hp===100 && !selfRow().body && !selfRow().pose && !selfRow().gear")
        assert p.evaluate(f"worldRows[{body}].hp===60 && !selfRow().link")
        late = join()
        assert late.evaluate(f"worldRows[{body}].breed===5 && worldRows[{body}].hp===60")
        other.evaluate("go(-60,-365)")
        wait(late, f"[1,10].includes(worldRows[{body}].mode)")
        check_wire(p)
        check_wire(other)
        snap(late, output, "former-survivor")
    print("B127/B130: bite, death, new AI, rejoin and pursuit on three clients")


def do_cross(p, touch, text):
    button = p.locator("#cross")
    expect(button).to_contain_text(text)
    # Press as soon as the prompt appears, including a return
    # over the sill while the last foot is still clearing it.
    if touch:
        button.tap()
    else:
        p.keyboard.press("b")


def crossing(binary, browser, output):
    """B129. Keyboard or touch. Two-sided broken glass and low fence vaults."""
    for touch in [False, True]:
        with session(binary, browser, quiet) as join:
            p, other = join(touch), join()
            actor = p.evaluate("me")
            if not touch:
                armed(p)
            go(p, -390, -799)
            go(p, -548, -800)
            room = p.evaluate("rows('building').find(r=>r.model===1).id")
            for glass in [2, 1, 0] if touch else [1, 0]:
                do_cross(p, touch, "창 깨기")
                wait(p, f"worldRows[{room}].glass==={glass}")
                wait(other, f"worldRows[{room}].glass==={glass}")
                assert p.evaluate("!selfRow().room")
                snap(p, output, f"glass-{glass}-" + ("touch" if touch else "key"))
            if touch:
                assert p.evaluate("selfRow().body===1<<12&&!selfRow().virus")
                expect(p.locator("#town-tip")).to_have_text("오른팔 찰과상 · 체력 표시 터치")
            else:
                assert p.evaluate("!selfRow().body && selfRow().gear===40960")
            for dest in [room, 0]:
                do_cross(p, touch, "창 넘기")
                wait(p, "selfRow().pose===5")
                observe(other, actor, 5)
                assert p.evaluate(f"selfRow().link==={room} && selfRow().room!=={dest}")
                p.keyboard.press("j")
                p.wait_for_timeout(525)
                snap(p, output, "sill-" + ("inside" if dest else "outside") + str(touch))
                wait(p, f"selfRow().room==={dest} && !selfRow().pose && atRest()")
                wait(other, f"visitors[{actor}].room==={dest} && !visitors[{actor}].pose")
            assert p.evaluate("worldRows[" + str(room) + "].glass===0")
            if touch:
                p.locator("#health-toggle").tap()
                expect(p.locator("#injuries")).to_contain_text("오른팔")
                expect(p.locator("#infection-phase")).to_have_text("감염 없음")
            check_wire(p)
    with session(binary, browser, quiet) as join:
        p, other = join(), join(True)
        actor = p.evaluate("me")
        rail = p.evaluate("rows('lot').filter(l=>l.model===22).sort((a,b)=>a.id-b.id)[0]")
        x, y = rail["x"] + 231, rail["y"]
        go(p, 0, 2070)
        go(p, x, y - 75)
        for dest in [y + 75, y - 55]:
            expect(p.locator("#cross")).to_contain_text("넘기")
            p.keyboard.press("b")
            wait(p, "selfRow().pose===4")
            observe(other, actor, 4)
            p.wait_for_timeout(450)
            snap(p, output, f"rail-{dest}")
            wait(p, f"!selfRow().pose && selfRow().y==={dest}")
            wait(other, f"!visitors[{actor}].pose && visitors[{actor}].y==={dest}")
        check_wire(p)
    print("B129: touch glass cut, two bat contacts, in/out, fence and remote observer")


def trips(binary, browser, output):
    """B126. Repeated pushes change balance. A single push must never stun."""
    with session(binary, browser, quiet) as join:
        p, target = join(), join(True)
        visitor = target.evaluate("me")
        go(target, 65, 0)
        for attempt in range(5):
            before = p.evaluate(f"visitors[{visitor}].x")
            p.keyboard.press("Space")
            wait(target, f"selfRow().x>{before}")
            assert target.evaluate(f"selfRow().x==={before + 38} && selfRow().hp===100")
            if not attempt:
                assert target.evaluate("selfRow().pose===0")
            if target.evaluate("selfRow().pose===2"):
                break
            go(target, 65, 0)
            expect(p.locator("#shove")).to_have_attribute("data-ready", "true")
        observe(p, visitor, 2)
        expect(target.locator("#physical-state")).to_have_text("넘어짐")
        target.keyboard.press("j")
        target.keyboard.press("Space")
        target.wait_for_timeout(555)
        snap(target, output, "fallen-visitor")
        assert target.evaluate("!combatEvents.some(e=>e.actor===me)")
        observe(p, visitor, 3)
        expect(target.locator("#physical-state")).to_have_text("일어나는 중")
        snap(target, output, "rising-visitor")
        observe(p, visitor, 0)
        expect(target.locator("#physical-state")).not_to_be_visible()
        assert target.evaluate("selfRow().hp===100")
        check_wire(p)
        check_wire(target)
    print("B126: short push, loss of balance and stand up, two clients, no PvP damage")


def pace(binary, browser, output):
    """B106, B126. No run carried through a bat swing, jab or push."""
    for key, weapon in [("j", True), ("j", False), ("Space", False)]:
        with session(binary, browser, quiet) as join:
            p = join()
            if weapon:
                armed(p)
            p.keyboard.down("d")
            wait(p, "Math.hypot(selfRow().vx,selfRow().vy)>450")
            p.keyboard.press(key)
            wait(p, "combatEvents.some(e=>e.actor===me)")
            wait(p, "Math.abs(Math.hypot(selfRow().vx,selfRow().vy)-185)<2")
            p.wait_for_timeout(430)
            assert p.evaluate("Math.abs(Math.hypot(selfRow().vx,selfRow().vy)-185)<2")
            wait(p, "Math.hypot(selfRow().vx,selfRow().vy)>450")
            p.keyboard.up("d")
            wait(p, "atRest()")
            check_wire(p)
    print("B126: held direction across empty punch, shove and bat, walk then run")


def sprint(binary, browser, output):
    """B132. A normal step already runs. Only Shift costs energy."""
    with session(binary, browser, quiet) as join:
        p, other = join(), join()
        actor = p.evaluate("me")
        p.keyboard.down("d")
        wait(p, "selfRow().vx===325")
        p.keyboard.down("Shift")
        wait(other, f"visitors[{actor}].vx===481 && visitors[{actor}].effort===228")
        wait(p, "selfRow().vx===481 && Number(document.querySelector('#energy-value').textContent)<95")
        expect(p.locator("#town")).to_have_attribute("data-sprinting", "")
        snap(p, output, "fast")
        p.keyboard.up("Shift")
        wait(p, "selfRow().vx===325&&selfRow().effort<100")
        p.keyboard.up("d")
        wait(p, "atRest()")
        p.wait_for_timeout(610)
        p.keyboard.down("a")
        wait(p, "selfRow().vx===-325")
        p.keyboard.up("a")
        wait(p, "atRest()")
        check_wire(p)
    print("B132: immediate run, shift sprint, reserve, stop and restart, two clients")


cases = [grip, nails, turn, crossing, trips, pace, sprint]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    parser.add_argument("--channel", default="chrome")
    parser.add_argument("--screenshots", type=Path)
    parser.add_argument("--case", choices=[f.__name__ for f in cases])
    args = parser.parse_args()
    if args.screenshots:
        args.screenshots.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=args.channel, headless=True)
        try:
            for case in cases:
                if not args.case or case.__name__ == args.case:
                    case(args.binary.resolve(), browser, args.screenshots)
        finally:
            browser.close()


if __name__ == "__main__":
    main()
