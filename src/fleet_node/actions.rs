//! User actions, REST/WS event application and poll loop for the Fleet Node bridge.

use std::thread;
use std::time::Duration;

use fleet_protocol::types::{
    Incident, InviteCreateRequest, InviteCreated, InviteRevokeResponse, InviteSummary,
    RetentionReport,
};

use super::client::{get_json, http_client, send_json, spawn_rest_fetch, spawn_ws_worker};
use super::config::{
    AUTO_REFRESH_INTERVAL_MS, FleetConfig, POLL_WAKE_MS,
};
use super::model::{
    ActionKind, CourierFix, CreatedInvite, FleetEvent, FleetState, FleetStatus, RestBundle,
    courier_fix, format_node_timestamp, node_category_label, node_incident_filter_matches,
    node_invite_status, node_severity, parse_live_frame, unix_ms, upsert_incident,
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

pub(super) fn handle_event(s: &mut State, event: FleetEvent, tx: &mut rune::Tx) {
    match event {
        FleetEvent::RestLoaded(bundle, revision) => {
            s.fleet.rest_busy = false;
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
        }
        FleetEvent::RestError(message) => {
            s.fleet.rest_busy = false;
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
                ActionKind::Retention | ActionKind::InviteRevoke => {
                    if let Some(draft) = s.agency.confirm_modal.as_mut() {
                        draft.error = Some(message.clone());
                    }
                }
            }
            crate::toasts::push(s, tx, message, crate::toasts::ToastKind::Error);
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
    let mut changed = false;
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
        maybe_auto_refresh(s);
        if !rune::is_headless() {
            tx.wake_after(Duration::from_millis(POLL_WAKE_MS));
        }
    }
    changed
}
