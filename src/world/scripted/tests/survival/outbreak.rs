//! B122–B125. Advance the stock room, never a client-selected health value.
//! A fixed RNG seed makes the complete tables testable without extra commands.
use super::*;

fn seeded(seed: u32, courier: bool, sample: bool) -> Result<Town> {
    let (settings, mut program) = sidewalk()?;
    program
        .source
        .insert_str(0, &format!("math.randomseed({seed})\n"));
    // These two fixture variants only move an existing breed or item to the
    // crossing. Damage, infection, all timers and drops run production code.
    if courier {
        let start = "spawn(-.6,-8.6,1)";
        assert!(program.source.contains(start));
        program.source = program.source.replacen(start, "spawn(-.6,-8.6,4)", 1);
    }
    if !courier {
        // Isolate wound care following the same 17 HP bite as a normal grip.
        // B127 tests use the complete approach/hold/escape sequence.
        let mark = "        reset(p,now)";
        program.source = program.source.replacen(
            mark,
            &format!(
                "{mark}\n        if id==1 then p.hp=83 stats(p,{{hp=83}}) care.injure(p,3,now) end"
            ),
            1,
        );
    }
    if sample {
        let marker = "kit(-.36,1.58,bat)";
        assert!(program.source.contains(marker));
        program.source = program.source.replacen(marker, "kit(-.36,1.58,vaccine)", 1);
    }
    let script = program.script(&settings, vec![])?;
    script.join(1)?;
    Ok(Town { program, script })
}
fn until(t: &Town, ticks: usize, done: impl Fn() -> bool) -> Result<()> {
    for _ in 0..ticks {
        if done() {
            return Ok(());
        }
        t.tick(1)?;
    }
    assert!(done(), "timeout after {ticks} ticks");
    Ok(())
}

#[test]
fn b122_delayed_hit_rechecks_range_and_spares_bat() -> Result<()> {
    let t = realism::stage("for _,z in ipairs(pack) do z.wait=120 end", 1)?;
    t.script.join(2)?;
    let z = t.first("infected", "x", -60);
    t.target(1, "take", t.first("supply", "x", -36))?;
    t.go(1, -60, -652)?;
    t.go(2, -60, -733)?;
    t.target(1, "strike", z)?;
    t.tick(1)?;
    t.target(2, "shove", z)?;
    t.tick(6)?;
    assert_eq!(t.at(z, "y"), -906);
    t.tick(3)?;
    assert_eq!(t.at(z, "hp"), 60);
    assert_eq!(t.at(1, "gear"), 12 << 12);
    assert_eq!((t.at(1, "hp"), t.at(2, "hp")), (100, 100));
    Ok(())
}

fn bitten(t: &Town) -> Result<u8> {
    assert!((82..=83).contains(&t.at(1, "hp")));
    assert_eq!(t.at(1, "virus"), 121);
    let body = t.at(1, "body");
    let limb = (body.trailing_zeros() / 4) as u8;
    assert!((0..6).contains(&limb));
    assert_eq!(body, 3 << (limb * 4));
    Ok(limb + 1)
}
fn kit(t: &Town, id: u32) -> Result<()> {
    t.send(id, "sneak", &[1])?;
    t.go(id, 275, 256)?;
    t.target(id, "take", t.first("supply", "x", 275))?;
    t.go(id, 0, 0)?;
    t.send(id, "sneak", &[0])?;
    Ok(())
}

#[test]
fn b123_anatomy_bleeding_dress_and_body_recovery() -> Result<()> {
    let mut found = 0;
    for seed in 0..80 {
        let t = seeded(seed, false, false)?;
        kit(&t, 1)?;
        let part = bitten(&t)?;
        let shift = (part - 1) * 4;
        if found & (1 << part) != 0 {
            continue;
        }
        found |= 1 << part;
        t.tick(20 * 25)?;
        assert_eq!(t.at(1, "body"), 11 << shift, "local inflammation");
        assert!((72..=77).contains(&t.at(1, "hp")));
        for wrong in [0, part % 6 + 1, 255] {
            t.send(1, "dress", &[wrong])?;
            t.tick(4)?;
            assert_eq!(t.at(1, "gear"), 1);
            assert_eq!(t.at(1, "body"), 11 << shift);
        }
        if seed % 2 == 0 {
            t.send(1, "dress", &[part])?
        } else {
            t.send(1, "consume", &[1])?
        }
        assert_eq!((t.at(1, "gear"), t.at(1, "hp")), (0, 100));
        assert_eq!(t.at(1, "body"), 7 << shift);
        t.tick(20 * 25)?;
        assert_eq!((t.at(1, "body"), t.at(1, "hp")), (0, 100));
        assert!(
            t.at(1, "virus") > 0,
            "local treatment cannot cure the fever"
        );
        if found == 126 {
            break;
        }
    }
    assert_eq!(found, 126, "all six body regions");
    Ok(())
}

#[test]
fn b123_b124_b130_reading_freezes_and_turn_precludes_rescue() -> Result<()> {
    let t = seeded(3, false, true)?;
    t.script.join(2)?;
    kit(&t, 2)?;
    let part = bitten(&t)?;
    let hp = t.at(1, "hp");
    t.send(1, "rest", &[])?;
    let paused = t.at(1, "virus");
    assert_ne!(paused & 128, 0);
    t.tick(20 * 183)?;
    assert_eq!((t.at(1, "virus"), t.at(1, "hp")), (paused, hp));
    assert_eq!(t.at(1, "body"), 3 << ((part - 1) * 4));
    t.go(1, 0, 55)?;
    assert_eq!(t.at(1, "virus") & 128, 0);
    t.tick(20 * 91)?;
    assert!((2..=31).contains(&t.at(1, "virus")));
    until(&t, 20 * 31, || t.at(1, "hp") == 0)?;
    assert_eq!(t.at(1, "virus"), 129);
    t.target(2, "aid", 1)?;
    assert_eq!((t.at(2, "gear"), t.at(1, "hp")), (1, 0));
    t.tick(5)?;
    t.target(2, "take", t.first("supply", "item", 11))?;
    t.tick(5)?;
    t.target(2, "aid", 1)?;
    assert_eq!((t.at(2, "gear"), t.at(2, "vials")), (1, 1));
    assert_eq!((t.at(1, "pose"), t.at(1, "hp")), (7, 0));
    assert_eq!(t.at(t.at(1, "link") as u32, "breed"), 5);
    t.tick(85)?;
    t.send(1, "recover", &[])?;
    assert_eq!((t.at(1, "body"), t.at(1, "virus")), (0, 0));
    Ok(())
}

#[test]
fn b124_probability_pickup_and_vaccine_does_not_clean_wounds() -> Result<()> {
    let mut drops = 0;
    for seed in 0..24 {
        let t = seeded(seed, true, false)?;
        let z = t.first("infected", "x", -60);
        t.target(1, "take", t.first("supply", "x", -36))?;
        t.go(1, -60, -440)?;
        until(&t, 110, || t.at(z, "y") >= -648)?;
        for _ in 0..2 {
            t.target(1, "strike", z)?;
            t.tick(25)?;
        }
        assert_eq!(t.at(z, "hp"), 0);
        let v: Vec<_> = t
            .objects("supply")
            .into_iter()
            .filter(|&id| t.at(id, "item") == 11)
            .collect();
        assert!(v.len() <= 1);
        if let Some(&o) = v.first() {
            drops += 1;
            t.go(1, t.at(o, "x") as i16, t.at(o, "y") as i16)?;
            t.target(1, "take", o)?;
            assert_eq!(t.at(1, "vials"), 1);
            t.tick(6)?;
            t.send(1, "consume", &[11])?;
            assert_eq!(t.at(1, "vials"), 1, "no waste if healthy");
            t.tick(5)?;
            t.send(1, "drop", &[11])?;
            assert_eq!(t.at(1, "vials"), 0);
        }
    }
    assert!((1..24).contains(&drops), "both RNG outcomes");
    let t = seeded(1, false, true)?;
    t.target(1, "take", t.first("supply", "item", 11))?;
    bitten(&t)?;
    t.tick(5)?;
    let body = t.at(1, "body");
    t.send(1, "consume", &[11])?;
    assert_eq!((t.at(1, "vials"), t.at(1, "virus")), (0, 0));
    assert_eq!(t.at(1, "body"), body);
    t.tick(500)?;
    assert!(t.at(1, "hp") < 83);
    Ok(())
}

#[test]
fn b125_glass_break_floor_transition_melee_and_idle() -> Result<()> {
    // B134. A door left open gives a direct route. Start behind an
    // untouched door here to exercise the glass and the waiting line.
    let shop = Town::start()?.first("building", "model", 1);
    let t = realism::stage(
        &format!(
            r#"
        local r=rooms[{shop}]
        place(p.id,p,r.entrance.floor.x,r.entrance.floor.y,r.id)
        p.entered=now
        p.gear[4]=12
        equip(p)
        wake(p,now)
        for i,z in ipairs(pack) do
            if i<3 then hunt.remember(z,p,now) else z.wait=60 end
        end
    "#
        ),
        1,
    )?;
    let z = t.first("infected", "x", -60);
    let follower = t.first("infected", "x", -870);
    until(&t, 160, || t.at(z, "mode") == 7)?;
    assert_eq!(t.at(z, "focus"), i64::from(shop));
    t.target(1, "strike", z)?;
    for remaining in (0..3).rev() {
        until(&t, 42, || t.at(shop, "glass") == remaining)?;
        assert_eq!(
            (t.at(1, "hp"), t.at(z, "hp")),
            (100, 60),
            "an intact wall blocks hits both ways"
        );
    }
    assert_eq!((t.at(z, "mode"), t.at(z, "room")), (8, 0));
    assert_eq!((t.at(follower, "mode"), t.at(follower, "room")), (3, 0));
    let gap =
        (t.at(z, "x") - t.at(follower, "x")).pow(2) + (t.at(z, "y") - t.at(follower, "y")).pow(2);
    assert!(gap >= 75 * 75, "follower crowded the window");
    t.tick(8)?;
    assert_eq!(t.at(z, "room"), 0);
    until(&t, 22, || t.at(z, "room") == i64::from(shop))?;
    assert_eq!(t.at(z, "mode"), 4);
    t.target(1, "strike", 0)?;
    t.tick(9)?;
    assert_eq!(t.at(z, "hp"), 23);
    t.tick(16)?;
    t.target(1, "shove", z)?;
    t.tick(6)?;
    assert_ne!(t.at(z, "mode"), 4);
    until(&t, 136, || t.at(follower, "room") == i64::from(shop))?;
    until(&t, 200, || t.at(1, "body") != 0)?;
    let hp = t.at(1, "hp");
    t.send(1, "rest", &[])?;
    t.tick(360)?;
    assert_eq!(t.at(1, "hp"), hp);
    assert_eq!(t.at(shop, "glass"), 0);
    Ok(())
}

#[test]
fn b125_crosses_low_fence_then_stumbles_before_contact() -> Result<()> {
    let t = Town::start()?;
    let runner = t.first("infected", "x", 134);
    t.send(1, "sneak", &[1])?;
    for (x, y) in [(573, 550), (573, 1180), (826, 1180), (826, 876)] {
        t.go(1, x, y)?
    }
    assert_eq!(t.at(runner, "x"), 134);
    t.send(1, "sneak", &[0])?;
    until(&t, 80, || t.at(runner, "mode") == 9)?;
    assert!(t.at(runner, "x") < 615);
    let fence = t.at(runner, "focus") as u32;
    assert_eq!(t.at(fence, "model"), 22);
    assert_eq!(t.at(runner, "room"), 0);
    until(&t, 32, || t.at(runner, "mode") == 4)?;
    assert!(t.at(runner, "x") > 635);
    t.tick(10)?;
    assert_eq!(t.at(1, "hp"), 100);
    until(&t, 125, || t.at(1, "hp") < 100)?;
    assert!(t.at(1, "body") > 0);
    Ok(())
}

// B125. Put a single pursuer at a doorway. Use production collision cells,
// parking, approach AI, glass, vault, furniture and bite logic from there.
#[test]
fn b125_all_window_approaches_and_interior_routes() -> Result<()> {
    let base = Town::start()?;
    let rooms = base.objects("building");
    assert_eq!(rooms.len(), 35);
    let mut failed = vec![];
    for id in rooms {
        let (settings, mut program) = sidewalk()?;
        let marker = "\n        reset(p,now)";
        assert_eq!(program.source.matches(marker).count(), 1);
        let fixture = format!(
            r#"
        reset(p,now)
        local r=rooms[{id}]
        place(id,p,r.gx-r.dx*.82,r.gy-r.dy*.82,r.id)
        p.entered=now
        wake(p,now)
        for _,other in ipairs(pack) do other.wait=60 end
        local z=pack[1]
        z.wander=0
        z.x,z.y=r.gx+r.dx*.79,r.gy+r.dy*.79
        hunt.remember(z,p,now)
        hunt.index(z)
        z.wait=0
        "#
        );
        program.source = program.source.replacen(marker, &fixture, 1);
        let script = program.script(&settings, vec![])?;
        script.join(1)?;
        let t = Town { program, script };
        let z = t.objects("infected").into_iter().min().unwrap();
        let mut crossed = false;
        for _ in 0..475 {
            if t.at(1, "hp") < 100 {
                break;
            }
            t.tick(1)?;
            if t.at(z, "room") == i64::from(id) {
                assert_eq!(t.at(id, "glass"), 0);
                crossed = true;
            }
        }
        // B127. Keep the original approach limit. A successful grab
        // starts a separate bite delay of up to 3.74 s plus an AI step.
        if crossed && t.at(1, "hp") == 100 && t.at(z, "mode") == 10 {
            assert_eq!(t.at(z, "focus"), 1);
            assert_eq!((t.at(1, "pose"), t.at(1, "link")), (1, i64::from(z)));
            until(&t, 84, || t.at(1, "hp") < 100)?;
            assert!(t.at(1, "virus") > 0, "room {id}: expected a bite");
        }
        if !crossed || t.at(1, "hp") == 100 {
            failed.push((
                id,
                t.at(id, "model"),
                t.at(id, "glass"),
                t.at(z, "x") - t.at(id, "x"),
                t.at(z, "y") - t.at(id, "y"),
                t.at(z, "mode"),
            ));
        }
    }
    assert!(
        failed.is_empty(),
        "unreachable (id, model, glass, local x, local y, mode) {failed:?}"
    );
    Ok(())
}

// B116, B123, B124. Synchronise a cohort with the worst possible alignment:
// every visitor has an open bite and the same fever deadline. The test-only
// join fixture calls the actual care function and leaves all budgets intact.
#[test]
fn b124_hundred_visitors_same_deadline() -> Result<()> {
    let (settings, mut program) = sidewalk()?;
    let slot = "        reset(p,now)\n        if radio.stage";
    assert!(program.source.contains(slot));
    program.source = program.source.replacen(
        slot,
        "        reset(p,now)\n        care.injure(p,3,now)\n        if radio.stage",
        1,
    );
    let script = program.script(&settings, vec![])?;
    let t = Town { program, script };
    for id in 1..=100 {
        t.script.join(id)?;
        assert_eq!(t.at(id, "virus"), 121);
    }
    t.tick(20 * 26)?;
    for id in 1..=100 {
        assert_eq!(t.at(id, "body").count_ones(), 3, "inflamed bite");
        assert!((92..=94).contains(&t.at(id, "hp")));
    }
    t.tick(20 * 95)?;
    let mut peak = t.script.lua.used_memory();
    for id in 1..=100 {
        assert_eq!((t.at(id, "hp"), t.at(id, "virus")), (0, 129));
        assert_eq!(t.at(id, "pose"), 7);
        let successor = t.at(id, "link") as u32;
        assert_eq!(t.at(successor, "breed"), 5);
        assert_eq!(t.at(successor, "mode"), 13);
    }
    assert_eq!(t.objects("infected").len(), 129);
    t.tick(20 * 4)?;
    for id in 1..=100 {
        t.send(id, "recover", &[])?;
        assert_eq!(
            (t.at(id, "hp"), t.at(id, "body"), t.at(id, "virus")),
            (100, 0, 0)
        );
        peak = peak.max(t.script.lua.used_memory());
    }
    for frame in 0..240 {
        if frame % 16 == 0 {
            for id in 1..=100 {
                t.send(id, "walk", &[if id % 2 == 0 { 1 } else { 255 }, 0])?;
            }
        }
        t.tick(1)?;
        peak = peak.max(t.script.lua.used_memory());
    }
    assert_eq!(t.objects("building").len(), 35);
    assert_eq!(t.objects("fixture").len(), 215);
    eprintln!("B130: 100 simultaneous turns and active survivors, peak {peak}");
    assert!(peak < 2 * 1024 * 1024);
    Ok(())
}

// B123, B124, B127. Test every wound kind on every region, plus the
// movement and damage penalties in a real encounter.
#[test]
fn b123_b124_infection_boundaries_and_injury_penalties() -> Result<()> {
    for slot in 1..=6 {
        for kind in 1..=3 {
            let t = realism::stage(&format!("care.injure(p,{kind},now,{slot})"), 5)?;
            assert_eq!(t.at(1, "body"), kind << ((slot - 1) * 4));
            assert_eq!(t.at(1, "virus"), if kind == 3 { 121 } else { 0 });
        }
    }
    let t = realism::stage("care.injure(p,1,now,3) care.injure(p,2,now,5)", 4)?;
    let healthy = Town::start()?;
    assert_eq!(
        (t.at(1, "body"), t.at(1, "virus")),
        ((2 << 16) | (1 << 8), 0)
    );
    for town in [&healthy, &t] {
        town.send(1, "walk", &[1, 0])?;
        town.tick(1)?;
    }
    assert!((t.at(1, "vx") * 100 - healthy.at(1, "vx") * 82).abs() < 100);
    t.go(1, 0, 0)?;
    kit(&t, 1)?;
    t.target(1, "take", t.first("supply", "x", -36))?;
    let z = t.first("infected", "x", -60);
    t.go(1, -60, -440)?;
    until(&t, 110, || t.at(z, "y") >= -645)?;
    t.target(1, "strike", z)?;
    t.tick(9)?;
    assert_eq!(
        t.at(z, "hp"),
        29,
        "injured arm does 31 damage, instead of 37"
    );
    t.tick(17)?;
    t.send(1, "consume", &[1])?;
    assert_eq!(
        t.at(1, "body"),
        (6 << 16) | (1 << 8),
        "dress deeper wound first"
    );
    assert_eq!(t.at(1, "virus"), 0);
    Ok(())
}
