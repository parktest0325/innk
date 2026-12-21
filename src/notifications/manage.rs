//! B151. Owner-only edit protocol. Responses are built from a whitelist, never a Channel dump.
use super::{
    Binding, Channel, MAX_CHANNELS, Notifications, Target,
    delivery::{Delivery, Sender},
    store::{self, Document},
    template::{DEFAULT_BODY, DEFAULT_MESSAGE, Fields, IP_FIELDS, LOCATION_FIELDS},
};
use crate::activity::Activity;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    List,
    Save {
        revision: Uuid,
        channel: Channel,
    },
    Delete {
        revision: Uuid,
        id: Uuid,
    },
    Test {
        revision: Uuid,
        channel: Channel,
        event: Activity,
    },
}

fn view(channel: &Channel) -> Value {
    let target = match &channel.target {
        Target::Telegram { .. } => json!({"kind":"telegram","inherited":channel.inherited()}),
        Target::Webhook {
            body, use_bearer, ..
        } => json!({"kind":"webhook","body":body,"use_bearer":use_bearer}),
    };
    json!({"id":channel.id,"name":channel.name,"enabled":channel.enabled,"events":channel.events, "rules":channel.rules,
        "include_title":channel.include_title,"include_ip":channel.sends_ip(),
        "include_location":channel.sends_location(),"message":channel.message,"target":target})
}

fn report(doc: &Document, config: &crate::Config) -> Value {
    let site = &config.base_url;
    // B155. Explain missing regions without sending INN the server's paths.
    let location_mode = if !config.features.visits {
        "off"
    } else if config.geoip_db.is_none() {
        "local"
    } else if !config.records_visits() {
        "aggregate"
    } else {
        "detailed"
    };
    let mut samples = serde_json::Map::new();
    for activity in Activity::ALL {
        samples.insert(
            activity.key().to_owned(),
            json!(Fields::sample(site, activity, None)),
        );
    }
    samples.insert("protected_read".into(), samples["password_read"].clone());
    json!({
        "revision":doc.revision,"channels":doc.channels.iter().map(view).collect::<Vec<_>>(),
        "defaults":{"message":DEFAULT_MESSAGE,"body":DEFAULT_BODY,"limit":MAX_CHANNELS,
            "rule_limit":super::rules::MAX_RULES,"supports_ip":true,"supports_location":true,
            "location_mode":location_mode},
        "samples":samples
    })
}

fn merge(channel: &mut Channel, doc: &Document) -> Result<()> {
    channel.name = channel.name.trim().to_owned();
    // B155. A typed placeholder is the only control for these fields in older INN versions.
    // Only infer on an owner edit, never while loading an existing file.
    let inline_ip = channel.include_ip.is_none() && channel.mentions(IP_FIELDS);
    let inline_location = channel.include_location.is_none() && channel.mentions(LOCATION_FIELDS);
    if channel.id.is_nil() {
        channel.id = Uuid::new_v4();
    } else {
        let old = doc
            .channels
            .iter()
            .find(|c| c.id == channel.id)
            .context("채널이 변경되었습니다. 새로고침하세요.")?;
        ensure!(
            !inline_ip || old.sends_ip() || !old.mentions(IP_FIELDS),
            "접속 IP가 꺼져 있습니다. IP 변수를 지우거나 최신 INN에서 접속 IP 포함을 켜세요."
        );
        ensure!(
            !inline_location || old.sends_location() || !old.mentions(LOCATION_FIELDS),
            "접속 지역이 꺼져 있습니다. 지역 변수를 지우거나 최신 INN에서 접속 지역 포함을 켜세요."
        );
        match (&mut channel.target, &old.target) {
            (
                Target::Telegram { bot_token, chat_id },
                Target::Telegram {
                    bot_token: token,
                    chat_id: id,
                },
            ) => {
                if bot_token.is_empty() {
                    bot_token.clone_from(token);
                }
                if chat_id.is_empty() {
                    chat_id.clone_from(id);
                }
            }
            (
                Target::Webhook {
                    url,
                    use_bearer,
                    bearer,
                    ..
                },
                Target::Webhook {
                    url: saved,
                    bearer: old_token,
                    ..
                },
            ) => {
                if url.is_empty() {
                    url.clone_from(saved);
                }
                // Never silently forward credentials when a URL changes.
                if *use_bearer && bearer.is_empty() && url == saved {
                    bearer.clone_from(old_token);
                }
            }
            _ => bail!("전송 방식을 바꾸려면 새 채널을 추가하세요."),
        }
    }
    channel.include_ip.get_or_insert(inline_ip);
    channel.include_location.get_or_insert(inline_location);
    if let Target::Webhook {
        use_bearer: false,
        bearer,
        ..
    } = &mut channel.target
    {
        bearer.clear();
    }
    Ok(())
}

pub(crate) enum Job {
    Done(Value),
    Test(Box<Sender>, Value),
}

impl Notifications {
    pub(crate) fn receive(&self, config: &crate::Config, id: Uuid) -> Option<Result<Job>> {
        let action = crate::owner::take(config, id, "notify").ok()?;
        Some(self.apply(config, action))
    }

    fn apply(&self, config: &crate::Config, action: Action) -> Result<Job> {
        let mut doc = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let revision = match &action {
            Action::List => return Ok(Job::Done(report(&doc, config))),
            Action::Delete { revision, .. }
            | Action::Test { revision, .. }
            | Action::Save { revision, .. } => *revision,
        };
        ensure!(
            revision == doc.revision,
            "다른 창에서 설정이 바뀌었습니다. 새로고침 후 다시 시도하세요."
        );
        let mut next = doc.clone();
        let (id, add) = match action {
            Action::Test {
                mut channel, event, ..
            } => {
                merge(&mut channel, &doc)?;
                let sender = channel.prepare(config)?;
                let rules = channel.subscriptions();
                let rule = rules
                    .iter()
                    .find(|r| r.possible(event))
                    .context("테스트할 활동과 일치하는 규칙이 없습니다.")?;
                let payload =
                    sender.payload(&Fields::sample(&config.base_url, event, Some(rule)))?;
                return Ok(Job::Test(Box::new(sender), payload));
            }
            Action::Save { mut channel, .. } => {
                merge(&mut channel, &doc)?;
                let id = channel.id;
                let sender = channel.prepare(config)?;
                let binding = channel
                    .enabled
                    .then(|| Binding::start(&config.base_url, &channel, sender));
                if let Some(entry) = next.channels.iter_mut().find(|c| c.id == id) {
                    *entry = channel;
                } else {
                    ensure!(
                        next.channels.len() < MAX_CHANNELS,
                        "설정할 수 있는 채널 수를 초과했습니다."
                    );
                    next.channels.push(channel);
                }
                (id, binding)
            }
            Action::Delete { id, .. } => {
                next.channels.retain(|item| item.id != id);
                ensure!(
                    next.channels.len() < doc.channels.len(),
                    "삭제할 채널을 찾을 수 없습니다."
                );
                (id, None)
            }
            Action::List => unreachable!(),
        };
        // Build and validate before committing. Unchanged workers keep their own pending messages.
        store::save(config, &doc, &mut next)
            .context("알림 설정을 저장하지 못했습니다. 파일 권한이나 다른 변경을 확인하세요.")?;
        {
            let mut active = self.active.write().unwrap_or_else(|e| e.into_inner());
            active.retain(|binding| binding.id != id);
            if let Some(binding) = add {
                active.push(binding);
            }
            self.needs_ip.store(
                active.iter().any(|b| b.include_ip),
                std::sync::atomic::Ordering::Release,
            );
            self.enabled
                .store(!active.is_empty(), std::sync::atomic::Ordering::Release);
        }
        *doc = next;
        Ok(Job::Done(report(&doc, config)))
    }

    pub(crate) async fn finish(&self, job: Job) -> Result<Value> {
        let (sender, payload) = match job {
            Job::Done(value) => return Ok(value),
            Job::Test(sender, payload) => (sender, payload),
        };
        let _permit = self
            .testing
            .try_acquire()
            .context("다른 테스트를 전송하고 있습니다.")?;
        match sender.deliver(&payload).await {
            Delivery::Sent => Ok(json!({"sent":true})),
            Delivery::Throttled(wait) => bail!(
                "전송이 제한되었습니다. {}초 뒤에 시도하세요.",
                wait.as_secs()
            ),
            Delivery::Rejected(status) => bail!("수신처가 요청을 거절했습니다. HTTP {status}"),
            Delivery::Failed => {
                bail!("전송을 확인하지 못했습니다. 주소와 인증 정보, 네트워크를 확인하세요.")
            }
        }
    }
}
