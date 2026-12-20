// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Sending a push through Apple or Google. What the relay sends carries no
//! content: on iOS a generic visible text the app may replace, on Android an
//! urgent data message with nothing in it.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    /// Apple's real push service: builds that are not run from Xcode.
    Apns,
    /// Apple's test push service: builds run from Xcode.
    ApnsSandbox,
    Fcm,
}

impl Service {
    pub fn name(self) -> &'static str {
        match self {
            Self::Apns => "apns",
            Self::ApnsSandbox => "apns_sandbox",
            Self::Fcm => "fcm",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "apns" => Self::Apns,
            "apns_sandbox" => Self::ApnsSandbox,
            "fcm" => Self::Fcm,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    /// The service says the address is no longer valid: the registration goes.
    Gone,
    /// It did not work now. Nothing is retried: a late ring is no use.
    Failed,
}

#[async_trait]
pub trait Pusher: Send + Sync {
    async fn push(&self, service: Service, address: &str) -> Outcome;
}

/// Apple's and Google's, by the keys the operator gives it.
pub struct Services {
    client: reqwest::Client,
    apns: Option<Apns>,
    fcm: Option<Fcm>,
}

struct Apns {
    key: jsonwebtoken::EncodingKey,
    key_id: String,
    team_id: String,
    topic: String,
    token: Mutex<Option<(String, Instant)>>,
}

struct Fcm {
    account: ServiceAccount,
    key: jsonwebtoken::EncodingKey,
    token: tokio::sync::Mutex<Option<(String, Instant)>>,
}

#[derive(Deserialize)]
struct ServiceAccount {
    project_id: String,
    client_email: String,
    private_key: String,
    #[serde(default = "default_token_uri")]
    token_uri: String,
}

fn default_token_uri() -> String {
    "https://oauth2.googleapis.com/token".into()
}

/// Where the keys are, as the operator gives them. The files are read here and
/// nowhere else, and their contents are never logged.
pub struct Keys {
    pub apns_key_pem: Option<Vec<u8>>,
    pub apns_key_id: String,
    pub apns_team_id: String,
    pub apns_topic: String,
    pub fcm_service_account: Option<Vec<u8>>,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Services {
    pub fn new(keys: Keys) -> Result<Self, String> {
        let apns = match keys.apns_key_pem {
            Some(pem) => Some(Apns {
                key: jsonwebtoken::EncodingKey::from_ec_pem(&pem).map_err(|e| e.to_string())?,
                key_id: keys.apns_key_id,
                team_id: keys.apns_team_id,
                topic: keys.apns_topic,
                token: Mutex::new(None),
            }),
            None => None,
        };
        let fcm = match keys.fcm_service_account {
            Some(json) => {
                let account: ServiceAccount =
                    serde_json::from_slice(&json).map_err(|e| e.to_string())?;
                let key = jsonwebtoken::EncodingKey::from_rsa_pem(account.private_key.as_bytes())
                    .map_err(|e| e.to_string())?;
                Some(Fcm {
                    account,
                    key,
                    token: tokio::sync::Mutex::new(None),
                })
            }
            None => None,
        };
        Ok(Self {
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .map_err(|e| e.to_string())?,
            apns,
            fcm,
        })
    }

    fn apns_token(apns: &Apns) -> Option<String> {
        #[derive(Serialize)]
        struct Claims<'a> {
            iss: &'a str,
            iat: u64,
        }
        let mut cached = apns.token.lock().unwrap_or_else(|p| p.into_inner());
        // Apple wants a new one at least every hour, and not more than every 20 minutes.
        if let Some((token, made)) = cached.as_ref()
            && made.elapsed() < Duration::from_secs(40 * 60)
        {
            return Some(token.clone());
        }
        let mut header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::ES256);
        header.kid = Some(apns.key_id.clone());
        let token = jsonwebtoken::encode(
            &header,
            &Claims {
                iss: &apns.team_id,
                iat: now_secs(),
            },
            &apns.key,
        )
        .ok()?;
        *cached = Some((token.clone(), Instant::now()));
        Some(token)
    }

    async fn push_apns(&self, sandbox: bool, address: &str) -> Outcome {
        let Some(apns) = &self.apns else {
            return Outcome::Failed;
        };
        let Some(token) = Self::apns_token(apns) else {
            return Outcome::Failed;
        };
        let host = if sandbox {
            "api.sandbox.push.apple.com"
        } else {
            "api.push.apple.com"
        };
        // A visible push with a generic text, which the app's extension may
        // replace (decision 022). Nothing about a message or a person.
        let body = serde_json::json!({
            "aps": {
                "alert": { "title": "New message" },
                "mutable-content": 1,
                "sound": "default",
            }
        });
        let result = self
            .client
            .post(format!("https://{host}/3/device/{address}"))
            .bearer_auth(token)
            .header("apns-topic", &apns.topic)
            .header("apns-push-type", "alert")
            .header("apns-priority", "10")
            .json(&body)
            .send()
            .await;
        match result {
            Ok(response) if response.status().is_success() => Outcome::Sent,
            Ok(response) if response.status().as_u16() == 410 => Outcome::Gone,
            Ok(response) if response.status().as_u16() == 400 => {
                let reason: serde_json::Value = response.json().await.unwrap_or_default();
                match reason["reason"].as_str() {
                    // Not "DeviceTokenNotForTopic": a wrong topic is the
                    // operator's mistake, and would erase everyone.
                    Some("BadDeviceToken" | "Unregistered") => Outcome::Gone,
                    _ => Outcome::Failed,
                }
            }
            _ => Outcome::Failed,
        }
    }

    async fn fcm_access_token(&self, fcm: &Fcm) -> Option<String> {
        #[derive(Serialize)]
        struct Claims<'a> {
            iss: &'a str,
            scope: &'a str,
            aud: &'a str,
            iat: u64,
            exp: u64,
        }
        let mut cached = fcm.token.lock().await;
        if let Some((token, made)) = cached.as_ref()
            && made.elapsed() < Duration::from_secs(50 * 60)
        {
            return Some(token.clone());
        }
        let iat = now_secs();
        let assertion = jsonwebtoken::encode(
            &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256),
            &Claims {
                iss: &fcm.account.client_email,
                scope: "https://www.googleapis.com/auth/firebase.messaging",
                aud: &fcm.account.token_uri,
                iat,
                exp: iat + 3600,
            },
            &fcm.key,
        )
        .ok()?;
        let reply: serde_json::Value = self
            .client
            .post(&fcm.account.token_uri)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", assertion.as_str()),
            ])
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        let token = reply["access_token"].as_str()?.to_owned();
        *cached = Some((token.clone(), Instant::now()));
        Some(token)
    }

    async fn push_fcm(&self, address: &str) -> Outcome {
        let Some(fcm) = &self.fcm else {
            return Outcome::Failed;
        };
        let Some(token) = self.fcm_access_token(fcm).await else {
            return Outcome::Failed;
        };
        // An urgent data message with no content.
        let body = serde_json::json!({
            "message": {
                "token": address,
                "data": { "ring": "1" },
                "android": { "priority": "HIGH" },
            }
        });
        let result = self
            .client
            .post(format!(
                "https://fcm.googleapis.com/v1/projects/{}/messages:send",
                fcm.account.project_id
            ))
            .bearer_auth(token)
            .json(&body)
            .send()
            .await;
        match result {
            Ok(response) if response.status().is_success() => Outcome::Sent,
            // Google answers 404 also when the project is wrong, which is the
            // operator's mistake, so the reason counts.
            Ok(response) if response.status().as_u16() == 404 => {
                let reason = response.text().await.unwrap_or_default();
                if reason.contains("UNREGISTERED") {
                    Outcome::Gone
                } else {
                    Outcome::Failed
                }
            }
            _ => Outcome::Failed,
        }
    }
}

#[async_trait]
impl Pusher for Services {
    async fn push(&self, service: Service, address: &str) -> Outcome {
        match service {
            Service::Apns => self.push_apns(false, address).await,
            Service::ApnsSandbox => self.push_apns(true, address).await,
            Service::Fcm => self.push_fcm(address).await,
        }
    }
}
