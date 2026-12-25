//! Cloudflare Worker backend bridge.
//!
//! Talks to the production PymesHub/LUMON Cloudflare Worker (`api.pymeshub.lat`
//! by default, override with `LUMON_API_URL`). Authentication uses the Worker's
//! Better Auth routes plus its Apple/Google/passkey routes; data uses its tRPC
//! endpoint with the same superjson wire envelope as the web and mobile clients.
//!
//! All network work runs on worker threads; the UI thread only drains results in
//! `cloud::poll`. No secrets are embedded or logged. The bearer token is stored
//! only in the local config directory.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Once;
use std::thread;
use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue};
use serde_json::{Value, json};

use crate::Role;
use crate::State;
use crate::auth_validate;

const DEFAULT_API_URL: &str = "https://api.pymeshub.lat";
const CLIENT_KIND: &str = "desktop";
const GOOGLE_RETURN: &str = "pymeshub://auth/google";

#[derive(Clone, Debug, Default)]
pub struct Providers {
    pub apple: bool,
    pub google: bool,
    pub passkey: bool,
    pub passkey_rp: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudStatus {
    Disabled,
    Connecting,
    Online,
    Error(String),
}

pub enum CloudEvent {
    SignedIn {
        token: String,
        email: String,
        role: Role,
        name: Option<String>,
    },
    NeedsVerify {
        email: String,
        notice: String,
    },
    VerifySent {
        notice: String,
    },
    AuthError(String),
    Providers(Providers),
    OpenUrl {
        url: String,
        notice: String,
    },
    SessionExpired,
    Connected {
        email: Option<String>,
        role: Option<Role>,
        name: Option<String>,
    },
    CatalogSummary {
        products: usize,
        businesses: usize,
    },
    MerchantData {
        business: Option<CloudBusinessData>,
        products: Vec<CloudProductData>,
    },
    MerchantOrders(Vec<CloudOrderData>),
    MerchantReviews(Vec<CloudReviewData>),
    RemoteImage {
        key: String,
        bytes: Vec<u8>,
        scaled: bool,
    },
    GeocodeResult {
        lat: f32,
        lng: f32,
        label: String,
    },
    UserGeocodeResult {
        lat: f32,
        lng: f32,
        label: String,
    },
    UserGeocodeError(String),
    DeviceLocationResult {
        lat: f32,
        lng: f32,
    },
    DeviceLocationError(String),
    SavedAddress {
        label: String,
        lat: f32,
        lng: f32,
    },
    Toast(String),
}

pub struct CloudBusinessData {
    pub cloud_id: String,
    pub name: String,
    pub category: String,
    pub address: String,
    pub prep_minutes: u32,
    pub paused: bool,
    pub rating_avg: f32,
    pub rating_count: u32,
    pub lat: f32,
    pub lng: f32,
    pub image_url: String,
    pub hours: Vec<(u8, bool, String, String)>,
    pub categories: Vec<String>,
    pub promotions: Vec<CloudPromoData>,
    pub team: Vec<CloudTeamData>,
    pub image_urls: Vec<String>,
}

pub struct CloudPromoData {
    pub code: String,
    pub kind: String,
    pub value: i64,
    pub min_order: i64,
    pub active: bool,
}

pub struct CloudTeamData {
    pub name: String,
    pub role: String,
    pub active: bool,
}

#[derive(Clone)]
pub struct CloudOrderData {
    pub reference: String,
    pub status: String,
    pub headline: String,
    pub total: i64,
    pub item_count: u32,
    pub fulfilment: String,
    pub payment: String,
}

#[derive(Clone)]
pub struct CloudReviewData {
    pub author: String,
    pub rating: u32,
    pub comment: String,
}

pub struct CloudProductData {
    pub name: String,
    pub description: String,
    pub price: i64,
    pub category: String,
    pub available: bool,
    pub sku: String,
    pub track_stock: bool,
    pub stock: u32,
    pub featured: bool,
    pub image_url: String,
}

pub struct CloudState {
    pub enabled: bool,
    pub base_url: String,
    pub token: Option<String>,
    pub status: CloudStatus,
    pub busy: bool,
    pub providers: Providers,
    pub providers_loaded: bool,
    pub google_attempt: Option<String>,
    pub desktop_attempt: Option<String>,
    pub last_catalog: Option<(usize, usize)>,
    pub merchant_loaded: bool,
    pub merchant_orders: Vec<CloudOrderData>,
    pub merchant_reviews: Vec<CloudReviewData>,
    pub map_tile_key: Option<(i32, i32, i32, i32, u8)>,
    pub requested_tiles: HashSet<String>,
    rx: Receiver<CloudEvent>,
    tx: Sender<CloudEvent>,
}

impl Default for CloudState {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            enabled: false,
            base_url: DEFAULT_API_URL.to_string(),
            token: None,
            status: CloudStatus::Disabled,
            busy: false,
            providers: Providers::default(),
            providers_loaded: false,
            google_attempt: None,
            desktop_attempt: None,
            last_catalog: None,
            merchant_loaded: false,
            merchant_orders: Vec::new(),
            merchant_reviews: Vec::new(),
            map_tile_key: None,
            requested_tiles: HashSet::new(),
            rx,
            tx,
        }
    }
}

/// Public LUMON API base URL (default production, overridable by LUMON_API_URL).
pub(crate) fn api_base_url() -> String {
    if let Ok(url) = std::env::var("LUMON_API_URL") {
        let trimmed = url.trim().trim_end_matches('/');
        if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            return trimmed.to_string();
        }
    }
    DEFAULT_API_URL.to_string()
}

impl CloudState {
    pub fn enable(&mut self) {
        self.enabled = true;
        if let Ok(url) = std::env::var("LUMON_API_URL") {
            let trimmed = url.trim().trim_end_matches('/');
            if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
                self.base_url = trimmed.to_string();
            }
        }
        self.token = read_token();
        self.status = CloudStatus::Connecting;
    }
}

fn token_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(appdata).join("lumon-desktop").join("cloud-token.txt"));
        }
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join("lumon-desktop").join("cloud-token.txt"));
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return Some(
            PathBuf::from(home)
                .join(".config")
                .join("lumon-desktop")
                .join("cloud-token.txt"),
        );
    }
    None
}

fn read_token() -> Option<String> {
    let path = token_path()?;
    let text = fs::read_to_string(path).ok()?;
    let token = text.trim().to_string();
    if token.is_empty() { None } else { Some(token) }
}

pub fn store_token(token: &str) {
    let Some(path) = token_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(path, format!("{}\n", token.trim()).as_bytes());
}

pub fn clear_token() {
    if let Some(path) = token_path() {
        let _ = fs::remove_file(path);
    }
}

/// Best-effort server-side sign-out; local token/session are cleared regardless.
pub fn sign_out(state: &mut State) {
    if !state.cloud.enabled {
        return;
    }
    let token = state.cloud.token.take().or_else(read_token);
    clear_token();
    let Some(token) = token else {
        return;
    };
    let base = state.cloud.base_url.clone();
    thread::spawn(move || {
        let Ok(client) = http_client() else {
            return;
        };
        let _ = post_json(&client, &format!("{base}/auth/sign-out"), Some(&token), &json!({}));
    });
}

#[allow(deprecated)]
fn install_tls() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

fn http_client() -> Result<Client, String> {
    install_tls();
    Client::builder()
        .timeout(Duration::from_secs(25))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|err| format!("No se pudo iniciar el cliente HTTP: {err}"))
}

fn percent_encode(value: &str) -> String {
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

fn auth_headers(token: Option<&str>) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert("x-client", HeaderValue::from_static(CLIENT_KIND));
    headers.insert(
        "x-request-id",
        HeaderValue::from_str(&format!(
            "desktop-{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ))
        .unwrap_or_else(|_| HeaderValue::from_static("desktop")),
    );
    if let Some(token) = token
        && let Ok(value) = HeaderValue::from_str(&format!("Bearer {token}"))
    {
        headers.insert(AUTHORIZATION, value);
    }
    headers
}

fn error_message(status: u16, body: &Value) -> String {
    if let Some(message) = body
        .get("message")
        .and_then(Value::as_str)
        .filter(|m| !m.trim().is_empty())
    {
        return message.trim().to_string();
    }
    let code = body
        .get("error")
        .or_else(|| body.get("code"))
        .and_then(Value::as_str)
        .unwrap_or("");
    match (status, code) {
        (_, "consent_required") => {
            "Completa los datos de registro para continuar con este proveedor.".to_string()
        }
        (_, "AGE_CONFIRMATION_REQUIRED") => {
            "Debes confirmar que tienes 18 años o más.".to_string()
        }
        (_, "TERMS_ACCEPTANCE_REQUIRED") => {
            "Debes aceptar los Términos de Servicio.".to_string()
        }
        (_, "CEDULA_REQUIRED") => "Ingresa una cédula válida.".to_string(),
        (_, "EMAIL_NOT_VERIFIED") => "Debes verificar tu correo primero.".to_string(),
        (429, _) | (_, "rate_limited") => {
            "Demasiados intentos. Espera un momento e intenta de nuevo.".to_string()
        }
        (401, _) => "Correo o contraseña incorrectos.".to_string(),
        (503, _) | (_, "google_unavailable") | (_, "auth_unavailable") => {
            "El servicio de autenticación no está disponible ahora.".to_string()
        }
        _ if status >= 500 => {
            "El servidor no respondió correctamente. Intenta de nuevo.".to_string()
        }
        _ => "No pudimos completar la solicitud.".to_string(),
    }
}

fn post_json(
    client: &Client,
    url: &str,
    token: Option<&str>,
    body: &Value,
) -> Result<(u16, Value, Option<String>), String> {
    let response = client
        .post(url)
        .headers(auth_headers(token))
        .header(CONTENT_TYPE, "application/json")
        .json(body)
        .send()
        .map_err(|err| format!("Sin conexión con el servidor: {err}"))?;
    let status = response.status().as_u16();
    let header_token = response
        .headers()
        .get("set-auth-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|t| !t.is_empty() && t.len() < 16_384)
        .map(str::to_string);
    let text = response
        .text()
        .map_err(|err| format!("Respuesta inválida del servidor: {err}"))?;
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let token = header_token.or_else(|| {
        value
            .get("token")
            .and_then(Value::as_str)
            .filter(|t| !t.trim().is_empty())
            .map(|t| t.trim().to_string())
    });
    Ok((status, value, token))
}

fn get_json(
    client: &Client,
    url: &str,
    token: Option<&str>,
) -> Result<(u16, Value), String> {
    let response = client
        .get(url)
        .headers(auth_headers(token))
        .send()
        .map_err(|err| format!("Sin conexión con el servidor: {err}"))?;
    let status = response.status().as_u16();
    let text = response
        .text()
        .map_err(|err| format!("Respuesta inválida del servidor: {err}"))?;
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    Ok((status, value))
}

fn trpc_query(
    client: &Client,
    base: &str,
    token: Option<&str>,
    procedure: &str,
    input: Option<&Value>,
) -> Result<Value, String> {
    let mut url = format!("{base}/trpc/{procedure}");
    if let Some(input) = input {
        let envelope = json!({ "json": input });
        url.push_str("?input=");
        url.push_str(&percent_encode(&envelope.to_string()));
    }
    let (status, body) = get_json(client, &url, token)?;
    if status == 401 {
        return Err("unauthorized".to_string());
    }
    if status >= 400 {
        return Err(error_message(status, &body));
    }
    Ok(body
        .get("result")
        .and_then(|r| r.get("data"))
        .and_then(|d| d.get("json"))
        .cloned()
        .unwrap_or(Value::Null))
}

fn role_from_account_type(value: Option<&str>, fallback: Role) -> Role {
    match value.unwrap_or("") {
        "customer" => Role::Cliente,
        "business" => Role::Negocio,
        "courier" => Role::CourierAdmin,
        _ => fallback,
    }
}

fn account_type_for(role: Role) -> &'static str {
    match role {
        Role::Cliente => "customer",
        Role::Negocio => "business",
        Role::CourierAdmin => "courier",
    }
}

/// Resolve `users.me` after a bearer was issued; returns email, role, name.
fn resolve_me(
    client: &Client,
    base: &str,
    token: &str,
    fallback_role: Role,
    fallback_email: &str,
) -> (String, Role, Option<String>) {
    match trpc_query(client, base, Some(token), "users.me", None) {
        Ok(me) => {
            let email = me
                .get("email")
                .and_then(Value::as_str)
                .filter(|e| !e.is_empty())
                .unwrap_or(fallback_email)
                .to_string();
            let role = role_from_account_type(me.get("accountType").and_then(Value::as_str), fallback_role);
            let name = me
                .get("name")
                .and_then(Value::as_str)
                .filter(|n| !n.is_empty())
                .map(str::to_string);
            (email, role, name)
        }
        Err(_) => (fallback_email.to_string(), fallback_role, None),
    }
}

fn send_event(tx: &Sender<CloudEvent>, event: CloudEvent) {
    let _ = tx.send(event);
}

fn media_url(base: &str, raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.starts_with("https://") || raw.starts_with("http://") {
        Some(raw.to_string())
    } else if raw.starts_with('/') {
        Some(format!("{base}{raw}"))
    } else {
        Some(format!("{base}/{raw}"))
    }
}

fn download_images(
    client: &Client,
    base: &str,
    token: &str,
    tx: &Sender<CloudEvent>,
    urls: &[String],
) {
    let mut seen: Vec<String> = Vec::new();
    for raw in urls {
        if seen.len() >= 28 {
            break;
        }
        let Some(url) = media_url(base, raw) else {
            continue;
        };
        if seen.contains(&url) {
            continue;
        }
        seen.push(url.clone());
        let result = client
            .get(&url)
            .headers(auth_headers(Some(token)))
            .timeout(Duration::from_secs(15))
            .send();
        let Ok(response) = result else {
            continue;
        };
        if !response.status().is_success() {
            continue;
        }
        let Ok(bytes) = response.bytes() else {
            continue;
        };
        if bytes.is_empty() || bytes.len() > 8 * 1024 * 1024 {
            continue;
        }
        send_event(
            tx,
            CloudEvent::RemoteImage {
                key: url,
                bytes: bytes.to_vec(),
                scaled: true,
            },
        );
    }
}

fn fetch_merchant(client: &Client, base: &str, token: &str, tx: &Sender<CloudEvent>) {
    let list = match trpc_query(client, base, Some(token), "business.myBusinesses", None) {
        Ok(v) => v,
        Err(_) => return,
    };
    let Some(members) = list.as_array() else {
        return;
    };
    let Some(member) = members
        .iter()
        .find(|m| m.get("role").and_then(Value::as_str) != Some("COURIER"))
        .or_else(|| members.first())
    else {
        return;
    };
    let Some(business_id) = member.get("businessId").and_then(Value::as_str) else {
        return;
    };
    let settings = trpc_query(
        client,
        base,
        Some(token),
        "business.settings",
        Some(&json!({ "businessId": business_id })),
    )
    .unwrap_or(Value::Null);
    let name = settings
        .get("name")
        .and_then(Value::as_str)
        .or_else(|| member.get("businessName").and_then(Value::as_str))
        .unwrap_or("")
        .to_string();
    if name.is_empty() {
        return;
    }
    let category = settings
        .get("categoryName")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("Comercios locales")
        .to_string();
    let line1 = settings.get("line1").and_then(Value::as_str).unwrap_or("");
    let line2 = settings.get("line2").and_then(Value::as_str).unwrap_or("");
    let city = settings.get("city").and_then(Value::as_str).unwrap_or("");
    let address = [line1, line2, city]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let lat_f64 = settings.get("lat").and_then(Value::as_f64);
    let lng_f64 = settings.get("lng").and_then(Value::as_f64);
    let business_image = settings
        .get("coverUrl")
        .and_then(Value::as_str)
        .or_else(|| settings.get("logoUrl").and_then(Value::as_str))
        .and_then(|raw| media_url(base, raw))
        .unwrap_or_default();
    let mut image_urls: Vec<String> = Vec::new();
    if !business_image.is_empty() {
        image_urls.push(business_image.clone());
    }
    let prep_minutes = settings
        .get("prepTimeMinutes")
        .and_then(Value::as_u64)
        .unwrap_or(25)
        .clamp(5, 180) as u32;

    let mut products = Vec::new();
    if let Ok(page) = trpc_query(
        client,
        base,
        Some(token),
        "products.list",
        Some(&json!({
            "businessId": business_id,
            "status": ["ACTIVE", "DRAFT"],
            "limit": 50,
            "sort": "newest",
            "sortDirection": "desc"
        })),
    ) {
        if let Some(items) = page.get("items").and_then(Value::as_array) {
            for item in items {
                let Some(title) = item.get("title").and_then(Value::as_str) else {
                    continue;
                };
                let price = item.get("priceMinor").and_then(Value::as_i64).unwrap_or(0);
                if price <= 0 {
                    continue;
                }
                let status = item.get("status").and_then(Value::as_str).unwrap_or("DRAFT");
                let hidden = item
                    .get("hiddenFromPublic")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let availability = item.get("availability");
                let in_stock = availability
                    .and_then(|a| a.get("inStock"))
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let enabled = availability
                    .and_then(|a| a.get("enabled"))
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let inventory = availability.and_then(|a| a.get("inventory"));
                let track_stock = inventory
                    .and_then(|i| i.get("trackInventory"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let stock = inventory
                    .and_then(|i| i.get("stockQuantity"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    .min(1_000_000) as u32;
                let featured = item
                    .get("badges")
                    .and_then(Value::as_array)
                    .is_some_and(|badges| {
                        badges.iter().any(|b| {
                            matches!(
                                b.get("type").and_then(Value::as_str),
                                Some("popular") | Some("new")
                            )
                        })
                    });
                products.push(CloudProductData {
                    name: title.to_string(),
                    description: item
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    price,
                    category: "Catálogo".to_string(),
                    available: status == "ACTIVE" && !hidden && in_stock && enabled,
                    sku: String::new(),
                    track_stock,
                    stock,
                    featured,
                    image_url: item
                        .get("imageUrl")
                        .and_then(Value::as_str)
                        .and_then(|raw| media_url(base, raw))
                        .unwrap_or_default(),
                });
            }
        }
    }

    let status = settings
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("ACTIVE");
    let paused = status != "ACTIVE";
    let rating_avg = settings
        .get("ratingAvg")
        .and_then(Value::as_f64)
        .unwrap_or(0.0) as f32;
    let rating_count = settings
        .get("ratingCount")
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;
    let clock_label = |minutes: u64| {
        let minutes = minutes.min(1439);
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    };
    let mut hours = Vec::new();
    if let Some(entries) = settings.get("hours").and_then(Value::as_array) {
        for entry in entries {
            let Some(day) = entry.get("day").and_then(Value::as_u64) else {
                continue;
            };
            if day > 6 {
                continue;
            }
            let closed = entry.get("isClosed").and_then(Value::as_bool).unwrap_or(false);
            let opens = entry.get("opensMinute").and_then(Value::as_u64).unwrap_or(540);
            let closes = entry.get("closesMinute").and_then(Value::as_u64).unwrap_or(1080);
            hours.push((
                day as u8,
                !closed && closes > opens,
                clock_label(opens),
                clock_label(closes),
            ));
        }
    }

    let mut categories = Vec::new();
    if let Ok(list) = trpc_query(
        client,
        base,
        Some(token),
        "products.merchantCategories",
        Some(&json!({ "businessId": business_id })),
    ) {
        if let Some(items) = list.as_array() {
            for item in items {
                if let Some(name) = item.get("name").and_then(Value::as_str)
                    && !name.trim().is_empty()
                {
                    categories.push(name.trim().to_string());
                }
            }
        }
    }

    let mut promotions = Vec::new();
    if let Ok(list) = trpc_query(
        client,
        base,
        Some(token),
        "promotions.list",
        Some(&json!({ "businessId": business_id })),
    ) {
        if let Some(items) = list.as_array() {
            for item in items {
                let Some(code) = item.get("code").and_then(Value::as_str) else {
                    continue;
                };
                let kind = item
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("PERCENT")
                    .to_ascii_lowercase();
                let value = item.get("value").and_then(Value::as_i64).unwrap_or(0);
                let min_order = item
                    .get("minOrderMinor")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                let active = item
                    .get("isActive")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                promotions.push(CloudPromoData {
                    code: code.to_string(),
                    kind,
                    value,
                    min_order,
                    active,
                });
            }
        }
    }

    let mut team = Vec::new();
    if let Ok(list) = trpc_query(
        client,
        base,
        Some(token),
        "business.staff",
        Some(&json!({ "businessId": business_id })),
    ) {
        if let Some(items) = list.as_array() {
            for item in items {
                let name = item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if name.is_empty() {
                    continue;
                }
                let role = item
                    .get("role")
                    .and_then(Value::as_str)
                    .unwrap_or("STAFF")
                    .to_string();
                team.push(CloudTeamData {
                    name,
                    role,
                    active: true,
                });
            }
        }
    }

    let mut reviews = Vec::new();
    if let Ok(page) = trpc_query(
        client,
        base,
        Some(token),
        "reviews.listForBusiness",
        Some(&json!({ "businessId": business_id, "limit": 20 })),
    ) {
        if let Some(items) = page.get("items").and_then(Value::as_array) {
            for item in items {
                reviews.push(CloudReviewData {
                    author: item
                        .get("authorName")
                        .and_then(Value::as_str)
                        .unwrap_or("Cliente")
                        .to_string(),
                    rating: item.get("rating").and_then(Value::as_u64).unwrap_or(0) as u32,
                    comment: item
                        .get("comment")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                });
            }
        }
    }
    send_event(tx, CloudEvent::MerchantReviews(reviews));

    let mut orders = Vec::new();
    if let Ok(page) = trpc_query(
        client,
        base,
        Some(token),
        "orders.queue",
        Some(&json!({
            "role": "BUSINESS",
            "businessId": business_id,
            "limit": 50,
            "sort": "placedAt",
            "sortDirection": "desc"
        })),
    ) {
        if let Some(items) = page.get("items").and_then(Value::as_array) {
            for item in items {
                let Some(reference) = item.get("reference").and_then(Value::as_str) else {
                    continue;
                };
                orders.push(CloudOrderData {
                    reference: reference.to_string(),
                    status: item
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("PENDING")
                        .to_string(),
                    headline: item
                        .get("headline")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    total: item.get("totalMinor").and_then(Value::as_i64).unwrap_or(0),
                    item_count: item.get("itemCount").and_then(Value::as_u64).unwrap_or(0) as u32,
                    fulfilment: item
                        .get("fulfilment")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    payment: item
                        .get("paymentMethod")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                });
            }
        }
    }
    send_event(tx, CloudEvent::MerchantOrders(orders));

    let mut all_urls: Vec<String> = image_urls.clone();
    for p in &products {
        if !p.image_url.is_empty() {
            all_urls.push(p.image_url.clone());
        }
    }
    send_event(
        tx,
        CloudEvent::MerchantData {
            business: Some(CloudBusinessData {
                cloud_id: business_id.to_string(),
                name,
                category,
                address,
                prep_minutes,
                paused,
                rating_avg,
                rating_count,
                lat: lat_f64.unwrap_or(0.0) as f32,
                lng: lng_f64.unwrap_or(0.0) as f32,
                image_url: business_image,
                hours,
                categories,
                promotions,
                team,
                image_urls,
            }),
            products,
        },
    );
    download_images(client, base, token, tx, &all_urls);
}

/// Read the signed-in account's default saved address from Cloudflare D1 and
/// use it as the Cliente location when no local location has been chosen.
fn fetch_saved_address(client: &Client, base: &str, token: &str, tx: &Sender<CloudEvent>) {
    let Ok(value) = trpc_query(client, base, Some(token), "users.addresses", None) else {
        return;
    };
    let Some(rows) = value.as_array() else {
        return;
    };
    for row in rows {
        let (Some(lat), Some(lng)) = (
            row.get("lat").and_then(Value::as_f64),
            row.get("lng").and_then(Value::as_f64),
        ) else {
            continue;
        };
        let lat = lat as f32;
        let lng = lng as f32;
        if !crate::location::valid_coords(lat, lng) {
            continue;
        }
        let text_field = |key: &str| {
            row.get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
        };
        let label = text_field("label")
            .or_else(|| text_field("line1"))
            .or_else(|| text_field("city"))
            .unwrap_or("Casa")
            .to_string();
        send_event(tx, CloudEvent::SavedAddress { label, lat, lng });
        return;
    }
}

fn request_saved_address(state: &mut State) {
    let Some(token) = state.cloud.token.clone() else {
        return;
    };
    let base = state.cloud.base_url.clone();
    let tx = state.cloud.tx.clone();
    thread::spawn(move || {
        let Ok(client) = http_client() else {
            return;
        };
        fetch_saved_address(&client, &base, &token, &tx);
    });
}

fn request_merchant(state: &mut State) {
    if state.cloud.merchant_loaded {
        return;
    }
    let Some(token) = state.cloud.token.clone() else {
        return;
    };
    let base = state.cloud.base_url.clone();
    let tx = state.cloud.tx.clone();
    state.cloud.merchant_loaded = true;
    thread::spawn(move || {
        let Ok(client) = http_client() else {
            return;
        };
        fetch_merchant(&client, &base, &token, &tx);
    });
}

fn world_px(lat: f64, lng: f64, z: u8) -> (f64, f64) {
    let scale = (1u64 << z) as f64 * 256.0;
    let x = (lng + 180.0) / 360.0 * scale;
    let lat_rad = lat.clamp(-85.0511, 85.0511).to_radians();
    let y = (1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI) / 2.0
        * scale;
    (x, y)
}

/// Fetch the OSM raster tiles around the current real focus point.
pub fn ensure_map(s: &mut State) {
    if !s.cloud.enabled {
        return;
    }
    let (lat, lng) = crate::location::map_view_center(s);
    let z = if s.role == Role::Negocio {
        s.merchant.map_zoom.clamp(11, 18)
    } else {
        15u8
    };
    let (cx, cy) = world_px(lat as f64, lng as f64, z);
    let start_x = cx - 768.0 / 2.0;
    let start_y = cy - 310.0 / 2.0;
    // One tile of margin around the viewport for smooth panning.
    let min_x = (start_x.div_euclid(256.0) as i32) - 1;
    let max_x = (start_x + 768.0).div_euclid(256.0) as i32 + 1;
    let min_y = (start_y.div_euclid(256.0) as i32) - 1;
    let max_y = (start_y + 310.0).div_euclid(256.0) as i32 + 1;
    let key = (min_x, max_x, min_y, max_y, z);
    if s.cloud.map_tile_key == Some(key) {
        return;
    }
    s.cloud.map_tile_key = Some(key);
    let max_tile = 1i32 << z;
    let mut missing: Vec<(i32, i32)> = Vec::new();
    for ty in min_y..=max_y {
        for tx_idx in min_x..=max_x {
            if tx_idx < 0 || ty < 0 || tx_idx >= max_tile || ty >= max_tile {
                continue;
            }
            let tile_key = format!("tile/{z}/{tx_idx}/{ty}");
            if s.cloud.requested_tiles.insert(tile_key) {
                missing.push((tx_idx, ty));
            }
        }
    }
    if missing.is_empty() {
        return;
    }
    let tx = s.cloud.tx.clone();
    thread::spawn(move || {
        let Ok(client) = http_client() else {
            return;
        };
        for (tx_idx, ty) in missing {
            let url = format!("https://tile.openstreetmap.org/{z}/{tx_idx}/{ty}.png");
            let Ok(response) = client
                .get(&url)
                .header(
                    "User-Agent",
                    "lumon-desktop/0.1 (https://github.com/otnel/lumon-desktop)",
                )
                .timeout(Duration::from_secs(15))
                .send()
            else {
                continue;
            };
            if !response.status().is_success() {
                continue;
            }
            let Ok(bytes) = response.bytes() else {
                continue;
            };
            if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
                continue;
            }
            send_event(
                &tx,
                CloudEvent::RemoteImage {
                    key: format!("tile/{z}/{tx_idx}/{ty}"),
                    bytes: bytes.to_vec(),
                    scaled: false,
                },
            );
        }
    });
}

// ---------------------------------------------------------------------------
// Public actions (called from UI handlers; network work runs off-thread)
// ---------------------------------------------------------------------------

fn spawn<F>(s: &mut State, work: F)
where
    F: FnOnce(&Sender<CloudEvent>) + Send + 'static,
{
    s.cloud.busy = true;
    s.cloud.status = CloudStatus::Connecting;
    let tx = s.cloud.tx.clone();
    thread::spawn(move || work(&tx));
}

pub fn startup(s: &mut State) {
    if !s.cloud.enabled {
        return;
    }
    let base = s.cloud.base_url.clone();
    let token = s.cloud.token.clone();
    let tx = s.cloud.tx.clone();
    s.cloud.busy = true;
    thread::spawn(move || {
        let Ok(client) = http_client() else {
            send_event(&tx, CloudEvent::AuthError("No se pudo iniciar el cliente HTTP.".to_string()));
            return;
        };
        let providers = trpc_query(&client, &base, None, "auth.providers", None).unwrap_or(Value::Null);
        let passkey = match get_json(&client, &format!("{base}/auth/passkey/capabilities"), None) {
            Ok((status, body)) if status < 400 => {
                let enabled = body.get("enabled").and_then(Value::as_bool).unwrap_or(false);
                let rp = body
                    .get("rpID")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                (enabled, rp)
            }
            _ => (false, String::new()),
        };
        send_event(
            &tx,
            CloudEvent::Providers(Providers {
                apple: providers.get("apple").and_then(Value::as_bool).unwrap_or(false),
                google: providers.get("google").and_then(Value::as_bool).unwrap_or(false),
                passkey: passkey.0,
                passkey_rp: passkey.1,
            }),
        );

        if let Some(token) = token {
            match trpc_query(&client, &base, Some(&token), "users.me", None) {
                Ok(me) => {
                    let email = me.get("email").and_then(Value::as_str).unwrap_or("").to_string();
                    let role = role_from_account_type(
                        me.get("accountType").and_then(Value::as_str),
                        Role::Cliente,
                    );
                    let name = me.get("name").and_then(Value::as_str).map(str::to_string);
                    send_event(&tx, CloudEvent::Connected { email: Some(email), role: Some(role), name });
                    fetch_saved_address(&client, &base, &token, &tx);
                    if role == Role::Negocio {
                        fetch_merchant(&client, &base, &token, &tx);
                    }
                }
                Err(err) if err == "unauthorized" => {
                    clear_token();
                    send_event(&tx, CloudEvent::SessionExpired);
                }
                Err(_) => {
                    // Keep the stored session while offline; the UI can still use
                    // the last local profile and retry later.
                    send_event(&tx, CloudEvent::Connected { email: None, role: None, name: None });
                }
            }
        } else {
            send_event(&tx, CloudEvent::Connected { email: None, role: None, name: None });
        }

        // Warm the public catalog: proves the API is reachable and records real
        // counts for the connected state without replacing the rendered snapshot.
        if let Ok(feed) = trpc_query(
            &client,
            &base,
            None,
            "catalog.feed",
            Some(&json!({ "lat": 9.9907, "lng": -83.0359, "limit": 50, "includeCategories": false })),
        ) {
            let count = |key: &str| feed.get(key).and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
            let products = count("featured") + count("discover") + count("offers");
            let businesses = count("nearby");
            send_event(&tx, CloudEvent::CatalogSummary { products, businesses });
        }
    });
}

pub fn submit_auth(s: &mut State) {
    match s.auth.screen {
        crate::auth::Screen::SignIn => sign_in(s),
        crate::auth::Screen::Register => sign_up(s),
        crate::auth::Screen::Verify => verify_email(s),
    }
}

fn sign_in(s: &mut State) {
    let email = s.auth.email.text.trim().to_ascii_lowercase();
    let password = s.auth.password.text.clone();
    if email.is_empty() || !email.contains('@') {
        s.auth.error = Some("Ingresa un correo válido.".to_string());
        return;
    }
    if password.is_empty() {
        s.auth.error = Some("Ingresa tu contraseña.".to_string());
        return;
    }
    s.auth.error = None;
    s.auth.notice = None;
    let base = s.cloud.base_url.clone();
    spawn(s, move |tx| {
        let Ok(client) = http_client() else {
            send_event(tx, CloudEvent::AuthError("No se pudo iniciar el cliente HTTP.".to_string()));
            return;
        };
        let url = format!("{base}/auth/sign-in/email");
        match post_json(&client, &url, None, &json!({ "email": email, "password": password })) {
            Ok((status, body, token)) if status < 400 => {
                if body.get("twoFactorRedirect").and_then(Value::as_bool) == Some(true) {
                    send_event(tx, CloudEvent::AuthError(
                        "Tu cuenta tiene verificación en dos pasos; inicia sesión desde el sitio web o la app móvil.".to_string(),
                    ));
                    return;
                }
                let Some(token) = token else {
                    send_event(tx, CloudEvent::AuthError("El servidor no devolvió una sesión.".to_string()));
                    return;
                };
                let (resolved_email, role, name) = resolve_me(&client, &base, &token, Role::Cliente, &email);
                send_event(tx, CloudEvent::SignedIn { token, email: resolved_email, role, name });
            }
            Ok((status, body, _)) => send_event(tx, CloudEvent::AuthError(error_message(status, &body))),
            Err(err) => send_event(tx, CloudEvent::AuthError(err)),
        }
    });
}

fn sign_up(s: &mut State) {
    let email = s.auth.email.text.trim().to_ascii_lowercase();
    let password = s.auth.password.text.clone();
    let confirm = s.auth.confirm.text.clone();
    let first_name = s.auth.first_name.text.trim().to_string();
    let middle_name = s.auth.middle_name.text.trim().to_string();
    let last_name = s.auth.last_name.text.trim().to_string();
    let second_last_name = s.auth.second_last_name.text.trim().to_string();
    let name = auth_validate::compose_name(
        &first_name,
        &middle_name,
        &last_name,
        &second_last_name,
    );
    let cedula = s.auth.cedula.text.trim().to_string();
    let role = s.auth.role;
    s.auth.error = None;
    s.auth.notice = None;
    if !auth_validate::valid_name_part(&first_name) {
        s.auth.error = Some("Ingresa tu primer nombre (2–60 caracteres).".to_string());
        return;
    }
    if !auth_validate::valid_middle_name(&middle_name) {
        s.auth.error = Some("El segundo nombre admite hasta 60 caracteres.".to_string());
        return;
    }
    if !auth_validate::valid_name_part(&last_name) {
        s.auth.error = Some("Ingresa tu primer apellido (2–60 caracteres).".to_string());
        return;
    }
    if !auth_validate::valid_name_part(&second_last_name) {
        s.auth.error = Some("Ingresa tu segundo apellido (2–60 caracteres).".to_string());
        return;
    }
    if !auth_validate::valid_signup_email(&email) {
        s.auth.error = Some("Ingresa un correo válido.".to_string());
        return;
    }
    if !auth_validate::valid_password(&password) {
        s.auth.error = Some("La contraseña debe tener al menos 12 caracteres.".to_string());
        return;
    }
    if password != confirm {
        s.auth.error = Some("Las contraseñas no coinciden.".to_string());
        return;
    }
    if !auth_validate::valid_cedula(&cedula) {
        s.auth.error = Some("Ingresa tu cédula (ej.: 1-0260-0953 o 102600953).".to_string());
        return;
    }
    if !s.auth.age_confirmed {
        s.auth.error = Some("Debes confirmar que tienes 18 años o más.".to_string());
        return;
    }
    if !s.auth.terms_accepted {
        s.auth.error = Some("Debes aceptar los Términos de Servicio.".to_string());
        return;
    }
    if !s.auth.privacy_accepted {
        s.auth.error =
            Some("Debes autorizar el uso de tus datos según la Política de Privacidad.".to_string());
        return;
    }
    let base = s.cloud.base_url.clone();
    spawn(s, move |tx| {
        let Ok(client) = http_client() else {
            send_event(tx, CloudEvent::AuthError("No se pudo iniciar el cliente HTTP.".to_string()));
            return;
        };
        let url = format!("{base}/auth/sign-up/email");
        let mut body = json!({
            "email": email,
            "password": password,
            "name": name,
            "firstName": first_name,
            "lastName": last_name,
            "secondLastName": second_last_name,
            "cedula": cedula,
            "identityOnboardingRequired": true,
            "termsAccepted": true,
            "ageConfirmed": true,
            "accountType": account_type_for(role),
        });
        if !middle_name.is_empty() {
            body["middleName"] = json!(middle_name);
        }
        match post_json(&client, &url, None, &body) {
            Ok((status, _response, token)) if status < 400 => {
                if let Some(token) = token {
                    let (resolved_email, resolved_role, user_name) =
                        resolve_me(&client, &base, &token, role, &email);
                    send_event(tx, CloudEvent::SignedIn {
                        token,
                        email: resolved_email,
                        role: resolved_role,
                        name: user_name,
                    });
                } else {
                    send_event(
                        tx,
                        CloudEvent::NeedsVerify {
                            email: email.clone(),
                            notice: format!("Enviamos un código de verificación a {email}."),
                        },
                    );
                }
            }
            Ok((status, response, _)) => {
                send_event(tx, CloudEvent::AuthError(error_message(status, &response)))
            }
            Err(err) => send_event(tx, CloudEvent::AuthError(err)),
        }
    });
}

fn verify_email(s: &mut State) {
    let email = s
        .auth
        .pending_email
        .clone()
        .unwrap_or_else(|| s.auth.email.text.trim().to_ascii_lowercase());
    let code = s.auth.code.text.trim().to_string();
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        s.auth.error = Some("Ingresa el código de 6 dígitos.".to_string());
        return;
    }
    s.auth.error = None;
    let base = s.cloud.base_url.clone();
    spawn(s, move |tx| {
        let Ok(client) = http_client() else {
            send_event(tx, CloudEvent::AuthError("No se pudo iniciar el cliente HTTP.".to_string()));
            return;
        };
        let url = format!("{base}/auth/email-otp/verify-email");
        match post_json(&client, &url, None, &json!({ "email": email, "otp": code })) {
            Ok((status, _body, token)) if status < 400 => {
                if let Some(token) = token {
                    let (resolved_email, role, name) =
                        resolve_me(&client, &base, &token, Role::Cliente, &email);
                    send_event(tx, CloudEvent::SignedIn {
                        token,
                        email: resolved_email,
                        role,
                        name,
                    });
                } else {
                    send_event(tx, CloudEvent::AuthError("No se pudo iniciar sesión.".to_string()));
                }
            }
            Ok((status, body, _)) => send_event(tx, CloudEvent::AuthError(error_message(status, &body))),
            Err(err) => send_event(tx, CloudEvent::AuthError(err)),
        }
    });
}

pub fn resend_code(s: &mut State) {
    let email = s
        .auth
        .pending_email
        .clone()
        .unwrap_or_else(|| s.auth.email.text.trim().to_ascii_lowercase());
    if email.is_empty() {
        s.auth.error = Some("Ingresa tu correo primero.".to_string());
        return;
    }
    s.auth.error = None;
    let base = s.cloud.base_url.clone();
    spawn(s, move |tx| {
        let Ok(client) = http_client() else {
            send_event(tx, CloudEvent::AuthError("No se pudo iniciar el cliente HTTP.".to_string()));
            return;
        };
        let url = format!("{base}/auth/email-otp/send-verification-otp");
        match post_json(
            &client,
            &url,
            None,
            &json!({ "email": email, "type": "email-verification" }),
        ) {
            Ok((status, _body, _)) if status < 400 => send_event(
                tx,
                CloudEvent::VerifySent {
                    notice: format!("Enviamos un nuevo código a {email}."),
                },
            ),
            Ok((status, body, _)) => send_event(tx, CloudEvent::AuthError(error_message(status, &body))),
            Err(err) => send_event(tx, CloudEvent::AuthError(err)),
        }
    });
}

pub fn start_google(s: &mut State) {
    let attempt = random_attempt();
    let base = s.cloud.base_url.clone();
    let attempt_for_req = attempt.clone();
    s.cloud.google_attempt = Some(attempt);
    s.auth.error = None;
    s.auth.notice = Some("Abriendo Google para iniciar sesión…".to_string());
    s.cloud.busy = true;
    let tx = s.cloud.tx.clone();
    thread::spawn(move || {
        let Ok(client) = http_client() else {
            send_event(&tx, CloudEvent::AuthError("No se pudo iniciar el cliente HTTP.".to_string()));
            return;
        };
        let url = format!("{base}/auth-google/start");
        match post_json(
            &client,
            &url,
            None,
            &json!({ "returnTo": GOOGLE_RETURN, "attempt": attempt_for_req }),
        ) {
            Ok((status, body, _)) if status < 400 => {
                let authorize = body.get("url").and_then(Value::as_str).unwrap_or("").to_string();
                if authorize.starts_with("https://accounts.google.com/") {
                    let _ = tx.send(CloudEvent::OpenUrl {
                        url: authorize,
                        notice: "Completa el inicio con Google en tu navegador…".to_string(),
                    });
                } else {
                    send_event(&tx, CloudEvent::AuthError("Google no devolvió una URL válida.".to_string()));
                }
            }
            Ok((status, body, _)) => send_event(&tx, CloudEvent::AuthError(error_message(status, &body))),
            Err(err) => send_event(&tx, CloudEvent::AuthError(err)),
        }
    });
}

pub fn on_google_return(s: &mut State, url: &str) {
    if !url.starts_with("pymeshub://auth/google") {
        return;
    }
    let Some((ticket, error)) = parse_google_return(url) else {
        return;
    };
    if let Some(error) = error {
        s.auth.error = Some(if error == "cancelled" {
            "Inicio con Google cancelado.".to_string()
        } else {
            "No se pudo completar el inicio con Google.".to_string()
        });
        s.auth.notice = None;
        s.cloud.busy = false;
        return;
    }
    let Some(ticket) = ticket else {
        s.cloud.busy = false;
        return;
    };
    let Some(attempt) = s.cloud.google_attempt.take() else {
        s.auth.error = Some("No hay un inicio con Google pendiente.".to_string());
        return;
    };
    let base = s.cloud.base_url.clone();
    let role = s.auth.role;
    let name = auth_validate::compose_name(
        &s.auth.first_name.text,
        &s.auth.middle_name.text,
        &s.auth.last_name.text,
        &s.auth.second_last_name.text,
    );
    let cedula = s.auth.cedula.text.trim().to_string();
    let terms = s.auth.terms_accepted;
    let age = s.auth.age_confirmed;
    s.auth.error = None;
    s.auth.notice = Some("Completando inicio con Google…".to_string());
    spawn(s, move |tx| {
        let Ok(client) = http_client() else {
            send_event(tx, CloudEvent::AuthError("No se pudo iniciar el cliente HTTP.".to_string()));
            return;
        };
        let url = format!("{base}/auth-google/exchange");
        let mut body = json!({
            "ticket": ticket,
            "attempt": attempt,
            "accountType": account_type_for(role),
        });
        if !name.is_empty() {
            body["name"] = json!(name);
        }
        if !cedula.is_empty() {
            body["cedula"] = json!(cedula);
        }
        if terms && age {
            body["termsAccepted"] = json!(true);
            body["ageConfirmed"] = json!(true);
        }
        match post_json(&client, &url, None, &body) {
            Ok((status, response, token)) if status < 400 => {
                let Some(token) = token else {
                    send_event(tx, CloudEvent::AuthError("Google no devolvió una sesión.".to_string()));
                    return;
                };
                let email = response
                    .get("user")
                    .and_then(|u| u.get("email"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let (resolved_email, resolved_role, user_name) =
                    resolve_me(&client, &base, &token, role, &email);
                send_event(tx, CloudEvent::SignedIn {
                    token,
                    email: resolved_email,
                    role: resolved_role,
                    name: user_name,
                });
            }
            Ok((status, response, _)) => {
                let message = if response.get("error").and_then(Value::as_str) == Some("consent_required") {
                    "No encontramos una cuenta con Google. Crea tu cuenta desde Registro marcando los términos para continuar.".to_string()
                } else {
                    error_message(status, &response)
                };
                send_event(tx, CloudEvent::AuthError(message));
            }
            Err(err) => send_event(tx, CloudEvent::AuthError(err)),
        }
    });
}

fn web_origin() -> String {
    std::env::var("LUMON_WEB_URL")
        .ok()
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| value.starts_with("https://") || value.starts_with("http://"))
        .unwrap_or_else(|| "https://lumon.sh".to_string())
}

/// Browser URL where a signed-in account can add, rename or remove passkeys.
pub fn passkey_setup_url() -> String {
    format!(
        "{}/sign-in?to={}",
        web_origin(),
        percent_encode("/marketplace/settings/security")
    )
}

/// Start Apple sign-in through the public site's Better Auth Apple provider. The
/// browser returns to the Worker handoff route, which redirects to
/// `pymeshub://auth/desktop?ticket=…` for this app to exchange.
pub fn start_apple(s: &mut State) {
    if !s.cloud.enabled {
        s.auth.error = Some("El servidor de cuentas no está disponible.".to_string());
        return;
    }
    if !s.cloud.providers.apple {
        s.auth.error =
            Some("Iniciar sesión con Apple no está configurado en el servidor.".to_string());
        s.auth.notice = None;
        return;
    }
    let attempt = random_attempt();
    let url = format!(
        "{}/auth/desktop/start?provider=apple&attempt={}",
        web_origin(),
        percent_encode(&attempt)
    );
    s.cloud.desktop_attempt = Some(attempt);
    s.auth.error = None;
    s.auth.notice = Some("Completa el inicio con Apple en tu navegador…".to_string());
    s.cloud.busy = true;
    send_event(
        &s.cloud.tx,
        CloudEvent::OpenUrl {
            url,
            notice: "Completa el inicio con Apple en tu navegador…".to_string(),
        },
    );
}

/// Start passkey sign-in through the public site, which owns the WebAuthn origin
/// (`lumon.sh`) and Windows Hello/TPM prompt. The site's sign-in page lands on the
/// Worker handoff route, then redirects back with a one-time ticket.
pub fn start_passkey(s: &mut State) {
    if !s.cloud.enabled {
        s.auth.error = Some("El servidor de cuentas no está disponible.".to_string());
        return;
    }
    if !s.cloud.providers.passkey {
        s.auth.error = Some("Passkey no está habilitado en el servidor.".to_string());
        s.auth.notice = None;
        return;
    }
    let attempt = random_attempt();
    let destination = format!("/auth/desktop/handoff?attempt={attempt}");
    let url = format!(
        "{}/sign-in?to={}",
        web_origin(),
        percent_encode(&destination)
    );
    s.cloud.desktop_attempt = Some(attempt);
    s.auth.error = None;
    s.auth.notice = Some("Completa el inicio con Passkey en tu navegador…".to_string());
    s.cloud.busy = true;
    send_event(
        &s.cloud.tx,
        CloudEvent::OpenUrl {
            url,
            notice: "Completa el inicio con Passkey en tu navegador…".to_string(),
        },
    );
}

fn parse_desktop_return(url: &str) -> Option<(Option<String>, Option<String>)> {
    let rest = url.strip_prefix("pymeshub://auth/desktop")?;
    let query = rest
        .split('#')
        .nth(1)
        .unwrap_or_else(|| rest.trim_start_matches('?'));
    let mut ticket = None;
    let mut error = None;
    for pair in query.split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        let decoded = percent_decode(value);
        match key {
            "ticket" if decoded.len() >= 20 && decoded.len() <= 200 => ticket = Some(decoded),
            "desktop_error" => error = Some(decoded),
            _ => {}
        }
    }
    if error.is_some() || ticket.is_some() {
        Some((ticket, error))
    } else {
        None
    }
}

fn desktop_error_message(code: &str) -> String {
    match code {
        "not_signed_in" => "No se completó el inicio en el navegador. Intenta de nuevo.".to_string(),
        "account_unavailable" => "Esta cuenta no está disponible.".to_string(),
        "apple_unavailable" => {
            "Iniciar sesión con Apple no está configurado en el servidor.".to_string()
        }
        "auth_unavailable" => "El servidor de cuentas no está disponible.".to_string(),
        "invalid_request" | "invalid_ticket" => {
            "El enlace de inicio expiró. Intenta de nuevo.".to_string()
        }
        _ => "No se pudo completar el inicio en el navegador.".to_string(),
    }
}

fn on_desktop_return(s: &mut State, url: &str) {
    let Some((ticket, error)) = parse_desktop_return(url) else {
        return;
    };
    if let Some(code) = error {
        s.cloud.busy = false;
        s.cloud.desktop_attempt = None;
        s.auth.error = Some(desktop_error_message(&code));
        s.auth.notice = None;
        return;
    }
    let Some(ticket) = ticket else {
        s.cloud.busy = false;
        return;
    };
    let Some(attempt) = s.cloud.desktop_attempt.take() else {
        s.cloud.busy = false;
        s.auth.error = Some("No hay un inicio pendiente.".to_string());
        s.auth.notice = None;
        return;
    };
    let base = s.cloud.base_url.clone();
    s.auth.error = None;
    s.auth.notice = Some("Completando inicio…".to_string());
    spawn(s, move |tx| {
        let Ok(client) = http_client() else {
            send_event(
                tx,
                CloudEvent::AuthError("No se pudo iniciar el cliente HTTP.".to_string()),
            );
            return;
        };
        let url = format!("{base}/auth/desktop/exchange");
        match post_json(
            &client,
            &url,
            None,
            &json!({ "ticket": ticket, "attempt": attempt }),
        ) {
            Ok((status, response, token)) if status < 400 => {
                let Some(token) = token else {
                    send_event(
                        tx,
                        CloudEvent::AuthError("El servidor no devolvió una sesión.".to_string()),
                    );
                    return;
                };
                let email = response
                    .get("user")
                    .and_then(|u| u.get("email"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let (resolved_email, resolved_role, user_name) =
                    resolve_me(&client, &base, &token, Role::Cliente, &email);
                send_event(
                    tx,
                    CloudEvent::SignedIn {
                        token,
                        email: resolved_email,
                        role: resolved_role,
                        name: user_name,
                    },
                );
            }
            Ok((status, response, _)) => {
                send_event(tx, CloudEvent::AuthError(error_message(status, &response)))
            }
            Err(err) => send_event(tx, CloudEvent::AuthError(err)),
        }
    });
}

// ---------------------------------------------------------------------------
// Deep link + poll
// ---------------------------------------------------------------------------

/// Geocode the business address with OpenStreetMap Nominatim and update the draft.
pub fn geocode_business(state: &mut State) {
    let query = state.merchant.business_draft.address.text.trim().to_string();
    if query.is_empty() {
        state.merchant.business_draft.error =
            Some("Ingresa la dirección del negocio antes de buscarla.".to_string());
        return;
    }
    state.merchant.business_draft.error = None;
    let tx = state.cloud.tx.clone();
    thread::spawn(move || {
        let Ok(client) = http_client() else {
            send_event(&tx, CloudEvent::Toast("No se pudo iniciar el cliente HTTP.".to_string()));
            return;
        };
        let url = format!(
            "https://nominatim.openstreetmap.org/search?format=json&limit=1&countrycodes=cr&q={}",
            percent_encode(&query)
        );
        let response = client
            .get(&url)
            .header(
                "User-Agent",
                "lumon-desktop/0.1 (https://github.com/otnel/lumon-desktop)",
            )
            .timeout(Duration::from_secs(15))
            .send();
        let Ok(response) = response else {
            send_event(&tx, CloudEvent::Toast("Sin conexión para buscar la dirección.".to_string()));
            return;
        };
        if !response.status().is_success() {
            send_event(&tx, CloudEvent::Toast("No se pudo buscar la dirección.".to_string()));
            return;
        }
        let Ok(body) = response.json::<Value>() else {
            send_event(&tx, CloudEvent::Toast("Respuesta inválida del geocodificador.".to_string()));
            return;
        };
        let first = body.as_array().and_then(|a| a.first());
        let lat = first
            .and_then(|v| v.get("lat"))
            .and_then(Value::as_str)
            .and_then(|v| v.parse::<f32>().ok());
        let lng = first
            .and_then(|v| v.get("lon"))
            .and_then(Value::as_str)
            .and_then(|v| v.parse::<f32>().ok());
        let label = first
            .and_then(|v| v.get("display_name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        match (lat, lng) {
            (Some(lat), Some(lng)) => send_event(&tx, CloudEvent::GeocodeResult { lat, lng, label }),
            _ => send_event(
                &tx,
                CloudEvent::Toast("No encontramos esa dirección en Costa Rica.".to_string()),
            ),
        }
    });
}

/// Geocode the user's address/place input with OpenStreetMap Nominatim and
/// fill the location draft coordinates.
pub fn geocode_user_location(state: &mut State) {
    let query = state.location_draft.label.text.trim().to_string();
    if query.is_empty() {
        state.location_draft.error =
            Some("Ingresa una dirección o lugar antes de buscarlo.".to_string());
        return;
    }
    state.location_draft.error = None;
    let tx = state.cloud.tx.clone();
    thread::spawn(move || {
        let Ok(client) = http_client() else {
            send_event(&tx, CloudEvent::UserGeocodeError("No se pudo iniciar el cliente HTTP.".to_string()));
            return;
        };
        let url = format!(
            "https://nominatim.openstreetmap.org/search?format=json&limit=1&countrycodes=cr&q={}",
            percent_encode(&query)
        );
        let response = client
            .get(&url)
            .header(
                "User-Agent",
                "lumon-desktop/0.1 (https://github.com/otnel/lumon-desktop)",
            )
            .timeout(Duration::from_secs(15))
            .send();
        let Ok(response) = response else {
            send_event(&tx, CloudEvent::UserGeocodeError("Sin conexión para buscar la dirección.".to_string()));
            return;
        };
        if !response.status().is_success() {
            send_event(&tx, CloudEvent::UserGeocodeError("No se pudo buscar la dirección.".to_string()));
            return;
        }
        let Ok(body) = response.json::<Value>() else {
            send_event(&tx, CloudEvent::UserGeocodeError("Respuesta inválida del geocodificador.".to_string()));
            return;
        };
        let first = body.as_array().and_then(|a| a.first());
        let lat = first
            .and_then(|v| v.get("lat"))
            .and_then(Value::as_str)
            .and_then(|v| v.parse::<f32>().ok());
        let lng = first
            .and_then(|v| v.get("lon"))
            .and_then(Value::as_str)
            .and_then(|v| v.parse::<f32>().ok());
        let label = first
            .and_then(|v| v.get("display_name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        match (lat, lng) {
            (Some(lat), Some(lng)) => send_event(&tx, CloudEvent::UserGeocodeResult { lat, lng, label }),
            _ => send_event(
                &tx,
                CloudEvent::UserGeocodeError("No encontramos esa dirección en Costa Rica.".to_string()),
            ),
        }
    });
}

/// Ask the OS for location permission and read the current device location.
/// Windows uses the WinRT Geolocator (OS consent prompt); other targets return
/// an honest unavailable error.
pub fn request_device_location(state: &mut State) {
    state.location_draft.error = None;
    #[cfg(windows)]
    {
        let tx = state.cloud.tx.clone();
        thread::spawn(move || {
            use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator};
            let result = (|| -> Result<(f32, f32), String> {
                let locator = Geolocator::new()
                    .map_err(|e| format!("Geolocalización no disponible: {e}"))?;
                let access = Geolocator::RequestAccessAsync()
                    .and_then(|op| op.join())
                    .map_err(|e| format!("No se pudo pedir permiso de ubicación: {e}"))?;
                if access != GeolocationAccessStatus::Allowed {
                    return Err(
                        "Permiso de ubicación denegado. Actívalo en Configuración de Windows o escribe la dirección manualmente."
                            .to_string(),
                    );
                }
                let position = locator
                    .GetGeopositionAsync()
                    .and_then(|op| op.join())
                    .map_err(|e| format!("No se pudo obtener la ubicación: {e}"))?;
                let coordinate = position
                    .Coordinate()
                    .map_err(|e| format!("Coordenada inválida: {e}"))?;
                let lat = coordinate
                    .Latitude()
                    .map_err(|e| format!("Latitud inválida: {e}"))? as f32;
                let lng = coordinate
                    .Longitude()
                    .map_err(|e| format!("Longitud inválida: {e}"))? as f32;
                Ok((lat, lng))
            })();
            match result {
                Ok((lat, lng)) => send_event(&tx, CloudEvent::DeviceLocationResult { lat, lng }),
                Err(message) => send_event(&tx, CloudEvent::DeviceLocationError(message)),
            }
        });
    }
    #[cfg(not(windows))]
    {
        state.location_draft.error =
            Some("La ubicación del dispositivo no está disponible en esta plataforma.".to_string());
    }
}

/// Persist the edited business location to the Cloudflare Worker when it is a
/// cloud-loaded business. Local-only businesses stay local until API create exists.
pub fn push_business_update(state: &mut State) {
    if !state.cloud.enabled {
        return;
    }
    let Some(token) = state.cloud.token.clone() else {
        return;
    };
    let Some(idx) = crate::merchant::owned_business_index(state) else {
        return;
    };
    let Some(local) = idx
        .checked_sub(crate::catalog::SNAPSHOT_BUSINESSES.len())
        .and_then(|pos| state.merchant.local_businesses.get(pos))
    else {
        return;
    };
    let Some(business_id) = local.cloud_id.clone() else {
        return;
    };
    let base = state.cloud.base_url.clone();
    let tx = state.cloud.tx.clone();
    let name = local.name.clone();
    let address = local.address.clone();
    let lat = local.lat;
    let lng = local.lng;
    thread::spawn(move || {
        let Ok(client) = http_client() else {
            return;
        };
        let mut body = json!({
            "businessId": business_id,
            "name": name,
            "lat": lat,
            "lng": lng,
        });
        if !address.trim().is_empty() {
            body["line1"] = json!(address);
        }
        let envelope = json!({ "json": body });
        let result = client
            .post(format!("{base}/trpc/business.update"))
            .headers(auth_headers(Some(&token)))
            .header(CONTENT_TYPE, "application/json")
            .json(&envelope)
            .timeout(Duration::from_secs(20))
            .send();
        match result {
            Ok(response) if response.status().is_success() => {
                send_event(&tx, CloudEvent::Toast("Ubicación del negocio guardada.".to_string()));
            }
            Ok(response) => {
                let status = response.status().as_u16();
                let body = response.json::<Value>().unwrap_or(Value::Null);
                send_event(&tx, CloudEvent::Toast(error_message(status, &body)));
            }
            Err(_) => send_event(
                &tx,
                CloudEvent::Toast("No se pudo guardar la ubicación en el servidor.".to_string()),
            ),
        }
    });
}

pub fn on_open_url(s: &mut State, url: &str, _tx: &mut rune::Tx) {
    if url.starts_with("pymeshub://auth/google") {
        on_google_return(s, url);
    } else if url.starts_with("pymeshub://auth/desktop") {
        on_desktop_return(s, url);
    }
}

fn parse_google_return(url: &str) -> Option<(Option<String>, Option<String>)> {
    let rest = url.strip_prefix("pymeshub://auth/google")?;
    let query = rest.split('#').nth(1).unwrap_or_else(|| rest.trim_start_matches('?'));
    let mut ticket = None;
    let mut error = None;
    for pair in query.split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        let decoded = percent_decode(value);
        match key {
            "google_ticket" if decoded.len() >= 20 && decoded.len() <= 200 => {
                ticket = Some(decoded)
            }
            "google_error" => error = Some(decoded),
            _ => {}
        }
    }
    if error.is_some() || ticket.is_some() {
        Some((ticket, error))
    } else {
        None
    }
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((hi << 4) | lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn valid_cedula(value: &str) -> bool {
    auth_validate::valid_cedula(value)
}

fn random_attempt() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let mut seed = nanos ^ COUNTER.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut out = String::with_capacity(64);
    for _ in 0..8 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        out.push_str(&format!("{seed:016x}"));
    }
    out
}

/// Drain completed backend work into `State`. Called from the app poll hook.
pub fn poll(s: &mut State, tx: &mut rune::Tx) -> bool {
    if !s.cloud.enabled {
        return false;
    }
    let mut changed = false;
    loop {
        let Ok(event) = s.cloud.rx.try_recv() else {
            break;
        };
        changed = true;
        match event {
            CloudEvent::SignedIn {
                token,
                email,
                role,
                name,
            } => {
                s.cloud.token = Some(token.clone());
                s.cloud.busy = false;
                s.cloud.status = CloudStatus::Online;
                store_token(&token);
                crate::auth::apply_cloud_session(s, &email, role);
                if let Some(name) = name {
                    s.cloud_user_name = Some(name);
                }
                request_saved_address(s);
                if role == Role::Negocio {
                    request_merchant(s);
                }
                crate::toasts::push(
                    s,
                    tx,
                    "Sesión iniciada",
                    crate::toasts::ToastKind::Success,
                );
            }
            CloudEvent::NeedsVerify { email, notice } => {
                s.cloud.busy = false;
                s.auth.screen = crate::auth::Screen::Verify;
                s.auth.pending_email = Some(email.clone());
                s.auth.local_code = None;
                s.auth.notice = Some(notice);
                s.auth.error = None;
                s.auth.code.replace_text("");
            }
            CloudEvent::VerifySent { notice } => {
                s.cloud.busy = false;
                s.auth.notice = Some(notice);
                s.auth.error = None;
            }
            CloudEvent::AuthError(message) => {
                s.cloud.busy = false;
                s.cloud.status = CloudStatus::Error(message.clone());
                s.auth.error = Some(message);
                s.auth.notice = None;
            }
            CloudEvent::Providers(providers) => {
                s.cloud.providers = providers;
                s.cloud.providers_loaded = true;
                if s.auth.open {
                    s.auth.notice = None;
                }
            }
            CloudEvent::OpenUrl { url, notice } => {
                s.cloud.busy = false;
                s.auth.notice = Some(notice);
                if let Err(err) = tx.open_url(&url) {
                    s.auth.error = Some(format!("No se pudo abrir el navegador: {err}"));
                    s.auth.notice = None;
                }
            }
            CloudEvent::SessionExpired => {
                s.cloud.token = None;
                s.cloud.busy = false;
                if s.account.is_some() {
                    crate::auth::sign_out(s);
                    s.auth.notice = Some("Tu sesión expiró. Inicia sesión de nuevo.".to_string());
                }
            }
            CloudEvent::Connected { email, role, name } => {
                s.cloud.busy = false;
                s.cloud.status = CloudStatus::Online;
                if let Some(name) = name {
                    s.cloud_user_name = Some(name);
                }
                if let (Some(email), Some(role)) = (email, role)
                    && s.account.is_none()
                {
                    crate::auth::apply_cloud_session(s, &email, role);
                    crate::toasts::push(
                        s,
                        tx,
                        "Sesión conectada",
                        crate::toasts::ToastKind::Success,
                    );
                }
            }
            CloudEvent::CatalogSummary { products, businesses } => {
                s.cloud.last_catalog = Some((products, businesses));
            }
            CloudEvent::MerchantData { business, products } => {
                s.cloud.merchant_loaded = true;
                let Some(email) = s.account.as_ref().map(|a| a.email.clone()) else {
                    continue;
                };
                let Some(biz) = business else {
                    continue;
                };
                let existing = s
                    .merchant
                    .local_businesses
                    .iter()
                    .position(|b| {
                        b.owner_email == email
                            && (b.cloud_id.as_deref() == Some(biz.cloud_id.as_str())
                                || b.name == biz.name)
                    });
                let pos = if let Some(pos) = existing {
                    if let Some(local) = s.merchant.local_businesses.get_mut(pos) {
                        local.cloud_id = Some(biz.cloud_id);
                        local.name = biz.name;
                        local.category = biz.category;
                        local.address = biz.address;
                        local.prep_minutes = biz.prep_minutes;
                        local.paused = biz.paused;
                        local.rating_avg = biz.rating_avg;
                        local.rating_count = biz.rating_count;
                        if biz.lat != 0.0 {
                            local.lat = biz.lat;
                        }
                        if biz.lng != 0.0 {
                            local.lng = biz.lng;
                        }
                        local.image_url = biz.image_url.clone();
                    }
                    pos
                } else {
                    let id = s.merchant.next_business_id.max(1);
                    s.merchant.next_business_id = id + 1;
                    s.merchant.local_businesses.push(crate::merchant::LocalBusiness {
                        id,
                        owner_email: email,
                        cloud_id: Some(biz.cloud_id),
                        name: biz.name,
                        category: biz.category,
                        address: biz.address,
                        prep_minutes: biz.prep_minutes,
                        paused: biz.paused,
                        rating_avg: biz.rating_avg,
                        rating_count: biz.rating_count,
                        lat: biz.lat,
                        lng: biz.lng,
                        image_url: biz.image_url.clone(),
                    });
                    s.merchant.local_businesses.len() - 1
                };
                let biz_idx = crate::catalog::SNAPSHOT_BUSINESSES.len() + pos;
                s.negocio_business = biz_idx;
                crate::merchant::ensure_hours(s, biz_idx);
                if !biz.hours.is_empty() {
                    for (day, open, from, to) in biz.hours {
                        if let Some(row) = s
                            .merchant
                            .hours
                            .iter_mut()
                            .find(|h| h.business_idx == biz_idx && h.day == day)
                        {
                            row.open = open;
                            row.from = from;
                            row.to = to;
                        }
                    }
                }
                if !biz.categories.is_empty() {
                    s.merchant
                        .categories
                        .retain(|c| c.business_idx != biz_idx);
                    for name in biz.categories {
                        let id = s.merchant.next_category_id.max(1);
                        s.merchant.next_category_id = id + 1;
                        s.merchant.categories.push(crate::merchant::MerchantCategory {
                            id,
                            business_idx: biz_idx,
                            name,
                        });
                    }
                }
                if !biz.promotions.is_empty() {
                    s.merchant
                        .promotions
                        .retain(|p| p.business_idx != biz_idx);
                    for promo in biz.promotions {
                        let kind = crate::merchant::PromoKind::from_code(&promo.kind)
                            .unwrap_or(crate::merchant::PromoKind::Percent);
                        let id = s.merchant.next_promo_id.max(1);
                        s.merchant.next_promo_id = id + 1;
                        s.merchant.promotions.push(crate::merchant::MerchantPromotion {
                            id,
                            business_idx: biz_idx,
                            code: promo.code,
                            kind,
                            value: promo.value,
                            min_order: promo.min_order,
                            active: promo.active,
                        });
                    }
                }
                if !biz.team.is_empty() {
                    s.merchant.team.retain(|m| m.business_idx != biz_idx);
                    for member in biz.team {
                        let role = match member.role.as_str() {
                            "OWNER" => crate::merchant::TeamRole::Owner,
                            "MANAGER" => crate::merchant::TeamRole::Manager,
                            _ => crate::merchant::TeamRole::Staff,
                        };
                        let id = s.merchant.next_team_id.max(1);
                        s.merchant.next_team_id = id + 1;
                        s.merchant.team.push(crate::merchant::TeamMember {
                            id,
                            business_idx: biz_idx,
                            name: member.name,
                            role,
                            active: member.active,
                        });
                    }
                }
                let has_local = s
                    .merchant
                    .products
                    .iter()
                    .any(|p| p.business_idx == biz_idx);
                if !has_local && !products.is_empty() {
                    for p in products {
                        let id = s.merchant.next_id.max(1);
                        s.merchant.next_id = id + 1;
                        s.merchant.products.push(crate::merchant::MerchantProduct {
                            id,
                            business_idx: biz_idx,
                            name: p.name,
                            description: p.description,
                            category: p.category,
                            price: p.price,
                            available: p.available,
                            sku: p.sku,
                            track_stock: p.track_stock,
                            stock: p.stock,
                            featured: p.featured,
                            image_url: p.image_url,
                        });
                    }
                }
                crate::merchant::sync_catalog(s);
                if s.role == crate::Role::Negocio {
                    s.selected = 0;
                    crate::toasts::push(
                        s,
                        tx,
                        "Negocio y catálogo cargados",
                        crate::toasts::ToastKind::Success,
                    );
                }
            }
            CloudEvent::MerchantOrders(orders) => {
                s.cloud.merchant_orders = orders;
            }
            CloudEvent::MerchantReviews(reviews) => {
                s.cloud.merchant_reviews = reviews;
            }
            CloudEvent::RemoteImage {
                key,
                bytes,
                scaled,
            } => {
                if let Some(photos) = s.photos.as_mut() {
                    photos.load_remote(&key, bytes, scaled);
                }
            }
            CloudEvent::UserGeocodeResult { lat, lng, label } => {
                s.location_draft.lat.replace_text(format!("{lat:.6}"));
                s.location_draft.lng.replace_text(format!("{lng:.6}"));
                if s.location_draft.label.text.trim().is_empty() && !label.trim().is_empty() {
                    s.location_draft.label.replace_text(
                        label.split(',').take(2).collect::<Vec<_>>().join(","),
                    );
                }
                s.location_draft.error = None;
                crate::toasts::push(
                    s,
                    tx,
                    "Ubicación encontrada",
                    crate::toasts::ToastKind::Success,
                );
            }
            CloudEvent::UserGeocodeError(message) => {
                s.location_draft.error = Some(message);
            }
            CloudEvent::DeviceLocationResult { lat, lng } => {
                s.location_draft.lat.replace_text(format!("{lat:.6}"));
                s.location_draft.lng.replace_text(format!("{lng:.6}"));
                if s.location_draft.label.text.trim().is_empty() {
                    s.location_draft.label.replace_text("Mi ubicación");
                }
                s.location_draft.error = None;
                crate::toasts::push(
                    s,
                    tx,
                    "Ubicación del dispositivo obtenida",
                    crate::toasts::ToastKind::Success,
                );
            }
            CloudEvent::SavedAddress { label, lat, lng } => {
                if s.user_location.is_none() && crate::location::valid_coords(lat, lng) {
                    s.user_location = Some(crate::location::UserLocation { label, lat, lng });
                }
            }
            CloudEvent::DeviceLocationError(message) => {
                s.location_draft.error = Some(message);
            }
            CloudEvent::GeocodeResult { lat, lng, label } => {
                s.merchant
                    .business_draft
                    .lat
                    .replace_text(format!("{lat:.6}"));
                s.merchant
                    .business_draft
                    .lng
                    .replace_text(format!("{lng:.6}"));
                s.merchant.business_draft.error = None;
                s.merchant.map_center = Some((lat, lng));
                s.merchant.map_pan = (0.0, 0.0);
                crate::cloud::ensure_map(s);
                crate::toasts::push(
                    s,
                    tx,
                    if label.is_empty() {
                        "Ubicación encontrada".to_string()
                    } else {
                        format!("Ubicación: {}", label.split(',').take(2).collect::<Vec<_>>().join(","))
                    },
                    crate::toasts::ToastKind::Success,
                );
            }
            CloudEvent::Toast(message) => {
                crate::toasts::push(s, tx, message, crate::toasts::ToastKind::Info);
            }
        }
    }
    if s.cloud.busy {
        tx.wake_after(Duration::from_millis(120));
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_google_deep_link_ticket_and_errors() {
        let (ticket, error) =
            parse_google_return("pymeshub://auth/google#google_ticket=abc12345678901234567890")
                .expect("ticket");
        assert_eq!(ticket.as_deref(), Some("abc12345678901234567890"));
        assert!(error.is_none());

        let (ticket, error) =
            parse_google_return("pymeshub://auth/google?google_error=cancelled").expect("error");
        assert!(ticket.is_none());
        assert_eq!(error.as_deref(), Some("cancelled"));

        assert!(parse_google_return("pymeshub://auth/other#google_ticket=x").is_none());
        assert!(parse_google_return("pymeshub://auth/google").is_none());
    }

    #[test]
    fn parses_desktop_handoff_ticket_and_errors() {
        let (ticket, error) =
            parse_desktop_return("pymeshub://auth/desktop?ticket=abc12345678901234567890")
                .expect("ticket");
        assert_eq!(ticket.as_deref(), Some("abc12345678901234567890"));
        assert!(error.is_none());

        let (ticket, error) =
            parse_desktop_return("pymeshub://auth/desktop?desktop_error=not_signed_in")
                .expect("error");
        assert!(ticket.is_none());
        assert_eq!(error.as_deref(), Some("not_signed_in"));
        assert!(desktop_error_message("not_signed_in").contains("navegador"));
        assert!(desktop_error_message("apple_unavailable").contains("Apple"));

        assert!(parse_desktop_return("pymeshub://auth/desktop").is_none());
        assert!(parse_desktop_return("pymeshub://auth/google?ticket=x").is_none());
    }

    #[test]
    fn validates_costa_rican_cedula_forms() {
        assert!(valid_cedula("1-0260-0953"));
        assert!(valid_cedula("102600953"));
        assert!(!valid_cedula("02600953"));
        assert!(!valid_cedula("1-0260-095"));
        assert!(!valid_cedula("abc"));
    }

    #[test]
    fn maps_backend_account_types_to_roles() {
        assert_eq!(role_from_account_type(Some("customer"), Role::Negocio), Role::Cliente);
        assert_eq!(role_from_account_type(Some("business"), Role::Cliente), Role::Negocio);
        assert_eq!(role_from_account_type(Some("courier"), Role::Cliente), Role::CourierAdmin);
        assert_eq!(role_from_account_type(None, Role::Negocio), Role::Negocio);
    }

    #[test]
    fn encodes_trpc_superjson_input() {
        let encoded = percent_encode(r#"{"json":{"q":"panadería"}}"#);
        assert!(encoded.starts_with("%7B%22json%22"));
        assert!(encoded.contains("panader%C3%ADa"));
        assert_eq!(percent_decode(&encoded), r#"{"json":{"q":"panadería"}}"#);
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;

    #[test]
    #[ignore = "network: probes production Cloudflare API"]
    fn live_production_health_and_auth_capabilities() {
        let client = http_client().expect("TLS client");
        let (status, body) = get_json(&client, "https://api.pymeshub.lat/health", None)
            .expect("health request");
        assert_eq!(status, 200);
        assert_eq!(body.get("ok").and_then(Value::as_bool), Some(true));
        let providers = trpc_query(&client, "https://api.pymeshub.lat", None, "auth.providers", None)
            .expect("auth.providers");
        assert!(providers.get("google").and_then(Value::as_bool).is_some());
        let (status, passkey) = get_json(
            &client,
            "https://api.pymeshub.lat/auth/passkey/capabilities",
            None,
        )
        .expect("passkey capabilities");
        assert_eq!(status, 200);
        assert!(passkey.get("rpID").and_then(Value::as_str).is_some());
    }
}
