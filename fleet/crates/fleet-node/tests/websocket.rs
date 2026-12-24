mod common;

use common::*;
use fleet_protocol::tokens::generate_uuid_v4;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

fn ws_url(env: &TestEnv, query: &str) -> String {
    format!("ws://{}/fleet/v1/admin/live{}", env.addr, query)
}

fn request_with(
    url: &str,
    headers: &[(&str, &str)],
) -> tokio_tungstenite::tungstenite::http::Request<()> {
    use tokio_tungstenite::tungstenite::http::{HeaderName, HeaderValue};
    let mut req = url.into_client_request().unwrap();
    for (name, value) in headers {
        let name = HeaderName::from_bytes(name.as_bytes()).unwrap();
        let value = HeaderValue::from_str(value).unwrap();
        req.headers_mut().insert(name, value);
    }
    req
}

async fn next_json(ws: &mut Ws, timeout_ms: u64) -> Option<Value> {
    let fut = async {
        loop {
            match ws.next().await {
                Some(Ok(Message::Text(text))) => {
                    return Some(serde_json::from_str(text.as_str()).expect("server JSON frame"));
                }
                Some(Ok(Message::Ping(_))) | Some(Ok(Message::Pong(_))) => continue,
                Some(Ok(Message::Close(_))) | None => return None,
                Some(Ok(_)) => continue,
                Some(Err(_)) => return None,
            }
        }
    };
    tokio::time::timeout(Duration::from_millis(timeout_ms), fut)
        .await
        .ok()
        .flatten()
}

#[tokio::test]
async fn ws_snapshot_then_live_delta_ping_and_heartbeat() {
    let env = TestEnv::start().await;
    let sess = env.login("ws").await;
    let shift = env.start_shift(&sess).await;

    // Open a WebSocket authenticated at handshake via Authorization + Origin.
    let url = ws_url(&env, "");
    let origin = env.base.clone();
    let req = request_with(
        &url,
        &[
            ("authorization", &format!("Bearer {ADMIN_TOKEN}")),
            ("origin", &origin),
        ],
    );
    let (mut ws, response) = connect_async(req).await.expect("handshake should succeed");
    assert_eq!(response.status(), 101);

    // First frame is always a snapshot.
    let snapshot = next_json(&mut ws, 2_000).await.expect("snapshot frame");
    assert_eq!(snapshot["type"], "snapshot");
    assert_eq!(snapshot["resync"], true);
    let snapshot_cursor = snapshot["cursor"].as_i64().unwrap();
    assert!(snapshot_cursor >= 2);
    assert!(snapshot["serverTime"].as_i64().unwrap() > 0);
    assert_eq!(snapshot["couriers"].as_array().unwrap().len(), 1);
    assert_eq!(snapshot["couriers"][0]["member"]["id"], sess.join.member_id);
    assert_eq!(snapshot["couriers"][0]["activeShift"]["id"], shift.id);
    assert_eq!(snapshot["openIncidents"].as_array().unwrap().len(), 0);
    assert_eq!(snapshot["metrics"]["activeShifts"], 1);

    // A HTTP location batch committed after the snapshot produces a delta.
    let event_id = generate_uuid_v4();
    let resp = env
        .send_dpop(
            &sess.actor,
            &sess.session.session_token,
            reqwest::Method::POST,
            "/fleet/v1/locations/batch",
            Some(location_batch(
                &shift.id,
                vec![sample_location(&event_id, 5, now_ms() - 500, 9.93, -84.08)],
            )),
        )
        .await;
    assert_eq!(resp.status(), 200);
    let delta = next_json(&mut ws, 2_000).await.expect("delta frame");
    assert_eq!(delta["type"], "delta");
    let delta_cursor = delta["cursor"].as_i64().unwrap();
    assert!(delta_cursor > snapshot_cursor);
    assert_eq!(delta["event"]["type"], "location.updated");
    assert_eq!(delta["event"]["payload"]["memberId"], sess.join.member_id);
    assert_eq!(delta["event"]["payload"]["lat"], 9.93);
    assert_eq!(delta["event"]["payload"]["applied"], true);

    // Incident creation is delivered as the next delta in cursor order.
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
                "description": "live incident"
            })),
        )
        .await;
    assert_eq!(resp.status(), 201);
    let delta = next_json(&mut ws, 2_000).await.expect("incident delta");
    assert_eq!(delta["type"], "delta");
    assert!(delta["cursor"].as_i64().unwrap() > delta_cursor);
    assert_eq!(delta["event"]["type"], "incident.created");
    assert_eq!(delta["event"]["payload"]["incident"]["status"], "open");

    // Client ping receives pong.
    ws.send(Message::Text(r#"{"type":"ping"}"#.into()))
        .await
        .unwrap();
    let pong = next_json(&mut ws, 2_000).await.expect("pong frame");
    assert_eq!(pong["type"], "pong");
    assert!(pong["cursor"].as_i64().unwrap() >= delta["cursor"].as_i64().unwrap());

    // Heartbeat arrives within the configured 1 second interval.
    let heartbeat = next_json(&mut ws, 3_000).await.expect("heartbeat frame");
    assert_eq!(heartbeat["type"], "heartbeat");
    assert!(heartbeat["cursor"].as_i64().unwrap() >= snapshot_cursor);
    assert!(heartbeat["serverTime"].as_i64().unwrap() > 0);

    let _ = ws.close(None).await;
}

#[tokio::test]
async fn ws_rejects_missing_or_wrong_auth_and_tokens_in_url() {
    let env = TestEnv::start().await;

    // Missing Authorization.
    let req = request_with(&ws_url(&env, ""), &[]);
    let err = connect_async(req).await.expect_err("no auth must fail");
    let status = match err {
        tokio_tungstenite::tungstenite::Error::Http(resp) => resp.status().as_u16(),
        other => panic!("expected HTTP error, got {other:?}"),
    };
    assert_eq!(status, 401);

    // Wrong token.
    let req = request_with(&ws_url(&env, ""), &[("authorization", "Bearer wrong")]);
    let err = connect_async(req).await.expect_err("wrong auth must fail");
    let status = match err {
        tokio_tungstenite::tungstenite::Error::Http(resp) => resp.status().as_u16(),
        other => panic!("expected HTTP error, got {other:?}"),
    };
    assert_eq!(status, 401);

    // Token in the URL is rejected even without a header, and also when a
    // valid Authorization header is present.
    let query = format!("?token={ADMIN_TOKEN}");
    let req = request_with(&ws_url(&env, &query), &[]);
    let err = connect_async(req).await.expect_err("URL token must fail");
    let status = match err {
        tokio_tungstenite::tungstenite::Error::Http(resp) => resp.status().as_u16(),
        other => panic!("expected HTTP error, got {other:?}"),
    };
    assert_eq!(status, 400);

    let req = request_with(
        &ws_url(&env, &query),
        &[("authorization", &format!("Bearer {ADMIN_TOKEN}"))],
    );
    let err = connect_async(req).await.expect_err("URL token must fail");
    let status = match err {
        tokio_tungstenite::tungstenite::Error::Http(resp) => resp.status().as_u16(),
        other => panic!("expected HTTP error, got {other:?}"),
    };
    assert_eq!(status, 400);

    // Session tokens are not accepted either; only the admin Bearer header is.
    let sess = env.login("ws-auth").await;
    let req = request_with(
        &ws_url(&env, ""),
        &[(
            "authorization",
            &format!("DPoP {}", sess.session.session_token),
        )],
    );
    let err = connect_async(req)
        .await
        .expect_err("courier token must fail");
    let status = match err {
        tokio_tungstenite::tungstenite::Error::Http(resp) => resp.status().as_u16(),
        other => panic!("expected HTTP error, got {other:?}"),
    };
    assert_eq!(status, 401);
}

#[tokio::test]
async fn ws_validates_origin_when_present_and_accepts_absent_origin() {
    let env = TestEnv::start().await;

    // Cross-origin browser handshake is rejected.
    let req = request_with(
        &ws_url(&env, ""),
        &[
            ("authorization", &format!("Bearer {ADMIN_TOKEN}")),
            ("origin", "https://evil.example"),
        ],
    );
    let err = connect_async(req).await.expect_err("bad origin must fail");
    let status = match err {
        tokio_tungstenite::tungstenite::Error::Http(resp) => resp.status().as_u16(),
        other => panic!("expected HTTP error, got {other:?}"),
    };
    assert_eq!(status, 403);

    // "null" origin is rejected.
    let req = request_with(
        &ws_url(&env, ""),
        &[
            ("authorization", &format!("Bearer {ADMIN_TOKEN}")),
            ("origin", "null"),
        ],
    );
    let err = connect_async(req).await.expect_err("null origin must fail");
    let status = match err {
        tokio_tungstenite::tungstenite::Error::Http(resp) => resp.status().as_u16(),
        other => panic!("expected HTTP error, got {other:?}"),
    };
    assert_eq!(status, 403);

    // No Origin (native desktop client) is accepted.
    let req = request_with(
        &ws_url(&env, ""),
        &[("authorization", &format!("Bearer {ADMIN_TOKEN}"))],
    );
    let (mut ws, _) = connect_async(req).await.expect("no origin should pass");
    let snapshot = next_json(&mut ws, 2_000).await.expect("snapshot");
    assert_eq!(snapshot["type"], "snapshot");
    let _ = ws.close(None).await;

    // Same-origin is accepted.
    let origin = env.base.clone();
    let req = request_with(
        &ws_url(&env, ""),
        &[
            ("authorization", &format!("Bearer {ADMIN_TOKEN}")),
            ("origin", &origin),
        ],
    );
    let (mut ws, _) = connect_async(req).await.expect("same origin should pass");
    let snapshot = next_json(&mut ws, 2_000).await.expect("snapshot");
    assert_eq!(snapshot["type"], "snapshot");
    let _ = ws.close(None).await;
}

#[tokio::test]
async fn ws_connection_limit_is_enforced() {
    let env = TestEnv::start_with(|cfg, _| {
        cfg.max_live_connections = 1;
    })
    .await;
    let origin = env.base.clone();
    let headers = [
        ("authorization", format!("Bearer {ADMIN_TOKEN}")),
        ("origin", origin),
    ];
    let req = request_with(
        &ws_url(&env, ""),
        &[
            ("authorization", headers[0].1.as_str()),
            ("origin", headers[1].1.as_str()),
        ],
    );
    let (mut first, response) = connect_async(req).await.expect("first connection");
    assert_eq!(response.status(), 101);
    let snapshot = next_json(&mut first, 2_000).await.expect("snapshot");
    assert_eq!(snapshot["type"], "snapshot");

    let req = request_with(
        &ws_url(&env, ""),
        &[
            ("authorization", &format!("Bearer {ADMIN_TOKEN}")),
            ("origin", &env.base),
        ],
    );
    let err = connect_async(req)
        .await
        .expect_err("second connection must hit limit");
    let status = match err {
        tokio_tungstenite::tungstenite::Error::Http(resp) => resp.status().as_u16(),
        other => panic!("expected HTTP error, got {other:?}"),
    };
    assert_eq!(status, 429);
    let _ = first.close(None).await;
}
