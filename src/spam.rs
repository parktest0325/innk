//! [B36 댓글과 방명록 도배 제한](../docs/features.md#b36)
use std::{
    collections::{HashMap, VecDeque},
    hash::{BuildHasher, RandomState},
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_secs(60);
const LIMIT: usize = 12;

#[derive(Default)]
pub struct Limiter {
    key: RandomState,
    window: Mutex<Window>,
}

// 요청마다 전체 접속자 목록을 훑지 않고 만료된 항목만 시간순으로 꺼낸다.
#[derive(Default)]
struct Window {
    counts: HashMap<u64, usize>,
    events: VecDeque<(Instant, u64)>,
}

impl Limiter {
    pub fn allow(&self, ip: IpAddr) -> bool {
        let key = self.key.hash_one(ip.to_canonical());
        self.window.lock().unwrap().admit(key, Instant::now())
    }
}

impl Window {
    fn admit(&mut self, key: u64, now: Instant) -> bool {
        while self
            .events
            .front()
            .is_some_and(|(t, _)| now.duration_since(*t) >= WINDOW)
        {
            let (_, old) = self.events.pop_front().unwrap();
            let count = self.counts.get_mut(&old).unwrap();
            *count -= 1;
            if *count == 0 {
                self.counts.remove(&old);
            }
        }
        let count = self.counts.entry(key).or_default();
        if *count >= LIMIT {
            return false;
        }
        self.events.push_back((now, key));
        *count += 1;
        true
    }
}

// B36
#[test]
fn spam_window() {
    let mut window = Window::default();
    let start = Instant::now();
    for _ in 0..LIMIT {
        assert!(window.admit(1, start));
    }
    assert!(!window.admit(1, start + Duration::from_secs(59)));
    assert!(window.admit(2, start + Duration::from_secs(59)));
    assert!(window.admit(1, start + WINDOW));
    assert_eq!(window.events.len(), 2);
}
