"""B106. Measure contacts on the world plane and the legs Chrome paints."""
import argparse
import os
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright
from test_sidewalk import ROOT, site, visit
from test_world import server, wait

# B106. Count from the ground to the top of the head, without the local
# marker. The ground is the world origin for the standing pose.
STATURE = """async () => {
    const {animateWalker}=await import('/assets/gait.js');
    const {RISE}=await import('/assets/projection.js');
    const {walker}=await import('/assets/walker.js');
    const tile=document.createElement('canvas');
    tile.width=64;tile.height=78;
    const ctx=tile.getContext('2d',{willReadFrequently:true});
    ctx.translate(32,59);
    const heights=[];
    for(let i=0;i<32;i++){
        const a=i*Math.PI/16;
        const p={id:5,lookX:Math.cos(a),lookY:Math.sin(a)*.5,u:0,v:0,vx:0,vy:0};
        animateWalker(p,1/60,0,false);
        ctx.clearRect(-32,-59,64,78);
        walker(ctx,p,0,false,false,true);
        const data=ctx.getImageData(0,0,64,59).data;
        const top=data.findIndex((alpha,k)=>k%4===3&&alpha>=128);
        const height=59-Math.floor(top/256);
        if(top<0||Math.abs(height-1.78*RISE)>1.2)throw Error('Unexpected height '+height);
        heights.push(height);
    }
    return [Math.min(...heights), Math.max(...heights)];
}"""


# The two ground axes use the same units, projecting y at half height.
# Verify the simulation across frame rates and directions without a debug API.
STRIDES = """async () => {
    const {animateWalker,skeleton,WALKER_SCALE}=await import('/assets/gait.js');
    const {walker}=await import('/assets/walker.js');
    const tile=document.createElement('canvas');
    tile.width=64;tile.height=78;
    const ctx=tile.getContext('2d',{willReadFrequently:true});
    ctx.translate(32,59);
    let contacts=0, anchored=0, cases=0;
    for(const fps of [24,60,120])for(const speed of [1.85,4.6])
      for(let k=0;k<16;k++){
        const a=k*Math.PI/8,dt=1/fps;
        const p={id:4,lookX:Math.cos(a),lookY:Math.sin(a)*.5,u:0,v:0,vx:speed,vy:0};
        animateWalker(p,dt,0,false);
        let old=null,hits=0,air=0,maxLift=0;
        const poses=new Set();
        for(let i=0;i<fps*5;i++){
            const d=speed*dt;
            p.u+=p.lookX*d*16*Math.SQRT2;
            p.v+=p.lookY*d*16*Math.SQRT2;
            animateWalker(p,dt,d,false);
            if(i<fps) continue;
            const g=p.gait;
            if(p.footprint) {
              hits++;
              if(!g.feet.some(f=>f.planted && Math.hypot(f.x-p.footprint.u, f.y-p.footprint.v*2)<1.01))
                throw Error('Snow mark missed heel strike');
            }
            if(!g.feet.some(f=>f.planted))air++;
            for(const f of g.feet){
                const previous=old?.find(a=>a.side===f.side);
                if(previous?.planted&&f.planted){
                    if(previous.x!==f.x||previous.y!==f.y)throw Error('Planted foot slid');
                    anchored++;
                }
                maxLift=Math.max(maxLift,f.z);
            }
            old=g.feet.map(f=>({...f}));
            if(i<fps*2&&fps===24){
                ctx.clearRect(-32,-59,64,78);
                walker(ctx,p,i*1000*dt,true,false,k%2===0);
                const feet=ctx.getImageData(0,45,64,28).data;
                let hash=0;
                for(let n=3;n<feet.length;n+=4)hash=(Math.imul(hash,31)+feet[n])|0;
                poses.add(hash);
                const {legs}=skeleton(g,false);
                if(!legs.flatMap(l=>[...l.toe,...l.knee]).every(Number.isFinite))
                    throw Error('Non-finite joint');
                // Compare projected contacts as well as the logical foot.
                for (const f of g.feet) if(f.planted&&f.pitch===0){
                    const {heel}=legs.find(l=>l.side===f.side);
                    const actual=g.x+WALKER_SCALE*heel[0];
                    const expected=f.x-WALKER_SCALE*1.12*Math.cos(f.angle);
                    if(Math.abs(actual-expected)>.001)throw Error('Scaled boot slid');
                }
            }
        }
        if(fps===24&&poses.size<15)throw Error('Feet did not animate');
        if(speed===1.85&&(air||hits<8||hits>9||maxLift<2.5))throw Error('Bad walk cycle');
        if(speed===4.6&&(!air||hits<12||hits>14||maxLift<7))throw Error('Bad run cycle');
        p.vx=0;
        for(let i=0;i<fps*.4;i++)animateWalker(p,dt,0,false);
        if(animateWalker(p,dt,0,false)||!p.gait.feet.every(f=>f.planted&&f.z===0))
            throw Error('Did not settle');
        contacts+=hits;
        cases++;
    }
    // A planted boot stays fixed through reversals. A second keypress can
    // interrupt the settling step before the lifted foot has come down.
    let turns=0;
    for (const fps of [24,60,120]) for (const mode of ['reverse','corner','resume']){
        const p={id:1,u:0,v:0,lookX:1,lookY:0,vx:0,vy:0};
        const dt=1/fps;
        animateWalker(p,dt,0,false);
        let last;
        for(let i=0;i<fps*5;i++){
            const t=i*dt;
            const a=mode==='corner' ? Math.floor(t/.16)*Math.PI*.75 : mode==='resume' ? 0 :
                Math.floor(t/.55)%2*Math.PI;
            p.lookX=Math.cos(a);
            p.lookY=Math.sin(a)*.5;
            const speed=mode==='resume'?(t%.42>.35 ? 0 : t%.42<.24 ? 1.85 : 3.2) :
                mode==='corner' ? 4.6 : 1.85;
            p.vx=p.lookX*speed;
            p.vy=p.lookY*2*speed;
            p.u+=p.vx*16*Math.SQRT2*dt;
            p.v+=p.vy*8*Math.SQRT2*dt;
            animateWalker(p,dt,speed*dt,false);
            const g=p.gait;
            const {pelvis}=skeleton(g,false);
            if(mode==='reverse'&&!g.feet.some(f=>f.planted))throw Error('Airborne turn');
            if(!Number.isFinite(pelvis)||pelvis<16||last&&Math.abs(pelvis-last.pelvis)>4)
                throw Error('Hip snapped during '+mode);
            g.feet.forEach((f,j)=>{
                if(f.planted&&f.z!==0)throw Error('Foot planted in midair');
                if(!last)return;
                const prev=last.feet[j];
                if(f.planted&&prev.planted&&(f.x!==prev.x||f.y!==prev.y))
                    throw Error('Pivot slid');
                if(mode==='corner'&&Math.abs(f.angle-prev.angle)>60*dt)
                    throw Error('Boot flipped while turning');
            });
            last={pelvis,feet:g.feet.map(f=>({...f}))};
        }
        turns++;
    }
    // B106. After a quick stop the first smoothed displacement can still
    // be small, while the authoritative velocity is already a run.
    for(const fps of [24,60,120]){
        const p={id:1,u:0,v:0,lookX:1,lookY:0,vx:0,vy:0};
        const dt=1/fps;
        animateWalker(p,dt,0,false);
        p.vx=4.6;
        const distance=dt*1.2;
        p.u=distance*16*Math.SQRT2;
        animateWalker(p,dt,distance,false);
        if(!p.gait.active||p.gait.jog<.95)throw Error('Lost running stride on redirect');
    }
    return {contacts,anchored,cases,turns};
}"""

# Observe actual foot strokes in the live renderer as well. This catches the
# original error where reduced-motion rendered the idle sprite during travel.
SOLE_PROBE = """()=>{
  const proto=CanvasRenderingContext2D.prototype;
  const line=proto.lineTo,stroke=proto.stroke;
  window.soles=new Set();
  const points=[];
  proto.lineTo=function(x,y){
    if(this.canvas.id==='streets'){
      points.push([x.toFixed(1),y.toFixed(1)]);
      if(points.length>2)points.shift();
    }
    return line.apply(this,arguments);
  }
  proto.stroke=function(){
    if(this.canvas.id==='streets'&&this.strokeStyle==='#e1c187')soles.add(JSON.stringify(points));
    return stroke.apply(this,arguments);
  };
}"""


def movement(browser, origin, option):
    errors = []
    page = visit(browser, origin, errors)
    page.emulate_media(reduced_motion=option)
    page.evaluate(SOLE_PROBE)
    if option == "no-preference":
        print("B106: standing height across 32 directions (px)", page.evaluate(STATURE))
        report = page.evaluate(STRIDES)
        assert report["cases"] == 96 and report["turns"] == 9 and report["anchored"] > 10000
        print("B106: gait and contacts", report)
    page.keyboard.down("d")
    wait(page, "visitors[me].vx>0")
    # B132. The first nonzero tick already has the full running speed.
    assert 324 <= page.evaluate("visitors[me].vx") <= 326
    page.wait_for_timeout(515)
    page.keyboard.up("d")
    wait(page, "atRest() && visitors[me].x>100")
    count = page.evaluate("soles.size")
    assert count >= 16, (option, count)
    page.wait_for_timeout(700)
    page.evaluate("soles.clear()")
    page.wait_for_timeout(220)
    assert page.evaluate("soles.size===0")
    page.keyboard.down("a")
    wait(page, "visitors[me].vx<0 && soles.size>=10")
    page.keyboard.up("a")
    wait(page, "atRest()")
    print(f"B106: live canvas, {option}, {count} different sole positions")
    page.close()
    assert not errors, errors


def tap_and_observe(browser, origin):
    """B106. A short touch runs even when the viewer reduces motion."""
    errors = []
    observer = visit(browser, origin, errors)
    actor = visit(browser, origin, errors, mobile=True)
    who = actor.evaluate("me")
    wait(observer, f"!!visitors[{who}]")
    for page in (actor, observer):
        page.emulate_media(reduced_motion="reduce")
        page.evaluate(SOLE_PROBE)
    start = actor.evaluate("visitors[me].x")
    box = actor.locator("#streets").bounding_box()
    actor.touchscreen.tap(box["x"] + box["width"] * .5 - 21, box["y"] + box["height"] * .565)
    wait(observer, f"visitors[{who}].vx<0")
    assert -326 <= observer.evaluate(f"visitors[{who}].vx") <= -324
    wait(actor, f"atRest() && visitors[me].x < {start - 45}")
    wait(observer, f"!visitors[{who}].vx && visitors[{who}].x < {start - 45}")
    assert actor.evaluate("visitors[me]") == observer.evaluate(f"visitors[{who}]")
    counts = [p.evaluate("soles.size") for p in (actor, observer)]
    assert min(counts) >= 12, counts
    print(f"B106: touch running, distinct sole positions on mobile and observer {counts}")
    actor.close()
    observer.close()
    assert not errors, errors


def momentum(browser, origin):
    """B106. Retarget a run by mouse/touch without an intermediate stop."""
    for mobile in (False, True):
        errors = []
        actor = visit(browser, origin, errors, mobile=mobile)
        observer = visit(browser, origin, errors)
        who = actor.evaluate("me")
        wait(observer, f"!!visitors[{who}]")
        # Compare each server velocity, including any stops between clicks.
        observer.evaluate("""id=>{
            window.changes=[];
            visitors=new Proxy(visitors,{set(target,key,p){
                if(Number(key)===id)changes.push([p.vx,p.vy]);
                target[key]=p;
                return true;
            }});
        }""", who)

        def point(x, actor=actor, mobile=mobile):
            xy = actor.evaluate("""x=>{
                const c=document.querySelector('#streets'), b=c.getBoundingClientRect();
                const pt=c.getContext('2d').getTransform().transformPoint({x:x*32,y:0});
                return [b.x+pt.x*b.width/c.width,b.y+pt.y*b.height/c.height];
            }""", x)
            if mobile:
                actor.touchscreen.tap(*xy)
            else:
                actor.mouse.click(*xy, delay=85)

        # B106, B112. Earlier visitors can leave a zombie on the test
        # street. A tap on its body is a chase command, not the intended
        # horizontal run. Pick unobstructed ground on both sides.
        def clear_lane(options, actor=actor):
            return actor.evaluate("""xs=>{
                const occupied=Object.values(worldRows).filter(z=>z.kind==='infected' && z.hp);
                return xs.find(x=>!occupied.some(z=>{
                    const dx=x*32-(z.x-z.y)*.16,dy=17-(z.x+z.y)*.08;
                    return Math.hypot(dx,dy*.60)<18;
                }));
            }""", options)

        right = clear_lane([2.55, 1.85, 2.92, 1.72, 4.18])
        left = clear_lane([-2.55, -3.12, -3.74, -4.25])
        assert right and left, "need clear road for the retarget test"
        point(right)
        wait(observer, f"visitors[{who}].vx>300 && visitors[{who}].vy < -300")
        observer.evaluate("changes.length=0")
        point(left)
        wait(observer, f"visitors[{who}].vx<0")
        first = observer.evaluate("changes[0]")
        assert first[0] < -300 and first[1] > 300, (mobile, first)
        assert actor.evaluate("outbox.join(',')==='5,5'"), actor.evaluate("outbox")
        wait(actor, "atRest() && visitors[me].x < -220")
        wait(observer, f"!visitors[{who}].vx && visitors[{who}].x < -220")
        # Switch to keys straight after a waypoint, then release and reverse.
        actor.keyboard.down("d")
        wait(observer, f"visitors[{who}].vx>0")
        assert observer.evaluate(f"visitors[{who}].vx>300")
        actor.keyboard.up("d")
        wait(observer, f"!visitors[{who}].vx")
        actor.wait_for_timeout(65)
        actor.keyboard.down("a")
        wait(observer, f"visitors[{who}].vx<0")
        assert observer.evaluate(f"visitors[{who}].vx < -300")
        actor.keyboard.up("a")
        wait(actor, "atRest()")
        actor.wait_for_timeout(510)
        actor.keyboard.down("d")
        wait(observer, f"visitors[{who}].vx>0")
        assert observer.evaluate(f"324<=visitors[{who}].vx && visitors[{who}].vx<=326")
        if not mobile:
            # A drag replaces the held key immediately and must cancel the
            # 200 ms stationary press timer. Only mouse-up should stop it.
            wait(actor, "visitors[me].vx>300")
            box = actor.locator("#streets").bounding_box()
            x = box["x"] + box["width"] * .5
            y = box["y"] + box["height"] * .565
            actor.mouse.move(x, y)
            actor.mouse.down()
            actor.mouse.move(x - 50, y)
            wait(actor, "visitors[me].vx<0")
            assert actor.evaluate("visitors[me].vx<-300")
            actor.wait_for_timeout(270)
            assert actor.evaluate("visitors[me].vx<-300")
            actor.mouse.up()
        actor.keyboard.up("d")
        wait(actor, "atRest()")
        observer.close()
        actor.close()
        assert not errors, errors
        print("B106: redirected at a run, resumed at speed, ran after a pause,",
              "touch" if mobile else "mouse")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release" /
                        ("innk.exe" if os.name == "nt" else "innk"))
    parser.add_argument("--channel", default="chrome")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as d:
        root = Path(d)
        config, origin = site(root)
        with server(args.binary.resolve(), config, origin, cwd=root), sync_playwright() as pw:
            browser = pw.chromium.launch(channel=args.channel, headless=True)
            for mode in ("no-preference", "reduce"):
                movement(browser, origin, mode)
            tap_and_observe(browser, origin)
            momentum(browser, origin)
            browser.close()


if __name__ == "__main__":
    main()
