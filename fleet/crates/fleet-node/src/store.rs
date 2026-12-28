//! SQLite storage for the Fleet Node.
//!
//! One serialized writer (`BEGIN IMMEDIATE` transactions) plus a small bounded
//! pool of read-only connections on file databases. WAL, `foreign_keys=ON` and
//! a 5 second `busy_timeout` are always enabled. Location history is not
//! stored: only `location_latest` exists, and it is cleared when a shift ends.

use fleet_protocol::tokens::{
    constant_time_eq, generate_invite_token, generate_session_token, generate_uuid_v4, hash_token,
    sha256_hex,
};
use fleet_protocol::types::*;
use fleet_protocol::MAX_LOCATION_BATCH_EVENTS;
use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::io::Read;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use crate::db_key::DbKey;

/// Number of reader connections in the pool for file-backed databases.
const READER_POOL_SIZE: usize = 2;
/// Maximum stored length for free-form operator notes and reasons.
pub const MAX_NOTE_LEN: usize = 512;
/// Maximum incident description length.
pub const MAX_DESCRIPTION_LEN: usize = 2000;
/// Maximum incident category length.
pub const MAX_CATEGORY_LEN: usize = 64;
/// Maximum pending report rows kept in the local outbox.
const MAX_OUTBOX_ROWS: i64 = 2000;

fn retention_scope_names(scopes: RetentionScopes) -> Vec<&'static str> {
    let mut names = Vec::new();
    if scopes.locations {
        names.push("locations");
    }
    if scopes.sessions {
        names.push("sessions");
    }
    if scopes.replays {
        names.push("replays");
    }
    if scopes.idempotency {
        names.push("idempotency");
    }
    if scopes.invites {
        names.push("invites");
    }
    if scopes.events {
        names.push("events");
    }
    if scopes.audit {
        names.push("audit");
    }
    if scopes.incidents {
        names.push("incidents");
    }
    names
}

/// Storage or domain failure. Business variants map to stable API problems.
#[derive(Debug)]
pub enum StoreError {
    Sql(rusqlite::Error),
    Io(std::io::Error),
    TenantMismatch(String),
    InviteNotFound,
    InviteExpired,
    InviteRevoked,
    InviteConsumed,
    InviteAlreadyConsumed,
    MemberNotFound,
    MemberActive,
    MembershipRequired,
    MemberRevoked,
    DeviceNotLinked,
    VerificationStale,
    SessionInvalid,
    SessionExpired,
    DpopBindingMismatch,
    CredentialExpired,
    DpopReplay,
    IdempotencyConflict,
    ShiftNotFound,
    ShiftNotActive,
    ShiftDeviceMismatch,
    IncidentNotFound,
    InvalidTransition(String),
    Conflict(String),
    InvalidInput(String),
    Storage(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Sql(e) => write!(f, "sqlite error: {e}"),
            StoreError::Io(e) => write!(f, "io error: {e}"),
            StoreError::TenantMismatch(m) => write!(f, "{m}"),
            StoreError::InvalidTransition(m) => write!(f, "{m}"),
            StoreError::Conflict(m) => write!(f, "{m}"),
            StoreError::InvalidInput(m) => write!(f, "{m}"),
            StoreError::Storage(m) => write!(f, "{m}"),
            other => write!(f, "{other:?}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(value: rusqlite::Error) -> Self {
        StoreError::Sql(value)
    }
}

impl From<std::io::Error> for StoreError {
    fn from(value: std::io::Error) -> Self {
        StoreError::Io(value)
    }
}

type StoreResult<T> = Result<T, StoreError>;

/// Schema migrations applied in order; `PRAGMA user_version` records progress.
const MIGRATIONS: &[&str] = &[r#"
CREATE TABLE node_config (
    id TEXT PRIMARY KEY,
    agency_id TEXT NOT NULL,
    descriptor_epoch INTEGER NOT NULL DEFAULT 1,
    schema_version INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE members (
    id TEXT PRIMARY KEY,
    pairwise_sub TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('active', 'revoked')),
    verification_epoch INTEGER NOT NULL,
    joined_at INTEGER NOT NULL,
    revoked_at INTEGER
);

CREATE TABLE devices (
    id TEXT PRIMARY KEY,
    member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
    key_thumbprint TEXT NOT NULL,
    epoch INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    revoked_at INTEGER
);
CREATE UNIQUE INDEX devices_active_thumbprint
    ON devices(member_id, key_thumbprint) WHERE revoked_at IS NULL;
CREATE INDEX devices_member ON devices(member_id);

CREATE TABLE invites (
    id TEXT PRIMARY KEY,
    secret_hash TEXT NOT NULL UNIQUE,
    expires_at INTEGER NOT NULL,
    consumed_at INTEGER,
    consumed_by_member_id TEXT REFERENCES members(id) ON DELETE SET NULL,
    revoked_at INTEGER,
    created_at INTEGER NOT NULL,
    created_by TEXT NOT NULL,
    note TEXT
);
CREATE INDEX invites_expires ON invites(expires_at);

CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
    device_id TEXT NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    credential_expires_at INTEGER NOT NULL,
    revoked_at INTEGER,
    last_seen_at INTEGER NOT NULL
);
CREATE INDEX sessions_member ON sessions(member_id);
CREATE INDEX sessions_expires ON sessions(expires_at);

CREATE TABLE shifts (
    id TEXT PRIMARY KEY,
    member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
    device_id TEXT NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    status TEXT NOT NULL CHECK (status IN ('active', 'ended')),
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    last_heartbeat_at INTEGER,
    last_accepted_seq INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX shifts_one_active_per_member
    ON shifts(member_id) WHERE status = 'active';
CREATE INDEX shifts_member ON shifts(member_id, started_at);

CREATE TABLE location_latest (
    member_id TEXT PRIMARY KEY REFERENCES members(id) ON DELETE CASCADE,
    shift_id TEXT NOT NULL REFERENCES shifts(id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    observed_at INTEGER NOT NULL,
    received_at INTEGER NOT NULL,
    lat REAL NOT NULL,
    lng REAL NOT NULL,
    accuracy_m REAL NOT NULL
);

CREATE TABLE incidents (
    id TEXT PRIMARY KEY,
    member_id TEXT REFERENCES members(id) ON DELETE SET NULL,
    shift_id TEXT REFERENCES shifts(id) ON DELETE SET NULL,
    severity TEXT NOT NULL,
    category TEXT NOT NULL,
    description TEXT NOT NULL,
    status TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    resolved_at INTEGER,
    lat REAL,
    lng REAL,
    accuracy_m REAL,
    created_by TEXT NOT NULL
);
CREATE INDEX incidents_member ON incidents(member_id, created_at);
CREATE INDEX incidents_status ON incidents(status);

CREATE TABLE audit_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    actor_id TEXT NOT NULL,
    action TEXT NOT NULL,
    target_id TEXT,
    reason TEXT,
    created_at INTEGER NOT NULL
);
CREATE INDEX audit_created ON audit_events(created_at);

CREATE TABLE idempotency (
    actor_id TEXT NOT NULL,
    operation TEXT NOT NULL,
    key TEXT NOT NULL,
    payload_hash TEXT NOT NULL,
    response TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (actor_id, operation, key)
);
CREATE INDEX idempotency_expires ON idempotency(expires_at);

CREATE TABLE revocation_state (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    cursor TEXT NOT NULL DEFAULT '',
    last_verified_at INTEGER,
    issuer_epoch INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE outbox (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    type TEXT NOT NULL,
    payload TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    next_attempt_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE dpop_replay (
    jti TEXT NOT NULL,
    jkt TEXT NOT NULL,
    iat INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    PRIMARY KEY (jti, jkt)
);
CREATE INDEX dpop_replay_expires ON dpop_replay(expires_at);

CREATE TABLE events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    type TEXT NOT NULL,
    payload TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX events_created ON events(created_at);
"#,
r#"
CREATE TABLE location_samples (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
    shift_id TEXT NOT NULL REFERENCES shifts(id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    observed_at INTEGER NOT NULL,
    received_at INTEGER NOT NULL,
    lat REAL NOT NULL,
    lng REAL NOT NULL,
    accuracy_m REAL NOT NULL,
    UNIQUE(member_id, shift_id, seq, observed_at)
);
CREATE INDEX location_samples_member_observed
    ON location_samples(member_id, observed_at);
CREATE INDEX location_samples_observed
    ON location_samples(observed_at);
"#,
r#"
ALTER TABLE node_config ADD COLUMN agency_name TEXT;
ALTER TABLE node_config ADD COLUMN node_name TEXT;
ALTER TABLE node_config ADD COLUMN operator_name TEXT;
ALTER TABLE node_config ADD COLUMN location TEXT;

CREATE TABLE member_profiles (
    member_id TEXT PRIMARY KEY REFERENCES members(id) ON DELETE CASCADE,
    display_name TEXT NOT NULL,
    email TEXT,
    phone TEXT,
    vehicle_name TEXT,
    vehicle_plate TEXT,
    service_area TEXT,
    shared_at INTEGER NOT NULL
);
"#,
r#"
ALTER TABLE member_profiles ADD COLUMN deliveries_total INTEGER;
ALTER TABLE member_profiles ADD COLUMN deliveries_last_30_days INTEGER;
ALTER TABLE member_profiles ADD COLUMN rating_average REAL;
ALTER TABLE member_profiles ADD COLUMN rating_count INTEGER;
"#,
r#"
ALTER TABLE member_profiles ADD COLUMN cedula TEXT;
"#];

/// Rolling agency trail window. Points older than this are purged; no GPS
/// history survives beyond ten minutes.
pub const LOCATION_TRAIL_MS: i64 = 10 * 60 * 1000;

/// Current schema version (number of applied migrations).
pub fn schema_version() -> i64 {
    MIGRATIONS.len() as i64
}

/// SQLite-backed node store.
pub struct Store {
    write: Mutex<Connection>,
    readers: Mutex<Vec<Connection>>,
    is_memory: bool,
    encrypted: bool,
}

/// Result of redeeming an invite (new or idempotent replay).
#[derive(Debug)]
pub struct JoinOutcome {
    pub response: JoinResponse,
    pub replayed: bool,
    pub events: Vec<FleetEvent>,
}

/// Result of opening a courier session.
#[derive(Debug)]
pub struct SessionOutcome {
    pub response: SessionResponse,
    pub event_count: usize,
}

/// Authenticated courier session context derived from the session token + DPoP.
#[derive(Debug, Clone)]
pub struct AuthContext {
    pub session_id: String,
    pub member_id: String,
    pub device_id: String,
    pub member: MemberSummary,
    pub device: DeviceSummary,
    pub session: SessionSummary,
    pub jkt: String,
}

/// Result of starting or resuming a shift.
#[derive(Debug)]
pub struct ShiftOutcome {
    pub shift: Shift,
    pub resumed: bool,
    pub events: Vec<FleetEvent>,
}

/// Result of ending a shift.
#[derive(Debug)]
pub struct EndShiftOutcome {
    pub shift: Shift,
    pub events: Vec<FleetEvent>,
}

/// One pending report event awaiting delivery to LUMON Core.
#[derive(Debug, Clone)]
pub struct OutboxRow {
    pub id: i64,
    pub kind: String,
    pub payload: Value,
    pub created_at: i64,
    pub attempts: i64,
}

/// Result of ingesting a location batch.
#[derive(Debug)]
pub struct LocationOutcome {
    pub ack: LocationBatchAck,
    pub events: Vec<FleetEvent>,
}

/// Result of creating an incident.
#[derive(Debug)]
pub struct IncidentOutcome {
    pub incident: Incident,
    pub events: Vec<FleetEvent>,
}

/// Result of patching an incident.
#[derive(Debug)]
pub struct IncidentPatchOutcome {
    pub incident: Incident,
    pub events: Vec<FleetEvent>,
}

/// Result of creating an invite.
pub struct InviteCreateOutcome {
    pub summary: InviteSummary,
    pub token: String,
    pub events: Vec<FleetEvent>,
}

impl std::fmt::Debug for InviteCreateOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InviteCreateOutcome")
            .field("summary", &self.summary)
            .field("token", &"<redacted>")
            .field("events", &self.events.len())
            .finish()
    }
}

/// Result of revoking an invite.
#[derive(Debug)]
pub struct InviteRevokeOutcome {
    pub summary: InviteSummary,
    pub events: Vec<FleetEvent>,
}

/// Result of permanently deleting an invite record.
#[derive(Debug)]
pub struct InviteDeleteOutcome {
    pub invite_id: String,
    pub events: Vec<FleetEvent>,
}

/// Result of revoking a courier.
#[derive(Debug)]
pub struct CourierRevokeOutcome {
    pub courier: CourierSummary,
    pub events: Vec<FleetEvent>,
}

/// Result of sharing or withdrawing a courier's profile.
#[derive(Debug)]
pub struct MemberProfileOutcome {
    pub profile: Option<MemberProfile>,
    pub events: Vec<FleetEvent>,
}

/// Result of permanently deleting a revoked courier record.
#[derive(Debug)]
pub struct CourierDeleteOutcome {
    pub member_id: String,
    pub events: Vec<FleetEvent>,
}

/// Result of applying retention.
#[derive(Debug)]
pub struct RetentionOutcome {
    pub report: RetentionReport,
    pub events: Vec<FleetEvent>,
}

/// Live snapshot plus cursor captured at the same point in the event feed.
#[derive(Debug)]
pub struct SnapshotOutcome {
    pub snapshot: LiveSnapshot,
}

const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";

/// On-disk database file classification (independent of any key).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DbFileState {
    MissingOrEmpty,
    Plaintext,
    Encrypted,
}

/// Classify a database file by reading its first 16 bytes.
pub(crate) fn detect_file_state(path: &Path) -> StoreResult<DbFileState> {
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(DbFileState::MissingOrEmpty);
        }
        Err(err) => return Err(StoreError::Io(err)),
    };
    let mut header = [0u8; 16];
    let mut filled = 0usize;
    loop {
        match file.read(&mut header[filled..]) {
            Ok(0) => break,
            Ok(n) => {
                filled += n;
                if filled == header.len() {
                    break;
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(StoreError::Io(err)),
        }
    }
    if filled == 0 {
        return Ok(DbFileState::MissingOrEmpty);
    }
    if filled == SQLITE_HEADER.len() && &header == SQLITE_HEADER {
        Ok(DbFileState::Plaintext)
    } else {
        Ok(DbFileState::Encrypted)
    }
}

/// Apply a SQLCipher key to a fresh connection and require SQLCipher support.
pub(crate) fn apply_key(conn: &Connection, key: &DbKey) -> StoreResult<()> {
    let hex = key.sqlcipher_hex();
    conn.execute_batch(&format!("PRAGMA key = \"x'{hex}'\";", hex = hex.as_str()))?;
    conn.execute_batch("PRAGMA cipher_memory_security = ON;")?;
    let version: Option<String> = conn
        .query_row("PRAGMA cipher_version", [], |row| row.get(0))
        .optional()?;
    if version.unwrap_or_default().trim().is_empty() {
        return Err(StoreError::Storage(
            "SQLCipher support is not available in this build".to_string(),
        ));
    }
    Ok(())
}

/// Restrict database sidecar files to the current user on Unix.
pub(crate) fn restrict_db_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let base = path.as_os_str();
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let mut candidate = base.to_os_string();
            candidate.push(suffix);
            let candidate = std::path::PathBuf::from(candidate);
            if candidate.exists() {
                let _ = std::fs::set_permissions(&candidate, std::fs::Permissions::from_mode(0o600));
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn open_raw_connection(path: &str) -> StoreResult<Connection> {
    if path.starts_with("file:") {
        use rusqlite::OpenFlags;
        Ok(Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_URI
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?)
    } else {
        Ok(Connection::open(path)?)
    }
}

fn configure_connection(conn: &Connection, file_backed: bool, read_only: bool) -> StoreResult<()> {
    conn.busy_timeout(Duration::from_millis(5_000))?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA trusted_schema = OFF;")?;
    if file_backed {
        if read_only {
            conn.execute_batch("PRAGMA query_only = ON;")?;
        } else {
            // WAL is a persistent database property; set it before migrations.
            let mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
            if !mode.eq_ignore_ascii_case("wal") {
                return Err(StoreError::Storage(
                    "database refused WAL journal mode".to_string(),
                ));
            }
            conn.execute_batch(
                "PRAGMA synchronous = NORMAL; PRAGMA secure_delete = ON; PRAGMA wal_autocheckpoint = 1000;",
            )?;
        }
    } else {
        // In-memory stores still benefit from zeroing deleted payload pages.
        conn.execute_batch("PRAGMA secure_delete = ON;")?;
    }
    Ok(())
}

fn run_migrations(conn: &mut Connection) -> StoreResult<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let target = schema_version();
    if current > target {
        return Err(StoreError::Storage(format!(
            "database schema version {current} is newer than this binary ({target})"
        )));
    }
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (index + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

impl Store {
    /// Open (creating if necessary) a plaintext SQLite database at `path`.
    /// Use `":memory:"` for an in-memory store in tests.
    pub fn open(path: &str) -> StoreResult<Self> {
        Self::open_with_key(path, None)
    }

    /// Open (creating if necessary) a SQLite database, optionally encrypted
    /// with SQLCipher. A plaintext file plus a key is migrated in place; an
    /// encrypted file without a key or with a wrong key fails closed.
    pub fn open_with_key(path: &str, key: Option<&DbKey>) -> StoreResult<Self> {
        let is_memory = path == ":memory:";
        let is_uri = path.starts_with("file:");
        let file_path = Path::new(path);
        let mut encrypted = false;
        if !is_memory && !is_uri {
            if let Some(parent) = file_path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            let state = detect_file_state(file_path)?;
            match (state, key) {
                (DbFileState::Plaintext, Some(db_key)) => {
                    crate::db_tools::encrypt_database_in_place(file_path, db_key)
                        .map_err(|err| StoreError::Storage(err.to_string()))?;
                    encrypted = true;
                }
                (DbFileState::Encrypted, None) => {
                    return Err(StoreError::Storage(
                        "database is encrypted; configure FLEET_DB_KEY_FILE or FLEET_DB_KEY"
                            .to_string(),
                    ));
                }
                (DbFileState::Encrypted, Some(_)) => encrypted = true,
                (DbFileState::MissingOrEmpty, Some(_)) => encrypted = true,
                (DbFileState::MissingOrEmpty | DbFileState::Plaintext, None) => {}
            }
        } else if !is_memory && is_uri {
            encrypted = key.is_some();
        }

        let mut write = open_raw_connection(path)?;
        if let Some(db_key) = key {
            apply_key(&write, db_key)?;
            if !is_memory {
                if write
                    .query_row("SELECT count(*) FROM sqlite_master", [], |row| {
                        row.get::<_, i64>(0)
                    })
                    .is_err()
                {
                    return Err(StoreError::Storage(
                        "database key is incorrect or file is corrupt".to_string(),
                    ));
                }
            }
        }
        configure_connection(&write, !is_memory, false)?;
        run_migrations(&mut write)?;

        let mut readers = Vec::new();
        if !is_memory {
            for _ in 0..READER_POOL_SIZE {
                let reader = open_raw_connection(path)?;
                if let Some(db_key) = key {
                    apply_key(&reader, db_key)?;
                }
                configure_connection(&reader, true, true)?;
                readers.push(reader);
            }
        }
        if !is_memory && !is_uri {
            restrict_db_permissions(file_path);
        }
        Ok(Self {
            write: Mutex::new(write),
            readers: Mutex::new(readers),
            is_memory,
            encrypted: encrypted && !is_memory,
        })
    }

    /// Open an in-memory store.
    pub fn open_in_memory() -> StoreResult<Self> {
        Self::open(":memory:")
    }

    /// True when the database file is encrypted with SQLCipher.
    pub fn is_encrypted(&self) -> bool {
        self.encrypted
    }

    /// Schema version from `PRAGMA user_version`.
    pub fn schema_version(&self) -> StoreResult<i64> {
        self.with_write(|conn| {
            let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            Ok(v)
        })
    }

    fn with_write<F, T>(&self, f: F) -> StoreResult<T>
    where
        F: FnOnce(&mut Connection) -> StoreResult<T>,
    {
        let mut conn = self
            .write
            .lock()
            .map_err(|_| StoreError::Storage("database writer lock poisoned".into()))?;
        f(&mut conn)
    }

    fn with_read<F, T>(&self, f: F) -> StoreResult<T>
    where
        F: FnOnce(&Connection) -> StoreResult<T>,
    {
        if self.is_memory {
            let conn = self
                .write
                .lock()
                .map_err(|_| StoreError::Storage("database lock poisoned".into()))?;
            return f(&conn);
        }
        let conn = {
            let mut pool = self
                .readers
                .lock()
                .map_err(|_| StoreError::Storage("reader pool lock poisoned".into()))?;
            pool.pop()
                .ok_or_else(|| StoreError::Storage("reader pool exhausted".into()))?
        };
        let outcome = f(&conn);
        if let Ok(mut pool) = self.readers.lock() {
            pool.push(conn);
        }
        outcome
    }

    /// Validate/record the node identity in `node_config`. Refuses to reuse a
    /// database created for a different agency or node.
    pub fn initialize_node(&self, node_id: &str, agency_id: &str, now_ms: i64) -> StoreResult<()> {
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let existing: Option<(String, String, i64, i64)> = tx
                .query_row(
                    "SELECT id, agency_id, descriptor_epoch, schema_version FROM node_config LIMIT 1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            let version = schema_version();
            match existing {
                Some((id, agency, _epoch, _schema)) => {
                    if id != node_id || agency != agency_id {
                        return Err(StoreError::TenantMismatch(
                            "database node_config belongs to a different agency or node".into(),
                        ));
                    }
                    tx.execute(
                        "UPDATE node_config SET schema_version = ?1, updated_at = ?2 WHERE id = ?3",
                        params![version, now_ms, node_id],
                    )?;
                }
                None => {
                    tx.execute(
                        "INSERT INTO node_config(id, agency_id, descriptor_epoch, schema_version, updated_at)
                         VALUES (?1, ?2, 1, ?3, ?4)",
                        params![node_id, agency_id, version, now_ms],
                    )?;
                }
            }
            tx.execute(
                "INSERT OR IGNORE INTO revocation_state(id, cursor, last_verified_at, issuer_epoch)
                 VALUES (1, '', ?1, 0)",
                params![now_ms],
            )?;
            tx.commit()?;
            Ok(())
        })
    }

    /// Read `(descriptor_epoch, schema_version)` from `node_config`.
    pub fn node_descriptor(&self) -> StoreResult<(i64, i64)> {
        self.with_read(|conn| {
            let row: Option<(i64, i64)> = conn
                .query_row(
                    "SELECT descriptor_epoch, schema_version FROM node_config LIMIT 1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            row.ok_or_else(|| StoreError::Storage("node_config has not been initialized".into()))
        })
    }

    /// Fleet identity & place published by `GET /fleet/v1/capabilities`.
    pub fn node_fleet_profile(&self) -> StoreResult<Option<FleetProfile>> {
        self.with_read(|conn| query_fleet_profile(conn))
    }

    /// Update the fleet identity & place shown to couriers and desktop consoles.
    /// Passing an empty profile clears it.
    pub fn set_node_fleet_profile(
        &self,
        input: &FleetProfile,
        actor: &str,
        now_ms: i64,
    ) -> StoreResult<Option<FleetProfile>> {
        let profile = sanitize_fleet_profile(input);
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute(
                "UPDATE node_config
                 SET agency_name = ?1, node_name = ?2, operator_name = ?3, location = ?4,
                     descriptor_epoch = descriptor_epoch + 1, updated_at = ?5",
                params![
                    profile.as_ref().and_then(|p| p.agency_name.clone()),
                    profile.as_ref().and_then(|p| p.node_name.clone()),
                    profile.as_ref().and_then(|p| p.operator_name.clone()),
                    profile.as_ref().and_then(|p| p.location.clone()),
                    now_ms
                ],
            )?;
            insert_audit(&tx, actor, "profile.updated", None, None, now_ms)?;
            tx.commit()?;
            Ok(profile)
        })
    }

    /// Store (or withdraw, with `None`) the courier's shared profile.
    pub fn update_member_profile(
        &self,
        auth: &AuthContext,
        input: Option<&SharedProfileInput>,
        now_ms: i64,
    ) -> StoreResult<MemberProfileOutcome> {
        let profile = match input {
            Some(value) => Some(sanitize_member_profile(value, now_ms)?),
            None => None,
        };
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let status: Option<String> = tx
                .query_row(
                    "SELECT status FROM members WHERE id = ?1",
                    params![auth.member_id],
                    |r| r.get(0),
                )
                .optional()?;
            if status.as_deref() != Some("active") {
                return Err(StoreError::MemberRevoked);
            }
            match &profile {
                Some(value) => {
                    let metrics = value.metrics.as_ref();
                    tx.execute(
                        "INSERT INTO member_profiles(member_id, display_name, cedula, email, phone,
                                                     vehicle_name, vehicle_plate, service_area, shared_at,
                                                     deliveries_total, deliveries_last_30_days,
                                                     rating_average, rating_count)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                         ON CONFLICT(member_id) DO UPDATE SET
                           display_name = excluded.display_name,
                           cedula = excluded.cedula,
                           email = excluded.email,
                           phone = excluded.phone,
                           vehicle_name = excluded.vehicle_name,
                           vehicle_plate = excluded.vehicle_plate,
                           service_area = excluded.service_area,
                           shared_at = excluded.shared_at,
                           deliveries_total = excluded.deliveries_total,
                           deliveries_last_30_days = excluded.deliveries_last_30_days,
                           rating_average = excluded.rating_average,
                           rating_count = excluded.rating_count",
                        params![
                            auth.member_id,
                            value.display_name,
                            value.cedula,
                            value.email,
                            value.phone,
                            value.vehicle_name,
                            value.vehicle_plate,
                            value.service_area,
                            value.shared_at,
                            metrics.and_then(|m| m.deliveries_total),
                            metrics.and_then(|m| m.deliveries_last_30_days),
                            metrics.and_then(|m| m.rating_average),
                            metrics.and_then(|m| m.rating_count)
                        ],
                    )?;
                }
                None => {
                    tx.execute(
                        "DELETE FROM member_profiles WHERE member_id = ?1",
                        params![auth.member_id],
                    )?;
                }
            }
            // Notify connected admin consoles (LUMON Desktop live WebSocket) so
            // the roster label switches between name and Courier ID without
            // waiting for a manual refresh. Kept in the durable event feed for
            // reconnecting admins; no outbox row because Core reports do not
            // carry shared profile data.
            let event = insert_event(
                &tx,
                "member.profile_updated",
                &json!({"memberId": auth.member_id, "profile": &profile}),
                now_ms,
            )?;
            tx.commit()?;
            Ok(MemberProfileOutcome {
                profile,
                events: vec![event],
            })
        })
    }

    /// Record a DPoP `jti` for replay protection. Returns `DpopReplay` when a
    /// proof with the same `(jti, jkt)` was already consumed.
    pub fn consume_dpop_jti(
        &self,
        jti: &str,
        jkt: &str,
        iat: i64,
        expires_at_ms: i64,
        now_ms: i64,
    ) -> StoreResult<()> {
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute(
                "DELETE FROM dpop_replay WHERE expires_at <= ?1",
                params![now_ms],
            )?;
            let inserted = tx.execute(
                "INSERT OR IGNORE INTO dpop_replay(jti, jkt, iat, expires_at) VALUES (?1, ?2, ?3, ?4)",
                params![jti, jkt, iat, expires_at_ms],
            )?;
            if inserted == 0 {
                return Err(StoreError::DpopReplay);
            }
            tx.commit()?;
            Ok(())
        })
    }

    /// Create a one-time invite. Only the SHA-256 hash of the token is stored;
    /// the clear-text token is returned once to the caller.
    pub fn create_invite(
        &self,
        created_by: &str,
        note: Option<&str>,
        ttl_secs: i64,
        now_ms: i64,
    ) -> StoreResult<InviteCreateOutcome> {
        let id = generate_uuid_v4();
        let token = generate_invite_token();
        let secret_hash = hash_token(&token);
        let expires_at = now_ms.saturating_add(ttl_secs.saturating_mul(1000));
        let note = note.map(|n| n.chars().take(MAX_NOTE_LEN).collect::<String>());
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute(
                "INSERT INTO invites(id, secret_hash, expires_at, created_at, created_by, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, secret_hash, expires_at, now_ms, created_by, note],
            )?;
            insert_audit(&tx, created_by, "invite.created", Some(&id), None, now_ms)?;
            let summary = InviteSummary {
                id: id.clone(),
                status: "active".into(),
                created_at: now_ms,
                expires_at,
                consumed_at: None,
                consumed_by_member_id: None,
                revoked_at: None,
                created_by: created_by.to_string(),
                note: note.clone(),
            };
            let event = insert_event(
                &tx,
                "invite.created",
                &json!({"inviteId": id, "expiresAt": expires_at}),
                now_ms,
            )?;
            tx.commit()?;
            Ok(InviteCreateOutcome {
                summary,
                token,
                events: vec![event],
            })
        })
    }

    /// List invites (metadata only, never hashes or tokens), newest first.
    pub fn list_invites(&self, now_ms: i64) -> StoreResult<Vec<InviteSummary>> {
        self.with_read(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, created_at, expires_at, consumed_at, consumed_by_member_id,
                        revoked_at, created_by, note
                 FROM invites ORDER BY created_at DESC, id DESC",
            )?;
            let rows = stmt.query_map([], |r| invite_summary_from_row(r, now_ms))?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    /// Revoke a pending invite. Revoking an already revoked invite is
    /// idempotent; consumed invites cannot be revoked.
    pub fn revoke_invite(
        &self,
        id: &str,
        actor_id: &str,
        note: Option<&str>,
        now_ms: i64,
    ) -> StoreResult<InviteRevokeOutcome> {
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let current: Option<InviteSummary> = tx
                .query_row(
                    "SELECT id, created_at, expires_at, consumed_at, consumed_by_member_id,
                            revoked_at, created_by, note
                     FROM invites WHERE id = ?1",
                    params![id],
                    |r| invite_summary_from_row(r, now_ms),
                )
                .optional()?;
            let Some(current) = current else {
                return Err(StoreError::InviteNotFound);
            };
            if current.consumed_at.is_some() {
                return Err(StoreError::InviteAlreadyConsumed);
            }
            if current.revoked_at.is_some() {
                tx.commit()?;
                return Ok(InviteRevokeOutcome {
                    summary: current,
                    events: Vec::new(),
                });
            }
            tx.execute(
                "UPDATE invites SET revoked_at = ?1 WHERE id = ?2 AND revoked_at IS NULL",
                params![now_ms, id],
            )?;
            insert_audit(&tx, actor_id, "invite.revoked", Some(id), note, now_ms)?;
            let mut summary = current;
            summary.revoked_at = Some(now_ms);
            summary.status = "revoked".into();
            let event = insert_event(
                &tx,
                "invite.revoked",
                &json!({"inviteId": id, "revokedAt": now_ms}),
                now_ms,
            )?;
            tx.commit()?;
            Ok(InviteRevokeOutcome {
                summary,
                events: vec![event],
            })
        })
    }

    /// Permanently delete an invite record from the node. A pending invite
    /// becomes unredeemable immediately; consumed member/device bindings and
    /// their history are untouched. The audit trail records who and why.
    pub fn delete_invite(
        &self,
        id: &str,
        actor_id: &str,
        note: Option<&str>,
        now_ms: i64,
    ) -> StoreResult<InviteDeleteOutcome> {
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let exists: Option<String> = tx
                .query_row(
                    "SELECT id FROM invites WHERE id = ?1",
                    params![id],
                    |r| r.get(0),
                )
                .optional()?;
            if exists.is_none() {
                return Err(StoreError::InviteNotFound);
            }
            tx.execute("DELETE FROM invites WHERE id = ?1", params![id])?;
            insert_audit(&tx, actor_id, "invite.deleted", Some(id), note, now_ms)?;
            let event = insert_event(
                &tx,
                "invite.deleted",
                &json!({"inviteId": id, "deletedAt": now_ms}),
                now_ms,
            )?;
            tx.commit()?;
            Ok(InviteDeleteOutcome {
                invite_id: id.to_string(),
                events: vec![event],
            })
        })
    }

    /// Redeem an invite with an already verified credential + DPoP proof.
    ///
    /// Verification (JWS, DPoP, scope, tenant, replay) happens before this
    /// call. The invite is consumed, membership/device rows are created and
    /// the idempotency record is written in one immediate transaction. A retry
    /// with the same invite token and pairwise subject returns the original
    /// response without consuming anything else.
    #[allow(clippy::too_many_arguments)]
    pub fn redeem_invite(
        &self,
        sub: &str,
        verified_epoch: u64,
        jkt: &str,
        invite_token: &str,
        policy: &CourierPolicy,
        now_ms: i64,
        idempotency_ttl_secs: i64,
        node_id: &str,
        agency_id: &str,
    ) -> StoreResult<JoinOutcome> {
        let token_hash = hash_token(invite_token);

        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let invite: Option<InviteSummary> = tx
                .query_row(
                    "SELECT id, created_at, expires_at, consumed_at, consumed_by_member_id,
                            revoked_at, created_by, note
                     FROM invites WHERE secret_hash = ?1",
                    params![token_hash],
                    |r| invite_summary_from_row(r, now_ms),
                )
                .optional()?;
            let Some(invite) = invite else {
                return Err(StoreError::InviteNotFound);
            };

            // Idempotent retry: same actor + join + invite id returns the
            // stored response even though the invite is already consumed.
            let existing_idem: Option<(String, String, i64)> = tx
                .query_row(
                    "SELECT payload_hash, response, expires_at FROM idempotency
                     WHERE actor_id = ?1 AND operation = 'join' AND key = ?2",
                    params![sub, invite.id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            if let Some((stored_hash, stored_response, expires_at)) = existing_idem {
                if expires_at > now_ms {
                    if !constant_time_eq(stored_hash.as_bytes(), token_hash.as_bytes()) {
                        return Err(StoreError::IdempotencyConflict);
                    }
                    let response: JoinResponse = serde_json::from_str(&stored_response)
                        .map_err(|_| StoreError::Storage("stored join response is corrupt".into()))?;
                    let member = query_member(&tx, &response.member_id)?
                        .ok_or(StoreError::MemberNotFound)?;
                    if member.status != "active" {
                        return Err(StoreError::MemberRevoked);
                    }
                    tx.commit()?;
                    return Ok(JoinOutcome {
                        response,
                        replayed: true,
                        events: Vec::new(),
                    });
                }
                tx.execute(
                    "DELETE FROM idempotency WHERE actor_id = ?1 AND operation = 'join' AND key = ?2",
                    params![sub, invite.id],
                )?;
            }

            if invite.revoked_at.is_some() {
                return Err(StoreError::InviteRevoked);
            }
            if invite.consumed_at.is_some() {
                return Err(StoreError::InviteConsumed);
            }
            if invite.expires_at <= now_ms {
                return Err(StoreError::InviteExpired);
            }

            let existing_member: Option<MemberSummary> = tx
                .query_row(
                    "SELECT id, pairwise_sub, status, verification_epoch, joined_at, revoked_at
                     FROM members WHERE pairwise_sub = ?1",
                    params![sub],
                    member_summary_from_row,
                )
                .optional()?;

            let (member_id, joined_at, created_member) = match existing_member {
                Some(member) => {
                    if member.status != "active" {
                        return Err(StoreError::MemberRevoked);
                    }
                    let epoch = member.verification_epoch.max(verified_epoch);
                    if epoch != member.verification_epoch {
                        tx.execute(
                            "UPDATE members SET verification_epoch = ?1 WHERE id = ?2",
                            params![epoch as i64, member.id],
                        )?;
                    }
                    (member.id, member.joined_at, false)
                }
                None => {
                    let id = generate_uuid_v4();
                    tx.execute(
                        "INSERT INTO members(id, pairwise_sub, status, verification_epoch, joined_at, revoked_at)
                         VALUES (?1, ?2, 'active', ?3, ?4, NULL)",
                        params![id, sub, verified_epoch as i64, now_ms],
                    )?;
                    (id, now_ms, true)
                }
            };

            let existing_device: Option<DeviceSummary> = tx
                .query_row(
                    "SELECT id, member_id, key_thumbprint, epoch, created_at, revoked_at
                     FROM devices
                     WHERE member_id = ?1 AND key_thumbprint = ?2 AND revoked_at IS NULL
                     ORDER BY epoch DESC LIMIT 1",
                    params![member_id, jkt],
                    device_summary_from_row,
                )
                .optional()?;
            let (device, created_device) = match existing_device {
                Some(device) => (device, false),
                None => {
                    let next_epoch: i64 = tx.query_row(
                        "SELECT COALESCE(MAX(epoch), 0) + 1 FROM devices WHERE member_id = ?1",
                        params![member_id],
                        |r| r.get(0),
                    )?;
                    let device_id = generate_uuid_v4();
                    tx.execute(
                        "INSERT INTO devices(id, member_id, key_thumbprint, epoch, created_at, revoked_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, NULL)",
                        params![device_id, member_id, jkt, next_epoch, now_ms],
                    )?;
                    (
                        DeviceSummary {
                            id: device_id,
                            member_id: member_id.clone(),
                            key_thumbprint: jkt.to_string(),
                            epoch: next_epoch,
                            created_at: now_ms,
                            revoked_at: None,
                        },
                        true,
                    )
                }
            };

            // Consume only after all verification and inserts above succeeded.
            let consumed = tx.execute(
                "UPDATE invites SET consumed_at = ?1, consumed_by_member_id = ?2
                 WHERE id = ?3 AND consumed_at IS NULL AND revoked_at IS NULL AND expires_at > ?1",
                params![now_ms, member_id, invite.id],
            )?;
            if consumed != 1 {
                return Err(StoreError::Conflict(
                    "invite state changed while redeeming".into(),
                ));
            }

            let response = JoinResponse {
                member_id: member_id.clone(),
                device_id: device.id.clone(),
                status: "active".into(),
                joined_at,
                agency_id: agency_id.to_string(),
                node_id: node_id.to_string(),
                policy: policy.clone(),
                server_time: now_ms,
            };
            let response_json = serde_json::to_string(&response)
                .map_err(|_| StoreError::Storage("could not encode join response".into()))?;
            let idem_expires = now_ms.saturating_add(idempotency_ttl_secs.saturating_mul(1000));
            tx.execute(
                "INSERT INTO idempotency(actor_id, operation, key, payload_hash, response, expires_at, created_at)
                 VALUES (?1, 'join', ?2, ?3, ?4, ?5, ?6)",
                params![sub, invite.id, token_hash, response_json, idem_expires, now_ms],
            )?;

            if created_member {
                insert_audit(&tx, &member_id, "member.joined", Some(&member_id), None, now_ms)?;
            }
            if created_device {
                insert_audit(&tx, &member_id, "device.bound", Some(&device.id), None, now_ms)?;
            }
            insert_audit(
                &tx,
                &member_id,
                "invite.redeemed",
                Some(&invite.id),
                None,
                now_ms,
            )?;

            let outbox_type = if created_member { "member.joined" } else { "device.bound" };
            insert_outbox(
                &tx,
                outbox_type,
                &json!({
                    "memberId": member_id,
                    "pairwiseSub": sub,
                    "deviceId": device.id,
                    "deviceEpoch": device.epoch,
                    "joinedAt": joined_at,
                    "agencyId": agency_id,
                    "nodeId": node_id,
                }),
                now_ms,
            )?;
            let event = insert_event(
                &tx,
                "member.joined",
                &json!({
                    "memberId": member_id,
                    "deviceId": device.id,
                    "deviceEpoch": device.epoch,
                    "joinedAt": joined_at,
                    "createdMember": created_member,
                }),
                now_ms,
            )?;
            tx.commit()?;
            Ok(JoinOutcome {
                response,
                replayed: false,
                events: vec![event],
            })
        })
    }

    /// Open a local courier session bound to the member's active device,
    /// capped by the Core credential expiry and `ttl_secs`.
    #[allow(clippy::too_many_arguments)]
    pub fn create_session(
        &self,
        sub: &str,
        jkt: &str,
        credential_epoch: u64,
        credential_expires_at_ms: i64,
        ttl_secs: i64,
        now_ms: i64,
        policy: &CourierPolicy,
        agency_id: &str,
        node_id: &str,
    ) -> StoreResult<SessionOutcome> {
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let member: Option<MemberSummary> = tx
                .query_row(
                    "SELECT id, pairwise_sub, status, verification_epoch, joined_at, revoked_at
                     FROM members WHERE pairwise_sub = ?1",
                    params![sub],
                    member_summary_from_row,
                )
                .optional()?;
            let Some(member) = member else {
                return Err(StoreError::MembershipRequired);
            };
            if member.status != "active" {
                return Err(StoreError::MemberRevoked);
            }
            if credential_epoch < member.verification_epoch {
                return Err(StoreError::VerificationStale);
            }
            let device: Option<DeviceSummary> = tx
                .query_row(
                    "SELECT id, member_id, key_thumbprint, epoch, created_at, revoked_at
                     FROM devices
                     WHERE member_id = ?1 AND key_thumbprint = ?2 AND revoked_at IS NULL
                     ORDER BY epoch DESC LIMIT 1",
                    params![member.id, jkt],
                    device_summary_from_row,
                )
                .optional()?;
            let Some(device) = device else {
                return Err(StoreError::DeviceNotLinked);
            };

            let ttl_expiry = now_ms.saturating_add(ttl_secs.saturating_mul(1000));
            let expires_at = ttl_expiry.min(credential_expires_at_ms);
            if expires_at <= now_ms {
                return Err(StoreError::CredentialExpired);
            }

            // Rotate: only the newest session per device stays active.
            tx.execute(
                "UPDATE sessions SET revoked_at = ?1
                 WHERE member_id = ?2 AND device_id = ?3 AND revoked_at IS NULL",
                params![now_ms, member.id, device.id],
            )?;
            let session_id = generate_uuid_v4();
            let token = generate_session_token();
            let token_hash = hash_token(&token);
            tx.execute(
                "INSERT INTO sessions(id, member_id, device_id, token_hash, created_at, expires_at,
                                      credential_expires_at, revoked_at, last_seen_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?5)",
                params![
                    session_id,
                    member.id,
                    device.id,
                    token_hash,
                    now_ms,
                    expires_at,
                    credential_expires_at_ms
                ],
            )?;
            insert_audit(
                &tx,
                &member.id,
                "session.created",
                Some(&session_id),
                None,
                now_ms,
            )?;
            let response = SessionResponse {
                session_token: token,
                expires_at,
                credential_expires_at: credential_expires_at_ms,
                member_id: member.id,
                device_id: device.id,
                agency_id: agency_id.to_string(),
                node_id: node_id.to_string(),
                policy: policy.clone(),
                server_time: now_ms,
            };
            tx.commit()?;
            Ok(SessionOutcome {
                response,
                event_count: 0,
            })
        })
    }

    /// Validate an opaque session token against the DPoP key thumbprint.
    /// Updates `last_seen_at` in the same immediate transaction.
    pub fn authenticate_session(
        &self,
        session_token: &str,
        jkt: &str,
        now_ms: i64,
    ) -> StoreResult<AuthContext> {
        let token_hash = hash_token(session_token);
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let row = tx
                .query_row(
                    "SELECT s.id, s.member_id, s.device_id, s.created_at, s.expires_at, s.revoked_at,
                            s.last_seen_at, s.credential_expires_at,
                            m.pairwise_sub, m.status, m.verification_epoch, m.joined_at, m.revoked_at,
                            d.key_thumbprint, d.epoch, d.created_at, d.revoked_at
                     FROM sessions s
                     JOIN members m ON m.id = s.member_id
                     JOIN devices d ON d.id = s.device_id
                     WHERE s.token_hash = ?1",
                    params![token_hash],
                    |r| {
                        let session_id: String = r.get(0)?;
                        let member_id: String = r.get(1)?;
                        let device_id: String = r.get(2)?;
                        let created_at: i64 = r.get(3)?;
                        let expires_at: i64 = r.get(4)?;
                        let revoked_at: Option<i64> = r.get(5)?;
                        let last_seen_at: i64 = r.get(6)?;
                        let _credential_expires_at: i64 = r.get(7)?;
                        let member = MemberSummary {
                            id: member_id.clone(),
                            pairwise_sub: r.get(8)?,
                            status: r.get(9)?,
                            verification_epoch: r.get::<_, i64>(10)?.max(0) as u64,
                            joined_at: r.get(11)?,
                            revoked_at: r.get(12)?,
                            profile: None,
                        };
                        let device = DeviceSummary {
                            id: device_id.clone(),
                            member_id: member_id.clone(),
                            key_thumbprint: r.get(13)?,
                            epoch: r.get(14)?,
                            created_at: r.get(15)?,
                            revoked_at: r.get(16)?,
                        };
                        let session = SessionSummary {
                            id: session_id,
                            created_at,
                            expires_at,
                            revoked_at,
                            last_seen_at,
                        };
                        Ok((member, device, session))
                    },
                )
                .optional()?;
            let Some((mut member, device, mut session)) = row else {
                return Err(StoreError::SessionInvalid);
            };
            if session.revoked_at.is_some() || member.status != "active" || device.revoked_at.is_some() {
                return Err(StoreError::SessionInvalid);
            }
            if session.expires_at <= now_ms {
                return Err(StoreError::SessionExpired);
            }
            if !constant_time_eq(device.key_thumbprint.as_bytes(), jkt.as_bytes()) {
                return Err(StoreError::DpopBindingMismatch);
            }
            member.profile = query_member_profile(&tx, &member.id)?;
            tx.execute(
                "UPDATE sessions SET last_seen_at = ?1 WHERE id = ?2",
                params![now_ms, session.id],
            )?;
            session.last_seen_at = now_ms;
            tx.commit()?;
            Ok(AuthContext {
                session_id: session.id.clone(),
                member_id: member.id.clone(),
                device_id: device.id.clone(),
                member,
                device,
                session,
                jkt: jkt.to_string(),
            })
        })
    }

    /// Read `GET /fleet/v1/me` data for an authenticated session.
    pub fn me(&self, auth: &AuthContext, now_ms: i64) -> StoreResult<MeResponse> {
        self.with_read(|conn| {
            Ok(MeResponse {
                member: auth.member.clone(),
                device: auth.device.clone(),
                session: auth.session.clone(),
                active_shift: query_active_shift(conn, &auth.member_id)?,
                latest_location: query_latest_location(conn, &auth.member_id)?,
                server_time: now_ms,
            })
        })
    }

    /// Start a shift, or resume the existing active shift for the member.
    pub fn start_shift(&self, auth: &AuthContext, now_ms: i64) -> StoreResult<ShiftOutcome> {
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let member = query_member(&tx, &auth.member_id)?.ok_or(StoreError::MemberNotFound)?;
            if member.status != "active" {
                return Err(StoreError::MemberRevoked);
            }
            if let Some(existing) = query_active_shift(&tx, &auth.member_id)? {
                tx.commit()?;
                return Ok(ShiftOutcome {
                    shift: existing,
                    resumed: true,
                    events: Vec::new(),
                });
            }
            // A new shift must not inherit an old position or trail.
            tx.execute(
                "DELETE FROM location_latest WHERE member_id = ?1",
                params![auth.member_id],
            )?;
            tx.execute(
                "DELETE FROM location_samples WHERE member_id = ?1",
                params![auth.member_id],
            )?;
            let id = generate_uuid_v4();
            tx.execute(
                "INSERT INTO shifts(id, member_id, device_id, status, started_at, ended_at,
                                    last_heartbeat_at, last_accepted_seq)
                 VALUES (?1, ?2, ?3, 'active', ?4, NULL, NULL, 0)",
                params![id, auth.member_id, auth.device_id, now_ms],
            )?;
            let shift = Shift {
                id: id.clone(),
                member_id: auth.member_id.clone(),
                device_id: auth.device_id.clone(),
                status: "active".into(),
                started_at: now_ms,
                ended_at: None,
                last_heartbeat_at: None,
                last_accepted_seq: 0,
            };
            insert_audit(
                &tx,
                &auth.member_id,
                "shift.started",
                Some(&id),
                None,
                now_ms,
            )?;
            insert_outbox(
                &tx,
                "shift.started",
                &json!({
                    "shiftId": id,
                    "memberId": auth.member_id,
                    "startedAt": now_ms,
                    "deviceId": auth.device_id,
                }),
                now_ms,
            )?;
            let event = insert_event(
                &tx,
                "shift.started",
                &json!({"shift": shift, "shiftId": id, "memberId": auth.member_id}),
                now_ms,
            )?;
            tx.commit()?;
            Ok(ShiftOutcome {
                shift,
                resumed: false,
                events: vec![event],
            })
        })
    }

    /// End the caller's own shift. Ending an already ended shift is idempotent.
    pub fn end_shift(
        &self,
        auth: &AuthContext,
        shift_id: &str,
        now_ms: i64,
    ) -> StoreResult<EndShiftOutcome> {
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let shift = query_shift(&tx, shift_id)?.ok_or(StoreError::ShiftNotFound)?;
            if shift.member_id != auth.member_id {
                // Do not reveal that another courier's shift exists.
                return Err(StoreError::ShiftNotFound);
            }
            if shift.status == "ended" {
                tx.execute(
                    "DELETE FROM location_latest WHERE member_id = ?1 AND shift_id = ?2",
                    params![auth.member_id, shift_id],
                )?;
                tx.execute(
                    "DELETE FROM location_samples WHERE member_id = ?1 AND shift_id = ?2",
                    params![auth.member_id, shift_id],
                )?;
                tx.commit()?;
                return Ok(EndShiftOutcome {
                    shift,
                    events: Vec::new(),
                });
            }
            tx.execute(
                "UPDATE shifts SET status = 'ended', ended_at = ?1 WHERE id = ?2 AND status = 'active'",
                params![now_ms, shift_id],
            )?;
            // Latest position and the rolling trail are removed when the shift ends.
            tx.execute(
                "DELETE FROM location_latest WHERE member_id = ?1 AND shift_id = ?2",
                params![auth.member_id, shift_id],
            )?;
            tx.execute(
                "DELETE FROM location_samples WHERE member_id = ?1 AND shift_id = ?2",
                params![auth.member_id, shift_id],
            )?;
            let ended = query_shift(&tx, shift_id)?.ok_or(StoreError::ShiftNotFound)?;
            insert_audit(
                &tx,
                &auth.member_id,
                "shift.ended",
                Some(shift_id),
                None,
                now_ms,
            )?;
            insert_outbox(
                &tx,
                "shift.ended",
                &json!({
                    "shiftId": shift_id,
                    "memberId": auth.member_id,
                    "startedAt": ended.started_at,
                    "endedAt": ended.ended_at.unwrap_or(now_ms),
                }),
                now_ms,
            )?;
            let event = insert_event(
                &tx,
                "shift.ended",
                &json!({"shift": ended, "shiftId": shift_id, "memberId": auth.member_id}),
                now_ms,
            )?;
            tx.commit()?;
            Ok(EndShiftOutcome {
                shift: ended,
                events: vec![event],
            })
        })
    }

    /// Ingest a location batch for the caller's active shift.
    ///
    /// - Per-event validation failures are reported in `rejected` while valid
    ///   events in the same batch proceed.
    /// - `eventId` is idempotent per actor (`accepted` first time, `duplicate`
    ///   on identical retry); reusing an event id with different content rolls
    ///   back the transaction and returns `IdempotencyConflict` (HTTP 409).
    /// - Latest-only: a position is replaced only when `(seq, observedAt)` is
    ///   newer than the stored latest position. Accepted stale observations
    ///   are acknowledged without moving the map or `lastAcceptedSeq` backwards.
    pub fn ingest_location_batch(
        &self,
        auth: &AuthContext,
        req: &LocationBatchRequest,
        now_ms: i64,
        idempotency_ttl_secs: i64,
    ) -> StoreResult<LocationOutcome> {
        if req.events.is_empty() {
            return Err(StoreError::InvalidInput(
                "location batch must contain at least one event".into(),
            ));
        }
        if req.events.len() > MAX_LOCATION_BATCH_EVENTS {
            return Err(StoreError::InvalidInput(format!(
                "location batch exceeds {MAX_LOCATION_BATCH_EVENTS} events"
            )));
        }
        let idem_expires = now_ms.saturating_add(idempotency_ttl_secs.saturating_mul(1000));

        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let shift = query_shift(&tx, &req.shift_id)?.ok_or(StoreError::ShiftNotActive)?;
            if shift.member_id != auth.member_id || shift.status != "active" {
                return Err(StoreError::ShiftNotActive);
            }
            if shift.device_id != auth.device_id {
                return Err(StoreError::ShiftDeviceMismatch);
            }

            let mut latest = query_latest_location(&tx, &auth.member_id)?;
            let mut last_accepted_seq = shift.last_accepted_seq;
            let mut accepted: Vec<String> = Vec::new();
            let mut duplicate: Vec<String> = Vec::new();
            let mut rejected: Vec<RejectedLocationEvent> = Vec::new();
            let mut events: Vec<FleetEvent> = Vec::new();
            let mut batch_seen: HashMap<String, String> = HashMap::new();

            for event in &req.events {
                if let Err((code, detail)) = validate_location_event(event, now_ms) {
                    rejected.push(RejectedLocationEvent {
                        event_id: event.event_id.clone(),
                        code: code.to_string(),
                        detail: detail.to_string(),
                    });
                    continue;
                }
                let payload_hash = location_event_hash(&req.shift_id, event);
                if let Some(previous_hash) = batch_seen.get(&event.event_id) {
                    if previous_hash == &payload_hash {
                        duplicate.push(event.event_id.clone());
                        continue;
                    }
                    return Err(StoreError::IdempotencyConflict);
                }
                batch_seen.insert(event.event_id.clone(), payload_hash.clone());

                let existing: Option<(String, i64)> = tx
                    .query_row(
                        "SELECT payload_hash, expires_at FROM idempotency
                         WHERE actor_id = ?1 AND operation = 'location.event' AND key = ?2",
                        params![auth.member_id, event.event_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                if let Some((stored_hash, expires_at)) = existing {
                    if expires_at > now_ms {
                        if !constant_time_eq(stored_hash.as_bytes(), payload_hash.as_bytes()) {
                            return Err(StoreError::IdempotencyConflict);
                        }
                        duplicate.push(event.event_id.clone());
                        continue;
                    }
                    // Expired idempotency record: remove it and reprocess.
                    tx.execute(
                        "DELETE FROM idempotency WHERE actor_id = ?1 AND operation = 'location.event' AND key = ?2",
                        params![auth.member_id, event.event_id],
                    )?;
                }

                tx.execute(
                    "INSERT INTO idempotency(actor_id, operation, key, payload_hash, response, expires_at, created_at)
                     VALUES (?1, 'location.event', ?2, ?3, '{\"status\":\"accepted\"}', ?4, ?5)",
                    params![
                        auth.member_id,
                        event.event_id,
                        payload_hash,
                        idem_expires,
                        now_ms
                    ],
                )?;
                accepted.push(event.event_id.clone());
                if event.seq > last_accepted_seq {
                    last_accepted_seq = event.seq;
                }
                if event.observed_at >= now_ms.saturating_sub(LOCATION_TRAIL_MS) {
                    tx.execute(
                        "INSERT OR IGNORE INTO location_samples(member_id, shift_id, seq, observed_at, received_at, lat, lng, accuracy_m)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                        params![
                            auth.member_id,
                            req.shift_id,
                            event.seq as i64,
                            event.observed_at,
                            now_ms,
                            event.lat,
                            event.lng,
                            event.accuracy_meters
                        ],
                    )?;
                }

                let is_newer = match &latest {
                    None => true,
                    Some(current) => {
                        current.shift_id != req.shift_id
                            || event.seq > current.seq
                            || (event.seq == current.seq
                                && event.observed_at > current.observed_at)
                    }
                };
                if is_newer {
                    tx.execute(
                        "INSERT INTO location_latest(member_id, shift_id, seq, observed_at, received_at, lat, lng, accuracy_m)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                         ON CONFLICT(member_id) DO UPDATE SET
                            shift_id = excluded.shift_id,
                            seq = excluded.seq,
                            observed_at = excluded.observed_at,
                            received_at = excluded.received_at,
                            lat = excluded.lat,
                            lng = excluded.lng,
                            accuracy_m = excluded.accuracy_m",
                        params![
                            auth.member_id,
                            req.shift_id,
                            event.seq as i64,
                            event.observed_at,
                            now_ms,
                            event.lat,
                            event.lng,
                            event.accuracy_meters
                        ],
                    )?;
                    let updated = LatestLocation {
                        member_id: auth.member_id.clone(),
                        shift_id: req.shift_id.clone(),
                        seq: event.seq,
                        observed_at: event.observed_at,
                        received_at: now_ms,
                        lat: event.lat,
                        lng: event.lng,
                        accuracy_meters: event.accuracy_meters,
                    };
                    latest = Some(updated);
                    let event_row = insert_event(
                        &tx,
                        "location.updated",
                        &json!({
                            "memberId": auth.member_id,
                            "shiftId": req.shift_id,
                            "seq": event.seq,
                            "observedAt": event.observed_at,
                            "receivedAt": now_ms,
                            "lat": event.lat,
                            "lng": event.lng,
                            "accuracyMeters": event.accuracy_meters,
                            "applied": true,
                        }),
                        now_ms,
                    )?;
                    events.push(event_row);
                }
            }

            if !accepted.is_empty() || !duplicate.is_empty() {
                tx.execute(
                    "UPDATE shifts SET last_heartbeat_at = ?1, last_accepted_seq = ?2 WHERE id = ?3",
                    params![now_ms, last_accepted_seq as i64, req.shift_id],
                )?;
            }
            // Sliding window: every accepted batch also drops everything older
            // than ten minutes, so the table cannot grow into GPS history.
            tx.execute(
                "DELETE FROM location_samples WHERE observed_at < ?1",
                params![now_ms.saturating_sub(LOCATION_TRAIL_MS)],
            )?;

            let ack = LocationBatchAck {
                batch_id: req.batch_id.clone(),
                shift_id: req.shift_id.clone(),
                accepted,
                duplicate,
                rejected,
                last_accepted_seq,
                server_time: now_ms,
            };
            tx.commit()?;
            Ok(LocationOutcome { ack, events })
        })
    }

    /// Create an incident on behalf of the authenticated courier. Member and
    /// device come from the session, never from the request body.
    pub fn create_incident_for_courier(
        &self,
        auth: &AuthContext,
        input: &IncidentCreateRequest,
        now_ms: i64,
    ) -> StoreResult<IncidentOutcome> {
        validate_incident_fields(
            &input.severity,
            &input.category,
            &input.description,
            input.lat,
            input.lng,
            input.accuracy_meters,
        )
        .map_err(StoreError::InvalidInput)?;
        if let Some(shift_id) = &input.shift_id {
            if shift_id.trim().is_empty() {
                return Err(StoreError::InvalidInput("shiftId must not be empty".into()));
            }
        }
        // The courier may only reference their own shift.
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            if let Some(shift_id) = &input.shift_id {
                let shift = query_shift(&tx, shift_id)?.ok_or(StoreError::ShiftNotFound)?;
                if shift.member_id != auth.member_id {
                    return Err(StoreError::ShiftNotFound);
                }
            }
            let outcome = create_incident_tx(
                &tx,
                &auth.member_id,
                &auth.member_id,
                Some(auth.member_id.clone()),
                input.clone(),
                now_ms,
            )?;
            tx.commit()?;
            Ok(outcome)
        })
    }

    /// Create an incident as an admin (member and/or shift optional).
    pub fn create_incident_as_admin(
        &self,
        admin_actor: &str,
        input: &AdminIncidentCreateRequest,
        now_ms: i64,
    ) -> StoreResult<IncidentOutcome> {
        validate_incident_fields(
            &input.severity,
            &input.category,
            &input.description,
            input.lat,
            input.lng,
            input.accuracy_meters,
        )
        .map_err(StoreError::InvalidInput)?;
        let converted = IncidentCreateRequest {
            shift_id: input.shift_id.clone(),
            severity: input.severity.clone(),
            category: input.category.clone(),
            description: input.description.clone(),
            lat: input.lat,
            lng: input.lng,
            accuracy_meters: input.accuracy_meters,
        };
        let member_id = input.member_id.clone();
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let mut effective_member = member_id.clone();
            if let Some(mid) = &member_id {
                if mid.trim().is_empty() || query_member(&tx, mid)?.is_none() {
                    return Err(StoreError::MemberNotFound);
                }
            }
            if let Some(shift_id) = &converted.shift_id {
                let shift = query_shift(&tx, shift_id)?.ok_or(StoreError::ShiftNotFound)?;
                if let Some(mid) = &effective_member {
                    if mid != &shift.member_id {
                        return Err(StoreError::InvalidInput(
                            "shiftId does not belong to memberId".into(),
                        ));
                    }
                } else {
                    effective_member = Some(shift.member_id);
                }
            }
            let outcome = create_incident_tx(
                &tx,
                admin_actor,
                admin_actor,
                effective_member,
                converted,
                now_ms,
            )?;
            tx.commit()?;
            Ok(outcome)
        })
    }

    /// List incidents for the authenticated courier (own only).
    pub fn list_incidents_for_member(&self, member_id: &str) -> StoreResult<Vec<Incident>> {
        self.with_read(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, member_id, shift_id, severity, category, description, status,
                        created_at, updated_at, resolved_at, lat, lng, accuracy_m, created_by
                 FROM incidents WHERE member_id = ?1 ORDER BY created_at DESC, id DESC",
            )?;
            let rows = stmt.query_map(params![member_id], incident_from_row)?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    /// List all incidents (admin), newest first, optionally filtered by status.
    pub fn list_incidents(&self, status: Option<&str>, limit: usize) -> StoreResult<Vec<Incident>> {
        let limit = limit.clamp(1, 500) as i64;
        self.with_read(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, member_id, shift_id, severity, category, description, status,
                        created_at, updated_at, resolved_at, lat, lng, accuracy_m, created_by
                 FROM incidents
                 WHERE (?1 IS NULL OR status = ?1)
                 ORDER BY created_at DESC, id DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![status, limit], incident_from_row)?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    /// Admin triage: update status/severity/category/description with a strict
    /// transition check and an audit event (no description or location).
    pub fn patch_incident(
        &self,
        id: &str,
        patch: &IncidentPatchRequest,
        admin_actor: &str,
        now_ms: i64,
    ) -> StoreResult<IncidentPatchOutcome> {
        if patch.status.is_none()
            && patch.severity.is_none()
            && patch.category.is_none()
            && patch.description.is_none()
        {
            return Err(StoreError::InvalidInput(
                "at least one mutable incident field is required".into(),
            ));
        }
        if let Some(status) = &patch.status {
            if !is_valid_incident_status(status) {
                return Err(StoreError::InvalidInput(
                    "unsupported incident status".into(),
                ));
            }
        }
        if let Some(severity) = &patch.severity {
            if !is_valid_severity(severity) {
                return Err(StoreError::InvalidInput(
                    "unsupported incident severity".into(),
                ));
            }
        }
        if let Some(category) = &patch.category {
            if category.trim().is_empty() || category.len() > MAX_CATEGORY_LEN {
                return Err(StoreError::InvalidInput(
                    "category must be 1..=64 characters".into(),
                ));
            }
        }
        if let Some(description) = &patch.description {
            if description.trim().is_empty() || description.len() > MAX_DESCRIPTION_LEN {
                return Err(StoreError::InvalidInput(
                    "description must be 1..=2000 characters".into(),
                ));
            }
        }
        if let Some(reason) = &patch.reason {
            if reason.len() > MAX_NOTE_LEN {
                return Err(StoreError::InvalidInput(
                    "reason must be at most 512 characters".into(),
                ));
            }
        }
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let current = query_incident(&tx, id)?.ok_or(StoreError::IncidentNotFound)?;
            let mut next = current.clone();
            let mut changes: Vec<String> = Vec::new();
            if let Some(status) = &patch.status {
                if status != &current.status {
                    if !incident_transition_allowed(&current.status, status) {
                        return Err(StoreError::InvalidTransition(format!(
                            "cannot move incident from {} to {}",
                            current.status, status
                        )));
                    }
                    next.status = status.clone();
                    changes.push(format!("status:{}->{}", current.status, status));
                    if status == "resolved" || status == "dismissed" {
                        next.resolved_at = Some(current.resolved_at.unwrap_or(now_ms));
                    } else if status == "open" {
                        next.resolved_at = None;
                    }
                }
            }
            if let Some(severity) = &patch.severity {
                if severity != &current.severity {
                    next.severity = severity.clone();
                    changes.push("severity".into());
                }
            }
            if let Some(category) = &patch.category {
                if category != &current.category {
                    next.category = category.clone();
                    changes.push("category".into());
                }
            }
            if let Some(description) = &patch.description {
                if description != &current.description {
                    next.description = description.clone();
                    changes.push("description".into());
                }
            }
            if changes.is_empty() {
                tx.commit()?;
                return Ok(IncidentPatchOutcome {
                    incident: current,
                    events: Vec::new(),
                });
            }
            next.updated_at = now_ms;
            tx.execute(
                "UPDATE incidents SET severity = ?1, category = ?2, description = ?3,
                        status = ?4, updated_at = ?5, resolved_at = ?6
                 WHERE id = ?7",
                params![
                    next.severity,
                    next.category,
                    next.description,
                    next.status,
                    next.updated_at,
                    next.resolved_at,
                    next.id
                ],
            )?;
            let audit_reason = patch.reason.clone().unwrap_or_else(|| changes.join(","));
            insert_audit(
                &tx,
                admin_actor,
                "incident.updated",
                Some(id),
                Some(&audit_reason),
                now_ms,
            )?;
            insert_outbox(
                &tx,
                "incident.updated",
                &json!({
                    "incidentId": next.id,
                    "memberId": next.member_id,
                    "shiftId": next.shift_id,
                    "severity": next.severity,
                    "category": next.category,
                    "description": next.description,
                    "status": next.status,
                    "createdAt": next.created_at,
                    "updatedAt": next.updated_at,
                    "resolvedAt": next.resolved_at,
                    "lat": next.lat,
                    "lng": next.lng,
                    "accuracyMeters": next.accuracy_meters,
                }),
                now_ms,
            )?;
            let event = insert_event(
                &tx,
                "incident.updated",
                &json!({
                    "incident": next,
                    "incidentId": id,
                    "memberId": next.member_id,
                }),
                now_ms,
            )?;
            tx.commit()?;
            Ok(IncidentPatchOutcome {
                incident: next,
                events: vec![event],
            })
        })
    }

    /// Admin roster with devices, active shift, latest location and active
    /// session count.
    pub fn list_couriers(&self, now_ms: i64) -> StoreResult<Vec<CourierSummary>> {
        self.with_read(|conn| load_courier_summaries(conn, now_ms))
    }

    /// Revoke a courier membership: sessions and devices are revoked, active
    /// shift ended and latest position deleted in one transaction.
    pub fn revoke_courier(
        &self,
        member_id: &str,
        admin_actor: &str,
        reason: Option<&str>,
        now_ms: i64,
    ) -> StoreResult<CourierRevokeOutcome> {
        let reason = reason.map(|r| r.chars().take(MAX_NOTE_LEN).collect::<String>());
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let member = query_member(&tx, member_id)?.ok_or(StoreError::MemberNotFound)?;
            let mut events = Vec::new();
            if member.status == "revoked" {
                let courier = courier_summary_conn(&tx, member, now_ms)?;
                tx.commit()?;
                return Ok(CourierRevokeOutcome {
                    courier,
                    events,
                });
            }
            let active_shift = query_active_shift(&tx, member_id)?;
            tx.execute(
                "UPDATE members SET status = 'revoked', revoked_at = ?1 WHERE id = ?2",
                params![now_ms, member_id],
            )?;
            tx.execute(
                "UPDATE devices SET revoked_at = ?1 WHERE member_id = ?2 AND revoked_at IS NULL",
                params![now_ms, member_id],
            )?;
            tx.execute(
                "UPDATE sessions SET revoked_at = ?1 WHERE member_id = ?2 AND revoked_at IS NULL",
                params![now_ms, member_id],
            )?;
            tx.execute(
                "UPDATE shifts SET status = 'ended', ended_at = ?1 WHERE member_id = ?2 AND status = 'active'",
                params![now_ms, member_id],
            )?;
            tx.execute(
                "DELETE FROM location_latest WHERE member_id = ?1",
                params![member_id],
            )?;
            tx.execute(
                "DELETE FROM location_samples WHERE member_id = ?1",
                params![member_id],
            )?;
            insert_audit(
                &tx,
                admin_actor,
                "member.revoked",
                Some(member_id),
                reason.as_deref(),
                now_ms,
            )?;
            insert_outbox(
                &tx,
                "member.revoked",
                &json!({"memberId": member_id, "revokedAt": now_ms}),
                now_ms,
            )?;
            let mut member_after = member;
            member_after.status = "revoked".into();
            member_after.revoked_at = Some(now_ms);
            if let Some(shift) = active_shift {
                let ended = query_shift(&tx, &shift.id)?.unwrap_or(shift);
                insert_outbox(
                    &tx,
                    "shift.ended",
                    &json!({
                        "shiftId": ended.id,
                        "memberId": member_id,
                        "startedAt": ended.started_at,
                        "endedAt": ended.ended_at.unwrap_or(now_ms),
                    }),
                    now_ms,
                )?;
                events.push(insert_event(
                    &tx,
                    "shift.ended",
                    &json!({"shift": ended, "shiftId": ended.id, "memberId": member_id}),
                    now_ms,
                )?);
            }
            events.push(insert_event(
                &tx,
                "member.revoked",
                &json!({"memberId": member_id, "revokedAt": now_ms}),
                now_ms,
            )?);
            let courier = courier_summary_conn(&tx, member_after, now_ms)?;
            tx.commit()?;
            Ok(CourierRevokeOutcome { courier, events })
        })
    }

    /// Permanently delete a revoked courier record from the node.
    ///
    /// Only a revoked membership may be deleted: an active courier must be
    /// revoked first, which closes its devices, sessions and active shift and
    /// publishes `member.revoked`. Deletion then removes the member and every
    /// child row bound to it (`ON DELETE CASCADE`: devices, sessions, shifts,
    /// latest location, 10-minute trail and shared profile). Incidents keep
    /// their record with `member_id`/`shift_id` cleared, consumed invites lose
    /// `consumed_by_member_id`, and the audit trail records `member.deleted`.
    /// Removing the pairwise-sub row lets the same courier join again later
    /// with a fresh invitation.
    pub fn delete_courier(
        &self,
        member_id: &str,
        admin_actor: &str,
        reason: Option<&str>,
        now_ms: i64,
    ) -> StoreResult<CourierDeleteOutcome> {
        let reason = reason.map(|r| r.chars().take(MAX_NOTE_LEN).collect::<String>());
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let member = query_member(&tx, member_id)?.ok_or(StoreError::MemberNotFound)?;
            if member.status != "revoked" {
                return Err(StoreError::MemberActive);
            }
            tx.execute("DELETE FROM members WHERE id = ?1", params![member_id])?;
            insert_audit(
                &tx,
                admin_actor,
                "member.deleted",
                Some(member_id),
                reason.as_deref(),
                now_ms,
            )?;
            let event = insert_event(
                &tx,
                "member.deleted",
                &json!({"memberId": member_id, "deletedAt": now_ms}),
                now_ms,
            )?;
            tx.commit()?;
            Ok(CourierDeleteOutcome {
                member_id: member_id.to_string(),
                events: vec![event],
            })
        })
    }

    /// Pending report events whose retry delay has elapsed.
    pub fn due_outbox(&self, now_ms: i64, limit: usize) -> StoreResult<Vec<OutboxRow>> {
        let limit = limit.clamp(1, 100) as i64;
        self.with_read(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, type, payload, created_at, attempts
                 FROM outbox
                 WHERE next_attempt_at <= ?1
                 ORDER BY id ASC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![now_ms, limit], |row| {
                let payload_text: String = row.get(2)?;
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    payload_text,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })?;
            let mut out = Vec::new();
            for row in rows {
                let (id, kind, payload_text, created_at, attempts) = row?;
                let payload = serde_json::from_str(&payload_text)
                    .unwrap_or_else(|_| Value::String(String::new()));
                out.push(OutboxRow {
                    id,
                    kind,
                    payload,
                    created_at,
                    attempts,
                });
            }
            Ok(out)
        })
    }

    /// Remove events accepted by LUMON Core.
    pub fn acknowledge_outbox(&self, ids: &[i64]) -> StoreResult<()> {
        if ids.is_empty() {
            return Ok(());
        }
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            for id in ids {
                tx.execute("DELETE FROM outbox WHERE id = ?1", params![id])?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    /// Record a failed delivery attempt and schedule a bounded exponential retry.
    pub fn retry_outbox(&self, rows: &[(i64, i64)], now_ms: i64) -> StoreResult<()> {
        if rows.is_empty() {
            return Ok(());
        }
        self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            for (id, attempts) in rows {
                let next_attempts = attempts.saturating_add(1);
                let delay_ms = 1_000i64
                    .saturating_mul(1i64 << next_attempts.clamp(1, 7))
                    .min(300_000);
                tx.execute(
                    "UPDATE outbox SET attempts = ?1, next_attempt_at = ?2 WHERE id = ?3",
                    params![next_attempts, now_ms.saturating_add(delay_ms), id],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    /// Queue an aggregated operational metrics snapshot for LUMON.
    pub fn enqueue_metrics_snapshot(&self, now_ms: i64) -> StoreResult<()> {
        self.with_write(|conn| {
            let metrics = metrics_conn(conn, now_ms)?;
            let value = serde_json::to_value(&metrics)
                .map_err(|_| StoreError::Storage("metrics encoding failed".into()))?;
            insert_outbox(conn, "metrics.snapshot", &value, now_ms)?;
            // Keep the local queue bounded even when no Core token is
            // configured (insert_outbox already enforces the same cap).
            conn.execute(
                "DELETE FROM outbox WHERE id NOT IN (SELECT id FROM outbox ORDER BY id DESC LIMIT ?1)",
                params![MAX_OUTBOX_ROWS],
            )?;
            Ok(())
        })
    }

    /// Rolling ten-minute trail for one courier. Samples outside the window
    /// are never returned, even if a previous purge was interrupted.
    pub fn location_trail(
        &self,
        member_id: &str,
        now_ms: i64,
    ) -> StoreResult<Vec<LocationSample>> {
        let cutoff = now_ms.saturating_sub(LOCATION_TRAIL_MS);
        self.with_read(|conn| {
            let mut stmt = conn.prepare(
                "SELECT seq, observed_at, lat, lng, accuracy_m
                 FROM location_samples
                 WHERE member_id = ?1 AND observed_at >= ?2
                 ORDER BY observed_at ASC, seq ASC
                 LIMIT 2000",
            )?;
            let rows = stmt.query_map(params![member_id, cutoff], |row| {
                Ok(LocationSample {
                    seq: row.get::<_, i64>(0)? as u64,
                    observed_at: row.get(1)?,
                    lat: row.get(2)?,
                    lng: row.get(3)?,
                    accuracy_meters: row.get(4)?,
                })
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(StoreError::from)
        })
    }

    /// Aggregated operational metrics.
    pub fn metrics(&self, now_ms: i64) -> StoreResult<Metrics> {
        self.with_read(|conn| metrics_conn(conn, now_ms))
    }

    /// Cursor-paginated audit feed.
    pub fn list_audit(
        &self,
        after: i64,
        limit: usize,
    ) -> StoreResult<(Vec<AuditEvent>, Option<String>)> {
        let limit = limit.clamp(1, 500) as i64;
        self.with_read(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, actor_id, action, target_id, reason, created_at
                 FROM audit_events WHERE id > ?1 ORDER BY id ASC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![after, limit], |r| {
                Ok(AuditEvent {
                    id: r.get(0)?,
                    actor_id: r.get(1)?,
                    action: r.get(2)?,
                    target_id: r.get(3)?,
                    reason: r.get(4)?,
                    created_at: r.get(5)?,
                })
            })?;
            let events: Vec<AuditEvent> = rows.collect::<rusqlite::Result<Vec<_>>>()?;
            let next = events.last().map(|e| e.id.to_string());
            Ok((events, next))
        })
    }

    /// Cursor-paginated event feed used by dashboards and reconnect catch-up.
    pub fn list_events(
        &self,
        cursor: i64,
        limit: usize,
        types: Option<&[String]>,
        now_ms: i64,
    ) -> StoreResult<EventsResponse> {
        let limit = limit.clamp(1, 500) as i64;
        self.with_read(|conn| {
            let latest_cursor: i64 =
                conn.query_row("SELECT COALESCE(MAX(id), 0) FROM events", [], |r| r.get(0))?;
            let min_id: Option<i64> =
                conn.query_row("SELECT MIN(id) FROM events", [], |r| r.get(0))?;
            let retained_from = min_id.unwrap_or(latest_cursor.saturating_add(1));
            let resync_required = cursor > latest_cursor
                || (min_id.is_some() && cursor < retained_from.saturating_sub(1));

            let mut events = Vec::new();
            if !resync_required {
                match types {
                    Some(types) if !types.is_empty() => {
                        let placeholders = std::iter::repeat_n("?", types.len())
                            .collect::<Vec<_>>()
                            .join(",");
                        let sql = format!(
                            "SELECT id, type, payload, created_at FROM events
                             WHERE id > ?1 AND type IN ({placeholders})
                             ORDER BY id ASC LIMIT ?{}",
                            types.len() + 2
                        );
                        let mut stmt = conn.prepare(&sql)?;
                        let mut bind: Vec<rusqlite::types::Value> = Vec::new();
                        bind.push(rusqlite::types::Value::Integer(cursor));
                        for t in types {
                            bind.push(rusqlite::types::Value::Text(t.clone()));
                        }
                        bind.push(rusqlite::types::Value::Integer(limit));
                        let rows =
                            stmt.query_map(rusqlite::params_from_iter(bind), event_from_row)?;
                        for row in rows {
                            events.push(row?);
                        }
                    }
                    _ => {
                        let mut stmt = conn.prepare(
                            "SELECT id, type, payload, created_at FROM events
                             WHERE id > ?1 ORDER BY id ASC LIMIT ?2",
                        )?;
                        let rows = stmt.query_map(params![cursor, limit], event_from_row)?;
                        for row in rows {
                            events.push(row?);
                        }
                    }
                }
            }
            let next_cursor = events.last().map(|e| e.id.to_string());
            Ok(EventsResponse {
                events,
                next_cursor,
                latest_cursor,
                retained_from,
                resync_required,
                server_time: now_ms,
            })
        })
    }

    /// Apply retention rules in one transaction, then checkpoint WAL.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_retention(
        &self,
        actor: &str,
        now_ms: i64,
        location_ttl_ms: i64,
        event_retention_secs: i64,
        audit_retention_secs: i64,
        incident_retention_secs: i64,
        invite_retention_secs: i64,
        session_retention_secs: i64,
        scopes: RetentionScopes,
    ) -> StoreResult<RetentionOutcome> {
        let event_cutoff = now_ms.saturating_sub(event_retention_secs.saturating_mul(1000));
        let audit_cutoff = now_ms.saturating_sub(audit_retention_secs.saturating_mul(1000));
        let incident_cutoff = now_ms.saturating_sub(incident_retention_secs.saturating_mul(1000));
        let invite_cutoff = now_ms.saturating_sub(invite_retention_secs.saturating_mul(1000));
        let session_cutoff = now_ms.saturating_sub(session_retention_secs.saturating_mul(1000));
        let location_cutoff = now_ms.saturating_sub(location_ttl_ms);

        let outcome = self.with_write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let locations_deleted = if scopes.locations {
                let latest_deleted = tx.execute(
                    "DELETE FROM location_latest
                     WHERE received_at < ?1
                        OR NOT EXISTS (
                            SELECT 1 FROM shifts s
                            WHERE s.id = location_latest.shift_id
                              AND s.member_id = location_latest.member_id
                              AND s.status = 'active'
                        )",
                    params![location_cutoff],
                )? as i64;
                tx.execute(
                    "DELETE FROM location_samples
                     WHERE observed_at < ?1
                        OR NOT EXISTS (
                            SELECT 1 FROM shifts s
                            WHERE s.id = location_samples.shift_id
                              AND s.member_id = location_samples.member_id
                              AND s.status = 'active'
                        )",
                    params![now_ms.saturating_sub(LOCATION_TRAIL_MS)],
                )?;
                latest_deleted
            } else {
                0
            };
            let sessions_deleted = if scopes.sessions {
                tx.execute(
                    "DELETE FROM sessions
                     WHERE expires_at < ?1 OR (revoked_at IS NOT NULL AND revoked_at < ?1)",
                    params![session_cutoff],
                )? as i64
            } else {
                0
            };
            let replays_deleted = if scopes.replays {
                tx.execute(
                    "DELETE FROM dpop_replay WHERE expires_at <= ?1",
                    params![now_ms],
                )? as i64
            } else {
                0
            };
            let idempotency_deleted = if scopes.idempotency {
                tx.execute(
                    "DELETE FROM idempotency WHERE expires_at <= ?1",
                    params![now_ms],
                )? as i64
            } else {
                0
            };
            let invites_deleted = if scopes.invites {
                tx.execute(
                    "DELETE FROM invites
                     WHERE expires_at < ?1
                        OR (consumed_at IS NOT NULL AND consumed_at < ?1)
                        OR (revoked_at IS NOT NULL AND revoked_at < ?1)",
                    params![invite_cutoff],
                )? as i64
            } else {
                0
            };
            let events_deleted = if scopes.events {
                tx.execute(
                    "DELETE FROM outbox WHERE created_at < ?1",
                    params![event_cutoff],
                )?;
                tx.execute(
                    "DELETE FROM events WHERE created_at < ?1",
                    params![event_cutoff],
                )? as i64
            } else {
                0
            };
            let audit_deleted = if scopes.audit {
                tx.execute(
                    "DELETE FROM audit_events WHERE created_at < ?1",
                    params![audit_cutoff],
                )? as i64
            } else {
                0
            };
            let incidents_deleted = if scopes.incidents {
                tx.execute(
                    "DELETE FROM incidents
                     WHERE status IN ('resolved', 'dismissed')
                       AND COALESCE(resolved_at, updated_at) < ?1",
                    params![incident_cutoff],
                )? as i64
            } else {
                0
            };

            let mut report = RetentionReport {
                server_time: now_ms,
                locations_deleted,
                sessions_deleted,
                replays_deleted,
                idempotency_deleted,
                invites_deleted,
                events_deleted,
                audit_deleted,
                incidents_deleted,
                total_deleted: 0,
            };
            report.total_deleted = locations_deleted
                + sessions_deleted
                + replays_deleted
                + idempotency_deleted
                + invites_deleted
                + events_deleted
                + audit_deleted
                + incidents_deleted;
            let scope_names = retention_scope_names(scopes);
            let summary = format!(
                "scopes={},locations={locations_deleted},sessions={sessions_deleted},replays={replays_deleted},idempotency={idempotency_deleted},invites={invites_deleted},events={events_deleted},audit={audit_deleted},incidents={incidents_deleted}",
                scope_names.join("+")
            );
            insert_audit(
                &tx,
                actor,
                "retention.applied",
                None,
                Some(&summary),
                now_ms,
            )?;
            let mut payload = serde_json::to_value(&report)
                .map_err(|_| StoreError::Storage("retention report encoding failed".into()))?;
            if let Some(object) = payload.as_object_mut() {
                object.insert("scopes".to_string(), json!(scope_names));
                object.insert("actor".to_string(), json!(actor));
            }
            let event = insert_event(&tx, "retention.applied", &payload, now_ms)?;
            tx.commit()?;
            Ok(RetentionOutcome {
                report,
                events: vec![event],
            })
        })?;

        // Best-effort passive checkpoint keeps WAL growth bounded.
        if !self.is_memory {
            let _ = self.with_write(|conn| {
                conn.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |_| Ok(()))?;
                Ok(())
            });
        }
        Ok(outcome)
    }

    /// Build a consistent dashboard snapshot and capture the event cursor.
    pub fn snapshot(&self, now_ms: i64) -> StoreResult<SnapshotOutcome> {
        self.with_read(|conn| {
            let cursor: i64 =
                conn.query_row("SELECT COALESCE(MAX(id), 0) FROM events", [], |r| r.get(0))?;
            let couriers = load_courier_summaries(conn, now_ms)?;
            let open_incidents = {
                let mut stmt = conn.prepare(
                    "SELECT id, member_id, shift_id, severity, category, description, status,
                            created_at, updated_at, resolved_at, lat, lng, accuracy_m, created_by
                     FROM incidents
                     WHERE status NOT IN ('resolved', 'dismissed')
                     ORDER BY created_at DESC, id DESC LIMIT 200",
                )?;
                let rows = stmt.query_map([], incident_from_row)?;
                rows.collect::<rusqlite::Result<Vec<_>>>()?
            };
            let metrics = metrics_conn(conn, now_ms)?;
            Ok(SnapshotOutcome {
                snapshot: LiveSnapshot {
                    frame_type: "snapshot".into(),
                    cursor,
                    resync: true,
                    server_time: now_ms,
                    couriers,
                    open_incidents,
                    metrics,
                },
            })
        })
    }

    /// Latest event id (used for heartbeat frames).
    pub fn latest_event_cursor(&self) -> StoreResult<i64> {
        self.with_read(|conn| {
            let id: i64 =
                conn.query_row("SELECT COALESCE(MAX(id), 0) FROM events", [], |r| r.get(0))?;
            Ok(id)
        })
    }
}

// ---------------------------------------------------------------------------
// Row helpers
// ---------------------------------------------------------------------------

fn member_summary_from_row(row: &Row<'_>) -> rusqlite::Result<MemberSummary> {
    Ok(MemberSummary {
        id: row.get(0)?,
        pairwise_sub: row.get(1)?,
        status: row.get(2)?,
        verification_epoch: row.get::<_, i64>(3)?.max(0) as u64,
        joined_at: row.get(4)?,
        revoked_at: row.get(5)?,
        profile: None,
    })
}

fn query_member_profile(
    conn: &Connection,
    member_id: &str,
) -> StoreResult<Option<MemberProfile>> {
    Ok(conn
        .query_row(
            "SELECT display_name, cedula, email, phone, vehicle_name, vehicle_plate, service_area, shared_at,
                    deliveries_total, deliveries_last_30_days, rating_average, rating_count
             FROM member_profiles WHERE member_id = ?1",
            params![member_id],
            |r| {
                let metrics = SharedMetrics {
                    deliveries_total: r.get(8)?,
                    deliveries_last_30_days: r.get(9)?,
                    rating_average: r.get(10)?,
                    rating_count: r.get(11)?,
                };
                Ok(MemberProfile {
                    display_name: r.get(0)?,
                    cedula: r.get(1)?,
                    email: r.get(2)?,
                    phone: r.get(3)?,
                    vehicle_name: r.get(4)?,
                    vehicle_plate: r.get(5)?,
                    service_area: r.get(6)?,
                    shared_at: r.get(7)?,
                    metrics: (!metrics.is_empty()).then_some(metrics),
                })
            },
        )
        .optional()?)
}

fn query_fleet_profile(conn: &Connection) -> StoreResult<Option<FleetProfile>> {
    let row: Option<(Option<String>, Option<String>, Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT agency_name, node_name, operator_name, location FROM node_config LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((agency_name, node_name, operator_name, location)) = row else {
        return Ok(None);
    };
    let profile = FleetProfile {
        agency_name: clean_profile_text(agency_name),
        node_name: clean_profile_text(node_name),
        operator_name: clean_profile_text(operator_name),
        location: clean_profile_text(location),
    };
    if profile.is_empty() {
        Ok(None)
    } else {
        Ok(Some(profile))
    }
}

/// Maximum characters kept for each shared profile field.
const MAX_PROFILE_TEXT_LEN: usize = 120;

fn clean_profile_text(value: Option<String>) -> Option<String> {
    let text = value?;
    let cleaned: String = text
        .chars()
        .filter(|ch| !ch.is_control())
        .take(MAX_PROFILE_TEXT_LEN)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn sanitize_fleet_profile(input: &FleetProfile) -> Option<FleetProfile> {
    let profile = FleetProfile {
        agency_name: clean_profile_text(input.agency_name.clone()),
        node_name: clean_profile_text(input.node_name.clone()),
        operator_name: clean_profile_text(input.operator_name.clone()),
        location: clean_profile_text(input.location.clone()),
    };
    if profile.is_empty() {
        None
    } else {
        Some(profile)
    }
}

fn sanitize_member_profile(
    input: &SharedProfileInput,
    now_ms: i64,
) -> StoreResult<MemberProfile> {
    let display_name = clean_profile_text(Some(input.display_name.clone()))
        .ok_or_else(|| StoreError::InvalidInput("displayName is required".into()))?;
    let metrics = input.metrics.as_ref().and_then(|metrics| {
        let clean = SharedMetrics {
            deliveries_total: metrics.deliveries_total.map(|value| value.max(0)),
            deliveries_last_30_days: metrics.deliveries_last_30_days.map(|value| value.max(0)),
            rating_average: metrics
                .rating_average
                .filter(|value| value.is_finite())
                .map(|value| value.clamp(0.0, 5.0)),
            rating_count: metrics.rating_count.map(|value| value.max(0)),
        };
        (!clean.is_empty()).then_some(clean)
    });
    Ok(MemberProfile {
        display_name,
        cedula: clean_profile_text(input.cedula.clone()),
        email: clean_profile_text(input.email.clone()),
        phone: clean_profile_text(input.phone.clone()),
        vehicle_name: clean_profile_text(input.vehicle_name.clone()),
        vehicle_plate: clean_profile_text(input.vehicle_plate.clone()),
        service_area: clean_profile_text(input.service_area.clone()),
        metrics,
        shared_at: now_ms,
    })
}

fn device_summary_from_row(row: &Row<'_>) -> rusqlite::Result<DeviceSummary> {
    Ok(DeviceSummary {
        id: row.get(0)?,
        member_id: row.get(1)?,
        key_thumbprint: row.get(2)?,
        epoch: row.get(3)?,
        created_at: row.get(4)?,
        revoked_at: row.get(5)?,
    })
}

fn shift_from_row(row: &Row<'_>) -> rusqlite::Result<Shift> {
    let seq: i64 = row.get(7)?;
    Ok(Shift {
        id: row.get(0)?,
        member_id: row.get(1)?,
        device_id: row.get(2)?,
        status: row.get(3)?,
        started_at: row.get(4)?,
        ended_at: row.get(5)?,
        last_heartbeat_at: row.get(6)?,
        last_accepted_seq: seq.max(0) as u64,
    })
}

fn latest_location_from_row(row: &Row<'_>) -> rusqlite::Result<LatestLocation> {
    let seq: i64 = row.get(2)?;
    Ok(LatestLocation {
        member_id: row.get(0)?,
        shift_id: row.get(1)?,
        seq: seq.max(0) as u64,
        observed_at: row.get(3)?,
        received_at: row.get(4)?,
        lat: row.get(5)?,
        lng: row.get(6)?,
        accuracy_meters: row.get(7)?,
    })
}

fn incident_from_row(row: &Row<'_>) -> rusqlite::Result<Incident> {
    Ok(Incident {
        id: row.get(0)?,
        member_id: row.get(1)?,
        shift_id: row.get(2)?,
        severity: row.get(3)?,
        category: row.get(4)?,
        description: row.get(5)?,
        status: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
        resolved_at: row.get(9)?,
        lat: row.get(10)?,
        lng: row.get(11)?,
        accuracy_meters: row.get(12)?,
        created_by: row.get(13)?,
    })
}

fn event_from_row(row: &Row<'_>) -> rusqlite::Result<FleetEvent> {
    let payload: String = row.get(2)?;
    let payload: Value = serde_json::from_str(&payload).unwrap_or(Value::Null);
    Ok(FleetEvent {
        id: row.get(0)?,
        kind: row.get(1)?,
        payload,
        created_at: row.get(3)?,
    })
}

fn invite_status(
    revoked_at: Option<i64>,
    consumed_at: Option<i64>,
    expires_at: i64,
    now_ms: i64,
) -> &'static str {
    if revoked_at.is_some() {
        "revoked"
    } else if consumed_at.is_some() {
        "consumed"
    } else if expires_at <= now_ms {
        "expired"
    } else {
        "active"
    }
}

fn invite_summary_from_row(row: &Row<'_>, now_ms: i64) -> rusqlite::Result<InviteSummary> {
    let id: String = row.get(0)?;
    let created_at: i64 = row.get(1)?;
    let expires_at: i64 = row.get(2)?;
    let consumed_at: Option<i64> = row.get(3)?;
    let consumed_by_member_id: Option<String> = row.get(4)?;
    let revoked_at: Option<i64> = row.get(5)?;
    let created_by: String = row.get(6)?;
    let note: Option<String> = row.get(7)?;
    let status = invite_status(revoked_at, consumed_at, expires_at, now_ms);
    Ok(InviteSummary {
        id,
        status: status.into(),
        created_at,
        expires_at,
        consumed_at,
        consumed_by_member_id,
        revoked_at,
        created_by,
        note,
    })
}

fn query_member(conn: &Connection, id: &str) -> StoreResult<Option<MemberSummary>> {
    let member: Option<MemberSummary> = conn
        .query_row(
            "SELECT id, pairwise_sub, status, verification_epoch, joined_at, revoked_at
             FROM members WHERE id = ?1",
            params![id],
            member_summary_from_row,
        )
        .optional()?;
    match member {
        Some(mut member) => {
            member.profile = query_member_profile(conn, &member.id)?;
            Ok(Some(member))
        }
        None => Ok(None),
    }
}

fn query_shift(conn: &Connection, id: &str) -> StoreResult<Option<Shift>> {
    Ok(conn
        .query_row(
            "SELECT id, member_id, device_id, status, started_at, ended_at,
                    last_heartbeat_at, last_accepted_seq
             FROM shifts WHERE id = ?1",
            params![id],
            shift_from_row,
        )
        .optional()?)
}

fn query_active_shift(conn: &Connection, member_id: &str) -> StoreResult<Option<Shift>> {
    Ok(conn
        .query_row(
            "SELECT id, member_id, device_id, status, started_at, ended_at,
                    last_heartbeat_at, last_accepted_seq
             FROM shifts WHERE member_id = ?1 AND status = 'active' LIMIT 1",
            params![member_id],
            shift_from_row,
        )
        .optional()?)
}

fn query_latest_location(
    conn: &Connection,
    member_id: &str,
) -> StoreResult<Option<LatestLocation>> {
    Ok(conn
        .query_row(
            "SELECT member_id, shift_id, seq, observed_at, received_at, lat, lng, accuracy_m
             FROM location_latest WHERE member_id = ?1",
            params![member_id],
            latest_location_from_row,
        )
        .optional()?)
}

fn query_incident(conn: &Connection, id: &str) -> StoreResult<Option<Incident>> {
    Ok(conn
        .query_row(
            "SELECT id, member_id, shift_id, severity, category, description, status,
                    created_at, updated_at, resolved_at, lat, lng, accuracy_m, created_by
             FROM incidents WHERE id = ?1",
            params![id],
            incident_from_row,
        )
        .optional()?)
}

fn insert_audit(
    conn: &Connection,
    actor_id: &str,
    action: &str,
    target_id: Option<&str>,
    reason: Option<&str>,
    now_ms: i64,
) -> StoreResult<i64> {
    conn.execute(
        "INSERT INTO audit_events(actor_id, action, target_id, reason, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![actor_id, action, target_id, reason, now_ms],
    )?;
    let id = conn.last_insert_rowid();
    // Audit rows are part of the agency report mirrored to LUMON. They never
    // carry tokens, invite secrets, GPS coordinates or incident descriptions.
    insert_outbox(
        conn,
        "audit",
        &json!({
            "auditId": id,
            "actorId": actor_id,
            "action": action,
            "targetId": target_id,
            "reason": reason,
            "createdAt": now_ms,
        }),
        now_ms,
    )?;
    Ok(id)
}

fn insert_event(
    conn: &Connection,
    kind: &str,
    payload: &Value,
    now_ms: i64,
) -> StoreResult<FleetEvent> {
    let payload_text = serde_json::to_string(payload)
        .map_err(|_| StoreError::Storage("event payload encoding failed".into()))?;
    conn.execute(
        "INSERT INTO events(type, payload, created_at) VALUES (?1, ?2, ?3)",
        params![kind, payload_text, now_ms],
    )?;
    let id = conn.last_insert_rowid();
    Ok(FleetEvent {
        id,
        kind: kind.to_string(),
        payload: payload.clone(),
        created_at: now_ms,
    })
}

fn insert_outbox(conn: &Connection, kind: &str, payload: &Value, now_ms: i64) -> StoreResult<()> {
    let payload_text = serde_json::to_string(payload)
        .map_err(|_| StoreError::Storage("outbox payload encoding failed".into()))?;
    conn.execute(
        "INSERT INTO outbox(type, payload, attempts, next_attempt_at, created_at)
         VALUES (?1, ?2, 0, ?3, ?3)",
        params![kind, payload_text, now_ms],
    )?;
    let id = conn.last_insert_rowid();
    if id > MAX_OUTBOX_ROWS {
        // Keep the queue bounded even when Core is unavailable. Oldest rows
        // are dropped first; stable ids of retained rows never change.
        conn.execute(
            "DELETE FROM outbox WHERE id <= ?1",
            params![id - MAX_OUTBOX_ROWS],
        )?;
    }
    Ok(())
}

/// Load every courier summary in a constant number of queries instead of
/// issuing profile/devices/shift/location/session queries per member.
fn load_courier_summaries(
    conn: &Connection,
    now_ms: i64,
) -> StoreResult<Vec<CourierSummary>> {
    let members: Vec<MemberSummary> = {
        let mut stmt = conn.prepare(
            "SELECT m.id, m.pairwise_sub, m.status, m.verification_epoch, m.joined_at, m.revoked_at,
                    p.member_id, p.display_name, p.cedula, p.email, p.phone, p.vehicle_name,
                    p.vehicle_plate, p.service_area, p.shared_at, p.deliveries_total,
                    p.deliveries_last_30_days, p.rating_average, p.rating_count
             FROM members m
             LEFT JOIN member_profiles p ON p.member_id = m.id
             ORDER BY m.joined_at DESC, m.id DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let has_profile: Option<String> = row.get(6)?;
            let profile = if has_profile.is_some() {
                let metrics = SharedMetrics {
                    deliveries_total: row.get(15)?,
                    deliveries_last_30_days: row.get(16)?,
                    rating_average: row.get(17)?,
                    rating_count: row.get(18)?,
                };
                Some(MemberProfile {
                    display_name: row.get(7)?,
                    cedula: row.get(8)?,
                    email: row.get(9)?,
                    phone: row.get(10)?,
                    vehicle_name: row.get(11)?,
                    vehicle_plate: row.get(12)?,
                    service_area: row.get(13)?,
                    shared_at: row.get(14)?,
                    metrics: (!metrics.is_empty()).then_some(metrics),
                })
            } else {
                None
            };
            Ok(MemberSummary {
                id: row.get(0)?,
                pairwise_sub: row.get(1)?,
                status: row.get(2)?,
                verification_epoch: row.get::<_, i64>(3)?.max(0) as u64,
                joined_at: row.get(4)?,
                revoked_at: row.get(5)?,
                profile,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };

    let mut devices_by_member: HashMap<String, Vec<DeviceSummary>> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, member_id, key_thumbprint, epoch, created_at, revoked_at
             FROM devices
             ORDER BY member_id ASC, epoch DESC, created_at DESC",
        )?;
        let rows = stmt.query_map([], device_summary_from_row)?;
        for row in rows {
            let device = row?;
            devices_by_member
                .entry(device.member_id.clone())
                .or_default()
                .push(device);
        }
    }

    let mut active_shifts: HashMap<String, Shift> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, member_id, device_id, status, started_at, ended_at,
                    last_heartbeat_at, last_accepted_seq
             FROM shifts WHERE status = 'active'",
        )?;
        let rows = stmt.query_map([], shift_from_row)?;
        for row in rows {
            let shift = row?;
            active_shifts
                .entry(shift.member_id.clone())
                .or_insert(shift);
        }
    }

    let mut latest_locations: HashMap<String, LatestLocation> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT member_id, shift_id, seq, observed_at, received_at, lat, lng, accuracy_m
             FROM location_latest",
        )?;
        let rows = stmt.query_map([], latest_location_from_row)?;
        for row in rows {
            let location = row?;
            latest_locations.insert(location.member_id.clone(), location);
        }
    }

    let mut active_sessions: HashMap<String, i64> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT member_id, COUNT(*) FROM sessions
             WHERE revoked_at IS NULL AND expires_at > ?1
             GROUP BY member_id",
        )?;
        let rows = stmt.query_map(params![now_ms], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (member_id, count) = row?;
            active_sessions.insert(member_id, count);
        }
    }

    let mut out = Vec::with_capacity(members.len());
    for member in members {
        let devices = devices_by_member.remove(&member.id).unwrap_or_default();
        let active_shift = active_shifts.remove(&member.id);
        let latest_location = latest_locations.remove(&member.id);
        let active_session_count = active_sessions.remove(&member.id).unwrap_or(0);
        out.push(CourierSummary {
            member,
            devices,
            active_shift,
            latest_location,
            active_session_count,
        });
    }
    Ok(out)
}

fn courier_summary_conn(
    conn: &Connection,
    member: MemberSummary,
    now_ms: i64,
) -> StoreResult<CourierSummary> {
    let devices = {
        let mut stmt = conn.prepare(
            "SELECT id, member_id, key_thumbprint, epoch, created_at, revoked_at
             FROM devices WHERE member_id = ?1 ORDER BY epoch DESC, created_at DESC",
        )?;
        let rows = stmt.query_map(params![member.id], device_summary_from_row)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    let active_shift = query_active_shift(conn, &member.id)?;
    let latest_location = query_latest_location(conn, &member.id)?;
    let active_session_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sessions
         WHERE member_id = ?1 AND revoked_at IS NULL AND expires_at > ?2",
        params![member.id, now_ms],
        |r| r.get(0),
    )?;
    Ok(CourierSummary {
        member,
        devices,
        active_shift,
        latest_location,
        active_session_count,
    })
}

// ---------------------------------------------------------------------------
// Incident helpers, validation and metrics
// ---------------------------------------------------------------------------

fn validate_incident_fields(
    severity: &str,
    category: &str,
    description: &str,
    lat: Option<f64>,
    lng: Option<f64>,
    accuracy: Option<f64>,
) -> Result<(), String> {
    if !is_valid_severity(severity) {
        return Err("severity must be low, medium, high or critical".into());
    }
    if category.trim().is_empty() || category.len() > MAX_CATEGORY_LEN {
        return Err("category must be 1..=64 characters".into());
    }
    if description.trim().is_empty() || description.len() > MAX_DESCRIPTION_LEN {
        return Err("description must be 1..=2000 characters".into());
    }
    match (lat, lng) {
        (None, None) => {
            if accuracy.is_some() {
                return Err("accuracyMeters requires lat and lng".into());
            }
        }
        (Some(lat), Some(lng)) => {
            if !lat.is_finite() || !(-90.0..=90.0).contains(&lat) {
                return Err("lat must be within [-90, 90]".into());
            }
            if !lng.is_finite() || !(-180.0..=180.0).contains(&lng) {
                return Err("lng must be within [-180, 180]".into());
            }
            if let Some(acc) = accuracy {
                if !acc.is_finite() || acc <= 0.0 || acc > fleet_protocol::MAX_ACCURACY_METERS {
                    return Err("accuracyMeters must be in (0, 200]".into());
                }
            }
        }
        _ => return Err("lat and lng must be supplied together".into()),
    }
    Ok(())
}

fn incident_transition_allowed(from: &str, to: &str) -> bool {
    if from == to {
        return true;
    }
    match from {
        "open" => matches!(
            to,
            "acknowledged" | "in_progress" | "resolved" | "dismissed"
        ),
        "acknowledged" => matches!(to, "in_progress" | "resolved" | "dismissed"),
        "in_progress" => matches!(to, "resolved" | "dismissed"),
        "resolved" | "dismissed" => matches!(to, "open"),
        _ => false,
    }
}

/// Internal incident insert. `member_id` is chosen by the caller after
/// authorization/relationship checks.
fn create_incident_tx(
    tx: &rusqlite::Transaction<'_>,
    actor_id: &str,
    created_by: &str,
    member_id: Option<String>,
    input: IncidentCreateRequest,
    now_ms: i64,
) -> StoreResult<IncidentOutcome> {
    let id = generate_uuid_v4();
    let incident = Incident {
        id: id.clone(),
        member_id: member_id.clone(),
        shift_id: input.shift_id.clone(),
        severity: input.severity.clone(),
        category: input.category.clone(),
        description: input.description.clone(),
        status: "open".into(),
        created_at: now_ms,
        updated_at: now_ms,
        resolved_at: None,
        lat: input.lat,
        lng: input.lng,
        accuracy_meters: input.accuracy_meters,
        created_by: created_by.to_string(),
    };
    tx.execute(
        "INSERT INTO incidents(id, member_id, shift_id, severity, category, description, status,
                               created_at, updated_at, resolved_at, lat, lng, accuracy_m, created_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, ?10, ?11, ?12, ?13)",
        params![
            incident.id,
            incident.member_id,
            incident.shift_id,
            incident.severity,
            incident.category,
            incident.description,
            incident.status,
            incident.created_at,
            incident.updated_at,
            incident.lat,
            incident.lng,
            incident.accuracy_meters,
            incident.created_by
        ],
    )?;
    let audit_reason = format!("{}:{}", incident.severity, incident.category);
    insert_audit(
        tx,
        actor_id,
        "incident.created",
        Some(&id),
        Some(&audit_reason),
        now_ms,
    )?;
    insert_outbox(
        tx,
        "incident.created",
        &json!({
            "incidentId": id,
            "memberId": incident.member_id,
            "shiftId": incident.shift_id,
            "severity": incident.severity,
            "category": incident.category,
            "description": incident.description,
            "status": incident.status,
            "createdAt": incident.created_at,
            "updatedAt": incident.updated_at,
            "lat": incident.lat,
            "lng": incident.lng,
            "accuracyMeters": incident.accuracy_meters,
        }),
        now_ms,
    )?;
    let event = insert_event(
        tx,
        "incident.created",
        &json!({
            "incident": incident,
            "incidentId": id,
            "memberId": incident.member_id,
        }),
        now_ms,
    )?;
    Ok(IncidentOutcome {
        incident,
        events: vec![event],
    })
}

fn percentile(sorted: &[i64], p: f64) -> Option<i64> {
    if sorted.is_empty() {
        return None;
    }
    let rank = ((p * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    Some(sorted[rank - 1])
}

fn metrics_conn(conn: &Connection, now_ms: i64) -> StoreResult<Metrics> {
    let couriers_total: i64 = conn.query_row("SELECT COUNT(*) FROM members", [], |r| r.get(0))?;
    let couriers_active: i64 = conn.query_row(
        "SELECT COUNT(*) FROM members WHERE status = 'active'",
        [],
        |r| r.get(0),
    )?;
    let couriers_revoked = couriers_total - couriers_active;

    let (invites_total, invites_pending, invites_consumed, invites_revoked, invites_expired): (
        i64,
        i64,
        i64,
        i64,
        i64,
    ) = conn.query_row(
        "SELECT COUNT(*),
                COALESCE(SUM(CASE WHEN revoked_at IS NULL AND consumed_at IS NULL AND expires_at > ?1 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN revoked_at IS NULL AND consumed_at IS NOT NULL THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN revoked_at IS NOT NULL THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN revoked_at IS NULL AND consumed_at IS NULL AND expires_at <= ?1 THEN 1 ELSE 0 END), 0)
         FROM invites",
        params![now_ms],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )?;

    let shifts_started: i64 = conn.query_row("SELECT COUNT(*) FROM shifts", [], |r| r.get(0))?;
    let shifts_ended: i64 = conn.query_row(
        "SELECT COUNT(*) FROM shifts WHERE status = 'ended'",
        [],
        |r| r.get(0),
    )?;
    let active_shifts = shifts_started - shifts_ended;
    let mut active_ms: i64 = conn.query_row(
        "SELECT COALESCE(SUM(ended_at - started_at), 0) FROM shifts WHERE status = 'ended' AND ended_at IS NOT NULL",
        [],
        |r| r.get(0),
    )?;
    let active_current: i64 = conn.query_row(
        "SELECT COALESCE(SUM(?1 - started_at), 0) FROM shifts WHERE status = 'active'",
        params![now_ms],
        |r| r.get(0),
    )?;
    active_ms += active_current.max(0);
    let mut durations: Vec<i64> = {
        let mut stmt = conn.prepare(
            "SELECT (ended_at - started_at) FROM shifts WHERE status = 'ended' AND ended_at IS NOT NULL ORDER BY 1 ASC",
        )?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    durations.sort_unstable();
    let shift_duration_p50_ms = percentile(&durations, 0.50);
    let shift_duration_p95_ms = percentile(&durations, 0.95);

    let locations_current: i64 = conn.query_row(
        "SELECT COUNT(*) FROM location_latest l
         JOIN shifts s ON s.id = l.shift_id AND s.member_id = l.member_id AND s.status = 'active'",
        [],
        |r| r.get(0),
    )?;
    let location_events_accepted: i64 = conn.query_row(
        "SELECT COUNT(*) FROM idempotency WHERE operation = 'location.event'",
        [],
        |r| r.get(0),
    )?;

    let incidents_total: i64 =
        conn.query_row("SELECT COUNT(*) FROM incidents", [], |r| r.get(0))?;
    let incidents_open: i64 = conn.query_row(
        "SELECT COUNT(*) FROM incidents WHERE status NOT IN ('resolved', 'dismissed')",
        [],
        |r| r.get(0),
    )?;
    let mut incidents_by_severity = BTreeMap::new();
    {
        let mut stmt =
            conn.prepare("SELECT severity, COUNT(*) FROM incidents GROUP BY severity")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (k, v) = row?;
            incidents_by_severity.insert(k, v);
        }
    }
    let mut incidents_by_status = BTreeMap::new();
    {
        let mut stmt = conn.prepare("SELECT status, COUNT(*) FROM incidents GROUP BY status")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (k, v) = row?;
            incidents_by_status.insert(k, v);
        }
    }

    let outbox_pending: i64 = conn.query_row("SELECT COUNT(*) FROM outbox", [], |r| r.get(0))?;
    let events_total: i64 = conn.query_row("SELECT COUNT(*) FROM events", [], |r| r.get(0))?;
    let (revocation_cursor, last_verified_at): (String, Option<i64>) = conn
        .query_row(
            "SELECT cursor, last_verified_at FROM revocation_state WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or_else(|| ("".into(), None));
    let revocation_age_seconds = last_verified_at.map(|t| ((now_ms - t).max(0)) / 1000);

    Ok(Metrics {
        couriers_total,
        couriers_active,
        couriers_revoked,
        invites_total,
        invites_pending,
        invites_consumed,
        invites_revoked,
        invites_expired,
        active_shifts,
        shifts_started,
        shifts_ended,
        active_minutes: active_ms.max(0) / 60_000,
        shift_duration_p50_ms,
        shift_duration_p95_ms,
        locations_current,
        location_events_accepted,
        incidents_total,
        incidents_open,
        incidents_by_severity,
        incidents_by_status,
        outbox_pending,
        events_total,
        revocation_cursor,
        revocation_age_seconds,
        generated_at: now_ms,
    })
}

// ---------------------------------------------------------------------------
// Location validation and hashing
// ---------------------------------------------------------------------------

fn validate_location_event(
    event: &LocationEvent,
    now_ms: i64,
) -> Result<(), (&'static str, &'static str)> {
    if event.event_id.trim().is_empty() || event.event_id.len() > 128 {
        return Err(("invalid_event_id", "eventId must be 1..=128 characters"));
    }
    if event.seq > i64::MAX as u64 {
        return Err(("invalid_seq", "seq is out of range"));
    }
    if event.observed_at <= 0 {
        return Err((
            "invalid_observed_at",
            "observedAt must be a positive epoch millisecond",
        ));
    }
    if event.observed_at > now_ms.saturating_add(fleet_protocol::MAX_OBSERVED_FUTURE_MS) {
        return Err((
            "observed_in_future",
            "observedAt is more than 60 seconds in the future",
        ));
    }
    if event.observed_at < now_ms.saturating_sub(fleet_protocol::MAX_OBSERVED_AGE_MS) {
        return Err((
            "observed_too_old",
            "observedAt is older than 10 minutes",
        ));
    }
    if !event.lat.is_finite() || !(-90.0..=90.0).contains(&event.lat) {
        return Err(("invalid_latitude", "lat must be within [-90, 90]"));
    }
    if !event.lng.is_finite() || !(-180.0..=180.0).contains(&event.lng) {
        return Err(("invalid_longitude", "lng must be within [-180, 180]"));
    }
    if !event.accuracy_meters.is_finite()
        || event.accuracy_meters <= 0.0
        || event.accuracy_meters > fleet_protocol::MAX_ACCURACY_METERS
    {
        return Err(("invalid_accuracy", "accuracyMeters must be in (0, 200]"));
    }
    Ok(())
}

fn location_event_hash(shift_id: &str, event: &LocationEvent) -> String {
    let canonical = json!({
        "shiftId": shift_id,
        "seq": event.seq,
        "observedAt": event.observed_at,
        "lat": event.lat,
        "lng": event.lng,
        "accuracyMeters": event.accuracy_meters,
    });
    sha256_hex(canonical.to_string().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outbox_queue_stays_bounded_when_core_is_unavailable() {
        let store = Store::open_in_memory().unwrap();
        store
            .with_write(|conn| {
                let secure_delete: i64 =
                    conn.query_row("PRAGMA secure_delete", [], |r| r.get(0))?;
                assert_eq!(secure_delete, 1);
                let total = MAX_OUTBOX_ROWS + 7;
                for i in 0..total {
                    insert_outbox(conn, "test.event", &json!({ "i": i }), i)?;
                }
                let count: i64 =
                    conn.query_row("SELECT COUNT(*) FROM outbox", [], |r| r.get(0))?;
                assert_eq!(count, MAX_OUTBOX_ROWS);
                let min_id: i64 =
                    conn.query_row("SELECT MIN(id) FROM outbox", [], |r| r.get(0))?;
                assert_eq!(min_id, 8);
                let max_id: i64 =
                    conn.query_row("SELECT MAX(id) FROM outbox", [], |r| r.get(0))?;
                assert_eq!(max_id, total);
                Ok(())
            })
            .unwrap();
    }
}
