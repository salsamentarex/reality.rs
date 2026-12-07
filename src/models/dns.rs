use std::fmt;
use std::num::NonZeroU32;
use std::str::FromStr;

use serde::de::{self, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::models::ip_discovery::IpFamily;

fn deserialize_non_empty<'de, D>(deserializer: D, label: &'static str) -> Result<Box<str>, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = String::deserialize(deserializer)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(de::Error::custom(format!("{label} must not be blank")));
    }
    Ok(trimmed.into())
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct ZoneId(Box<str>);

impl From<String> for ZoneId {
    fn from(value: String) -> Self {
        Self(value.into_boxed_str())
    }
}

impl<'de> Deserialize<'de> for ZoneId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserialize_non_empty(deserializer, "zone_id").map(Self)
    }
}

impl fmt::Display for ZoneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct RecordId(Box<str>);

impl From<String> for RecordId {
    fn from(value: String) -> Self {
        Self(value.into_boxed_str())
    }
}

impl<'de> Deserialize<'de> for RecordId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserialize_non_empty(deserializer, "record_id").map(Self)
    }
}

impl fmt::Display for RecordId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct DomainName(Box<str>);

impl DomainName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for DomainName {
    fn from(value: String) -> Self {
        Self(value.into_boxed_str())
    }
}

impl<'de> Deserialize<'de> for DomainName {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserialize_non_empty(deserializer, "name").map(Self)
    }
}

impl fmt::Display for DomainName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Bearer token masked as `***` in `Debug` output.
#[derive(Clone, Deserialize)]
#[serde(transparent)]
pub struct ApiToken(Box<str>);

impl ApiToken {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl From<String> for ApiToken {
    fn from(value: String) -> Self {
        Self(value.into_boxed_str())
    }
}

impl fmt::Debug for ApiToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiToken(***)")
    }
}

/// Validated HTTP(S) base URL without a trailing slash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiBaseUrl(reqwest::Url);

impl ApiBaseUrl {
    pub fn as_str(&self) -> &str {
        self.0.as_str().trim_end_matches('/')
    }
}

impl FromStr for ApiBaseUrl {
    type Err = String;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let url = reqwest::Url::parse(raw.trim()).map_err(|err| err.to_string())?;
        match url.scheme() {
            "http" | "https" => Ok(Self(url)),
            scheme => Err(format!("unsupported URL scheme `{scheme}`")),
        }
    }
}

impl fmt::Display for ApiBaseUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ApiBaseUrl {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        raw.parse().map_err(de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordFamilies {
    v4: bool,
    v6: bool,
}

impl RecordFamilies {
    pub fn contains(self, record_type: RecordType) -> bool {
        match record_type {
            RecordType::A => self.v4,
            RecordType::Aaaa => self.v6,
        }
    }
}

impl<'de> Deserialize<'de> for RecordFamilies {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct FamiliesVisitor;

        impl<'de> Visitor<'de> for FamiliesVisitor {
            type Value = RecordFamilies;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(r#"a non-empty list of record types ("A", "AAAA")"#)
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let mut v4 = false;
                let mut v6 = false;
                while let Some(rt) = seq.next_element::<RecordType>()? {
                    match rt {
                        RecordType::A => v4 = true,
                        RecordType::Aaaa => v6 = true,
                    }
                }
                if !v4 && !v6 {
                    return Err(de::Error::custom("`types` must contain at least one record type"));
                }
                Ok(RecordFamilies { v4, v6 })
            }
        }

        deserializer.deserialize_seq(FamiliesVisitor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum RecordType {
    #[serde(rename = "A")]
    A,
    #[serde(rename = "AAAA")]
    Aaaa,
}

impl fmt::Display for RecordType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::A => f.write_str("A"),
            Self::Aaaa => f.write_str("AAAA"),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Ttl {
    /// Encoded as `1` in Cloudflare's API.
    #[default]
    Auto,
    Seconds(NonZeroU32),
}

impl Ttl {
    pub fn as_cloudflare_value(self) -> u32 {
        match self {
            Self::Auto => 1,
            Self::Seconds(secs) => secs.get(),
        }
    }

    pub fn from_cloudflare_value(value: u32) -> Self {
        match NonZeroU32::new(value) {
            Some(secs) if secs.get() != 1 => Self::Seconds(secs),
            _ => Self::Auto,
        }
    }
}

impl<'de> Deserialize<'de> for Ttl {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct TtlVisitor;

        impl Visitor<'_> for TtlVisitor {
            type Value = Ttl;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(r#""auto" or a positive integer TTL in seconds"#)
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                if value.eq_ignore_ascii_case("auto") {
                    Ok(Ttl::Auto)
                } else {
                    Err(E::custom(format!("invalid TTL string `{value}`, expected \"auto\"")))
                }
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                let secs = u32::try_from(value)
                    .ok()
                    .and_then(NonZeroU32::new)
                    .ok_or_else(|| E::custom(format!("TTL value `{value}` must be a positive u32")))?;
                Ok(Ttl::from_cloudflare_value(secs.get()))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                let secs = u32::try_from(value)
                    .ok()
                    .and_then(NonZeroU32::new)
                    .ok_or_else(|| E::custom(format!("TTL value `{value}` must be a positive u32")))?;
                Ok(Ttl::from_cloudflare_value(secs.get()))
            }
        }

        deserializer.deserialize_any(TtlVisitor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordSpec<'a, F: IpFamily> {
    pub name: &'a DomainName,
    pub addr: F::Addr,
    pub ttl: Ttl,
    pub proxied: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsRecord<F: IpFamily> {
    pub id: RecordId,
    pub zone_id: ZoneId,
    pub name: DomainName,
    pub addr: F::Addr,
    pub ttl: Ttl,
    pub proxied: bool,
}
