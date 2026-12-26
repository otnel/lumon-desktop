mod common;

use common::*;
use fleet_protocol::tokens::{generate_uuid_v4, hash_token};
use fleet_protocol::types::*;
use serde_json::json;
use std::path::PathBuf;

#[tokio::test]
async fn admin_roster_metrics_events_audit_and_pagination() {
    let env = TestEnv::start().await;
    let sess = env.login("roster").await;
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
                    7,
                    now - 500,
                    9.93,
                    -84.08,
                )],
            )),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/incidents",
            Some(json!({
                "shiftId": shift.id,
                "severity": "high",
                "category": "safety",
                "description": "Need assistance"
            })),
        )
        .await;
    assert_eq!(resp.status(), 201);
    let incident: Incident = resp.json().await.unwrap();

    // Roster.
    let roster: CourierListResponse = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/couriers", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(roster.couriers.len(), 1);
    let courier = &roster.couriers[0];
    assert_eq!(courier.member.id, sess.join.member_id);
    assert_eq!(courier.member.status, "active");
    assert_eq!(courier.devices.len(), 1);
    assert_eq!(
        courier.devices[0].key_thumbprint,
        sess.actor.key.thumbprint()
    );
    assert_eq!(courier.active_shift.as_ref().unwrap().id, shift.id);
    assert_eq!(courier.latest_location.as_ref().unwrap().seq, 7);
    assert_eq!(courier.active_session_count, 1);

    // Metrics: honest aggregates and freshness from server receipt time.
    let metrics: Metrics = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/metrics", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(metrics.couriers_total, 1);
    assert_eq!(metrics.couriers_active, 1);
    assert_eq!(metrics.couriers_revoked, 0);
    assert_eq!(metrics.invites_total, 1);
    assert_eq!(metrics.invites_consumed, 1);
    assert_eq!(metrics.invites_pending, 0);
    assert_eq!(metrics.active_shifts, 1);
    assert_eq!(metrics.shifts_started, 1);
    assert_eq!(metrics.shifts_ended, 0);
    assert_eq!(metrics.locations_current, 1);
    assert_eq!(metrics.location_events_accepted, 1);
    assert_eq!(metrics.incidents_total, 1);
    assert_eq!(metrics.incidents_open, 1);
    assert_eq!(metrics.incidents_by_severity.get("high"), Some(&1));
    assert!(metrics.outbox_pending >= 2);
    assert!(metrics.events_total >= 5);
    assert!(metrics.revocation_age_seconds.is_some());

    // Events cursor pagination.
    let page: EventsResponse = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/events?limit=2", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(page.events.len(), 2);
    assert!(!page.resync_required);
    let cursor: i64 = page.next_cursor.as_deref().unwrap().parse().unwrap();
    assert!(page.events[0].id < page.events[1].id);
    let page2: EventsResponse = env
        .admin(
            reqwest::Method::GET,
            &format!("/fleet/v1/admin/events?cursor={cursor}&limit=500"),
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert!(page2.events.iter().all(|e| e.id > cursor));
    assert!(page2.events.iter().any(|e| e.kind == "location.updated"));
    assert!(page2.events.iter().any(|e| e.kind == "incident.created"));
    let latest = page2.latest_cursor;
    assert!(latest >= page2.events.last().unwrap().id);

    // Filter by type.
    let filtered: EventsResponse = env
        .admin(
            reqwest::Method::GET,
            "/fleet/v1/admin/events?types=member.joined,shift.started",
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert!(!filtered.events.is_empty());
    assert!(filtered
        .events
        .iter()
        .all(|e| e.kind == "member.joined" || e.kind == "shift.started"));

    // Cursor at the head returns no events, no resync.
    let head: EventsResponse = env
        .admin(
            reqwest::Method::GET,
            &format!("/fleet/v1/admin/events?cursor={latest}"),
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert!(head.events.is_empty());
    assert!(!head.resync_required);
    assert!(head.next_cursor.is_none());

    // Cursor ahead of the feed forces resync.
    let ahead: EventsResponse = env
        .admin(
            reqwest::Method::GET,
            &format!("/fleet/v1/admin/events?cursor={}", latest + 100),
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert!(ahead.resync_required);
    assert!(ahead.events.is_empty());

    let bad = env
        .admin(
            reqwest::Method::GET,
            "/fleet/v1/admin/events?cursor=abc",
            None,
        )
        .await;
    assert_eq!(bad.status(), 400);
    let bad = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/events?limit=0", None)
        .await;
    assert_eq!(bad.status(), 400);

    // Audit feed includes cursor, excludes secrets/GPS/descriptions/tokens.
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
    for expected in [
        "invite.created",
        "member.joined",
        "device.bound",
        "invite.redeemed",
        "session.created",
        "shift.started",
        "incident.created",
    ] {
        assert!(
            actions.contains(&expected),
            "missing audit action {expected}"
        );
    }
    let raw = serde_json::to_string(&audit).unwrap();
    assert!(!raw.contains(&sess.session.session_token));
    assert!(!raw.contains(&sess.actor.sub));
    assert!(!raw.contains("Need assistance"));
    assert!(!raw.contains("9.93"));
    let first_id = audit.events[0].id;
    let next: AuditListResponse = env
        .admin(
            reqwest::Method::GET,
            &format!("/fleet/v1/admin/audit?after={first_id}&limit=1"),
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(next.events.len(), 1);
    assert!(next.events[0].id > first_id);
    assert_eq!(
        next.next_cursor.as_deref(),
        Some(next.events[0].id.to_string().as_str())
    );

    // Events and audit are admin-only.
    for path in [
        "/fleet/v1/admin/couriers",
        "/fleet/v1/admin/metrics",
        "/fleet/v1/admin/incidents",
        "/fleet/v1/admin/audit",
        "/fleet/v1/admin/events",
        "/fleet/v1/admin/invites",
    ] {
        let resp = env
            .http
            .get(format!("{}{}", env.base, path))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), 401, "{path} must require admin auth");
    }

    // Admin-created incident tied to shift with no memberId inherits the
    // shift's member; resolved incidents can be retention candidates later.
    let resp = env
        .admin(
            reqwest::Method::POST,
            "/fleet/v1/admin/incidents",
            Some(json!({
                "shiftId": shift.id,
                "severity": "low",
                "category": "followup",
                "description": "admin created"
            })),
        )
        .await;
    assert_eq!(resp.status(), 201);
    let created: Incident = resp.json().await.unwrap();
    assert_eq!(
        created.member_id.as_deref(),
        Some(sess.join.member_id.as_str())
    );
    let resp = env
        .admin(
            reqwest::Method::PATCH,
            &format!("/fleet/v1/admin/incidents/{}", created.id),
            Some(json!({"status": "resolved"})),
        )
        .await;
    assert_eq!(resp.status(), 200);
    // Resolved incidents remain listed unless filtered differently; metrics
    // count only open ones as open.
    let metrics: Metrics = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/metrics", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(metrics.incidents_total, 2);
    assert_eq!(metrics.incidents_open, 1);
    let _ = incident;
}

#[tokio::test]
async fn retention_apply_removes_expired_rows_and_audits() {
    let env = TestEnv::start_with(|cfg, _| {
        cfg.location_ttl_ms = 1_000;
        cfg.event_retention_secs = 1;
        cfg.audit_retention_secs = 1;
        cfg.incident_retention_secs = 1;
        cfg.invite_retention_secs = 1;
        cfg.session_retention_secs = 1;
        cfg.idempotency_ttl_secs = 1;
        cfg.dpop_replay_ttl_secs = 1;
    })
    .await;
    let sess = env.login("retention").await;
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
                    now - 500,
                    9.93,
                    -84.08,
                )],
            )),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/incidents",
            Some(json!({
                "shiftId": shift.id,
                "severity": "low",
                "category": "admin-followup",
                "description": "will be resolved and aged out"
            })),
        )
        .await;
    let incident: Incident = resp.json().await.unwrap();
    let resp = env
        .admin(
            reqwest::Method::PATCH,
            &format!("/fleet/v1/admin/incidents/{}", incident.id),
            Some(json!({"status": "resolved"})),
        )
        .await;
    assert_eq!(resp.status(), 200);

    let before: EventsResponse = env
        .admin(
            reqwest::Method::GET,
            "/fleet/v1/admin/events?limit=500",
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let old_latest = before.latest_cursor;

    // Apply retention one hour in the future: all short-TTL rows age out.
    let future = now_ms() + 3_600_000;

    // Empty/missing scopes are rejected; a single scope only touches that table.
    let empty = env
        .admin(
            reqwest::Method::POST,
            "/fleet/v1/admin/retention/apply",
            Some(json!({
                "now": future,
                "scopes": {
                    "locations": false, "sessions": false, "replays": false,
                    "idempotency": false, "invites": false, "events": false,
                    "audit": false, "incidents": false
                }
            })),
        )
        .await;
    assert_eq!(empty.status(), 400, "empty scope is refused");

    let unknown = env
        .admin(
            reqwest::Method::POST,
            "/fleet/v1/admin/retention/apply",
            Some(json!({ "now": future, "scopes": { "evnets": true } })),
        )
        .await;
    assert_eq!(unknown.status(), 400, "unknown scope key is refused");

    let scoped: RetentionReport = env
        .admin(
            reqwest::Method::POST,
            "/fleet/v1/admin/retention/apply",
            Some(json!({ "now": future, "scopes": { "events": true } })),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(scoped.locations_deleted, 0);
    assert_eq!(scoped.sessions_deleted, 0);
    assert_eq!(scoped.replays_deleted, 0);
    assert_eq!(scoped.idempotency_deleted, 0);
    assert_eq!(scoped.invites_deleted, 0);
    assert_eq!(scoped.audit_deleted, 0);
    assert_eq!(scoped.incidents_deleted, 0);
    assert!(scoped.events_deleted >= 1, "only events were purged");
    assert_eq!(scoped.total_deleted, scoped.events_deleted);

    let resp = env
        .admin(
            reqwest::Method::POST,
            "/fleet/v1/admin/retention/apply",
            Some(json!({"now": future})),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let report: RetentionReport = resp.json().await.unwrap();
    assert_eq!(report.server_time, future);
    assert_eq!(report.locations_deleted, 1);
    // One idempotency row for the join and one for the location event.
    assert_eq!(report.idempotency_deleted, 2);
    assert!(report.replays_deleted >= 1);
    assert!(report.sessions_deleted >= 1);
    assert!(report.invites_deleted >= 1);
    // The scoped events purge already removed the old feed; only the two
    // retention events emitted at `future` remain at the new cutoff.
    assert_eq!(report.events_deleted, 0);
    assert!(report.audit_deleted >= 1);
    assert_eq!(report.incidents_deleted, 1);
    assert_eq!(
        report.total_deleted,
        report.locations_deleted
            + report.sessions_deleted
            + report.replays_deleted
            + report.idempotency_deleted
            + report.invites_deleted
            + report.events_deleted
            + report.audit_deleted
            + report.incidents_deleted
    );

    // The retention event starts a new event history: old cursors resync.
    let after_old: EventsResponse = env
        .admin(
            reqwest::Method::GET,
            &format!("/fleet/v1/admin/events?cursor={old_latest}"),
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(after_old.events.len(), 2);
    assert!(after_old.events.iter().all(|event| event.kind == "retention.applied"));
    let stale: EventsResponse = env
        .admin(
            reqwest::Method::GET,
            "/fleet/v1/admin/events?cursor=0",
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert!(stale.resync_required);

    let metrics: Metrics = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/metrics", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(metrics.locations_current, 0);
    assert_eq!(metrics.location_events_accepted, 0);
    assert_eq!(metrics.incidents_total, 0);
    assert_eq!(metrics.invites_total, 0);
    assert_eq!(metrics.events_total, 2);
    // Membership and shift history remain intact; only derived rows were aged.
    assert_eq!(metrics.couriers_total, 1);
    assert_eq!(metrics.shifts_started, 1);

    let resp = env
        .admin(
            reqwest::Method::POST,
            "/fleet/v1/admin/retention/apply",
            Some(json!({"now": 0})),
        )
        .await;
    assert_eq!(resp.status(), 400);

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
    assert!(audit
        .events
        .iter()
        .any(|e| e.action == "retention.applied" && e.actor_id == "admin"));
    assert!(audit
        .events
        .iter()
        .filter(|e| e.action == "retention.applied")
        .any(|e| e.reason.as_deref().is_some_and(|r| r.contains("scopes=events"))));
    assert!(audit
        .events
        .iter()
        .filter(|e| e.action == "retention.applied")
        .any(|e| e.reason.as_deref().is_some_and(|r| r.contains("scopes=locations+sessions"))));
}

#[tokio::test]
async fn sqlite_persistence_schema_and_restart() {
    let mut path: PathBuf = std::env::temp_dir();
    path.push(format!("fleet-node-test-{}.sqlite3", generate_uuid_v4()));
    let path_str = path.to_string_lossy().to_string();
    let env = TestEnv::start_file(&path_str, |cfg, _| {
        cfg.heartbeat_secs = 1;
    })
    .await;

    let invite = env.create_invite(json!({"note": "persist"})).await;
    let actor = env.new_actor("persist");
    let join_resp = env.join_actor(&actor, &invite.token).await;
    assert_eq!(join_resp.status(), 200);
    let join: JoinResponse = join_resp.json().await.unwrap();
    let session_resp = env.open_session(&actor).await;
    assert_eq!(session_resp.status(), 200);
    let session: SessionResponse = session_resp.json().await.unwrap();
    let sess = CourierSession {
        actor,
        join,
        session,
    };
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
                    3,
                    now - 200,
                    9.93,
                    -84.08,
                )],
            )),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/incidents",
            Some(json!({
                "severity": "medium",
                "category": "mechanical",
                "description": "persisted incident"
            })),
        )
        .await;
    assert_eq!(resp.status(), 201);

    // Drop the running node, then inspect the database file directly.
    drop(env);
    let conn = rusqlite::Connection::open(&path).unwrap();
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    for expected in [
        "node_config",
        "members",
        "devices",
        "invites",
        "shifts",
        "location_latest",
        "incidents",
        "audit_events",
        "idempotency",
        "revocation_state",
        "outbox",
        "sessions",
        "dpop_replay",
        "events",
        "location_samples",
        "member_profiles",
    ] {
        assert!(
            tables.contains(&expected.to_string()),
            "missing table {expected}"
        );
    }
    let journal_mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(journal_mode.to_lowercase(), "wal");
    let user_version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(user_version, 4);
    let (cfg_id, cfg_agency, cfg_schema): (String, String, i64) = conn
        .query_row(
            "SELECT id, agency_id, schema_version FROM node_config",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(cfg_id, NODE);
    assert_eq!(cfg_agency, AGENCY);
    assert_eq!(cfg_schema, 4);

    // Invite stores only the SHA-256 hash, never the token.
    let secret_hash: String = conn
        .query_row("SELECT secret_hash FROM invites", [], |r| r.get(0))
        .unwrap();
    assert_eq!(secret_hash, hash_token(&invite.token));
    assert_ne!(secret_hash, invite.token);
    let stored_hash_bytes = secret_hash.as_bytes();
    assert!(!stored_hash_bytes
        .windows(invite.token.len())
        .any(|w| w == invite.token.as_bytes()));

    // Session stores only the token hash.
    let token_hash: String = conn
        .query_row("SELECT token_hash FROM sessions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(token_hash, hash_token(&sess.session.session_token));
    assert_ne!(token_hash, sess.session.session_token);

    let (sub, status): (String, String) = conn
        .query_row("SELECT pairwise_sub, status FROM members", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(sub, sess.actor.sub);
    assert_eq!(status, "active");
    let thumbprint: String = conn
        .query_row("SELECT key_thumbprint FROM devices", [], |r| r.get(0))
        .unwrap();
    assert_eq!(thumbprint, sess.actor.key.thumbprint());
    let latest_lat: f64 = conn
        .query_row("SELECT lat FROM location_latest", [], |r| r.get(0))
        .unwrap();
    assert_eq!(latest_lat, 9.93);
    let incident_description: String = conn
        .query_row("SELECT description FROM incidents", [], |r| r.get(0))
        .unwrap();
    assert_eq!(incident_description, "persisted incident");
    let outbox_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM outbox", [], |r| r.get(0))
        .unwrap();
    assert!(outbox_count >= 2);
    let replay_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM dpop_replay", [], |r| r.get(0))
        .unwrap();
    assert!(replay_count >= 1);
    let idem_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM idempotency", [], |r| r.get(0))
        .unwrap();
    assert!(idem_count >= 2);
    let audit_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM audit_events", [], |r| r.get(0))
        .unwrap();
    assert!(audit_count >= 5);
    let revocation_cursor: String = conn
        .query_row(
            "SELECT cursor FROM revocation_state WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(revocation_cursor, "");
    drop(conn);

    // Restart a new node process on the same DB: data survives, the existing
    // session remains valid and the active shift + latest location load back.
    let env2 = TestEnv::start_file(&path_str, |cfg, _| {
        cfg.heartbeat_secs = 1;
    })
    .await;
    let me: MeResponse = env2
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
    assert_eq!(me.member.id, sess.join.member_id);
    assert_eq!(me.active_shift.as_ref().unwrap().id, shift.id);
    assert_eq!(me.latest_location.as_ref().unwrap().lat, 9.93);
    let roster: CourierListResponse = env2
        .admin(reqwest::Method::GET, "/fleet/v1/admin/couriers", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(roster.couriers.len(), 1);
    let incidents: IncidentListResponse = env2
        .admin(reqwest::Method::GET, "/fleet/v1/admin/incidents", None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(incidents.incidents.len(), 1);

    // A database initialized for another tenant is refused by node_config.
    drop(env2);
    let other_store = fleet_node::Store::open(&path_str).unwrap();
    let err = other_store
        .initialize_node("node-other", "agency-other", now_ms())
        .unwrap_err();
    assert!(matches!(
        err,
        fleet_node::store::StoreError::TenantMismatch(_)
    ));
    drop(other_store);

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(format!("{path_str}-wal"));
    let _ = std::fs::remove_file(format!("{path_str}-shm"));
}

#[tokio::test]
async fn remote_jwks_url_is_loaded_and_used() {
    // Serve a JWKS from a tiny local HTTP listener and configure the node with
    // FLEET_JWKS_URL semantics (KeySource::Remote).
    let issuer_key = fleet_protocol::test_keys::EphemeralP256Key::generate(Some("remote-kid"));
    let jwks = issuer_key.public_jwks_json();
    let jwks_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let jwks_addr = jwks_listener.local_addr().unwrap();
    let jwks_app = axum::Router::new().route(
        "/jwks.json",
        axum::routing::get(move || {
            let jwks = jwks.clone();
            async move { ([("content-type", "application/json")], jwks) }
        }),
    );
    tokio::spawn(async move {
        let _ = axum::serve(jwks_listener, jwks_app).await;
    });

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");
    let mut config = fleet_node::Config::local(
        AGENCY,
        NODE,
        ISSUER,
        fleet_node::KeySource::Remote(format!("http://{jwks_addr}/jwks.json")),
    );
    config.admin_token = Some(ADMIN_TOKEN.into());
    config.public_url = Some(base.clone());
    config.db_path = ":memory:".into();
    let state = fleet_node::AppState::new(config, fleet_node::Store::open_in_memory().unwrap())
        .await
        .unwrap();
    let app = fleet_node::build_router(state);
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let http = reqwest::Client::new();

    // Admin invite.
    let resp = http
        .post(format!("{base}/fleet/v1/admin/invites"))
        .bearer_auth(ADMIN_TOKEN)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 201);
    let invite: InviteCreated = resp.json().await.unwrap();

    // Join with a credential from the remote issuer key.
    let actor = CourierActor {
        sub: format!("sub-remote-{}", generate_uuid_v4()),
        key: fleet_protocol::test_keys::EphemeralP256Key::generate(None),
    };
    let now = fleet_protocol::unix_secs();
    let claims = fleet_protocol::CourierClaims::new(
        ISSUER,
        format!("fleet:{AGENCY}:{NODE}"),
        actor.sub.clone(),
        AGENCY,
        NODE,
        now,
        900,
        generate_uuid_v4(),
        "fleet:join fleet:session",
        actor.key.thumbprint(),
    );
    let credential = issuer_key.sign_credential(&claims);
    let proof = actor.key.sign_dpop_for_token(
        "POST",
        &format!("{base}/fleet/v1/join"),
        now,
        &generate_uuid_v4(),
        &credential,
    );
    let resp = http
        .post(format!("{base}/fleet/v1/join"))
        .header("authorization", format!("DPoP {credential}"))
        .header("dpop", proof)
        .json(&json!({"inviteToken": invite.token}))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let join: JoinResponse = resp.json().await.unwrap();
    assert_eq!(join.member_id.len(), 36);
}
