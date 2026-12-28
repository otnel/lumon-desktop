mod common;

use common::*;
use fleet_protocol::tokens::{generate_uuid_v4, unix_secs};
use fleet_protocol::types::*;
use serde_json::{json, Value};

async fn send_join(env: &TestEnv, token: &str, dpop: &str, invite: &str) -> reqwest::Response {
    env.http
        .post(format!("{}/fleet/v1/join", env.base))
        .header("authorization", format!("DPoP {token}"))
        .header("dpop", dpop)
        .json(&json!({ "inviteToken": invite }))
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn clock_skew_boundary_accepts_within_60s_and_rejects_beyond_without_consuming_invite() {
    let env = TestEnv::start().await;
    let invite = env.create_invite(json!({})).await;
    let actor = env.new_actor("skew");
    let now = unix_secs();
    let htu = format!("{}/fleet/v1/join", env.base);
    let fresh_proof = |iat: i64, token: &str| {
        actor
            .key
            .sign_dpop_for_token("POST", &htu, iat, &generate_uuid_v4(), token)
    };

    // Credential iat 61s in the future -> rejected (with nbf kept valid).
    let mut claims = env.claims_for(&actor, "fleet:join fleet:session");
    claims.nbf = Some(now);
    claims.iat = now + 61;
    let token = env.issuer_key.sign_credential(&claims);
    let resp = send_join(&env, &token, &fresh_proof(now, &token), &invite.token).await;
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "invalid_iat");

    // Credential nbf 61s in the future -> rejected.
    let mut claims = env.claims_for(&actor, "fleet:join fleet:session");
    claims.nbf = Some(now + 61);
    let token = env.issuer_key.sign_credential(&claims);
    let resp = send_join(&env, &token, &fresh_proof(now, &token), &invite.token).await;
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "token_not_yet_valid");

    // Credential expired 61s ago (beyond the 60s skew) -> rejected.
    let mut claims = env.claims_for(&actor, "fleet:join fleet:session");
    claims.nbf = Some(now - 200);
    claims.iat = now - 200;
    claims.exp = now - 61;
    let token = env.issuer_key.sign_credential(&claims);
    let resp = send_join(&env, &token, &fresh_proof(now, &token), &invite.token).await;
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "token_expired");

    // DPoP iat too old / too far in the future -> rejected.
    let token = env.credential(&actor, "fleet:join fleet:session");
    for bad_iat in [now - 61, now + 61] {
        let proof = actor
            .key
            .sign_dpop_for_token("POST", &htu, bad_iat, &generate_uuid_v4(), &token);
        let resp = send_join(&env, &token, &proof, &invite.token).await;
        assert_eq!(resp.status(), 401);
        assert_eq!(error_code(&json_value(resp).await), "dpop_iat_invalid");
    }

    // None of the rejected attempts consumed the one-time invite.
    // Within the 60s skew (iat/nbf 50s old, DPoP 50s old) the join still succeeds.
    let mut claims = env.claims_for(&actor, "fleet:join fleet:session");
    claims.nbf = Some(now - 50);
    claims.iat = now - 50;
    let token = env.issuer_key.sign_credential(&claims);
    let proof = fresh_proof(now - 50, &token);
    let resp = send_join(&env, &token, &proof, &invite.token).await;
    assert_eq!(resp.status(), 200, "within-skew join should succeed");
}

#[tokio::test]
async fn offline_mobile_retry_after_session_renewal_is_idempotent() {
    let env = TestEnv::start().await;
    let sess = env.login("offline-retry").await;
    let shift = env.start_shift(&sess).await;
    let now = now_ms();

    let batch = location_batch(
        &shift.id,
        vec![
            sample_location(&generate_uuid_v4(), 1, now - 2_000, 9.93, -84.08),
            sample_location(&generate_uuid_v4(), 2, now - 1_000, 9.94, -84.09),
        ],
    );
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(batch.clone()),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let first: LocationBatchAck = resp.json().await.unwrap();
    assert_eq!(first.accepted.len(), 2);
    assert_eq!(first.last_accepted_seq, 2);

    let me_before: MeResponse = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::GET,
            "/fleet/v1/me",
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let latest_before = me_before.latest_location.clone().unwrap();
    let trail_before: LocationTrailResponse = env
        .admin(
            reqwest::Method::GET,
            &format!("/fleet/v1/admin/couriers/{}/trail", sess.join.member_id),
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(trail_before.samples.len(), 2);
    let events_before = admin_location_events(&env, &sess.join.member_id).await;

    // The mobile was offline; after reconnecting it renews its session (which
    // revokes the old one) and replays the exact same queued batch with a fresh
    // DPoP proof. Duplicate ACK, no duplicate application or events.
    let renewed_resp = env.open_session(&sess.actor).await;
    assert_eq!(renewed_resp.status(), 200);
    let renewed: SessionResponse = renewed_resp.json().await.unwrap();
    let resp = env
        .send_dpop(
            &sess.actor,
            &renewed.session_token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(batch),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let retried: LocationBatchAck = resp.json().await.unwrap();
    assert!(retried.accepted.is_empty());
    assert_eq!(retried.duplicate, first.accepted);
    assert_eq!(retried.last_accepted_seq, first.last_accepted_seq);

    let me_after: MeResponse = env
        .send_dpop(
            &sess.actor,
            &renewed.session_token,
            reqwest::Method::GET,
            "/fleet/v1/me",
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let latest_after = me_after.latest_location.unwrap();
    assert_eq!(latest_after.seq, latest_before.seq);
    assert_eq!(latest_after.lat, latest_before.lat);
    assert_eq!(latest_after.lng, latest_before.lng);
    assert_eq!(latest_after.observed_at, latest_before.observed_at);

    let trail_after: LocationTrailResponse = env
        .admin(
            reqwest::Method::GET,
            &format!("/fleet/v1/admin/couriers/{}/trail", sess.join.member_id),
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(trail_after.samples.len(), 2);
    let events_after = admin_location_events(&env, &sess.join.member_id).await;
    assert_eq!(
        events_after, events_before,
        "replaying a queued batch must not duplicate location.updated events"
    );
}

async fn admin_location_events(env: &TestEnv, member_id: &str) -> usize {
    let mut cursor = 0i64;
    let mut count = 0usize;
    loop {
        let resp = env
            .admin(
                reqwest::Method::GET,
                &format!("/fleet/v1/admin/events?cursor={cursor}&limit=500"),
                None,
            )
            .await;
        assert_eq!(resp.status(), 200);
        let page: Value = resp.json().await.unwrap();
        let events = page["events"].as_array().cloned().unwrap_or_default();
        if events.is_empty() {
            break;
        }
        for event in &events {
            if event["type"] == "location.updated"
                && event["payload"]["memberId"].as_str() == Some(member_id)
            {
                count += 1;
            }
            cursor = event["id"].as_i64().unwrap_or(cursor);
        }
        if events.len() < 500 {
            break;
        }
    }
    count
}
