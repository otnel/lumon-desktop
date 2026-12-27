mod common;

use common::*;
use fleet_protocol::types::*;
use serde_json::json;

#[tokio::test]
async fn admin_publishes_and_clears_fleet_profile() {
    let env = TestEnv::start().await;

    // Fresh nodes do not expose an empty fleet descriptor.
    let caps: Capabilities = env
        .public_get("/fleet/v1/capabilities")
        .await
        .json()
        .await
        .unwrap();
    assert!(caps.fleet.is_none());

    // Admin token is required.
    let resp = env
        .http
        .put(format!("{}/fleet/v1/admin/profile", env.base))
        .json(&json!({ "agencyName": "Agencia Limón" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);

    let resp = env
        .admin(
            reqwest::Method::PUT,
            "/fleet/v1/admin/profile",
            Some(json!({
                "agencyName": " Agencia Limón ",
                "nodeName": "Fleet Central",
                "operatorName": "María Solís",
                "location": "San José, Costa Rica"
            })),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let updated: FleetProfileResponse = resp.json().await.unwrap();
    let fleet = updated.fleet.expect("fleet profile returned");
    assert_eq!(fleet.agency_name.as_deref(), Some("Agencia Limón"));
    assert_eq!(fleet.location.as_deref(), Some("San José, Costa Rica"));

    // Capabilities now carries the public identity & place.
    let caps: Capabilities = env
        .public_get("/fleet/v1/capabilities")
        .await
        .json()
        .await
        .unwrap();
    let fleet = caps.fleet.expect("fleet profile in capabilities");
    assert_eq!(fleet.agency_name.as_deref(), Some("Agencia Limón"));
    assert_eq!(fleet.node_name.as_deref(), Some("Fleet Central"));
    assert_eq!(fleet.operator_name.as_deref(), Some("María Solís"));
    assert_eq!(fleet.location.as_deref(), Some("San José, Costa Rica"));

    // Anonymous public descriptor still never leaks secrets or admin data.
    let raw = env
        .public_get("/fleet/v1/capabilities")
        .await
        .text()
        .await
        .unwrap()
        .to_lowercase();
    for forbidden in ["jwks", "admintoken", "dbpath", "secret", "private"] {
        assert!(!raw.contains(forbidden), "capabilities leaked {forbidden}");
    }

    // Clearing the profile removes it again.
    let resp = env
        .admin(
            reqwest::Method::PUT,
            "/fleet/v1/admin/profile",
            Some(json!({})),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let cleared: FleetProfileResponse = resp.json().await.unwrap();
    assert!(cleared.fleet.is_none());
    let caps: Capabilities = env
        .public_get("/fleet/v1/capabilities")
        .await
        .json()
        .await
        .unwrap();
    assert!(caps.fleet.is_none());
}

#[tokio::test]
async fn courier_shares_and_withdraws_profile_for_desktop() {
    let env = TestEnv::start().await;
    let sess = env.login("ana").await;

    // Requires a session.
    let resp = env
        .http
        .put(format!("{}/fleet/v1/me/profile", env.base))
        .json(&json!({ "profile": { "displayName": "Ana Rojas" } }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);

    // Sharing personal details.
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::PUT,
            "/fleet/v1/me/profile",
            Some(json!({
                "profile": {
                    "displayName": "Ana Rojas",
                    "cedula": "1-0260-0953",
                    "email": "ana@example.test",
                    "vehicleName": "Motocicleta Honda",
                    "vehiclePlate": "ABC123",
                    "serviceArea": "San José centro",
                    "metrics": {
                        "deliveriesTotal": 184,
                        "deliveriesLast30Days": 37,
                        "ratingAverage": 4.8,
                        "ratingCount": 51
                    }
                }
            })),
        )
        .await;
    assert_eq!(resp.status(), 200, "profile update failed");
    let updated: ProfileUpdateResponse = resp.json().await.unwrap();
    let profile = updated.profile.expect("shared profile returned");
    assert_eq!(profile.display_name, "Ana Rojas");
    assert_eq!(profile.cedula.as_deref(), Some("1-0260-0953"));
    assert_eq!(profile.email.as_deref(), Some("ana@example.test"));
    assert_eq!(profile.vehicle_plate.as_deref(), Some("ABC123"));
    let metrics = profile.metrics.as_ref().expect("shared metrics");
    assert_eq!(metrics.deliveries_total, Some(184));
    assert_eq!(metrics.deliveries_last_30_days, Some(37));
    assert_eq!(metrics.rating_average, Some(4.8));
    assert_eq!(metrics.rating_count, Some(51));
    assert!(profile.shared_at > 0);

    // The desktop roster now shows who the courier is.
    let roster: CourierListResponse = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/couriers", None)
        .await
        .json()
        .await
        .unwrap();
    let courier = roster
        .couriers
        .iter()
        .find(|c| c.member.id == sess.join.member_id)
        .expect("courier in roster");
    let shared = courier.member.profile.as_ref().expect("shared profile");
    assert_eq!(shared.display_name, "Ana Rojas");
    assert_eq!(shared.cedula.as_deref(), Some("1-0260-0953"));
    assert_eq!(shared.service_area.as_deref(), Some("San José centro"));
    let roster_metrics = shared.metrics.as_ref().expect("roster metrics");
    assert_eq!(roster_metrics.deliveries_total, Some(184));
    assert_eq!(roster_metrics.rating_average, Some(4.8));

    // The profile change is published to the durable event feed / live
    // WebSocket so the desktop roster updates without a manual refresh.
    let events: EventsResponse = env
        .admin(
            reqwest::Method::GET,
            "/fleet/v1/admin/events?types=member.profile_updated",
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let event = events.events.last().expect("profile update event");
    assert_eq!(event.kind, "member.profile_updated");
    assert_eq!(
        event.payload["memberId"].as_str(),
        Some(sess.join.member_id.as_str())
    );
    assert_eq!(event.payload["profile"]["displayName"], "Ana Rojas");
    assert_eq!(event.payload["profile"]["cedula"], "1-0260-0953");

    // `/me` also reports the profile to the owner.
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::GET,
            "/fleet/v1/me",
            None,
        )
        .await;
    assert_eq!(resp.status(), 200);
    let me: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(me["member"]["profile"]["displayName"], "Ana Rojas");

    // Empty display name is rejected and does not erase the saved profile.
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::PUT,
            "/fleet/v1/me/profile",
            Some(json!({ "profile": { "displayName": "   " } })),
        )
        .await;
    assert_eq!(resp.status(), 400);

    // Withdrawing removes it from the roster.
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::PUT,
            "/fleet/v1/me/profile",
            Some(json!({ "profile": null })),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let withdrawn: ProfileUpdateResponse = resp.json().await.unwrap();
    assert!(withdrawn.profile.is_none());
    let roster: CourierListResponse = env
        .admin(reqwest::Method::GET, "/fleet/v1/admin/couriers", None)
        .await
        .json()
        .await
        .unwrap();
    let courier = roster
        .couriers
        .iter()
        .find(|c| c.member.id == sess.join.member_id)
        .expect("courier in roster");
    assert!(courier.member.profile.is_none());

    // Withdrawing also publishes a delta carrying a null profile.
    let events: EventsResponse = env
        .admin(
            reqwest::Method::GET,
            "/fleet/v1/admin/events?types=member.profile_updated",
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let event = events.events.last().expect("profile withdraw event");
    assert_eq!(event.kind, "member.profile_updated");
    assert!(event.payload["profile"].is_null());
}
