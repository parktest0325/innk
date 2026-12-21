//! B144. No hearing distance, timestamp or position is sent by the player.
//! Run the real Lua modules under the live join, command and tick budgets.
use super::{predation::check_room, realism::stage, *};

#[test]
fn b144_impact_not_windup_and_origin_before_recoil() -> Result<()> {
    for (move_id, radius, contact, gear, down) in [
        (1, 6, 0.28, 0, 0),
        (2, 8, 0.26, 0, 0),
        (3, 13, 0.40, 3, 0),
        (7, 9, 0.42, 0, 11),
        (8, 15, 0.55, 3, 11),
    ] {
        check_room(&format!(
            r#"
            local a,z,far=pack[1],pack[2],pack[3]
            local x=1.24
            p.x,p.y,p.gear[4]=0,0,{gear}
            a.x,a.y,a.wander,a.room,a.mode,a.wait=x,0,0,0,{down},now+5
            z.x,z.y,z.room=x+{radius}-.01,0,0
            far.x,far.y,far.room=x+{radius}+.01,0,0
            hunt.index(a)
            encounter.fight(p,a.id,{move_id}==1,now)
            check(p.swing=={move_id} and p.aim==a)
            check(not hunt.listening(now) and p.loudUntil==0)
            encounter.tick(now+{contact}-.001)
            check(not hunt.closest(z,now+{contact}-.001,1))
            local landed=now+{contact}+.001
            encounter.tick(landed)
            -- Isolate sound from the deliberately provoked prey.
            engaged[p.id]=nil
            check(hunt.listening(landed))
            local q,d,mode=hunt.closest(z,landed,1)
            check(q and q.x==x and q.y==0 and mode==6 and not z.trace)
            check(not hunt.closest(far,landed,1))
            p.x,p.y=-6,-8
            check(q and hunt.closest(z,landed+1,1)==q and q.x==x and q.y==0)
            check(not hunt.closest(z,landed+20,1))
            "#
        ))?;
    }
    Ok(())
}

#[test]
fn b144_swing_that_misses_does_not_tag_the_attacker() -> Result<()> {
    check_room(
        r#"
        local a,z,far=pack[1],pack[2],pack[3]
        p.x,p.y,p.gear[4]=0,0,2
        a.x,a.y,a.wander,a.room=1,0,0,0
        z.x,z.y,z.room=3.9,0,0
        far.x,far.y,far.room=4.01,0,0
        encounter.fight(p,a.id,false,now)
        a.x=7
        encounter.tick(now+.41)
        local q,d,mode=hunt.closest(z,now+.42,1)
        check(q and q.x==0 and q.y==0 and mode==6)
        check(not hunt.closest(far,now+.42,1) and p.gear[4]==2 and p.loudUntil==0)
        -- No late replay of an old sound after wandering into its radius.
        far.x=1
        check(not hunt.closest(far,now+.53,1))
        hunt.silence()
        check(not hunt.listening(now+.54) and not hunt.closest(z,now+.54,1))
        encounter.fight(p,a.id,false,now+2)
        check(not hunt.listening(now+2))
        "#,
    )
}

#[test]
fn b144_pane_cracks_and_breaks_from_either_side() -> Result<()> {
    for inside in [true, false] {
        check_room(&format!(
            r#"
            local r=crossing[5]
            local w,z,far,indoors=r.window,pack[1],pack[2],pack[3]
            local side={inside} and w.floor or w.street
            p.room,p.x,p.y,p.gear[4]=side.room,side.x,side.y,2
            z.x,z.y,z.room=w.x+11.99,w.y,0
            far.x,far.y,far.room=w.x+20.99,w.y,0
            indoors.x,indoors.y,indoors.room=w.x-4,w.y,r.id
            local function strike(t)
              breach.crossPlayer(p,{{target=r.id,smash=true}},t,encounter.commit)
              breach.tick(t+.41)
            end
            strike(now)
            check(w.glass==1 and p.loudUntil==0)
            check(hunt.closest(z,now+.41,1)==w.street)
            check(hunt.closest(indoors,now+.41,1)==w.floor)
            check(not hunt.closest(far,now+.41,1))
            strike(now+1.3)
            check(w.glass==0 and p.gear[4]==0)
            check(hunt.closest(far,now+1.72,1)==w.street)
            "#
        ))?;
    }
    Ok(())
}

#[test]
fn b144_weather_walls_memory_and_strongest_contact() -> Result<()> {
    check_room(
        r#"
        local r,z,wet,night=crossing[5],pack[1],pack[2],pack[3]
        local w=r.window
        z.x,z.y,z.room=w.x+6,w.y,0
        r.open=false
        hunt.sound(w.x,w.y,r.id,10,now)
        check(not hunt.closest(z,now,1))
        r.open=true
        hunt.sound(w.x,w.y,r.id,10,now+.1)
        check(hunt.closest(z,now+.1,1)==r.entrance.street)
        hunt.silence()
        wet.x,wet.y,wet.room=0,9,0
        night.x,night.y,night.room=0,11,0
        hunt.sound(0,0,0,10,now)
        check(not hunt.closest(wet,now,.78))
        check(hunt.closest(night,now,1.22))
        hunt.sound(0,3,0,15,now+.11)
        hunt.sound(0,4,0,6,now+.12)
        local q=hunt.closest(wet,now+.13,1)
        check(q and q.y==3)
        p.x,p.y,p.hp=0,1,100
        hunt.remember(wet,p,now+.14)
        hunt.sound(0,6,0,21,now+.15)
        check(hunt.closest(wet,now+.16,1)==p and not wet.echo)
        "#,
    )
}

#[test]
fn b144_infected_can_raise_a_racket_at_either_opening() -> Result<()> {
    for door in [false, true] {
        check_room(&format!(
            r#"
            local r=crossing[5]
            local edge={door} and r.entrance or r.window
            local x,y={door} and r.gx or edge.x,{door} and r.gy or edge.y
            local short,long={door} and 10 or 12,{door} and 15 or 21
            local a,z,b=pack[1],pack[2],pack[3]
            a.x,a.y,a.room,a.wander,a.mode,a.breed=edge.street.x,edge.street.y,0,0,0,1
            z.x,z.y,z.room=x+short-.01,y,0
            b.x,b.y,b.room=x,y+long-.01,0
            r.open,r.closedAt=false,nil
            r.wood={door} and 2 or 5
            r.window.glass=2
            hunt.index(a)
            breach.cross(a,r,now)
            check(not hunt.listening(now))
            breach.cross(a,r,now+1)
            check(hunt.closest(z,now+1,1)==edge.street)
            check(not hunt.closest(b,now+1,1))
            breach.cross(a,r,now+2)
            check(hunt.closest(b,now+2,1)==edge.street)
            check({door} and r.open and r.wood==0 or not {door} and r.window.glass==0)
            "#
        ))?;
    }
    Ok(())
}

#[test]
fn b144_actual_ticks_sleep_after_a_burst() -> Result<()> {
    let town = stage(
        r#"
        local z=pack[1]
        z.x,z.y,z.wander,z.room,z.wait=0,-10,0,0,0
        z.mode,z.vx,z.vy=0,0,0
        hunt.index(z)
        world.set(z.id,{x=0,y=-1000,mode=0,wander=0})
        for i=1,100 do hunt.sound(0,-8,0,4,now) end
        "#,
        9,
    )?;
    let z = town.first("infected", "y", -1000);
    town.tick(6)?;
    assert_eq!(town.at(z, "mode"), 6);
    assert!(town.at(z, "vy") > 0);
    town.tick(120)?;
    assert_eq!(town.at(z, "mode"), 0);
    Ok(())
}
