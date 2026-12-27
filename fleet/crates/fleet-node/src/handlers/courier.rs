//! Courier-facing endpoints. Actor, member, device and tenant always come from
//! the verified credential/session, never from the request body.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::Response;
use fleet_protocol::types::*;
use fleet_protocol::{
    MAX_LOCATION_BATCH_BYTES, MAX_LOCATION_BATCH_EVENTS, SCOPE_JOIN, SCOPE_SESSION,
};

use crate::auth::{verify_credential_request, verify_session_request};
use crate::error::{json_response, ApiError, RequestId};
use crate::handlers::{now_pair, parse_json, parse_optional_json, validate_id};
use crate::state::{blocking_store, AppState};

/// `POST /fleet/v1/join`: credential JWS + DPoP + one-time invite token.
pub async fn join(
    State(state): State<AppState>,
    req_id: RequestId,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let result: Result<JoinResponse, ApiError> = async {
        // Validate body shape before consuming the DPoP jti.
        let req: JoinRequest = parse_json(&body, 8 * 1024, "join request")?;
        if req.invite_token.trim().is_empty() || req.invite_token.len() > 256 {
            return Err(ApiError::bad_request(
                "invalid_invite_token",
                "inviteToken must be 1..=256 characters",
            ));
        }
        let (now_secs, now_ms) = now_pair();
        let (_dpop, credential) = verify_credential_request(
            &state.keys,
            &state.store,
            &state.config,
            &method,
            &uri,
            &headers,
            SCOPE_JOIN,
            now_secs,
            now_ms,
        )
        .await?;

        let policy = state.courier_policy();
        let store = state.store.clone();
        let sub = credential.sub;
        let epoch = credential.verification_epoch;
        let jkt = credential.jkt;
        let invite_token = req.invite_token;
        let idem_ttl = state.config.idempotency_ttl_secs;
        let node_id = state.config.node_id.clone();
        let agency_id = state.config.agency_id.clone();
        let outcome = blocking_store(move || {
            store.redeem_invite(
                &sub,
                epoch,
                &jkt,
                &invite_token,
                &policy,
                now_ms,
                idem_ttl,
                &node_id,
                &agency_id,
            )
        })
        .await?;
        state.publish(outcome.events);
        Ok(outcome.response)
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `POST /fleet/v1/session`: exchange a short-lived Core credential for a
/// local session capped by credential expiry and `session_ttl_secs`.
pub async fn create_session(
    State(state): State<AppState>,
    req_id: RequestId,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let result: Result<SessionResponse, ApiError> = async {
        let value: serde_json::Value = parse_optional_json(&body, 4 * 1024, "session request")?;
        if !(value.is_null() || value.is_object()) {
            return Err(ApiError::bad_request(
                "invalid_json",
                "session request must be a JSON object or empty",
            ));
        }
        let (now_secs, now_ms) = now_pair();
        let (_dpop, credential) = verify_credential_request(
            &state.keys,
            &state.store,
            &state.config,
            &method,
            &uri,
            &headers,
            SCOPE_SESSION,
            now_secs,
            now_ms,
        )
        .await?;
        let policy = state.courier_policy();
        let store = state.store.clone();
        let sub = credential.sub;
        let jkt = credential.jkt;
        let epoch = credential.verification_epoch;
        let credential_expires_at_ms = credential.exp.saturating_mul(1000);
        let ttl_secs = state.config.session_ttl_secs;
        let agency_id = state.config.agency_id.clone();
        let node_id = state.config.node_id.clone();
        let outcome = blocking_store(move || {
            store.create_session(
                &sub,
                &jkt,
                epoch,
                credential_expires_at_ms,
                ttl_secs,
                now_ms,
                &policy,
                &agency_id,
                &node_id,
            )
        })
        .await?;
        Ok(outcome.response)
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

fn authenticate(
    state: &AppState,
    method: &Method,
    uri: &Uri,
    headers: &HeaderMap,
    now_secs: i64,
    now_ms: i64,
) -> Result<crate::store::AuthContext, ApiError> {
    verify_session_request(
        &state.store,
        &state.config,
        method,
        uri,
        headers,
        now_secs,
        now_ms,
    )
}

/// `POST /fleet/v1/shifts`: start a shift or return the existing active shift.
pub async fn start_shift(
    State(state): State<AppState>,
    req_id: RequestId,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let result: Result<StartShiftResponse, ApiError> = async {
        let (now_secs, now_ms) = now_pair();
        let auth = authenticate(&state, &method, &uri, &headers, now_secs, now_ms)?;
        let value: serde_json::Value = parse_optional_json(&body, 2 * 1024, "start shift request")?;
        if !(value.is_null() || value.is_object()) {
            return Err(ApiError::bad_request(
                "invalid_json",
                "start shift request must be a JSON object or empty",
            ));
        }
        let store = state.store.clone();
        let outcome = blocking_store(move || store.start_shift(&auth, now_ms)).await?;
        state.publish(outcome.events);
        Ok(StartShiftResponse {
            shift: outcome.shift,
            resumed: outcome.resumed,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `POST /fleet/v1/shifts/{id}/end`: idempotent end of the caller's own shift.
pub async fn end_shift(
    State(state): State<AppState>,
    req_id: RequestId,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    Path(shift_id): Path<String>,
) -> Response {
    let result: Result<EndShiftResponse, ApiError> = async {
        let (now_secs, now_ms) = now_pair();
        let auth = authenticate(&state, &method, &uri, &headers, now_secs, now_ms)?;
        validate_id(&shift_id, "shift id")?;
        let store = state.store.clone();
        let outcome = blocking_store(move || store.end_shift(&auth, &shift_id, now_ms)).await?;
        state.publish(outcome.events);
        Ok(EndShiftResponse {
            shift: outcome.shift,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `POST /fleet/v1/locations/batch`: latest-only GPS ingestion.
pub async fn locations_batch(
    State(state): State<AppState>,
    req_id: RequestId,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let result: Result<LocationBatchAck, ApiError> = async {
        let (now_secs, now_ms) = now_pair();
        let auth = authenticate(&state, &method, &uri, &headers, now_secs, now_ms)?;
        if body.len() > MAX_LOCATION_BATCH_BYTES {
            return Err(ApiError::payload_too_large(
                "location_batch_too_large",
                format!("location batch exceeds {MAX_LOCATION_BATCH_BYTES} bytes"),
            ));
        }
        let req: LocationBatchRequest =
            parse_json(&body, MAX_LOCATION_BATCH_BYTES, "location batch")?;
        validate_id(&req.batch_id, "batchId")?;
        validate_id(&req.shift_id, "shiftId")?;
        if req.events.is_empty() {
            return Err(ApiError::bad_request(
                "empty_location_batch",
                "location batch must contain at least one event",
            ));
        }
        if req.events.len() > MAX_LOCATION_BATCH_EVENTS {
            return Err(ApiError::payload_too_large(
                "too_many_location_events",
                format!("location batch may contain at most {MAX_LOCATION_BATCH_EVENTS} events"),
            ));
        }
        let store = state.store.clone();
        let idem_ttl = state.config.idempotency_ttl_secs;
        let outcome =
            blocking_store(move || store.ingest_location_batch(&auth, &req, now_ms, idem_ttl))
                .await?;
        state.publish(outcome.events);
        Ok(outcome.ack)
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `POST /fleet/v1/incidents`: report a private incident.
pub async fn create_incident(
    State(state): State<AppState>,
    req_id: RequestId,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let result: Result<Incident, ApiError> = async {
        let (now_secs, now_ms) = now_pair();
        let auth = authenticate(&state, &method, &uri, &headers, now_secs, now_ms)?;
        let req: IncidentCreateRequest = parse_json(&body, 16 * 1024, "incident request")?;
        let store = state.store.clone();
        let outcome =
            blocking_store(move || store.create_incident_for_courier(&auth, &req, now_ms)).await?;
        state.publish(outcome.events);
        Ok(outcome.incident)
    }
    .await;
    json_response(StatusCode::CREATED, &req_id, uri.path(), result)
}

/// `GET /fleet/v1/incidents`: the caller's own incidents.
pub async fn list_my_incidents(
    State(state): State<AppState>,
    req_id: RequestId,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let result: Result<IncidentListResponse, ApiError> = async {
        let (now_secs, now_ms) = now_pair();
        let auth = authenticate(&state, &method, &uri, &headers, now_secs, now_ms)?;
        let store = state.store.clone();
        let incidents =
            blocking_store(move || store.list_incidents_for_member(&auth.member_id)).await?;
        Ok(IncidentListResponse {
            incidents,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `GET /fleet/v1/me`: member, device, session, active shift and latest
/// position for the authenticated courier only.
pub async fn me(
    State(state): State<AppState>,
    req_id: RequestId,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let result: Result<MeResponse, ApiError> = async {
        let (now_secs, now_ms) = now_pair();
        let auth = authenticate(&state, &method, &uri, &headers, now_secs, now_ms)?;
        let store = state.store.clone();
        let response = blocking_store(move || store.me(&auth, now_ms)).await?;
        Ok(response)
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `PUT /fleet/v1/me/profile`: share (or withdraw, with `profile: null`) the
/// courier's personal details with the fleet's LUMON Desktop console. The
/// actor always comes from the verified session, never the body.
pub async fn update_profile(
    State(state): State<AppState>,
    req_id: RequestId,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let result: Result<ProfileUpdateResponse, ApiError> = async {
        let req: ProfileUpdateRequest =
            parse_json(&body, 8 * 1024, "profile update request")?;
        let (now_secs, now_ms) = now_pair();
        let auth = authenticate(&state, &method, &uri, &headers, now_secs, now_ms)?;
        let store = state.store.clone();
        let input = req.profile;
        let outcome = blocking_store(move || {
            store.update_member_profile(&auth, input.as_ref(), now_ms)
        })
        .await?;
        state.publish(outcome.events);
        Ok(ProfileUpdateResponse {
            profile: outcome.profile,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}
