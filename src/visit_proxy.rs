//! B145. Client addresses for statistics behind an explicitly configured proxy.
use anyhow::{Result, ensure};
use axum::http::HeaderMap;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::net::IpAddr;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    trusted_ips: Vec<IpAddr>,
    #[serde(default)]
    header: Source,
    token_sha256: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Source {
    #[default]
    XForwardedFor,
    XRealIp,
}

fn single<'a>(headers: &'a HeaderMap, name: &'static str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let first = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(first)
}

fn usable(ip: IpAddr) -> bool {
    !ip.is_unspecified() && !ip.is_multicast() && !matches!(ip, IpAddr::V4(ip) if ip.is_broadcast())
}

fn address(value: &str) -> Option<IpAddr> {
    let ip = value.trim_ascii().parse::<IpAddr>().ok()?.to_canonical();
    usable(ip).then_some(ip)
}

impl Settings {
    pub fn validate(&mut self) -> Result<()> {
        ensure!(
            (1..=32).contains(&self.trusted_ips.len()),
            "visit_proxy.trusted_ips에 프록시 IP를 1~32개 지정하세요"
        );
        for ip in &mut self.trusted_ips {
            *ip = ip.to_canonical();
            ensure!(
                usable(*ip),
                "visit_proxy.trusted_ips에 개별 IP를 지정하세요"
            );
        }
        self.trusted_ips.sort_unstable();
        self.trusted_ips.dedup();
        if let Some(digest) = &mut self.token_sha256 {
            ensure!(
                digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
                "visit_proxy.token_sha256에는 64자리 16진수 해시가 필요합니다"
            );
            digest.make_ascii_lowercase();
        }
        Ok(())
    }

    pub fn client_ip(&self, peer: IpAddr, headers: &HeaderMap, origin: &str) -> IpAddr {
        let peer = peer.to_canonical();
        if !self.trusted_ips.contains(&peer) {
            return peer;
        }
        // Host and scheme separate ordinary direct requests from the public site.
        // On a shared ingress, only a proxy-injected secret can authenticate the hop.
        let Some((scheme, host)) = origin.split_once("://") else {
            return peer;
        };
        if !single(headers, "host").is_some_and(|h| {
            h.eq_ignore_ascii_case(host)
                || h.strip_suffix(if scheme == "https" { ":443" } else { ":80" })
                    .is_some_and(|h| h.eq_ignore_ascii_case(host))
        }) || single(headers, "x-forwarded-proto") != Some(scheme)
        {
            return peer;
        }
        if let Some(expected) = &self.token_sha256 {
            let Some(token) = single(headers, "x-innk-proxy-token") else {
                return peer;
            };
            if token.is_empty() || format!("{:x}", Sha256::digest(token.as_bytes())) != *expected {
                return peer;
            }
        }
        self.forwarded(headers).unwrap_or(peer)
    }

    fn forwarded(&self, headers: &HeaderMap) -> Option<IpAddr> {
        match self.header {
            Source::XRealIp => address(single(headers, "x-real-ip")?),
            Source::XForwardedFor => {
                // Each hop appends its peer. Stop at the first untrusted address,
                // even a LAN address. Never skip a bad hop to use a client prefix.
                let mut remaining = 32;
                for value in headers.get_all("x-forwarded-for").iter().rev() {
                    for hop in value.to_str().ok()?.rsplit(',') {
                        if remaining == 0 {
                            return None;
                        }
                        remaining -= 1;
                        let ip = address(hop)?;
                        if !self.trusted_ips.contains(&ip) {
                            return Some(ip);
                        }
                    }
                }
                None
            }
        }
    }
}
