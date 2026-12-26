mod common;

use common::*;
use fleet_protocol::test_keys::EphemeralP256Key;
use fleet_protocol::tokens::generate_uuid_v4;
use fleet_protocol::types::*;
use serde_json::json;

#[tokio::test]
async fn admin_trail_returns_only_the_rolling_ten_minute_window() {
    let env = TestEnv::start().await;
    let sess = env.login("trail").await;
    let shift = env.start_shift(&sess).await;
    let now = now_ms();
    let fresh = generate_uuid_v4();
    let stale = generate_uuid_v4();
    let batch = location_batch(
        &shift.id,
        vec![
            sample_location(&fresh, 1, now - 30_000, 9.93, -84.08),
            sample_location(&stale, 2, now - 11 * 60_000, 9.94, -84.09),
        ],
    );
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(batch),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let resp = env
        .admin(
            reqwest::Method::GET,
            &format!("/fleet/v1/admin/couriers/{}/trail", sess.join.member_id),
            None,
        )
        .await;
    assert_eq!(resp.status(), 200);
    let trail: LocationTrailResponse = resp.json().await.unwrap();
    assert_eq!(trail.window_seconds, 600);
    assert_eq!(trail.samples.len(), 1);
    assert_eq!(trail.samples[0].lat, 9.93);
    assert!(trail.samples.iter().all(|sample| sample.seq == 1));
}

#[tokio::test]
async fn shift_lifecycle_latest_only_ordering_and_dedupe() {
    let env = TestEnv::start().await;
    let sess = env.login("loc").await;
    let shift = env.start_shift(&sess).await;
    assert_eq!(shift.status, "active");
    assert_eq!(shift.member_id, sess.join.member_id);
    assert_eq!(shift.device_id, sess.join.device_id);

    // Starting again resumes the same active shift (one active per member).
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/shifts",
            Some(json!({})),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let resumed: StartShiftResponse = resp.json().await.unwrap();
    assert!(resumed.resumed);
    assert_eq!(resumed.shift.id, shift.id);

    let now = now_ms();
    let e1 = generate_uuid_v4();
    let e2 = generate_uuid_v4();
    let e3 = generate_uuid_v4();

    // seq 10, 12, 11: the last one is accepted but is older than the latest
    // (seq 12), so it must not replace the current map position.
    let batch = location_batch(
        &shift.id,
        vec![
            sample_location(&e1, 10, now - 5_000, 9.9300, -84.0800),
            sample_location(&e2, 12, now - 2_000, 9.9400, -84.0900),
            sample_location(&e3, 11, now - 1_000, 9.9100, -84.0700),
        ],
    );
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(batch),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let ack: LocationBatchAck = resp.json().await.unwrap();
    assert_eq!(ack.accepted, vec![e1.clone(), e2.clone(), e3.clone()]);
    assert!(ack.duplicate.is_empty());
    assert!(ack.rejected.is_empty());
    assert_eq!(ack.last_accepted_seq, 12);
    assert!(ack.server_time > 0);

    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::GET,
            "/fleet/v1/me",
            None,
        )
        .await;
    let me: MeResponse = resp.json().await.unwrap();
    let latest = me.latest_location.unwrap();
    assert_eq!(latest.seq, 12);
    assert_eq!(latest.lat, 9.9400);
    assert_eq!(latest.lng, -84.0900);
    assert_eq!(latest.shift_id, shift.id);
    assert_eq!(latest.observed_at, now - 2_000);
    assert!(latest.received_at >= now);

    // Duplicate eventId with identical payload -> duplicate ACK, no re-apply.
    // Same seq=12 with a newer observedAt -> accepted and applied.
    // Old seq=5 -> accepted but never replaces the latest position.
    let e4 = generate_uuid_v4();
    let e5 = generate_uuid_v4();
    let batch2 = location_batch(
        &shift.id,
        vec![
            sample_location(&e2, 12, now - 2_000, 9.9400, -84.0900),
            sample_location(&e4, 12, now - 500, 9.9500, -84.1000),
            sample_location(&e5, 5, now - 100, 9.0000, -84.0000),
        ],
    );
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(batch2),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let ack: LocationBatchAck = resp.json().await.unwrap();
    assert_eq!(ack.accepted, vec![e4.clone(), e5.clone()]);
    assert_eq!(ack.duplicate, vec![e2.clone()]);
    assert!(ack.rejected.is_empty());
    // e4 kept seq 12; e5 had a lower seq, so lastAcceptedSeq stays 12.
    assert_eq!(ack.last_accepted_seq, 12);

    let me: MeResponse = env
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
    let latest = me.latest_location.unwrap();
    assert_eq!(latest.seq, 12);
    assert_eq!(latest.lat, 9.9500);
    assert_eq!(latest.observed_at, now - 500);

    // Duplicate within one batch.
    let e6 = generate_uuid_v4();
    let batch3 = location_batch(
        &shift.id,
        vec![
            sample_location(&e6, 13, now, 9.96, -84.11),
            sample_location(&e6, 13, now, 9.96, -84.11),
        ],
    );
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(batch3),
        )
        .await;
    let ack: LocationBatchAck = resp.json().await.unwrap();
    assert_eq!(ack.accepted, vec![e6.clone()]);
    assert_eq!(ack.duplicate, vec![e6.clone()]);
    assert_eq!(ack.last_accepted_seq, 13);

    // Same eventId with different content is a 409 and the whole batch rolls
    // back (including otherwise-new events).
    let e7 = generate_uuid_v4();
    let conflicting = location_batch(
        &shift.id,
        vec![
            sample_location(&e7, 20, now, 9.97, -84.12),
            sample_location(&e6, 99, now, 9.99, -84.99),
        ],
    );
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(conflicting),
        )
        .await;
    assert_eq!(resp.status(), 409);
    let body = json_value(resp).await;
    assert_eq!(error_code(&body), "idempotency_conflict");

    // e7 was rolled back with the conflicting batch, so sending it alone is
    // accepted (not duplicate), and the latest stayed at e6's position.
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(location_batch(
                &shift.id,
                vec![sample_location(&e7, 20, now, 9.97, -84.12)],
            )),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let ack: LocationBatchAck = resp.json().await.unwrap();
    assert_eq!(ack.accepted, vec![e7.clone()]);
    assert_eq!(ack.last_accepted_seq, 20);

    let me: MeResponse = env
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
    assert_eq!(me.latest_location.unwrap().lat, 9.97);

    // Ending clears latest location, is idempotent, and blocks batches.
    let end_path = format!("/fleet/v1/shifts/{}/end", shift.id);
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            &end_path,
            None,
        )
        .await;
    assert_eq!(resp.status(), 200);
    let ended: EndShiftResponse = resp.json().await.unwrap();
    assert_eq!(ended.shift.status, "ended");
    assert!(ended.shift.ended_at.is_some());

    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            &end_path,
            None,
        )
        .await;
    assert_eq!(resp.status(), 200);
    let ended_again: EndShiftResponse = resp.json().await.unwrap();
    assert_eq!(ended_again.shift.ended_at, ended.shift.ended_at);

    let me: MeResponse = env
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
    assert!(me.active_shift.is_none());
    assert!(me.latest_location.is_none());

    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(location_batch(
                &shift.id,
                vec![sample_location(&generate_uuid_v4(), 21, now, 9.98, -84.13)],
            )),
        )
        .await;
    assert_eq!(resp.status(), 409);
    assert_eq!(error_code(&json_value(resp).await), "shift_not_active");

    // A new shift starts clean and gets its own id.
    let next = env.start_shift(&sess).await;
    assert_ne!(next.id, shift.id);
    assert_eq!(next.last_accepted_seq, 0);
}

#[tokio::test]
async fn location_batch_limits_validation_and_ownership() {
    let env = TestEnv::start().await;
    let sess = env.login("limits").await;
    let shift = env.start_shift(&sess).await;
    let token = &sess.session.session_token;
    let now = now_ms();

    // 21 events > max 20.
    let events: Vec<_> = (0..21)
        .map(|i| sample_location(&generate_uuid_v4(), i + 1, now - 1000, 9.93, -84.08))
        .collect();
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(location_batch(&shift.id, events)),
        )
        .await;
    assert_eq!(resp.status(), 413);
    assert_eq!(
        error_code(&json_value(resp).await),
        "too_many_location_events"
    );

    // Exactly 20 is accepted.
    let events: Vec<_> = (0..20)
        .map(|i| sample_location(&generate_uuid_v4(), i + 1, now - 1000, 9.93, -84.08))
        .collect();
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(location_batch(&shift.id, events)),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let ack: LocationBatchAck = resp.json().await.unwrap();
    assert_eq!(ack.accepted.len(), 20);
    assert_eq!(ack.last_accepted_seq, 20);

    // Empty batch rejected.
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(location_batch(&shift.id, vec![])),
        )
        .await;
    assert_eq!(resp.status(), 400);
    assert_eq!(error_code(&json_value(resp).await), "empty_location_batch");

    // > 32 KiB raw body rejected with 413 before parsing.
    let big = json!({
        "batchId": generate_uuid_v4(),
        "shiftId": shift.id,
        "events": [sample_location(&generate_uuid_v4(), 100, now - 500, 9.93, -84.08)],
        "padding": "x".repeat(33_000),
    });
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(big),
        )
        .await;
    assert_eq!(resp.status(), 413);
    assert_eq!(
        error_code(&json_value(resp).await),
        "location_batch_too_large"
    );

    // Per-event validation: bad events are listed in `rejected`, valid events
    // in the same batch still proceed.
    let valid_id = generate_uuid_v4();
    let bad_lat = generate_uuid_v4();
    let bad_lng = generate_uuid_v4();
    let bad_acc = generate_uuid_v4();
    let bad_future = generate_uuid_v4();
    let bad_old = generate_uuid_v4();
    let too_long_id = "x".repeat(129);
    let batch = location_batch(
        &shift.id,
        vec![
            json!({"eventId": too_long_id, "seq": 21, "observedAt": now, "lat": 9.93, "lng": -84.08, "accuracyMeters": 10}),
            json!({"eventId": bad_lat, "seq": 22, "observedAt": now, "lat": 91.0, "lng": -84.08, "accuracyMeters": 10}),
            json!({"eventId": bad_lng, "seq": 23, "observedAt": now, "lat": 9.9, "lng": 181.0, "accuracyMeters": 10}),
            json!({"eventId": bad_acc, "seq": 24, "observedAt": now, "lat": 9.9, "lng": -84.0, "accuracyMeters": 250}),
            json!({"eventId": bad_future, "seq": 25, "observedAt": now + 120_000, "lat": 9.9, "lng": -84.0, "accuracyMeters": 10}),
            json!({"eventId": bad_old, "seq": 26, "observedAt": now - 11 * 60_000, "lat": 9.9, "lng": -84.0, "accuracyMeters": 10}),
            sample_location(&valid_id, 30, now - 300, 9.935, -84.085),
        ],
    );
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(batch),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let ack: LocationBatchAck = resp.json().await.unwrap();
    assert_eq!(ack.accepted, vec![valid_id.clone()]);
    assert_eq!(ack.rejected.len(), 6);
    let codes: std::collections::HashMap<_, _> = ack
        .rejected
        .iter()
        .map(|r| (r.event_id.clone(), r.code.clone()))
        .collect();
    // The rejected ids are keyed by their (possibly truncated) eventId.
    assert_eq!(codes[&"x".repeat(129)], "invalid_event_id");
    assert_eq!(codes[&bad_lat], "invalid_latitude");
    assert_eq!(codes[&bad_lng], "invalid_longitude");
    assert_eq!(codes[&bad_acc], "invalid_accuracy");
    assert_eq!(codes[&bad_future], "observed_in_future");
    assert_eq!(codes[&bad_old], "observed_too_old");
    assert_eq!(ack.last_accepted_seq, 30);

    // A valid event id with an empty id is rejected as invalid_event_id.
    let batch = location_batch(
        &shift.id,
        vec![
            json!({"eventId": "", "seq": 31, "observedAt": now, "lat": 9.9, "lng": -84.0, "accuracyMeters": 10}),
        ],
    );
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(batch),
        )
        .await;
    let ack: LocationBatchAck = resp.json().await.unwrap();
    assert_eq!(ack.rejected[0].code, "invalid_event_id");

    // Random shift id and another courier's shift both fail closed.
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(location_batch(
                &generate_uuid_v4(),
                vec![sample_location(&generate_uuid_v4(), 40, now, 9.9, -84.0)],
            )),
        )
        .await;
    assert_eq!(resp.status(), 409);
    assert_eq!(error_code(&json_value(resp).await), "shift_not_active");

    let other = env.login("other-shift").await;
    let other_shift = env.start_shift(&other).await;
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(location_batch(
                &other_shift.id,
                vec![sample_location(&generate_uuid_v4(), 41, now, 9.9, -84.0)],
            )),
        )
        .await;
    assert_eq!(resp.status(), 409);

    // Ending someone else's shift looks like not found.
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            &format!("/fleet/v1/shifts/{}/end", other_shift.id),
            None,
        )
        .await;
    assert_eq!(resp.status(), 404);

    // No Authorization at all.
    let resp = env
        .http
        .post(format!("{}/fleet/v1/locations/batch", env.base))
        .json(&location_batch(
            &shift.id,
            vec![sample_location(&generate_uuid_v4(), 50, now, 9.9, -84.0)],
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);
    assert_eq!(error_code(&json_value(resp).await), "missing_authorization");

    // Re-joining the same member with a new device key creates a new device
    // epoch; the active shift still belongs to the old device epoch.
    let new_device = CourierActor {
        sub: sess.actor.sub.clone(),
        key: EphemeralP256Key::generate(None),
    };
    let invite = env.create_invite(json!({})).await;
    let resp = env.join_actor(&new_device, &invite.token).await;
    assert_eq!(resp.status(), 200);
    let rejoin: JoinResponse = resp.json().await.unwrap();
    assert_eq!(rejoin.member_id, sess.join.member_id);
    assert_ne!(rejoin.device_id, sess.join.device_id);
    let resp = env.open_session(&new_device).await;
    assert_eq!(resp.status(), 200);
    let new_session: SessionResponse = resp.json().await.unwrap();
    let resp = env
        .send_dpop(
            &new_device,
            &new_session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(location_batch(
                &shift.id,
                vec![sample_location(&generate_uuid_v4(), 60, now, 9.91, -84.01)],
            )),
        )
        .await;
    assert_eq!(resp.status(), 409);
    assert_eq!(error_code(&json_value(resp).await), "shift_device_mismatch");
}

#[tokio::test]
async fn incidents_workflow_validation_and_audit_privacy() {
    let env = TestEnv::start().await;
    let sess = env.login("incidents").await;
    let other = env.login("other-incidents").await;
    let shift = env.start_shift(&sess).await;
    let token = &sess.session.session_token;

    // Validation failures.
    for bad in [
        json!({"severity": "urgent", "category": "safety", "description": "x"}),
        json!({"severity": "high", "category": "", "description": "x"}),
        json!({"severity": "high", "category": "safety", "description": ""}),
        json!({"severity": "high", "category": "safety", "description": "x", "lat": 9.9}),
        json!({"severity": "high", "category": "safety", "description": "x", "lat": 9.9, "lng": -84.0, "accuracyMeters": 500.0}),
    ] {
        let resp = env
            .send_dpop(
                &sess.actor,
                token,
                reqwest::Method::POST,
                "/fleet/v1/incidents",
                Some(bad),
            )
            .await;
        assert_eq!(resp.status(), 400, "expected validation failure");
    }

    // Minimal incident (no location).
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            "/fleet/v1/incidents",
            Some(json!({
                "severity": "medium",
                "category": "mechanical",
                "description": "Rear tire flat near the market"
            })),
        )
        .await;
    assert_eq!(resp.status(), 201);
    let incident: Incident = resp.json().await.unwrap();
    assert_eq!(
        incident.member_id.as_deref(),
        Some(sess.join.member_id.as_str())
    );
    assert_eq!(incident.status, "open");
    assert_eq!(incident.created_by, sess.join.member_id);
    assert!(incident.lat.is_none());

    // Incident with active shift and explicit optional location.
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            "/fleet/v1/incidents",
            Some(json!({
                "shiftId": shift.id,
                "severity": "critical",
                "category": "safety",
                "description": "Accident witness report",
                "lat": 9.933,
                "lng": -84.083,
                "accuracyMeters": 15.0
            })),
        )
        .await;
    assert_eq!(resp.status(), 201);
    let with_loc: Incident = resp.json().await.unwrap();
    assert_eq!(with_loc.shift_id.as_deref(), Some(shift.id.as_str()));
    assert_eq!(with_loc.lat, Some(9.933));

    // Body cannot select another member: memberId is ignored/derived from session.
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            "/fleet/v1/incidents",
            Some(json!({
                "memberId": other.join.member_id,
                "severity": "low",
                "category": "other",
                "description": "spoof attempt"
            })),
        )
        .await;
    assert_eq!(resp.status(), 201);
    let spoof: Incident = resp.json().await.unwrap();
    assert_eq!(
        spoof.member_id.as_deref(),
        Some(sess.join.member_id.as_str())
    );

    // Referencing another courier's shift is rejected, not leaked.
    let other_shift = env.start_shift(&other).await;
    let resp = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::POST,
            "/fleet/v1/incidents",
            Some(json!({
                "shiftId": other_shift.id,
                "severity": "low",
                "category": "other",
                "description": "wrong shift"
            })),
        )
        .await;
    assert_eq!(resp.status(), 404);
    assert_eq!(error_code(&json_value(resp).await), "shift_not_found");

    // Courier only lists their own incidents.
    let mine: IncidentListResponse = env
        .send_dpop(
            &sess.actor,
            token,
            reqwest::Method::GET,
            "/fleet/v1/incidents",
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(mine.incidents.len(), 3);
    assert!(mine
        .incidents
        .iter()
        .all(|i| i.member_id.as_deref() == Some(sess.join.member_id.as_str())));
    let theirs: IncidentListResponse = env
        .send_dpop(
            &other.actor,
            &other.session.session_token,
            reqwest::Method::GET,
            "/fleet/v1/incidents",
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert!(theirs.incidents.is_empty());

    // Admin list and filter.
    let all: IncidentListResponse = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/incidents", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(all.incidents.len(), 3);
    let filtered: IncidentListResponse = env
        .admin(
            reqwest::Method::GET,
            "/fleet/v1/admin/incidents?status=open",
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(filtered.incidents.len(), 3);
    let bad_filter = env
        .admin(
            reqwest::Method::GET,
            "/fleet/v1/admin/incidents?status=bogus",
            None,
        )
        .await;
    assert_eq!(bad_filter.status(), 400);

    // Admin create (member optional).
    let resp = env
        .admin(
            reqwest::Method::POST,
            "/fleet/v1/admin/incidents",
            Some(json!({
                "memberId": sess.join.member_id,
                "severity": "low",
                "category": "admin-followup",
                "description": "Follow up created by dispatch"
            })),
        )
        .await;
    assert_eq!(resp.status(), 201);
    let admin_incident: Incident = resp.json().await.unwrap();
    assert_eq!(admin_incident.created_by, "admin");
    assert_eq!(
        admin_incident.member_id.as_deref(),
        Some(sess.join.member_id.as_str())
    );

    // Triage transitions.
    let patch_path = format!("/fleet/v1/admin/incidents/{}", incident.id);
    let resp = env
        .admin(
            reqwest::Method::PATCH,
            &patch_path,
            Some(json!({"status": "acknowledged", "reason": "dispatcher saw it"})),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let ack: Incident = resp.json().await.unwrap();
    assert_eq!(ack.status, "acknowledged");
    assert!(ack.resolved_at.is_none());

    let resp = env
        .admin(
            reqwest::Method::PATCH,
            &patch_path,
            Some(json!({"status": "in_progress", "severity": "high"})),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let prog: Incident = resp.json().await.unwrap();
    assert_eq!(prog.severity, "high");

    let resp = env
        .admin(
            reqwest::Method::PATCH,
            &patch_path,
            Some(json!({"status": "resolved"})),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let resolved: Incident = resp.json().await.unwrap();
    assert_eq!(resolved.status, "resolved");
    assert!(resolved.resolved_at.is_some());

    // resolved -> acknowledged is not a valid transition.
    let resp = env
        .admin(
            reqwest::Method::PATCH,
            &patch_path,
            Some(json!({"status": "acknowledged"})),
        )
        .await;
    assert_eq!(resp.status(), 409);
    assert_eq!(error_code(&json_value(resp).await), "invalid_transition");

    // Reopen is allowed and clears resolvedAt.
    let resp = env
        .admin(
            reqwest::Method::PATCH,
            &patch_path,
            Some(json!({"status": "open", "reason": "reopened"})),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let reopened: Incident = resp.json().await.unwrap();
    assert_eq!(reopened.status, "open");
    assert!(reopened.resolved_at.is_none());

    // Empty patch, invalid id, invalid status value.
    let resp = env
        .admin(reqwest::Method::PATCH, &patch_path, Some(json!({})))
        .await;
    assert_eq!(resp.status(), 400);
    let resp = env
        .admin(
            reqwest::Method::PATCH,
            "/fleet/v1/admin/incidents/does-not-exist",
            Some(json!({"status": "acknowledged"})),
        )
        .await;
    assert_eq!(resp.status(), 404);
    let resp = env
        .admin(
            reqwest::Method::PATCH,
            &patch_path,
            Some(json!({"status": "teleported"})),
        )
        .await;
    assert_eq!(resp.status(), 400);

    // Audit records actions/reasons but never descriptions or coordinates.
    let audit: AuditListResponse = env
        .admin(
            reqwest::Method::GET,
            "/fleet/v1/admin/audit?limit=500",
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let actions: Vec<&str> = audit.events.iter().map(|e| e.action.as_str()).collect();
    assert!(actions.contains(&"incident.created"));
    assert!(actions.contains(&"incident.updated"));
    let raw_audit = serde_json::to_string(&audit).unwrap();
    assert!(!raw_audit.contains("Rear tire flat"));
    assert!(!raw_audit.contains("Accident witness report"));
    assert!(!raw_audit.contains("9.933"));
    assert!(!raw_audit.contains("-84.083"));
    let updated = audit
        .events
        .iter()
        .find(|e| e.action == "incident.updated")
        .unwrap();
    assert_eq!(updated.actor_id, "admin");

    // Metrics reflect incidents.
    let metrics: Metrics = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/metrics", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(metrics.incidents_total, 4);
    assert_eq!(metrics.incidents_open, 4);
    assert_eq!(metrics.incidents_by_severity.get("critical"), Some(&1));
    assert_eq!(metrics.incidents_by_status.get("open"), Some(&4));
}
