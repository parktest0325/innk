"""B116. Optional real-browser frame and download benchmark for the sample."""

import argparse
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import sync_playwright
from test_sidewalk import PROBE, ROOT, site
from test_world import server, wait

# Record time spent in callbacks that draw the street. A second pass for
# particles above it must not be mistaken for a new town render.
FRAMES = """
const raf=window.requestAnimationFrame;
window.stats={frames:[],times:[]};
window.requestAnimationFrame=cb=>raf(t=>{
  const old=scenes,start=performance.now();
  cb(t);
  if(old!==scenes){
    stats.frames.push(t);
    stats.times.push(performance.now()-start);
  }
});
"""

CROWD = """async n=>{
  const {WorldCodec,protocol}=await import('/_world/client.js');
  const room=(location.protocol==='https:'?'wss://':'ws://')+location.host+'/_world/town';
  async function join(){
    const ws=new WebSocket(room,protocol);
    const codec=new WorldCodec();
    ws.binaryType='arraybuffer';
    return await new Promise((resolve,reject)=>{
       const timeout=setTimeout(()=>reject(Error('crowd member did not join')),6000);
       ws.onmessage=e=>{
          const msg=codec.decode(e.data);
          if(msg.type==='welcome'){
            clearTimeout(timeout);
            ws.onmessage=null;
            resolve({ws,codec,id:msg.id});
          }
       };
    });
  }
  const peers=window.peers=[];
  for(let i=0;i<n;i+=10){
    const group=await Promise.all(Array.from({length:Math.min(10,n-i)},join));
    peers.push(...group);
  }
  let s=0;
  function move(){
    peers.forEach(({ws,codec},i)=>{
      const direction=(Math.floor(s/3)+i)%2===0?1:-1;
      ws.send(codec.encode({type:'walk',horizontal:i%3?direction:0,vertical:i%3?0:direction}));
    });
    s++;
  }
  move();window.timer=setInterval(move,450);
}"""


def sample(page, duration):
    page.evaluate("stats={frames:[],times:[],start:performance.now(),commands:outbox.length}")
    page.wait_for_timeout(duration * 1000)
    return page.evaluate("""()=>{
      const {frames,times,commands,start}=stats;
      const wall=(performance.now()-start)/1000;
      const count=frames.length;
      times.sort((a,b)=>a-b);
      const round=v=>Math.round(v*100)/100;
      const q=p=>round(times[Math.max(0,Math.ceil(count*p)-1)]||0);
      return {street_fps:round(count/wall),callback_p50_ms:q(.50),
        callback_p95_ms:q(.95),over_16_ms:times.filter(t=>t>16.7).length,
        frames:count,commands:outbox.length-commands};
    }""")


def inspect(browser, origin, args):
    page = browser.new_page(viewport={"width": 1440, "height": 954})
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script(PROBE + FRAMES)
    page.goto(origin)
    # B149. The benchmark measures a player, not an idle reader.
    assert page.evaluate("!connections")
    page.locator("#town-join").click()
    wait(page, "me && scenes>0 && ws.readyState===1")
    page.wait_for_timeout(1100)
    report = {"players": args.players, "duration": args.seconds}
    report["home"] = page.evaluate("""()=>{
       const assets=performance.getEntriesByType('resource').filter(r=>r.name.includes('/assets/'));
       const sum=k=>assets.reduce((a,b)=>a+b[k],0);
       return {resources:assets.length,compressed:sum('encodedBodySize'),raw:sum('decodedBodySize')};
    }""")
    report["idle"] = sample(page, args.seconds)
    # B133. Visible patrols move even without keypresses. The cadence
    # stays below the foreground animation rate without network polling.
    assert 2 < report["idle"]["street_fps"] <= 15 and report["idle"]["commands"] == 0, report
    print("Home and idle", report["home"], report["idle"], flush=True)
    # Run through the same unblocked back-and-forth stretch in both versions.
    page.evaluate("""()=>{
       let i=0;
       window.run=setInterval(()=>{
         command({type:'walk',horizontal:Math.floor(i++/2)%2?-1:1,vertical:0})
       },420)
    }""")
    page.wait_for_timeout(890)
    report["running"] = sample(page, args.seconds)
    page.evaluate("clearInterval(run);command({type:'walk',horizontal:0,vertical:0})")
    print("Running", report["running"], flush=True)
    if args.players > 1:
        # This second page holds the other inputs without rendering them.
        crowd = browser.new_page()
        crowd.goto(origin + "/blog/")
        crowd.evaluate(CROWD, args.players - 1)
        page.bring_to_front()
        wait(page, f"Object.keys(visitors).length === {args.players}")
        page.wait_for_timeout(980)
        report["moving_crowd"] = sample(page, args.seconds)
        assert crowd.evaluate("peers.every(({ws})=>ws.readyState===1)")
        print("Crowd", report["moving_crowd"], flush=True)
        crowd.evaluate("clearInterval(timer);peers.forEach(({ws})=>ws.close())")
        crowd.close()
    assert not errors, errors
    page.goto(origin + "/blog/rust/world/")
    assert page.evaluate("""!connections && !performance.getEntriesByType('resource').some(
      r=>r.name.includes('/survival/')||r.name.includes('/_world/')||r.name.endsWith('/town.js'))""")
    page.close()
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    parser.add_argument("--channel", default="chrome")
    parser.add_argument("--players", type=int, choices=range(1, 101), default=100, metavar="1..100")
    parser.add_argument("--seconds", type=int, default=8)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    assert args.seconds >= 3
    with TemporaryDirectory() as tmp:
        folder = Path(tmp)
        config, origin = site(folder)
        with server(args.binary.resolve(), config, origin, cwd=folder), sync_playwright() as pw:
            browser = pw.chromium.launch(channel=args.channel, headless=True)
            report = inspect(browser, origin, args)
            browser.close()
    if args.output:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
