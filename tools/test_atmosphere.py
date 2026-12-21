"""B107–B110. Two real browsers and disposable, server-selected forecasts."""
import argparse
import os
import re
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from test_sidewalk import ROOT, site, visit
from test_town import board_red
from test_world import server, wait
from websockets.sync.client import connect
from world_codec import WorldCodec


@contextmanager
def weather(binary, mode, power, hour=12, age=60, schedule=None):
    """Test only. Set the Lua clock in the copy before starting the server."""
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        config, origin = site(folder)
        script = folder / "themes/sidewalk/server/world.lua"
        source = script.read_text(encoding="utf8")
        rows = schedule or f"{{{{{mode}, {power}, 900}}}}"
        source, count = re.subn(r"(?s)local forecast = \{.*?\n\}", "local forecast = " + rows, source)
        assert count == 1 and "9*60, 60" in source
        source = source.replace("9*60, 60", f"{(int(hour * 60) - age) % 1440}, 60")
        script.write_text(source.replace("world.time()", f"(world.time()+{age})"), encoding="utf8")
        with server(binary, config, origin, cwd=folder):
            yield origin


def snap(page, output, name):
    if output:
        page.screenshot(path=output / f"sidewalk-{name}.png")


# B107. The game may stop drawing while the page is in the background.
# Exercise the receiver without paint() to guard against unbounded DOM growth.
CHAT_BURST = """async ()=>{
    const {createChat}=await import('/assets/chat.js');
    const root=document.querySelector('#town').cloneNode(true);
    const chat=createChat(root,()=>{},()=>{});
    chat.schema({text_limit:240});
    chat.join(1);
    for(let i=2;i<=201;i++)chat.receive({type:'chat',speaker:i,message:String(i)});
    const history=root.querySelectorAll('#chat-log p');
    const voices=root.querySelectorAll('#voices span');
    return [history.length,voices.length,voices[0].textContent,voices[voices.length-1].textContent];
}"""


def check_chat(browser, origin, output):
    """B107. The speaker, text limits, IME and HTML display must agree."""
    errors = []
    a = visit(browser, origin, errors)
    b = visit(browser, origin, errors, mobile=True)
    expect(a.locator("#presence")).to_have_text("2명 접속 중")
    first = a.evaluate("me")
    pos = a.evaluate("visitors[me]")
    entry = a.locator("#chat-input")
    panel = a.locator("#chat-panel")
    expect(panel).to_be_visible()
    expect(entry).not_to_be_editable()
    expect(a.locator("#chat-toggle, #chat-preview")).to_have_count(0)
    box = panel.bounding_box()
    assert box and box["width"] > 0 and box["height"] > 0
    a.keyboard.press("Enter")
    expect(entry).to_be_editable()
    expect(entry).to_be_focused()
    assert panel.bounding_box() == box
    a.keyboard.type("wasd em")
    a.keyboard.press("ArrowLeft")
    a.keyboard.press("Space")
    assert a.evaluate("visitors[me]") == pos
    assert a.evaluate("!outbox.length")
    entry.fill("한" * 81)
    expect(entry).to_have_attribute("aria-invalid", "true")
    expect(a.locator("#chat-send")).to_be_disabled()
    entry.press("Enter")
    assert a.evaluate("!outbox.length")
    text = "안녕하세요. 슈퍼 앞에서 만나요!"
    entry.fill(text)
    entry.dispatch_event("compositionstart")
    entry.press("Enter")
    assert a.evaluate("!outbox.length")
    entry.dispatch_event("compositionend")
    entry.press("Enter")
    expect(entry).not_to_be_editable()
    expect(entry).to_have_value("")
    expect(a.locator("#streets")).to_be_focused()
    assert panel.bounding_box() == box
    expect(b.locator("#chat-log")).to_contain_text(text)
    expect(b.locator("#voices span")).to_have_text(text)
    expect(b.locator("#chat-log b")).to_have_text(f"방문자 {first}")
    assert a.evaluate("outbox") == [len(text.encode("utf8")) + 2]
    a.evaluate("command({type:'say',message:'아직 대기 중'})")
    wait(a, "denied.includes(4)")
    expect(b.locator("#chat-log")).not_to_contain_text("아직 대기 중")
    mobile = b.locator("#chat-input")
    expect(mobile).to_be_visible()
    expect(mobile).not_to_be_editable()
    mobile_box = b.locator("#chat-panel").bounding_box()
    mobile.tap()
    expect(mobile).to_be_focused()
    mobile.fill("네, 곧 갈게요 👋")
    assert b.locator("#chat-panel").bounding_box() == mobile_box
    snap(b, output, "chat-mobile-input")
    b.locator("#chat-send").tap()
    expect(mobile).not_to_be_editable()
    expect(b.locator("#streets")).to_be_focused()
    assert b.locator("#chat-panel").bounding_box() == mobile_box
    expect(a.locator("#chat-log")).to_contain_text("네, 곧 갈게요 👋")
    expect(a.locator("#voices span")).to_have_count(2)
    snap(a, output, "chat")
    snap(b, output, "chat-mobile")
    a.keyboard.press("Enter")
    entry.fill("전송하지 않는 초안")
    a.keyboard.press("Escape")
    expect(panel).to_be_visible()
    expect(entry).not_to_be_editable()
    expect(a.locator("#streets")).to_be_focused()
    expect(b.locator("#chat-log span")).to_have_count(2)
    entry.click()
    expect(entry).to_have_value("전송하지 않는 초안")
    entry.fill("   ")
    entry.press("Enter")
    expect(entry).not_to_be_editable()
    expect(b.locator("#chat-log span")).to_have_count(2)
    late = visit(browser, origin, errors)
    expect(late.locator("#chat-log span")).to_have_count(0)
    expect(late.locator("#voices span")).to_have_count(0)
    a.keyboard.press("Enter")
    tag = "<strong>글자 그대로</strong>"
    entry.fill(tag)
    expect(a.locator("#chat-send")).to_be_enabled()
    entry.press("Enter")
    expect(late.locator("#chat-log span")).to_have_text(tag)
    expect(late.locator("#chat-log strong")).to_have_count(0)
    assert a.evaluate("forecasts.length===1")
    expect(entry).not_to_be_editable()
    # Movement resumes after sending without a separate Escape press.
    a.keyboard.down("ArrowRight")
    wait(late, f"visitors[{first}].vx>0")
    a.keyboard.press("Enter")
    wait(a, "atRest()")
    expect(entry).to_be_focused()
    a.keyboard.up("ArrowRight")
    a.keyboard.press("Escape")
    expect(entry).not_to_be_editable()
    assert panel.bounding_box() == box
    expect(late.locator("#voices span")).to_have_count(0, timeout=6500)
    assert late.evaluate(CHAT_BURST) == [50, 50, "152", "201"]
    # B107. Keep the input in place even when the socket needs to rejoin.
    late.keyboard.press("Enter")
    draft = late.locator("#chat-input")
    draft.fill("전송하지 않은 메시지")
    late.evaluate("ws.close()")
    expect(draft).to_be_visible()
    expect(draft).to_be_disabled()
    wait(late, "connections===2 && atRest()")
    expect(draft).to_be_enabled()
    expect(draft).not_to_be_editable()
    expect(draft).to_have_value("")
    expect(late.locator("#chat-log span")).to_have_count(0)
    for page in (late, b, a):
        page.close()
    assert not errors, errors
    print("B107: fixed chat, Enter to send and return, touch, IME, emoji, cooldown and no history")


def wire_chat(origin):
    """B107. A maximum length message uses only the defined suffix."""
    with connect(origin.replace("http:", "ws:") + "/_world/town", origin=origin,
                 subprotocols=["innk.world.v2"], proxy=None, close_timeout=1) as sock:
        codec = WorldCodec(sock.recv(timeout=5))
        welcome = codec.read(sock.recv(timeout=5))
        assert codec.schema["text_limit"] == 240
        assert not welcome["events"]
        words = "가" * 80
        payload = codec.encode("say", message=words)
        assert len(payload) == 242
        sock.send(payload)
        deadline = time.monotonic() + 4
        while True:
            pkt = sock.recv(timeout=max(0, deadline - time.monotonic()))
            msg = codec.read(pkt)
            if msg["events"]:
                assert msg["events"] == [{"type": "chat", "speaker": welcome["id"], "message": words}]
                break
        # B97, B107. A normal departure must not look like a broken socket.
        sock.close(code=1000, reason="leaving town")
        assert (sock.close_code, sock.close_reason) == (1000, "leaving town")


AIR = """()=>{
    const air=document.querySelector('#air');
    const data=air.getContext('2d').getImageData(0,0,air.width,air.height).data;
    let total=0,inside=0;
    for(let y=0;y<air.height;y++)for(let x=0;x<air.width;x++){
        if(data[(y*air.width+x)*4+3]>5){
            total++;
            if(x>air.width*.48&&x<air.width*.52&&y>air.height*.36&&y<air.height*.49)inside++;
        }
    }
    return [total,inside];
}"""


# B110. Compare actual precipitation between two street draws. No commands
# or server-side weather changes should be needed to keep particles falling.
AIR_MOTION = """async () => {
    const air=document.querySelector('#air'),ctx=air.getContext('2d');
    const frames=new Set(), before=scenes, start=performance.now();
    // B110. A 32 Hz display should get about 30 air paints, not 16.
    const clear=ctx.clearRect;
    let paints=0,ticks=0,raf;
    ctx.clearRect=function(...args){paints++;return clear.apply(this,args);};
    function count(){ticks++;raf=requestAnimationFrame(count);}
    raf=requestAnimationFrame(count);
    try {
        for(let i=0;i<12;i++){
            await new Promise(resolve=>setTimeout(resolve,75));
            const alpha=ctx.getImageData(30,30,214,168).data;
            let sum=0;
            for(let pos=3;pos<alpha.length;pos+=4)sum=(Math.imul(sum,31)+alpha[pos])|0;
            frames.add(sum);
        }
    } finally {
        cancelAnimationFrame(raf);
        delete ctx.clearRect;
    }
    const target=Math.min(ticks,(performance.now()-start)*30/1000);
    return {frames:frames.size,paints,target,street:scenes-before,elapsed:performance.now()-start,
            commands:outbox.length,forecasts:forecasts.length};
}"""


def check_precipitation(page, name):
    for option in ("reduce", "no-preference"):
        page.emulate_media(reduced_motion=option)
        report = page.evaluate(AIR_MOTION)
        # B133. Rain still runs independently. Only an on-screen patrol
        # can raise the idle street cadence above the lighting sample.
        maximum = 2 if option == "reduce" else 2 + report["elapsed"] / 75
        assert report["frames"] >= 8 and report["street"] <= maximum, (name, option, report)
        assert report["commands"] == 0 and report["forecasts"] == 1, report
        assert report["paints"] >= 0.75 * report["target"], (name, option, report)
        print(f"B110: {name}, {option}, {report['frames']}/12 distinct samples at rest, "
              f"{report['paints']} paints for a target of {report['target']:.1f}")


def check_inside(browser, origin, output):
    """B108, B110. Same canvas and projection. Rain is outside the cutaway."""
    errors = []
    page = visit(browser, origin, errors)
    before = page.evaluate("""()=>{
      window.original=document.querySelector('#streets');
      window.oldCamera=original.getContext('2d').getTransform().a;
      return [original.width,original.height];
    }""")
    assert page.evaluate(AIR)[0] > 500
    check_precipitation(page, "rain")
    snap(page, output, "rain")
    box = page.locator("#streets").bounding_box()
    page.mouse.click(box["x"] + box["width"] * .435, box["y"] + box["height"] * .19)
    wait(page, "visitors[me].room!==0")
    page.wait_for_timeout(800)
    expect(page.locator("#place")).to_contain_text("한빛슈퍼")
    assert len(page.context.pages) == 1 and page.url == origin + "/"
    assert page.evaluate("original===document.querySelector('#streets') && connections===1")
    assert page.evaluate("[original.width,original.height]") == before
    assert page.evaluate("original.getContext('2d').getTransform().a===oldCamera")
    for _ in range(5):
        area, covered = page.evaluate(AIR)
        assert area > 500 and covered == 0, (area, covered)
        page.wait_for_timeout(85)
    snap(page, output, "rain-inside")
    page.evaluate("go(-770,-531)")
    wait(page, "!visitors[me].room && atRest()")
    page.wait_for_timeout(700)
    # B134. Sample a known patch of dry floor behind the open door from
    # the sidewalk, using the same projection as the ground in the scene.
    assert page.evaluate("Object.values(worldRows).find(b=>b.kind==='building'&&b.model===1).open")
    threshold = AIR.replace("air.width*.48&&x<air.width*.52", "air.width*.5-14&&x<air.width*.5+14").replace(
        "air.height*.36&&y<air.height*.49", "air.height*.565-68&&y<air.height*.565-38"
    )
    for _ in range(4):
        area, covered = page.evaluate(threshold)
        assert area > 500 and covered == 0, (area, covered)
        page.wait_for_timeout(70)
    assert page.evaluate("original.getContext('2d').getTransform().a===oldCamera")
    assert page.evaluate("staticUpdates===0 && forecasts.length===1")
    assert page.evaluate(AIR)[0] > 500
    assert not errors, errors
    page.close()
    print("B108/B110: preserved camera, same canvas, shelter, outdoor rain and exit")


# B109. Exercise the actual DOM across five-minute boundaries and midnight.
CLOCK = """async ()=>{
    const {createSky,SUN}=await import('/assets/sky.js');
    const root=document.querySelector('#sky').cloneNode(true);
    const clock=createSky(root);
    clock.update({seconds:23*3600+50*60,rate:60,power:80,weather:SUN,
                  previous:0,previousPower:0,age:0},0);
    const labels=[];
    for(const ms of [0,1000,4999,5000,9999,10000,14999,15000]){
        const n=clock.sample(ms);
        if(Math.abs(n.seconds-(85800+ms*.06)%86400)>.001)throw Error("Rounded light clock");
        if(Math.abs(n.nextClock-(Math.floor(ms/5000)+1)*5000)>.001)throw Error("Missed clock boundary");
        labels.push(root.querySelector('#game-time').textContent);
    }
    return labels;
}"""


SAMPLE = """async ()=>{
    const {sampleSky,SUN,RAIN,STORM,SNOW}=await import('/assets/sky.js');
    const read=(weather,t,previous=SUN,power=90)=>sampleSky({
        seconds:86370,rate:60,power,weather,previous,previousPower:90,age:0
    },t);
    const rise=sampleSky({seconds:6*3600,rate:60,power:80,weather:SUN,previous:0,previousPower:0,age:0},0);
    const day=sampleSky({seconds:12*3600,rate:60,power:80,weather:SUN,previous:0,previousPower:0,age:0},0);
    const r=read(RAIN,15),s=read(SNOW,20);
    return [
       read(SUN,1).seconds===30 && read(SUN,1).night===1 && day.night===0,
       rise.amber>.7 && rise.night>0 && rise.night<1,
       read(RAIN,0).wet===0 && r.wet>.4 && read(RAIN,50).wet>r.wet,
       read(SNOW,0).cover===0 && s.cover>.35 && read(SNOW,60).cover>s.cover,
       read(SUN,10,RAIN).wet>0 && read(SUN,70,RAIN).wet===0,
       read(SUN,10,SNOW).cover>0 && read(SUN,10,SNOW).wet>0 && read(SUN,70,SNOW).cover===0,
       read(STORM,12).lights>0 && read(STORM,12).showers===.9,
       !read(RAIN,15,SUN,0).showers && !read(SNOW,15,SUN,0).flakes
    ];
}"""


# B110. Draw the real modules offscreen to exercise effects which last only
# a fraction of a second, without depending on a screenshot's capture time.
EFFECTS = """async ()=>{
  const {createAir}=await import('/assets/air.js');
  const {groundWeather}=await import('/assets/surfaces.js');
  const {drawCar}=await import('/assets/vehicle.js');
  const {sampleSky,SUN,RAIN,STORM,SNOW}=await import('/assets/sky.js');
  const canvas=document.createElement('canvas'),w=canvas.width=340,h=canvas.height=208;
  const ctx=canvas.getContext('2d',{willReadFrequently:true});
  const view={x:0,y:0,w,h,scale:1};
  const sky=(weather,power,age)=>sampleSky(
    {weather,power,previous:SUN,previousPower:80,rate:60,seconds:43200,age:0},age);
  const pixels=()=>ctx.getImageData(0,0,w,h).data;
  const count=data=>new Uint32Array(data.buffer).reduce((n,p)=>n+(p!==0),0);
  const equal=(a,b)=>a.every((v,i)=>b[i]===v);
  const air=createAir(canvas);
  const draw=(weather,power,t,reduced=false)=>{
    air(view,sky(weather,power,t),null,reduced);
    return pixels();
  };
  const light=draw(RAIN,20,1);
  const heavy=draw(RAIN,97,1);
  const moving=!equal(heavy,draw(RAIN,97,1.15));
  const pulse=count(draw(STORM,100,3.84));
  const noFlash=draw(STORM,100,3.84,true);
  const reduced=!equal(noFlash,draw(STORM,100,4,true))&&count(noFlash)<w*h*.5;
  const dry=!count(draw(SUN,80,30));
  const scene=groundWeather();
  const empty={lots:[]};
  const people=new Map(),cars=new Map();
  function ground(t,n=sky(SNOW,100,90)){
    ctx.clearRect(0,0,w,h);
    scene(ctx,empty,people,cars,n,view,t);
    return pixels();
  }
  const blank=ground(0);
  people.set(1,{room:0,footprint:{u:123,v:108,angle:0}});
  const walking=ground(1);
  people.clear();
  const marks=!equal(blank,walking)&&equal(blank,ground(60));
  people.set(1,{room:8,footprint:{u:123,v:108,angle:0}});
  const indoor=equal(blank,ground(61));
  people.clear();
  const car={x:9,y:1,width:1.8,length:4,tone:3,angle:0,model:13,u:142,v:110,cos:1,sin:0};
  cars.set(8,car);
  ground(62);
  car.x+=1.2;
  const tyres=!equal(blank,ground(62.1))&&equal(blank,ground(124));
  // Driving on dry asphalt must not leave tracks at the next snowfall.
  ground(125,sky(SUN,80,40));
  car.x+=1.2;
  const freshSnow=equal(blank,ground(180));
  const roof=n=>{
    ctx.clearRect(0,0,w,h);
    drawCar(ctx,car,false,n);
    const p=pixels();let snowy=0;
    for(let i=0;i<p.length;i+=4)if(p[i]>184&&p[i+1]>199&&p[i+2]>221&&p[i+3]>175)snowy++;
    return snowy;
  };
  const capped=roof(sky(SNOW,100,62))>roof(sky(SNOW,100,0))+150;
  return {strength:count(heavy)>2*count(light),moving,flash:pulse>w*h*.94,
          reduced,dry,marks,tyres,freshSnow,indoor,capped};
}"""


def check_day(browser, origin, weather_id, power, night, output, name):
    errors = []
    page = visit(browser, origin, errors)
    expect(page.locator("#sky")).to_have_attribute("data-weather", str(weather_id))
    expect(page.locator("#sky")).to_have_attribute("data-power", str(power))
    assert page.evaluate("document.querySelector('#sky').hasAttribute('data-night')") == night
    assert all(page.evaluate(SAMPLE))
    if name == "day":
        assert page.evaluate(CLOCK) == ["23:50"] * 3 + ["23:55"] * 2 + ["00:00"] * 2 + ["00:05"]
        effects = page.evaluate(EFFECTS)
        assert all(effects.values()), effects
        print("B110: rain density, lightning, reduced motion, drying, tracks and vehicle snow")
    clock = page.locator("#game-time").inner_text()
    frames = page.evaluate("scenes")
    page.wait_for_timeout(1350)
    assert int(clock[-2:]) % 5 == 0
    assert 1 <= page.evaluate("scenes") - frames <= 20  # B133. At most one patrol sample per 75 ms.
    if name == "day":
        expect(page.locator("#game-time")).not_to_have_text(clock, timeout=6500)
        assert int(page.locator("#game-time").inner_text()[-2:]) % 5 == 0
    assert page.evaluate("forecasts.length===1 && !outbox.length")
    count = page.evaluate(AIR)[0]
    assert (count > 0) == (weather_id >= 3 and power > 0), (weather_id, count)
    mean = page.evaluate("""()=>{
      const c=document.querySelector('#streets');
      const pixels=c.getContext('2d').getImageData(0,0,c.width,c.height).data;
      let total=0,n=0;
      for(let i=0;i<pixels.length;i+=52){total+=pixels[i]+pixels[i+1]+pixels[i+2];n+=3;}
      return total/n;
    }""")
    snap(page, output, name)
    if name == "night":
        board_red(page)
        page.wait_for_timeout(360)
        snap(page, output, "headlights")
    elif name == "snow":
        check_precipitation(page, "snow")
        page.keyboard.down("d")
        page.wait_for_timeout(1510)
        page.keyboard.up("d")
        wait(page, "atRest()")
        page.wait_for_timeout(455)
        snap(page, output, "footprints")
    page.close()
    assert not errors, errors
    print(f"B109/B110: {name}, {clock}, {power}%, average light {mean:.1f}, precipitation pixels {count}")
    return mean


def transition(browser, origin):
    """B109/B110. Existing peers get changes, late peers get the current age."""
    errors = []
    first = visit(browser, origin, errors)
    first.wait_for_timeout(1040)
    late = visit(browser, origin, errors, mobile=True)
    assert late.evaluate("forecasts[0].age") > first.evaluate("forecasts[0].age") + 700
    assert first.evaluate("forecasts.length===1")
    for p in (first, late):
        expect(p.locator("#conditions")).to_have_text("흐림")
    for value, level in ((18, "약"), (50, "중"), (99, "강")):
        for p in (first, late):
            expect(p.locator("#intensity")).to_have_text(f"{level} {value}%", timeout=8000)
            assert p.evaluate(AIR)[0] > 0
            assert p.evaluate("!outbox.length && !staticUpdates && connections===1")
        one = first.locator("#game-time").inner_text()
        two = late.locator("#game-time").inner_text()
        a, b = [sum(int(n)*v for n, v in zip(t.split(":"), (60, 1))) for t in (one, two)]
        assert a % 5 == b % 5 == 0
        # Visitors may have sampled on opposite sides of a display boundary.
        assert min((a - b) % 1440, (b - a) % 1440) <= 5
    for p in (first, late):
        expect(p.locator("#conditions")).to_have_text("맑음")
        assert p.evaluate(AIR)[0] == 0
        assert p.evaluate("forecasts.map(r=>r.power)") == [65, 18, 50, 99, 75]
        assert p.evaluate("connections===1 && !outbox.length")
    late.close()
    first.close()
    assert not errors, errors
    print("B109/B110: one welcome per visitor, four changes, independent clock and no client commands")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release" /
                        ("innk.exe" if os.name == "nt" else "innk"))
    parser.add_argument("--channel", default="chrome")
    parser.add_argument("--screenshots", type=Path)
    args = parser.parse_args()
    binary, output = args.binary.resolve(), args.screenshots
    if output:
        output.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=args.channel, headless=True)
        with weather(binary, "sun", 88) as origin:
            day = check_day(browser, origin, 1, 88, False, output, "day")
            check_chat(browser, origin, output)
            wire_chat(origin)
        with weather(binary, "sun", 88, hour=22) as origin:
            night = check_day(browser, origin, 1, 88, True, output, "night")
            assert night < day * .72
        with weather(binary, "sun", 98, hour=18.25) as origin:
            check_day(browser, origin, 1, 98, False, output, "sunset")
        with weather(binary, "clouds", 95) as origin:
            grey = check_day(browser, origin, 2, 95, False, output, "clouds")
            assert night < grey < day
        with weather(binary, "rain", 77) as origin:
            check_inside(browser, origin, output)
        with weather(binary, "storm", 90, hour=22) as origin:
            check_day(browser, origin, 4, 90, True, output, "storm")
        with weather(binary, "snow", 94) as origin:
            snow = check_day(browser, origin, 5, 94, False, output, "snow")
            assert snow > day
        with weather(binary, "rain", 0) as origin:
            check_day(browser, origin, 3, 0, False, None, "dry")
        schedule = "{{clouds,65,6},{rain,18,3},{rain,50,3},{storm,99,3},{sun,75,6}}"
        with weather(binary, None, None, hour=23.88, age=0, schedule=schedule) as origin:
            transition(browser, origin)
        browser.close()


if __name__ == "__main__":
    main()
