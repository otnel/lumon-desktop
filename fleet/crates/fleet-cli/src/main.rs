#![forbid(unsafe_code)]
//! `fleet` command line: run a node or call the admin HTTP API.
//!
//! Admin calls read `FLEET_ADMIN_TOKEN` from the environment and never accept
//! the token as a command line argument. `FLEET_ADMIN_URL` (or `--url`)
//! overrides the default `http://127.0.0.1:8788`.

use serde_json::{json, Value};
use std::env;
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "Usage: fleet [--url URL] <command>\n\
\n\
Commands:\n\
  serve                                  Run the Fleet Node using FLEET_* env vars\n\
  key generate --out PATH                Generate a random 64-hex SQLCipher key file (0600)\n\
  backup --db PATH --out PATH [--key-file FILE | --key HEX]\n\
                                         WAL-safe backup (keeps encryption if source is encrypted)\n\
  decrypt --db PATH (--key-file FILE | --key HEX)\n\
                                         Decrypt an encrypted database in place\n\
  capabilities                           Show public node capabilities\n\
  invite create [--note TEXT] [--ttl SECONDS]\n\
  invite list\n\
  invite revoke <id> [--reason TEXT]\n\
  couriers                               List linked couriers\n\
  courier revoke <id> [--reason TEXT]\n\
  courier delete <id> [--reason TEXT]\n\
  metrics                                Show operational aggregates\n\
  incidents list [--status STATUS]\n\
  incidents create --severity S --category C --description TEXT [--member ID] [--shift ID] [--lat N --lng N --accuracy N]\n\
  incidents patch <id> [--status S] [--severity S] [--category C] [--description TEXT] [--reason TEXT]\n\
  audit [--after ID] [--limit N]\n\
  events [--cursor ID] [--limit N] [--types a,b]\n\
  retention apply\n";

#[allow(deprecated)]
fn ensure_crypto() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

fn main() -> ExitCode {
    ensure_crypto();
    let mut args: Vec<String> = env::args().skip(1).collect();
    let mut url = env::var("FLEET_ADMIN_URL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "http://127.0.0.1:8788".to_string());
    if let Some(pos) = args.iter().position(|a| a == "--url") {
        if pos + 1 >= args.len() {
            eprintln!("--url requires a value");
            return ExitCode::from(2);
        }
        url = args.remove(pos + 1);
        args.remove(pos);
    }
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" || args[0] == "help" {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if args[0] == "serve" {
        if args.len() > 1 {
            eprintln!("serve takes no arguments; configure it with FLEET_* environment variables");
            return ExitCode::from(2);
        }
        return serve();
    }
    if matches!(args[0].as_str(), "key" | "backup" | "decrypt") {
        return run_db_command(&args);
    }

    let token = env::var("FLEET_ADMIN_TOKEN")
        .ok()
        .filter(|v| !v.trim().is_empty());
    match run_admin_command(&url, token.as_deref(), &args) {
        Ok(value) => {
            match serde_json::to_string_pretty(&value) {
                Ok(text) => println!("{text}"),
                Err(err) => {
                    eprintln!("could not encode response: {err}");
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn take_db_key(args: &mut Vec<String>) -> Result<Option<fleet_node::DbKey>, String> {
    let key_file = take_flag(args, "--key-file")?;
    let inline = take_flag(args, "--key")?;
    if key_file.is_some() && inline.is_some() {
        return Err("use either --key-file or --key, not both".to_string());
    }
    if let Some(path) = key_file {
        return fleet_node::db_tools::load_key_file(std::path::Path::new(&path))
            .map(Some)
            .map_err(|err| err.to_string());
    }
    if let Some(hex) = inline {
        return fleet_node::db_tools::parse_key_hex(&hex)
            .map(Some)
            .map_err(|err| err.to_string());
    }
    Ok(None)
}

fn run_db_command(args: &[String]) -> ExitCode {
    let mut args: Vec<String> = args.to_vec();
    let command = args.remove(0);
    let result = (|| -> Result<(), String> {
        match command.as_str() {
            "key" => {
                if args.first().map(String::as_str) != Some("generate") {
                    return Err("key requires generate --out PATH".to_string());
                }
                args.remove(0);
                let out = take_required(&mut args, "--out")?;
                if !args.is_empty() {
                    return Err("unexpected arguments for key generate".to_string());
                }
                fleet_node::db_key::generate_key_file(std::path::Path::new(&out))
                    .map_err(|err| err.to_string())?;
                println!("key written to {out}");
                Ok(())
            }
            "backup" => {
                let db = take_required(&mut args, "--db")?;
                let out = take_required(&mut args, "--out")?;
                let key = take_db_key(&mut args)?;
                if !args.is_empty() {
                    return Err("unexpected arguments for backup".to_string());
                }
                fleet_node::db_tools::backup_database(
                    std::path::Path::new(&db),
                    std::path::Path::new(&out),
                    key.as_ref(),
                )
                .map_err(|err| err.to_string())?;
                println!("backup written to {out}");
                Ok(())
            }
            "decrypt" => {
                let db = take_required(&mut args, "--db")?;
                let key = take_db_key(&mut args)?
                    .ok_or_else(|| "decrypt requires --key-file or --key".to_string())?;
                if !args.is_empty() {
                    return Err("unexpected arguments for decrypt".to_string());
                }
                fleet_node::db_tools::decrypt_database(std::path::Path::new(&db), &key)
                    .map_err(|err| err.to_string())?;
                println!("database decrypted at {db}");
                Ok(())
            }
            _ => Err(format!("unknown database command `{command}`")),
        }
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn serve() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new("fleet_node=info,tower_http=info")
            }),
        )
        .with_target(true)
        .with_ansi(false)
        .init();
    let config = match fleet_node::Config::from_env() {
        Ok(config) => config,
        Err(err) => {
            eprintln!("fleet configuration error: {err}");
            return ExitCode::from(2);
        }
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("could not start async runtime: {err}");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(fleet_node::run(config)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("fleet node failed: {err}");
            ExitCode::FAILURE
        }
    }
}

fn take_flag(args: &mut Vec<String>, name: &str) -> Result<Option<String>, String> {
    if let Some(pos) = args.iter().position(|a| a == name) {
        if pos + 1 >= args.len() {
            return Err(format!("{name} requires a value"));
        }
        let value = args.remove(pos + 1);
        args.remove(pos);
        Ok(Some(value))
    } else {
        Ok(None)
    }
}

fn take_required(args: &mut Vec<String>, name: &str) -> Result<String, String> {
    take_flag(args, name)?.ok_or_else(|| format!("{name} is required"))
}

struct AdminClient {
    base: String,
    token: Option<String>,
    client: reqwest::blocking::Client,
}

impl AdminClient {
    fn new(base: &str, token: Option<&str>) -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| "could not create HTTP client".to_string())?;
        Ok(Self {
            base: base.trim_end_matches('/').to_string(),
            token: token.map(ToOwned::to_owned),
            client,
        })
    }

    fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        requires_admin: bool,
        body: Option<&Value>,
    ) -> Result<Value, String> {
        let mut request = self
            .client
            .request(method, format!("{}{}", self.base, path));
        if requires_admin {
            let token = self
                .token
                .as_deref()
                .ok_or_else(|| "FLEET_ADMIN_TOKEN is required for this command".to_string())?;
            request = request.bearer_auth(token);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request
            .send()
            .map_err(|_| format!("request to {} failed (is the node running?)", self.base))?;
        let status = response.status();
        let text = response.text().unwrap_or_default();
        let parsed: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "body": text }));
        if !status.is_success() {
            return Err(format!(
                "HTTP {}\n{}",
                status.as_u16(),
                serde_json::to_string_pretty(&parsed).unwrap_or_else(|_| text.clone())
            ));
        }
        Ok(parsed)
    }
}

fn run_admin_command(base: &str, token: Option<&str>, args: &[String]) -> Result<Value, String> {
    let client = AdminClient::new(base, token)?;
    let mut args: Vec<String> = args.to_vec();
    let command = args.remove(0);
    match command.as_str() {
        "capabilities" => client.call(reqwest::Method::GET, "/fleet/v1/capabilities", false, None),
        "invite" => {
            if args.is_empty() {
                return Err("invite requires create, list or revoke".into());
            }
            let action = args.remove(0);
            match action.as_str() {
                "create" => {
                    let note = take_flag(&mut args, "--note")?;
                    let ttl = take_flag(&mut args, "--ttl")?;
                    if !args.is_empty() {
                        return Err("unexpected arguments for invite create".into());
                    }
                    let mut body = serde_json::Map::new();
                    if let Some(note) = note {
                        body.insert("note".into(), json!(note));
                    }
                    if let Some(ttl) = ttl {
                        let parsed: u32 = ttl.parse().map_err(|_| {
                            "--ttl must be an integer between 1 and 600".to_string()
                        })?;
                        body.insert("ttlSeconds".into(), json!(parsed));
                    }
                    client.call(
                        reqwest::Method::POST,
                        "/fleet/v1/admin/invites",
                        true,
                        Some(&Value::Object(body)),
                    )
                }
                "list" => {
                    if !args.is_empty() {
                        return Err("unexpected arguments for invite list".into());
                    }
                    client.call(reqwest::Method::GET, "/fleet/v1/admin/invites", true, None)
                }
                "revoke" => {
                    if args.is_empty() {
                        return Err("invite revoke requires an invite id".into());
                    }
                    let id = args.remove(0);
                    let reason = take_flag(&mut args, "--reason")?;
                    if !args.is_empty() {
                        return Err("unexpected arguments for invite revoke".into());
                    }
                    let body = match reason {
                        Some(reason) => json!({ "reason": reason }),
                        None => json!({}),
                    };
                    client.call(
                        reqwest::Method::POST,
                        &format!("/fleet/v1/admin/invites/{}/revoke", encode_path(&id)),
                        true,
                        Some(&body),
                    )
                }
                _ => Err(format!("unknown invite action `{action}`")),
            }
        }
        "couriers" => {
            if !args.is_empty() {
                return Err("couriers takes no arguments".into());
            }
            client.call(reqwest::Method::GET, "/fleet/v1/admin/couriers", true, None)
        }
        "courier" => {
            if args.is_empty() || !matches!(args[0].as_str(), "revoke" | "delete") {
                return Err("courier requires revoke <id> or delete <id>".into());
            }
            let action = args.remove(0);
            if args.is_empty() {
                return Err(format!("courier {action} requires a courier id"));
            }
            let id = args.remove(0);
            let reason = take_flag(&mut args, "--reason")?;
            if !args.is_empty() {
                return Err(format!("unexpected arguments for courier {action}"));
            }
            let body = match reason {
                Some(reason) => json!({ "reason": reason }),
                None => json!({}),
            };
            client.call(
                reqwest::Method::POST,
                &format!("/fleet/v1/admin/couriers/{}/{}", encode_path(&id), action),
                true,
                Some(&body),
            )
        }
        "metrics" => {
            if !args.is_empty() {
                return Err("metrics takes no arguments".into());
            }
            client.call(reqwest::Method::GET, "/fleet/v1/admin/metrics", true, None)
        }
        "incidents" => {
            if args.is_empty() {
                return Err("incidents requires list, create or patch".into());
            }
            let action = args.remove(0);
            match action.as_str() {
                "list" => {
                    let status = take_flag(&mut args, "--status")?;
                    if !args.is_empty() {
                        return Err("unexpected arguments for incidents list".into());
                    }
                    let path = match status {
                        Some(status) => {
                            format!("/fleet/v1/admin/incidents?status={}", encode_query(&status))
                        }
                        None => "/fleet/v1/admin/incidents".to_string(),
                    };
                    client.call(reqwest::Method::GET, &path, true, None)
                }
                "create" => {
                    let severity = take_required(&mut args, "--severity")?;
                    let category = take_required(&mut args, "--category")?;
                    let description = take_required(&mut args, "--description")?;
                    let member = take_flag(&mut args, "--member")?;
                    let shift = take_flag(&mut args, "--shift")?;
                    let lat = take_flag(&mut args, "--lat")?.map(parse_f64).transpose()?;
                    let lng = take_flag(&mut args, "--lng")?.map(parse_f64).transpose()?;
                    let accuracy = take_flag(&mut args, "--accuracy")?
                        .map(parse_f64)
                        .transpose()?;
                    if !args.is_empty() {
                        return Err("unexpected arguments for incidents create".into());
                    }
                    let mut body = json!({
                        "severity": severity,
                        "category": category,
                        "description": description,
                    });
                    if let Some(member) = member {
                        body["memberId"] = json!(member);
                    }
                    if let Some(shift) = shift {
                        body["shiftId"] = json!(shift);
                    }
                    if let Some(lat) = lat {
                        body["lat"] = json!(lat);
                    }
                    if let Some(lng) = lng {
                        body["lng"] = json!(lng);
                    }
                    if let Some(accuracy) = accuracy {
                        body["accuracyMeters"] = json!(accuracy);
                    }
                    client.call(
                        reqwest::Method::POST,
                        "/fleet/v1/admin/incidents",
                        true,
                        Some(&body),
                    )
                }
                "patch" => {
                    if args.is_empty() {
                        return Err("incidents patch requires an incident id".into());
                    }
                    let id = args.remove(0);
                    let mut body = serde_json::Map::new();
                    for (flag, key) in [
                        ("--status", "status"),
                        ("--severity", "severity"),
                        ("--category", "category"),
                        ("--description", "description"),
                        ("--reason", "reason"),
                    ] {
                        if let Some(value) = take_flag(&mut args, flag)? {
                            body.insert(key.into(), json!(value));
                        }
                    }
                    if !args.is_empty() {
                        return Err("unexpected arguments for incidents patch".into());
                    }
                    client.call(
                        reqwest::Method::PATCH,
                        &format!("/fleet/v1/admin/incidents/{}", encode_path(&id)),
                        true,
                        Some(&Value::Object(body)),
                    )
                }
                _ => Err(format!("unknown incidents action `{action}`")),
            }
        }
        "audit" => {
            let after = take_flag(&mut args, "--after")?;
            let limit = take_flag(&mut args, "--limit")?;
            if !args.is_empty() {
                return Err("unexpected arguments for audit".into());
            }
            let mut query = Vec::new();
            if let Some(after) = after {
                query.push(format!("after={}", encode_query(&after)));
            }
            if let Some(limit) = limit {
                query.push(format!("limit={}", encode_query(&limit)));
            }
            let path = if query.is_empty() {
                "/fleet/v1/admin/audit".to_string()
            } else {
                format!("/fleet/v1/admin/audit?{}", query.join("&"))
            };
            client.call(reqwest::Method::GET, &path, true, None)
        }
        "events" => {
            let cursor = take_flag(&mut args, "--cursor")?;
            let limit = take_flag(&mut args, "--limit")?;
            let types = take_flag(&mut args, "--types")?;
            if !args.is_empty() {
                return Err("unexpected arguments for events".into());
            }
            let mut query = Vec::new();
            if let Some(cursor) = cursor {
                query.push(format!("cursor={}", encode_query(&cursor)));
            }
            if let Some(limit) = limit {
                query.push(format!("limit={}", encode_query(&limit)));
            }
            if let Some(types) = types {
                query.push(format!("types={}", encode_query(&types)));
            }
            let path = if query.is_empty() {
                "/fleet/v1/admin/events".to_string()
            } else {
                format!("/fleet/v1/admin/events?{}", query.join("&"))
            };
            client.call(reqwest::Method::GET, &path, true, None)
        }
        "retention" => {
            if args.is_empty() || args[0] != "apply" {
                return Err("retention requires apply".into());
            }
            args.remove(0);
            if !args.is_empty() {
                return Err("unexpected arguments for retention apply".into());
            }
            client.call(
                reqwest::Method::POST,
                "/fleet/v1/admin/retention/apply",
                true,
                Some(&json!({})),
            )
        }
        _ => Err(format!("unknown command `{command}`\n\n{USAGE}")),
    }
}

fn parse_f64(value: String) -> Result<f64, String> {
    value
        .parse::<f64>()
        .map_err(|_| format!("`{value}` is not a number"))
}

fn encode_path(segment: &str) -> String {
    // Percent-encode everything outside RFC 3986 unreserved characters.
    let mut out = String::new();
    for byte in segment.bytes() {
        let c = byte as char;
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
            out.push(c);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn encode_query(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        let c = byte as char;
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
            out.push(c);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
