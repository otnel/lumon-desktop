//! Public, unauthenticated Fleet v1 endpoints: capabilities.

use axum::extract::State;
use axum::http::{StatusCode, Uri};
use axum::response::Response;
use fleet_protocol::types::*;
use fleet_protocol::{
    CLOCK_SKEW_SECS, CREDENTIAL_TYP, DPOP_TYP, MAX_ACCURACY_METERS, MAX_LOCATION_BATCH_BYTES,
    MAX_LOCATION_BATCH_EVENTS, PROTOCOL_VERSION, SERVICE_NAME,
};

use crate::error::{json_response, ApiError, RequestId};
use crate::state::{blocking_store, AppState};

/// `GET /fleet/v1/capabilities` — minimal public descriptor. No keys, tokens,
/// database paths or operational data are exposed.
pub async fn capabilities(State(state): State<AppState>, req_id: RequestId, uri: Uri) -> Response {
    let result: Result<Capabilities, ApiError> = async {
        let store = state.store.clone();
        let (descriptor_epoch, _schema_version, fleet) = blocking_store(move || {
            let (epoch, schema) = store.node_descriptor()?;
            let fleet = store.node_fleet_profile()?;
            Ok((epoch, schema, fleet))
        })
        .await?;
        let admin_enabled = state.config.admin_token.is_some();
        Ok(Capabilities {
            service: SERVICE_NAME.into(),
            protocol: PROTOCOL_VERSION.into(),
            node_id: state.config.node_id.clone(),
            agency_id: state.config.agency_id.clone(),
            descriptor_epoch,
            issuer: state.config.issuer.clone(),
            fleet,
            server_time: fleet_protocol::unix_millis(),
            limits: CapabilitiesLimits {
                location_batch_events: MAX_LOCATION_BATCH_EVENTS,
                location_batch_bytes: MAX_LOCATION_BATCH_BYTES,
                invite_ttl_seconds: state.config.invite_ttl_secs,
                session_ttl_seconds: state.config.session_ttl_secs,
                clock_skew_seconds: CLOCK_SKEW_SECS,
                dpop_replay_ttl_seconds: state.config.dpop_replay_ttl_secs,
                max_accuracy_meters: MAX_ACCURACY_METERS,
                location_interval_seconds: state.config.location_interval_seconds,
                max_live_connections: state.config.max_live_connections,
            },
            auth: CapabilitiesAuth {
                credential_alg: "ES256".into(),
                credential_typ: CREDENTIAL_TYP.into(),
                dpop_alg: "ES256".into(),
                dpop_typ: DPOP_TYP.into(),
                dpop_header: "DPoP".into(),
                authorization_scheme: "DPoP".into(),
                admin_scheme: "Bearer".into(),
            },
            features: CapabilitiesFeatures {
                join: true,
                session: true,
                shifts: true,
                locations: true,
                incidents: true,
                admin_http: admin_enabled,
                admin_live: admin_enabled,
                qr: true,
            },
        })
    }
    .await;
    json_response(StatusCode::OK, &req_id, uri.path(), result)
}
