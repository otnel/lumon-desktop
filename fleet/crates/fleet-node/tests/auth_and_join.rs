mod common;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use common::*;
use fleet_protocol::test_keys::EphemeralP256Key;
use fleet_protocol::tokens::{generate_uuid_v4, unix_secs};
use fleet_protocol::types::*;
use fleet_protocol::{Aud, CREDENTIAL_TYP};
use serde_json::json;
use std::time::Duration;

#[tokio::test]
async fn capabilities_is_public_and_minimal() {
    let env = TestEnv::start().await;
    let resp = env.public_get("/fleet/v1/capabilities").await;
    assert_eq!(resp.status(), 200);
    let body: Capabilities = resp.json().await.unwrap();
    assert_eq!(body.service, "lumon-fleet-node");
    assert_eq!(body.protocol, "fleet/v1");
    assert_eq!(body.node_id, NODE);
    assert_eq!(body.agency_id, AGENCY);
    assert_eq!(body.descriptor_epoch, 1);
    assert_eq!(body.limits.location_batch_events, 20);
    assert_eq!(body.limits.location_batch_bytes, 32 * 1024);
    assert_eq!(body.auth.credential_alg, "ES256");
    assert_eq!(body.auth.dpop_typ, "dpop+jwt");
    assert!(body.features.join && body.features.admin_live);

    let raw = env
        .public_get("/fleet/v1/capabilities")
        .await
        .text()
        .await
        .unwrap();
    let lower = raw.to_lowercase();
    for forbidden in ["jwks", "admintoken", "dbpath", "secret", "private"] {
        assert!(
            !lower.contains(forbidden),
            "capabilities leaked {forbidden}"
        );
    }

    let health = env.public_get("/healthz").await;
    assert_eq!(health.status(), 200);
    let health: HealthResponse = health.json().await.unwrap();
    assert_eq!(health.status, "ok");
    assert_eq!(health.service, "lumon-fleet-node");

    let missing = env.public_get("/fleet/v1/does-not-exist").await;
    assert_eq!(missing.status(), 404);
    assert_eq!(
        missing.headers().get("content-type").unwrap(),
        "application/problem+json"
    );
    let body: serde_json::Value = missing.json().await.unwrap();
    assert_eq!(error_code(&body), "not_found");
    assert!(body.get("requestId").is_some());
}

#[tokio::test]
async fn admin_requires_bearer_and_constant_contract() {
    let env = TestEnv::start().await;

    let resp = env
        .http
        .get(format!("{}/fleet/v1/admin/metrics", env.base))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);
    assert_eq!(
        resp.headers().get("content-type").unwrap(),
        "application/problem+json"
    );
    assert!(resp.headers().get("x-request-id").is_some());
    let body = json_value(resp).await;
    assert_eq!(error_code(&body), "admin_unauthorized");

    let resp = env
        .http
        .get(format!("{}/fleet/v1/admin/metrics", env.base))
        .bearer_auth("wrong-token")
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);

    let resp = env
        .http
        .get(format!("{}/fleet/v1/admin/metrics", env.base))
        .header("authorization", format!("DPoP {ADMIN_TOKEN}"))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);

    let resp = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/metrics", None)
        .await;
    assert_eq!(resp.status(), 200);
    let metrics: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(metrics["couriersTotal"], 0);

    // Admin API is disabled with 503 when no server token is configured.
    let env = TestEnv::start_with(|cfg, _| cfg.admin_token = None).await;
    let resp = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/metrics", None)
        .await;
    assert_eq!(resp.status(), 503);
    let body = json_value(resp).await;
    assert_eq!(error_code(&body), "admin_not_configured");
    let caps = env.public_get("/fleet/v1/capabilities").await;
    let caps: Capabilities = caps.json().await.unwrap();
    assert!(!caps.features.admin_http);
}

#[tokio::test]
async fn admin_delete_removes_invite_and_second_delete_is_not_found() {
    let env = TestEnv::start().await;
    let invite = env.create_invite(json!({"note": "delete me"})).await;
    let resp = env
        .admin(
            reqwest::Method::POST,
            &format!("/fleet/v1/admin/invites/{}/delete", invite.id),
            Some(json!({"reason": "duplicada"})),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let deleted: InviteDeleteResponse = resp.json().await.unwrap();
    assert_eq!(deleted.invite_id, invite.id);

    let resp = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/invites", None)
        .await;
    let list: InviteListResponse = resp.json().await.unwrap();
    assert!(list.invites.iter().all(|item| item.id != invite.id));

    let resp = env
        .admin(
            reqwest::Method::POST,
            &format!("/fleet/v1/admin/invites/{}/delete", invite.id),
            None,
        )
        .await;
    assert_eq!(resp.status(), 404);
    let body = json_value(resp).await;
    assert_eq!(error_code(&body), "invite_not_found");
}

#[tokio::test]
async fn invite_create_returns_qr_and_list_never_leaks_token() {
    let env = TestEnv::start().await;
    let invite = env.create_invite(json!({"note": "morning shift"})).await;
    assert_eq!(invite.token.len(), 43);
    assert!(invite.join_url.starts_with(&format!(
        "pymeshub://fleet/join?node={NODE}&token={}",
        invite.token
    )));
    assert!(invite
        .join_url
        .contains("&origin=http%3A%2F%2F127.0.0.1%3A"));
    assert!(invite.qr_svg.contains("<svg"));
    assert_eq!(invite.qr_modules.len(), invite.qr_size);
    assert!(invite
        .qr_modules
        .iter()
        .all(|row| row.len() == invite.qr_size));
    assert!(invite.expires_at - invite.created_at == 600_000);
    assert_eq!(invite.note.as_deref(), Some("morning shift"));

    let resp = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/invites", None)
        .await;
    assert_eq!(resp.status(), 200);
    let raw = resp.text().await.unwrap();
    assert!(
        !raw.contains(&invite.token),
        "invite token must only be returned once"
    );
    let body: InviteListResponse = serde_json::from_str(&raw).unwrap();
    assert_eq!(body.invites.len(), 1);
    assert_eq!(body.invites[0].status, "active");
    assert_eq!(body.invites[0].id, invite.id);
    assert_eq!(body.invites[0].consumed_at, None);

    // Token is random per invite and TTL is bounded.
    let second = env.create_invite(json!({"ttlSeconds": 60})).await;
    assert_ne!(second.token, invite.token);
    assert_eq!(second.expires_at - second.created_at, 60_000);
    let bad = env
        .admin(
            reqwest::Method::POST,
            "/fleet/v1/admin/invites",
            Some(json!({"ttlSeconds": 601})),
        )
        .await;
    assert_eq!(bad.status(), 400);
    assert_eq!(error_code(&json_value(bad).await), "invalid_ttl");
}

#[tokio::test]
async fn join_is_idempotent_and_invite_is_one_time() {
    let env = TestEnv::start().await;
    let invite = env.create_invite(json!({})).await;
    let actor = env.new_actor("idem");

    let first = env.join_actor(&actor, &invite.token).await;
    assert_eq!(first.status(), 200);
    let first_body: JoinResponse = first.json().await.unwrap();
    assert_eq!(first_body.status, "active");
    assert_eq!(first_body.agency_id, AGENCY);
    assert_eq!(first_body.node_id, NODE);
    assert_eq!(first_body.policy.max_batch_events, 20);

    let list: InviteListResponse = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/invites", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(list.invites[0].status, "consumed");
    assert_eq!(
        list.invites[0].consumed_by_member_id.as_deref(),
        Some(first_body.member_id.as_str())
    );

    // Retry with the same invite and a fresh DPoP proof returns the exact
    // same member and device instead of "invite consumed".
    let retry = env.join_actor(&actor, &invite.token).await;
    assert_eq!(retry.status(), 200);
    let retry_body: JoinResponse = retry.json().await.unwrap();
    assert_eq!(retry_body.member_id, first_body.member_id);
    assert_eq!(retry_body.device_id, first_body.device_id);
    assert_eq!(retry_body.joined_at, first_body.joined_at);

    // A different courier cannot redeem the consumed invite.
    let intruder = env.new_actor("intruder");
    let resp = env.join_actor(&intruder, &invite.token).await;
    assert_eq!(resp.status(), 409);
    assert_eq!(error_code(&json_value(resp).await), "invite_consumed");

    // Exact DPoP replay is rejected even with a valid credential/body.
    let other_invite = env.create_invite(json!({})).await;
    let actor2 = env.new_actor("replay");
    let credential = env.credential(&actor2, "fleet:join fleet:session");
    let path = "/fleet/v1/join";
    let proof = env.proof_for(&actor2, "POST", path, &credential);
    let send = || {
        env.http
            .post(format!("{}{}", env.base, path))
            .header("authorization", format!("DPoP {credential}"))
            .header("dpop", proof.clone())
            .json(&json!({"inviteToken": other_invite.token}))
            .send()
    };
    let resp = send().await.unwrap();
    assert_eq!(resp.status(), 200);
    let resp = send().await.unwrap();
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "dpop_replay");
}

#[tokio::test]
async fn invite_expiry_revocation_and_unknown_token() {
    let env = TestEnv::start().await;

    let actor = env.new_actor("unknown");
    let resp = env.join_actor(&actor, "not-a-real-invite-token").await;
    assert_eq!(resp.status(), 404);
    assert_eq!(error_code(&json_value(resp).await), "invite_not_found");

    let revoked = env.create_invite(json!({})).await;
    let resp = env
        .admin(
            reqwest::Method::POST,
            &format!("/fleet/v1/admin/invites/{}/revoke", revoked.id),
            Some(json!({"reason": "operator revoke"})),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let revoked_body: InviteRevokeResponse = resp.json().await.unwrap();
    assert_eq!(revoked_body.invite.status, "revoked");
    assert!(revoked_body.invite.revoked_at.is_some());

    let resp = env.join_actor(&actor, &revoked.token).await;
    assert_eq!(resp.status(), 403);
    assert_eq!(error_code(&json_value(resp).await), "invite_revoked");

    // Unknown and revoked attempts did not consume the invite; state remains.
    let list: InviteListResponse = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/invites", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(list.invites[0].status, "revoked");
    assert!(list.invites[0].consumed_at.is_none());

    // Short TTL expires; join returns 410 and does not consume.
    let expiring = env.create_invite(json!({"ttlSeconds": 1})).await;
    tokio::time::sleep(Duration::from_millis(1150)).await;
    let resp = env.join_actor(&actor, &expiring.token).await;
    assert_eq!(resp.status(), 410);
    assert_eq!(error_code(&json_value(resp).await), "invite_expired");

    // A consumed invite cannot be revoked.
    let used = env.create_invite(json!({})).await;
    let actor2 = env.new_actor("used");
    assert_eq!(env.join_actor(&actor2, &used.token).await.status(), 200);
    let resp = env
        .admin(
            reqwest::Method::POST,
            &format!("/fleet/v1/admin/invites/{}/revoke", used.id),
            None,
        )
        .await;
    assert_eq!(resp.status(), 409);
    assert_eq!(error_code(&json_value(resp).await), "invite_consumed");

    // DELETE alias with an empty body revokes a pending invite as well.
    let to_delete = env.create_invite(json!({})).await;
    let resp = env
        .admin(
            reqwest::Method::DELETE,
            &format!("/fleet/v1/admin/invites/{}", to_delete.id),
            None,
        )
        .await;
    assert_eq!(resp.status(), 200);
    let deleted: InviteRevokeResponse = resp.json().await.unwrap();
    assert_eq!(deleted.invite.status, "revoked");
    assert!(deleted.invite.revoked_at.is_some());
}

#[tokio::test]
async fn credential_verification_failures_do_not_consume_invite() {
    let env = TestEnv::start().await;
    let invite = env.create_invite(json!({})).await;
    let actor = env.new_actor("verify");
    let other_key = EphemeralP256Key::generate(None);

    let env_ref = &env;
    let actor_ref = &actor;
    let invite_token = invite.token.clone();
    let try_token = move |token: String| {
        let invite_token = invite_token.clone();
        async move {
            env_ref
                .send_dpop(
                    actor_ref,
                    &token,
                    reqwest::Method::POST,
                    "/fleet/v1/join",
                    Some(json!({"inviteToken": invite_token})),
                )
                .await
        }
    };

    // Valid signature but wrong issuer.
    let mut claims = env.claims_for(&actor, "fleet:join");
    claims.iss = "https://evil-issuer.test".into();
    let resp = try_token(env.issuer_key.sign_credential(&claims)).await;
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "invalid_issuer");

    // Wrong audience / tenant.
    let mut claims = env.claims_for(&actor, "fleet:join");
    claims.aud = Aud::One("fleet:agency-2:node-1".into());
    let resp = try_token(env.issuer_key.sign_credential(&claims)).await;
    assert_eq!(resp.status(), 403);
    assert_eq!(error_code(&json_value(resp).await), "invalid_audience");

    let mut claims = env.claims_for(&actor, "fleet:join");
    claims.agency_id = "agency-2".into();
    let resp = try_token(env.issuer_key.sign_credential(&claims)).await;
    assert_eq!(resp.status(), 403);
    assert_eq!(error_code(&json_value(resp).await), "cross_tenant");

    let mut claims = env.claims_for(&actor, "fleet:join");
    claims.node_id = "node-2".into();
    let resp = try_token(env.issuer_key.sign_credential(&claims)).await;
    assert_eq!(resp.status(), 403);
    assert_eq!(error_code(&json_value(resp).await), "cross_tenant");

    // Missing required scope.
    let claims = env.claims_for(&actor, "fleet:session");
    let resp = try_token(env.issuer_key.sign_credential(&claims)).await;
    assert_eq!(resp.status(), 403);
    assert_eq!(error_code(&json_value(resp).await), "insufficient_scope");

    // Confirmation thumbprint belongs to a different key than the DPoP proof.
    let mut claims = env.claims_for(&actor, "fleet:join");
    claims.cnf.jkt = other_key.thumbprint().to_string();
    let resp = try_token(env.issuer_key.sign_credential(&claims)).await;
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "cnf_mismatch");

    // Signed by an unknown key reusing the issuer kid.
    let rogue = EphemeralP256Key::generate(Some("issuer-test-1"));
    let claims = env.claims_for(&actor, "fleet:join");
    let resp = try_token(rogue.sign_credential(&claims)).await;
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "invalid_signature");

    // Embedded key URL header is rejected before signature checks.
    let claims = env.claims_for(&actor, "fleet:join");
    let header = json!({
        "alg": "ES256", "typ": CREDENTIAL_TYP, "kid": "issuer-test-1",
        "jku": "https://attacker.test/jwks.json"
    });
    let token = env
        .issuer_key
        .sign_raw_parts(&header, &serde_json::to_value(&claims).unwrap());
    let resp = try_token(token).await;
    assert_eq!(resp.status(), 401);
    assert_eq!(
        error_code(&json_value(resp).await),
        "embedded_key_not_allowed"
    );

    // alg=none with a dummy signature.
    let claims = env.claims_for(&actor, "fleet:join");
    let header_b64 = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&json!({"alg": "none", "typ": CREDENTIAL_TYP, "kid": "issuer-test-1"}))
            .unwrap(),
    );
    let payload_b64 = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap());
    let alg_none = format!(
        "{header_b64}.{payload_b64}.{}",
        URL_SAFE_NO_PAD.encode([0u8; 64])
    );
    let resp = try_token(alg_none).await;
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "unsupported_alg");

    // Wrong JOSE typ.
    let claims = env.claims_for(&actor, "fleet:join");
    let header = json!({"alg": "ES256", "typ": "JWT", "kid": "issuer-test-1"});
    let token = env
        .issuer_key
        .sign_raw_parts(&header, &serde_json::to_value(&claims).unwrap());
    let resp = try_token(token).await;
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "invalid_typ");

    // None of the failures consumed the invite; the legitimate join succeeds.
    let resp = env.join_actor(&actor, &invite.token).await;
    assert_eq!(resp.status(), 200);
}

#[tokio::test]
async fn dpop_binding_errors_and_session_lifecycle() {
    let env = TestEnv::start().await;
    let invite = env.create_invite(json!({})).await;
    let actor = env.new_actor("dpop");

    // Wrong htu.
    let credential = env.credential(&actor, "fleet:join fleet:session");
    let wrong_htu = format!("{}/fleet/v1/session", env.base);
    let proof = actor.key.sign_dpop_for_token(
        "POST",
        &wrong_htu,
        unix_secs(),
        &generate_uuid_v4(),
        &credential,
    );
    let resp = env
        .http
        .post(format!("{}/fleet/v1/join", env.base))
        .header("authorization", format!("DPoP {credential}"))
        .header("dpop", proof)
        .json(&json!({"inviteToken": invite.token}))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "dpop_htu_mismatch");

    // Wrong htm.
    let proof = actor.key.sign_dpop_for_token(
        "GET",
        &format!("{}/fleet/v1/join", env.base),
        unix_secs(),
        &generate_uuid_v4(),
        &credential,
    );
    let resp = env
        .http
        .post(format!("{}/fleet/v1/join", env.base))
        .header("authorization", format!("DPoP {credential}"))
        .header("dpop", proof)
        .json(&json!({"inviteToken": invite.token}))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "dpop_htm_mismatch");

    // Wrong DPoP typ.
    let dpop_payload = json!({
        "jti": generate_uuid_v4(),
        "htm": "POST",
        "htu": format!("{}/fleet/v1/join", env.base),
        "iat": unix_secs(),
    });
    let header = json!({
        "typ": "JWT",
        "alg": "ES256",
        "jwk": actor.key.public_jwk_value(false),
    });
    let proof = actor.key.sign_raw_parts(&header, &dpop_payload);
    let resp = env
        .http
        .post(format!("{}/fleet/v1/join", env.base))
        .header("authorization", format!("DPoP {credential}"))
        .header("dpop", proof)
        .json(&json!({"inviteToken": invite.token}))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "invalid_dpop_typ");

    // Missing proof.
    let resp = env
        .http
        .post(format!("{}/fleet/v1/join", env.base))
        .header("authorization", format!("DPoP {credential}"))
        .json(&json!({"inviteToken": invite.token}))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "missing_dpop_proof");

    // Valid join.
    let resp = env.join_actor(&actor, &invite.token).await;
    assert_eq!(resp.status(), 200);
    let join: JoinResponse = resp.json().await.unwrap();

    // Session endpoint requires the fleet:session scope.
    let join_only = env.credential(&actor, "fleet:join");
    let resp = env
        .send_dpop(
            &actor,
            &join_only,
            reqwest::Method::POST,
            "/fleet/v1/session",
            Some(json!({})),
        )
        .await;
    assert_eq!(resp.status(), 403);
    assert_eq!(error_code(&json_value(resp).await), "insufficient_scope");

    // Valid session.
    let resp = env.open_session(&actor).await;
    assert_eq!(resp.status(), 200);
    let session: SessionResponse = resp.json().await.unwrap();
    assert_eq!(session.member_id, join.member_id);
    assert_eq!(session.device_id, join.device_id);
    assert!(session.expires_at <= session.credential_expires_at);
    assert!(session.expires_at - session.server_time <= 300_000);

    // Session token cannot be used with another device key, even though the
    // DPoP proof itself is valid and bound via ath.
    let other = env.new_actor("other-device");
    let proof = other.key.sign_dpop_for_token(
        "GET",
        &format!("{}/fleet/v1/me", env.base),
        unix_secs(),
        &generate_uuid_v4(),
        &session.session_token,
    );
    let resp = env
        .http
        .get(format!("{}/fleet/v1/me", env.base))
        .header("authorization", format!("DPoP {}", session.session_token))
        .header("dpop", proof)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "dpop_binding_mismatch");

    // A new session rotates the previous one for that device.
    let resp = env.open_session(&actor).await;
    assert_eq!(resp.status(), 200);
    let second: SessionResponse = resp.json().await.unwrap();
    assert_ne!(second.session_token, session.session_token);
    let resp = env
        .send_dpop(
            &actor,
            &session.session_token,
            reqwest::Method::GET,
            "/fleet/v1/me",
            None,
        )
        .await;
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "session_invalid");

    // The new session works and returns only this courier's own data.
    let resp = env
        .send_dpop(
            &actor,
            &second.session_token,
            reqwest::Method::GET,
            "/fleet/v1/me",
            None,
        )
        .await;
    assert_eq!(resp.status(), 200);
    let me: MeResponse = resp.json().await.unwrap();
    assert_eq!(me.member.id, join.member_id);
    assert_eq!(me.device.id, join.device_id);
    assert_eq!(me.device.key_thumbprint, actor.key.thumbprint());
    assert!(me.active_shift.is_none());

    // Unjoined actor with a valid session-scoped credential gets no session.
    let stranger = env.new_actor("stranger");
    let resp = env.open_session(&stranger).await;
    assert_eq!(resp.status(), 403);
    assert_eq!(error_code(&json_value(resp).await), "membership_required");

    // Courier session token cannot authorize admin routes.
    let resp = env
        .send_dpop(
            &actor,
            &second.session_token,
            reqwest::Method::GET,
            "/fleet/v1/admin/metrics",
            None,
        )
        .await;
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "admin_unauthorized");
}

#[tokio::test]
async fn courier_revocation_blocks_sessions_rejoin_and_clears_location() {
    let env = TestEnv::start().await;
    let sess = env.login("revoke").await;
    let shift = env.start_shift(&sess).await;
    let now = now_ms();
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(location_batch(
                &shift.id,
                vec![sample_location(
                    &generate_uuid_v4(),
                    1,
                    now - 1000,
                    9.93,
                    -84.08,
                )],
            )),
        )
        .await;
    assert_eq!(resp.status(), 200);

    let resp = env
        .admin(
            reqwest::Method::POST,
            &format!("/fleet/v1/admin/couriers/{}/revoke", sess.join.member_id),
            Some(json!({"reason": "policy"})),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let body: CourierRevokeResponse = resp.json().await.unwrap();
    assert_eq!(body.courier.member.status, "revoked");
    assert!(body.courier.member.revoked_at.is_some());
    assert!(body.courier.active_shift.is_none());
    assert!(body.courier.latest_location.is_none());
    assert!(body.courier.devices.iter().all(|d| d.revoked_at.is_some()));

    // Existing session stops working.
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::GET,
            "/fleet/v1/me",
            None,
        )
        .await;
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "session_invalid");

    // Opening a new session with a still-valid credential is refused.
    let resp = env.open_session(&sess.actor).await;
    assert_eq!(resp.status(), 403);
    assert_eq!(error_code(&json_value(resp).await), "member_revoked");

    // Re-joining with a fresh invite is refused for a revoked member.
    let fresh = env.create_invite(json!({})).await;
    let resp = env.join_actor(&sess.actor, &fresh.token).await;
    assert_eq!(resp.status(), 403);
    assert_eq!(error_code(&json_value(resp).await), "member_revoked");

    // Revocation is idempotent.
    let resp = env
        .admin(
            reqwest::Method::PATCH,
            &format!("/fleet/v1/admin/couriers/{}", sess.join.member_id),
            Some(json!({"status": "revoked"})),
        )
        .await;
    assert_eq!(resp.status(), 200);

    // Unsupported PATCH status.
    let resp = env
        .admin(
            reqwest::Method::PATCH,
            &format!("/fleet/v1/admin/couriers/{}", sess.join.member_id),
            Some(json!({"status": "active"})),
        )
        .await;
    assert_eq!(resp.status(), 400);
}

#[tokio::test]
async fn courier_delete_requires_revocation_and_removes_record_and_children() {
    let env = TestEnv::start().await;
    let sess = env.login("delete").await;
    let shift = env.start_shift(&sess).await;

    // An incident tied to the member and shift must survive deletion with its
    // member and shift references cleared (ON DELETE SET NULL).
    let resp = env
        .admin(
            reqwest::Method::POST,
            "/fleet/v1/admin/incidents",
            Some(json!({
                "shiftId": shift.id,
                "severity": "low",
                "category": "followup",
                "description": "preserved after courier delete"
            })),
        )
        .await;
    assert_eq!(resp.status(), 201);
    let incident: Incident = resp.json().await.unwrap();
    assert_eq!(incident.member_id.as_deref(), Some(sess.join.member_id.as_str()));

    let delete_path = format!(
        "/fleet/v1/admin/couriers/{}/delete",
        sess.join.member_id
    );
    // An active courier cannot be deleted without revoking first.
    let resp = env
        .admin(
            reqwest::Method::POST,
            &delete_path,
            Some(json!({"reason": "cleanup"})),
        )
        .await;
    assert_eq!(resp.status(), 409);
    assert_eq!(error_code(&json_value(resp).await), "member_active");

    // Revoke closes access; deletion then removes the record permanently.
    let resp = env
        .admin(
            reqwest::Method::POST,
            &format!("/fleet/v1/admin/couriers/{}/revoke", sess.join.member_id),
            Some(json!({"reason": "policy"})),
        )
        .await;
    assert_eq!(resp.status(), 200);

    let resp = env
        .admin(
            reqwest::Method::POST,
            &delete_path,
            Some(json!({"reason": "cleanup"})),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let deleted: CourierDeleteResponse = resp.json().await.unwrap();
    assert_eq!(deleted.member_id, sess.join.member_id);
    assert!(deleted.server_time > 0);

    // The roster and metrics no longer count the deleted courier or its data.
    let roster: CourierListResponse = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/couriers", None)
        .await
        .json()
        .await
        .unwrap();
    assert!(roster.couriers.is_empty());
    let metrics: Metrics = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/metrics", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(metrics.couriers_total, 0);
    assert_eq!(metrics.couriers_active, 0);
    assert_eq!(metrics.couriers_revoked, 0);
    assert_eq!(metrics.active_shifts, 0);

    // Deleting a missing record is a 404, not a silent success.
    let resp = env
        .admin(
            reqwest::Method::POST,
            &delete_path,
            Some(json!({"reason": "again"})),
        )
        .await;
    assert_eq!(resp.status(), 404);
    assert_eq!(error_code(&json_value(resp).await), "member_not_found");

    // Incident history remains, detached from the removed member and shift.
    let incidents: IncidentListResponse = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/incidents", None)
        .await
        .json()
        .await
        .unwrap();
    let kept = incidents
        .incidents
        .iter()
        .find(|item| item.id == incident.id)
        .expect("incident preserved");
    assert_eq!(kept.description, "preserved after courier delete");
    assert!(kept.member_id.is_none());
    assert!(kept.shift_id.is_none());

    // Audit and durable event feed record the permanent deletion with reason.
    let audit: AuditListResponse = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/audit?limit=500", None)
        .await
        .json()
        .await
        .unwrap();
    let audit_row = audit
        .events
        .iter()
        .find(|event| event.action == "member.deleted")
        .expect("member.deleted audit row");
    assert_eq!(audit_row.target_id.as_deref(), Some(sess.join.member_id.as_str()));
    assert_eq!(audit_row.reason.as_deref(), Some("cleanup"));
    let events: EventsResponse = env
        .admin(
            reqwest::Method::GET,
            "/fleet/v1/admin/events?types=member.deleted",
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(events.events.len(), 1);
    assert_eq!(events.events[0].kind, "member.deleted");

    // Removing the pairwise-sub record lets the same courier rejoin with a
    // fresh invitation; revocation alone kept the membership permanently shut.
    let fresh = env.create_invite(json!({})).await;
    let resp = env.join_actor(&sess.actor, &fresh.token).await;
    assert_eq!(resp.status(), 200);
    let rejoined: JoinResponse = resp.json().await.unwrap();
    assert_ne!(rejoined.member_id, sess.join.member_id);
}
