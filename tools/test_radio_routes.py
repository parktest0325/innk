"""B115, B120, B121. Play all four broadcasts in real time, unchanged theme and wire."""

import argparse
import os
import time
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from test_gameplay import ROOT, session, snap, wait


def targets(p):
    return p.evaluate("""() => rows('supply').filter(o=>o.item>=5 && o.item<=7)
      .sort((a,b)=>a.item-b.item).map(o=>({
        id:o.id,room:o.room,model:worldRows[o.room].model,x:o.x,y:o.y,amount:o.amount
      }))""")


def gather(join, observer, run, parts, output):
    squad = [join(), join(True), join()]

    def route(slot, p):
        p.locator("#objective").click()
        p.locator(f"[data-find='{5 + slot}']").click()

    for slot, p in enumerate(squad):
        assert targets(p) == parts
        if slot == 1:
            p.locator("#objective").click()
            snap(p, output, f"run-{run}-briefing")
            p.keyboard.press("Escape")
        route(slot, p)
    # B127, B128. A real grab cancels navigation. Look after all runners
    # in parallel. Resume the interrupted route only after breaking free.
    collected = set()
    gripping = set()
    end = time.monotonic() + 66
    while time.monotonic() < end:
        missing = []
        for slot, p in enumerate(squad):
            if slot in collected:
                continue
            row = p.evaluate("selfRow()")
            assert row["hp"], row
            if row["room"] == parts[slot]["room"] and not row["vx"] and not row["vy"]:
                expect(p.locator("#scavenge")).to_contain_text(("수신기", "축전지", "퓨즈")[slot])
                p.keyboard.press("g")
                wait(observer, f"(radio().parts&{1 << slot})!==0")
                print("B121: collected", run, slot + 5, p.locator("#place").inner_text(), flush=True)
                p.close()
                collected.add(slot)
                continue
            missing.append(slot)
            if row["pose"] == 1:
                gripping.add(slot)
                p.keyboard.press("Space")
            elif slot in gripping:
                gripping.remove(slot)
                route(slot, p)
        if not missing:
            break
        observer.wait_for_timeout(147)
    assert len(collected) == 3, [p.evaluate("selfRow()") for p in squad if not p.is_closed()]
    assert observer.evaluate("radio().parts===7 && radio().stage===0")


def defend_until_end(observer, squad):
    # B127. A held J stops during contact. Push away, then pick up the bat.
    previous = [None] * len(squad)
    end = time.monotonic() + 36
    try:
        while time.monotonic() < end and observer.evaluate("radio().stage===1"):
            for i, guard in enumerate(squad):
                pose = guard.evaluate("selfRow().pose")
                if pose != previous[i]:
                    guard.keyboard.up("j")
                    if not pose and guard.evaluate("selfRow().hp>0"):
                        guard.keyboard.down("j")
                    previous[i] = pose
                if pose == 1:
                    guard.keyboard.press("Space")
            observer.wait_for_timeout(163)
    finally:
        for guard in squad:
            guard.keyboard.up("j")


def defend(join, observer, run, output):
    squad = [join(), join()]
    for i, p in enumerate(squad):
        if not i:
            p.keyboard.press("i")
            p.locator("[data-locate='4']").click()
            wait(p, "selfRow().gear===49152")
    # B127. Approach as a pair. Start the radio as soon as the first
    # guard arrives instead of idling while the second makes the trip.
    for p in squad:
        p.locator("#objective").click()
        p.locator("#find-radio").click()
    p = squad[0]
    start = time.monotonic()
    while not observer.evaluate("radio().stage===1"):
        assert time.monotonic() - start < 14, [a.evaluate("selfRow()") for a in squad]
        for a in squad:
            if a.evaluate("selfRow().pose===1"):
                a.keyboard.press("Space")
            elif (
                a.evaluate("dist(selfRow(),radio())<=209 && atRest()") and a.locator("#scavenge").is_visible()
            ):
                a.keyboard.press("g")
                break
        observer.wait_for_timeout(150)
    # Cover opposite flanks. The near side alone cannot reach the far
    # side with fists after the smaller push impulse.
    for i, a in enumerate(squad):
        a.evaluate(f"go({414 + 10 * i},-280)")
    defend_until_end(observer, squad)
    result = observer.evaluate("radio()")
    print("B121: broadcast", run, result, flush=True)
    snap(p, output, f"run-{run}-result")
    assert result["stage"] == 2 and result["wins"] == run
    for guard in squad:
        wait(guard, f"radio().wins==={run}")
        assert guard.evaluate("!denied.length")
        guard.close()


def tour(binary, browser, output):
    # A passive reader stays connected. Three players use the navigation
    # buttons, two new arrivals guard the tower. No one owns the parts.
    with session(binary, browser) as join:
        reader = join()
        first = targets(reader)
        sites = set()
        for run, models in enumerate(([1, 2, 6], [7, 5, 6], [7, 4, 6], [5, 3, 6]), 1):
            parts = targets(reader)
            assert [o["id"] for o in parts] == [o["id"] for o in first]
            assert [o["model"] for o in parts] == models
            assert all(o["amount"] == 1 for o in parts)
            assert reader.evaluate("rows('supply').length===57 && !outbox.length")
            sites.update(o["room"] for o in parts)
            assert len(sites) == run * 3
            reader.locator("#objective").click()
            print("B121: run", run, reader.locator("#mission-parts small").all_text_contents(), flush=True)
            reader.keyboard.press("Escape")
            gather(join, reader, run, parts, output)
            defend(join, reader, run, output)
            # Let the entire 90 second relief expire. Check the actual
            # current roster and the next join, without faking a server clock.
            wait(reader, "radio().stage===0 && radio().parts===0", 98500)
        assert targets(reader) == first
        assert targets(join()) == first
        assert reader.evaluate("!outbox.length && selfRow().hp===100")
        print("B121: 12 interiors, four real defences, four cooldowns, identical wraparound and late join")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--binary", type=Path, default=ROOT / "target/release" / ("innk.exe" if os.name == "nt" else "innk")
    )
    parser.add_argument("--screenshots", type=Path)
    parser.add_argument("--channel", default="chrome")
    args = parser.parse_args()
    if args.screenshots:
        args.screenshots.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel=args.channel, headless=True)
        try:
            tour(args.binary.resolve(), browser, args.screenshots)
        finally:
            browser.close()


if __name__ == "__main__":
    main()
