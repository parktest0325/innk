//! B126–B130. The real room with a 50 ms simulation step, in metres.
//! The setup code runs only in these tests. It places participants before
//! the first command. No teleport, timer or dice fields exist on the wire.
use super::*;

pub(super) fn stage(setup: &str, seed: u32) -> Result<Town> {
    let (settings, mut program) = sidewalk()?;
    let hook = "\n        reset(p,now)";
    assert_eq!(program.source.matches(hook).count(), 1);
    program.source = program
        .source
        .replacen(hook, &format!("{hook}\n        {setup}\n"), 1);
    program
        .source
        .insert_str(0, &format!("math.randomseed({seed})\n"));
    let script = program.script(&settings, vec![])?;
    script.join(1)?;
    Ok(Town { program, script })
}
fn wait(t: &Town, limit: usize, until: impl Fn() -> bool) -> Result<()> {
    for _ in 0..limit {
        if until() {
            return Ok(());
        }
        t.tick(1)?;
    }
    assert!(until(), "timeout after {limit} ticks");
    Ok(())
}
fn cross(t: &Town, id: u32, object: u32, smash: bool) -> Result<()> {
    let mut cmd = vec![smash as u8];
    cmd.extend_from_slice(&object.to_le_bytes());
    t.send(id, "cross", &cmd)
}
fn speed(t: &Town) -> f64 {
    (t.at(1, "vx") as f64).hypot(t.at(1, "vy") as f64)
}

#[test]
fn b126_stride_and_eight_directions() -> Result<()> {
    let mut distances = vec![];
    for (h, v) in [
        (1, 0),
        (1, 1),
        (0, 1),
        (255, 1),
        (255, 0),
        (255, 255),
        (0, 255),
        (1, 255),
    ] {
        let t = Town::start()?;
        t.send(1, "walk", &[h, v])?;
        t.tick(12)?;
        assert!((speed(&t) - 460.).abs() < 1., "{h},{v}");
        t.send(1, "walk", &[0, 0])?;
        t.tick(1)?;
        let x = t.at(1, "x") as f64;
        let y = t.at(1, "y") as f64;
        distances.push(x.hypot(y));
        let sx = x - y;
        let sy = (x + y) / 2.;
        assert!(
            (sx * if h == 255 { -1. } else { 1. } - if h == 0 { 0. } else { sx.abs() }).abs() <= 1.
        );
        assert!(
            (sy * if v == 255 { -1. } else { 1. } - if v == 0 { 0. } else { sy.abs() }).abs() <= 1.
        );
        if h != 0 && v != 0 {
            assert!((sx.abs() - sy.abs()).abs() <= 1.);
        }
    }
    eprintln!("B126: distance after twelve ticks in cm {distances:?}");
    assert!(distances.iter().all(|d| (d - distances[0]).abs() <= 1.));
    for (action, armed, delay) in [
        ("strike", true, 25),
        ("strike", false, 19),
        ("shove", true, 22),
    ] {
        // Keep the lane clear while checking uninterrupted key input.
        let t = stage("for _,z in ipairs(pack) do z.wait=60 end", 0)?;
        if armed {
            t.target(1, "take", t.first("supply", "x", -36))?;
        }
        t.send(1, "walk", &[1, 0])?;
        t.tick(12)?;
        assert!(speed(&t) > 450.);
        t.target(1, action, 0)?;
        t.send(1, "walk", &[0, 1])?;
        t.tick(1)?;
        assert!((speed(&t) - 185.).abs() < 1., "must walk during recovery");
        t.tick(10)?;
        t.send(1, "walk", &[0, 1])?;
        t.tick(delay - 12)?;
        t.target(1, action, 0)?;
        assert!(
            t.script
                .lua
                .app_data_ref::<State>()
                .unwrap()
                .events
                .is_empty(),
            "early attack"
        );
        t.tick(1)?;
        assert!(speed(&t) > 450., "B132 immediate run after the swing");
        t.send(1, "walk", &[0, 1])?;
        t.tick(11)?;
        assert!(
            speed(&t) > 450.,
            "run did not resume: {action}, {armed}, {}",
            speed(&t)
        );
    }
    Ok(())
}

// Check both branches of the balance roll, the push limit, a real fall
// and an actual recovery. Neither a single push nor a fall does PvP harm.
#[test]
fn b126_push_trips_and_rises() -> Result<()> {
    let mut first_roll = [false; 2];
    for seed in 1..=18 {
        let t = stage("for _,z in ipairs(pack) do z.wait=120 end", seed)?;
        t.script.join(2)?;
        t.go(2, 85, 0)?;
        for n in 1..=5 {
            let x = t.at(2, "x");
            t.target(1, "shove", 2)?;
            t.tick(4)?;
            assert_eq!(t.at(2, "x"), x);
            t.tick(3)?;
            assert_eq!(t.at(2, "x") - x, 38);
            assert_eq!(t.at(2, "hp"), 100);
            let down = t.at(2, "pose") == 2;
            if n == 1 {
                assert!(!down);
            }
            if n == 2 {
                first_roll[usize::from(down)] = true;
            }
            if down {
                t.send(2, "walk", &[1, 0])?;
                t.target(2, "strike", 0)?;
                t.tick(18)?;
                assert_eq!((t.at(2, "pose"), t.at(2, "vx")), (2, 0));
                wait(&t, 27, || t.at(2, "pose") == 3)?;
                t.tick(12)?;
                assert_eq!(t.at(2, "pose"), 3);
                wait(&t, 15, || t.at(2, "pose") == 0)?;
                t.send(2, "walk", &[1, 0])?;
                t.tick(1)?;
                assert!(t.at(2, "vx") > 0);
                break;
            }
            assert!(n < 5, "balance never lost");
            t.go(1, (x - 50) as i16, 0)?;
            t.tick(17)?;
        }
    }
    assert_eq!(first_roll, [true, true]);
    Ok(())
}

// B127. The same real shambler first reaches us at about four seconds.
// Seed 1 grabs, seed 2 starts with a scratch. Neither sends a telegraph.
fn approach(seed: u32) -> Result<(Town, u32)> {
    let t = stage("", seed)?;
    let z = t.first("infected", "x", -60);
    t.target(1, "take", t.first("supply", "x", -36))?;
    t.go(1, -60, -440)?;
    for _ in 0..110 {
        if t.at(1, "pose") == 1 || t.at(1, "body") > 0 {
            break;
        }
        assert_ne!(t.at(z, "mode"), 2);
        assert_eq!(t.at(z, "focus"), 0);
        t.tick(1)?;
    }
    Ok((t, z))
}
#[test]
fn b127_grip_escapes_and_no_attack() -> Result<()> {
    let (t, z) = approach(1)?;
    assert_eq!((t.at(1, "pose"), t.at(1, "link")), (1, z as i64));
    assert_eq!((t.at(z, "mode"), t.at(z, "focus")), (10, 1));
    let start = (t.at(1, "x"), t.at(1, "y"));
    t.send(1, "walk", &[1, 0])?;
    t.send(1, "sneak", &[1])?;
    t.target(1, "strike", z)?;
    t.send(1, "drop", &[4])?;
    t.tick(11)?;
    // B131. The victim can put their feet down without shaking free.
    assert_ne!(start, (t.at(1, "x"), t.at(1, "y")));
    assert!((speed(&t) - 38.).abs() < 1.);
    assert_eq!((t.at(z, "hp"), t.at(1, "gear")), (60, 12 << 12));
    // Holding a key can't pay for several releases in a single frame.
    for _ in 0..10 {
        t.target(1, "shove", 0)?;
    }
    t.tick(22)?;
    assert_eq!(t.at(1, "pose"), 1);
    for _ in 0..2 {
        t.target(1, "shove", 0)?;
        t.tick(7)?;
        if t.at(1, "pose") == 0 {
            break;
        }
        t.tick(15)?;
    }
    assert_eq!(
        (t.at(1, "pose"), t.at(1, "virus"), t.at(1, "hp")),
        (0, 0, 100)
    );
    assert_ne!(t.at(z, "mode"), 10);
    t.send(1, "walk", &[1, 0])?;
    t.tick(1)?;
    assert!(t.at(1, "vx") > 0);
    Ok(())
}
#[test]
fn b127_scratch_grip_pause_and_bite() -> Result<()> {
    let (t, z) = approach(2)?;
    assert_eq!(
        (t.at(1, "pose"), t.at(1, "hp"), t.at(1, "virus")),
        (0, 92, 0)
    );
    assert_eq!(t.at(1, "body").count_ones(), 1);
    wait(&t, 80, || t.at(1, "pose") == 1)?;
    assert_eq!(t.at(1, "virus"), 0);
    t.send(1, "rest", &[])?;
    t.tick(500)?;
    assert_eq!(
        (t.at(1, "pose"), t.at(1, "hp"), t.at(1, "virus")),
        (1, 92, 0)
    );
    t.target(1, "shove", 0)?;
    wait(&t, 110, || t.at(1, "virus") > 0)?;
    assert_eq!(t.at(1, "virus"), 121);
    assert!(t.at(1, "hp") <= 75);
    t.script.leave(1)?;
    assert_ne!(t.at(z, "mode"), 10);
    Ok(())
}
#[test]
fn b127_ally_can_break_hold() -> Result<()> {
    let (t, z) = approach(1)?;
    t.script.join(2)?;
    t.go(2, 40, -444)?;
    t.target(2, "shove", z)?;
    t.tick(7)?;
    assert_eq!((t.at(1, "pose"), t.at(1, "hp")), (0, 100));
    assert_eq!(t.at(z, "hp"), 60);
    Ok(())
}

#[test]
fn b128_memory_is_not_hearing() -> Result<()> {
    let t = stage("for i=2,#pack do pack[i].wait=90 end", 1)?;
    let z = t.first("infected", "x", -60);
    t.go(1, -60, -440)?;
    t.tick(8)?;
    assert_eq!(t.at(z, "mode"), 1);
    t.send(1, "sneak", &[1])?;
    t.tick(8)?;
    assert_eq!(t.at(z, "mode"), 1);
    t.send(1, "sneak", &[0])?;
    t.go(1, 0, 0)?;
    t.tick(9)?;
    assert_eq!(t.at(z, "mode"), 1, "crossing is not an aggro reset");
    t.go(1, 0, 1460)?;
    t.send(1, "sneak", &[1])?;
    t.tick(32)?;
    assert_eq!(
        t.at(z, "mode"),
        1,
        "keep the same quarry outside fresh hearing"
    );
    t.send(1, "sneak", &[0])?;
    t.go(1, 0, 4010)?;
    t.tick(12)?;
    assert_eq!(t.at(z, "mode"), 0, "escape far enough");
    Ok(())
}

#[test]
fn b129_fence_both_sides_and_blocked_landing() -> Result<()> {
    let t = stage("for _,z in ipairs(pack) do z.wait=60 end", 1)?;
    let rail = t.first("lot", "model", 22);
    let (x, y) = (t.at(rail, "x") + 231, t.at(rail, "y"));
    cross(&t, 1, rail, false)?;
    assert_eq!(t.at(1, "pose"), 0, "remote vault");
    t.go(1, 0, 2070)?;
    t.go(1, x as i16, (y - 75) as i16)?;
    cross(&t, 1, rail, true)?;
    assert_eq!(t.at(1, "pose"), 0);
    cross(&t, 1, rail, false)?;
    assert_eq!((t.at(1, "pose"), t.at(1, "link")), (4, rail as i64));
    t.send(1, "walk", &[1, 1])?;
    t.target(1, "strike", 0)?;
    t.tick(22)?;
    assert_eq!(t.at(1, "y"), y - 75, "landing must be delayed");
    t.tick(3)?;
    assert_eq!(
        (t.at(1, "x"), t.at(1, "y"), t.at(1, "pose")),
        (x, y + 75, 0)
    );
    cross(&t, 1, rail, false)?;
    t.tick(26)?;
    assert_eq!((t.at(1, "y"), t.at(1, "pose")), (y - 55, 0));
    // A parked car in the landing zone must not be clipped through.
    let b = stage(
        "local v=next(cars) local a=cars[v] a.x,a.y=-8.69,22.45 indexCar(a) for _,z in ipairs(pack) do z.wait=60 end",
        3,
    )?;
    b.go(1, 0, 2070)?;
    b.go(1, x as i16, (y - 100) as i16)?;
    cross(&b, 1, rail, false)?;
    b.tick(25)?;
    assert_eq!((b.at(1, "pose"), b.at(1, "y")), (0, y - 100));
    Ok(())
}

#[test]
fn b129_every_window_smash_enter_and_leave() -> Result<()> {
    let town = Town::start()?;
    for id in town.objects("building") {
        let t = stage(
            &format!(
                r#"
            for _,z in ipairs(pack) do z.wait=60 end
            local r=rooms[{id}]
            local outside=r.window.street
            place(p.id,p,outside.x,outside.y,0)
            p.gear[4]=12
            equip(p)
        "#
            ),
            3,
        )?;
        let previous = (t.at(1, "x"), t.at(1, "y"));
        cross(&t, 1, id, false)?;
        assert_eq!(t.at(1, "pose"), 0, "intact panes forbid entry");
        for left in [1, 0] {
            cross(&t, 1, id, true)?;
            assert_eq!(t.at(1, "pose"), 6);
            t.tick(5)?;
            assert!(t.at(id, "glass") > left);
            t.tick(22)?;
            assert_eq!(t.at(id, "glass"), left);
        }
        assert_eq!(t.at(1, "gear") >> 12, 10);
        cross(&t, 1, id, true)?;
        assert_eq!(t.at(1, "pose"), 0, "stale break cannot become a vault");
        cross(&t, 1, id, false)?;
        t.tick(24)?;
        assert_eq!((t.at(1, "pose"), t.at(1, "room")), (5, 0));
        t.tick(5)?;
        assert_eq!(t.at(1, "room"), i64::from(id));
        t.tick(5)?;
        cross(&t, 1, id, false)?;
        t.tick(30)?;
        assert_eq!((t.at(1, "pose"), t.at(1, "room")), (0, 0));
        assert_eq!((t.at(1, "x"), t.at(1, "y")), previous);
    }
    Ok(())
}
#[test]
fn b129_bare_hands_and_window_traffic() -> Result<()> {
    let t = stage(
        r#"
        for _,z in ipairs(pack) do z.wait=80 end
        for _,r in pairs(rooms) do
            if r.model==1 then
                local goal=r.window.street
                place(id,p,goal.x,goal.y,0)
                break
            end
        end
    "#,
        9,
    )?;
    t.script.join(2)?;
    let shop = t.first("building", "model", 1);
    for _ in 0..3 {
        cross(&t, 1, shop, true)?;
        t.tick(20)?;
    }
    assert_eq!((t.at(1, "body"), t.at(1, "virus")), (1 << 12, 0));
    cross(&t, 1, shop, false)?;
    cross(&t, 2, shop, false)?;
    t.tick(30)?;
    assert_eq!((t.at(1, "room"), t.at(2, "room")), (i64::from(shop), 0));
    t.tick(6)?;
    cross(&t, 2, shop, false)?;
    t.tick(29)?;
    assert_eq!(t.at(2, "room"), i64::from(shop));
    Ok(())
}

#[test]
fn b130_own_body_survives_restart_and_stalks() -> Result<()> {
    let t = stage(
        r#"
        for i=1,29 do pack[i].wait=250 end
        place(id,p,id==1 and 0 or .8,-5,0)
        if id==1 then
            care.injure(p,3,now)
            p.deadline=now+.8
        else
            p.gear[1],p.gear[11]=1,1
            equip(p)
            wake(p,now)
        end
    "#,
        1,
    )?;
    t.script.join(2)?;
    t.tick(26)?;
    assert_eq!(t.at(1, "pose"), 7);
    let z = t.at(1, "link") as u32;
    assert_eq!(
        (t.at(z, "breed"), t.at(z, "room"), t.at(z, "y")),
        (5, 0, -500)
    );
    t.target(2, "aid", 1)?;
    t.send(1, "recover", &[])?;
    assert_eq!(
        (t.at(2, "vials"), t.at(2, "gear"), t.at(1, "hp")),
        (1, 1, 0)
    );
    t.tick(86)?;
    t.send(1, "recover", &[])?;
    assert_eq!(
        (t.at(1, "hp"), t.at(1, "pose"), t.at(1, "link")),
        (100, 0, 0)
    );
    t.script.leave(1)?;
    wait(&t, 70, || t.at(2, "hp") < 100 || t.at(2, "pose") == 1)?;
    assert_eq!(t.at(z, "hp"), 60);
    t.script.leave(2)?;
    t.script.lua.app_data_mut::<State>().unwrap().clock -= Duration::from_secs(240);
    t.script.join(3)?;
    assert!(!t.objects("infected").contains(&z));
    assert_eq!(t.objects("building").len(), 35);
    Ok(())
}

// B126. A normal infected takes a short step back and keeps following.
// Controlled, separate pushes can topple it before a new attack lands.
#[test]
fn b126_infected_retains_pursuit_until_balance_fails() -> Result<()> {
    let mut early = [false; 2];
    for seed in 1..=14 {
        let t = stage("", seed)?;
        let z = t.first("infected", "x", -60);
        t.go(1, -60, -440)?;
        wait(&t, 120, || t.at(z, "y") >= -592)?;
        let mut fell = false;
        for attempt in 1..=5 {
            let before = t.at(z, "y");
            t.target(1, "shove", z)?;
            t.tick(6)?;
            let after = t.at(z, "y");
            assert!(
                after < before && before - after <= 47,
                "attempt={attempt}, {before}->{after}"
            );
            assert_eq!(
                (t.at(1, "hp"), t.at(1, "pose"), t.at(z, "hp")),
                (100, 0, 60)
            );
            let down = t.at(z, "mode") == 11;
            if attempt == 1 {
                assert!(!down);
            }
            if attempt == 2 {
                early[usize::from(down)] = true;
            }
            if down {
                fell = true;
                t.tick(24)?;
                assert_eq!((t.at(z, "mode"), t.at(z, "y")), (11, after));
                wait(&t, 40, || t.at(z, "mode") == 12)?;
                t.tick(18)?;
                assert_eq!(t.at(z, "mode"), 12);
                wait(&t, 22, || t.at(z, "mode") == 1)?;
                break;
            }
            t.tick(16)?;
            assert_eq!(t.at(z, "mode"), 1);
            assert!(t.at(z, "y") > after, "still incapacitated");
        }
        assert!(fell, "seed {seed}");
    }
    assert_eq!(early, [true, true]);
    Ok(())
}

// B128, B130. After a turn, a survivor can hit an infected that is
// already beside spawn without ever issuing a movement command. The
// attacker has chase memory, but has never been a walking sound source.
#[test]
fn b128_first_contact_without_a_footstep() -> Result<()> {
    let t = stage(
        "local z=pack[1] z.wander=0 z.x,z.y=0,-1 hunt.index(z) world.set(z.id,{x=0,y=-100})",
        1,
    )?;
    let z = t.first("infected", "y", -100);
    t.target(1, "strike", z)?;
    t.tick(18)?;
    assert_eq!(t.at(z, "hp"), 43);
    wait(&t, 18, || t.at(z, "mode") == 1)?;
    assert_eq!(t.at(1, "hp"), 100);
    t.send(1, "rally", &[])?;
    let rally = index(&t.program.schema.events, "rally").unwrap();
    let state = t.script.lua.app_data_ref::<State>().unwrap();
    assert!(state.events.iter().any(|e| e[0] == rally));
    Ok(())
}

// B127. A strike committed one simulation step before a grab must not
// finish in the gap after another player's shove breaks the hold.
#[test]
fn b127_ally_rescue_cannot_replay_a_cancelled_swing() -> Result<()> {
    let setup = r#"
        if p.id==1 then
            local z=pack[1]
            z.x,z.y=0,-1
            hunt.remember(z,p,now)
            z.mode,z.focus,z.wait=2,p.id,0
            hunt.index(z)
            world.set(z.id,{x=0,y=-100,mode=1})
            p.gear[4]=12
            equip(p)
        else
            place(p.id,p,.45,-.4,0)
        end
    "#;
    for seed in 1..=12 {
        let t = stage(setup, seed)?;
        t.script.join(2)?;
        let z = t.first("infected", "y", -100);
        t.target(1, "strike", z)?;
        t.tick(1)?;
        if t.at(1, "pose") != 1 {
            continue;
        }
        t.target(2, "shove", z)?;
        t.tick(2)?;
        t.target(1, "strike", z)?;
        t.tick(5)?;
        assert_eq!(t.at(1, "pose"), 0);
        t.tick(6)?;
        assert_eq!(t.at(z, "hp"), 60);
        assert_eq!(t.at(1, "gear"), 12 << 12);
        return Ok(());
    }
    panic!("no grab")
}

// B130. Exercise the real leave callback with every original and
// turned infected in flight. An empty room gets no follow-up tick.
#[test]
fn b130_last_departure_in_full_pursuit() -> Result<()> {
    let t = stage(
        r#"
        hunt.turn(p,now)
        if p.id==100 then
            for _,z in ipairs(pack) do
                if z.hp>0 then
                    z.mode,z.vx,z.wait=1,1,0
                    world.set(z.id,{mode=1,vx=100})
                end
            end
        end
    "#,
        1,
    )?;
    for id in 2..=100 {
        t.script.join(id)?;
    }
    let active = t
        .objects("infected")
        .into_iter()
        .filter(|i| t.at(*i, "hp") > 0)
        .collect::<Vec<_>>();
    assert_eq!(active.len(), 124);
    assert!(active.iter().all(|i| t.at(*i, "mode") == 1));
    for id in 1..=100 {
        t.script.leave(id)?;
    }
    assert!(active.iter().all(|i| t.at(*i, "mode") == 0));
    Ok(())
}

// B127, B128. Contact can outlast the initial hearing window, including
// at spawn after a survivor brought back a pursuer. A reading pause must
// preserve both the remaining bite delay and the live link.
#[test]
fn b127_grip_keeps_thinking_after_hearing_expires() -> Result<()> {
    let setup = r#"
        local z=pack[1]
        z.x,z.y=0,-1
        hunt.remember(z,p,now)
        z.mode,z.focus,z.wait=2,p.id,0
        hunt.index(z)
        world.set(z.id,{x=0,y=-100,mode=1})
    "#;
    for seed in 1..=10 {
        let t = stage(setup, seed)?;
        t.tick(1)?;
        if t.at(1, "pose") != 1 {
            continue;
        }
        let z = t.at(1, "link") as u32;
        t.tick(11)?;
        t.send(1, "rest", &[])?;
        let hp = t.at(1, "hp");
        t.tick(31 * 20)?;
        assert_eq!(t.at(1, "hp"), hp);
        t.target(1, "shove", 0)?;
        t.tick(7)?;
        assert_eq!(t.at(1, "pose"), 1);
        t.tick(13 * 20)?;
        assert!(t.at(1, "hp") <= 49, "still holding, hp={}", t.at(1, "hp"));
        t.target(1, "shove", 0)?;
        t.tick(8)?;
        assert_eq!(t.at(1, "pose"), 0);
        t.tick(26)?;
        assert_eq!(t.at(z, "mode"), 1);
        return Ok(());
    }
    panic!("no grab")
}

// B128. A direct shove is contact even at the quiet spawn. The target
// should recover its reach and take a step back towards its attacker.
#[test]
fn b128_shoving_without_footsteps_draws_pursuit() -> Result<()> {
    let t = stage(
        "local z=pack[1] z.wander=0 z.x,z.y=0,-1.35 hunt.index(z) world.set(z.id,{x=0,y=-135})",
        1,
    )?;
    let z = t.first("infected", "y", -135);
    t.target(1, "shove", z)?;
    t.tick(6)?;
    let y = t.at(z, "y");
    assert!(y < -165);
    t.tick(14)?;
    assert_eq!(t.at(z, "mode"), 1);
    assert!(t.at(z, "y") > y);
    Ok(())
}

// B130. The 101st casualty must replace a short-lived infected, not
// scenery or a supply. Let a single spectator stay connected past expiry.
#[test]
fn b130_full_room_replaces_and_expires_only_turned_bodies() -> Result<()> {
    let t = stage(
        "if id~=102 then care.injure(p,3,now) p.deadline=now+.2 end",
        1,
    )?;
    let homes = t.objects("building");
    let stock = t.objects("supply");
    let pack = t.objects("infected");
    for id in 2..=100 {
        t.script.join(id)?;
    }
    t.tick(104)?;
    assert_eq!(t.objects("infected").len(), 129);
    t.script.leave(1)?;
    t.script.join(101)?;
    t.tick(23)?;
    let latest = t.at(101, "link") as u32;
    assert_eq!(t.at(latest, "breed"), 5);
    assert_eq!(t.objects("infected").len(), 129);
    t.script.leave(2)?;
    t.script.join(102)?;
    for id in 3..=101 {
        t.script.leave(id)?;
    }
    t.tick(183 * 20)?;
    let sorted = |mut ids: Vec<u32>| {
        ids.sort_unstable();
        ids
    };
    assert_eq!(sorted(t.objects("infected")), sorted(pack));
    assert_eq!(sorted(t.objects("supply")), sorted(stock));
    assert_eq!(sorted(t.objects("building")), sorted(homes));
    assert_eq!(t.at(102, "hp"), 100);
    Ok(())
}

// B131. The two authoritative positions move together. Walking, exhaustion
// and changes of direction never restart the bite timer.
#[test]
fn b131_drag_does_not_break_grip() -> Result<()> {
    let (t, z) = approach(1)?;
    let delta = || (t.at(1, "x") - t.at(z, "x"), t.at(1, "y") - t.at(z, "y"));
    let (x, y) = delta();
    let origin = (t.at(1, "x"), t.at(1, "y"));
    t.send(1, "sprint", &[1])?;
    for i in 0..5 {
        t.send(1, "walk", &[if i == 3 { 255 } else { 1 }, 0])?;
        t.tick(16)?;
        t.script.join(2)?;
        assert!((delta().0 - x).abs() <= 1 && (delta().1 - y).abs() <= 1);
        assert!((speed(&t) - 38.).abs() <= 1.);
        assert_eq!(
            (t.at(z, "vx"), t.at(z, "vy")),
            (t.at(1, "vx"), t.at(1, "vy"))
        );
        assert_eq!(t.at(1, "pose"), 1);
        if i < 3 {
            assert_eq!(t.at(1, "virus"), 0);
        }
        t.script.leave(2)?;
    }
    assert!((t.at(1, "x") - origin.0).abs() > 50);
    assert!(t.at(1, "virus") > 0);
    t.send(1, "walk", &[0, 0])?;
    t.tick(1)?;
    assert_eq!((speed(&t), t.at(z, "vx"), t.at(z, "vy")), (0., 0, 0));
    t.target(1, "shove", 0)?;
    t.tick(7)?;
    assert_eq!(t.at(1, "pose"), 0);
    Ok(())
}

// B132. Move inside the crossing to exercise stamina without meeting a pack.
#[test]
fn b132_sprint_spends_and_requires_release() -> Result<()> {
    let t = stage("for _,z in ipairs(pack) do z.wait=60 end", 0)?;
    t.send(1, "walk", &[1, 0])?;
    t.tick(1)?;
    assert!((speed(&t) - 460.).abs() < 1.);
    t.send(1, "sprint", &[1])?;
    for i in 0..12 {
        t.send(1, "walk", &[if i % 2 == 0 { 255 } else { 1 }, 0])?;
        t.tick(9)?;
        if i < 9 {
            assert!((speed(&t) - 680.).abs() < 1.);
            assert_eq!(t.at(1, "effort"), 228);
        }
    }
    assert_eq!(t.at(1, "effort"), 0);
    assert!((speed(&t) - 460.).abs() < 1.);
    t.send(1, "walk", &[0, 0])?;
    t.tick(60)?;
    t.send(1, "walk", &[1, 0])?;
    t.tick(1)?;
    assert!((speed(&t) - 460.).abs() < 1.);
    t.send(1, "sprint", &[0])?;
    t.send(1, "sprint", &[1])?;
    t.tick(1)?;
    assert!((speed(&t) - 680.).abs() < 1.);
    assert!((178..205).contains(&t.at(1, "effort")));
    t.send(1, "sneak", &[1])?;
    t.tick(1)?;
    assert!((speed(&t) - 134.).abs() < 1.);
    assert!(t.at(1, "effort") < 100);
    t.send(1, "rest", &[])?;
    t.tick(1)?;
    assert_eq!(speed(&t), 0.);
    Ok(())
}

// B133. A client interpolating an idle path needs no further position data.
// Exercise the actual server samples across the centisecond period boundary.
#[test]
fn b133_wandering_matches_the_clock_wrap() -> Result<()> {
    let t = stage(
        r#"
        local z=pack[1]
        local path=z.wander
        local checks=0
        local function check(ok)
            if ok then checks=checks+1 end
        end
        check(path>0)
        hunt.sample(z,599.98)
        local a,b=z.x,z.y
        hunt.sample(z,600.02)
        check(math.abs(z.x-a)<.01 and math.abs(z.y-b)<.01)
        hunt.sample(z,602.6)
        check(math.abs(z.x-a)+math.abs(z.y-b)>.2)
        local x,y=z.x,z.y
        hunt.sample(z,2.6)
        check(math.abs(z.x-x)<.0001 and math.abs(z.y-y)<.0001)
        check(z.wander==path)
        world.set(p.id,{kills=checks})
        "#,
        1,
    )?;
    assert_eq!(t.at(1, "kills"), 5);
    let mut paths = 0;
    for z in t.objects("infected") {
        let code = t.at(z, "wander");
        if t.at(z, "hp") == 0 {
            assert_eq!(code, 0);
            continue;
        }
        paths += 1;
        let d = (((code >> 8 & 255) - 128) as f64).hypot(((code & 255) - 128) as f64);
        assert!((19.0..=121.0).contains(&d));
    }
    assert_eq!(paths, 24);
    Ok(())
}

fn gate(t: &Town, id: u32, r: u32, open: bool) -> Result<()> {
    let mut cmd = vec![u8::from(open)];
    cmd.extend_from_slice(&r.to_le_bytes());
    t.send(id, "door", &cmd)
}
fn door_open(t: &Town, r: u32) -> bool {
    let s = t.script.lua.app_data_ref::<State>().unwrap();
    field(&s, r, "open") == Value::Bool(true)
}

#[test]
fn b134_first_latch_and_released_taps_do_not_restart_movement() -> Result<()> {
    let shop = Town::start()?.first("building", "model", 1);
    // B134. Simulate a starting point at the door, without a previous
    // walk or place call. Only a direction still held can resume.
    let t = stage(
        &format!(
            r#"
        for _,z in ipairs(pack) do z.wait=120 end
        local r=rooms[{shop}]
        p.x,p.y=r.gx,r.gy+.79
    "#
        ),
        1,
    )?;
    t.script.join(2)?;
    gate(&t, 1, shop, true)?;
    gate(&t, 2, shop, true)?;
    t.tick(7)?;
    assert!(door_open(&t, shop));
    assert_eq!(t.at(1, "y"), -531);
    gate(&t, 2, shop, false)?;
    assert!(!door_open(&t, shop));
    t.send(1, "walk", &[1, 255])?;
    t.send(1, "walk", &[0, 0])?;
    t.tick(7)?;
    let point = (t.at(1, "x"), t.at(1, "y"));
    assert_eq!(speed(&t), 0.);
    gate(&t, 1, shop, true)?;
    t.tick(10)?;
    assert!(door_open(&t, shop));
    assert_eq!(point, (t.at(1, "x"), t.at(1, "y")));
    Ok(())
}

#[test]
fn b134_walk_through_every_entrance_without_a_jump() -> Result<()> {
    let town = Town::start()?;
    let objects = town.objects("building");
    assert_eq!(objects.len(), 35);
    for id in objects {
        let t = stage(
            &format!(
                r#"
            for _,z in ipairs(pack) do z.wait=120 end
            local r=rooms[{id}]
            local q=r.entrance.street
            place(p.id,p,q.x,q.y,0)
        "#
            ),
            2,
        )?;
        let side =
            field(&t.script.lua.app_data_ref::<State>().unwrap(), id, "side") == Value::Bool(true);
        let (x, y) = (t.at(1, "x") as i16, t.at(1, "y") as i16);
        let step = |d| if side { (x - d, y) } else { (x, y - d) };
        let (tx, ty) = step(161);
        let packet = [tx.to_le_bytes(), ty.to_le_bytes()].concat();
        assert!(!door_open(&t, id));
        t.send(1, "go", &packet)?;
        t.tick(14)?;
        assert_eq!(t.at(1, "room"), 0, "closed door {id}");
        assert_eq!(speed(&t), 0.);
        t.go(1, x, y)?;
        gate(&t, 1, id, true)?;
        assert!(door_open(&t, id));
        assert_eq!((t.at(1, "x"), t.at(1, "y")), (x.into(), y.into()));
        gate(&t, 1, id, false)?;
        assert!(door_open(&t, id), "debounce");
        for i in [39, 71, 79, 82, 119, 161] {
            let (a, b) = step(i);
            t.go(1, a, b)?;
            assert_eq!(
                t.at(1, "room"),
                if i > 79 { i64::from(id) } else { 0 },
                "door {id} crossed at {i}"
            );
            if (71..=119).contains(&i) {
                gate(&t, 1, id, false)?;
                assert!(door_open(&t, id), "closing on an occupied door");
            }
        }
        gate(&t, 1, id, false)?;
        assert!(!door_open(&t, id));
        t.tick(7)?;
        gate(&t, 1, id, true)?;
        t.go(1, x, y)?;
        assert_eq!(t.at(1, "room"), 0);
        assert_eq!(t.at(id, "glass"), 3);
        assert_eq!(t.at(id, "wood"), 5);
    }
    Ok(())
}

#[test]
fn b134_chase_through_open_door_or_break_the_latch() -> Result<()> {
    let shop = Town::start()?.first("building", "model", 1);
    for shut in [false, true] {
        let t = stage(
            &format!(
                r#"
            local r=rooms[{shop}]
            local a=r.entrance.street
            place(p.id,p,a.x,a.y,0)
            local z=pack[1]
            z.x,z.y,z.wander,z.wait=r.gx,r.gy+4,0,1.25
            hunt.index(z)
            world.set(z.id,{{x=cm(z.x),y=cm(z.y),wander=0}})
            hunt.remember(z,p,now)
            wake(p,now)
            for i=2,#pack do pack[i].wait=60 end
        "#
            ),
            2,
        )?;
        let z = t.first("infected", "x", -770);
        t.use_door(1, shop, false)?;
        if shut {
            gate(&t, 1, shop, false)?;
            assert!(!door_open(&t, shop));
        }
        t.go(1, -770, -869)?;
        if shut {
            wait(&t, 145, || t.at(z, "mode") == 14)?;
            for left in (0..5).rev() {
                wait(&t, 33, || t.at(shop, "wood") == left)?;
                assert_eq!(door_open(&t, shop), left == 0);
                assert_eq!(t.at(z, "room"), 0);
                assert_eq!(t.at(1, "hp"), 100);
            }
        }
        wait(&t, 145, || t.at(z, "room") == i64::from(shop))?;
        assert_eq!(t.at(shop, "glass"), 3);
        assert_eq!(t.at(shop, "wood"), if shut { 0 } else { 5 });
        assert!(door_open(&t, shop));
        wait(&t, 96, || t.at(1, "pose") == 1 || t.at(1, "hp") < 100)?;
        if shut {
            t.script.join(2)?;
            gate(&t, 2, shop, false)?;
            assert!(door_open(&t, shop));
        }
    }
    Ok(())
}

// B133. These are all static starting lanes. Recheck the shoulders on
// layout changes without charging the production startup hook per cell.
#[test]
fn b133_starting_lanes_have_clear_shoulders() -> Result<()> {
    let mut count = 0;
    for start in [1, 5, 9, 13, 17, 21] {
        let t = stage(
            &format!(
                r#"
            local arcs,blocked=0,0
            for i={start},{start}+3 do
                local z=pack[i]
                if z.curve then
                    arcs=arcs+1
                    local a,b=z.ry*.21,z.rx*.21
                    for j=0,6 do
                        local x,y=z.ox+z.rx*j/6,z.oy+z.ry*j/6
                        if not clear(z.room,x-a,y+b) or not clear(z.room,x+a,y-b) then
                            blocked=i
                            break
                        end
                    end
                end
            end
            world.set(p.id,{{kills=arcs,body=blocked}})
        "#
            ),
            1,
        )?;
        assert_eq!(t.at(1, "body"), 0, "unsafe initial path");
        count += t.at(1, "kills");
    }
    assert!(count >= 6);
    Ok(())
}

#[test]
fn b134_push_across_the_opening_but_not_a_locked_wall() -> Result<()> {
    let shop = Town::start()?.first("building", "model", 1);
    let t = stage(
        &format!(
            r#"
        for _,z in ipairs(pack) do z.wait=120 end
        local r=rooms[{shop}]
        if p.id==1 then place(p.id,p,r.gx,r.gy+.55,0)
        else place(p.id,p,r.gx,r.gy-.55,r.id) end
    "#
        ),
        1,
    )?;
    t.script.join(2)?;
    t.target(1, "shove", 2)?;
    t.tick(22)?;
    assert_eq!(t.at(2, "y"), -665);
    gate(&t, 1, shop, true)?;
    t.target(1, "shove", 2)?;
    t.tick(9)?;
    assert!(t.at(2, "y") < -690);
    assert_eq!(t.at(2, "hp"), 100);
    // One actor is now clear. Another is standing exactly on the sill.
    t.go(1, -770, -610)?;
    gate(&t, 2, shop, false)?;
    assert!(door_open(&t, shop));
    t.go(1, -770, -552)?;
    gate(&t, 2, shop, false)?;
    assert!(!door_open(&t, shop));
    Ok(())
}

#[test]
fn b134_opening_under_pressure_releases_the_pursuer() -> Result<()> {
    let shop = Town::start()?.first("building", "model", 1);
    let t = stage(
        &format!(
            r#"
        local r=rooms[{shop}]
        place(p.id,p,r.gx,r.gy-1.54,r.id)
        local z=pack[1]
        z.x,z.y,z.wander=r.gx,r.gy+.79,0
        hunt.index(z)
        world.set(z.id,{{x=cm(z.x),y=cm(z.y),wander=0}})
        r.closedAt=now
        wake(p,now)
        hunt.remember(z,p,now)
        for i=2,#pack do pack[i].wait=120 end
    "#
        ),
        1,
    )?;
    let z = t.first("infected", "x", -770);
    wait(&t, 10, || t.at(z, "mode") == 14)?;
    gate(&t, 1, shop, true)?;
    t.tick(4)?;
    assert_eq!(t.at(z, "mode"), 1);
    assert!(t.at(z, "vy") < -170);
    assert!(t.at(z, "y") < -547);
    assert_eq!(
        (t.at(1, "hp"), t.at(1, "pose"), t.at(shop, "wood")),
        (100, 0, 5)
    );
    wait(&t, 18, || t.at(z, "room") == i64::from(shop))?;
    Ok(())
}
