// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Link previews (decision 012). The sender's phone fetches the page itself,
//! over `https` only, never from the local network, without cookies, and with
//! a limit on time and size. The receiver never contacts the page.

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};

use reqwest::{StatusCode, header, redirect::Policy};
use url::Url;

use crate::{Error, Result};

const MAX_BYTES: usize = 512 * 1024;
const MAX_REDIRECTS: usize = 5;
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct Preview {
    pub url: String,
    pub title: String,
    pub description: String,
}

/// The first address in the text that looks like a link, to preview.
pub fn first_link(text: &str) -> Option<String> {
    text.split_whitespace()
        .map(|word| word.trim_matches(|c: char| "<>()[]\"'.,;:!?".contains(c)))
        .find(|word| word.starts_with("https://") && Url::parse(word).is_ok())
        .map(str::to_owned)
}

/// Whether an address is on the public internet. Everything else, such as the
/// phone's own network, loopback, link-local and shared ranges, is refused.
pub fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(a) => is_public_v4(a),
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(mapped) => is_public_v4(mapped),
            None => is_public_v6(a),
        },
    }
}

fn is_public_v4(a: Ipv4Addr) -> bool {
    let [o0, o1, o2, _] = a.octets();
    !(a.is_unspecified()
        || a.is_loopback()
        || a.is_private()
        || a.is_link_local()
        || a.is_broadcast()
        || a.is_documentation()
        || a.is_multicast()
        // 100.64.0.0/10 shared address space
        || (o0 == 100 && (64..128).contains(&o1))
        // 192.0.0.0/24 protocol assignments, 198.18.0.0/15 benchmarking
        || (o0 == 192 && o1 == 0 && o2 == 0)
        || (o0 == 198 && (o1 == 18 || o1 == 19))
        // 240.0.0.0/4 reserved
        || o0 >= 240)
}

fn is_public_v6(a: Ipv6Addr) -> bool {
    let first = a.segments()[0];
    !(a.is_unspecified()
        || a.is_loopback()
        || a.is_multicast()
        // fc00::/7 unique local, fe80::/10 link-local, 2001:db8::/32 documentation
        || (first & 0xfe00) == 0xfc00
        || (first & 0xffc0) == 0xfe80
        || (first == 0x2001 && a.segments()[1] == 0x0db8)
        // 64:ff9b::/96 translation: its address may be a private IPv4 one
        || (first == 0x0064 && a.segments()[1] == 0xff9b))
}

/// Fetches the preview of a link. `None` if the page cannot be used: then the
/// link is sent as it is.
pub async fn fetch(link: &str) -> Result<Option<Preview>> {
    fetch_with(link, is_public).await
}

pub(crate) async fn fetch_with(
    link: &str,
    allowed: impl Fn(IpAddr) -> bool,
) -> Result<Option<Preview>> {
    let mut url = Url::parse(link).map_err(|_| Error::Invalid("link"))?;
    for _ in 0..=MAX_REDIRECTS {
        if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
            return Ok(None);
        }
        let Some(host) = url.host_str().map(str::to_owned) else {
            return Ok(None);
        };
        let port = url.port_or_known_default().unwrap_or(443);
        let Some(address) = resolve(&host, port, &allowed).await else {
            return Ok(None);
        };
        // The connection goes to the address that was checked, so a name that
        // answers differently the second time changes nothing.
        let client = reqwest::Client::builder()
            .redirect(Policy::none())
            // A proxy would look the name up again, unchecked.
            .no_proxy()
            .timeout(TIMEOUT)
            .resolve(&host, address)
            .user_agent("Mozilla/5.0 (compatible; link preview)")
            .build()?;
        let Ok(mut response) = client
            .get(url.clone())
            .header(header::ACCEPT, "text/html")
            .send()
            .await
        else {
            return Ok(None);
        };
        if response.status().is_redirection() {
            let next = response
                .headers()
                .get(header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| url.join(value).ok());
            match next {
                Some(next) => {
                    url = next;
                    continue;
                }
                None => return Ok(None),
            }
        }
        if response.status() != StatusCode::OK {
            return Ok(None);
        }
        let html = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("text/html"));
        if !html {
            return Ok(None);
        }
        let mut body = Vec::new();
        while let Ok(Some(chunk)) = response.chunk().await {
            body.extend_from_slice(&chunk);
            if body.len() >= MAX_BYTES {
                body.truncate(MAX_BYTES);
                break;
            }
        }
        return Ok(parse(link, &String::from_utf8_lossy(&body)));
    }
    Ok(None)
}

async fn resolve(host: &str, port: u16, allowed: &impl Fn(IpAddr) -> bool) -> Option<SocketAddr> {
    let found: Vec<SocketAddr> =
        tokio::time::timeout(TIMEOUT, tokio::net::lookup_host((host, port)))
            .await
            .ok()?
            .ok()?
            .collect();
    // One private address among the answers is enough to refuse the name.
    if found.is_empty() || !found.iter().all(|address| allowed(address.ip())) {
        return None;
    }
    found.first().copied()
}

/// The title and description the page gives for itself.
pub(crate) fn parse(link: &str, html: &str) -> Option<Preview> {
    let mut title = None;
    let mut description = None;
    let mut rest = html;
    while let Some(start) = rest.find("<meta") {
        let after = &rest[start + 5..];
        let Some(end) = after.find('>') else { break };
        let tag = &after[..end];
        rest = &after[end..];
        let name = attribute(tag, "property").or_else(|| attribute(tag, "name"));
        let content = attribute(tag, "content");
        match (name.as_deref(), content) {
            (Some("og:title"), Some(content)) if title.is_none() => title = Some(content),
            (Some("og:description" | "description"), Some(content)) if description.is_none() => {
                description = Some(content);
            }
            _ => {}
        }
    }
    if title.is_none() {
        let lower = html.to_ascii_lowercase();
        if let (Some(open), Some(close)) = (lower.find("<title"), lower.find("</title>")) {
            let from = lower[open..].find('>')? + open + 1;
            if from <= close {
                title = Some(decode(html[from..close].trim()));
            }
        }
    }
    let title = title?.trim().to_owned();
    if title.is_empty() {
        return None;
    }
    Some(Preview {
        url: link.to_owned(),
        title,
        description: description.unwrap_or_default().trim().to_owned(),
    })
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find(name) {
        let at = from + found;
        let before_ok = at == 0 || lower.as_bytes()[at - 1].is_ascii_whitespace();
        let after = &tag[at + name.len()..];
        let trimmed = after.trim_start();
        if before_ok && trimmed.starts_with('=') {
            let value = trimmed[1..].trim_start();
            let quote = value.chars().next()?;
            if quote == '"' || quote == '\'' {
                let inner = &value[1..];
                let close = inner.find(quote)?;
                return Some(decode(&inner[..close]));
            }
            let close = value.find(char::is_whitespace).unwrap_or(value.len());
            return Some(decode(&value[..close]));
        }
        from = at + name.len();
    }
    None
}

fn decode(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}
