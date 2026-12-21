use super::super::persistence::Writer;
use super::*;
use crate::storage::Store;
use axum::extract::ws::Message;
use tokio::sync::mpsc;

fn connect(
    room: &mut Room,
    id: u32,
    compact: bool,
) -> (mpsc::Sender<Input>, mpsc::Receiver<Message>) {
    let (tx, incoming) = mpsc::channel(8);
    let (outgoing, rx) = mpsc::channel(16);
    room.join(
        id,
        Join {
            compact,
            incoming,
            outgoing,
        },
    );
    (tx, rx)
}

// B97. Drive the simulation without wall-clock sleeps.
#[test]
fn b97_room_state() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("blog.sqlite3");
    let articles = Store::open(Some(&path), None).unwrap();
    let store = Database::open(&path, &articles).unwrap();
    let settings = Settings {
        max_entities: 1,
        ..Default::default()
    };
    let mut room = Room::load(&store, "theme", "a", 1).unwrap();
    let mut sessions = vec![connect(&mut room, 1, false), connect(&mut room, 2, false)];
    for _ in 0..2 {
        sessions[0].0.try_send(Input::Attack { target: 2 }).unwrap();
    }
    room.tick(&settings, None);
    assert_eq!(room.people[&2].avatar.hp, 75);
    assert_eq!(room.objects.len(), 1);
    let attack = room.objects[0].id;
    room.act(1, Input::Attack { target: 1 }, None, 1);
    assert_eq!(room.objects[0].id, attack);
    room.people.get_mut(&2).unwrap().avatar.x = 0;
    room.act(1, Input::Attack { target: 2 }, None, 1);
    assert_eq!(room.people[&2].avatar.hp, 75);
    room.act(1, Input::Place {}, None, 1);
    assert_eq!(room.objects.len(), 1);
    assert_ne!(room.objects[0].id, attack);
    let writer = Writer::start(store, "theme".into()).unwrap();
    writer.submit(BTreeMap::from([("a".into(), room.objects.clone())]));
    drop(writer);
    let store = Database::open(&path, &articles).unwrap();
    assert!(
        Room::load(&store, "other", "a", 1)
            .unwrap()
            .objects
            .is_empty()
    );
    assert!(
        Room::load(&store, "theme", "b", 1)
            .unwrap()
            .objects
            .is_empty()
    );
    assert_eq!(
        Room::load(&store, "theme", "a", 1).unwrap().objects.len(),
        1
    );
    Arc::make_mut(&mut room.objects)[0].expires = Some(0);
    room.checked_at = 0;
    room.tick(&settings, None);
    assert!(room.objects.is_empty());
    room.people.get_mut(&2).unwrap().avatar.x = 510;
    for _ in 0..3 {
        room.act(1, Input::Attack { target: 2 }, None, 1);
    }
    assert_eq!(room.people[&2].avatar.hp, 0);
    room.people.get_mut(&2).unwrap().cooldown = Instant::now();
    room.tick(&settings, None);
    assert_eq!(room.people[&2].avatar.hp, 100);
    sessions.pop();
    room.tick(&settings, None);
    assert_eq!(room.people.len(), 1);
    assert!(serde_json::from_str::<Input>(r#"{"type":"place","path":"/blog/hidden/"}"#).is_err());
}

// B100. Compare compact updates to the legacy stream in the same room.
#[test]
fn b100_motion() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("blog.sqlite3");
    let articles = Store::open(Some(&path), None).unwrap();
    let store = Database::open(&path, &articles).unwrap();
    let settings = Settings::default();
    let mut room = Room::load(&store, "theme", "a", 256).unwrap();
    let (_legacy, mut text) = connect(&mut room, 1, false);
    let (tx, mut compact) = connect(&mut room, 2, true);
    assert!(matches!(text.try_recv().unwrap(), Message::Text(_)));
    let Message::Binary(welcome) = compact.try_recv().unwrap() else {
        panic!()
    };
    assert_eq!(&welcome[..7], &[1, 2, 0, 0, 0, 2, 0]);
    room.tick(&settings, None);
    text.try_recv().unwrap();
    compact.try_recv().unwrap();

    // x=575, 24 units/tick. One start, a correction after 2 seconds, then arrival.
    for tick in 1..=24 {
        tx.try_send(Input::binary(&[1, 0, 0, 24, 1]).unwrap())
            .unwrap();
        room.tick(&settings, None);
        let Message::Text(raw) = text.try_recv().unwrap() else {
            panic!()
        };
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let x = 575u16.saturating_sub(tick * 24);
        assert_eq!(json["players"][0]["x"], x);
        if [1, 21, 24].contains(&tick) {
            let Message::Binary(frame) = compact.try_recv().unwrap() else {
                panic!()
            };
            assert_eq!(frame.len(), 16);
            assert_eq!(&frame[..7], &[2, 1, 0, 2, 0, 0, 0]);
            assert_eq!(&frame[7..9], &x.to_le_bytes());
            assert_eq!(&frame[9..], &[24, 1, 100, 0, 0, 24, 1]);
        } else {
            assert!(matches!(
                compact.try_recv(),
                Err(mpsc::error::TryRecvError::Empty)
            ));
        }
    }
    room.tick(&settings, None);
    assert!(text.try_recv().is_err() && compact.try_recv().is_err());
    assert!(!room.dirty);

    // A stop at the current position must cancel the outstanding goal.
    tx.try_send(Input::Move { x: 2000, y: 280 }).unwrap();
    room.tick(&settings, None);
    assert_eq!(room.people[&2].goal, (1000, 280));
    compact.try_recv().unwrap();
    tx.try_send(Input::Move { x: 24, y: 280 }).unwrap();
    room.tick(&settings, None);
    let Message::Binary(frame) = compact.try_recv().unwrap() else {
        panic!()
    };
    assert_eq!(&frame[12..], &[24, 0, 24, 1]);

    for invalid in [
        &[][..],
        &[1, 0],
        &[2, 0, 0, 0],
        &[3, 1],
        &[4],
        &[1, 0, 0, 0, 0, 0],
    ] {
        assert!(Input::binary(invalid).is_none());
    }
    assert!(matches!(
        Input::binary(&[2, 4, 3, 2, 1]),
        Some(Input::Attack { target: 0x01020304 })
    ));
    assert!(matches!(Input::binary(&[3]), Some(Input::Place {})));
}

// B100. Import once, hold the World writer lock and keep article writes independent.
#[test]
fn b100_storage() -> Result<()> {
    use rusqlite::Connection;
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("blog.sqlite3");
    let sidecar = path.with_added_extension("world.sqlite3");
    let articles = Store::open(Some(&path), None)?;
    assert!(!sidecar.exists());
    let old = Connection::open(&path)?;
    old.execute_batch("CREATE TABLE world_state(theme TEXT, room TEXT, objects TEXT)")?;
    let obj = Object {
        id: Uuid::new_v4(),
        kind: "flower".into(),
        x: 1,
        y: 2,
        expires: None,
    };
    let original = serde_json::to_string(&[&obj])?;
    old.execute("INSERT INTO world_state VALUES('t','a',?1)", [&original])?;
    let db = Database::open(&path, &articles)?;
    assert_eq!(
        db.load::<VecDeque<Object>>("t", "a")?.front().map(|o| o.id),
        Some(obj.id)
    );
    let lock = Connection::open(&sidecar)?;
    lock.execute_batch("BEGIN IMMEDIATE")?;
    let writer = Writer::start(db, "t".into())?;
    for x in 2..=500 {
        let state = Arc::new(VecDeque::from([Object { x, ..obj.clone() }]));
        writer.submit(BTreeMap::from([("a".into(), state)]));
    }
    // The separate database lock cannot block visit logging.
    articles.record("127.0.0.1".parse()?, None)?;
    let views: i64 = old.query_row("SELECT sum(views) FROM region_views", [], |row| row.get(0))?;
    assert_eq!(views, 1);
    lock.execute_batch("ROLLBACK")?;
    drop(writer);
    let fresh = Database::open(&path, &articles)?;
    assert_eq!(
        fresh
            .load::<VecDeque<Object>>("t", "a")?
            .front()
            .map(|o| o.x),
        Some(500)
    );
    let unchanged: String =
        old.query_row("SELECT objects FROM world_state", [], |row| row.get(0))?;
    assert_eq!(unchanged, original);
    Ok(())
}

// B100. Backpressure on one socket must not stall a room or accumulate old frames.
#[test]
fn b100_slow_receiver() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("blog.sqlite3");
    let articles = Store::open(Some(&path), None)?;
    let store = Database::open(&path, &articles)?;
    let settings = Settings::default();
    let mut room = Room::load(&store, "t", "garden", 1)?;
    let (slow, backlog) = connect(&mut room, 1, true);
    let (tx, mut observing) = connect(&mut room, 2, false);
    observing.try_recv()?;
    let mut departed = false;
    for i in 0..20 {
        tx.try_send(Input::Move { x: 570 + i, y: 280 })?;
        room.tick(&settings, None);
        let Message::Text(raw) = observing.try_recv()? else {
            panic!()
        };
        let delta: serde_json::Value = serde_json::from_str(&raw)?;
        assert!(
            delta["players"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["id"] == 2 && a["x"] == 570 + i)
        );
        departed |= delta["left"][0] == 1;
    }
    assert_eq!(backlog.len(), 16);
    assert!(slow.is_closed() && departed);
    assert_eq!(room.people.len(), 1);
    Ok(())
}
