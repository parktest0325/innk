//! B137, B138. Exercise the real patrol, sight, chase and wound paths.
//! The probes live only inside the isolated test room.
use super::{realism::stage, *};

// The restricted script environment deliberately has no assertion library.
// Report the first failed check through an existing test visitor field.
pub(super) fn check_room(scene: &str) -> Result<()> {
    let t = stage(
        &format!(
            r#"
        local checkNo,bad=0,0
        local function check(ok)
            checkNo=checkNo+1
            if not ok and bad==0 then bad=checkNo end
        end
        {scene}
        world.set(p.id,{{kills=bad}})
    "#
        ),
        1,
    )?;
    assert_eq!(t.at(1, "kills"), 0, "failed scene check");
    Ok(())
}

#[test]
fn b137_silent_in_front_behind_and_memory() -> Result<()> {
    check_room(
        r#"
        local z=pack[1]
        z.x,z.y,z.vx,z.vy,z.wander=0,-9,0,1,0
        p.x,p.y,p.sneaking=0,-5,true
        wake(p,now)
        check(hunt.closest(z,now,0)==p)
        p.y=-20
        check(hunt.closest(z,now,0)==p)
        z.trace=nil
        p.y=-13
        check(not hunt.closest(z,now,1))
        p.sneaking=false
        check(hunt.closest(z,now,1)==p)
        z.trace=nil
        p.sneaking=true
        p.y=-3
        check(not hunt.closest(z,now,0))
        p.sneaking=false
        check(hunt.closest(z,now,0)==p)
        z.trace=nil
        p.y=-2.99
        check(not hunt.closest(z,now,0))
        p.x,p.y=4,-6
        check(hunt.closest(z,now,0)==p)
        z.trace=nil
        p.y=-7
        check(not hunt.closest(z,now,0))
        p.x,p.y=0,-4.5
        p.resting=true
        check(not hunt.closest(z,now,0))
        p.resting,p.protected=false,now+1
        check(not hunt.closest(z,now,0))
        p.protected,p.activeUntil=0,now
        check(not hunt.closest(z,now,0))
    "#,
    )
}

#[test]
fn b137_patrol_tangent_at_clock_wrap() -> Result<()> {
    check_room(
        r#"
        local z=pack[1]
        local f={x=0,y=0,room=0}
        for _,t in ipairs({.23,2,8.41,599.82,600.05}) do
            hunt.sample(z,t+.16)
            local a,b=z.x,z.y
            hunt.sample(z,t)
            local dx,dy=a-z.x,b-z.y
            local len=math.sqrt(dx*dx+dy*dy)
            if len>.01 then
                f.x,f.y=z.x+dx/len,z.y+dy/len
                check(hunt.sees(z,f,1,t))
                f.x,f.y=z.x-dx/len,z.y-dy/len
                check(not hunt.sees(z,f,1,t))
            end
        end
        check(checkNo>=6)
    "#,
    )
}

#[test]
fn b137_sightlines_at_doors_glass_shelves_and_cars() -> Result<()> {
    for group in Town::start()?.objects("building").chunks(4) {
        let ids = group
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        check_room(
            &r#"
        for _,id in ipairs({IDS}) do
            local r=rooms[id]
            local e,w=r.entrance,r.window
            check(not breach.visible(e.floor,e.street))
            r.open=true
            check(breach.visible(e.street,e.floor))
            r.open=false
            check(breach.visible(w.floor,w.street))
            check(breach.visible(w.street,w.floor))
            local a={x=r.x+.5,y=r.y+.5,room=id}
            local b={x=r.x-.5,y=r.y+.5,room=0}
            check(not breach.visible(a,b))
        end
        "#
            .replace("IDS", &ids),
        )?;
    }
    check_room(
        r#"
        local r=crossing[5]
        local a={x=r.x+2.1,y=r.y+3,room=r.id}
        local b={x=r.x+4.2,y=a.y,room=r.id}
        check(not breach.visible(a,b))
        a.x,a.y,a.room=-13.8,-4.2,0
        b.x,b.y,b.room=-13.8,-.9,0
        check(breach.visible(a,b))
        b.sneaking=true
        check(not breach.visible(a,b))
        a.x,a.y=-19.3,-9
        b.x,b.y,b.sneaking=-16.1,-9,false
        check(not breach.visible(a,b))
    "#,
    )
}

// B138. Force the two rolls around the exact boundary in an isolated VM.
// Run through encounter.attack -> hurt -> care.injure -> field, including
// the protected and already infected cases.
#[test]
fn b138_ordinary_contact_and_glass() -> Result<()> {
    for (kind, kind_roll) in [(1, 88), (2, 1)] {
        for roll in [1, 5, 6, 100] {
            let t = stage(
                &format!(
                    r#"
                local old,n=math.random,0
                math.random=function(upper)
                    if upper==100 then
                        n=n+1
                        if n==1 then return {kind_roll} end
                        return {roll}
                    elseif upper then return 4 end
                    return old()
                end
                p.freeUntil=now+2
                encounter.attack(pack[1],p,now)
                encounter.attack(pack[2],p,now)
                math.random=old
                world.set(p.id,{{kills=n}})
            "#
                ),
                2,
            )?;
            assert_eq!(t.at(1, "kills"), 3);
            assert_eq!(t.at(1, "hp"), if kind == 1 { 92 } else { 88 });
            assert_eq!(t.at(1, "body"), kind << 4);
            assert_eq!(t.at(1, "virus"), if roll <= 5 { 121 } else { 0 });
            let field = index(&t.program.schema.events, "field").unwrap();
            let state = t.script.lua.app_data_ref::<State>().unwrap();
            let msg = state.events.iter().find(|e| e[0] == field).unwrap();
            assert_eq!(msg[5], 14, "{msg:?}");
            assert_eq!(msg[10], 8 + kind as u8 + if roll <= 5 { 32 } else { 0 });
        }
    }
    check_room(
        r#"
        local old=math.random
        math.random=function() return 1 end
        care.injure(p,1,now,4)
        check(not p.deadline)
        care.injure(p,2,now,4,true)
        check(p.deadline==now+120)
        care.injure(p,3,now+5,4,true)
        check(p.deadline==now+120)
        math.random=old
    "#,
    )
}

#[test]
fn b138_first_aid_caps_below_full_health() -> Result<()> {
    let t = stage(
        r#"
        p.gear[1]=1
        p.hp=28
        stats(p,{hp=28})
        equip(p)
        care.injure(p,3,now,4,true)
        care.injure(p,1,now,3,true)
        "#,
        11,
    )?;
    t.send(1, "consume", &[1])?;
    assert_eq!((t.at(1, "hp"), t.at(1, "gear")), (73, 0));
    assert_eq!(t.at(1, "virus"), 121);
    assert_eq!(t.at(1, "body"), (7 << 12) | (1 << 8));
    Ok(())
}

// B140. Same strike command for a chosen target and automatic aim. No
// weapon choice, damage, infection or fall state is supplied by a client.
fn floor_scene(extra: &str) -> Result<(Town, u32)> {
    let t = stage(
        &format!(
            r#"
        if id==1 then
            local z=pack[1]
            z.x,z.y,z.vx,z.vy,z.wander=1.1,0,0,0,0
            z.mode,z.wait=11,now+12
            {extra}
            hunt.index(z)
            world.set(z.id,{{x=cm(z.x),y=cm(z.y),mode=z.mode,wander=0}})
            equip(p)
        end
    "#
        ),
        4,
    )?;
    let z = t
        .objects("infected")
        .into_iter()
        .find(|&id| t.at(id, "mode") >= 11)
        .unwrap();
    Ok((t, z))
}
fn check_wind(t: &Town, z: u32, mode: u8) {
    let id = index(&t.program.schema.events, "wind").unwrap();
    let state = t.script.lua.app_data_ref::<State>().unwrap();
    let e = state.events.iter().find(|e| e[0] == id).expect("no wind");
    assert_eq!(e[6], mode, "{e:?}");
    assert_eq!(e[7..11], z.to_le_bytes());
}
#[test]
fn b140_boot_and_bat_commit_at_different_times() -> Result<()> {
    for armed in [false, true] {
        let (t, z) = floor_scene(if armed { "p.gear[4]=1" } else { "" })?;
        t.script.join(2)?;
        let xy = (t.at(z, "x"), t.at(z, "y"));
        t.target(1, "strike", if armed { z } else { 0 })?;
        check_wind(&t, z, if armed { 8 } else { 7 });
        t.tick(if armed { 10 } else { 8 })?;
        assert_eq!(t.at(z, "hp"), 60);
        assert_eq!(t.at(1, "gear"), if armed { 4096 } else { 0 });
        t.tick(2)?;
        let left = if armed { 12 } else { 32 };
        assert_eq!(t.at(z, "hp"), left);
        assert_eq!(t.at(z, "mode"), 11);
        assert_eq!((t.at(z, "x"), t.at(z, "y")), xy);
        assert_eq!(t.at(1, "gear"), 0);
        t.target(1, "strike", z)?;
        t.tick(19)?;
        assert_eq!(t.at(z, "hp"), left, "ignored early replay");
        t.target(1, "strike", z)?;
        check_wind(&t, z, 7);
        t.tick(11)?;
        assert_eq!(t.at(z, "hp"), (left - 28).max(0));
        assert_eq!(t.at(1, "kills"), armed as i64);
        assert_eq!(t.at(2, "hp"), 100);
    }
    Ok(())
}
#[test]
fn b140_floor_strike_loses_a_rising_or_distant_target() -> Result<()> {
    let (t, z) = floor_scene("p.gear[4]=2 z.mode,z.wait=12,now+.96")?;
    t.target(1, "strike", z)?;
    check_wind(&t, z, 8);
    t.tick(13)?;
    assert_eq!((t.at(z, "hp"), t.at(1, "gear")), (60, 8192));
    let (t, z) = floor_scene("p.gear[4]=2 z.x=2.19")?;
    t.target(1, "strike", z)?;
    check_wind(&t, z, 8);
    t.send(1, "walk", &[255, 0])?;
    t.tick(13)?;
    // Walk packets are sparse. A release publishes the final stop.
    t.send(1, "walk", &[0, 0])?;
    t.tick(1)?;
    assert!(t.at(1, "x") < -40, "stopped at {}", t.at(1, "x"));
    assert_eq!((t.at(z, "hp"), t.at(1, "gear")), (60, 8192));
    let (t, z) = floor_scene("z.mode,z.wait=12,now+.49")?;
    t.target(1, "strike", z)?;
    check_wind(&t, z, 2);
    t.tick(7)?;
    assert_eq!(t.at(z, "hp"), 43);
    Ok(())
}

#[test]
fn b140_support_limb_and_simultaneous_finishers() -> Result<()> {
    let (t, z) = floor_scene("care.injure(p,1,now,5)")?;
    t.target(1, "strike", z)?;
    t.tick(10)?;
    assert_eq!(t.at(z, "hp"), 37);
    let (t, z) = floor_scene("care.injure(p,1,now,4) p.gear[4]=1")?;
    t.target(1, "strike", z)?;
    t.tick(13)?;
    assert_eq!(t.at(z, "hp"), 20);
    let (t, z) = floor_scene("p.gear[4]=2")?;
    t.script.join(2)?;
    t.target(1, "strike", z)?;
    t.tick(32)?;
    t.target(1, "strike", z)?;
    t.target(2, "strike", z)?;
    t.tick(16)?;
    assert_eq!(
        (t.at(z, "hp"), t.at(1, "kills"), t.at(2, "kills")),
        (0, 0, 1)
    );
    assert_eq!(
        t.at(1, "gear"),
        4096,
        "no durability after another player's kill"
    );
    Ok(())
}
