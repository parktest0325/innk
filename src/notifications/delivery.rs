//! B151. Providers share the queue and rate-limit policy, not their request formats.
use super::{
    Channel, Credentials, Target,
    template::{Fields, Read, parse_json},
};
use anyhow::{Result, ensure};
use reqwest::{
    Client,
    dns::{Addrs, Name, Resolve, Resolving},
    header::HeaderValue,
};
use serde_json::Value;
use std::{net::IpAddr, sync::Arc, time::Duration};
use tokio::sync::mpsc;
use url::{Host, Url};

// Do not resolve once for validation and then resolve again for the actual connection.
// Limit IPv6 to current global unicast space, excluding transition and documentation networks.
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => !matches!(
            v.octets(),
            [0 | 10 | 127 | 224..=255, ..]
                | [100, 64..=127, ..]
                | [169, 254, ..]
                | [172, 16..=31, ..]
                | [192, 0, 0 | 2, _]
                | [192, 88, 99, _]
                | [192, 168, ..]
                | [198, 18 | 19, ..]
                | [198, 51, 100, _]
                | [203, 0, 113, _]
        ),
        IpAddr::V6(v) => {
            let [a, b, ..] = v.segments();
            (0x2000..=0x3fff).contains(&a)
                && a != 0x2002
                && !(a == 0x2001 && (b <= 0x1ff || b == 0xdb8))
                && !(a == 0x3fff && b < 0x1000)
        }
    }
}

struct PublicDns;
impl Resolve for PublicDns {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addrs = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|addr| public(addr.ip()))
                .collect::<Vec<_>>();
            if addrs.is_empty() {
                return Err(std::io::Error::other("no public address").into());
            }
            Ok(Box::new(addrs.into_iter()) as Addrs)
        })
    }
}

pub(super) fn webhook_url(value: &str) -> Result<Url> {
    let error =
        "공개 HTTPS 웹훅 주소를 확인하세요. 내부 주소와 사용자 정보, #은 지원하지 않습니다.";
    ensure!(
        value.len() <= 4096
            && !value
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || c == '\\'),
        error
    );
    let url = Url::parse(value).map_err(|_| anyhow::anyhow!(error))?;
    let allowed = match url.host() {
        Some(Host::Ipv4(v)) => public(v.into()),
        Some(Host::Ipv6(v)) => public(v.into()),
        Some(Host::Domain(name)) => {
            let host = name.trim_end_matches('.');
            host.contains('.')
                && ![".localhost", ".local", ".internal", ".home.arpa"]
                    .iter()
                    .any(|s| host.ends_with(s))
        }
        _ => false,
    };
    ensure!(
        url.scheme() == "https"
            && allowed
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
            && url.port() != Some(0),
        error
    );
    Ok(url)
}

enum Provider {
    Telegram {
        chat_id: String,
    },
    Webhook {
        bearer: Option<HeaderValue>,
        body: Value,
    },
}

pub(crate) struct Sender {
    channel: Channel,
    provider: Provider,
    endpoint: Url,
    client: Client,
}

pub(super) enum Delivery {
    Sent,
    Throttled(Duration),
    Rejected(u16),
    Failed,
}

impl Sender {
    pub(super) fn build(channel: &Channel, config: &crate::Config) -> Result<Self> {
        let (endpoint, provider) = match &channel.target {
            Target::Telegram { bot_token, chat_id } => {
                let credentials = if channel.inherited() {
                    config
                        .telegram
                        .as_ref()
                        .ok_or_else(|| anyhow::anyhow!("기존 텔레그램 인증 설정을 확인하세요."))?
                        .credentials()?
                } else {
                    let pair = Credentials {
                        bot_token: bot_token.clone(),
                        chat_id: chat_id.clone(),
                    };
                    pair.validate()?;
                    pair
                };
                let endpoint = Url::parse(&format!(
                    "https://api.telegram.org/bot{}/sendMessage",
                    credentials.bot_token
                ))
                .map_err(|_| anyhow::anyhow!("텔레그램 토큰을 확인하세요."))?;
                (
                    endpoint,
                    Provider::Telegram {
                        chat_id: credentials.chat_id,
                    },
                )
            }
            Target::Webhook {
                url,
                bearer,
                use_bearer,
                body,
            } => {
                let endpoint = webhook_url(url)?;
                let auth = if *use_bearer {
                    ensure!(
                        !bearer.is_empty()
                            && bearer.len() <= 2048
                            && bearer.bytes().all(|c| c.is_ascii_graphic()),
                        "Bearer 토큰을 확인하세요."
                    );
                    let mut header = HeaderValue::from_str(&format!("Bearer {bearer}"))
                        .map_err(|_| anyhow::anyhow!("Bearer 토큰을 확인하세요."))?;
                    header.set_sensitive(true);
                    Some(header)
                } else {
                    None
                };
                (
                    endpoint,
                    Provider::Webhook {
                        bearer: auth,
                        body: parse_json(body)?,
                    },
                )
            }
        };
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(6));
        #[cfg(test)]
        let (endpoint, client) =
            if let Some(addr) = config.telegram.as_ref().and_then(|s| s.test_server) {
                assert!(addr.ip().is_loopback());
                let mut stub = Url::parse(&format!("http://{addr}")).unwrap();
                stub.set_path(endpoint.path());
                stub.set_query(endpoint.query());
                (stub, client)
            } else {
                (
                    endpoint,
                    client.https_only(true).dns_resolver(Arc::new(PublicDns)),
                )
            };
        #[cfg(not(test))]
        let client = client.https_only(true).dns_resolver(Arc::new(PublicDns));
        let sender = Self {
            channel: channel.clone(),
            provider,
            endpoint,
            client: client
                .build()
                .map_err(|_| anyhow::anyhow!("알림 전송 준비에 실패했습니다."))?,
        };
        for rule in channel.subscriptions() {
            for activity in crate::activity::Activity::ALL {
                if rule.possible(activity) {
                    sender.payload(&Fields::sample(&config.base_url, activity, Some(&rule)))?;
                }
            }
        }
        Ok(sender)
    }

    pub(super) fn payload(&self, fields: &Fields<'_>) -> Result<Value> {
        match &self.provider {
            Provider::Telegram { chat_id } => {
                let mut payload = fields.body(&self.channel, None)?;
                payload["chat_id"] = Value::String(chat_id.clone());
                Ok(payload)
            }
            Provider::Webhook { body, .. } => fields.body(&self.channel, Some(body)),
        }
    }

    pub(super) async fn deliver(&self, payload: &Value) -> Delivery {
        let mut request = self.client.post(self.endpoint.clone()).json(payload);
        if let Provider::Webhook {
            bearer: Some(token),
            ..
        } = &self.provider
        {
            request = request.header(reqwest::header::AUTHORIZATION, token.clone());
        }
        // Network errors, URLs, response bodies and request headers may all contain secrets.
        let Ok(mut response) = request.send().await else {
            return Delivery::Failed;
        };
        let status = response.status();
        let wait = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|s| s.to_str().ok()?.parse::<u64>().ok());
        if matches!(self.provider, Provider::Webhook { .. }) {
            return match status.as_u16() {
                200..=299 => Delivery::Sent,
                429 => Delivery::Throttled(Duration::from_secs(wait.unwrap_or(5).clamp(1, 3600))),
                code => Delivery::Rejected(code),
            };
        }
        let mut body = Vec::new();
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) if body.len() + chunk.len() <= 32768 => {
                    body.extend_from_slice(&chunk)
                }
                Ok(None) => break,
                _ => return Delivery::Failed,
            }
        }
        let result = serde_json::from_slice::<Value>(&body).unwrap_or_default();
        if status.is_success() && result["ok"] == true {
            Delivery::Sent
        } else if status.as_u16() == 429 || result["error_code"] == 429 {
            let secs = result["parameters"]["retry_after"]
                .as_u64()
                .or(wait)
                .unwrap_or(5)
                .clamp(1, 3600);
            Delivery::Throttled(Duration::from_secs(secs))
        } else if !status.is_success() {
            Delivery::Rejected(status.as_u16())
        } else {
            Delivery::Failed
        }
    }

    pub(super) async fn run(self, site: String, mut queue: mpsc::Receiver<Read>) {
        while let Some(read) = queue.recv().await {
            let result = self.payload(&Fields::from_read(&site, &read));
            let delivery = if let Ok(payload) = result {
                let mut delivery = self.deliver(&payload).await;
                // Only explicit rate limits are safe to retry.
                if let Delivery::Throttled(wait) = delivery {
                    tokio::time::sleep(wait).await;
                    delivery = self.deliver(&payload).await;
                }
                delivery
            } else {
                Delivery::Failed
            };
            if !matches!(delivery, Delivery::Sent) {
                eprintln!("알림 전송 실패 · 채널 {}", self.channel.id);
            }
            tokio::time::sleep(match delivery {
                Delivery::Throttled(wait) => wait,
                _ => Duration::from_secs(1),
            })
            .await;
        }
    }
}
