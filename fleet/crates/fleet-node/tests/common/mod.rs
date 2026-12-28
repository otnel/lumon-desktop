//! Shared integration-test harness: real listener, ephemeral issuer/DPoP
//! keys, admin client and DPoP request helpers. No key material or tokens are
//! static or committed.

#![allow(dead_code)]

use fleet_node::{build_router, AppState, Config, DbKey, KeySource, Store};
use fleet_protocol::test_keys::EphemeralP256Key;
use fleet_protocol::tokens::{generate_uuid_v4, unix_secs};
use fleet_protocol::types::*;
use fleet_protocol::CourierClaims;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

pub const ADMIN_TOKEN: &str = "ephemeral-test-admin-token";
pub const ISSUER: &str = "https://identity.test";
pub const AGENCY: &str = "agency-1";
pub const NODE: &str = "node-1";

static CLOCK_OFFSET_MS: AtomicU64 = AtomicU64::new(0);

/// Test server bound to an ephemeral loopback port.
pub struct TestEnv {
    pub addr: SocketAddr,
    pub base: String,
    pub state: AppState,
    pub issuer_key: EphemeralP256Key,
    pub http: reqwest::Client,
    server: JoinHandle<()>,
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// Courier identity with its own ephemeral P-256 key.
pub struct CourierActor {
    pub sub: String,
    pub key: EphemeralP256Key,
}

/// Linked courier with a local session.
pub struct CourierSession {
    pub actor: CourierActor,
    pub join: JoinResponse,
    pub session: SessionResponse,
}

impl TestEnv {
    /// Start a node with in-memory SQLite and a fresh issuer key.
    pub async fn start() -> Self {
        Self::start_with(|_cfg, _addr| {}).await
    }

    /// Start a node, allowing the test to tweak config after bind.
    pub async fn start_with<F>(tweak: F) -> Self
    where
        F: FnOnce(&mut Config, SocketAddr),
    {
        Self::start_impl(tweak, None, None).await
    }

    /// Start a node backed by a real SQLite file at `db_path`.
    pub async fn start_file<F>(db_path: &str, tweak: F) -> Self
    where
        F: FnOnce(&mut Config, SocketAddr),
    {
        Self::start_impl(tweak, Some(db_path.to_string()), None).await
    }

    /// Start a node backed by an encrypted SQLite file at `db_path`.
    pub async fn start_file_with_key<F>(db_path: &str, key_hex: &str, tweak: F) -> Self
    where
        F: FnOnce(&mut Config, SocketAddr),
    {
        Self::start_impl(tweak, Some(db_path.to_string()), Some(key_hex.to_string())).await
    }

    /// True once the graceful-shutdown server task has finished.
    pub fn is_stopped(&self) -> bool {
        self.server.is_finished()
    }

    async fn start_impl<F>(tweak: F, file_path: Option<String>, key_hex: Option<String>) -> Self
    where
        F: FnOnce(&mut Config, SocketAddr),
    {
        let issuer_key = EphemeralP256Key::generate(Some("issuer-test-1"));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let base = format!("http://{addr}");
        let mut config = Config::local(
            AGENCY,
            NODE,
            ISSUER,
            KeySource::Static(issuer_key.public_jwks_json()),
        );
        config.db_path = file_path.clone().unwrap_or_else(|| ":memory:".into());
        config.admin_token = Some(ADMIN_TOKEN.to_string());
        config.public_url = Some(base.clone());
        config.heartbeat_secs = 1;
        config.max_live_connections = 8;
        config.bind_addr = addr.to_string();
        tweak(&mut config, addr);
        let store = match (&file_path, &key_hex) {
            (Some(path), Some(hex)) => {
                let key = DbKey::from_hex(hex).unwrap();
                Store::open_with_key(path, Some(&key)).unwrap()
            }
            (Some(path), None) => Store::open(path).unwrap(),
            (None, _) => Store::open_in_memory().unwrap(),
        };
        let state = AppState::new(config, store).await.unwrap();
        let shutdown = state.shutdown.clone();
        let app = build_router(state.clone());
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    shutdown.notified().await;
                })
                .await;
        });
        let http = reqwest::Client::builder().build().unwrap();
        Self {
            addr,
            base,
            state,
            issuer_key,
            http,
            server,
        }
    }

    pub fn new_actor(&self, label: &str) -> CourierActor {
        CourierActor {
            sub: format!("sub-{label}-{}", generate_uuid_v4()),
            key: EphemeralP256Key::generate(None),
        }
    }

    pub fn claims_for(&self, actor: &CourierActor, scopes: &str) -> CourierClaims {
        let now = unix_secs();
        CourierClaims::new(
            ISSUER,
            format!("fleet:{AGENCY}:{NODE}"),
            actor.sub.clone(),
            AGENCY,
            NODE,
            now,
            900,
            generate_uuid_v4(),
            scopes,
            actor.key.thumbprint(),
        )
    }

    pub fn credential(&self, actor: &CourierActor, scopes: &str) -> String {
        let claims = self.claims_for(actor, scopes);
        self.issuer_key.sign_credential(&claims)
    }

    pub fn proof_for(&self, actor: &CourierActor, method: &str, path: &str, token: &str) -> String {
        let htu_path = path.split('?').next().unwrap_or(path);
        let htu = format!("{}{}", self.base, htu_path);
        actor
            .key
            .sign_dpop_for_token(method, &htu, unix_secs(), &generate_uuid_v4(), token)
    }

    pub async fn admin(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> reqwest::Response {
        let mut req = self
            .http
            .request(method, format!("{}{}", self.base, path))
            .bearer_auth(ADMIN_TOKEN);
        if let Some(body) = body {
            req = req.json(&body);
        }
        req.send().await.unwrap()
    }

    pub async fn public_get(&self, path: &str) -> reqwest::Response {
        self.http
            .get(format!("{}{}", self.base, path))
            .send()
            .await
            .unwrap()
    }

    /// Send a request authenticated with `Authorization: DPoP <token>` and a
    /// fresh DPoP proof (with `ath`).
    pub async fn send_dpop(
        &self,
        actor: &CourierActor,
        token: &str,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> reqwest::Response {
        let proof = self.proof_for(actor, method.as_str(), path, token);
        let mut req = self
            .http
            .request(method, format!("{}{}", self.base, path))
            .header("authorization", format!("DPoP {token}"))
            .header("dpop", proof);
        if let Some(body) = body {
            req = req.json(&body);
        }
        req.send().await.unwrap()
    }

    pub async fn create_invite(&self, body: Value) -> InviteCreated {
        let resp = self
            .admin(reqwest::Method::POST, "/fleet/v1/admin/invites", Some(body))
            .await;
        assert_eq!(
            resp.status(),
            201,
            "invite create failed: {}",
            resp.text().await.unwrap()
        );
        resp.json().await.unwrap()
    }

    pub async fn join_actor(&self, actor: &CourierActor, invite_token: &str) -> reqwest::Response {
        let credential = self.credential(actor, "fleet:join fleet:session");
        self.send_dpop(
            actor,
            &credential,
            reqwest::Method::POST,
            "/fleet/v1/join",
            Some(json!({ "inviteToken": invite_token })),
        )
        .await
    }

    pub async fn open_session(&self, actor: &CourierActor) -> reqwest::Response {
        let credential = self.credential(actor, "fleet:join fleet:session");
        self.send_dpop(
            actor,
            &credential,
            reqwest::Method::POST,
            "/fleet/v1/session",
            Some(json!({})),
        )
        .await
    }

    /// Convenience: create an invite, join, open a session.
    pub async fn login(&self, label: &str) -> CourierSession {
        let actor = self.new_actor(label);
        let invite = self.create_invite(json!({})).await;
        let resp = self.join_actor(&actor, &invite.token).await;
        assert_eq!(
            resp.status(),
            200,
            "join failed: {}",
            resp.text().await.unwrap()
        );
        let join: JoinResponse = resp.json().await.unwrap();
        let resp = self.open_session(&actor).await;
        assert_eq!(
            resp.status(),
            200,
            "session failed: {}",
            resp.text().await.unwrap()
        );
        let session: SessionResponse = resp.json().await.unwrap();
        CourierSession {
            actor,
            join,
            session,
        }
    }

    pub async fn start_shift(&self, sess: &CourierSession) -> Shift {
        let resp = self
            .send_dpop(
                &sess.actor,
                &sess.session.session_token,
                reqwest::Method::POST,
                "/fleet/v1/shifts",
                Some(json!({})),
            )
            .await;
        assert_eq!(
            resp.status(),
            200,
            "start shift failed: {}",
            resp.text().await.unwrap()
        );
        let body: StartShiftResponse = resp.json().await.unwrap();
        body.shift
    }

    pub fn admin_events_url(&self, cursor: Option<i64>) -> String {
        match cursor {
            Some(c) => format!("{}/fleet/v1/admin/events?cursor={c}", self.base),
            None => format!("{}/fleet/v1/admin/events", self.base),
        }
    }
}

pub async fn json_value(resp: reqwest::Response) -> Value {
    let text = resp.text().await.unwrap();
    serde_json::from_str(&text).unwrap_or(Value::String(text))
}

pub fn now_ms() -> i64 {
    fleet_protocol::unix_millis() + CLOCK_OFFSET_MS.load(Ordering::SeqCst) as i64
}

pub fn sample_location(event_id: &str, seq: u64, observed_at: i64, lat: f64, lng: f64) -> Value {
    json!({
        "eventId": event_id,
        "seq": seq,
        "observedAt": observed_at,
        "lat": lat,
        "lng": lng,
        "accuracyMeters": 12.5
    })
}

pub fn location_batch(shift_id: &str, events: Vec<Value>) -> Value {
    json!({
        "batchId": generate_uuid_v4(),
        "shiftId": shift_id,
        "events": events
    })
}

pub fn error_code(value: &Value) -> &str {
    value.get("code").and_then(Value::as_str).unwrap_or("")
}
