    use super::*;
    use fleet_protocol::Problem;
    use fleet_protocol::types::{
        AuditEvent, AuditListResponse, Capabilities, CourierListResponse, CourierSummary,
        DeviceSummary, Incident, IncidentListResponse, InviteCreated, InviteListResponse,
        InviteRevokeResponse, InviteSummary, LatestLocation, LiveDelta, LiveHeartbeat,
        LiveSnapshot, MemberSummary, Metrics, RetentionReport, Shift,
    };
    use std::collections::BTreeMap;

    fn test_config() -> FleetConfig {
        FleetConfig::from_parts(
            Some("http://127.0.0.1:8788/"),
            Some("secret-admin-token-value"),
        )
        .unwrap()
        .unwrap()
    }

    fn metrics(now: i64) -> Metrics {
        Metrics {
            couriers_total: 1,
            couriers_active: 1,
            couriers_revoked: 0,
            invites_total: 2,
            invites_pending: 1,
            invites_consumed: 1,
            invites_revoked: 0,
            invites_expired: 0,
            active_shifts: 1,
            shifts_started: 1,
            shifts_ended: 0,
            active_minutes: 5,
            shift_duration_p50_ms: None,
            shift_duration_p95_ms: None,
            locations_current: 1,
            location_events_accepted: 3,
            incidents_total: 1,
            incidents_open: 1,
            incidents_by_severity: BTreeMap::new(),
            incidents_by_status: BTreeMap::new(),
            outbox_pending: 0,
            events_total: 3,
            revocation_cursor: String::new(),
            revocation_age_seconds: None,
            generated_at: now,
        }
    }

    fn courier(now: i64, observed_at: i64) -> CourierSummary {
        CourierSummary {
            member: MemberSummary {
                id: "12345678-aaaa-bbbb-cccc-000000000001".into(),
                pairwise_sub: "pairwise-1".into(),
                status: "active".into(),
                verification_epoch: 1,
                joined_at: now - 1000,
                revoked_at: None,
                profile: None,
            },
            devices: vec![DeviceSummary {
                id: "dev-1".into(),
                member_id: "12345678-aaaa-bbbb-cccc-000000000001".into(),
                key_thumbprint: "thumb".into(),
                epoch: 1,
                created_at: now - 1000,
                revoked_at: None,
            }],
            active_shift: Some(Shift {
                id: "shift-1".into(),
                member_id: "12345678-aaaa-bbbb-cccc-000000000001".into(),
                device_id: "dev-1".into(),
                status: "active".into(),
                started_at: now - 5000,
                ended_at: None,
                last_heartbeat_at: None,
                last_accepted_seq: 3,
            }),
            latest_location: Some(LatestLocation {
                member_id: "12345678-aaaa-bbbb-cccc-000000000001".into(),
                shift_id: "shift-1".into(),
                seq: 3,
                observed_at,
                received_at: observed_at + 100,
                lat: 9.9907,
                lng: -83.0359,
                accuracy_meters: 12.0,
            }),
            active_session_count: 1,
        }
    }

    fn incident(id: &str, status: &str, now: i64) -> Incident {
        Incident {
            id: id.into(),
            member_id: Some("12345678-aaaa-bbbb-cccc-000000000001".into()),
            shift_id: None,
            severity: "high".into(),
            category: "road_safety".into(),
            description: "Cruce sin visibilidad".into(),
            status: status.into(),
            created_at: now,
            updated_at: now,
            resolved_at: None,
            lat: None,
            lng: None,
            accuracy_meters: None,
            created_by: "admin".into(),
        }
    }

    #[test]
    fn config_requires_both_env_values_and_keeps_token_out_of_urls() {
        assert!(FleetConfig::from_parts(None, None).unwrap().is_none());
        assert!(FleetConfig::from_parts(Some("http://node"), None).unwrap().is_none());
        assert!(FleetConfig::from_parts(None, Some("tok")).unwrap().is_none());
        let config = FleetConfig::from_parts(
            Some(" https://fleet.example/ "),
            Some(" secret-token "),
        )
        .unwrap()
        .unwrap();
        assert_eq!(config.base_url, "https://fleet.example");
        assert_eq!(
            config.ws_url,
            "wss://fleet.example/fleet/v1/admin/live"
        );
        assert!(!config.ws_url.contains("secret-token"));
        assert!(!config.base_url.contains("secret-token"));
        let debug = format!("{config:?}");
        assert!(!debug.contains("secret-token"));
        assert!(debug.contains("redacted"));
        let http = FleetConfig::from_parts(Some("http://127.0.0.1:8788"), Some("t"))
            .unwrap()
            .unwrap();
        assert_eq!(
            http.ws_url,
            "ws://127.0.0.1:8788/fleet/v1/admin/live"
        );
        assert!(FleetConfig::from_parts(Some("ftp://node"), Some("t")).is_err());
        assert!(FleetConfig::from_parts(Some("http://u:p@node"), Some("t")).is_err());
        assert!(FleetConfig::from_parts(Some("http://"), Some("t")).is_err());
        // A full live WebSocket URL is accepted; REST still targets the base.
        let direct = FleetConfig::from_parts(
            Some("http://127.0.0.1:8788/fleet/v1/admin/live/"),
            Some("t"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(direct.base_url, "http://127.0.0.1:8788");
        assert_eq!(direct.ws_url, "ws://127.0.0.1:8788/fleet/v1/admin/live");
    }

    #[test]
    fn status_states_are_honest_across_connect_reconnect_and_error() {
        let disabled = FleetStatus::Disabled;
        assert_eq!(disabled.badge_label(), "Sin servicio");
        assert_eq!(disabled.detail_label(), "Solo datos locales");
        assert!(!disabled.is_online());

        let mut fleet = FleetState::default();
        assert!(!fleet.configured());
        fleet.set_config(test_config());
        assert_eq!(fleet.status, FleetStatus::Connecting);
        assert!(!fleet.online());
        let now = 1_700_000_000_000;
        let snapshot = LiveSnapshot {
            frame_type: "snapshot".into(),
            cursor: 3,
            resync: true,
            server_time: now,
            couriers: vec![courier(now, now - 5_000)],
            open_incidents: vec![incident("inc-1", "open", now)],
            metrics: metrics(now),
        };
        fleet.apply_snapshot(snapshot.clone());
        assert_eq!(fleet.status, FleetStatus::Online);
        assert!(fleet.online());
        assert_eq!(fleet.cursor, 3);
        assert_eq!(fleet.couriers.len(), 1);
        assert_eq!(fleet.incidents.len(), 1);
        assert_eq!(fleet.metrics.as_ref().map(|m| m.couriers_total), Some(1));

        // Reconnect keeps data but stops presenting it as current.
        fleet.mark_disconnected("Conexión con el Fleet Node cerrada.");
        assert_eq!(fleet.status, FleetStatus::Reconnecting);
        assert!(!fleet.online());
        assert!(matches!(
            courier_fix(&fleet.couriers[0], now + 1_000, fleet.online()),
            CourierFix::Stale { .. }
        ));

        fleet.apply_snapshot(snapshot);
        assert_eq!(fleet.status, FleetStatus::Online);

        let mut initial = FleetState::default();
        initial.set_config(test_config());
        initial.mark_rest_error("Token de administración rechazado por el Fleet Node.");
        assert!(matches!(initial.status, FleetStatus::Error(_)));
        assert_eq!(initial.status.badge_label(), "Sin conexión");
        assert!(!initial.online());
        initial.apply_rest(RestBundle {
            capabilities: None,
            couriers: CourierListResponse {
                couriers: Vec::new(),
                server_time: now,
            },
            metrics: metrics(now),
            incidents: IncidentListResponse {
                incidents: Vec::new(),
                server_time: now,
            },
            invites: InviteListResponse {
                invites: Vec::new(),
                server_time: now,
            },
            audit: AuditListResponse {
                events: Vec::new(),
                next_cursor: None,
                server_time: now,
            },
            storage: None,
        });
        assert_eq!(initial.status, FleetStatus::Reconnecting);
        assert!(initial.rest_loaded);
    }

    #[test]
    fn snapshot_preserves_closed_incidents_and_prefers_snapshot_rows() {
        let now = 1_700_000_000_000;
        let mut fleet = FleetState::default();
        fleet.set_config(test_config());
        fleet.incidents = vec![
            incident("inc-closed", "resolved", now - 10_000),
            incident("inc-dismissed", "dismissed", now - 9_000),
            incident("inc-stale-open", "open", now - 8_000),
        ];
        fleet.apply_snapshot(LiveSnapshot {
            frame_type: "snapshot".into(),
            cursor: 5,
            resync: true,
            server_time: now,
            couriers: vec![courier(now, now - 5_000)],
            open_incidents: vec![
                incident("inc-open", "open", now),
                incident("inc-closed", "acknowledged", now),
            ],
            metrics: metrics(now),
        });
        let ids: Vec<&str> = fleet.incidents.iter().map(|item| item.id.as_str()).collect();
        assert!(ids.contains(&"inc-open"));
        assert!(ids.contains(&"inc-closed"));
        assert!(ids.contains(&"inc-dismissed"));
        assert!(
            !ids.contains(&"inc-stale-open"),
            "snapshot rows are authoritative for open incidents"
        );
        let reopened = fleet
            .incidents
            .iter()
            .find(|item| item.id == "inc-closed")
            .expect("snapshot row");
        assert_eq!(reopened.status, "acknowledged");
    }

    #[test]
    fn stale_gps_is_marked_and_never_live() {
        let now = 1_700_000_000_000;
        let fresh = courier(now, now - 10_000);
        assert_eq!(
            courier_fix(&fresh, now, true),
            CourierFix::Live {
                lat: 9.9907,
                lng: -83.0359
            }
        );
        // Older than the node TTL (120 s).
        assert!(matches!(
            courier_fix(&fresh, now + STALE_AFTER_MS + 1, true),
            CourierFix::Stale { .. }
        ));
        // Offline/reconnecting: even a fresh timestamp is shown as stale.
        assert!(matches!(
            courier_fix(&fresh, now, false),
            CourierFix::Stale { .. }
        ));
        // Future sensor timestamp beyond skew is stale.
        assert!(matches!(
            courier_fix(&fresh, now, true).clone(),
            CourierFix::Live { .. }
        ));
        let future = courier(now, now + FUTURE_SKEW_MS + 5_000);
        assert!(matches!(
            courier_fix(&future, now, true),
            CourierFix::Stale { .. }
        ));
        let mut no_shift = fresh.clone();
        no_shift.active_shift = None;
        assert!(matches!(
            courier_fix(&no_shift, now, true),
            CourierFix::Stale { .. }
        ));
        let mut no_fix = fresh.clone();
        no_fix.latest_location = None;
        assert_eq!(courier_fix(&no_fix, now, true), CourierFix::None);
        assert_eq!(
            format_node_timestamp(now),
            "2023-11-14 22:13:20 UTC"
        );
    }

    #[test]
    fn last_known_is_drawable_for_ten_minutes_and_relative_age_is_honest() {
        let now = 1_700_000_000_000;
        let fresh = courier(now, now - 10_000);
        let known = courier_last_known(&fresh, now).expect("recent last known");
        assert_eq!(known.lat, 9.9907);
        assert_eq!(known.lng, -83.0359);
        assert_eq!(known.observed_at, now - 10_000);
        // Beyond the live TTL but inside the ten-minute window it is still a
        // drawable stale marker (never Live).
        assert!(matches!(
            courier_fix(&fresh, now + STALE_AFTER_MS + 1, true),
            CourierFix::Stale { .. }
        ));
        assert!(courier_last_known(&fresh, now + STALE_AFTER_MS + 1).is_some());
        assert!(
            courier_last_known(&fresh, now + LAST_KNOWN_AFTER_MS + 1).is_none(),
            "past ten minutes the last known marker is removed"
        );
        // A future observation beyond the allowed skew is never drawn, even
        // as a stale marker.
        let future = courier(now, now + FUTURE_SKEW_MS + 5_000);
        assert!(courier_last_known(&future, now).is_none());
        let mut no_fix = fresh.clone();
        no_fix.latest_location = None;
        assert!(courier_last_known(&no_fix, now).is_none());

        assert_eq!(
            relative_age_label(now, now - 4_000),
            "hace unos segundos"
        );
        assert_eq!(relative_age_label(now, now - 12_000), "hace 12 s");
        assert_eq!(relative_age_label(now, now - 125_000), "hace 2 min");
        assert_eq!(relative_age_label(now, now - 2 * 3_600_000), "hace 2 h");
    }

    #[test]
    fn node_response_mapping_and_qr_validation() {
        let now = 1_700_000_000_000i64;
        let snapshot = LiveSnapshot {
            frame_type: "snapshot".into(),
            cursor: 7,
            resync: true,
            server_time: now,
            couriers: vec![courier(now, now - 2_000)],
            open_incidents: vec![incident("inc-1", "open", now)],
            metrics: metrics(now),
        };
        let text = serde_json::to_string(&snapshot).unwrap();
        let frame = parse_live_frame(&text).unwrap();
        let LiveFrame::Snapshot(parsed) = frame else {
            panic!("snapshot frame");
        };
        assert_eq!(parsed.cursor, 7);
        assert_eq!(parsed.couriers[0].latest_location.as_ref().unwrap().seq, 3);

        let delta = LiveDelta {
            frame_type: "delta".into(),
            cursor: 8,
            server_time: now + 1000,
            event: fleet_protocol::types::FleetEvent {
                id: 8,
                kind: "location.updated".into(),
                payload: serde_json::json!({
                    "memberId": "12345678-aaaa-bbbb-cccc-000000000001",
                    "shiftId": "shift-1",
                    "seq": 4,
                    "observedAt": now + 500,
                    "receivedAt": now + 900,
                    "lat": 9.9910,
                    "lng": -83.0360,
                    "accuracyMeters": 9.5,
                    "applied": true
                }),
                created_at: now + 900,
            },
        };
        let LiveFrame::Delta(parsed_delta) =
            parse_live_frame(&serde_json::to_string(&delta).unwrap()).unwrap()
        else {
            panic!("delta frame");
        };
        let mut fleet = FleetState::default();
        fleet.set_config(test_config());
        fleet.apply_snapshot(parsed);
        fleet.apply_delta(parsed_delta);
        let location = fleet.couriers[0].latest_location.as_ref().unwrap();
        assert_eq!(location.seq, 4);
        assert_eq!(location.lat, 9.9910);

        // Incident deltas upsert without duplicating ids.
        let updated = incident("inc-1", "resolved", now + 2000);
        let delta = LiveDelta {
            frame_type: "delta".into(),
            cursor: 9,
            server_time: now + 2000,
            event: fleet_protocol::types::FleetEvent {
                id: 9,
                kind: "incident.updated".into(),
                payload: serde_json::json!({ "incident": updated, "incidentId": "inc-1" }),
                created_at: now + 2000,
            },
        };
        fleet.apply_delta(delta);
        assert_eq!(fleet.incidents.len(), 1);
        assert_eq!(fleet.incidents[0].status, "resolved");

        // Shared-profile deltas update the roster label immediately and
        // request a REST reconciliation.
        fleet.needs_refresh = false;
        let delta = LiveDelta {
            frame_type: "delta".into(),
            cursor: 10,
            server_time: now + 2100,
            event: fleet_protocol::types::FleetEvent {
                id: 10,
                kind: "member.profile_updated".into(),
                payload: serde_json::json!({
                    "memberId": "12345678-aaaa-bbbb-cccc-000000000001",
                    "profile": { "displayName": "Ana Rojas", "sharedAt": now + 2100 }
                }),
                created_at: now + 2100,
            },
        };
        fleet.apply_delta(delta);
        assert_eq!(super::courier_label(&fleet.couriers[0]), "Ana Rojas");
        assert!(fleet.needs_refresh);

        fleet.needs_refresh = false;
        let delta = LiveDelta {
            frame_type: "delta".into(),
            cursor: 11,
            server_time: now + 2200,
            event: fleet_protocol::types::FleetEvent {
                id: 11,
                kind: "member.profile_updated".into(),
                payload: serde_json::json!({
                    "memberId": "12345678-aaaa-bbbb-cccc-000000000001",
                    "profile": null
                }),
                created_at: now + 2200,
            },
        };
        fleet.apply_delta(delta);
        assert_eq!(
            super::courier_label(&fleet.couriers[0]),
            "Courier 12345678"
        );
        assert!(fleet.couriers[0].member.profile.is_none());

        let heartbeat = LiveHeartbeat {
            frame_type: "heartbeat".into(),
            cursor: 9,
            server_time: now + 30_000,
        };
        assert!(matches!(
            parse_live_frame(&serde_json::to_string(&heartbeat).unwrap()).unwrap(),
            LiveFrame::Heartbeat(_)
        ));
        assert!(matches!(
            parse_live_frame("{\"type\":\"pong\",\"cursor\":1,\"serverTime\":1}").unwrap(),
            LiveFrame::Pong
        ));
        assert!(matches!(
            parse_live_frame("{\"type\":\"unknown\"}").unwrap(),
            LiveFrame::Ignore
        ));
        assert!(matches!(
            parse_live_frame(
                "{\"type\":\"urn:lumon:fleet:problem:x\",\"title\":\"x\",\"status\":503,\"detail\":\"Sin snapshot\",\"code\":\"x\",\"requestId\":\"r\",\"retryable\":true}"
            )
            .unwrap(),
            LiveFrame::Problem(_)
        ));

        let join = "pymeshub://fleet/join?node=node-1&token=abc_DEF-123";
        let qr = fleet_protocol::qr::generate_qr(join).unwrap();
        validate_qr(&qr.modules, qr.size).unwrap();
        let runs = qr_runs(&qr.modules);
        assert_eq!(runs.len(), qr.size);
        for (row, encoded) in qr.modules.iter().zip(runs.iter()) {
            assert_eq!(encoded.iter().map(|(_, count)| *count).sum::<usize>(), row.len());
        }
        assert!(validate_qr(&qr.modules, qr.size + 1).is_err());
        let mut empty = qr.modules.clone();
        for row in &mut empty {
            row.fill(false);
        }
        assert!(validate_qr(&empty, qr.size).is_err());

        let dto = InviteCreated {
            id: "inv-1".into(),
            token: "abc_DEF-123".into(),
            join_url: join.into(),
            expires_at: now + 600_000,
            created_at: now,
            note: Some("Turno tarde".into()),
            qr_size: qr.size,
            qr_modules: qr.modules,
            qr_svg: qr.svg,
        };
        let created = CreatedInvite::from_dto(dto).unwrap();
        assert_eq!(created.token, "abc_DEF-123");
        assert_eq!(created.qr_size, created.qr_modules.len());
        let debug = format!("{created:?}");
        assert!(!debug.contains("abc_DEF-123"));
        assert!(!debug.contains("pymeshub://"));
        assert!(debug.contains("redacted"));
        let mut bad = created.clone();
        bad.qr_modules.pop();
        let dto = InviteCreated {
            id: bad.id,
            token: bad.token,
            join_url: bad.join_url,
            expires_at: bad.expires_at,
            created_at: bad.created_at,
            note: bad.note,
            qr_size: bad.qr_size,
            qr_modules: bad.qr_modules,
            qr_svg: String::new(),
        };
        assert!(CreatedInvite::from_dto(dto).is_err());
    }

    #[test]
    fn invite_status_and_incident_mappings_are_exhaustive() {
        let now = 1_000_000;
        let make = |status: &str, expires: i64, consumed: bool, revoked: bool| InviteSummary {
            id: "i".into(),
            status: status.into(),
            created_at: now - 1000,
            expires_at: expires,
            consumed_at: consumed.then_some(now - 100),
            consumed_by_member_id: consumed.then(|| "m".to_string()),
            revoked_at: revoked.then_some(now - 100),
            created_by: "admin".into(),
            note: None,
        };
        assert_eq!(node_invite_status(&make("active", now + 500, false, false), now), "active");
        assert_eq!(node_invite_status(&make("active", now - 10, false, false), now), "expired");
        assert_eq!(node_invite_status(&make("revoked", now + 500, false, true), now), "revoked");
        assert_eq!(node_invite_status(&make("active", now + 500, true, false), now), "consumed");
        assert_eq!(node_invite_status_label("active"), "Pendiente");
        assert_eq!(node_invite_status_label("consumed"), "Consumida");
        assert_eq!(node_invite_status_label("revoked"), "Revocada");
        assert_eq!(node_invite_status_label("expired"), "Vencida");
        assert_eq!(node_incident_status_label("in_progress"), "En revisión");
        assert_eq!(node_category_label("road_safety"), "Seguridad vial");
        assert_eq!(node_category_label("custom"), "custom");
        use crate::agency_ops::IncidentFilter;
        assert!(node_incident_filter_matches(IncidentFilter::All, "dismissed"));
        assert!(node_incident_filter_matches(IncidentFilter::Open, "open"));
        assert!(!node_incident_filter_matches(IncidentFilter::Open, "resolved"));
        assert!(node_incident_filter_matches(IncidentFilter::Review, "acknowledged"));
        assert!(node_incident_filter_matches(IncidentFilter::Review, "in_progress"));
        assert!(node_incident_filter_matches(IncidentFilter::Resolved, "resolved"));
        assert!(node_incident_filter_matches(IncidentFilter::Resolved, "dismissed"));
        assert_eq!(short_id("12345678-aaaa"), "12345678");
    }

    #[test]
    fn late_rest_load_after_live_event_keeps_follow_up_refresh() {
        let now = 1_700_000_000_000;
        let mut state = crate::State {
            role: crate::Role::CourierAdmin,
            ..Default::default()
        };
        state.fleet.live_revision = 4;
        let bundle = RestBundle {
            capabilities: None,
            couriers: CourierListResponse {
                couriers: Vec::new(),
                server_time: now,
            },
            metrics: metrics(now),
            incidents: IncidentListResponse {
                incidents: Vec::new(),
                server_time: now,
            },
            invites: InviteListResponse {
                invites: Vec::new(),
                server_time: now,
            },
            audit: AuditListResponse {
                events: Vec::new(),
                next_cursor: None,
                server_time: now,
            },
            storage: None,
        };
        // Live state advanced while the worker's request was in flight.
        state.fleet.live_revision = 5;
        let mut tx = rune::Tx::default();
        super::actions::handle_event(
            &mut state,
            FleetEvent::RestLoaded(Box::new(bundle), 4),
            &mut tx,
        );
        assert!(state.fleet.needs_refresh, "stale REST load must re-fetch");
        assert_eq!(state.fleet.last_auto_refresh_ms, 0);
    }

    #[test]
    fn clearing_secret_discards_late_invite_token() {
        let now = 1_700_000_000_000;
        let join = "pymeshub://fleet/join?node=node-1&token=abc_DEF-123";
        let qr = fleet_protocol::qr::generate_qr(join).unwrap();
        let dto = InviteCreated {
            id: "inv-late".into(),
            token: "abc_DEF-123".into(),
            join_url: join.into(),
            expires_at: now + 600_000,
            created_at: now,
            note: Some("Turno".into()),
            qr_size: qr.size,
            qr_modules: qr.modules,
            qr_svg: qr.svg,
        };
        let mut state = crate::State {
            role: crate::Role::CourierAdmin,
            ..Default::default()
        };
        state.fleet.action_pending = Some(ActionKind::InviteCreate);
        state.fleet.pending_invite_note = Some("Turno".into());
        state.fleet.clear_secret();
        let mut tx = rune::Tx::default();
        super::actions::handle_event(
            &mut state,
            FleetEvent::InviteCreated(Box::new(dto)),
            &mut tx,
        );
        assert!(state.fleet.created_invite.is_none(), "late token dropped");
        assert!(state.fleet.action_pending.is_none());
        assert!(!state.fleet.discard_invite_result);
    }

    #[test]
    fn courier_deleted_event_removes_record_and_selection() {
        let now = 1_700_000_000_000;
        let mut state = crate::State {
            role: crate::Role::CourierAdmin,
            ..Default::default()
        };
        state.fleet.couriers = vec![courier(now, now)];
        state.fleet.selected_member = Some("12345678-aaaa-bbbb-cccc-000000000001".into());
        state.fleet.trail_member = Some("12345678-aaaa-bbbb-cccc-000000000001".into());
        state.fleet.action_pending = Some(ActionKind::CourierDelete);
        let mut tx = rune::Tx::default();
        super::actions::handle_event(
            &mut state,
            FleetEvent::CourierDeleted(Box::new(fleet_protocol::types::CourierDeleteResponse {
                member_id: "12345678-aaaa-bbbb-cccc-000000000001".into(),
                server_time: now,
            })),
            &mut tx,
        );
        assert!(state.fleet.couriers.is_empty());
        assert!(state.fleet.selected_member.is_none());
        assert!(state.fleet.trail_member.is_none());
        assert!(state.fleet.action_pending.is_none());
        assert!(state.fleet.needs_refresh);
        assert_eq!(
            state.toasts.last().map(|toast| toast.text.as_str()),
            Some("Courier eliminado del Fleet Node")
        );
    }

    #[test]
    fn shared_profile_names_courier_and_surfaces_metrics() {
        let now = 1_700_000_000_000;
        let mut c = courier(now, now);
        assert_eq!(super::courier_label(&c), "Courier 12345678");
        assert!(super::courier_shared_summary(&c).is_none());
        assert!(super::courier_metrics_summary(&c).is_none());
        c.member.profile = Some(fleet_protocol::types::MemberProfile {
            display_name: "Ana Rojas".into(),
            cedula: Some("1-0260-0953".into()),
            email: Some("ana@example.test".into()),
            phone: None,
            vehicle_name: Some("Motocicleta".into()),
            vehicle_plate: Some("ABC123".into()),
            service_area: Some("San José centro".into()),
            metrics: Some(fleet_protocol::types::SharedMetrics {
                deliveries_total: Some(184),
                deliveries_last_30_days: Some(37),
                rating_average: Some(4.8),
                rating_count: Some(51),
            }),
            shared_at: now,
        });
        assert_eq!(super::courier_label(&c), "Ana Rojas");
        assert_eq!(
            super::courier_shared_summary(&c).as_deref(),
            Some("San José centro · Motocicleta · Placa ABC123 · Cédula 1-0260-0953")
        );
        let lines = super::courier_shared_contact_lines(&c);
        assert!(lines.iter().any(|line| line.contains("ana@example.test")));
        assert!(lines.iter().any(|line| line == "Placa: ABC123"));
        assert!(lines.iter().any(|line| line == "Cédula: 1-0260-0953"));
        c.member.profile.as_mut().unwrap().cedula = None;
        assert!(
            super::courier_shared_contact_lines(&c)
                .iter()
                .any(|line| line == "Cédula: no compartida")
        );
        assert_eq!(
            super::courier_metrics_summary(&c).as_deref(),
            Some("184 entregas · 37 en 30 días · ★ 4.8 (51)")
        );
    }
