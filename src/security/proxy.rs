/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use std::{
    net::IpAddr,
    sync::atomic::{AtomicBool, Ordering},
};

use axum::http::HeaderMap;

use super::{ClientConnection, EXEMPT_CLIENT_PREFIX, SHARED_CLIENT_PREFIX, first_header_value};

const FORWARDED_FOR: &str = "x-forwarded-for";
const REAL_IP: &str = "x-real-ip";
const CLOUDFLARE_IP: &str = "cf-connecting-ip";
const PRIVATE_NETWORKS: &str =
    "127.0.0.0/8,::1,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,169.254.0.0/16,fc00::/7,fe80::/10";

static UNTRUSTED_PROXY_REPORTED: AtomicBool = AtomicBool::new(false);
static MISSING_ADDRESS_REPORTED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClientIpHeader {
    Auto,
    ForwardedFor,
    RealIp,
    Cloudflare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Network {
    address: IpAddr,
    prefix: u8,
}

/// Which peers may report the client address, and in which header.
#[derive(Debug, Clone)]
pub struct ProxySettings {
    trusted: Vec<Network>,
    header: ClientIpHeader,
    /// Clients without per-address limits.
    exempt: Vec<Network>,
}

impl Default for ProxySettings {
    fn default() -> Self {
        Self::parse("private", "auto").expect("default proxy settings are valid")
    }
}

impl ProxySettings {
    pub fn parse(trusted: &str, header: &str) -> Result<Self, String> {
        let trusted = trusted.trim();
        let networks = match trusted.to_ascii_lowercase().as_str() {
            "private" => PRIVATE_NETWORKS,
            "none" => "",
            "" => {
                return Err("TRUSTED_PROXIES must be private, none, or a list of addresses".into());
            }
            _ => trusted,
        };
        let trusted = parse_networks("TRUSTED_PROXIES", networks)?;
        let header = match header.trim().to_ascii_lowercase().as_str() {
            "auto" => ClientIpHeader::Auto,
            FORWARDED_FOR => ClientIpHeader::ForwardedFor,
            REAL_IP => ClientIpHeader::RealIp,
            CLOUDFLARE_IP => ClientIpHeader::Cloudflare,
            _ => {
                return Err(
                    "CLIENT_IP_HEADER must be one of: auto, x-forwarded-for, x-real-ip, cf-connecting-ip"
                        .into(),
                );
            }
        };
        Ok(Self {
            trusted,
            header,
            exempt: Vec::new(),
        })
    }

    /// Sets the clients that have no per-address limits.
    pub fn with_exempt(mut self, addresses: &str) -> Result<Self, String> {
        self.exempt = parse_networks("LIMIT_EXEMPT_ADDRESSES", addresses)?;
        Ok(self)
    }

    /// Logs the exempt addresses and points out entries that exempt more
    /// clients than intended.
    pub fn report_exempt(&self) {
        if self.exempt.is_empty() {
            return;
        }
        let list = |networks: &[Network]| {
            networks
                .iter()
                .map(Network::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        };
        tracing::info!(
            addresses = %list(&self.exempt),
            "per-address limits are switched off for LIMIT_EXEMPT_ADDRESSES"
        );
        let broad = self.broad_exemptions();
        if !broad.is_empty() {
            tracing::warn!(
                addresses = %list(&broad),
                "LIMIT_EXEMPT_ADDRESSES contains very large networks; everybody in them can try passwords without per-address limits"
            );
        }
        let proxies = self.exempt_proxies();
        if !proxies.is_empty() {
            tracing::warn!(
                addresses = %list(&proxies),
                "LIMIT_EXEMPT_ADDRESSES overlaps TRUSTED_PROXIES; list the addresses of users, not of the reverse proxy"
            );
        }
    }

    pub(crate) fn broad_exemptions(&self) -> Vec<Network> {
        let private = parse_networks("private networks", PRIVATE_NETWORKS).unwrap_or_default();
        self.exempt
            .iter()
            .filter(|network| {
                let narrowest = if network.address.is_ipv4() { 16 } else { 32 };
                network.prefix < narrowest && !private.iter().any(|range| range.covers(network))
            })
            .copied()
            .collect()
    }

    /// The default trusted networks also contain office computers, so there only
    /// loopback addresses are reported.
    pub(crate) fn exempt_proxies(&self) -> Vec<Network> {
        let proxies = if self.trusted == Self::default().trusted {
            parse_networks("loopback", "127.0.0.0/8,::1").unwrap_or_default()
        } else {
            self.trusted.clone()
        };
        self.exempt
            .iter()
            .filter(|network| {
                proxies
                    .iter()
                    .any(|proxy| proxy.covers(network) || network.covers(proxy))
            })
            .copied()
            .collect()
    }

    fn client(&self, address: IpAddr) -> String {
        let key = address_key(address);
        if self.exempt.iter().any(|network| network.contains(address)) {
            format!("{EXEMPT_CLIENT_PREFIX}{key}")
        } else {
            key
        }
    }

    fn is_trusted(&self, address: IpAddr) -> bool {
        self.trusted.iter().any(|network| network.contains(address))
    }

    pub(super) fn resolve(&self, peer: Option<IpAddr>, headers: &HeaderMap) -> ClientConnection {
        let Some(peer) = peer.map(|address| address.to_canonical()) else {
            return ClientConnection {
                key: "unknown".into(),
                https: false,
            };
        };
        if !self.is_trusted(peer) {
            let forwarded = headers.contains_key(FORWARDED_FOR) || headers.contains_key(REAL_IP);
            if forwarded && !UNTRUSTED_PROXY_REPORTED.swap(true, Ordering::Relaxed) {
                tracing::warn!(
                    %peer,
                    "ignoring client address headers from an untrusted peer; if it is your reverse proxy, add it to TRUSTED_PROXIES"
                );
            }
            return ClientConnection {
                // Possibly a proxy missing from TRUSTED_PROXIES. Exempting it
                // would exempt everybody behind it.
                key: if forwarded {
                    address_key(peer)
                } else {
                    self.client(peer)
                },
                https: false,
            };
        }

        let client = match self.header {
            ClientIpHeader::Auto => self
                .forwarded_for(headers)
                .or_else(|| header_address(headers, REAL_IP)),
            ClientIpHeader::ForwardedFor => self.forwarded_for(headers),
            ClientIpHeader::RealIp => header_address(headers, REAL_IP),
            ClientIpHeader::Cloudflare => header_address(headers, CLOUDFLARE_IP),
        };
        if client.is_none() && !MISSING_ADDRESS_REPORTED.swap(true, Ordering::Relaxed) {
            tracing::warn!(
                %peer,
                "requests from a private address carry no client address; a reverse proxy should send X-Forwarded-For"
            );
        }
        ClientConnection {
            key: client.map_or_else(
                || format!("{SHARED_CLIENT_PREFIX}{peer}"),
                |address| self.client(address),
            ),
            https: first_header_value(headers, "x-forwarded-proto")
                .is_some_and(|value| value.eq_ignore_ascii_case("https")),
        }
    }

    /// The nearest address that is not a trusted proxy. Entries further left
    /// were supplied by the client.
    fn forwarded_for(&self, headers: &HeaderMap) -> Option<IpAddr> {
        let values = headers
            .get_all(FORWARDED_FOR)
            .iter()
            .map(|value| value.to_str().unwrap_or_default())
            .collect::<Vec<_>>();
        let mut nearest_trusted = None;
        for entry in values.iter().rev().flat_map(|value| value.rsplit(',')) {
            let Some(address) = parse_address(entry) else {
                break;
            };
            if !self.is_trusted(address) {
                return Some(address);
            }
            nearest_trusted = Some(address);
        }
        nearest_trusted
    }
}

impl std::fmt::Display for Network {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}/{}", self.address, self.prefix)
    }
}

/// Reads a comma-separated list; `name` is the setting shown in errors.
fn parse_networks(name: &str, value: &str) -> Result<Vec<Network>, String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| Network::parse(name, entry))
        .collect()
}

impl Network {
    fn parse(name: &str, value: &str) -> Result<Self, String> {
        let invalid = || format!("{name} contains an invalid address or network: {value}");
        let (address, prefix) = match value.split_once('/') {
            Some((address, prefix)) => (address, Some(prefix)),
            None => (value, None),
        };
        let address = address.parse::<IpAddr>().map_err(|_| invalid())?;
        let max = if address.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(prefix) => prefix.parse::<u8>().map_err(|_| invalid())?,
            None => max,
        };
        if prefix > max {
            return Err(invalid());
        }
        // Client addresses are compared as IPv4 even when written as IPv6.
        if let IpAddr::V6(mapped) = address
            && let Some(mapped) = mapped.to_ipv4_mapped()
            && prefix >= 96
        {
            return Ok(Self {
                address: mapped.into(),
                prefix: prefix - 96,
            });
        }
        Ok(Self { address, prefix })
    }

    fn covers(&self, other: &Self) -> bool {
        self.prefix <= other.prefix && self.contains(other.address)
    }

    fn contains(&self, address: IpAddr) -> bool {
        match (self.address, address) {
            (IpAddr::V4(network), IpAddr::V4(address)) => {
                let mask = u32::MAX
                    .checked_shl(32 - u32::from(self.prefix))
                    .unwrap_or(0);
                network.to_bits() & mask == address.to_bits() & mask
            }
            (IpAddr::V6(network), IpAddr::V6(address)) => {
                let mask = u128::MAX
                    .checked_shl(128 - u32::from(self.prefix))
                    .unwrap_or(0);
                network.to_bits() & mask == address.to_bits() & mask
            }
            _ => false,
        }
    }
}

/// One IPv6 customer usually controls a whole /64, so it counts as one client.
fn address_key(address: IpAddr) -> String {
    match address {
        IpAddr::V4(address) => format!("ip:{address}"),
        IpAddr::V6(address) => {
            let network = std::net::Ipv6Addr::from_bits(address.to_bits() & (u128::MAX << 64));
            format!("ip:{network}/64")
        }
    }
}

fn header_address(headers: &HeaderMap, name: &str) -> Option<IpAddr> {
    parse_address(first_header_value(headers, name)?)
}

fn parse_address(value: &str) -> Option<IpAddr> {
    let value = value.trim();
    value
        .parse::<IpAddr>()
        .ok()
        .or_else(|| {
            value
                .parse::<std::net::SocketAddr>()
                .ok()
                .map(|address| address.ip())
        })
        .map(|address| address.to_canonical())
}
