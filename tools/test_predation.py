"""B137–B140. The production simulation and renderer on two Chrome clients.
Only the temporary test room receives placements and controlled dice.
"""

import argparse
import os
from functools import partial
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from test_gameplay import ROOT, screen, session, snap, wait
from test_survival import village


def staged(setup):
    return partial(
        village,
        seed=22,
        scene="""
        if p.slot==0 then
            for _,z in ipairs(pack) do z.wait=now+180 end
            local z=pack[1]
            local function set(a,x,y)
                a.x,a.y,a.wander,a.wait=x,y,0,0
                hunt.index(a)
                world.set(a.id,{x=cm(x),y=cm(y),wander=0})
            end
    """
        + setup
        + "\n        end\n",
    )


def sight(binary, browser, output):
    """B137. Equal distance, equal sound. Only the one facing us reacts."""
    world = staged("""
        place(p.id,p,0,-4.80,0)
        p.sneaking=true
        equip(p)
        for i=1,2 do
            local a=pack[i]
            local dx,dy=math.cos(a.id),math.sin(a.id)
            local sign=i==1 and -1 or 1
            local r=4.16*sign/math.sqrt(2)
            set(a,p.x+r*(dx+dy),p.y+r*(dy-dx))
        end
        wake(p,now)
    """)
    with session(binary, browser, world) as join:
        p = join()
        wait(p, "selfRow().y===-480 && (selfRow().gear&8)")
        wait(p, "enemies().some(z=>z.mode===1)")
        p.wait_for_timeout(330)
        states = p.evaluate("enemies().sort((a,b)=>a.id-b.id).slice(0,2).map(z=>z.mode)")
        assert states == [1, 0], states
        snap(p, output, "sight")
        print("B137: both 4.16 m away, forward contact, rear stays idle")


def transmission(binary, browser, output):
    """B138. Only the dice in the test copy are fixed. A real claw makes
    the wound and sends the site, risk flag and clock to the renderer.
    """
    world = staged("""
        set(z,0,-4.12)
        p.freeUntil=now+35
        p.gear[1],p.gear[vaccine]=1,1
        equip(p)
        local old,n=math.random,0
        math.random=function(upper)
            if upper==100 then
                n=n+1
                if n==1 then return 80 end
                math.random=old
                return 5
            elseif upper==16 then return 10
            elseif upper then return old(upper) end
            return old()
        end
    """)
    with session(binary, browser, world) as join:
        p = join()
        other = join(True)
        uid = p.evaluate("me")
        p.evaluate("go(0,-325)")
        wait(p, "selfRow().hp===92 && selfRow().virus>0")
        wait(other, f"visitors[{uid}].virus>0 && visitors[{uid}].body===1<<12")
        expect(p.locator("#town-tip")).to_contain_text("오른팔 찰과상 · 좀비 감염")
        p.keyboard.press("h")
        expect(p.locator("#infection-phase")).to_contain_text("잠복기")
        expect(p.locator('#injuries [data-part="4"]')).to_contain_text("찰과상")
        snap(p, output, "scratch-fever")
        # Leave the threat behind while treating both conditions.
        p.locator("#dress").click()
        wait(p, "selfRow().gear===0 && selfRow().virus>0")
        p.wait_for_timeout(450)
        p.locator("#vaccine").click()
        wait(p, "selfRow().virus===0 && selfRow().vials===0")
        wait(other, f"!visitors[{uid}].virus")
        print("B138: right arm scratch, both clocks, dressing leaves virus, vaccine clears it")


def finish(binary, browser, output):
    """B139, B140. Lose balance on an actual push, then drive the same
    attack from keyboard, touch or a click on the head on the ground.
    """
    for key, armed in [("key", False), ("touch", True), ("head", True)]:
        world = staged(
            """
            set(z,.64,-.64)
            z.wait,z.balance,z.unsteady=now+30,4,now+30
        """
            + ("p.gear[4]=1 equip(p)" if armed else "")
        )
        with session(binary, browser, world) as join:
            p = join(key == "touch")
            other = join(key != "touch")
            actor = p.evaluate("me")
            z = p.evaluate("enemies().find(e=>e.x===64 && e.y===-64).id")
            if key == "touch":
                p.locator("#shove").tap()
            else:
                p.keyboard.press("Space")
            wait(p, f"worldRows[{z}].mode===11")
            wait(other, f"worldRows[{z}].mode===11")
            p.wait_for_timeout(560)
            point = p.evaluate(f"[worldRows[{z}].x,worldRows[{z}].y]")
            if key == "head":
                # The head projects roughly 15 px to the right of the hips.
                x, y = screen(p, *point, 3)
                b = p.locator("#streets")
                p.mouse.click(x + 15 * b.bounding_box()["width"] / int(b.get_attribute("width")), y)
            elif key == "touch":
                p.locator("#strike").tap()
            else:
                p.keyboard.press("j")
            move = 8 if armed else 7
            target = f"e.actor==={actor} && e.move==={move} && e.target==={z}"
            wait(p, f"combatEvents.some(e=>e.type==='wind' && {target})", 2800)
            p.wait_for_timeout(305 if armed else 212)
            snap(p, output, "lift-" + key)
            for page in (p, other):
                wait(page, f"combatEvents.some(e=>e.type==='impact' && {target})")
                events = page.evaluate(f"combatEvents.filter(e=>{target})")
                assert [e["type"] for e in events] == ["wind", "impact"], events
                assert events[1]["damage"] == (48 if armed else 28), events
                assert page.evaluate(f"worldRows[{z}].hp") == (12 if armed else 32)
                assert page.evaluate(f"[worldRows[{z}].x,worldRows[{z}].y]") == point
                assert not page.evaluate("denied.length || attackTells")
            snap(p, output, "contact-" + key)
            assert p.evaluate("selfRow().gear===0")
            print(f"B139/B140: {key}, both clients received one move {move}, damage {events[1]['damage']}")


def poses(binary, browser, output):
    script = Path(__file__).with_suffix(".js").read_text("utf8")
    with session(binary, browser) as join:
        p = join()
        print("B139/B140:", p.evaluate(f"({script}\n)"))


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    cli.add_argument("--channel", default="chrome")
    cli.add_argument("--screenshots", type=Path)
    cases = (sight, transmission, finish, poses)
    cli.add_argument("--case", choices=[case.__name__ for case in cases])
    args = cli.parse_args()
    if args.screenshots:
        args.screenshots.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=args.channel, headless=True)
        for case in cases:
            if not args.case or case.__name__ == args.case:
                case(args.binary.resolve(), browser, args.screenshots)
        browser.close()


if __name__ == "__main__":
    main()
