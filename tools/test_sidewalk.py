"""B102–B125. Exercise the sample village on an isolated copy of the site."""

import argparse
import asyncio
import os
import shutil
import socket
import tempfile
import time
import tomllib
from contextlib import AsyncExitStack
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from test_world import server, wait
from websockets.asyncio.client import connect as async_connect
from websockets.sync.client import connect
from world_codec import WorldCodec

ROOT = Path(__file__).resolve().parents[1]


def site(folder):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    for part in ("themes/default", "themes/sidewalk", "examples/sidewalk"):
        shutil.copytree(ROOT / part, folder / part)
    config = folder / "examples/sidewalk/config.toml"
    settings = config.read_text(encoding="utf8")
    settings = settings.replace(tomllib.loads(settings)["listen"], f"127.0.0.1:{port}")
    config.write_text(settings.replace("hot_reload = true", "hot_reload = false"), encoding="utf8")
    return config, f"http://127.0.0.1:{port}"


def movement(origin):
    """Check authoritative coordinates, independent of the renderer."""
    with connect(
        origin.replace("http:", "ws:") + "/_world/town",
        origin=origin,
        subprotocols=["innk.world.v2"],
        proxy=None,
        close_timeout=1,
    ) as sock:
        codec = WorldCodec(sock.recv(timeout=5))
        initial = sock.recv(timeout=5)
        welcome = codec.read(initial)
        me = welcome["id"]
        lots = [e for e in welcome["entities"] if e["kind"] in {"lot", "building", "vehicle"}]
        assert {1, 2, 3, 4, 5, 10, 12, 13, 30, 31, 32} <= {lot["model"] for lot in lots}
        assert codec.state[me]["x"] == codec.state[me]["y"] == 0
        assert len(codec.encode("walk", horizontal=1, vertical=0)) == 3
        assert len(codec.encode("go", x=1, y=2)) == 5
        print(f"B102: {len(lots)} outdoor objects, {len(initial)} bytes in first welcome")

        def stopped(command, **args):
            sock.send(codec.encode(command, **args))
            deadline = time.monotonic() + 6
            moving = False
            while True:
                msg = codec.read(sock.recv(timeout=max(0, deadline - time.monotonic())))
                assert all(row["kind"] in {"player", "infected", "sky", "supply"} for row in msg["entities"])
                p = codec.state[me]
                if p["vx"] or p["vy"]:
                    moving = True
                elif moving:
                    return p["x"], p["y"]

        # A missing keyup cannot leave continuous movement running forever.
        x, y = stopped("walk", horizontal=1, vertical=0)
        assert 100 < x < 440 and x == -y, (x, y)
        assert stopped("go", x=0, y=-1000) == (0, -1000)
        # The road at y=-10 m is flanked by a thin wall and the supermarket.
        right, y = stopped("go", x=1000, y=-1000)
        assert 550 <= right <= 584 and y == -1000, (right, y)
        left, y = stopped("go", x=-1000, y=-1000)
        assert -584 <= left <= -550 and y == -1000, (left, y)


# Listen to each real socket using an independent decoder. No test hooks in the theme.
PROBE = """
window.draws=0;
window.scenes=0;
window.forecasts=[];
window.faded=false;
window.connections=0;
window.me=null;
const draw=CanvasRenderingContext2D.prototype.drawImage;
CanvasRenderingContext2D.prototype.drawImage=function(...args){
  if (this.canvas.id==='streets') {
    draws++;
    if(args.length===9)scenes++;
    if (this.globalAlpha < 0.3) faded=true;
  }
  return draw.apply(this,args);
};
window.WebSocket=class extends WebSocket {
  constructor(...args) {
    super(...args);
    window.connections++;
    const pending=[];
    window.ws=this;
    window.visitors={};
    window.worldRows={};
    window.denied=[];
    window.staticUpdates=0;
    window.vehicleKills=0;
    window.combatEvents=[];
    window.attackTells=0;
    window.outbox=[];
    window.me=null;
    this.addEventListener('message', event=>{
      if (this.record) this.record(event.data);
      else pending.push(event.data);
    });
    import('/_world/client.js').then(({WorldCodec})=>{
      const codec=new WorldCodec();
      this.record=data=>{
        const msg=codec.decode(data);
        // B116. The schema describes entity types, not live map rows.
        if(msg.type==='schema')return;
        if(msg.type==='welcome') window.me=msg.id;
        for(const e of msg.events??[]) if(e.type==='denied'&&e.player===me)denied.push(e.reason);
        for(const e of msg.entities??[]){
          const previous=worldRows[e.id];
          worldRows[e.id]=e;
          if(e.kind==='infected'&&e.mode===2)attackTells++;
          if(e.kind==='player')visitors[e.id]=e;
          if(e.kind==='sky')forecasts.push(e);
          else if(msg.type==='delta'){
            // B125, B134. Windows and doors change. Geometry must stay static.
            if(['lot','fixture'].includes(e.kind))staticUpdates++;
            if(e.kind==='building'&&(!previous||e.glass>3||e.wood>5||(!e.wood&&!e.open)||
                Object.keys(e).some(k=>!['glass','wood','open'].includes(k)&&e[k]!==previous[k])))staticUpdates++;
          }
        }
        // B112. Match the driver's counter to confirmed vehicle impacts.
        for(const e of msg.events??[]){
          // B126–B130. Keep only recent confirmed actions for tests.
          if(e.type==='wind'||e.type==='impact'){
            combatEvents.push({...e,at:performance.now()});
            if(combatEvents.length>80)combatEvents.shift();
          }
          if(e.type==='impact' && e.move===5 && e.actor===me &&
             worldRows[e.target]?.kind==='infected' && !worldRows[e.target].hp)vehicleKills++;
        }
        for(const id of msg.removed??[]){delete visitors[id];delete worldRows[id];}
      };
      pending.forEach(this.record);
      window.command=cmd=>this.send(codec.encode(cmd));
      window.go=(x,y)=>command({type:'go',x,y});
    });
  }
  send(data){
    outbox.push(data.byteLength);
    super.send(data);
  }
};
window.atRest=()=>me && !visitors[me].vx && !visitors[me].vy;
"""


def check_heading(page, selector):
    """B102. Titles start with their own text on desktop and mobile."""
    title = page.locator(selector)
    expect(title).to_be_visible()
    assert not title.inner_text().lstrip().startswith("//")
    assert title.evaluate("el => getComputedStyle(el, '::before').content") == "none"


def visit(browser, origin, errors, mobile=False):
    page = browser.new_page(
        viewport={"width": 390, "height": 844} if mobile else {"width": 1440, "height": 954},
        is_mobile=mobile,
        has_touch=mobile,
    )
    page.set_default_timeout(9000)
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("console", lambda msg: errors.append(msg.text) if msg.type == "error" else None)
    page.add_init_script(PROBE)
    page.goto(origin)
    check_heading(page, ".latest-heading h1")
    # B149. No socket or imported module before the explicit action.
    assert page.evaluate("!connections && !document.querySelector('#town')")
    page.get_by_role("button", name="서버 접속", exact=True).click()
    wait(page, "me && draws>0 && document.querySelector('#town').dataset.state==='live'")
    assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
    return page


def b199_inn_mark(browser, origin):
    """B199. Keep the INN poses in one home link and use the resting pose in the tab."""
    page = browser.new_page(java_script_enabled=False, viewport={"width": 1280, "height": 840})
    page.goto(origin + "/blog/")
    brand = page.get_by_role("link", name="dongkim.dev 홈", exact=True)
    rest = brand.locator(".inn-mark .rest")
    wave = brand.locator(".inn-mark .wave")
    expect(rest).to_be_visible()
    expect(wave).to_be_hidden()
    icon = page.locator('link[rel="icon"]').get_attribute("href")
    response = page.request.get(origin + icon)
    assert response.ok and response.headers["content-type"] == "image/svg+xml"
    assert rest.get_attribute("d") in response.text()
    assert rest.get_attribute("d") != wave.get_attribute("d")
    title = brand.locator(".wordmark")
    position = title.bounding_box()
    brand.hover()
    expect(wave).to_be_visible()
    expect(rest).to_be_hidden()
    assert title.bounding_box() == position
    page.mouse.move(0, 0)
    expect(rest).to_be_visible()
    page.locator(".skip").press("Tab")
    expect(brand).to_be_focused()
    expect(wave).to_be_visible()
    brand.press("Enter")
    expect(page).to_have_url(origin + "/")
    page.close()

    touch = browser.new_page(is_mobile=True, has_touch=True, viewport={"width": 320, "height": 740})
    touch.goto(origin + "/projects/")
    mark = touch.locator(".inn-mark")
    point = mark.bounding_box()
    cdp = touch.context.new_cdp_session(touch)
    cdp.send("Input.dispatchTouchEvent", {
        "type": "touchStart", "touchPoints": [{"x": point["x"] + 12, "y": point["y"] + 10}],
    })
    expect(mark.locator(".wave")).to_be_visible()
    cdp.send("Input.dispatchTouchEvent", {"type": "touchCancel", "touchPoints": []})
    expect(mark.locator(".rest")).to_be_visible()
    expect(touch).to_have_url(origin + "/projects/")
    mark.tap()
    expect(touch).to_have_url(origin + "/")
    expect(mark.locator(".rest")).to_be_visible()
    assert touch.evaluate("document.documentElement.scrollWidth <= innerWidth")
    touch.close()
    print("B199: INN header, favicon, keyboard, touch and home link OK")


def b167_folder_menu(browser, origin, content):
    """B167. Check native disclosure, folder links and deep links without JS."""
    for path in ("rust/api/traits", "rust/io", "server/logs"):
        folder = content / path
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "intro.md").write_text(
            "---\ntitle: Guide\nvisibility: public\n---\nBody\n", encoding="utf8"
        )
    page = browser.new_page(java_script_enabled=False, viewport={"width": 1280, "height": 850})
    tree = page.locator("#navigation .tree")
    toggle = tree.get_by_label("Rust 하위 폴더", exact=True)
    opened = tree.locator("details[open] > summary")
    child = tree.locator('a[href="/blog/?folder=rust%2Fapi"]')
    icon = "el => getComputedStyle(el, '::before').maskImage"
    page.goto(origin + "/blog/")
    expect(opened).to_have_count(0)
    expect(child).to_be_hidden()
    expect(toggle.locator("svg")).to_be_hidden()
    closed = toggle.evaluate(icon)
    assert closed != "none"
    toggle.click()
    expect(child).to_be_visible()
    expect(opened).to_have_count(1)
    assert toggle.evaluate(icon) not in ("none", closed)
    assert page.url == origin + "/blog/"
    toggle.press("Space")
    expect(child).to_be_hidden()
    toggle.press("Enter")
    expect(child).to_be_visible()
    leaf = tree.locator('a[href="/blog/?folder=rust%2Fio"]')
    assert leaf.evaluate(icon) == closed
    assert abs(child.locator("span").bounding_box()["x"] - leaf.locator("span").bounding_box()["x"]) < 1
    child.click()
    expect(child).to_have_attribute("aria-current", "page")
    expect(opened).to_have_count(2)
    page.goto(origin + "/blog/rust/api/traits/intro/")
    expect(opened).to_have_count(2)
    expect(tree.locator("a[aria-current] span")).to_have_text("traits")
    expect(tree.locator("a[aria-current]")).to_be_visible()
    toggle.click()
    expect(child).to_be_hidden()
    assert page.url.endswith("/blog/rust/api/traits/intro/")
    page.close()

    touch = browser.new_page(is_mobile=True, has_touch=True, viewport={"width": 320, "height": 760})
    touch.goto(origin + "/blog/")
    expect(touch.locator("#navigation")).to_be_hidden()
    touch.locator("label[for=browse]").tap()
    expect(touch.locator(".tree details[open]")).to_have_count(0)
    touch.get_by_label("Rust 하위 폴더", exact=True).tap()
    expect(touch.locator('.tree a[href="/blog/?folder=rust%2Fapi"]')).to_be_visible()
    assert touch.evaluate("document.documentElement.scrollWidth <= innerWidth")
    touch.close()
    print("B167: folded tree, folder icons, keyboard, touch and selected path OK")


def b164_project_cards(browser, origin):
    """B164. Browse project summaries without loading the game, media or JavaScript."""
    page = browser.new_page(java_script_enabled=False)
    requests = []
    page.on("request", lambda req: requests.append(req.url))
    page.goto(origin)
    cards = page.locator(".latest + .home-projects .project-card")
    expect(cards.locator("h3")).to_have_text(["innk", "im-not-notion"])
    expect(cards.first.locator("p")).to_contain_text("마크다운")
    expect(cards.first.locator(".project-topics span")).to_have_text(["Rust", "Axum", "Lua"])
    for width in (1320, 768, 390, 320):
        page.set_viewport_size({"width": width, "height": 860})
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        first, second = [card.bounding_box() for card in cards.all()]
        if width == 1320:
            assert first["y"] == second["y"] and first["x"] < second["x"]
        else:
            assert first["y"] + first["height"] < second["y"]
    assert not any("/images/" in url or "/_world/" in url for url in requests)
    cards.first.focus()
    page.keyboard.press("Enter")
    page.wait_for_url(origin + "/projects/innk/")
    expect(page.locator("main h1")).to_have_text("innk")
    page.go_back()
    page.get_by_role("link", name="전체 프로젝트 보기").click()
    page.wait_for_url(origin + "/projects/")
    page.close()
    print("B164: home cards, responsive layout and direct links without JS or project media")


def b165_project_images(browser, origin, content):
    """B165/B166. Use a two-frame red/blue GIF in a temporary project."""
    assets = content / "projects/demo.assets"
    assets.mkdir()
    # 1x1 GIF89a, two frames, 150ms per frame, repeat indefinitely.
    gif = bytes.fromhex(
        "47494638396101000100800000ff00000000ff"
        "21ff0b4e45545343415045322e300301000000"
        "21f904000f0000002c0000000001000100000202440100"
        "21f904000f0000002c00000000010001000002024c01003b"
    )
    (assets / "movie.gif").write_bytes(gif)
    (assets / "broken.png").write_bytes(b"invalid image bytes")
    doc = content / "projects/demo.md"
    demo = ("---\ntitle: Animated\nvisibility: public\npinned: true\ncover_image: movie.gif\n"
            "---\n\n![](demo.assets/broken.png)\n\n![](demo.assets/movie.gif)\n")
    doc.write_text(demo, encoding="utf8")
    page = browser.new_page(viewport={"width": 1280, "height": 460})
    loads = []
    page.on("request", lambda request: loads.append(request.url) if "/images/" in request.url else None)
    page.goto(origin)
    expect(page.locator(".project-card h3")).to_have_text(["Animated"])
    cover = page.locator(".project-cover")
    assert cover.evaluate("el => el.getBoundingClientRect().top > innerHeight")
    assert not loads
    cover.scroll_into_view_if_needed()
    expect(cover.locator("img")).to_be_visible()
    assert len(loads) == 1 and loads[0].endswith("/movie.gif")
    # An img element alone cannot prove playback. Sample pixels from Chrome's compositor.
    box = cover.bounding_box()
    clip = {"x": box["x"] + box["width"] / 2, "y": box["y"] + box["height"] / 2,
            "width": 4, "height": 4}
    frames = set()
    for _ in range(10):
        frames.add(page.screenshot(clip=clip))
        if len(frames) > 1:
            break
        page.wait_for_timeout(55)
    assert len(frames) > 1, "animated GIF never changed frames"
    page.evaluate("window.scrollTo(0, 0)")
    cover.scroll_into_view_if_needed()
    assert len(loads) == 1
    page.close()
    nojs = browser.new_page(java_script_enabled=False)
    nojs.goto(origin)
    expect(nojs.locator(".project-cover img")).to_be_visible()
    nojs.close()
    doc.write_text(demo.replace("cover_image: movie.gif", "cover_image: broken.png"), encoding="utf8")
    page = browser.new_page()
    page.goto(origin)
    page.locator(".project-cover").scroll_into_view_if_needed()
    expect(page.locator(".project-cover[data-cover]")).to_have_count(0)
    expect(page.locator(".project-cover svg")).to_be_visible()
    page.close()
    print("B165/B166: offscreen request deferred, GIF frames, no JS and broken cover fallback OK")


def b149_manual_join(browser, origin):
    """The lobby must never consume a slot, including restored history and failed connects."""
    page = browser.new_page(viewport={"width": 375, "height": 780}, is_mobile=True, has_touch=True)
    page.set_default_timeout(6000)
    errors, sockets = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("websocket", lambda socket: sockets.append(socket.url))
    page.goto(origin)
    button = page.get_by_role("button", name="서버 접속", exact=True)
    expect(button).to_be_visible()
    expect(page.locator(".feed a").first).to_be_visible()
    page.wait_for_timeout(300)
    names = page.evaluate("""performance.getEntriesByType("resource")
        .map(e => new URL(e.name).pathname)
        .filter(s => s.startsWith("/assets/") || s.startsWith("/_world/"))""")
    assert set(names) <= {"/assets/site.css", "/assets/header.js", "/assets/town-still.webp",
                          "/assets/join.js"}, names
    assert not sockets
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    # Two clicks in one event loop turn must result in one handshake.
    button.evaluate("el => { el.click(); el.click(); }")
    expect(page.locator("#town")).to_have_attribute("data-state", "live")
    assert len(sockets) == 1
    page.locator(".feed a").first.click()
    page.wait_for_url("**/blog/**")
    page.go_back()
    expect(button).to_be_visible()
    page.reload()
    expect(button).to_be_visible()
    page.wait_for_timeout(300)
    assert len(sockets) == 1 and not errors, (sockets, errors)
    button.tap()
    expect(page.locator("#town")).to_have_attribute("data-state", "live")
    assert len(sockets) == 2
    # Simulate a browser restoring the same JS context from the back/forward cache.
    page.evaluate("""() => {
      dispatchEvent(new PageTransitionEvent("pagehide", { persisted: true }));
      dispatchEvent(new PageTransitionEvent("pageshow", { persisted: true }));
    }""")
    expect(button).to_be_visible()
    page.wait_for_timeout(550)
    assert len(sockets) == 2 and not errors
    button.focus()
    button.press("Enter")
    expect(page.locator("#town")).to_have_attribute("data-state", "live")
    assert len(sockets) == 3 and not errors, (sockets, errors)
    page.close()
    page = browser.new_page()
    page.add_init_script("""window.attempts = 0;
      window.WebSocket = class extends WebSocket {
        constructor(...args) {
          window.attempts++;
          super(...args);
          this.close();
        }
      };""")
    page.goto(origin)
    page.locator("#town-join").click()
    expect(page.locator("#join-status")).to_contain_text("다시 접속")
    page.wait_for_timeout(4000)
    assert page.evaluate("window.attempts") == 1
    page.close()
    page = browser.new_page(java_script_enabled=False)
    page.goto(origin)
    expect(page.locator("#town-join")).to_be_hidden()
    expect(page.locator(".feed a").first).to_be_visible()
    page.close()
    print("B149: no game loads before join, one connection, history, failed handshake, keyboard, no JS")


def idle_rejoin(browser, origin, seconds):
    """B101, B102. Keep one actual browser in the room before joining again."""
    errors = []
    first = visit(browser, origin, errors)
    original = first.evaluate("me")
    deadline = time.monotonic() + seconds
    while (left := deadline - time.monotonic()) > 0:
        first.wait_for_timeout(min(left, 15) * 1000)
        assert first.evaluate("connections===1 && ws.readyState===WebSocket.OPEN")
        assert first.evaluate("me") == original
        assert not errors, errors

    # B109, B110. At least one complete weather cycle with no user traffic.
    if seconds >= 720:
        history = first.evaluate("forecasts")
        assert {row["weather"] for row in history} == {1, 2, 3, 4, 5}
        assert 10 <= len(history) <= 2 + seconds // 45
        assert first.evaluate("outbox.length===0")
        assert first.evaluate("scenes") <= 15 * seconds  # B133. Low-rate visible ambling.
        if seconds >= 1440:
            assert any(7 * 3600 < row["seconds"] < 17 * 3600 for row in history)
            assert any(row["seconds"] > 21 * 3600 or row["seconds"] < 4 * 3600 for row in history)
        print(f"B109/B110: {len(history)} sky samples over {seconds}s, no client commands", flush=True)

    # HTTP success alone wasn't sufficient: a Lua error could close the socket
    # between the WebSocket handshake and the first welcome.
    late = visit(browser, origin, errors)
    other = late.evaluate("me")
    assert other != original
    wait(first, f"!!visitors[{other}]")
    wait(late, f"!!visitors[{original}]")
    for page, peer, who in [(late, first, other), (first, late, original)]:
        before = page.evaluate("visitors[me].x")
        page.keyboard.press("ArrowLeft")
        wait(peer, f"visitors[{who}].x < {before} && !visitors[{who}].vx")
        wait(page, f"atRest() && visitors[me].x < {before}")
        assert page.evaluate("visitors[me]") == peer.evaluate(f"visitors[{who}]")
        assert page.evaluate("connections===1 && staticUpdates===0")
    late.close()
    first.close()
    assert not errors, errors
    print(f"B101/B102: live socket, second welcome and two-way movement after {seconds}s idle")


def demo(browser, origin, screenshot):
    errors = []
    first = visit(browser, origin, errors)
    expect(first.locator(".wordmark")).to_have_text("dongkim.dev")
    expect(first.locator(".feed li")).to_have_count(5)
    expect(first.locator("#presence")).to_have_text("1명 접속 중")
    # B109. Only update the ambient light and clock once per second at rest.
    first.wait_for_timeout(400)
    idle = first.evaluate("scenes")
    first.wait_for_timeout(1250)
    assert 1 <= first.evaluate("scenes") - idle <= 19  # B133. No input traffic.
    assert first.evaluate("forecasts.length===1 && !outbox.length")
    if screenshot:
        first.screenshot(path=screenshot)
    second = visit(browser, origin, errors, mobile=True)
    expect(second.locator(".hints .touch")).to_be_visible()
    expect(first.locator("#presence")).to_have_text("2명 접속 중")
    observer = first.evaluate("me")
    peer = second.evaluate("me")
    assert observer != peer
    assert first.evaluate(f"visitors[{peer}].x !== visitors[me].x")
    # A down and up in the same tick must still take a step.
    first.keyboard.press("ArrowLeft")
    wait(second, f"visitors[{observer}].x<0")
    first.keyboard.down("d")
    wait(second, f"visitors[{observer}].vx>0")
    first.wait_for_timeout(635)
    first.keyboard.up("d")
    wait(first, "atRest() && visitors[me].x>100")
    wait(second, f"!visitors[{observer}].vx && visitors[{observer}].x>100")
    assert first.evaluate("visitors[me]") == second.evaluate(f"visitors[{observer}]")

    # A touch on the ground moves the visitor, including on the other screen.
    box = second.locator("#streets").bounding_box()
    before = second.evaluate("visitors[me].x")
    second.touchscreen.tap(box["x"] + box["width"] * 0.5 + 56, box["y"] + box["height"] * 0.565)
    wait(first, f"visitors[{peer}].x>{before + 80} && !visitors[{peer}].vx")
    second.close()
    expect(first.locator("#presence")).to_have_text("1명 접속 중")
    canvas = first.locator("#streets")
    width = int(canvas.get_attribute("width"))
    first.locator("#zoom-in").click()
    assert int(canvas.get_attribute("width")) < width
    first.locator("#zoom-out").click()
    assert int(canvas.get_attribute("width")) == width
    first.locator("#expand").click()
    expect(first.locator("#expand")).to_have_attribute("aria-pressed", "true")
    first.keyboard.press("f")
    expect(first.locator("#expand")).to_have_attribute("aria-pressed", "false")
    # Dragging walks rather than sending a click at the release position.
    box = canvas.bounding_box()
    x, y = box["x"] + box["width"] * 0.5, box["y"] + box["height"] * 0.55
    first.mouse.move(x, y)
    first.mouse.down()
    first.mouse.move(x - 70, y)
    wait(first, "visitors[me].vx<0 && visitors[me].vy>0")
    first.mouse.up()
    wait(first, "atRest()")
    first.mouse.wheel(0, -60)
    wait(first, "document.querySelector('#streets').width<" + str(width))
    assert first.evaluate("window.scrollY") == 0
    # Walk down the side street, turn behind the supermarket and check occlusion.
    # B133. Use the east lane instead of passing through a roaming walker.
    first.evaluate("go(330,-950)")
    wait(first, "atRest() && visitors[me].y===-950")
    first.evaluate("go(0,-1370)")
    wait(first, "atRest() && visitors[me].y===-1370")
    first.evaluate("window.faded=false;go(-910,-1370)")
    wait(first, "atRest() && visitors[me].x===-910 && faded")
    first.evaluate("ws.close()")
    expect(first.locator("#presence")).to_have_text("다시 연결 중")
    wait(first, "connections===2 && atRest() && visitors[me].x===0")
    expect(first.locator("#presence")).to_have_text("1명 접속 중")
    first.locator(".find summary").click()
    first.locator(".find input").fill("Rust")
    first.locator(".find input").press("Enter")
    first.wait_for_url("**/blog/?q=Rust")
    expect(first.locator("main")).to_contain_text("Rust")
    check_heading(first, ".list-heading h1")
    for path in ("/blog/", "/blog/rendering/isometric/", "/projects/", "/guestbook/"):
        assert first.goto(origin + path).ok
        if path in ("/blog/", "/projects/", "/guestbook/"):
            check_heading(first, ".list-heading h1")
        assert first.evaluate("!connections && !document.querySelector('#town')")
        assert first.evaluate("document.documentElement.scrollWidth<=innerWidth")
    first.close()
    assert not errors, errors


async def crowd(origin, count):
    """One observer checks the other players in this temporary room."""
    async with AsyncExitStack() as stack:
        peers = []
        for _ in range(count):
            conn = await stack.enter_async_context(
                async_connect(
                    origin.replace("http:", "ws:") + "/_world/town",
                    origin=origin,
                    subprotocols=["innk.world.v2"],
                    proxy=None,
                    close_timeout=1,
                    max_queue=128,
                )
            )
            codec = WorldCodec(await asyncio.wait_for(conn.recv(), 5))
            welcome = codec.read(await asyncio.wait_for(conn.recv(), 5))
            peers.append((conn, codec, welcome["id"]))
        observer, state, _ = peers[0]
        ids = {peer[2] for peer in peers}
        assert len(ids) == count
        async with asyncio.timeout(10):
            while not ids.issubset(state.state):
                state.read(await observer.recv())
            start = {(state.state[n]["x"], state.state[n]["y"]) for n in ids}
            assert len(start) == count
            for conn, codec, _ in peers:
                await conn.send(codec.encode("walk", horizontal=1, vertical=0))
            seen = set()
            while seen != ids:
                msg = state.read(await observer.recv())
                # B112. A moving visitor can also wake an infected.
                assert all(row["kind"] in {"player", "infected", "sky", "supply"} for row in msg["entities"])
                seen.update(
                    p["id"] for p in msg["entities"] if p["kind"] == "player" and (p["vx"] or p["vy"])
                )
            for conn, codec, _ in peers:
                await conn.send(codec.encode("walk", horizontal=0, vertical=0))
            while any(state.state[n]["vx"] or state.state[n]["vy"] for n in ids):
                state.read(await observer.recv())
        print(f"B102: observer received movement and stops from all {count} connected players")
        # B107. Text tails must remain separate when all visitors speak on the
        # same tick. The client never chooses the ID on the returned event.
        messages = {uid: f"{uid:06d}" + "한" * 78 for uid in ids}
        async with asyncio.timeout(10):
            for conn, codec, uid in peers:
                data = codec.encode("say", message=messages[uid])
                assert len(data) == 242
                await conn.send(data)
            while messages:
                msg = state.read(await observer.recv())
                for event in msg["events"]:
                    if event["type"] == "impact":
                        assert event["move"] == 4
                        continue
                    assert event["type"] == "chat"
                    assert messages.pop(event["speaker"]) == event["message"]
            await asyncio.gather(*(conn.close(code=1000) for conn, _, _ in peers))
        assert all(conn.close_code == 1000 for conn, _, _ in peers)
        print(f"B107: {count} full-length messages, distinct speakers and normal departures")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    parser.add_argument("--channel", default="chrome")
    parser.add_argument("--screenshot")
    parser.add_argument(
        "--idle-seconds",
        type=int,
        default=0,
        help="also test a second visitor after a real idle interval (3900 for 65 minutes)",
    )
    parser.add_argument("--players", type=int, choices=range(101), metavar="0..100", default=0)
    args = parser.parse_args()
    if args.idle_seconds < 0:
        parser.error("--idle-seconds must be non-negative")
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        config, origin = site(folder)
        with server(args.binary.resolve(), config, origin, cwd=folder):
            movement(origin)
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel=args.channel, headless=True)
                b199_inn_mark(browser, origin)
                b164_project_cards(browser, origin)
                b149_manual_join(browser, origin)
                demo(browser, origin, args.screenshot)
                b165_project_images(browser, origin, folder / "examples/sidewalk/content")
                b167_folder_menu(browser, origin, folder / "examples/sidewalk/content")
                if args.idle_seconds:
                    idle_rejoin(browser, origin, args.idle_seconds)
                browser.close()
            if args.players:
                asyncio.run(crowd(origin, args.players))
    print("B102 OK: collisions, two visitors, touch, camera, occlusion, reconnect, blog navigation")


if __name__ == "__main__":
    main()
