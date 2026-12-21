"""B111–B120. Exercise Hanbit-dong with real Chrome UI and the public v2 wire."""

import argparse
import os
import time
from contextlib import contextmanager
from functools import partial
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright
from test_sidewalk import ROOT, site, visit
from test_survival import village
from test_world import server, wait


@contextmanager
def session(binary, browser, world=village):
    pages, errors = [], []

    def join(mobile=False):
        page = visit(browser, origin, errors, mobile=mobile)
        pages.append(page)
        page.evaluate("""()=>{
          window.selfRow=()=>visitors[me];
          window.rows=k=>Object.values(worldRows).filter(r=>r.kind===k);
          window.radio=()=>rows('relay')[0];
          window.enemies=()=>rows('infected').filter(z=>z.hp>0);
          window.dist=(a,b)=>Math.hypot(a.x-b.x,a.y-b.y);
        }""")
        wait(page, "radio() && !document.querySelector('#belt').hidden")
        return page

    with world(binary) as origin:
        try:
            yield join
            for page in pages:
                if not page.is_closed():
                    assert page.evaluate("!staticUpdates && connections===1")
            assert not errors, errors
        finally:
            for page in pages:
                page.close()
            if errors:
                print("Browser errors", errors[:3])


def snap(page, output, name):
    if output:
        page.screenshot(path=output / f"sidewalk-{name}.png")


def screen(page, x, y, lift=0):
    """Street point at rest, centimetres relative to the camera."""
    c = page.locator("#streets")
    b = c.bounding_box()
    return (
        b["x"] + b["width"] * (0.5 + 0.16 * (x - y) / int(c.get_attribute("width"))),
        b["y"] + b["height"] * (0.565 + (0.08 * (x + y) - lift) / int(c.get_attribute("height"))),
    )


# B111, B113, B116. One browser with a mouse and one with a touch screen.
def exit_door(page):
    """B134. Follow the normal perpendicular to the shared door into the street."""
    x, y = page.evaluate("""()=>{
        const b=worldRows[selfRow().room];
        if(!b.open)throw Error('Expected a door left open');
        return [b.x+(b.side?b.w+79:b.door),b.y+(b.side?b.door:b.d+79)];
    }""")
    page.evaluate(f"go({x},{y})")
    wait(page, f"atRest() && !selfRow().room && selfRow().x==={x} && selfRow().y==={y}")


def partners(binary, browser, output):
    with session(binary, browser) as join:
        a, b = join(), join(True)
        aid, bid = a.evaluate("me"), b.evaluate("me")
        wait(a, f"!!visitors[{bid}]")
        expect(a.locator("#scavenge")).to_contain_text("야구방망이 줍기")
        assert a.evaluate("enemies().length===24 && rows('supply').length===57")
        snap(a, output, "survival")
        assert a.locator("#game-audio").get_attribute("aria-pressed") == "false"
        a.locator("#game-audio").click()
        expect(a.locator("#game-audio")).to_have_attribute("aria-pressed", "true")
        # A click on the visible bat must not be mistaken for a go order.
        a.mouse.click(*screen(a, -36, 158, 7))
        wait(a, "selfRow().gear===49152 && selfRow().x===0 && selfRow().y===0")
        wait(b, f"visitors[{aid}].gear===49152")
        expect(a.locator("#durability")).to_have_text("12")
        a.keyboard.press("i")
        expect(a.locator("#field-guide")).to_be_visible()
        prior = a.evaluate("outbox.length")
        for k in ("d", "j", "g", "1", "2", "3", "4"):
            a.keyboard.press(k)
        assert a.evaluate("outbox.length") == prior
        snap(a, output, "backpack")
        a.locator("[data-drop='4']").click()
        wait(a, "selfRow().gear===0 && rows('supply').length===58")
        expect(b.locator("#scavenge")).to_be_visible()
        b.locator("#scavenge").tap()
        wait(b, "selfRow().gear===49152 && rows('supply').length===57")
        a.keyboard.press("Escape")
        wait(a, f"visitors[{bid}].gear===49152")
        start = a.evaluate(f"dist(selfRow(),visitors[{bid}])")
        a.keyboard.press("Space")
        wait(a, f"dist(selfRow(),visitors[{bid}])>{start + 35}")
        wait(b, f"dist(selfRow(),visitors[{aid}])>{start + 35}")
        assert a.evaluate(f"visitors[{bid}]") == b.evaluate("selfRow()")
        expect(a.locator("#energy-value")).not_to_have_text("100")
        # Input and multiplayer feedback both work in the mobile layout.
        b.wait_for_timeout(400)
        b.evaluate("go(112,-112)")
        wait(b, "atRest() && selfRow().x===112 && selfRow().y===-112")
        b.locator("#shove").tap()
        wait(a, "-30<=selfRow().x && selfRow().x < -24 && atRest()")
        assert a.evaluate("selfRow().hp===100") and b.evaluate("selfRow().hp===100")
        # The falling visitor gets a short grace period after each push.
        b.wait_for_timeout(1760)
        a.evaluate("go(0,0)")
        wait(a, "atRest() && selfRow().x===0 && selfRow().y===0")
        a.wait_for_timeout(620)
        a.mouse.click(*screen(a, 112, -112, 17), button="right")
        wait(a, f"dist(selfRow(),visitors[{bid}])>{start + 35}")
        wait(b, "selfRow().pose===0 && selfRow().x>136")
        b.locator("#pack-toggle").tap()
        expect(b.locator("#pack-page")).to_be_visible()
        snap(b, output, "bag-touch")
        b.locator("[data-tab=help]").tap()
        expect(b.locator("#help-page")).to_be_visible()
        b.locator("#guide-close").tap()
        b.locator("#town-map").tap()
        expect(b.locator(".legend")).to_contain_text("좀비")
        assert b.evaluate("""()=>{
          const c=document.querySelector('#locator'), ctx=c.getContext('2d');
          const rgba=ctx.getImageData(0,0,c.width,c.height).data;
          let red=0,gold=0;
          for(let i=0;i<rgba.length;i+=4){
             if(rgba[i]===255 && rgba[i+1]===107 && rgba[i+2]===85) red++;
             if(rgba[i]===255 && rgba[i+1]===229 && rgba[i+2]===121)gold++;
          }
          return red>50 && gold>30;
        }""")
        snap(b, output, "map-touch")
        b.locator("#town-map").tap()
        a.locator("#game-audio").click()
        expect(a.locator("#game-audio")).to_have_attribute("aria-pressed", "false")
        a.keyboard.press("Enter")
        expect(a.locator("#chat-input")).to_be_editable()
        prior = a.evaluate("outbox.length")
        a.keyboard.type("j g 1 2 3 4 i ")
        assert a.evaluate("outbox.length") == prior
        a.keyboard.press("Escape")
        print("B111/B113/B116: click, shared bag and gift, key, touch and aimed shove, map, audio, chat")


# B112–B114. The client uses the same keys after an enemy begins a real bite.
def encounter(binary, browser, output):
    with session(binary, browser) as join:
        p = join()
        p.keyboard.press("g")
        wait(p, "selfRow().gear===49152")
        z = p.evaluate("enemies().find(e=>e.x===-60&&e.y===-860).id")
        p.evaluate("go(-60,-440)")
        # B126–B127. Meet the approaching zombie by distance alone.
        wait(p, f"worldRows[{z}].mode===1 && dist(selfRow(),worldRows[{z}])<=169")
        assert p.evaluate(f"worldRows[{z}].focus===0")
        p.keyboard.press("Space")
        wait(p, f"combatEvents.some(e=>e.move===1 && e.type==='impact' && e.target==={z})")
        assert p.evaluate(f"!attackTells && ![4,11].includes(worldRows[{z}].mode)")
        assert p.evaluate(f"selfRow().hp===100 && dist(selfRow(),worldRows[{z}])<=216")
        snap(p, output, "shove")
        p.keyboard.down("j")
        wait(p, "selfRow().kills===1", 9000)
        p.keyboard.up("j")
        wait(p, "selfRow().gear===40960")
        assert p.evaluate(f"worldRows[{z}].mode===5 && rows('supply').length===58")
        expect(p.locator("#kill-count")).to_have_text("1")
        p.wait_for_timeout(210)
        snap(p, output, "first-kill")
        sent = p.evaluate("outbox.length")
        p.wait_for_timeout(880)
        assert p.evaluate("outbox.length") == sent
        p.evaluate("go(0,0)")
        wait(p, "atRest() && selfRow().x===0 && selfRow().y===0")
        # Rejoin clears per-connection stats without replenishing the town.
        later = join()
        assert later.evaluate(f"selfRow().gear===0 && worldRows[{z}].hp===0")
        assert later.evaluate("rows('supply').filter(o=>o.item===4&&!o.amount).length===1")
        later.close()
        print("B112-B114/B126: approach, short push, hold, release, durability, collapse, salvage")


# B114. A first aid kit is consumed only after an actual rescue.
def rescue(binary, browser, output):
    # B127. An uninfected patient needs rescue. Force the first attacker
    # to use nails. The separate B130 test covers the consequence of bites.
    scratches = partial(village, seed=3, scene="p.freeUntil=170")
    with session(binary, browser, scratches) as join:
        p, helper = join(), join(True)
        aid = p.evaluate("me")
        p.keyboard.press("g")
        wait(p, "selfRow().gear===49152")
        p.evaluate("go(-60,-440)")
        wait(p, "selfRow().hp===0", 35500)
        expect(p.locator("#downed")).to_be_visible()
        expect(p.locator("#respawn")).to_be_disabled()
        snap(p, output, "down")
        expect(helper.locator("#aid-route")).to_contain_text("구급상자 찾기")
        snap(helper, output, "rescue-hint")
        helper.locator("#aid-route").tap()
        wait(helper, "atRest() && selfRow().gear===1")
        expect(helper.locator("#aid-route")).to_contain_text("이동")
        helper.locator("#aid-route").tap()
        wait(helper, f"atRest() && dist(selfRow(),visitors[{aid}])<=198")
        expect(helper.locator("#scavenge")).to_contain_text("동료 구조")
        snap(helper, output, "rescue-touch")
        helper.locator("#scavenge").tap()
        wait(p, "selfRow().hp===55 && selfRow().gear===49152")
        wait(helper, f"selfRow().gear===0 && visitors[{aid}].hp===55")
        expect(p.locator("#downed")).not_to_be_visible()
        # B128. Leave once the rescuer has made it back. A remembered
        # rescuer can otherwise draw all contact away from this patient.
        helper.evaluate("go(0,0)")
        wait(helper, "atRest() && !selfRow().x && !selfRow().y")
        helper.close()
        # Move again after being rescued. The second defeat is a restart.
        p.evaluate("go(-60,-510)")
        wait(p, "atRest() && selfRow().y===-510")
        wait(p, "selfRow().hp===0", 35500)
        expect(p.locator("#downed")).to_be_visible()
        expect(p.locator("#respawn")).to_be_enabled(timeout=5300)
        p.keyboard.press("r")
        wait(p, "selfRow().hp===100 && selfRow().gear===0 && selfRow().y===0 && atRest()")
        expect(p.locator("#belt")).to_be_visible()
        expect(p.locator("#downed")).not_to_be_visible()
        print("B114: down, mobile rescue, protected recovery, restart, cleared gear")


# B115–B117. A complete signal run without changing the map, time or AI.
def mission(binary, browser, output):
    with session(binary, browser) as join:
        p = join()
        p.keyboard.press("g")
        wait(p, "selfRow().gear===49152")
        # B128, B137. Pass the shop and workshop outside the
        # patrol's forward cone and the hearing radius.
        p.keyboard.press("c")
        wait(p, "selfRow().gear===49160")

        def go(x, y):
            p.evaluate(f"go({x},{y})")
            wait(p, f"atRest() && selfRow().x==={x} && selfRow().y==={y}", 13500)

        for i, (part, name, kit) in enumerate(((5, "수신기", 16), (6, "축전지", 1), (7, "퓨즈", 1024)), 1):
            points = {
                5: [(-320, -367), (-770, -481)],
                6: [(-410, 785)],
                7: [(289, -362), (425, -600), (950, -600), (1985, -600)],
            }[part]
            for point in points:
                go(*point)
            p.locator("#objective").click()
            if i == 1:
                snap(p, output, "mission")
            p.locator(f"button[data-find='{part}']").click()
            wait(p, "!!selfRow().room && atRest()", 15000)
            p.wait_for_timeout(490)
            expect(p.locator("#scavenge")).to_contain_text(name)
            if i == 1:
                snap(p, output, "receiver")
            p.keyboard.press("g")
            wait(p, f"radio().parts==={2**i - 1}")
            expect(p.locator("#task-count")).to_have_text(f"{i}/3")
            expect(p.locator("#scavenge")).not_to_contain_text(name)
            p.keyboard.press("g")
            wait(p, f"!!(selfRow().gear&{kit})")
            exit_door(p)
            p.wait_for_timeout(380)
            for point in reversed(points):
                go(*point)
            go(0, 0)
        p.locator("#objective").click()
        p.locator("#find-radio").click()
        wait(p, "atRest() && dist(selfRow(),radio())<200", 15000)
        expect(p.locator("#scavenge")).to_contain_text("방송 시작")
        assert p.evaluate("radio().stage===0 && dist(selfRow(),radio())>62")
        p.keyboard.press("g")
        wait(p, "radio().stage===1")
        go(418, -280)
        p.keyboard.press("4")
        wait(p, "rows('supply').some(e=>e.item===10)")
        assert p.evaluate("!(selfRow().gear&1024)")
        snap(p, output, "on-air")
        # Let the first pursuer enter the 1.46 m trigger. A held bat can
        # otherwise kill it at 2.23 m and leave a correctly armed trap untouched.
        wait(p, "!rows('supply').some(e=>e.item===10)", 11500)
        assert p.evaluate("radio().stage===1 && enemies().some(e=>e.mode===4)")
        # B127/B144. The first bat hit can draw another pursuer. A grab
        # cancels held input even before the second defender joins. Use
        # the same deliberate struggle as in wave two, on the same clock.
        p.keyboard.down("j")
        deadline = time.monotonic() + 8.5
        while True:
            remaining = int((deadline - time.monotonic()) * 1000)
            assert remaining > 0, "No first takedown during the opening 8.5 seconds"
            wait(p, "selfRow().pose===1 || selfRow().kills>=1", remaining)
            if p.evaluate("selfRow().kills>=1"):
                break
            p.keyboard.up("j")
            while p.evaluate("selfRow().pose===1") and time.monotonic() < deadline:
                p.keyboard.press("Space")
                p.wait_for_timeout(150)
            assert time.monotonic() < deadline and p.evaluate("!selfRow().pose")
            p.keyboard.down("j")
            print("B127/B144: fought off an early hold during the first wave")
        assert p.evaluate("radio().stage===1 && selfRow().kills>=1")
        snap(p, output, "defence")
        # Let a phone arrive during the broadcast. It receives the current
        # time remaining and the dropped tools, without seeing past actions.
        p.keyboard.up("j")
        observer = join(True)
        assert observer.evaluate("radio().parts===7 && radio().stage===1 && radio().remaining<29300")
        assert observer.evaluate("selfRow().gear===0")
        p.bring_to_front()
        p.keyboard.down("j")
        # B127. The late arrival helps peel off attackers instead of
        # watching an incapacitated partner through the second wave.
        observer.locator("#objective").tap()
        observer.locator("#find-radio").tap()
        wait(observer, "dist(selfRow(),radio())<=200 && atRest()")
        observer.evaluate("go(416,-280)")
        p.evaluate("go(427,-290)")
        observer.keyboard.down("j")
        start = time.monotonic()
        second = False
        helping = False
        resisting = False
        while time.monotonic() - start < 36:
            p.wait_for_timeout(210)
            tag = p.evaluate(
                "()=>({life:selfRow().hp,bag:selfRow().gear,pose:selfRow().pose,stage:radio().stage,health:radio().integrity})"
            )
            if observer.evaluate("selfRow().pose===1"):
                observer.keyboard.up("j")
                observer.keyboard.press("Space")
                helping = True
            elif helping:
                observer.keyboard.down("j")
                helping = False
            if tag["pose"] == 1:
                p.keyboard.up("j")
                resisting = True
                p.keyboard.press("Space")
                continue
            if resisting:
                resisting = False
                p.keyboard.down("j")
            if tag["stage"] != 1:
                break
            if tag["life"] <= 68 and tag["bag"] & 7:
                p.keyboard.press("1")
            if not second and p.evaluate(
                "Number.parseInt(document.querySelector('#task-count').textContent)<=9"
            ):
                snap(p, output, "last-wave")
                second = True
        p.keyboard.up("j")
        observer.keyboard.up("j")
        assert tag["stage"] == 2 and tag["health"] > 0, tag
        wait(observer, "radio().wins===1 && radio().stage===2")
        wait(p, "selfRow().hp===100 && selfRow().kills>=3")
        expect(p.locator("#task-title")).to_have_text("방송 성공")
        assert p.evaluate("!denied.length"), p.evaluate("denied")
        snap(p, output, "broadcast")
        print(
            "B115-B117: all parts, real 30 s defence, tripwire, late observer, relief",
            p.evaluate("({kills:selfRow().kills,integrity:radio().integrity,commands:outbox.length})"),
        )


# B118. Use a real touch button and the keyboard on a second platform.
def diversion(binary, browser, output):
    with session(binary, browser) as join:
        p = join()
        p.keyboard.press("c")
        expect(p.locator("#sneak")).to_have_attribute("aria-pressed", "true")
        wait(p, "selfRow().gear===8")
        expect(p.locator("#belt [data-consume='1']")).to_be_disabled()
        p.evaluate("go(-60,-405)")
        wait(p, "selfRow().vy<0")
        assert p.evaluate("Math.hypot(selfRow().vx,selfRow().vy)<136")
        wait(p, "atRest() && selfRow().y===-405")
        p.wait_for_timeout(650)
        assert p.evaluate("enemies().every(z=>z.mode===0)")
        snap(p, output, "quiet")
        p.keyboard.press("c")
        wait(p, "selfRow().gear===0 && enemies().some(z=>z.mode===1)")
        p.evaluate("go(0,0)")
        wait(p, "atRest() && selfRow().y===0 && enemies().some(z=>z.mode===1)")
        p.keyboard.press("c")
        wait(p, "selfRow().gear===8")
        # B128. The pursuer keeps approaching a known, now quiet visitor.
        first = p.evaluate("Math.min(...enemies().map(z=>dist(selfRow(),z)))")
        wait(p, f"enemies().some(z=>z.mode===1 && dist(selfRow(),z)<{first - 90})")
    with session(binary, browser) as join:
        p = join(True)
        p.locator("#sneak").tap()
        wait(p, "selfRow().gear===8")
        p.wait_for_timeout(350)
        p.locator("#sneak").tap()
        wait(p, "selfRow().gear===0")
        from test_town import board_red

        board_red(p, mobile=True)
        p.locator("#horn").tap()
        wait(p, "enemies().some(z=>z.mode===6)")
        expect(p.locator("#horn")).to_be_disabled()
        snap(p, output, "horn")
        wait(p, "enemies().every(z=>z.mode!==6)", 6500)
        p.locator("#interact").tap()
        wait(p, "document.querySelector('#town').dataset.mode==='walking'")
        print("B118: walking pace, stealth, pursuit, touch, horn, distraction timeout")


# B116. Real layout boxes in CSS pixels. Verify the centre remains playable
# including the desktop window between mobile and full-width breakpoints.
BOUNDS = """()=>{
  const q=s=>document.querySelector(s);
  const elements=['#presence','#sky','#place','#speed','#vitals','#aid-route','#objective',
    '#town-map','#chat-panel','.tools','.hints','#belt','#scavenge','#interact','#downed','#town-tip',
    '.wheel-controls>div:nth-child(1)','.wheel-controls>div:nth-child(2)'];
  const town=q('#town').getBoundingClientRect();
  const boxes=elements.map(s=>[s,q(s).getBoundingClientRect()])
    .filter(([s,r])=>r.width>0&&r.height>0&&getComputedStyle(q(s)).visibility==='visible');
  const bad=[];
  for(const [i,[name,r]] of boxes.entries()){
    if(r.left<-.2||r.right>innerWidth+.2||r.top<town.top||r.bottom>town.bottom)bad.push(name+' off');
    for(const [other,s] of boxes.slice(i+1)){
      const w=Math.min(r.right,s.right)-Math.max(r.left,s.left);
      const h=Math.min(r.bottom,s.bottom)-Math.max(r.top,s.top);
      if(w>1&&h>1)bad.push(name+'/'+other+' '+Math.round(w)+'x'+Math.round(h));
    }
  }
  const r=q('#streets').getBoundingClientRect();
  const z=document.elementFromPoint(r.x+r.width/2,r.y+r.height*.565-15);
  if(!z||z.id!=='streets')bad.push('covered by '+(z?.id??'-'));
  return bad;
}"""


def layout(binary, browser, output):
    from test_town import board_red

    sizes = [
        (1440, 945),
        (1110, 800),
        (986, 920),
        (861, 630),
        (768, 900),
        (640, 738),
        (621, 630),
        (604, 788),
        (393, 870),
        (375, 812),
        (360, 740),
        (320, 631),
        (1066, 432),
        (860, 390),
        (664, 310),
        (568, 320),
    ]

    def check(p, mobile, stage):
        original = p.viewport_size
        for w, h in sizes:
            p.set_viewport_size({"width": w, "height": h})
            p.evaluate("()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done())))")
            problems = p.evaluate(BOUNDS)
            assert not problems, (mobile, stage, w, h, problems)
            if stage == "start" and w in {320, 375, 568, 861}:
                p.keyboard.press("i")
                expect(p.locator("#field-guide")).to_be_visible()
                assert p.evaluate("""()=>[...document.querySelectorAll('#pack-items .ration,.guide-content')]
                    .every(r=>r.scrollWidth-r.clientWidth<=1)""")
                if mobile and w == 320:
                    snap(p, output, "phone-pack")
                p.keyboard.press("Escape")
        p.set_viewport_size(original)
        p.wait_for_timeout(160)

    for mobile in (False, True):
        with session(binary, browser) as join:
            p = join(mobile)
            check(p, mobile, "start")
            p.locator("#objective").click()
            p.locator("button[data-find='5']").click()
            wait(p, "!!selfRow().room")
            p.wait_for_timeout(540)
            check(p, mobile, "inside")
        with session(binary, browser) as join:
            p = join(mobile)
            board_red(p, mobile=mobile)
            check(p, mobile, "driving")
    print(f"B116: {len(sizes) * 6} walking, indoor and driving layouts, modal and hit areas")


# B113, B116, B118. Holding attack and dragging with another finger must
# work in either order. No game shortcut may fire when reading below it.
def inputs(binary, browser, output):
    with session(binary, browser) as join:
        p = join(True)
        chrome = p.context.new_cdp_session(p)

        def pointer(x, y, i):
            return {"x": x, "y": y, "id": i, "radiusX": 3, "radiusY": 3, "force": 0.8}

        def touch(kind, *pts):
            chrome.send("Input.dispatchTouchEvent", {"type": "touch" + kind, "touchPoints": list(pts)})

        b = p.locator("#strike").bounding_box()
        press = pointer(b["x"] + b["width"] * 0.5, b["y"] + b["height"] * 0.5, 1)
        spot = pointer(150, 395, 2)
        right = pointer(194, 395, 2)
        left = pointer(99, 395, 2)
        touch("Start", press)
        expect(p.locator("#strike")).to_have_attribute("data-held", "")
        touch("Start", press, spot)
        touch("Move", press, right)
        wait(p, "selfRow().vx>0 && !document.querySelector('#move-stick').hidden")
        snap(p, output, "two-fingers")
        touch("Move", press, left)
        wait(p, "selfRow().vx<0")
        touch("End")
        wait(p, "atRest() && document.querySelector('#move-stick').hidden")
        assert not p.locator("#strike").evaluate("b=>b.hasAttribute('data-held')")
        touch("Start", spot)
        touch("Move", right)
        wait(p, "selfRow().vx>0")
        touch("Start", right, press)
        expect(p.locator("#strike")).to_have_attribute("data-held", "")
        touch("Cancel")
        wait(p, "atRest() && document.querySelector('#move-stick').hidden")
        assert not p.locator("#strike").evaluate("b=>b.hasAttribute('data-held')")
        chrome.detach()

    # B128. Test focus and navigation here without a grab cancelling the
    # route to the fuse. The live stealth and pursuit case is diversion().
    with session(binary, browser, partial(village, scene="p.protected=90")) as join:
        p = join()
        # B116. Tabbing to a control should still allow native activation.
        zoom = p.locator("#zoom-out")
        zoom.focus()
        p.keyboard.press("Space")
        expect(zoom).to_be_focused()
        assert p.evaluate("!outbox.length")
        # After a pointer click, keys should work without a second street click.
        p.locator("#zoom-in").click()
        p.keyboard.press("Enter")
        expect(p.locator("#chat-input")).to_be_focused()
        p.keyboard.press("Escape")
        for state in ["true", "false"]:
            p.locator("#expand").click()
            expect(p.locator("#expand")).to_have_attribute("aria-pressed", state)
            expect(p.locator("#streets")).to_be_focused()
        for state in ["true", "false"]:
            p.locator("#town-map").click()
            expect(p.locator("#town-map")).to_have_attribute("aria-expanded", state)
        p.keyboard.press("Space")
        wait(p, "outbox.length===1")
        expect(p.locator("#town-map")).to_have_attribute("aria-expanded", "false")
        p.keyboard.press("i")
        p.keyboard.press("Shift+Tab")
        assert p.evaluate("!!document.activeElement.closest('#field-guide')")
        p.keyboard.press("Escape")
        expect(p.locator("#streets")).to_be_focused()
        p.keyboard.press("c")
        wait(p, "selfRow().gear===8")
        p.locator("#objective").click()
        p.locator("button[data-find='7']").click()
        wait(p, "!atRest()")
        p.wait_for_timeout(810)
        p.keyboard.press("c")
        wait(p, "selfRow().gear===0 && !atRest()")
        p.wait_for_timeout(600)
        p.keyboard.press("c")
        wait(p, "selfRow().gear===8 && !atRest()")
        wait(p, "!!selfRow().room && atRest()", 22500)
        p.wait_for_timeout(380)
        expect(p.locator("#scavenge")).to_contain_text("퓨즈")
        exit_door(p)
        p.keyboard.down("d")
        wait(p, "!atRest()")
        # Simulate the height of a long recent-posts section below the game.
        p.evaluate("""()=>{
          const footer=document.createElement('div');
          footer.style.height='1800px';
          document.body.appendChild(footer);
          const b=document.querySelector('#town').getBoundingClientRect();
          scrollTo(0,b.bottom-b.height*.3);
        }""")
        wait(p, "atRest()")
        p.keyboard.up("d")
        p.wait_for_timeout(300)
        sent = p.evaluate("outbox.length")
        top = p.evaluate("scrollY")
        for k in ("j", "g", "i", "c", "Space"):
            p.keyboard.press(k)
        p.wait_for_timeout(400)
        assert p.evaluate("outbox.length") == sent
        assert p.evaluate("scrollY") > top
        p.evaluate("scrollTo(0,0)")
        p.wait_for_timeout(350)
        p.keyboard.press("i")
        expect(p.locator("#field-guide")).to_be_visible()
    print("B113/B116/B118: simultaneous two-finger input, cancel, focus, pace changes, reading")


# B119. Two real clients choose whether to follow a call to a shop.
def rally(binary, browser, output):
    with session(binary, browser) as join:
        p, mobile = join(), join(True)
        p.locator("#objective").click()
        p.locator("button[data-find='5']").click()
        wait(p, "!!selfRow().room")
        room = p.evaluate("selfRow().room")
        p.keyboard.press("v")
        expect(p.locator("#rally")).to_be_disabled()
        call = mobile.locator("#chat-log .follow-call")
        expect(call).to_contain_text("한빛슈퍼")
        snap(mobile, output, "rally")
        assert mobile.evaluate("outbox.length===0 && atRest()")
        call.tap()
        wait(mobile, f"selfRow().room==={room}")
        mobile.locator("#rally").tap()
        expect(p.locator(".follow-call")).to_be_visible()
        p.keyboard.press("Enter")
        expect(p.locator("#chat-input")).to_be_focused()
        expect(p.locator("#rally")).not_to_be_visible()
        p.keyboard.type("v")
        p.keyboard.press("Enter")
        expect(mobile.locator("#chat-log")).to_contain_text("v")
        expect(call).to_have_count(0, timeout=12000)
        expect(p.locator("#rally")).to_be_enabled()
        p.keyboard.press("v")
        expect(call).to_have_count(1)
        p.close()
        expect(call).to_have_count(0)
    print("B119: mobile rendezvous, explicit route, typing, expiry and departure")


# B120. Real races and door acknowledgements, with no test-only packets.
def scout(binary, browser, output):
    with session(binary, browser) as join:
        p, q = join(), join(True)
        q.keyboard.press("c")
        wait(q, "selfRow().gear===8")
        q.locator("#pack-toggle").tap()
        snap(q, output, "empty-pack")
        q.locator("[data-locate='4']").tap()
        wait(q, "!atRest()")
        p.keyboard.press("g")
        wait(p, "selfRow().gear===49152")
        wait(q, "atRest()")
        expect(q.locator("#town-tip")).to_contain_text("물자가 사라졌어요")
        assert q.evaluate("selfRow().gear===8 && !denied.length")
        q.keyboard.press("c")
        wait(q, "selfRow().gear===0")
        q.locator("#pack-toggle").tap()
        q.locator("[data-locate='4']").tap()
        wait(q, "atRest() && selfRow().gear===49152", 13500)
        assert q.evaluate("rows('supply').filter(v=>v.item===4&&!v.amount).length===2")
        p.bring_to_front()
        p.evaluate("go(-360,405)")
        wait(p, "atRest() && selfRow().x===-360")
        p.keyboard.press("i")
        p.locator("[data-locate='1']").click()
        expect(p.locator("#town-tip")).to_contain_text("우리약국")
        wait(p, "selfRow().room && selfRow().gear===49153")
        wait(q, f"visitors[{p.evaluate('me')}].gear===49153")
        assert p.evaluate("radio().parts===0 && !denied.length")
        snap(p, output, "pharmacy-stock")
        before = p.evaluate("outbox.length")
        p.keyboard.press("i")
        p.locator("[data-locate='2']").click()
        expect(p.locator("#town-tip")).to_contain_text("이 건물엔 없어요")
        assert p.evaluate("outbox.length") == before
        assert p.evaluate("!!selfRow().room")
        print("B120: lost race, second bat, pharmacy pickup after entry, stay inside on miss")


# B111, B115, B116, B119. An interrupted connection starts a new survivor.
# Individual possessions, stance and calls expire, the shared mission persists.
def rejoin(binary, browser, output):
    with session(binary, browser) as join:
        visitor, other = join(), join(True)
        visitor.keyboard.press("g")
        wait(visitor, "selfRow().gear===49152")
        visitor.locator("#objective").click()
        visitor.locator("[data-find='5']").click()
        wait(visitor, "!!selfRow().room")
        expect(visitor.locator("#scavenge")).to_contain_text("수신기")
        visitor.keyboard.press("g")
        wait(other, "radio().parts===1")
        visitor.keyboard.press("c")
        wait(visitor, "selfRow().gear===49160")
        other.locator("#rally").tap()
        expect(visitor.locator(".follow-call")).to_be_visible()
        visitor.keyboard.press("i")
        expect(visitor.locator("#pack-page")).to_be_visible()
        visitor.evaluate("ws.close()")
        expect(visitor.locator("#presence")).to_have_text("다시 연결 중")
        expect(visitor.locator("#field-guide")).not_to_be_visible()
        wait(visitor, "connections===2 && me && atRest() && radio()?.parts===1")
        wait(other, "rows('player').length===2 && rows('player').every(p=>!p.gear)")
        assert visitor.evaluate("!selfRow().gear && !selfRow().room && selfRow().hp===100")
        assert visitor.evaluate("!staticUpdates && !outbox.length && !denied.length")
        expect(visitor.locator("#sneak")).to_have_attribute("aria-pressed", "false")
        expect(visitor.locator(".follow-call")).to_have_count(0)
        expect(visitor.locator("#task-count")).to_have_text("1/3")
        expect(visitor.locator("#town")).to_have_attribute("data-mode", "walking")
        visitor.keyboard.press("i")
        expect(visitor.locator("[data-locate='4']")).to_be_visible()
        visitor.locator("[data-tab='mission']").click()
        expect(visitor.locator("[data-find='5']")).not_to_be_visible()
        snap(visitor, output, "reconnected")
        visitor.keyboard.press("Escape")
        visitor.keyboard.press("v")
        expect(other.locator(".follow-call")).to_be_visible()
        assert visitor.evaluate("connections===2 && outbox.length===1 && !staticUpdates")
        visitor.close()
        print("B111/B115/B116/B119: reconnect clears inventory, stance, dialog and old pins, keeps parts")


# B116. Only a home page with World enabled pays for the simulation.
def reading(binary, browser, output):
    for enabled in (False, True):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            config, origin = site(folder)
            if not enabled:
                before = config.read_text(encoding="utf8")
                assert before.count("enabled = true") == 1
                config.write_text(before.replace("enabled = true", "enabled = false"), encoding="utf8")
            with server(binary, config, origin, cwd=folder):
                p = browser.new_page()
                p.set_default_timeout(6000)
                errors, sockets = [], []
                p.on("pageerror", lambda err, errors=errors: errors.append(str(err)))
                p.on("websocket", lambda sock, sockets=sockets: sockets.append(sock.url))

                def check_reader(page):
                    expect(page.locator("main")).to_be_visible()
                    expect(page.locator("#town")).to_have_count(0)
                    # This also covers module imports satisfied by the HTTP cache.
                    names = page.evaluate("""performance.getEntriesByType('resource')
                      .map(entry => new URL(entry.name).pathname)
                      .filter(name => name.startsWith('/assets/') || name.startsWith('/_world/'))""")
                    assert set(names) <= {"/assets/site.css", "/assets/header.js"}, names

                try:
                    assert p.goto(origin).ok
                    expect(p.locator(".feed li")).to_have_count(5)
                    if enabled:
                        # B149. Reading the feed is independent of participation.
                        expect(p.locator("#town-join")).to_be_visible()
                        assert not sockets
                        p.locator("#town-join").click()
                        expect(p.locator("#town")).to_have_attribute("data-state", "live")
                        assert len(sockets) == 1 and sockets[0].endswith("/_world/town")
                    else:
                        check_reader(p)
                        assert not sockets
                    sockets.clear()
                    link = p.locator(".feed a").first
                    article = link.get_attribute("href")
                    link.click()
                    p.wait_for_url(origin + article, wait_until="load")
                    check_reader(p)
                    for path in ("/blog/", "/blog/?q=Rust", "/projects/", "/guestbook/"):
                        assert p.goto(origin + path).ok
                        check_reader(p)
                    assert not sockets and not errors, (sockets, errors)
                finally:
                    p.close()
    print(
        "B116: disabled home, article, listing, search, projects, guestbook free of game downloads and sockets"
    )


cases = [partners, encounter, rescue, mission, diversion, layout, inputs, rally, scout, rejoin, reading]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    parser.add_argument("--screenshots", type=Path)
    parser.add_argument("--channel", default="chrome")
    parser.add_argument("--case", choices=[f.__name__ for f in cases])
    args = parser.parse_args()
    if args.screenshots:
        args.screenshots.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=args.channel, headless=True)
        for f in cases:
            if args.case is None or f.__name__ == args.case:
                f(args.binary.resolve(), browser, args.screenshots)
        browser.close()


if __name__ == "__main__":
    main()
