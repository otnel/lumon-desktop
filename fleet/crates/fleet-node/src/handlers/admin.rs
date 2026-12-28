//! Admin HTTP endpoints protected by the configured Bearer token.

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use fleet_protocol::qr::{generate_qr, join_url_with_origin};
use fleet_protocol::types::*;
use std::collections::HashMap;

use crate::auth::require_admin;
use crate::error::{json_response, ApiError, RequestId};
use crate::handlers::{
    now_pair, parse_json, parse_optional_json, query_i64, query_limit, validate_id, ReasonBody,
};
use crate::state::{blocking_store, AppState};

const ADMIN_ACTOR: &str = "admin";

fn require_admin_headers(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    require_admin(&state.config, headers)
}

/// `PUT /fleet/v1/admin/profile` — publish the fleet's identity & place
/// (agency name, node name, operator, location) shown to couriers and desks.
pub async fn set_profile(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let result: Result<FleetProfileResponse, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        let req: FleetProfile =
            parse_optional_json(&body, 4 * 1024, "fleet profile request")?;
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let fleet = blocking_store(move || {
            store.set_node_fleet_profile(&req, ADMIN_ACTOR, now_ms)
        })
        .await?;
        Ok(FleetProfileResponse {
            fleet,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `POST /fleet/v1/admin/invites` — create a one-time invite and return its
/// token, deep link, QR matrix and QR SVG exactly once.
pub async fn create_invite(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let result: Result<InviteCreated, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        let req: InviteCreateRequest =
            parse_optional_json(&body, 4 * 1024, "invite create request")?;
        if let Some(note) = &req.note {
            if note.len() > crate::store::MAX_NOTE_LEN {
                return Err(ApiError::bad_request(
                    "invalid_note",
                    "note must be at most 512 characters",
                ));
            }
        }
        let ttl = match req.ttl_seconds {
            None => state.config.invite_ttl_secs,
            Some(v) if (1..=600).contains(&v) => i64::from(v),
            Some(_) => {
                return Err(ApiError::bad_request(
                    "invalid_ttl",
                    "ttlSeconds must be between 1 and 600",
                ))
            }
        };
        let (_now_secs, now_ms) = now_pair();
        let store = state.store.clone();
        let note = req.note.clone();
        let outcome =
            blocking_store(move || store.create_invite(ADMIN_ACTOR, note.as_deref(), ttl, now_ms))
                .await?;
        state.publish(outcome.events);
        let link = join_url_with_origin(
            &state.config.node_id,
            &outcome.token,
            state.config.public_url.as_deref(),
        );
        let qr = generate_qr(&link).map_err(|_| {
            ApiError::internal("qr_generation_failed", "invite QR could not be generated")
        })?;
        Ok(InviteCreated {
            id: outcome.summary.id,
            token: outcome.token,
            join_url: link,
            expires_at: outcome.summary.expires_at,
            created_at: outcome.summary.created_at,
            note: outcome.summary.note,
            qr_size: qr.size,
            qr_modules: qr.modules,
            qr_svg: qr.svg,
        })
    }
    .await;
    json_response(StatusCode::CREATED, &req_id, uri.path(), result)
}

/// `GET /fleet/v1/admin/invites` — invite metadata, never tokens or hashes.
pub async fn list_invites(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let result: Result<InviteListResponse, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let invites = blocking_store(move || store.list_invites(now_ms)).await?;
        Ok(InviteListResponse {
            invites,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `POST /fleet/v1/admin/invites/{id}/revoke` — revoke a pending invite.
pub async fn revoke_invite(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    Path(invite_id): Path<String>,
    body: Bytes,
) -> Response {
    let result: Result<InviteRevokeResponse, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        validate_id(&invite_id, "invite id")?;
        let reason: ReasonBody = parse_optional_json(&body, 2 * 1024, "invite revoke request")?;
        let note = reason.text()?.map(ToOwned::to_owned);
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let outcome = blocking_store(move || {
            store.revoke_invite(&invite_id, ADMIN_ACTOR, note.as_deref(), now_ms)
        })
        .await?;
        state.publish(outcome.events);
        Ok(InviteRevokeResponse {
            invite: outcome.summary,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `POST /fleet/v1/admin/invites/{id}/delete` — permanently remove an invite
/// record. A pending invite stops being redeemable immediately.
pub async fn delete_invite(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    Path(invite_id): Path<String>,
    body: Bytes,
) -> Response {
    let result: Result<InviteDeleteResponse, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        validate_id(&invite_id, "invite id")?;
        let reason: ReasonBody = parse_optional_json(&body, 2 * 1024, "invite delete request")?;
        let note = reason.text()?.map(ToOwned::to_owned);
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let outcome = blocking_store(move || {
            store.delete_invite(&invite_id, ADMIN_ACTOR, note.as_deref(), now_ms)
        })
        .await?;
        state.publish(outcome.events);
        Ok(InviteDeleteResponse {
            invite_id: outcome.invite_id,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `GET /fleet/v1/admin/couriers` — roster with devices, shift, latest
/// position and active session count.
pub async fn list_couriers(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let result: Result<CourierListResponse, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let couriers = blocking_store(move || store.list_couriers(now_ms)).await?;
        Ok(CourierListResponse {
            couriers,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `GET /fleet/v1/admin/couriers/{id}/trail` — rolling ten-minute GPS trail
/// for the agency's live map. Older samples are never returned.
pub async fn courier_trail(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    Path(member_id): Path<String>,
) -> Response {
    let result: Result<LocationTrailResponse, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        validate_id(&member_id, "member id")?;
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let id_for_query = member_id.clone();
        let samples = blocking_store(move || store.location_trail(&id_for_query, now_ms)).await?;
        Ok(LocationTrailResponse {
            member_id,
            samples,
            window_seconds: (crate::store::LOCATION_TRAIL_MS / 1000) as u32,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

async fn revoke_courier_inner(
    state: AppState,
    headers: HeaderMap,
    member_id: String,
    reason: Option<String>,
) -> Result<CourierRevokeResponse, ApiError> {
    require_admin_headers(&state, &headers)?;
    validate_id(&member_id, "member id")?;
    if let Some(text) = &reason {
        if text.len() > crate::store::MAX_NOTE_LEN {
            return Err(ApiError::bad_request(
                "invalid_reason",
                "reason must be at most 512 characters",
            ));
        }
    }
    let (_, now_ms) = now_pair();
    let store = state.store.clone();
    let outcome = blocking_store(move || {
        store.revoke_courier(&member_id, ADMIN_ACTOR, reason.as_deref(), now_ms)
    })
    .await?;
    state.publish(outcome.events);
    Ok(CourierRevokeResponse {
        courier: outcome.courier,
        server_time: now_ms,
    })
}

/// `POST /fleet/v1/admin/couriers/{id}/revoke` — revoke membership, devices,
/// sessions and active shift.
pub async fn revoke_courier(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    Path(member_id): Path<String>,
    body: Bytes,
) -> Response {
    let result = async {
        let parsed: ReasonBody = parse_optional_json(&body, 2 * 1024, "courier revoke request")?;
        let reason = parsed.text()?.map(ToOwned::to_owned);
        revoke_courier_inner(state, headers, member_id, reason).await
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `POST /fleet/v1/admin/couriers/{id}/delete` - permanently remove a revoked
/// courier record and its device, session, shift, location and profile data.
pub async fn delete_courier(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    Path(member_id): Path<String>,
    body: Bytes,
) -> Response {
    let result: Result<CourierDeleteResponse, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        validate_id(&member_id, "member id")?;
        let reason: ReasonBody = parse_optional_json(&body, 2 * 1024, "courier delete request")?;
        let note = reason.text()?.map(ToOwned::to_owned);
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let outcome = blocking_store(move || {
            store.delete_courier(&member_id, ADMIN_ACTOR, note.as_deref(), now_ms)
        })
        .await?;
        state.publish(outcome.events);
        Ok(CourierDeleteResponse {
            member_id: outcome.member_id,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `PATCH /fleet/v1/admin/couriers/{id}` - currently accepts
/// `{"status":"revoked"}` and applies the same revocation as the revoke route.
pub async fn patch_courier(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    Path(member_id): Path<String>,
    body: Bytes,
) -> Response {
    let result = async {
        require_admin_headers(&state, &headers)?;
        let patch: PatchCourierRequest = parse_json(&body, 2 * 1024, "courier patch request")?;
        if patch.status != "revoked" {
            return Err(ApiError::bad_request(
                "unsupported_status",
                "only status `revoked` is supported",
            ));
        }
        revoke_courier_inner(state, headers, member_id, patch.reason).await
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `GET /fleet/v1/admin/metrics` — local aggregates, no GPS trail.
pub async fn metrics(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let result: Result<Metrics, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let metrics = blocking_store(move || store.metrics(now_ms)).await?;
        Ok(metrics)
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `GET /fleet/v1/admin/incidents` — list/triage feed, optional status filter.
pub async fn list_incidents(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let result: Result<IncidentListResponse, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        let status = match query.get("status").map(|s| s.trim()) {
            None | Some("") => None,
            Some(value) if is_valid_incident_status(value) => Some(value.to_string()),
            Some(_) => {
                return Err(ApiError::bad_request(
                    "invalid_query",
                    "status is not a supported incident status",
                ))
            }
        };
        let limit = query_limit(&query, 50, 500)?;
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let incidents =
            blocking_store(move || store.list_incidents(status.as_deref(), limit)).await?;
        Ok(IncidentListResponse {
            incidents,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `POST /fleet/v1/admin/incidents` — create an incident (member optional).
pub async fn create_incident(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let result: Result<Incident, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        let req: AdminIncidentCreateRequest =
            parse_json(&body, 16 * 1024, "admin incident request")?;
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let outcome =
            blocking_store(move || store.create_incident_as_admin(ADMIN_ACTOR, &req, now_ms))
                .await?;
        state.publish(outcome.events);
        Ok(outcome.incident)
    }
    .await;
    json_response(StatusCode::CREATED, &req_id, uri.path(), result)
}

/// `PATCH /fleet/v1/admin/incidents/{id}` — triage/resolve with strict state
/// transitions and audit.
pub async fn patch_incident(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    Path(incident_id): Path<String>,
    body: Bytes,
) -> Response {
    let result: Result<Incident, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        validate_id(&incident_id, "incident id")?;
        let patch: IncidentPatchRequest = parse_json(&body, 16 * 1024, "incident patch request")?;
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let outcome =
            blocking_store(move || store.patch_incident(&incident_id, &patch, ADMIN_ACTOR, now_ms))
                .await?;
        state.publish(outcome.events);
        Ok(outcome.incident)
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `GET /fleet/v1/admin/audit?after=<id>&limit=<n>` — audit feed cursor.
pub async fn audit(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let result: Result<AuditListResponse, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        let after = query_i64(&query, "after", 0)?;
        let cursor_alias = query.get("cursor").map(|s| {
            s.trim().parse::<i64>().map_err(|_| {
                ApiError::bad_request("invalid_query", "cursor must be a non-negative integer")
            })
        });
        let after = match cursor_alias {
            Some(Ok(v)) => v,
            Some(Err(e)) => return Err(e),
            None => after,
        };
        if after < 0 {
            return Err(ApiError::bad_request(
                "invalid_query",
                "cursor must be a non-negative integer",
            ));
        }
        let limit = query_limit(&query, 100, 500)?;
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let (events, next_cursor) = blocking_store(move || store.list_audit(after, limit)).await?;
        Ok(AuditListResponse {
            events,
            next_cursor,
            server_time: now_ms,
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `GET /fleet/v1/admin/events?cursor=<id>&limit=<n>&types=a,b` — durable event
/// feed. If the cursor fell behind retained history (or is ahead of the feed)
/// the response sets `resyncRequired` so clients take a new snapshot.
pub async fn events(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let result: Result<EventsResponse, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        let cursor = query_i64(&query, "cursor", 0)?;
        if cursor < 0 {
            return Err(ApiError::bad_request(
                "invalid_query",
                "cursor must be a non-negative integer",
            ));
        }
        let limit = query_limit(&query, 100, 500)?;
        let types: Option<Vec<String>> = query.get("types").map(|raw| {
            raw.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
        });
        let (_, now_ms) = now_pair();
        let store = state.store.clone();
        let response =
            blocking_store(move || store.list_events(cursor, limit, types.as_deref(), now_ms))
                .await?;
        Ok(response)
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `GET /fleet/v1/admin/storage` — report whether the database is encrypted.
pub async fn storage(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let result: Result<StorageStatus, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        Ok(StorageStatus {
            encrypted: state.store.is_encrypted(),
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}

/// `POST /fleet/v1/admin/shutdown` — request a graceful node shutdown.
/// Used by the managed desktop node to restart cleanly after enabling or
/// disabling database encryption. Requires the admin bearer token.
pub async fn shutdown(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let result: Result<ShutdownResponse, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        state.shutdown.notify_one();
        Ok(ShutdownResponse {
            shutting_down: true,
        })
    }
    .await;
    json_response(StatusCode::ACCEPTED, &req_id, uri.path(), result)
}

/// `POST /fleet/v1/admin/retention/apply` — apply retention policy in one
/// transaction. Optional `now` is for deterministic maintenance/tests.
pub async fn retention_apply(
    State(state): State<AppState>,
    req_id: RequestId,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let result: Result<RetentionReport, ApiError> = async {
        require_admin_headers(&state, &headers)?;
        let req: RetentionApplyRequest = parse_optional_json(&body, 2 * 1024, "retention request")?;
        let (_, now_ms) = now_pair();
        let now = req.now.unwrap_or(now_ms);
        if now <= 0 {
            return Err(ApiError::bad_request(
                "invalid_now",
                "now must be a positive epoch millisecond",
            ));
        }
        let scopes = req.scopes.unwrap_or_default();
        if !scopes.any() {
            return Err(ApiError::bad_request(
                "empty_retention_scope",
                "at least one retained dataset must be selected",
            ));
        }
        let config = state.config.clone();
        let store = state.store.clone();
        let outcome = blocking_store(move || {
            store.apply_retention(
                ADMIN_ACTOR,
                now,
                config.location_ttl_ms,
                config.event_retention_secs,
                config.audit_retention_secs,
                config.incident_retention_secs,
                config.invite_retention_secs,
                config.session_retention_secs,
                scopes,
            )
        })
        .await?;
        state.publish(outcome.events);
        Ok(outcome.report)
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}
