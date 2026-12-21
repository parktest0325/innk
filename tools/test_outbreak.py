"""B122–B125. Browser regression tests for Hanbit-dong's survival loop."""

import argparse
import os
import time
from functools import partial
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from test_gameplay import ROOT, session, snap, wait
from test_survival import village
from test_town import board_red

# B122, B123, B126. Exercise the same animation module Chrome loads, including
# camera reversals. A screen-space screenshot alone cannot catch hand swaps.
RIG = """async () => {
  const {weaponRig,combatMotion,tipOf,actionMs,contactMs}=await import('/assets/combat.js');
  const {animateWalker,skeleton}=await import('/assets/gait.js');
  const {hasLegWound,strideFactor}=await import('/assets/survival/anatomy.js');
  const length=(a,b)=>Math.hypot(...a.map((v,i)=>v-b[i]));
  const same=(a,b,label)=>{if(length(a,b)>1e-6)throw Error(label)};
  let frames=0,reach=0;
  for(let i=0;i<32;i++){
    const a=i*Math.PI/16;
    const p={id:1,lookX:Math.cos(a),lookY:Math.sin(a)*.5,u:0,v:0,vx:0,vy:0,hp:100,gear:12<<12,body:0};
    animateWalker(p,.05,0,false);
    const neutral=skeleton(p.gait,false,combatMotion(0,0,true));
    const anchor=neutral.legs.find(l=>l.side===-1).heel;
    const carry=weaponRig(neutral,combatMotion(0,0,true),neutral.pelvis+12.04,.76);
    const tip=carry.shaft(20.5);
    if(tip[0]>-10||tip[1]>-3||tip[2]<neutral.pelvis+19)throw Error('bat is inside the jacket');
    if(i===8 && Math.abs(carry.project(tip)[0])<10)throw Error('bat hidden from the front');
    for(let ms=0;ms<=actionMs[1];ms+=5){
      const push=combatMotion(1,ms,true);
      const rig=weaponRig(neutral,push,neutral.pelvis+12.04,.76+push.drive);
      for(const arm of rig.arms){
        same(arm.hand,rig.shaft(-arm.sign*1.41),'hand detached during shove');
        if(length(arm.collar,arm.hand)>14.7)throw Error('pushing arm stretched');
      }
      if(ms===0||ms===actionMs[1])same(rig.shaft(20.5),tip,'jump into shove');
      if(ms===contactMs[1] && rig.shaft(20.5)[1]<10)throw Error('shove points back at head');
    }
    let last=null;
    for(let ms=0;ms<=actionMs[3];ms+=4){
      const motion=combatMotion(3,ms,true),g=skeleton(p.gait,false,motion);
      const height=g.pelvis+12.04,lean=g.lean+.76+motion.drive;
      const rig=weaponRig(g,motion,height,lean);
      for(const arm of rig.arms){
        const grip=rig.shaft(-arm.sign*1.41);
        same(grip,arm.hand,'wrist left handle');
        if(Math.abs(length(arm.elbow,arm.hand)-7.35)>.001||
           Math.abs(length(arm.collar,arm.elbow)-7.35)>.001)throw Error('bone length');
        reach=Math.max(reach,length(arm.collar,arm.hand));
        if(last&&length(arm.elbow,last.arms.find(a=>a.sign===arm.sign).elbow)>2.5)throw Error('elbow snapped');
      }
      same(g.legs.find(l=>l.side===-1).heel,anchor,'sliding rear heel');
      same(tipOf(g,motion,height,lean),rig.project(rig.shaft(20.5)),'detached bat trail');
      if(Math.abs(length(rig.shaft(-3.34),rig.shaft(20.5))-23.84)>.001)throw Error('stretch');
      if(ms===0||ms===actionMs[3]) {
        const aim=weaponRig(neutral,combatMotion(0,0,true),neutral.pelvis+12.04,.76);
        same(aim.shaft(20.5),rig.shaft(20.5),'recovery jumps');
      }
      last=rig;
      frames++;
    }
    const contact=combatMotion(3,contactMs[3],true);
    if(contact.y<12||contact.drive<3||Math.abs(contact.yaw)>.1)throw Error('swing does not face target');
  }
  const u={body:3<<16};
  if(!hasLegWound(u,1)||hasLegWound(u,-1)||Math.abs(strideFactor(u)-.82)>.01)throw Error('left leg');
  u.body=7<<16;
  if(strideFactor(u)!==1)throw Error('dressed limb');
  // B126, B130. Check both ends of every joint in world space. A
  // death can interrupt any of the three floor animations on this tick.
  const {fallPose,markCollapse}=await import('/assets/survival/infected.js');
  let floorFrames=0;
  for(let i=0;i<8;i++)for(const mode of [11,12,13]){
    const a=i*Math.PI/4;
    const duration=mode===13?3550:mode===12?1150:520;
    for(let t=0;t<duration;t+=4){
      const p={kind:'infected',id:i+1,lookX:Math.cos(a),lookY:Math.sin(a)*.5,hp:60,since:0,mode};
      const before=fallPose(p,t);
      for(const j of [before.near,before.back]){
        for(const [first,last,n] of [[j.root,j.knee,8.25],[j.foot,j.knee,8.25],
          [j.wrist,j.elbow,6.25],[j.shoulder,j.elbow,6.25]]){
          if(!(Math.abs(length(first,last)-n)<1e-6) || first[1]<0 || last[1]<0)throw Error('floor joint');
        }
      }
      markCollapse(p,t);
      Object.assign(p,{hp:0,mode:5,since:t});
      const after=fallPose(p,t);
      same(before.at(before.head),after.at(after.head),'second fall on final hit');
      same(before.at(before.hip),after.at(after.hip),'death snaps to upright');
      floorFrames++;
    }
  }
  return {frames,floorFrames,maxArm:Number(reach.toFixed(3))};
}"""


# B127. Keep a shambler and the nearest vaccine courier moving for
# treatment tests. This isolates the kit and vial from unrelated attacks.
# tools/test_realism.py runs real bite and death with every pursuer active.
seeded = partial(village, seed=1)
# 18 exercises a right-arm bite and a successful courier roll even if
# the number of intervening attack attempts varies by a simulation tick.
treatment = partial(
    village,
    seed=18,
    scene="for i,z in ipairs(pack) do if i~=1 and i~=5 then z.wait=90 end end pack[2].x=-24 pack[2].wander=0 hunt.index(pack[2]) world.set(pack[2].id,{x=-2400,wander=0})",
)


def survive_bite(p):
    p.evaluate("go(-60,-440)")
    wait(p, "selfRow().pose===1", 9600)
    wait(p, "selfRow().virus>0", 6400)
    assert p.evaluate("selfRow().body===3<<12 && selfRow().hp===83")
    p.keyboard.press("Space")
    wait(p, "!selfRow().pose")
    p.keyboard.down("j")
    try:
        wait(p, "selfRow().kills===1", 6900)
    finally:
        p.keyboard.up("j")
    p.evaluate("go(0,0)")
    wait(p, "atRest()&&selfRow().x===0&&selfRow().y===0")


def rig(binary, browser, output):
    with session(binary, browser) as join:
        p = join()
        print("B122/B123/B126/B130: grip, reach, feet, fall and recovery", p.evaluate(RIG))


def health(binary, browser, output):
    """B123, B124. Contract, dress, find a carrier, collect the actual drop, cure."""
    with session(binary, browser, treatment) as join:
        p = join()
        watch = join(True)
        actor = p.evaluate("me")
        p.keyboard.press("g")
        wait(p, "selfRow().gear===49152")
        p.locator("#health-toggle").click()
        expect(p.locator("#infection-phase")).to_have_text("감염 없음")
        p.locator("#dress").click()
        wait(p, "selfRow().gear===49153 && atRest()")
        survive_bite(p)
        wait(watch, f"visitors[{actor}].body===3<<12 && visitors[{actor}].virus")
        p.keyboard.press("h")
        expect(p.locator("#health-page")).to_be_visible()
        arm = p.locator('#injuries [data-part="4"]')
        expect(arm).to_contain_text("오른팔")
        expect(arm).to_contain_text("물림")
        expect(arm).to_contain_text("출혈")
        expect(p.locator("#symptom")).to_contain_text("타격력 감소")
        snap(p, output, "bite-chart")
        p.locator('.body-map [data-slot="2"]').click()
        expect(p.locator("#dress")).to_be_disabled()
        arm.click()
        expect(p.locator("#dress")).to_be_enabled()
        p.locator("#dress").click()
        wait(p, "selfRow().gear===40960 && selfRow().hp===100")
        wait(watch, f"visitors[{actor}].body===7<<12")
        expect(arm).to_contain_text("회복 중")
        expect(p.locator("#infection-phase")).to_contain_text("잠복기")
        snap(p, output, "dressed")
        p.locator("#vaccine").click()
        wait(p, "selfRow().vx||selfRow().vy")
        # Holding the attack key must survive the automatic navigation stop.
        p.wait_for_timeout(550)
        p.keyboard.down("j")
        try:
            wait(p, "enemies().some(z=>z.breed===4&&dist(z,selfRow())<640)", 8000)
            snap(p, output, "courier")
            wait(p, "rows('supply').some(z=>z.item===11)", 12000)
        finally:
            p.keyboard.up("j")
        wait(watch, "rows('supply').some(z=>z.item===11)")
        snap(p, output, "vial")
        p.keyboard.press("h")
        p.locator("#vaccine").click()
        wait(p, "selfRow().vials===1")
        wait(watch, f"visitors[{actor}].vials===1")
        p.keyboard.press("5")
        wait(p, "!selfRow().virus && !selfRow().vials")
        wait(watch, f"!visitors[{actor}].vials && !visitors[{actor}].virus")
        p.keyboard.press("h")
        expect(p.locator("#infection-phase")).to_have_text("감염 없음")
        expect(arm).to_contain_text("회복 중")
        snap(p, output, "cured")
        print("B123/B124: live kit, wound region, fever, carrier drop, vial and observer")


def driving(binary, browser, output):
    """B123, B124. Driving hides the belt, never an active fever or HP loss."""
    with session(binary, browser, treatment) as join:
        p = join()
        p.keyboard.press("g")
        wait(p, "selfRow().gear===49152")
        survive_bite(p)
        p.wait_for_timeout(720)
        board_red(p)
        health = p.locator("#driver-health")
        expect(health).to_be_visible()
        expect(health).to_contain_text("감염")
        before = health.inner_text()
        for w, h in ((320, 580), (667, 370), (1280, 720)):
            p.set_viewport_size({"width": w, "height": h})
            p.wait_for_timeout(140)
            assert p.evaluate("""()=>{
              const box=id=>document.getElementById(id).getBoundingClientRect();
              const chip=box('driver-health');
              return chip.width>72 && chip.y>=box('speed').bottom && chip.right<innerWidth &&
                chip.bottom<box('interact').y;
            }"""), (w, h)
        wait(p, "selfRow().hp<85")
        p.wait_for_timeout(1040)
        assert health.inner_text() != before
        expect(health).to_contain_text(str(p.evaluate("selfRow().hp")))
        snap(p, output, "driving-wound")
        p.keyboard.press("e")
        expect(health).to_be_hidden()
        expect(p.locator("#health-alert")).to_be_visible()
        print("B123/B124: fever, blood loss and speedometer, dismount to vitals")


def rest(binary, browser, output):
    """B123, B124. Hidden game cannot bleed out a reader. No timer polling."""
    with session(binary, browser, treatment) as join:
        p = join(True)
        p.keyboard.press("g")
        wait(p, "selfRow().gear===49152")
        survive_bite(p)
        p.locator("#health-toggle").tap()
        expect(p.locator("#infection-time")).to_be_visible()
        for w, h in ((390, 844), (320, 580), (667, 370), (844, 390), (1024, 768)):
            p.set_viewport_size({"width": w, "height": h})
            p.wait_for_timeout(140)
            assert p.evaluate("""()=>{
              let page=document.querySelector('#health-page');
              const box=page.querySelector('svg').getBoundingClientRect();
              const guide=page.closest('.guide-content');
              return page.offsetWidth && box.height>=100 && box.width>62 &&
                guide.scrollWidth<=guide.clientWidth && [...page.querySelectorAll('button')].every(b=>
                  b.offsetWidth>65 && b.offsetHeight>=22 && b.scrollWidth<=b.offsetWidth+1);
            }"""), (w, h)
            if w < 700:
                snap(p, output, "wound-" + str(w))
        p.set_viewport_size({"width": 390, "height": 760})
        p.locator("#guide-close").tap()
        p.evaluate("window.scrollTo({top:document.body.scrollHeight,behavior:'instant'})")
        wait(p, "selfRow().virus&128")
        before = p.evaluate("[selfRow().virus,selfRow().hp,outbox.length]")
        p.wait_for_timeout(4600)
        assert before == p.evaluate("[selfRow().virus,selfRow().hp,outbox.length]")
        p.evaluate("window.scrollTo({top:0,behavior:'instant'})")
        p.wait_for_timeout(250)
        p.locator("#sneak").tap()
        wait(p, "selfRow().virus>0&&!(selfRow().virus&128)")
        assert p.evaluate("selfRow().virus") == (before[0] & 127)
        print("B123/B124: mobile regions, frozen clock while reading and no polling")


def breach(binary, browser, output):
    """B125. Wait in a real shop and repel two pursuing shamblers."""
    # B134. An untouched entrance still sends pursuers to the window.
    start = partial(
        village,
        seed=1,
        scene="""
        if p.slot==0 then
            for _,r in pairs(rooms) do
                if r.model==1 then
                    local pt=r.entrance.floor
                    place(p.id,p,pt.x,pt.y,r.id)
                    p.entered=now
                    p.gear[4]=12
                    equip(p)
                    wake(p,now)
                    for i,z in ipairs(pack) do
                        if i<3 then hunt.remember(z,p,now) else z.wait=60 end
                    end
                    break
                end
            end
        end""",
    )
    with session(binary, browser, start) as join:
        p, street = join(), join(True)
        wait(p, "selfRow().room && selfRow().gear===49152")
        room = p.evaluate("selfRow().room")
        for _ in range(2):
            p.keyboard.press("+")
        wait(p, "enemies().some(z=>z.mode===7)")
        assert p.evaluate(f"worldRows[{room}].glass===3")
        for remaining in (2, 1, 0):
            for client in (p, street):
                wait(client, f"worldRows[{room}].glass==={remaining}")
            assert p.evaluate("selfRow().hp===100")
            if remaining == 2:
                snap(p, output, "glass-crack")
        wait(p, "enemies().some(z=>z.mode===8&&z.focus===selfRow().room)")
        # B125. No smashed-pane pile-up. The first is on the sill and
        # the next waits on the street before following it into the shop.
        follower = p.evaluate("""()=>{
            const front=enemies().find(z=>z.mode===8 && z.focus===selfRow().room);
            return enemies().find(z=>z.mode===3 && !z.room && dist(front,z)>75 && dist(front,z)<180)?.id;
        }""")
        assert follower
        p.wait_for_timeout(390)
        snap(p, output, "through-window")
        wait(p, "enemies().some(z=>z.room===selfRow().room&&z.mode===4)")
        wait(street, f"enemies().some(z=>z.room==={room})")
        p.keyboard.press("Space")
        wait(p, "selfRow().hp===100 && document.querySelector('#energy-value').textContent<99")
        # B127. A grab cancels held attacks and requires distinct pushes.
        p.keyboard.down("j")
        try:
            held = False
            end = time.monotonic() + 28
            while time.monotonic() < end and p.evaluate("selfRow().kills<2"):
                row = p.evaluate("selfRow()")
                assert row["hp"], row
                if row["pose"] == 1:
                    held = True
                    p.keyboard.up("j")
                    p.keyboard.press("Space")
                elif held:
                    p.keyboard.down("j")
                    held = False
                p.wait_for_timeout(150)
            assert p.evaluate("selfRow().kills>=2"), p.evaluate("selfRow()")
            wait(street, f"worldRows[{follower}].room==={room}", 1700)
        finally:
            p.keyboard.up("j")
        assert p.evaluate("selfRow().room&&selfRow().gear<49152")
        snap(p, output, "indoor-defence")
        later = join()
        assert later.evaluate(f"worldRows[{room}].glass===0")
        print("B125: cracked glass, exterior peer, landing, indoor melee, late join")


def fence(binary, browser, output):
    """B125. Use the park perimeter to put a runner on the other side."""
    with session(binary, browser) as join:
        p = join()
        p.keyboard.press("c")
        wait(p, "selfRow().gear===8")
        for x, y in [(573, 550), (573, 1180), (826, 1180), (826, 876)]:
            p.evaluate(f"go({x},{y})")
            wait(p, f"atRest()&&selfRow().x==={x}&&selfRow().y==={y}", 11000)
        p.keyboard.press("c")
        wait(p, "enemies().some(z=>z.mode===9)")
        z = p.evaluate("enemies().find(z=>z.mode===9)")
        assert z["x"] < 615 and z["vx"] > 90 and not z["room"]
        p.wait_for_timeout(430)
        snap(p, output, "fence")
        wait(p, f"worldRows[{z['id']}].mode===4&&worldRows[{z['id']}].x>635")
        assert p.evaluate("selfRow().hp===100")
        wait(p, "selfRow().hp<100 && selfRow().body", 7600)
        print("B125: live runner vault, stumble, tackle in park")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    cases = [rig, health, rest, driving, breach, fence]
    parser.add_argument("--case", choices=[f.__name__ for f in cases])
    parser.add_argument("--channel", default="chrome")
    parser.add_argument("--screenshots", type=Path)
    options = parser.parse_args()
    if options.screenshots:
        options.screenshots.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=options.channel, headless=True)
        for case in cases:
            if not options.case or case.__name__ == options.case:
                case(options.binary.resolve(), browser, options.screenshots)
        browser.close()


if __name__ == "__main__":
    main()
