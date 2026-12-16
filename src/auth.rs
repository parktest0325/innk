//! [B04](../docs/features.md#b04) · [B42](../docs/features.md#b42)
use anyhow::{Result, ensure};
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(try_from = "String")]
pub enum Protection {
    #[default]
    Open,
    Shared,
    Locked(String),
}

pub fn valid_hash(hash: &str) -> bool {
    hash.starts_with("$argon2id$")
        && PasswordHash::new(hash)
            .is_ok_and(|parsed| parsed.salt.is_some() && parsed.hash.is_some())
}

// 빈 값, null, 잘못된 개별 해시는 공통 비밀번호로 대체하지 않는다.
impl TryFrom<String> for Protection {
    type Error = &'static str;

    fn try_from(hash: String) -> Result<Self, Self::Error> {
        if !valid_hash(&hash) {
            return Err("Argon2id 해시 오류");
        }
        Ok(Self::Locked(hash))
    }
}

impl Protection {
    pub fn is_locked(&self) -> bool {
        !matches!(self, Self::Open)
    }

    // B82. Resolve the same effective hash for both individual reads and owner-issued links.
    pub(crate) fn effective_hash<'a>(&'a self, shared: Option<&'a str>) -> Option<&'a str> {
        match self {
            Self::Open => None,
            Self::Shared => shared,
            Self::Locked(hash) => Some(hash),
        }
    }

    // B42. 개별 해시가 있으면 해당 값만 검증한다. 공통 해시가 없으면 잠금을 유지한다.
    pub fn allows(&self, password: Option<&str>, shared_hash: Option<&str>) -> bool {
        if matches!(self, Self::Open) {
            return true;
        }
        self.effective_hash(shared_hash)
            .zip(password)
            .is_some_and(|(hash, pw)| verify_password(hash, pw))
    }
}

pub fn verify_password(hash: &str, password: &str) -> bool {
    !password.is_empty()
        && PasswordHash::new(hash).is_ok_and(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
}

pub fn hash_password(password: &str) -> Result<String> {
    ensure!(!password.is_empty(), "빈 비밀번호는 사용할 수 없습니다");
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|e| anyhow::anyhow!("{e}"))
}
