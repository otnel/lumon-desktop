#![forbid(unsafe_code)]
//! `fleet-node` service entry point. Configuration comes from `FLEET_*`
//! environment variables; see `fleet/README.md`.

use fleet_node::Config;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    if std::env::args().nth(1).as_deref() == Some("decrypt-db") {
        if let Err(err) = fleet_node::db_tools::decrypt_from_env() {
            eprintln!("fleet-node decrypt-db failed: {err}");
            std::process::exit(1);
        }
        return;
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("fleet_node=info,tower_http=info")),
        )
        .with_target(true)
        .with_ansi(false)
        .init();

    let config = match Config::from_env() {
        Ok(config) => config,
        Err(err) => {
            eprintln!("fleet-node configuration error: {err}");
            std::process::exit(2);
        }
    };
    if let Err(err) = fleet_node::run(config).await {
        eprintln!("fleet-node failed: {err}");
        std::process::exit(1);
    }
}
