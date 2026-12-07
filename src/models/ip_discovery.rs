use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

use serde::Serialize;

use crate::models::dns::RecordType;

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::Ipv4 {}
    impl Sealed for super::Ipv6 {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseFormat {
    PlainText,
    /// Key-value trace output containing an `ip=<addr>` line.
    CloudflareTrace,
}

impl ResponseFormat {
    pub fn extract_ip(self, body: &str) -> &str {
        match self {
            Self::PlainText => body.trim(),
            Self::CloudflareTrace => body
                .lines()
                .find_map(|line| line.strip_prefix("ip=").map(str::trim))
                .unwrap_or_else(|| body.trim()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscoveryEndpointSpec {
    pub url: &'static str,
    pub format: ResponseFormat,
}

pub trait IpDiscoveryEndpoint: Copy + fmt::Display + Send + Sync + 'static {
    fn spec(self) -> DiscoveryEndpointSpec;
}

/// Sealed protocol family binding address type, DNS record kind, and discovery endpoints.
pub trait IpFamily: sealed::Sealed + Send + Sync + 'static {
    type Addr: Copy + Eq + fmt::Debug + fmt::Display + FromStr<Err: fmt::Display> + Serialize + Send + Sync;
    type Endpoint: IpDiscoveryEndpoint;

    const RECORD_TYPE: RecordType;
    const UNSPECIFIED_ADDR: IpAddr;
    const ENDPOINTS: &'static [Self::Endpoint];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ipv4;

impl IpFamily for Ipv4 {
    type Addr = Ipv4Addr;
    type Endpoint = Ipv4DiscoveryEndpoint;

    const RECORD_TYPE: RecordType = RecordType::A;
    const UNSPECIFIED_ADDR: IpAddr = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
    const ENDPOINTS: &'static [Self::Endpoint] = Ipv4DiscoveryEndpoint::ALL;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ipv6;

impl IpFamily for Ipv6 {
    type Addr = Ipv6Addr;
    type Endpoint = Ipv6DiscoveryEndpoint;

    const RECORD_TYPE: RecordType = RecordType::Aaaa;
    const UNSPECIFIED_ADDR: IpAddr = IpAddr::V6(Ipv6Addr::UNSPECIFIED);
    const ENDPOINTS: &'static [Self::Endpoint] = Ipv6DiscoveryEndpoint::ALL;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ipv4DiscoveryEndpoint {
    IdentMe,
    Ipify,
    CloudflareTrace,
}

impl Ipv4DiscoveryEndpoint {
    pub const ALL: &'static [Self] = &[Self::IdentMe, Self::Ipify, Self::CloudflareTrace];

    pub const fn spec(self) -> DiscoveryEndpointSpec {
        match self {
            Self::IdentMe => DiscoveryEndpointSpec {
                url: "https://4.ident.me",
                format: ResponseFormat::PlainText,
            },
            Self::Ipify => DiscoveryEndpointSpec {
                url: "https://api.ipify.org",
                format: ResponseFormat::PlainText,
            },
            Self::CloudflareTrace => DiscoveryEndpointSpec {
                url: "https://1.1.1.1/cdn-cgi/trace",
                format: ResponseFormat::CloudflareTrace,
            },
        }
    }
}

impl fmt::Display for Ipv4DiscoveryEndpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IdentMe => f.write_str("ident-me"),
            Self::Ipify => f.write_str("ipify"),
            Self::CloudflareTrace => f.write_str("cloudflare-trace"),
        }
    }
}

impl IpDiscoveryEndpoint for Ipv4DiscoveryEndpoint {
    fn spec(self) -> DiscoveryEndpointSpec {
        Self::spec(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ipv6DiscoveryEndpoint {
    IdentMe,
    Ipify,
    CloudflareTrace,
}

impl Ipv6DiscoveryEndpoint {
    pub const ALL: &'static [Self] = &[Self::IdentMe, Self::Ipify, Self::CloudflareTrace];

    pub const fn spec(self) -> DiscoveryEndpointSpec {
        match self {
            Self::IdentMe => DiscoveryEndpointSpec {
                url: "https://6.ident.me",
                format: ResponseFormat::PlainText,
            },
            Self::Ipify => DiscoveryEndpointSpec {
                url: "https://api6.ipify.org",
                format: ResponseFormat::PlainText,
            },
            Self::CloudflareTrace => DiscoveryEndpointSpec {
                url: "https://[2606:4700:4700::1111]/cdn-cgi/trace",
                format: ResponseFormat::CloudflareTrace,
            },
        }
    }
}

impl fmt::Display for Ipv6DiscoveryEndpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IdentMe => f.write_str("ident-me"),
            Self::Ipify => f.write_str("ipify"),
            Self::CloudflareTrace => f.write_str("cloudflare-trace"),
        }
    }
}

impl IpDiscoveryEndpoint for Ipv6DiscoveryEndpoint {
    fn spec(self) -> DiscoveryEndpointSpec {
        Self::spec(self)
    }
}
