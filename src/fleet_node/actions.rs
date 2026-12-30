//! User actions, REST/WS event application and poll loop for the Fleet Node bridge.

use std::thread;
use std::time::Duration;

use fleet_protocol::types::{
    CourierDeleteResponse, CourierRevokeResponse, FleetProfileResponse, Incident,
    InviteCreateRequest, InviteCreated, InviteDeleteResponse, InviteRevokeResponse,
    InviteSummary, LocationTrailResponse, RetentionReport,
};

use super::client::{get_json, http_client, send_json, spawn_rest_fetch, spawn_ws_worker};
use super::config::{
    AUTO_REFRESH_INTERVAL_MS, FleetConfig, POLL_WAKE_MS,
};
use super::model::{
    ActionKind, CourierFix, CreatedInvite, FleetEvent, FleetState, FleetStatus, RestBundle,
    courier_fix, format_node_timestamp, node_category_label, node_incident_filter_matches,
    node_invite_status, node_severity, parse_live_frame, unix_ms, upsert_incident,
    OrderMetricsEnvelope,
};
use crate::State;
use crate::agency_ops;

/// Start the Fleet Node workers when both env vars are configured. Called on
/// interactive launch; headless snapshots stay deterministic and off-network.
pub(super) fn connect(s: &mut State, config: FleetConfig) {
    s.fleet.set_config(config.clone());
    s.fleet.rest_busy = true;
    s.fleet.last_auto_refresh_ms = unix_ms();
    spawn_rest_fetch(
        config.clone(),
        s.fleet.tx.clone(),
        s.fleet.live_revision,
    );
    spawn_ws_worker(config, s.fleet.tx.clone());
}

pub fn startup(s: &mut State) {
    match FleetConfig::from_env() {
        Ok(Some(config)) => connect(s, config),
        Ok(None) => {
            if !super::managed::start_on_launch(s) {
                s.fleet.status = FleetStatus::Disabled;
            }
        }
        Err(message) => {
            s.fleet.config_error = Some(message.clone());
            s.fleet.status = FleetStatus::Error(message);
        }
    }
}

// ---------------------------------------------------------------------------
// Actions (queued to worker threads; no-op unless the node is online)
// ---------------------------------------------------------------------------

pub(super) fn action_ready(s: &mut State, kind: ActionKind) -> Result<FleetConfig, String> {
    if s.fleet.action_pending.is_some() {
        return Err("Ya hay una acción en curso con el Fleet Node.".to_string());
    }
    let Some(config) = s.fleet.config.clone() else {
        return Err("Fleet Node no configurado.".to_string());
    };
    if !s.fleet.online() {
        return Err("Sin conexión con el Fleet Node.".to_string());
    }
    s.fleet.action_pending = Some(kind);
    s.fleet.action_error = None;
    Ok(config)
}

pub(super) fn spawn_action<F>(s: &mut State, kind: ActionKind, work: F) -> Result<(), String>
where
    F: FnOnce(&FleetConfig) -> Result<FleetEvent, String> + Send + 'static,
{
    let config = action_ready(s, kind)?;
    let tx = s.fleet.tx.clone();
    thread::spawn(move || match work(&config) {
        Ok(event) => {
            let _ = tx.send(event);
        }
        Err(message) => {
            let _ = tx.send(FleetEvent::ActionFailed { kind, message });
        }
    });
    Ok(())
}

pub fn request_refresh(s: &mut State) -> bool {
    if s.fleet.config.is_none() || s.fleet.rest_busy {
        return false;
    }
    let config = s.fleet.config.clone().expect("checked");
    s.fleet.rest_busy = true;
    s.fleet.last_auto_refresh_ms = unix_ms();
    spawn_rest_fetch(config, s.fleet.tx.clone(), s.fleet.live_revision);
    true
}

pub fn create_invite(s: &mut State, note: String) -> Result<(), String> {
    let note = note.trim().to_string();
    s.fleet.pending_invite_note = Some(note.clone());
    let result = spawn_action(s, ActionKind::InviteCreate, move |config| {
        let client = http_client()?;
        let request = InviteCreateRequest {
            note: Some(note),
            ttl_seconds: Some(agency_ops::INVITE_TTL_SECS as u32),
        };
        let created = send_json::<InviteCreated>(
            &client,
            config,
            reqwest::Method::POST,
            "/fleet/v1/admin/invites",
            &request,
        )?;
        Ok(FleetEvent::InviteCreated(Box::new(created)))
    });
    if result.is_err() {
        s.fleet.pending_invite_note = None;
    } else {
        s.fleet.discard_invite_result = false;
    }
    result
}

pub fn revoke_invite(s: &mut State, id: String, reason: String) -> Result<(), String> {
    spawn_action(s, ActionKind::InviteRevoke, move |config| {
        let client = http_client()?;
        let response = send_json::<InviteRevokeResponse>(
            &client,
            config,
            reqwest::Method::POST,
            &format!("/fleet/v1/admin/invites/{}/revoke", encode_path(&id)),
            &serde_json::json!({ "reason": reason }),
        )?;
        Ok(FleetEvent::InviteRevoked(Box::new(response)))
    })
}

/// Revoke a Fleet Node courier: removes access, devices, sessions and any
/// active shift. The node keeps the revoke audit record.
pub fn revoke_courier(s: &mut State, member_id: String, reason: String) -> Result<(), String> {
    spawn_action(s, ActionKind::CourierRevoke, move |config| {
        let client = http_client()?;
        let response = send_json::<CourierRevokeResponse>(
            &client,
            config,
            reqwest::Method::POST,
            &format!("/fleet/v1/admin/couriers/{}/revoke", encode_path(&member_id)),
            &serde_json::json!({ "reason": reason }),
        )?;
        Ok(FleetEvent::CourierRevoked(Box::new(response)))
    })
}

/// Permanently delete a revoked Fleet Node courier record and its child data.
pub fn delete_courier(s: &mut State, member_id: String, reason: String) -> Result<(), String> {
    spawn_action(s, ActionKind::CourierDelete, move |config| {
        let client = http_client()?;
        let response = send_json::<CourierDeleteResponse>(
            &client,
            config,
            reqwest::Method::POST,
            &format!("/fleet/v1/admin/couriers/{}/delete", encode_path(&member_id)),
            &serde_json::json!({ "reason": reason }),
        )?;
        Ok(FleetEvent::CourierDeleted(Box::new(response)))
    })
}

pub fn delete_invite(s: &mut State, id: String, reason: String) -> Result<(), String> {
    spawn_action(s, ActionKind::InviteDelete, move |config| {
        let client = http_client()?;
        let response = send_json::<InviteDeleteResponse>(
            &client,
            config,
            reqwest::Method::POST,
            &format!("/fleet/v1/admin/invites/{}/delete", encode_path(&id)),
            &serde_json::json!({ "reason": reason }),
        )?;
        Ok(FleetEvent::InviteDeleted(Box::new(response)))
    })
}

pub fn create_incident(
    s: &mut State,
    request: fleet_protocol::types::AdminIncidentCreateRequest,
) -> Result<(), String> {
    spawn_action(s, ActionKind::IncidentCreate, move |config| {
        let client = http_client()?;
        let incident = send_json::<Incident>(
            &client,
            config,
            reqwest::Method::POST,
            "/fleet/v1/admin/incidents",
            &request,
        )?;
        Ok(FleetEvent::IncidentUpdated(Box::new(incident)))
    })
}

pub fn patch_incident(
    s: &mut State,
    id: String,
    request: fleet_protocol::types::IncidentPatchRequest,
    kind: ActionKind,
) -> Result<(), String> {
    spawn_action(s, kind, move |config| {
        let client = http_client()?;
        let incident = send_json::<Incident>(
            &client,
            config,
            reqwest::Method::PATCH,
            &format!("/fleet/v1/admin/incidents/{}", encode_path(&id)),
            &request,
        )?;
        Ok(FleetEvent::IncidentUpdated(Box::new(incident)))
    })
}

pub fn request_retention(s: &mut State) -> Result<(), String> {
    let scope = s.agency.retention_scope;
    if !scope.any() {
        return Err("Selecciona al menos un conjunto de datos para eliminar.".to_string());
    }
    let body = serde_json::json!({
        "scopes": {
            "locations": scope.locations,
            "sessions": scope.sessions,
            "replays": scope.sessions,
            "idempotency": scope.sessions,
            "invites": scope.invites,
            "events": scope.events,
            "audit": scope.audit,
            "incidents": scope.incidents,
        }
    });
    spawn_action(s, ActionKind::Retention, move |config| {
        let client = http_client()?;
        let report = send_json::<RetentionReport>(
            &client,
            config,
            reqwest::Method::POST,
            "/fleet/v1/admin/retention/apply",
            &body,
        )?;
        Ok(FleetEvent::RetentionApplied(report))
    })
}

pub(super) fn encode_path(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// UI-thread event application
// ---------------------------------------------------------------------------

pub(super) fn freshness_signature(fleet: &FleetState) -> Vec<(String, u8)> {
    let now = fleet.node_now_ms();
    let online = fleet.online();
    fleet
        .couriers
        .iter()
        .map(|courier| {
            let state = match courier_fix(courier, now, online) {
                CourierFix::Live { .. } => 2,
                CourierFix::Stale { .. } => 1,
                CourierFix::None => 0,
            };
            (courier.member.id.clone(), state)
        })
        .collect()
}

pub(super) fn invite_signature(fleet: &FleetState) -> Vec<(String, String)> {
    let now = fleet.node_now_ms();
    fleet
        .invites
        .iter()
        .map(|invite| {
            (
                invite.id.clone(),
                node_invite_status(invite, now).to_string(),
            )
        })
        .collect()
}

pub(super) fn maybe_auto_refresh(s: &mut State) {
    if !s.fleet.needs_refresh || s.fleet.rest_busy || s.fleet.config.is_none() {
        return;
    }
    let now = unix_ms();
    if now.saturating_sub(s.fleet.last_auto_refresh_ms) < AUTO_REFRESH_INTERVAL_MS {
        return;
    }
    s.fleet.needs_refresh = false;
    request_refresh(s);
}

const ORDER_METRICS_INTERVAL_MS: i64 = 60_000;
const ORDER_METRICS_WINDOW_MS: i64 = 30 * 86_400_000;

/// Fetch LUMON order/delivery KPIs attributed to this node's Fleet shifts.
/// The node never stores those KPIs locally: LUMON Core computes them and the
/// desktop reads them with the signed-in account's bearer token.
fn maybe_refresh_order_metrics(s: &mut State) {
    if s.fleet.order_metrics_busy || s.fleet.config.is_none() || !s.fleet.online() {
        return;
    }
    let Some(node_id) = s.fleet.node_id.clone() else {
        return;
    };
    let Some(token) = s.cloud.token.clone() else {
        return;
    };
    let now = unix_ms();
    if now.saturating_sub(s.fleet.order_metrics_last_ms.unwrap_or(0)) < ORDER_METRICS_INTERVAL_MS {
        return;
    }
    s.fleet.order_metrics_busy = true;
    s.fleet.order_metrics_last_ms = Some(now);
    let tx = s.fleet.tx.clone();
    let base = crate::cloud::api_base_url();
    thread::spawn(move || {
        let result = (|| -> Result<OrderMetricsEnvelope, String> {
            let client = http_client()?;
            let to = unix_ms();
            let from = to.saturating_sub(ORDER_METRICS_WINDOW_MS);
            let url = format!(
                "{}/fleet/v1/nodes/{}/order-metrics?from={}&to={}",
                base.trim_end_matches('/'),
                node_id,
                from,
                to
            );
            let response = client
                .get(&url)
                .bearer_auth(&token)
                .header("Accept", "application/json")
                .send()
                .map_err(|_| "No se pudieron consultar las métricas de pedidos en LUMON.".to_string())?;
            let status = response.status().as_u16();
            let body = response
                .text()
                .map_err(|_| "No se pudo leer la respuesta de métricas de LUMON.".to_string())?;
            if !(200..300).contains(&status) {
                return Err(match status {
                    401 | 403 => "LUMON rechazó la consulta de métricas de pedidos.".to_string(),
                    404 => "El Fleet Node aún no está registrado en LUMON.".to_string(),
                    _ => format!("LUMON respondió HTTP {status} al consultar pedidos."),
                });
            }
            serde_json::from_str::<OrderMetricsEnvelope>(&body)
                .map_err(|_| "LUMON devolvió métricas de pedidos inválidas.".to_string())
        })();
        let _ = tx.send(FleetEvent::OrderMetricsLoaded(result.map(Box::new)));
    });
}

/// Fetch the selected courier's rolling ten-minute trail from the node.
/// Interval comes from the persisted map sync preference (`0` = manual).
fn maybe_refresh_trail(s: &mut State) {
    if crate::host_mode::is_snapshot_mode() || !s.fleet.online() {
        return;
    }
    let Some(member_id) = s
        .fleet
        .effective_selected_courier()
        .map(|courier| courier.member.id.clone())
    else {
        return;
    };
    let Some(config) = s.fleet.config.clone() else {
        return;
    };
    let now = unix_ms();
    let refresh_ms = i64::from(s.map_sync_secs) * 1000;
    let selection_changed = s.fleet.trail_member.as_deref() != Some(member_id.as_str());
    if selection_changed {
        s.fleet.trail_busy = false;
        s.fleet.trail_error = None;
    }
    let forced = s.fleet.trail_last_ms == Some(0);
    let stale = now.saturating_sub(s.fleet.trail_last_ms.unwrap_or(0)) >= refresh_ms;
    if s.fleet.trail_busy
        || (!selection_changed && !forced && (refresh_ms == 0 || !stale))
    {
        return;
    }
    s.fleet.trail_busy = true;
    s.fleet.trail_member = Some(member_id.clone());
    s.fleet.trail_last_ms = Some(now);
    let tx = s.fleet.tx.clone();
    thread::spawn(move || {
        let result = (|| -> Result<Box<LocationTrailResponse>, String> {
            let client = http_client()?;
            let path = format!(
                "/fleet/v1/admin/couriers/{}/trail",
                encode_path(&member_id)
            );
            get_json::<LocationTrailResponse>(&client, &config, &path).map(Box::new)
        })();
        let _ = tx.send(FleetEvent::TrailLoaded { member_id, result });
    });
}

/// Publish the operator's agency name in the Fleet Node's public fleet
/// profile so couriers see who they register with on mobile. Only sends when
/// the node does not already show that name; failures stay silent and are
/// retried after the next rename or launch.
pub fn sync_fleet_identity(s: &mut State) {
    if crate::host_mode::is_snapshot_mode() {
        return;
    }
    let Some(config) = s.fleet.config.clone() else {
        return;
    };
    let name = s.agency.name.trim().to_string();
    if name.is_empty() {
        return;
    }
    let owner = s
        .agency
        .owner
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let published = s.fleet.fleet_profile.clone().unwrap_or_default();
    let mut profile = published.clone();
    profile.agency_name = Some(name.clone());
    if owner.is_some() {
        profile.operator_name = owner.clone();
    }
    let key = format!("{name}\n{}", owner.as_deref().unwrap_or(""));
    if published == profile {
        s.fleet.identity_synced_name = Some(key);
        return;
    }
    if s.fleet.identity_synced_name.as_deref() == Some(key.as_str()) {
        return;
    }
    s.fleet.identity_synced_name = Some(key);
    let tx = s.fleet.tx.clone();
    thread::spawn(move || {
        let result = (|| -> Result<FleetProfileResponse, String> {
            let client = http_client()?;
            send_json::<FleetProfileResponse>(
                &client,
                &config,
                reqwest::Method::PUT,
                "/fleet/v1/admin/profile",
                &profile,
            )
        })();
        let _ = tx.send(FleetEvent::FleetProfileUpdated(result.map(Box::new)));
    });
}

pub(super) fn handle_event(s: &mut State, event: FleetEvent, tx: &mut rune::Tx) {
    match event {
        FleetEvent::RestLoaded(bundle, revision) => {
            s.fleet.rest_busy = false;
            if s.agency.admin_check_pending {
                s.agency.admin_check_pending = false;
                s.agency.admin_check_ok = Some(true);
            }
            let mutated = s.fleet.live_revision != revision;
            let had_pending_refresh = s.fleet.needs_refresh;
            s.fleet.apply_rest(*bundle);
            if mutated || had_pending_refresh {
                // Live/action state changed while the REST snapshot was in
                // flight; refresh immediately instead of trusting old rows.
                s.fleet.needs_refresh = true;
                s.fleet.last_auto_refresh_ms = 0;
            } else {
                s.fleet.needs_refresh = false;
            }
            sync_fleet_identity(s);
        }
        FleetEvent::RestError(message) => {
            s.fleet.rest_busy = false;
            if s.agency.admin_check_pending {
                s.agency.admin_check_pending = false;
                s.agency.admin_check_ok = Some(false);
            }
            s.fleet.mark_rest_error(message);
        }
        FleetEvent::WsSnapshot(snapshot) => {
            s.fleet.apply_snapshot(*snapshot);
        }
        FleetEvent::WsDelta(delta) => {
            s.fleet.apply_delta(*delta);
        }
        FleetEvent::WsHeartbeat {
            cursor,
            server_time,
        } => {
            s.fleet.apply_heartbeat(cursor, server_time);
        }
        FleetEvent::WsDisconnected(message) => {
            s.fleet.mark_disconnected(message);
        }
        FleetEvent::InviteCreated(created) => {
            s.fleet.action_pending = None;
            let note = s.fleet.pending_invite_note.take();
            if s.fleet.discard_invite_result {
                // Session/preferences were cleared while this POST was in
                // flight: drop the one-time token instead of restoring it.
                s.fleet.discard_invite_result = false;
                s.fleet.clear_secret();
                return;
            }
            if s.role != crate::Role::CourierAdmin {
                // Sign-out or profile switch while a request was in flight:
                // drop the one-time token instead of keeping it in State.
                s.fleet.clear_secret();
                return;
            }
            match CreatedInvite::from_dto(*created) {
                Ok(invite) => {
                    s.fleet.live_revision = s.fleet.live_revision.wrapping_add(1);
                    s.agency.invite_modal = None;
                    s.fleet.action_error = None;
                    let summary = InviteSummary {
                        id: invite.id.clone(),
                        status: "active".to_string(),
                        created_at: invite.created_at,
                        expires_at: invite.expires_at,
                        consumed_at: None,
                        consumed_by_member_id: None,
                        revoked_at: None,
                        created_by: "admin".to_string(),
                        note: invite.note.clone().or(note),
                    };
                    s.fleet.invites.retain(|item| item.id != summary.id);
                    s.fleet.invites.insert(0, summary);
                    s.fleet.created_invite = Some(invite);
                    s.fleet.needs_refresh = true;
                    s.fleet.last_auto_refresh_ms = 0;
                    crate::toasts::push(
                        s,
                        tx,
                        "Invitación creada en el Fleet Node",
                        crate::toasts::ToastKind::Success,
                    );
                }
                Err(message) => {
                    s.fleet.action_error = Some(message.clone());
                    set_invite_modal_error(s, &message);
                }
            }
        }
        FleetEvent::InviteRevoked(response) => {
            s.fleet.action_pending = None;
            s.fleet.live_revision = s.fleet.live_revision.wrapping_add(1);
            s.agency.confirm_modal = None;
            if let Some(existing) = s
                .fleet
                .invites
                .iter_mut()
                .find(|invite| invite.id == response.invite.id)
            {
                *existing = response.invite;
            }
            s.fleet.action_error = None;
            s.fleet.needs_refresh = true;
            s.fleet.last_auto_refresh_ms = 0;
            crate::toasts::push(
                s,
                tx,
                "Invitación revocada en el Fleet Node",
                crate::toasts::ToastKind::Success,
            );
        }
        FleetEvent::CourierRevoked(response) => {
            s.fleet.action_pending = None;
            let member_id = response.courier.member.id.clone();
            if let Some(existing) = s
                .fleet
                .couriers
                .iter_mut()
                .find(|courier| courier.member.id == member_id)
            {
                *existing = response.courier.clone();
            }
            if s.fleet.selected_member.as_deref() == Some(member_id.as_str()) {
                s.fleet.selected_member = None;
            }
            s.fleet.trails.remove(&member_id);
            if s.fleet.trail_member.as_deref() == Some(member_id.as_str()) {
                s.fleet.trail_member = None;
                s.fleet.trail_last_ms = None;
            }
            s.agency.confirm_modal = None;
            s.fleet.needs_refresh = true;
            s.fleet.last_auto_refresh_ms = 0;
            crate::toasts::push(
                s,
                tx,
                "Acceso del courier revocado en el Fleet Node",
                crate::toasts::ToastKind::Success,
            );
        }
        FleetEvent::CourierDeleted(response) => {
            s.fleet.action_pending = None;
            s.fleet.live_revision = s.fleet.live_revision.wrapping_add(1);
            let member_id = response.member_id.clone();
            s.fleet
                .couriers
                .retain(|courier| courier.member.id != member_id);
            if s.fleet.selected_member.as_deref() == Some(member_id.as_str()) {
                s.fleet.selected_member = None;
            }
            s.fleet.trails.remove(&member_id);
            if s.fleet.trail_member.as_deref() == Some(member_id.as_str()) {
                s.fleet.trail_member = None;
                s.fleet.trail_last_ms = None;
            }
            if let Some(crate::agency_ops::IncidentModal::New(draft)) =
                s.agency.incident_modal.as_mut()
                && draft.courier_member.as_deref() == Some(member_id.as_str())
            {
                draft.courier_member = None;
            }
            s.agency.confirm_modal = None;
            s.fleet.action_error = None;
            s.fleet.needs_refresh = true;
            s.fleet.last_auto_refresh_ms = 0;
            crate::toasts::push(
                s,
                tx,
                "Courier eliminado del Fleet Node",
                crate::toasts::ToastKind::Success,
            );
        }
        FleetEvent::InviteDeleted(response) => {
            s.fleet.action_pending = None;
            s.fleet.live_revision = s.fleet.live_revision.wrapping_add(1);
            s.agency.confirm_modal = None;
            s.fleet.invites.retain(|invite| invite.id != response.invite_id);
            if s.agency.invite_detail.as_deref() == Some(response.invite_id.as_str()) {
                s.agency.invite_detail = None;
            }
            if s.fleet
                .created_invite
                .as_ref()
                .is_some_and(|created| created.id == response.invite_id)
            {
                s.fleet.clear_secret();
            }
            s.fleet.action_error = None;
            s.fleet.needs_refresh = true;
            s.fleet.last_auto_refresh_ms = 0;
            crate::toasts::push(
                s,
                tx,
                "Invitación eliminada del Fleet Node",
                crate::toasts::ToastKind::Success,
            );
        }
        FleetEvent::IncidentUpdated(incident) => {
            s.fleet.action_pending = None;
            s.fleet.live_revision = s.fleet.live_revision.wrapping_add(1);
            upsert_incident(&mut s.fleet.incidents, *incident);
            s.fleet.action_error = None;
            s.fleet.needs_refresh = true;
            s.fleet.last_auto_refresh_ms = 0;
            s.agency.incident_modal = None;
            crate::toasts::push(
                s,
                tx,
                "Incidente actualizado en el Fleet Node",
                crate::toasts::ToastKind::Success,
            );
        }
        FleetEvent::RetentionApplied(report) => {
            s.fleet.action_pending = None;
            s.fleet.live_revision = s.fleet.live_revision.wrapping_add(1);
            s.agency.confirm_modal = None;
            s.fleet.retention_last_ms = Some(report.server_time);
            s.fleet.retention_deleted = report.total_deleted.max(0) as u32;
            s.fleet.action_error = None;
            s.fleet.needs_refresh = true;
            s.fleet.last_auto_refresh_ms = 0;
            crate::toasts::push(
                s,
                tx,
                "Retención aplicada en el Fleet Node",
                crate::toasts::ToastKind::Success,
            );
        }
        FleetEvent::OrderMetricsLoaded(result) => {
            s.fleet.order_metrics_busy = false;
            match result {
                Ok(envelope) => {
                    s.fleet.order_metrics = Some(envelope.totals);
                    s.fleet.order_metrics_retention_days = Some(envelope.retention_days);
                    s.fleet.order_metrics_error = None;
                }
                Err(message) => {
                    s.fleet.order_metrics_error = Some(message);
                }
            }
        }
        FleetEvent::TrailLoaded { member_id, result } => {
            if s.fleet.trail_member.as_deref() == Some(member_id.as_str()) {
                s.fleet.trail_busy = false;
                match result {
                    Ok(trail) => {
                        s.fleet.trails.insert(member_id, trail.samples);
                        s.fleet.trail_error = None;
                    }
                    Err(message) => {
                        s.fleet.trail_error = Some(message);
                    }
                }
            }
        }
        FleetEvent::ActionFailed { kind, message } => {
            if s.fleet.action_pending == Some(kind) {
                s.fleet.action_pending = None;
            }
            if kind == ActionKind::InviteCreate && s.fleet.discard_invite_result {
                s.fleet.discard_invite_result = false;
                s.fleet.clear_secret();
                return;
            }
            s.fleet.action_error = Some(message.clone());
            match kind {
                ActionKind::InviteCreate => {
                    s.fleet.pending_invite_note = None;
                    set_invite_modal_error(s, &message);
                }
                ActionKind::IncidentCreate | ActionKind::IncidentResolve | ActionKind::IncidentTriage => {
                    set_incident_error(s, &message);
                }
                ActionKind::Retention
                | ActionKind::InviteRevoke
                | ActionKind::InviteDelete
                | ActionKind::CourierRevoke
                | ActionKind::CourierDelete => {
                    if let Some(draft) = s.agency.confirm_modal.as_mut() {
                        draft.error = Some(message.clone());
                    }
                }
            }
            crate::toasts::push(s, tx, message, crate::toasts::ToastKind::Error);
        }
        FleetEvent::FleetProfileUpdated(result) => {
            if let Ok(response) = result {
                s.fleet.fleet_profile = response.fleet;
                s.fleet.needs_refresh = true;
                s.fleet.last_auto_refresh_ms = 0;
            }
        }
    }
}

pub(super) fn set_invite_modal_error(s: &mut State, message: &str) {
    if let Some(draft) = s.agency.invite_modal.as_mut() {
        draft.error = Some(message.to_string());
    }
}

pub(super) fn set_incident_error(s: &mut State, message: &str) {
    match s.agency.incident_modal.as_mut() {
        Some(agency_ops::IncidentModal::New(draft)) => {
            draft.error = Some(message.to_string());
        }
        Some(agency_ops::IncidentModal::Resolve(draft)) => {
            draft.error = Some(message.to_string());
        }
        None => {}
    }
}

/// Drain Fleet Node worker events into `State`. Called from the app poll hook.
pub fn poll(s: &mut State, tx: &mut rune::Tx) -> bool {
    let mut changed = super::managed::poll_activation(s);
    if s.fleet.activating() {
        tx.wake_after(Duration::from_millis(POLL_WAKE_MS));
    }
    loop {
        let Ok(event) = s.fleet.rx.try_recv() else {
            break;
        };
        changed = true;
        handle_event(s, event, tx);
    }
    if s.fleet.config.is_some() {
        let fresh = freshness_signature(&s.fleet);
        if fresh != s.fleet.freshness_signature {
            s.fleet.freshness_signature = fresh;
            changed = true;
        }
        let invites = invite_signature(&s.fleet);
        if invites != s.fleet.invite_signature {
            s.fleet.invite_signature = invites;
            changed = true;
        }
        let now = s.fleet.node_now_ms();
        let secret_inactive = s.fleet.created_invite.as_ref().is_some_and(|created| {
            s.fleet
                .invites
                .iter()
                .find(|invite| invite.id == created.id)
                .is_some_and(|invite| node_invite_status(invite, now) != "active")
        });
        if secret_inactive {
            s.fleet.clear_secret();
            changed = true;
        }
        maybe_auto_refresh(s);
        maybe_refresh_order_metrics(s);
        maybe_refresh_trail(s);
        if !crate::host_mode::is_snapshot_mode() {
            tx.wake_after(Duration::from_millis(POLL_WAKE_MS));
        }
    }
    changed
}
