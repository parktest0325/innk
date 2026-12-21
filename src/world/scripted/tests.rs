//! B101. Test two independent games against the same packet and room code.
use super::*;
use crate::world::{
    runtime::Room as _,
    schema::{Value, index},
};
use axum::extract::ws::Message;
use serde_json::json;
use std::path::Path;
use tokio::sync::mpsc;

mod survival;

const FLIGHT: &str = "tools/fixtures/world-v2";

fn prepare(theme: &str) -> Result<(Settings, Program)> {
    let mut settings = Settings {
        enabled: true,
        allow_scripts: true,
        ..Settings::default()
    };
    let program = Program::load(Path::new(theme), &mut settings)?;
    program.check(&settings)?;
    Ok((settings, program))
}

fn binary(msg: Message) -> Bytes {
    let Message::Binary(data) = msg else {
        panic!("expected binary frame")
    };
    data
}

fn field(s: &State, id: u32, key: &str) -> Value {
    let row = &s.rows[&id];
    let layout = &s.schema.entities[row.kind as usize];
    layout.fields[layout.index(key).unwrap()].read(&row.data)
}

#[test]
fn b101_schema_and_caps() -> Result<()> {
    let (settings, program) = prepare(FLIGHT)?;
    assert_eq!(
        (
            settings.tick_rate,
            settings.max_players,
            settings.max_entities
        ),
        (7, 6, 32)
    );
    let mut capped = Settings {
        tick_rate: 3,
        max_players: 2,
        max_entities: 1,
        ..settings.clone()
    };
    let program2 = Program::load(Path::new(FLIGHT), &mut capped)?;
    assert_eq!(
        (capped.tick_rate, capped.max_players, capped.max_entities),
        (3, 2, 1)
    );
    let Message::Text(desc) = &program2.schema.descriptor else {
        panic!()
    };
    let info: serde_json::Value = serde_json::from_str(desc)?;
    assert_eq!(info["tick_rate"], 3);
    assert_eq!(
        info["commands"][0]["fields"],
        json!([["x", "u16"], ["y", "u16"], ["z", "u16"]])
    );
    for private in [
        "server/world.lua",
        "allow_scripts",
        "function",
        "rooms",
        "database",
    ] {
        assert!(!desc.contains(private));
    }
    assert_eq!(
        program.schema.entities[program.schema.player as usize].size,
        8
    );
    let db = Some(Path::new("unused.db"));
    let mut config = Settings {
        enabled: true,
        ..Settings::default()
    };
    assert!(config.check(db, Path::new(FLIGHT)).is_err());
    assert!(config.check(db, Path::new("themes/default")).is_ok());
    config.enabled = false;
    assert!(config.check(None, Path::new(FLIGHT)).is_ok());
    let base = "[entity.player]\nx='u8'\n";
    for text in [
        "[entity.ship]\nx='u8'\n".to_owned(),
        "[entity.player]\n".into(),
        format!("{base}unknown='text'"),
        format!("{base}id='u32'"),
        format!("{base}__proto__='u32'"),
        format!("{base}[world]\ntick_rate=0"),
        format!("{base}[world]\npersistent=['player']"),
        format!("{base}[world]\npersistent=['absent']"),
        format!("{base}[commands.move]"),
        format!(
            "{base}{}",
            (0..32).map(|i| format!("n{i}='u8'\n")).collect::<String>()
        ),
    ] {
        assert!(
            Schema::parse(&text, &mut Settings::default()).is_err(),
            "{text}"
        );
    }
    Ok(())
}

#[test]
fn b101_input_and_sparse_delta() -> Result<()> {
    let (settings, program) = prepare(FLIGHT)?;
    let schema = &program.schema;
    let code = |name: &str| index(&schema.commands, name).unwrap();
    let input = |data: Vec<u8>| schema.command(Message::Binary(data.into()));
    let fly = vec![code("fly"), 17, 0, 9, 1, 255, 255];
    assert_eq!(input(fly.clone()).unwrap().len(), 7);
    let bad_float = [
        vec![code("signal"), 0, 0],
        f32::NAN.to_le_bytes().to_vec(),
        vec![0; 5],
    ]
    .concat();
    for invalid in [
        vec![],
        vec![255],
        fly[..5].to_vec(),
        [fly.clone(), vec![1]].concat(),
        vec![code("toggle"), 2],
        vec![code("reset"), 0],
        bad_float,
    ] {
        assert!(input(invalid).is_none());
    }
    assert!(schema.command(Message::Text("{}".into())).is_none());
    let script = program.script(&settings, vec![])?;
    script.join(42)?;
    let mut s = script.lua.app_data_mut::<State>().unwrap();
    let welcome = binary(wire::frame(&s, Some(42)).unwrap());
    assert_eq!(&welcome[..9], &[1, 42, 0, 0, 0, 1, schema.player, 1, 0]);
    s.sent();
    assert!(wire::frame(&s, None).is_none());
    drop(s);
    script.command(42, &fly)?;
    let mut s = script.lua.app_data_mut::<State>().unwrap();
    assert_eq!(field(&s, 42, "y"), Value::Int(265));
    assert_eq!(field(&s, 42, "z"), Value::Int(65535));
    let packet = binary(wire::frame(&s, None).unwrap());
    assert_eq!(
        &packet[..],
        &[
            2,
            1,
            schema.player,
            1,
            0,
            42,
            0,
            0,
            0,
            0b11100,
            17,
            0,
            9,
            1,
            255,
            255
        ]
    );
    s.sent();
    drop(s);
    script.command(42, &fly)?;
    assert!(wire::frame(&script.lua.app_data_ref::<State>().unwrap(), None).is_none());
    script.command(42, &[code("toggle"), 1])?;
    let s = script.lua.app_data_ref::<State>().unwrap();
    assert_eq!(
        &binary(wire::frame(&s, None).unwrap())[..],
        &[2, 1, schema.player, 1, 0, 42, 0, 0, 0, 2, 1]
    );
    Ok(())
}

#[test]
fn b101_game_rules_and_motion() -> Result<()> {
    let (settings, program) = prepare("themes/courtyard")?;
    let attack = index(&program.schema.commands, "attack").unwrap();
    let movement = index(&program.schema.commands, "move").unwrap();
    let script = program.script(&settings, vec![])?;
    script.join(1)?;
    script.join(2)?;
    script.lua.app_data_mut::<State>().unwrap().sent();
    script.command(2, &[attack, 1, 0, 0, 0])?;
    script.command(2, &[attack, 1, 0, 0, 0])?;
    let mut s = script.lua.app_data_mut::<State>().unwrap();
    assert_eq!(field(&s, 1, "hp"), Value::Int(75));
    assert_eq!(s.events.len(), 1);
    assert_eq!(
        serde_json::to_value(s.snapshot().unwrap().as_ref())?
            .as_array()
            .unwrap()
            .len(),
        1
    );
    s.sent();
    drop(s);
    let goal = [movement, 255, 255, 24, 1];
    script.command(1, &goal)?;
    script.tick(0.1)?;
    let mut s = script.lua.app_data_mut::<State>().unwrap();
    assert_eq!(field(&s, 1, "x"), Value::Int(524));
    assert_eq!(field(&s, 1, "goalX"), Value::Int(1000));
    assert!(wire::frame(&s, None).is_some());
    s.sent();
    drop(s);
    for tick in 2..=21 {
        script.tick(0.1)?;
        let mut s = script.lua.app_data_mut::<State>().unwrap();
        assert_eq!(wire::frame(&s, None).is_some(), tick >= 20);
        s.sent();
    }
    assert_eq!(
        field(&script.lua.app_data_ref::<State>().unwrap(), 1, "x"),
        Value::Int(1000)
    );
    script.command(1, &[attack, 2, 0, 0, 0])?;
    assert!(
        script
            .lua
            .app_data_ref::<State>()
            .unwrap()
            .events
            .is_empty()
    );
    Ok(())
}

// B107. Commands and events have a fixed prefix followed by one UTF-8 tail.
#[test]
fn b107_bounded_text_layout() -> Result<()> {
    let base = "[entity.player]\nx='u8'\n";
    for invalid in [
        "message='text'",
        "[command.say]\na='text'\nb='text'",
        "[event.reply]\na='text'\nb='text'",
        "[event.reply]\nkind='text'",
        "[command.say]\nmessage='string'",
    ] {
        assert!(Schema::parse(&format!("{base}{invalid}"), &mut Settings::default()).is_err());
    }
    let schema = Arc::new(Schema::parse(
        &format!("{base}[command.say]\nbody='text'\nflag='bool'\n[event.reply]\nbody='text'"),
        &mut Settings::default(),
    )?);
    let parse = |body: Vec<u8>| schema.command(Message::Binary(body.into()));
    let input = |s: &str| {
        let mut bytes = vec![0, 1, s.len() as u8];
        bytes.extend_from_slice(s.as_bytes());
        bytes
    };
    for s in [
        "",
        "  ",
        "\u{3000}",
        "\r",
        "a\nb",
        "a\0b",
        "a\u{85}b",
        &"한".repeat(81),
    ] {
        assert!(parse(input(s)).is_none());
    }
    for bytes in [
        vec![0],
        vec![0, 1],
        vec![0, 1, 1],
        vec![0, 1, 0, 65],
        vec![0, 1, 1, 65, 66],
        vec![0, 2, 1, 65],
        vec![0, 1, 1, 0xff],
        vec![0, 1, 2, 0xed, 0x95],
    ] {
        assert!(parse(bytes).is_none());
    }
    let value = "한".repeat(80);
    let bytes = parse(input(&value)).unwrap();
    assert_eq!(bytes.len(), 243);
    let source = r#"
        return {
            join=function(id) end,
            command=function(id,name,args)
                if args.flag then world.emit("reply",{body=args.body}) end
            end
        }
    "#;
    let script = Script::load(source, &[], State::load(schema.clone(), 2, vec![])?, 20)?;
    script.join(9)?;
    script.command(9, &bytes)?;
    let mut event = vec![0, 240];
    event.extend_from_slice(value.as_bytes());
    assert_eq!(script.lua.app_data_ref::<State>().unwrap().events, [event]);
    for bad in ["{}", "{body=42}", "{body=' '}", "{body='ok',extra=1}"] {
        let broken = Script::load(
            &source.replace("{body=args.body}", bad),
            &[],
            State::load(schema.clone(), 2, vec![])?,
            20,
        )?;
        broken.join(9)?;
        assert!(broken.command(9, &bytes).is_err());
        assert!(
            broken
                .lua
                .app_data_ref::<State>()
                .unwrap()
                .events
                .is_empty()
        );
    }
    Ok(())
}

fn sidewalk() -> Result<(Settings, Program)> {
    let mut settings = Settings {
        enabled: true,
        allow_scripts: true,
        max_entities: 612,
        tick_rate: 20,
        ..Settings::default()
    };
    let program = Program::load(Path::new("themes/sidewalk"), &mut settings)?;
    Ok((settings, program))
}

// B106, B132. Start at running pace. Redirect a runner, briefly release the keys, reach a short waypoint,
// and then take a full break. No motion or extra packets during the break.
#[test]
fn b106_sidewalk_momentum() -> Result<()> {
    let (settings, program) = sidewalk()?;
    let script = program.script(&settings, vec![])?;
    let walk = index(&program.schema.commands, "walk").unwrap();
    let go = index(&program.schema.commands, "go").unwrap();
    let velocity = || field(&script.lua.app_data_ref::<State>().unwrap(), 1, "vx");
    let step = |ms: u64| {
        let mut state = script.lua.app_data_mut::<State>().unwrap();
        state.clock -= std::time::Duration::from_millis(ms);
        state.sent();
        drop(state);
        script.tick(0.05)
    };
    script.join(1)?;
    script.command(1, &[walk, 1, 0])?;
    step(50)?;
    assert_eq!(velocity(), Value::Int(325));
    for _ in 0..10 {
        step(50)?;
    }
    assert_eq!(velocity(), Value::Int(325));
    script.command(1, &[walk, 0, 0])?;
    step(50)?;
    assert_eq!(velocity(), Value::Int(0));
    step(100)?;
    assert!(
        script
            .lua
            .app_data_ref::<State>()
            .unwrap()
            .reports
            .is_empty()
    );
    script.command(1, &[walk, 255, 0])?;
    step(50)?;
    assert_eq!(velocity(), Value::Int(-325));

    // A nearby point is reached at running pace without overshooting.
    let mut target = vec![go];
    target.extend_from_slice(&35_i16.to_le_bytes());
    target.extend_from_slice(&(-35_i16).to_le_bytes());
    script.command(1, &target)?;
    step(50)?;
    assert_eq!(velocity(), Value::Int(-325));
    for _ in 0..10 {
        step(50)?;
    }
    assert_eq!(velocity(), Value::Int(0));
    assert_eq!(
        field(&script.lua.app_data_ref::<State>().unwrap(), 1, "x"),
        Value::Int(35)
    );
    script.command(1, &[walk, 1, 0])?;
    step(50)?;
    assert_eq!(velocity(), Value::Int(325));
    script.command(1, &[walk, 0, 0])?;
    step(50)?;
    step(500)?;
    assert!(
        script
            .lua
            .app_data_ref::<State>()
            .unwrap()
            .reports
            .is_empty()
    );
    script.command(1, &[walk, 1, 0])?;
    step(50)?;
    assert_eq!(velocity(), Value::Int(325));
    Ok(())
}

// B107. The connection is the speaker. Sending does not change a saved entity.
#[test]
fn b107_sidewalk_chat() -> Result<()> {
    let (settings, program) = sidewalk()?;
    let script = program.script(&settings, vec![])?;
    let say = index(&program.schema.commands, "say").unwrap();
    let chat = index(&program.schema.events, "chat").unwrap();
    let denied = index(&program.schema.events, "denied").unwrap();
    let words = "눈 오는 한빛동 ☃";
    let mut bytes = vec![say, words.len() as u8];
    bytes.extend_from_slice(words.as_bytes());
    let bytes = program
        .schema
        .command(Message::Binary(bytes.into()))
        .unwrap();
    script.join(9)?;
    script.lua.app_data_mut::<State>().unwrap().sent();
    script.command(9, &bytes)?;
    {
        let state = script.lua.app_data_ref::<State>().unwrap();
        assert!(state.reports.is_empty());
        let mut expected = vec![2, 0, 0, 0, 1, 0, chat, 9, 0, 0, 0];
        expected.extend_from_slice(&bytes[1..]);
        assert_eq!(&binary(wire::frame(&state, None).unwrap())[..], &expected);
        assert!(
            !binary(wire::frame(&state, Some(10)).unwrap())
                .windows(words.len())
                .any(|w| w == words.as_bytes())
        );
    }
    script.lua.app_data_mut::<State>().unwrap().sent();
    for _ in 0..6 {
        script.command(9, &bytes)?;
    }
    {
        let mut state = script.lua.app_data_mut::<State>().unwrap();
        assert_eq!(state.events, [vec![denied, 9, 0, 0, 0, 4]]);
        state.sent();
        assert!(wire::frame(&state, None).is_none());
        assert!(state.snapshot().is_none());
        state.clock -= std::time::Duration::from_secs(2);
    }
    script.command(9, &bytes)?;
    assert_eq!(
        script.lua.app_data_ref::<State>().unwrap().events[0][0],
        chat
    );
    Ok(())
}

// B109, B110. A late welcome updates the clock without broadcasting it. The
// next front produces exactly one shared delta, even after a long pause.
#[test]
fn b109_b110_sidewalk_sky() -> Result<()> {
    let (settings, program) = sidewalk()?;
    let script = program.script(&settings, vec![])?;
    let sky = index(&program.schema.entities, "sky").unwrap();
    let id = {
        let state = script.lua.app_data_ref::<State>().unwrap();
        // B111, B112, B115. Keep the pre-existing town and sky intact.
        let extra = ["supply", "infected", "relay"].map(|name| {
            state
                .ids(index(&program.schema.entities, name).unwrap())
                .len()
        });
        assert_eq!(extra, [57, 29, 1]);
        assert_eq!(state.rows.len() - extra.iter().sum::<usize>(), 406);
        *state.rows.iter().find(|(_, v)| v.kind == sky).unwrap().0
    };
    script.join(1)?;
    {
        let mut state = script.lua.app_data_mut::<State>().unwrap();
        state.sent();
        state.clock -= std::time::Duration::from_secs(40);
    }
    script.join(2)?;
    {
        let mut state = script.lua.app_data_mut::<State>().unwrap();
        assert_eq!(state.reports, [2]);
        assert_eq!(field(&state, id, "rate"), Value::Int(60));
        assert_eq!(field(&state, id, "weather"), Value::Int(1));
        assert!(matches!(
            field(&state, id, "seconds"),
            Value::Int(34800..=34920)
        ));
        assert!(matches!(
            field(&state, id, "age"),
            Value::Int(40000..=42000)
        ));
        state.sent();
    }
    for (delay, kind, power, previous) in [
        (100, 2, 65, 1),
        (60, 3, 28, 2),
        (40, 3, 60, 3),
        (70, 4, 94, 3),
        (160, 5, 81, 2),
        (260, 1, 88, 1),
    ] {
        script.lua.app_data_mut::<State>().unwrap().clock -= std::time::Duration::from_secs(delay);
        script.tick(0.05)?;
        {
            let mut state = script.lua.app_data_mut::<State>().unwrap();
            assert_eq!(state.reports, [id]);
            assert_eq!(field(&state, id, "weather"), Value::Int(kind));
            assert_eq!(field(&state, id, "power"), Value::Int(power));
            assert_eq!(field(&state, id, "previous"), Value::Int(previous));
            // B133. Two more bytes for the shared centisecond phase.
            assert!(binary(wire::frame(&state, None).unwrap()).len() <= 25);
            state.sent();
            assert!(state.snapshot().is_none());
        }
        script.tick(0.05)?;
        assert!(wire::frame(&script.lua.app_data_ref::<State>().unwrap(), None).is_none());
    }
    Ok(())
}

// B101, B102. A parked browser keeps the room ticking even without commands.
#[test]
fn b101_sidewalk_idle_rejoin() -> Result<()> {
    let (settings, program) = sidewalk()?;
    let script = program.script(&settings, vec![])?;
    let rate = settings.tick_rate;
    let dt = 1.0 / f64::from(rate);
    script.join(1)?;
    script.lua.app_data_mut::<State>().unwrap().sent();
    let sky_kind = index(&program.schema.entities, "sky").unwrap();
    let sky = script.lua.app_data_ref::<State>().unwrap().ids(sky_kind);
    assert_eq!(sky.len(), 1);
    let baseline = script.lua.used_memory();
    let mut peak = baseline;
    let mut forecasts = 0;
    let step = std::time::Duration::from_secs_f64(dt);
    for tick in 1..=rate * 3 * 3600 {
        // B116, B130. Tick count alone never advances world.time().
        // Exercise dormant AI and timed cleanup across real weather changes.
        script.lua.app_data_mut::<State>().unwrap().clock -= step;
        if let Err(e) = script.tick(dt) {
            panic!(
                "idle tick {tick}, heap {baseline} -> {} bytes: {e}",
                script.lua.used_memory()
            );
        }
        let mut state = script.lua.app_data_mut::<State>().unwrap();
        assert!(state.events.is_empty() && state.removed.is_empty());
        if !state.reports.is_empty() {
            assert_eq!(state.reports, sky);
            forecasts += 1;
            state.sent();
        }
        if tick % (rate * 60) == 0 {
            peak = peak.max(script.lua.used_memory());
        }
    }
    assert!(forecasts >= 100);
    eprintln!(
        "idle Lua bytes: initial {baseline}, peak {peak}, end {}, weather updates {forecasts}",
        script.lua.used_memory()
    );
    assert!(peak <= baseline + 64 * 1024);
    assert!(wire::frame(&script.lua.app_data_ref::<State>().unwrap(), None).is_none());
    script.join(2)?;
    let walk = index(&program.schema.commands, "walk").unwrap();
    script.command(2, &[walk, 1, 0])?;
    let x = || field(&script.lua.app_data_ref::<State>().unwrap(), 2, "x");
    let start = x();
    script.tick(dt)?;
    assert_ne!(x(), start);
    script.leave(2)?;
    script.leave(1)?;
    Ok(())
}

#[test]
fn b101_script_limits_and_atomic_changes() -> Result<()> {
    let (settings, mut program) = prepare(FLIGHT)?;
    for invalid in [
        "while true do end",
        "return os.time()",
        "return {join=function(id) end}",
        "return {join=function(id) world.set(id,{z=-1}) end, command=function() end}",
        "return {join=function(id) world.spawn('player',{}) end, command=function() end}",
        "return {join=function(id) world.remove(id) end, command=function() end}",
        "return {join=function(id) world.set(id,{ready=1}) end, command=function() end}",
    ] {
        program.source = invalid.into();
        assert!(program.check(&settings).is_err(), "{invalid}");
    }
    program.source = r#"
        return {
            join=function(id) world.set(id,{energy=1}) end,
            command=function(id,name,args)
                world.set(id,{energy=2})
                world.emit("light",{by=id,level=1})
                world.spawn("beacon",{power=1,heading=0,offset=0,altitude=1})
                if name == "toggle" then
                    world.set(id,{energy=256})
                else
                    while true do end
                end
            end
        }
    "#
    .into();
    let script = program.script(&settings, vec![])?;
    script.join(1)?;
    script.lua.app_data_mut::<State>().unwrap().sent();
    for input in [
        vec![index(&program.schema.commands, "toggle").unwrap(), 1],
        vec![index(&program.schema.commands, "reset").unwrap()],
    ] {
        assert!(script.command(1, &input).is_err());
        let mut s = script.lua.app_data_mut::<State>().unwrap();
        assert_eq!(field(&s, 1, "energy"), Value::Int(1));
        assert_eq!(s.rows.len(), 1);
        assert!(s.events.is_empty() && s.snapshot().is_none() && wire::frame(&s, None).is_none());
    }
    Ok(())
}

#[test]
fn b101_stored_marks_and_expiry() -> Result<()> {
    let (_, program) = prepare("themes/courtyard")?;
    let flower = json!({"id": uuid::Uuid::new_v4(),"kind":"flower","x":10,"y":20,"expires":null});
    let mut splash = flower.clone();
    splash["kind"] = json!("splash");
    splash["id"] = json!(uuid::Uuid::new_v4());
    splash["expires"] = json!(now() + 60);
    let mut s = State::load(
        program.schema.clone(),
        2,
        serde_json::from_value(json!([flower, splash]))?,
    )?;
    assert!(s.snapshot().is_none());
    s.expire(now() + 100);
    assert_eq!(s.rows.len(), 1);
    assert_eq!(s.removed.len(), 1);
    assert_eq!(
        serde_json::to_value(s.snapshot().unwrap().as_ref())?,
        json!([flower])
    );
    assert!(s.snapshot().is_none());
    let mut broken = flower.clone();
    broken["x"] = json!(65536);
    assert!(
        State::load(
            program.schema.clone(),
            2,
            serde_json::from_value(json!([broken]))?
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn b101_backpressure_is_per_peer() -> Result<()> {
    let (settings, program) = prepare(FLIGHT)?;
    let mut room = Room {
        script: program.script(&settings, vec![])?,
        peers: BTreeMap::new(),
        last_error: None,
    };
    let connect = |room: &mut Room, id| {
        let (tx, incoming) = mpsc::channel(8);
        let (outgoing, rx) = mpsc::channel(2);
        room.join(
            id,
            Join {
                incoming,
                outgoing,
                compact: true,
            },
        );
        (tx, rx)
    };
    let (slow, _backlog) = connect(&mut room, 1);
    let (_observer, mut rx) = connect(&mut room, 2);
    assert!(matches!(rx.try_recv()?, Message::Text(_)));
    assert_eq!(binary(rx.try_recv()?)[0], 1);
    room.advance(settings.tick_rate);
    assert_eq!(binary(rx.try_recv()?)[0], 2);
    assert!(slow.is_closed());
    room.advance(settings.tick_rate);
    assert_eq!(&binary(rx.try_recv()?)[..], &[2, 0, 1, 0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(room.players(), 1);
    room.advance(settings.tick_rate);
    assert!(rx.is_empty());
    Ok(())
}

#[test]
fn b101_full_room_scan_and_high_mask_bit() -> Result<()> {
    // 32 fields is the largest supported record. The final bit must remain
    // usable even when all 2,000 entities and 256 players are present.
    let mut settings = Settings {
        max_players: 256,
        max_entities: 2000,
        ..Default::default()
    };
    let fields = (0..32)
        .map(|i| format!("n{i:02}='u16'\n"))
        .collect::<String>();
    let def = format!("[entity.block]\nx='u8'\n[entity.player]\n{fields}[command.count]\n");
    let schema = Arc::new(Schema::parse(&def, &mut settings)?);
    let statement = r#"
        return {
            join=function(id) end,
            command=function(id)
                local blocks = world.ids("block")
                world.set(id, {n31=#blocks})
            end
        }
    "#;
    let script = Script::load(
        statement,
        &[],
        State::load(schema.clone(), 2000, vec![])?,
        10,
    )?;
    for id in 1..=256 {
        script.join(id)?;
    }
    let mut s = script.lua.app_data_mut::<State>().unwrap();
    for _ in 0..2000 {
        s.spawn(state::Row::new(0, &schema.entities[0], 0)).unwrap();
    }
    s.finish(true);
    assert_eq!(s.rows.len(), 2256);
    s.sent();
    drop(s);
    script.command(1, &[0])?;
    let mut s = script.lua.app_data_mut::<State>().unwrap();
    assert_eq!(field(&s, 1, "n31"), Value::Int(2000));
    assert_eq!(s.reports, vec![1]);
    let packet = binary(wire::frame(&s, None).unwrap());
    assert_eq!(&packet[9..], &[0, 0, 0, 128, 208, 7]);
    s.sent();
    assert!(wire::frame(&s, None).is_none());
    Ok(())
}

// B101, B123, B125. Compile only explicitly declared game rules. The
// compiled files cannot introduce public data or a new runtime sandbox.
#[test]
fn b101_scoped_rule_modules() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let base = folder.path();
    std::fs::create_dir(base.join("server"))?;
    let manifest = base.join("world.toml");
    let prepare = |names: &str| -> Result<_> {
        std::fs::write(
            &manifest,
            format!("[world]\nmodules = [{names}]\n[entity.player]\nhp = 'u8'\n"),
        )?;
        let mut settings = Settings::default();
        let program = Program::load(base, &mut settings)?;
        program.check(&settings)?;
        Ok((settings, program))
    };
    std::fs::write(
        base.join("server/world.lua"),
        "return {join=modules.wounds(78)}",
    )?;
    let module = base.join("server/wounds.lua");
    assert!(prepare("'wounds'").is_err());
    std::fs::write(
        &module,
        "local health=... return function(id) world.set(id,{hp=health}) end",
    )?;
    let (settings, program) = prepare("'wounds'")?;
    let Message::Text(d) = &program.schema.descriptor else {
        panic!()
    };
    assert!(!d.contains("wounds") && !d.contains("modules"));
    for names in [
        "'../wounds'",
        "'WOUNDS'",
        "'wounds', 'wounds'",
        "'world'",
        "'a','b','c','d','e'",
    ] {
        assert!(prepare(names).is_err());
    }
    for invalid in [
        "return require('os')",
        "return function() io.read() end",
        "while true do end",
        "bad lua ???",
    ] {
        std::fs::write(&module, invalid)?;
        assert!(prepare("'wounds'").is_err());
    }
    std::fs::write(&module, " ".repeat(65537))?;
    assert!(prepare("'wounds'").is_err());
    // Each file is legal. The combined cap counts the main chunk too.
    let stub = "local hp=... return function(id) world.set(id,{hp=hp}) end";
    std::fs::write(&module, stub.to_owned() + &" ".repeat(65536 - stub.len()))?;
    let companion = base.join("server/breach.lua");
    let available = 65536 - program.source.len();
    std::fs::write(&companion, " ".repeat(available))?;
    prepare("'wounds','breach'")?;
    std::fs::write(&companion, " ".repeat(available + 1))?;
    assert!(prepare("'wounds','breach'").is_err());

    // Reloading a room reuses the validated source, never a changed file.
    let script = program.script(&settings, vec![])?;
    script.join(27)?;
    assert_eq!(
        field(&script.lua.app_data_ref::<State>().unwrap(), 27, "hp"),
        Value::Int(78)
    );
    Ok(())
}
