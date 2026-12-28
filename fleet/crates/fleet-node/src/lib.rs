#![forbid(unsafe_code)]
//! LUMON Fleet Node — self-hosted agency fleet service.
//!
//! The node exposes a public courier API and a Bearer-protected admin API
//! under `/fleet/v1`, stores operational data in local SQLite (WAL, latest-only
//! locations), verifies Core ES256 credentials with DPoP proofs, redeems
//! one-time QR invites and streams admin dashboard updates over WebSocket.

pub mod auth;
pub mod config;
pub mod db_key;
pub mod db_tools;
pub mod error;
pub mod handlers;
pub mod live;
pub mod server;
pub mod state;
pub mod store;

pub use config::{Config, ConfigError, KeySource};
pub use db_key::DbKey;
pub use server::{build_router, run};
pub use state::AppState;
pub use store::Store;
