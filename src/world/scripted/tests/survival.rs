//! B111–B130. Run the shipped theme with the production Lua limits. Advancing
//! the clock here avoids introducing debug actions into the game protocol.
use super::*;
mod outbreak;
mod predation;
mod realism;
mod senses;

struct Town {
    program: Program,
    script: Script,
}

impl Town {
    fn start() -> Result<Self> {
        let (settings, program) = sidewalk()?;
        let script = program.script(&settings, vec![])?;
        script.join(1)?;
        Ok(Self { program, script })
    }

    fn tick(&self, ticks: usize) -> Result<()> {
        for _ in 0..ticks {
            {
                let mut state = self.script.lua.app_data_mut::<State>().unwrap();
                state.sent();
                state.clock -= Duration::from_millis(50);
            }
            self.script.tick(0.05)?;
        }
        Ok(())
    }

    fn at(&self, id: u32, key: &str) -> i64 {
        let state = self.script.lua.app_data_ref::<State>().unwrap();
        let Value::Int(n) = field(&state, id, key) else {
            panic!("{key} must be an integer");
        };
        n
    }

    fn objects(&self, name: &str) -> Vec<u32> {
        let kind = index(&self.program.schema.entities, name).unwrap();
        self.script.lua.app_data_ref::<State>().unwrap().ids(kind)
    }

    fn first(&self, name: &str, key: &str, n: i64) -> u32 {
        self.objects(name)
            .into_iter()
            .find(|&o| self.at(o, key) == n)
            .unwrap()
    }

    fn send(&self, id: u32, name: &str, data: &[u8]) -> Result<()> {
        let mut cmd = vec![index(&self.program.schema.commands, name).unwrap()];
        cmd.extend_from_slice(data);
        let checked = self
            .program
            .schema
            .command(Message::Binary(cmd.into()))
            .unwrap_or_else(|| panic!("invalid {name} frame"));
        self.script.command(id, &checked)?;
        Ok(())
    }

    fn target(&self, id: u32, name: &str, target: u32) -> Result<()> {
        self.send(id, name, &target.to_le_bytes())
    }

    fn go(&self, id: u32, x: i16, y: i16) -> Result<()> {
        let mut data = x.to_le_bytes().to_vec();
        data.extend_from_slice(&y.to_le_bytes());
        self.send(id, "go", &data)?;
        for _ in 0..300 {
            self.tick(1)?;
            if self.at(id, "vx") == 0 && self.at(id, "vy") == 0 {
                break;
            }
        }
        let pos = (self.at(id, "x"), self.at(id, "y"));
        assert_eq!(
            pos,
            (x.into(), y.into()),
            "route for visitor {id} hp {} pose {} holder {} nearest {:?}",
            self.at(id, "hp"),
            self.at(id, "pose"),
            self.at(id, "link"),
            self.objects("infected")
                .into_iter()
                .filter(|z| self.at(*z, "mode") != 0 && self.at(*z, "hp") > 0)
                .map(|z| (z, self.at(z, "x"), self.at(z, "y"), self.at(z, "mode")))
                .collect::<Vec<_>>()
        );
        Ok(())
    }

    fn use_door(&self, id: u32, room: u32, leave: bool) -> Result<()> {
        let mut data = vec![u8::from(leave)];
        data.extend_from_slice(&room.to_le_bytes());
        let side = self.at(id, "room");
        self.send(id, "use", &data)?;
        assert_eq!(self.at(id, "room"), side, "B134: still at the threshold");
        for _ in 0..58 {
            self.tick(1)?;
            if self.at(id, "vx") == 0 && self.at(id, "vy") == 0 {
                break;
            }
        }
        assert_eq!(self.at(id, "room"), if leave { 0 } else { room.into() });
        Ok(())
    }
}

// B111. Room boundaries, contested stock and a late snapshot. A dry town
// eventually stops sending packets and never persists a per-session item.
#[test]
fn b111_shared_goods_and_restock() -> Result<()> {
    let t = Town::start()?;
    let bat = t.first("supply", "x", -36);
    let relay = t.objects("relay")[0];
    t.script.join(2)?;
    assert!(
        binary(wire::frame(&t.script.lua.app_data_ref::<State>().unwrap(), Some(2)).unwrap()).len()
            < 8192
    );
    t.target(1, "take", bat)?;
    t.target(2, "take", bat)?;
    assert_eq!((t.at(1, "gear"), t.at(2, "gear")), (12 << 12, 0));
    t.tick(5)?;
    let receiver = t.first("supply", "item", 5);
    t.target(1, "take", receiver)?;
    assert_eq!((t.at(receiver, "amount"), t.at(relay, "parts")), (1, 0));
    t.tick(5)?;
    t.send(1, "drop", &[4])?;
    assert_eq!(t.objects("supply").len(), 58);
    t.script.join(3)?;
    assert_eq!((t.at(bat, "amount"), t.at(1, "gear")), (0, 0));
    t.tick(56 * 20)?;
    assert_eq!((t.at(bat, "amount"), t.objects("supply").len()), (12, 57));
    t.tick(1)?;
    let mut state = t.script.lua.app_data_mut::<State>().unwrap();
    assert!(wire::frame(&state, None).is_none());
    assert!(state.snapshot().is_none());
    Ok(())
}

// B112, B113. An interrupted bite cannot still hurt the target. The remaining
// infected stop when the visitor leaves. The loot slot outlives the body.
#[test]
fn b112_b113_melee_and_sleep() -> Result<()> {
    let t = Town::start()?;
    let z = t.first("infected", "x", -60);
    let bat = t.first("supply", "x", -36);
    t.target(1, "take", bat)?;
    t.go(1, -60, -440)?;
    // B126–B127. A visitor sees the actual approach, never an attack timer.
    for _ in 0..100 {
        assert_ne!(t.at(z, "mode"), 2);
        if t.at(z, "y") >= -565 {
            break;
        }
        t.tick(1)?;
    }
    assert_eq!((t.at(z, "mode"), t.at(z, "focus")), (1, 0));
    let before = t.at(z, "y");
    t.target(1, "shove", z)?;
    t.tick(6)?;
    assert_ne!(t.at(z, "mode"), 4);
    assert!((20..=47).contains(&(before - t.at(z, "y"))));
    t.tick(16)?;
    assert_eq!((t.at(1, "hp"), t.at(1, "pose")), (100, 0));
    for hp in [23, 0] {
        t.target(1, "strike", z)?;
        // B122. The target is alive through the wind-up.
        t.tick(6)?;
        assert_eq!(t.at(z, "hp"), if hp == 23 { 60 } else { 23 });
        t.tick(3)?;
        assert_eq!(t.at(z, "hp"), hp);
        t.tick(16)?;
    }
    assert_eq!((t.at(1, "kills"), t.at(1, "gear")), (1, 10 << 12));
    t.send(1, "rest", &[])?;
    t.tick(15)?;
    assert!(
        t.objects("infected")
            .iter()
            .all(|&id| matches!(t.at(id, "mode"), 0 | 5))
    );
    assert!(wire::frame(&t.script.lua.app_data_ref::<State>().unwrap(), None).is_none());
    t.tick(49 * 20)?;
    assert_eq!((t.at(z, "hp"), t.at(z, "mode")), (60, 0));
    assert_eq!(t.objects("supply").len(), 58);
    Ok(())
}

// B113. A shove stops at a shop wall, preserves HP, and cannot be repeated
// immediately by a second person. Normal strikes are restricted to enemies.
#[test]
fn b113_push_wall_and_immunity() -> Result<()> {
    let t = realism::stage("for _,z in ipairs(pack) do z.wait=120 end", 1)?;
    t.script.join(2)?;
    t.script.join(3)?;
    for (id, x) in [(1, -435), (2, -555), (3, -465)] {
        t.go(id, 0, -1000)?;
        t.go(id, x, -1000)?;
    }
    let hp = t.at(2, "hp");
    t.target(1, "shove", 2)?;
    t.tick(7)?;
    let dest = t.at(2, "x");
    assert!((-584..-555).contains(&dest), "{dest}");
    assert_eq!(t.at(2, "hp"), hp);
    t.target(3, "shove", 2)?;
    t.tick(10)?;
    assert_eq!(t.at(2, "x"), dest);
    assert!(
        t.script
            .lua
            .app_data_ref::<State>()
            .unwrap()
            .events
            .is_empty()
    );
    t.tick(6)?;
    let hp = t.at(2, "hp");
    t.target(1, "strike", 2)?;
    t.tick(10)?;
    assert_eq!(t.at(2, "hp"), hp);
    assert_eq!(t.at(2, "room"), 0);
    Ok(())
}

// B114. Rescue consumes one kit and preserves the survivor's bat. Starting
// over cannot be used immediately and empties the bag when allowed.
#[test]
fn b114_down_aid_and_recover() -> Result<()> {
    // B127, B130. Reserve the uninfected rescue case for nail wounds.
    let t = realism::stage("p.freeUntil=180", 3)?;
    t.script.join(2)?;
    let kit = t.first("supply", "x", 275);
    let bat = t.first("supply", "x", -36);
    t.target(1, "take", bat)?;
    t.send(2, "sneak", &[1])?;
    t.go(2, 275, 256)?;
    t.target(2, "take", kit)?;
    t.go(2, 0, 0)?;
    t.send(2, "sneak", &[0])?;
    t.go(1, -60, -440)?;
    let until_down = || -> Result<()> {
        for _ in 0..650 {
            if t.at(1, "hp") == 0 {
                break;
            }
            t.tick(1)?;
        }
        assert_eq!(
            t.at(1, "hp"),
            0,
            "target {:?} group {:?}",
            (t.at(1, "x"), t.at(1, "y")),
            t.objects("infected")
                .into_iter()
                .filter(|&z| t.at(z, "mode") > 0 && t.at(z, "hp") > 0)
                .map(|z| (
                    z,
                    t.at(z, "x"),
                    t.at(z, "y"),
                    t.at(z, "mode"),
                    t.at(z, "focus")
                ))
                .collect::<Vec<_>>()
        );
        t.send(1, "recover", &[])?;
        t.send(1, "walk", &[1, 0])?;
        t.tick(2)?;
        assert_eq!((t.at(1, "hp"), t.at(1, "vx")), (0, 0));
        Ok(())
    };
    until_down()?;
    t.target(2, "aid", 1)?;
    assert_eq!((t.at(1, "hp"), t.at(2, "gear")), (0, 1));
    t.go(2, 0, -325)?;
    t.target(2, "aid", 1)?;
    assert_eq!((t.at(1, "hp"), t.at(2, "gear")), (55, 0));
    assert_eq!(t.at(1, "gear"), 12 << 12);
    t.go(2, 0, 0)?;
    // B128. Otherwise the rescuer can become the pursuer's next target.
    t.script.leave(2)?;
    t.go(1, -60, -520)?;
    t.tick(12)?;
    assert_eq!(t.at(1, "hp"), 55);
    until_down()?;
    t.tick(if t.at(1, "pose") == 7 { 82 } else { 62 })?;
    t.send(1, "recover", &[])?;
    assert_eq!(
        (t.at(1, "hp"), t.at(1, "gear"), t.at(1, "x"), t.at(1, "y")),
        (100, 0, 0, 0)
    );
    Ok(())
}

// B115. Use the same doors and item IDs a browser gets.
fn radio_trip(t: &Town) -> Result<()> {
    let relay = t.objects("relay")[0];
    let bat = t.first("supply", "x", -36);
    t.target(1, "take", bat)?;
    // B128, B137. Stay out of both the patrol's forward cone and
    // hearing range. Take the north side of the pole by the workshop.
    t.send(1, "sneak", &[1])?;
    for (part, path, x, y) in [
        (5, &[(-320, -367), (-770, -481)][..], -770, -531),
        (6, &[(-410, 785)][..], -556, 785),
        (
            7,
            &[(289, -362), (425, -600), (950, -600), (1985, -600)][..],
            1985,
            -621,
        ),
    ] {
        let item = t.first("supply", "item", part);
        let room = t.at(item, "room") as u32;
        for &(u, v) in path {
            t.go(1, u, v)?;
        }
        t.go(1, x, y)?;
        t.use_door(1, room, false)?;
        t.target(1, "take", item)?;
        assert_eq!(t.at(item, "amount"), 0);
        t.use_door(1, room, true)?;
        for &(u, v) in path.iter().rev() {
            t.go(1, u, v)?;
        }
        t.go(1, 0, 0)?;
    }
    assert_eq!(t.at(relay, "parts"), 7);
    t.go(1, 418, -280)?;
    t.send(1, "signal", &[])?;
    assert_eq!(t.at(relay, "stage"), 1);
    Ok(())
}

#[test]
fn b115_vacant_during_wave() -> Result<()> {
    let t = Town::start()?;
    radio_trip(&t)?;
    let relay = t.objects("relay")[0];
    t.script.leave(1)?;
    assert_eq!(t.at(relay, "stage"), 3);
    // No ticks with an empty room. The next welcome must be current.
    t.script.lua.app_data_mut::<State>().unwrap().clock -= Duration::from_secs(90);
    t.script.join(2)?;
    assert_eq!(
        (
            t.at(relay, "stage"),
            t.at(relay, "wins"),
            t.at(relay, "parts")
        ),
        (0, 0, 7)
    );
    assert_eq!(t.at(t.first("supply", "x", -36), "amount"), 12);
    assert!(
        t.objects("infected")
            .iter()
            .all(|&id| t.at(id, "vx") == 0 && t.at(id, "vy") == 0)
    );
    Ok(())
}

// First left unguarded, then defended. Both run the real AI and timers.
#[test]
fn b115_public_mission_retry_and_reset() -> Result<()> {
    let t = realism::stage("", 11)?;
    // B121. The same three issued part IDs must move only on success.
    let sites = || {
        [5, 6, 7].map(|item| {
            let id = t.first("supply", "item", item);
            (id, t.at(id, "room"))
        })
    };
    let original = sites();
    radio_trip(&t)?;
    let relay = t.objects("relay")[0];
    t.go(1, 0, 0)?;
    t.tick(20 * 4)?;
    t.script.join(2)?;
    assert!((21500..23000).contains(&t.at(relay, "remaining")));
    t.script.leave(2)?;
    for _ in 0..600 {
        if t.at(relay, "stage") != 1 {
            break;
        }
        t.tick(1)?;
    }
    assert_eq!((t.at(relay, "stage"), t.at(relay, "parts")), (3, 7));
    t.tick(245)?;
    assert_eq!((t.at(relay, "stage"), t.at(relay, "integrity")), (0, 100));
    assert_eq!(sites(), original);
    // B127. This time a second visitor guards the first against grabs.
    t.script.join(3)?;
    t.go(3, 0, 0)?;
    t.target(3, "take", t.first("supply", "x", -36))?;
    assert_eq!(t.at(3, "gear"), 12 << 12);
    t.send(3, "sneak", &[1])?;
    t.go(3, 483, -216)?;
    t.go(1, 418, -280)?;
    t.send(1, "signal", &[])?;
    let enemies = t.objects("infected");
    for _ in 0..610 {
        t.tick(1)?;
        if t.at(relay, "stage") != 1 {
            break;
        }
        for guard in [1, 3] {
            if t.at(guard, "pose") == 1 {
                t.target(guard, "shove", 0)?;
                continue;
            }
            let range = if t.at(guard, "gear") >= 4096 {
                220
            } else {
                157
            };
            if enemies.iter().any(|&id| {
                t.at(id, "hp") > 0
                    && (t.at(id, "x") - t.at(guard, "x")).pow(2)
                        + (t.at(id, "y") - t.at(guard, "y")).pow(2)
                        < range * range
            }) {
                t.target(guard, "strike", 0)?;
            }
        }
    }
    assert_eq!((t.at(relay, "stage"), t.at(relay, "wins")), (2, 1));
    assert_eq!(t.at(1, "hp"), 100);
    t.tick(1820)?;
    assert_eq!((t.at(relay, "stage"), t.at(relay, "parts")), (0, 0));
    let next = sites();
    assert_eq!(original.map(|p| p.0), next.map(|p| p.0));
    for (id, room) in next {
        assert_eq!(t.at(id, "amount"), 1);
        assert!(original.iter().all(|&(_, old)| old != room));
    }
    assert_eq!(t.objects("supply").len(), 57);
    Ok(())
}

// B117. Tools share a byte with bells, never a count. The trap has one
// charge, checks physical contact and never hits the other visitor.
#[test]
fn b117_repair_or_set_wire() -> Result<()> {
    for repair in [false, true] {
        let t = Town::start()?;
        let bat = t.first("supply", "x", -36);
        let tools = t.first("supply", "x", 846);
        let enemy = t.first("infected", "x", -60);
        t.target(1, "take", bat)?;
        t.go(1, 846, 463)?;
        t.target(1, "take", tools)?;
        let initial = (12 << 12) | (1 << 10);
        assert_eq!(t.at(1, "gear"), initial);
        t.tick(5)?;
        t.send(1, "repair", &[])?;
        assert_eq!(t.at(1, "gear"), initial);
        t.go(1, 0, 0)?;
        t.go(1, -60, -440)?;
        if repair {
            for _ in 0..130 {
                if t.at(enemy, "y") >= -620 {
                    break;
                }
                t.tick(1)?;
            }
            t.target(1, "strike", enemy)?;
            assert_eq!(t.at(1, "gear"), initial);
            t.tick(9)?;
            assert_eq!(t.at(1, "gear"), initial - 4096);
            t.tick(17)?;
            t.send(1, "repair", &[])?;
            assert_eq!(t.at(1, "gear"), 12 << 12);
            continue;
        }
        t.send(1, "consume", &[9])?;
        assert_eq!(t.at(1, "gear"), 12 << 12);
        let trap = t.first("supply", "item", 10);
        t.script.join(2)?;
        t.go(2, -50, -435)?;
        assert!(t.objects("supply").contains(&trap));
        for _ in 0..130 {
            if !t.objects("supply").contains(&trap) {
                break;
            }
            t.tick(1)?;
        }
        assert!(!t.objects("supply").contains(&trap));
        assert_eq!((t.at(enemy, "hp"), t.at(enemy, "mode")), (35, 4));
        assert_eq!((t.at(1, "hp"), t.at(2, "hp")), (100, 100));
    }
    Ok(())
}

// B111–B117. All 100 clients active. Bound each tick under the actual Lua
// hook, including the command/AI burst in a crowded intersection.
#[test]
fn b116_hundred_visitors_control_bursts() -> Result<()> {
    let t = Town::start()?;
    let mut peak = 0;
    for id in 2..=100 {
        t.script.join(id)?;
    }
    assert_eq!(t.objects("player").len(), 100);
    for tick in 0..600 {
        if tick % 10 == 0 {
            for id in 1..=100 {
                let d = if (tick / 30 + id) % 2 == 0 { 1 } else { 255 };
                let h = if id % 3 == 0 { 0 } else { d };
                let v = if h == 0 { d } else { 0 };
                t.send(id, "walk", &[h, v])?;
                if tick % 20 == 0 {
                    t.target(id, if id % 4 == 0 { "strike" } else { "shove" }, 0)?
                }
            }
        }
        t.tick(1)?;
        if tick % 50 == 0 {
            peak = peak.max(t.script.lua.used_memory());
        }
    }
    t.script.lua.gc_collect()?;
    let live = t.script.lua.used_memory();
    eprintln!("B116 active Lua heap: peak sample {peak}, live {live}");
    assert!(peak < 2 * 1024 * 1024);
    assert_eq!(t.objects("building").len(), 35);
    assert!(t.objects("supply").len() <= 75);
    Ok(())
}

// B118. The first shambler is at (-60, -860) cm. Use the actual weather
// sequence. The same quiet footsteps carry farther at night and less in rain.
#[test]
fn b118_footsteps_and_weather() -> Result<()> {
    for (age, y, heard) in [
        (0, -482, false),
        (602, -482, true),
        (0, -550, true),
        (310, -550, false),
    ] {
        let t = Town::start()?;
        let z = t.first("infected", "x", -60);
        t.script.lua.app_data_mut::<State>().unwrap().clock -= Duration::from_secs(age);
        t.tick(1)?;
        t.send(1, "sneak", &[1])?;
        assert_eq!(t.at(1, "gear"), 8);
        t.go(1, -60, y)?;
        t.tick(8)?;
        assert_eq!(t.at(z, "mode") == 1, heard, "age={age}, y={y}");
        if !heard {
            // B144. Empty fists carry only 2.8 m before weather. They no
            // longer mark a crouching visitor as sprinting for 2.5 s.
            t.target(1, "strike", 0)?;
            t.tick(8)?;
            assert_eq!(t.at(z, "mode"), 0, "miss at age={age}, y={y}");
        }
    }
    Ok(())
}

// B111, B117. Fill the temporary pool from actual respawning stock and check
// that the next refused drop never consumes inventory or evicts the street.
#[test]
fn b111_drop_pool_backpressure() -> Result<()> {
    let t = Town::start()?;
    let bat = t.first("supply", "x", -36);
    for guest in 1..=19 {
        if guest > 1 {
            t.script.join(guest)?;
            t.go(guest, 0, 0)?;
        }
        t.target(guest, "take", bat)?;
        assert_eq!(t.at(guest, "gear"), 12 << 12);
        t.script.lua.app_data_mut::<State>().unwrap().clock -= Duration::from_secs(56);
        t.tick(1)?;
    }
    for guest in 1..=19 {
        t.send(guest, "drop", &[4])?;
        assert_eq!(t.at(guest, "gear"), if guest == 19 { 12 << 12 } else { 0 });
    }
    assert_eq!(t.objects("supply").len(), 75);
    assert_eq!(t.objects("sky").len(), 1);
    assert_eq!(t.objects("building").len(), 35);
    assert_eq!(t.objects("fixture").len(), 215);
    t.script.lua.app_data_mut::<State>().unwrap().clock -= Duration::from_secs(56);
    t.tick(1)?;
    assert_eq!(t.objects("supply").len(), 57);
    t.send(19, "drop", &[4])?;
    assert_eq!(t.at(19, "gear"), 0);
    Ok(())
}

// B104, B112, B114. Lead one infected into the lane, then drive the actual
// red car toward the crowd. The car stops for visitors and only hits infected.
#[test]
fn b112_vehicle_contact_spares_people() -> Result<()> {
    let t = Town::start()?;
    let red = t.first("vehicle", "tone", 3);
    let infected = t.first("infected", "y", -860);
    t.go(1, -74, 885)?;
    let mut data = vec![0];
    data.extend_from_slice(&red.to_le_bytes());
    t.send(1, "use", &data)?;
    assert_eq!(t.at(red, "driver"), 1);
    t.script.join(2)?;
    // B133. Lead the roaming walker across the car's path at a safe angle.
    t.go(2, -320, -490)?;
    for _ in 0..65 {
        if t.at(infected, "x") < -150 {
            break;
        }
        t.tick(1)?;
    }
    t.go(2, -227, -1080)?;
    t.send(2, "rest", &[])?;
    let hp = t.at(2, "hp");
    assert!(hp > 0 && t.at(infected, "x") < -150);
    // The schema stores fields in name order (brake, steer, throttle).
    for _ in 0..4 {
        t.send(1, "drive", &[0, 0, 1])?;
        t.tick(15)?;
    }
    assert!(
        (-880..-780).contains(&t.at(red, "y")),
        "car must stop before the visitor: speed={} y={} infected=({},{})",
        t.at(red, "speed"),
        t.at(red, "y"),
        t.at(infected, "x"),
        t.at(infected, "y")
    );
    assert_eq!(t.at(red, "speed"), 0);
    assert_eq!(t.at(infected, "hp"), 0);
    assert!(t.at(1, "kills") >= 1);
    assert_eq!(t.at(2, "hp"), hp);
    Ok(())
}

// B112, B115. When both groups reach the same transmitter there should
// still be a visible gap between bodies. Exercise real steering in the street.
#[test]
fn b112_crowd_around_radio() -> Result<()> {
    let t = Town::start()?;
    radio_trip(&t)?;
    t.go(1, 0, 0)?;
    let relay = t.objects("relay")[0];
    let group = t.objects("infected");
    let mut closest = i64::MAX;
    let mut maximum = 0;
    for _ in 0..610 {
        t.tick(1)?;
        if t.at(relay, "stage") != 1 {
            break;
        }
        let at: Vec<(i64, i64)> = group
            .iter()
            .copied()
            .filter(|id| t.at(*id, "hp") > 0)
            .map(|id| (t.at(id, "x"), t.at(id, "y")))
            .filter(|(x, y)| (x - 418).pow(2) + (y + 280).pow(2) < 300 * 300)
            .collect();
        maximum = maximum.max(at.len());
        for (i, (x, y)) in at.iter().enumerate() {
            for (a, b) in &at[i + 1..] {
                closest = closest.min((x - a).pow(2) + (y - b).pow(2));
            }
        }
    }
    eprintln!(
        "B112: {maximum} by relay, closest bodies {:.1} cm",
        (closest as f64).sqrt()
    );
    assert!(maximum >= 3);
    assert!(closest > 47 * 47);
    Ok(())
}
