//! LUMON API bridge.
//!
//! Talks to the LUMON API (`api.pymeshub.lat` by default, override with
//! `LUMON_API_URL`). Authentication uses the API's auth routes plus its
//! Apple/Google/passkey routes; data uses its JSON RPC endpoint with the same
//! superjson wire envelope as the web and mobile clients.
//!
//! All network work runs on worker threads; the UI thread only drains results in
//! `cloud::poll`. No secrets are embedded or logged. On Windows the bearer
//! token is stored in Credential Manager (encrypted by the OS); non-Windows
//! development builds keep it in the user config directory.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Once, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reqwest::blocking::Client;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue};
use serde_json::{Value, json};

use crate::Role;
use crate::State;
use crate::auth_validate;
use crate::shop::{
    Fulfillment, Payment, PrepareCheckoutRequest, PreparedCheckout, RemoteOrderItem,
    RemoteOrderRequest,
};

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
    SignInLimited(Option<u64>),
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
    LiveCatalog {
        generation: u64,
        businesses: Vec<crate::catalog::RemoteBusinessInput>,
        products: Vec<crate::catalog::RemoteProductInput>,
        next_cursor: Option<String>,
    },
    CachedCatalog {
        generation: u64,
        businesses: Vec<crate::catalog::RemoteBusinessInput>,
        products: Vec<crate::catalog::RemoteProductInput>,
    },
    CatalogSearchResults {
        generation: u64,
        query: String,
        businesses: Vec<crate::catalog::RemoteBusinessInput>,
        products: Vec<crate::catalog::RemoteProductInput>,
        next_cursor: Option<String>,
    },
    CatalogSearchUnavailable {
        generation: u64,
    },
    CatalogUnavailable,
    PromotionOffers(Vec<DiscoveryOffer>),
    Personalization {
        learning_enabled: bool,
        product_ids: Vec<String>,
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
    TileFailed {
        key: String,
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
    UserReverseGeocodeResult {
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
    CheckoutPrepared(PreparedCheckout),
    CheckoutFailed(String),
    OrderPlaced {
        reference: String,
        total: i64,
        subtotal: i64,
        fee: i64,
        service_fee: i64,
    },
    OrderFailed {
        message: String,
        proof_id: Option<String>,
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

/// Discovery-only promotion cards shown inside commercial surfaces (never in
/// checkout, search results or operational profiles).
#[derive(Default, Clone, Debug)]
pub struct DiscoveryState {
    pub offers: Vec<DiscoveryOffer>,
}

#[derive(Clone, Debug)]
pub struct DiscoveryOffer {
    pub id: String,
    pub code: String,
    pub kind: String,
    pub value: i64,
    pub currency: String,
    pub min_order_minor: Option<i64>,
    pub description: Option<String>,
    pub business_id: String,
    pub business_idx: Option<usize>,
    pub business_name: String,
    pub image_url: Option<String>,
}

pub(crate) fn absolute_media_url(base: &str, raw: &str) -> Option<String> {
    media_url(base, raw)
}

fn fetch_promotion_offers(
    client: &Client,
    base: &str,
    origin: Option<(f32, f32)>,
    tx: &Sender<CloudEvent>,
) {
    let mut input = json!({ "limit": 10 });
    if let Some((lat, lng)) = origin {
        input["lat"] = json!(lat);
        input["lng"] = json!(lng);
    }
    let Ok(value) = trpc_query(client, base, None, "catalog.promotionDiscovery", Some(&input))
    else {
        return;
    };
    let Some(items) = value.get("items").and_then(Value::as_array) else {
        return;
    };
    let mut offers = Vec::new();
    let mut images = Vec::new();
    for item in items {
        let id = item.get("id").and_then(Value::as_str).unwrap_or("").trim();
        let code = item.get("code").and_then(Value::as_str).unwrap_or("").trim();
        if id.is_empty() || code.is_empty() {
            continue;
        }
        let business = &item["business"];
        let business_id = business.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let business_name = business.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let art = &item["art"];
        let image_url = if art.get("kind").and_then(Value::as_str) == Some("photo") {
            art.get("imageUrl")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|url| !url.is_empty())
                .map(str::to_string)
        } else {
            None
        };
        if let Some(url) = &image_url {
            images.push(url.clone());
        }
        offers.push(DiscoveryOffer {
            id: id.to_string(),
            code: code.to_string(),
            kind: item.get("kind").and_then(Value::as_str).unwrap_or("").to_string(),
            value: item.get("value").and_then(Value::as_i64).unwrap_or(0),
            currency: item.get("currency").and_then(Value::as_str).unwrap_or("CRC").to_string(),
            min_order_minor: item.get("minOrderMinor").and_then(Value::as_i64),
            description: item
                .get("description")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_string),
            business_id,
            business_idx: None,
            business_name,
            image_url,
        });
    }
    if !offers.is_empty() {
        send_event(tx, CloudEvent::PromotionOffers(offers));
    }
    if !images.is_empty() {
        download_images(client, base, None, tx, &images, 10);
    }
}

/// Passive footer under discovery lists. It only reports loading/empty state
/// here; catalog pagination controls remain owned by the calling surface.
pub fn discovery_footer(s: &State, _t: &crate::theme::Tokens) -> rune::El {
    if s.cloud.catalog_loading {
        rune::text("Cargando catálogo…")
            .key("discovery-footer-loading")
            .font(crate::theme::CAPTION)
            .color(_t.text_secondary)
    } else {
        rune::el().key("discovery-footer")
    }
}

pub struct CloudState {
    pub enabled: bool,
    pub base_url: String,
    pub token: Option<String>,
    pub status: CloudStatus,
    pub busy: bool,
    pub sign_in_retry_at: Option<Instant>,
    pub providers: Providers,
    pub providers_loaded: bool,
    pub google_attempt: Option<String>,
    pub desktop_attempt: Option<String>,
    pub last_catalog: Option<(usize, usize)>,
    /// Public promotion cards discovered from `catalog.promotionDiscovery`.
    pub discovery: DiscoveryState,
    pub catalog_loaded: bool,
    pub catalog_loading: bool,
    /// Incremented for every new catalog request; responses from older
    /// generations are discarded (debounce/cancellation).
    pub catalog_generation: u64,
    pub catalog_cursor: Option<String>,
    pub catalog_page_loading: bool,
    pub catalog_businesses: Vec<crate::catalog::RemoteBusinessInput>,
    pub catalog_products: Vec<crate::catalog::RemoteProductInput>,
    /// Server-side catalog search state. Inputs are debounced, older
    /// generations are discarded, and results page through `products.list`
    /// cursors independently from the base catalog feed.
    pub catalog_search_generation: u64,
    pub catalog_search_scheduled: Option<String>,
    pub catalog_search_debounce: Option<Instant>,
    pub catalog_search_query: Option<String>,
    pub catalog_search_active: Option<String>,
    pub catalog_search_ids: Vec<String>,
    pub catalog_search_cursor: Option<String>,
    pub catalog_search_loading: bool,
    pub personalization_loaded: bool,
    pub personalization_loading: bool,
    pub recommendations: Vec<String>,
    pub merchant_loaded: bool,
    pub merchant_orders: Vec<CloudOrderData>,
    pub merchant_reviews: Vec<CloudReviewData>,
    pub map_tile_key: Option<(String, i32, i32, i32, i32, u8)>,
    pub requested_tiles: HashSet<String>,
    /// Tile keys required by the current viewport. Stale arrivals are ignored.
    pub active_tiles: HashSet<String>,
    /// Per-tile retry deadline. A failed tile never pauses unrelated tiles.
    pub tile_failures: HashMap<String, Instant>,
    /// Number of tile jobs currently queued or in flight (drives 16 ms wakes).
    pub tile_inflight: usize,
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
            sign_in_retry_at: None,
            providers: Providers::default(),
            providers_loaded: false,
            google_attempt: None,
            desktop_attempt: None,
            last_catalog: None,
            discovery: DiscoveryState::default(),
            catalog_loaded: false,
            catalog_loading: false,
            catalog_generation: 0,
            catalog_cursor: None,
            catalog_page_loading: false,
            catalog_businesses: Vec::new(),
            catalog_products: Vec::new(),
            catalog_search_generation: 0,
            catalog_search_scheduled: None,
            catalog_search_debounce: None,
            catalog_search_query: None,
            catalog_search_active: None,
            catalog_search_ids: Vec::new(),
            catalog_search_cursor: None,
            catalog_search_loading: false,
            personalization_loaded: false,
            personalization_loading: false,
            recommendations: Vec::new(),
            merchant_loaded: false,
            merchant_orders: Vec::new(),
            merchant_reviews: Vec::new(),
            map_tile_key: None,
            requested_tiles: HashSet::new(),
            active_tiles: HashSet::new(),
            tile_failures: HashMap::new(),
            tile_inflight: 0,
            rx,
            tx,
        }
    }
}

/// Public LUMON API base URL (default production; `LUMON_API_URL` only in debug builds).
pub(crate) fn api_base_url() -> String {
    if let Some(url) = crate::dev_env::var("LUMON_API_URL") {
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
        if let Some(url) = crate::dev_env::var("LUMON_API_URL") {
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

/// Windows Credential Manager entry for the API bearer token.
///
/// The token is encrypted by the OS with the signed-in user's credentials and
/// never written to `%APPDATA%` in plaintext. `cloud-token.txt` is only read
/// once to migrate an older install, then deleted.
#[cfg(windows)]
const KEYRING_SERVICE: &str = "lat.pymeshub.desktop";
#[cfg(windows)]
const KEYRING_ACCOUNT: &str = "api-bearer";

#[cfg(windows)]
fn credential_entry() -> Option<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT).ok()
}

fn read_plaintext_token() -> Option<String> {
    let path = token_path()?;
    let text = fs::read_to_string(path).ok()?;
    let token = text.trim().to_string();
    if token.is_empty() { None } else { Some(token) }
}

fn remove_plaintext_token() {
    if let Some(path) = token_path() {
        let _ = fs::remove_file(path);
    }
}

fn read_token() -> Option<String> {
    #[cfg(windows)]
    {
        if let Some(entry) = credential_entry() {
            if let Ok(stored) = entry.get_password() {
                let token = stored.trim().to_string();
                if !token.is_empty() {
                    // Clean up any legacy file even when the credential exists.
                    remove_plaintext_token();
                    return Some(token);
                }
            }
        }
        // One-time migration from the legacy plaintext file. If storing in the
        // Credential Manager fails, keep the file so the next launch can retry.
        let token = read_plaintext_token()?;
        if let Some(entry) = credential_entry() {
            if entry.set_password(&token).is_ok() {
                remove_plaintext_token();
            }
        }
        return Some(token);
    }
    #[cfg(not(windows))]
    {
        read_plaintext_token()
    }
}

pub fn store_token(token: &str) {
    let token = token.trim();
    if token.is_empty() {
        return;
    }
    #[cfg(windows)]
    {
        // Session-only fallback when the OS store is unavailable: the token
        // stays in memory and no plaintext copy is written.
        if let Some(entry) = credential_entry() {
            let _ = entry.set_password(token);
        }
        remove_plaintext_token();
    }
    #[cfg(not(windows))]
    {
        if let Some(path) = token_path() {
            if let Some(dir) = path.parent() {
                let _ = fs::create_dir_all(dir);
            }
            let _ = fs::write(path, format!("{token}\n").as_bytes());
        }
    }
}

pub fn clear_token() {
    #[cfg(windows)]
    if let Some(entry) = credential_entry() {
        let _ = entry.delete_credential();
    }
    remove_plaintext_token();
}

/// Best-effort server-side sign-out; local token/session are cleared regardless.
pub fn sign_out(state: &mut State) {
    if !state.cloud.enabled {
        return;
    }
    // Retire the previous session's event queue, including in-flight merchant reads.
    (state.cloud.tx, state.cloud.rx) = mpsc::channel();
    state.cloud.merchant_loaded = false;
    state.cloud.merchant_orders.clear();
    state.cloud.merchant_reviews.clear();
    state.cloud.requested_tiles.clear();
    state.cloud.map_tile_key = None;
    state.cloud.tile_inflight = 0;
    state.cloud.busy = false;
    state.cloud_user_name = None;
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
pub(crate) fn install_tls() {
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
    if status == 429 {
        return "Demasiados intentos. Espera antes de volver a intentarlo.".into();
    }
    if body.get("code").and_then(Value::as_str) == Some("INVALID_EMAIL_OR_PASSWORD")
        || body.get("message").and_then(Value::as_str) == Some("Invalid email or password")
    {
        return "Correo o contraseña incorrectos. Usa Mostrar para comprobar tu contraseña.".into();
    }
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
    post_json_with_retry(client, url, token, body, &mut None)
}

fn post_json_with_retry(
    client: &Client,
    url: &str,
    token: Option<&str>,
    body: &Value,
    retry: &mut Option<u64>,
) -> Result<(u16, Value, Option<String>), String> {
    let response = client
        .post(url)
        .headers(auth_headers(token))
        .header(CONTENT_TYPE, "application/json")
        .json(body)
        .send()
        .map_err(|err| format!("Sin conexión con el servidor: {err}"))?;
    let status = response.status().as_u16();
    if status == 429 {
        *retry = ["retry-after", "x-retry-after"].iter()
            .find_map(|h| response.headers().get(*h)?.to_str().ok()?.trim().parse::<u64>().ok())
            .filter(|seconds| *seconds > 0);
    }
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
    token: Option<&str>,
    tx: &Sender<CloudEvent>,
    urls: &[String],
    limit: usize,
) {
    let mut seen: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    for raw in urls {
        if seen.len() >= limit {
            break;
        }
        let Some(url) = media_url(base, raw) else {
            continue;
        };
        if seen.contains(&url) {
            continue;
        }
        seen.push(url.clone());
        if let Some(bytes) = crate::catalog_cache::read_image(&url) {
            send_event(
                tx,
                CloudEvent::RemoteImage {
                    key: url,
                    bytes,
                    scaled: true,
                },
            );
        } else {
            pending.push(url);
        }
    }
    if pending.is_empty() {
        return;
    }
    let workers = 32.min(pending.len()).max(1);
    let chunk = pending.len().div_ceil(workers);
    std::thread::scope(|scope| {
        for slice in pending.chunks(chunk) {
            let client = client.clone();
            let token = token.map(str::to_string);
            let tx = tx.clone();
            scope.spawn(move || {
                for url in slice {
                    let result = client
                        .get(url)
                        .headers(auth_headers(token.as_deref()))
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
                    crate::catalog_cache::write_image(url, &bytes);
                    send_event(
                        &tx,
                        CloudEvent::RemoteImage {
                            key: url.clone(),
                            bytes: bytes.to_vec(),
                            scaled: true,
                        },
                    );
                }
            });
        }
    });
}

/// Warm the media cache without emitting UI events, so image transfer can
/// overlap catalog detail requests and the first catalog render has pictures.
fn prefetch_images(
    client: &Client,
    base: &str,
    token: Option<&str>,
    urls: &[String],
    limit: usize,
) {
    let mut seen: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    for raw in urls {
        if seen.len() >= limit {
            break;
        }
        let Some(url) = media_url(base, raw) else {
            continue;
        };
        if seen.contains(&url) {
            continue;
        }
        seen.push(url.clone());
        if crate::catalog_cache::read_image(&url).is_none() {
            pending.push(url);
        }
    }
    if pending.is_empty() {
        return;
    }
    let workers = 32.min(pending.len()).max(1);
    let chunk = pending.len().div_ceil(workers);
    std::thread::scope(|scope| {
        for slice in pending.chunks(chunk) {
            let client = client.clone();
            let token = token.map(str::to_string);
            scope.spawn(move || {
                for url in slice {
                    let result = client
                        .get(url)
                        .headers(auth_headers(token.as_deref()))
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
                    crate::catalog_cache::write_image(url, &bytes);
                }
            });
        }
    });
}

fn send_cached_media_events(urls: &[String], tx: &Sender<CloudEvent>) {
    let mut seen: Vec<String> = Vec::new();
    for url in urls {
        if seen.len() >= 160 {
            break;
        }
        if url.trim().is_empty() || seen.contains(url) {
            continue;
        }
        seen.push(url.clone());
        if let Some(bytes) = crate::catalog_cache::read_image(url) {
            send_event(
                tx,
                CloudEvent::RemoteImage {
                    key: url.clone(),
                    bytes,
                    scaled: true,
                },
            );
        }
    }
}

fn catalog_image_urls(
    businesses: &[crate::catalog::RemoteBusinessInput],
    products: &[crate::catalog::RemoteProductInput],
) -> Vec<String> {
    let mut urls = Vec::new();
    for business in businesses {
        if let Some(url) = business.image_url.as_ref() {
            urls.push(url.clone());
        }
    }
    for product in products {
        if let Some(url) = product.image_url.as_ref() {
            urls.push(url.clone());
        }
    }
    urls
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
        .find(|m| m.get("role").and_then(Value::as_str) == Some("OWNER"))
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
                if item.get("businessId").and_then(Value::as_str).is_some_and(|id| id != business_id) {
                    continue;
                }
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
    download_images(client, base, Some(token), tx, &all_urls, 28);
}

/// Read the signed-in account's default saved address from the LUMON API and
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

fn request_live_catalog(state: &mut State) {
    if state.cloud.catalog_loaded || state.cloud.catalog_loading {
        return;
    }
    let token = state.cloud.token.clone();
    let base = state.cloud.base_url.clone();
    let tx = state.cloud.tx.clone();
    state.cloud.catalog_loading = true;
    state.cloud.catalog_cursor = None;
    state.cloud.catalog_page_loading = false;
    state.cloud.catalog_businesses.clear();
    state.cloud.catalog_products.clear();
    let generation = state.cloud.catalog_generation.wrapping_add(1);
    state.cloud.catalog_generation = generation;
    thread::spawn(move || {
        let loaded = http_client()
            .map(|client| {
                fetch_live_catalog(
                    &client,
                    &base,
                    token.as_deref(),
                    &tx,
                    None,
                    1,
                    generation,
                )
            })
            .unwrap_or(false);
        if !loaded {
            send_event(&tx, CloudEvent::CatalogUnavailable);
        }
    });
}

/// Loads opt-in personalization preferences and recommendations for the signed-in account.
pub fn request_personalization_state(state: &mut State) {
    if state.cloud.personalization_loading {
        return;
    }
    let Some(token) = state.cloud.token.clone() else {
        return;
    };
    let base = state.cloud.base_url.clone();
    let tx = state.cloud.tx.clone();
    state.cloud.personalization_loading = true;
    thread::spawn(move || {
        let Ok(client) = http_client() else {
            send_event(&tx, CloudEvent::Personalization { learning_enabled: false, product_ids: Vec::new() });
            return;
        };
        let prefs = trpc_query(&client, &base, Some(&token), "recommendations.preferences.get", None);
        let enabled = prefs.as_ref().ok().and_then(|value| value.get("learningEnabled").and_then(Value::as_bool)).unwrap_or(false);
        let product_ids = if enabled {
            trpc_query(&client, &base, Some(&token), "recommendations.forMe", None)
                .ok()
                .and_then(|value| value.get("productIds").and_then(Value::as_array).map(|items| items.iter().filter_map(Value::as_str).map(str::to_string).collect()))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        send_event(&tx, CloudEvent::Personalization { learning_enabled: enabled, product_ids });
    });
}

/// Opt-in / opt-out action for Ajustes. Updates local consent immediately and
/// syncs the account preference (and clears events on opt-out).
pub fn set_personalization_learning(state: &mut State, enabled: bool) {
    state.personalization.set_learning(enabled);
    if !enabled {
        state.cloud.recommendations.clear();
    }
    let Some(token) = state.cloud.token.clone() else {
        return;
    };
    let base = state.cloud.base_url.clone();
    let tx = state.cloud.tx.clone();
    thread::spawn(move || {
        if let Ok(client) = http_client() {
            let _ = trpc_mutate_value(&client, &base, Some(&token), "recommendations.preferences.set", Some(&json!({ "learningEnabled": enabled })));
        }
        let _ = tx.send(CloudEvent::Personalization { learning_enabled: enabled, product_ids: Vec::new() });
    });
}

/// Records one opt-in interaction locally (deduplicated, 90-day retention) and
/// sends it to `recommendations.feedback` when signed in with consent enabled.
pub fn record_personalization_feedback(
    state: &mut State,
    product_idx: usize,
    kind: crate::personalization::InteractionKind,
) {
    if !state.personalization.learning_enabled || state.cloud.token.is_none() {
        return;
    }
    let Some((product_id, _)) = crate::catalog::remote_product(product_idx) else {
        return;
    };
    let Some(account) = state.account.as_ref().map(|session| session.email.clone()) else {
        return;
    };
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis() as u64)
        .unwrap_or(0);
    let request_id = format!("{}-{product_id}-{now_ms}", kind_slug(kind));
    let event = crate::personalization::InteractionEvent {
        account,
        request_id: request_id.clone(),
        product_id: product_id.clone(),
        kind,
        occurred_at: now_ms / 1000,
    };
    if !state.personalization.record(event, now_ms / 1000) {
        return;
    }
    let token = state.cloud.token.clone();
    let base = state.cloud.base_url.clone();
    thread::spawn(move || {
        let Some(token) = token else { return };
        let Ok(client) = http_client() else { return };
        let _ = trpc_mutate_value(
            &client,
            &base,
            Some(&token),
            "recommendations.feedback",
            Some(&json!({
                "requestId": request_id,
                "productId": product_id,
                "kind": kind_slug(kind),
            })),
        );
    });
}

fn kind_slug(kind: crate::personalization::InteractionKind) -> &'static str {
    use crate::personalization::InteractionKind;
    match kind {
        InteractionKind::View => "view",
        InteractionKind::Search => "search",
        InteractionKind::Favorite => "favorite",
        InteractionKind::AddToCart => "add_to_cart",
    }
}

/// Deletes learned personalization data for the account and revokes consent.
pub fn clear_personalization_data(state: &mut State) {
    state.personalization.set_learning(false);
    state.cloud.recommendations.clear();
    let Some(token) = state.cloud.token.clone() else {
        return;
    };
    let base = state.cloud.base_url.clone();
    let tx = state.cloud.tx.clone();
    thread::spawn(move || {
        if let Ok(client) = http_client() {
            let _ = trpc_mutate_value(&client, &base, Some(&token), "recommendations.data.clear", Some(&json!({})));
        }
        let _ = tx.send(CloudEvent::Personalization { learning_enabled: false, product_ids: Vec::new() });
    });
}

/// Debounced search/filter change: cancels an in-flight page request by
/// advancing the generation, then asks for the next catalog page if available.
const CATALOG_SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);
const CATALOG_SEARCH_PAGE_SIZE: usize = 50;

/// Schedules a debounced server search. Repeated calls for the same query
/// (filters, submit) do not restart the timer; a new query cancels any
/// in-flight search generation immediately.
fn schedule_catalog_search(state: &mut State, query: String) {
    let cloud = &mut state.cloud;
    if cloud.catalog_search_active.as_deref() == Some(query.as_str())
        || cloud.catalog_search_scheduled.as_deref() == Some(query.as_str())
        || (cloud.catalog_search_loading
            && cloud.catalog_search_query.as_deref() == Some(query.as_str()))
    {
        return;
    }
    cloud.catalog_search_generation = cloud.catalog_search_generation.wrapping_add(1);
    cloud.catalog_search_scheduled = Some(query);
    cloud.catalog_search_debounce = Instant::now().checked_add(CATALOG_SEARCH_DEBOUNCE);
    cloud.catalog_search_query = None;
    cloud.catalog_search_active = None;
    cloud.catalog_search_ids.clear();
    cloud.catalog_search_cursor = None;
    cloud.catalog_search_loading = false;
}

fn cancel_catalog_search(state: &mut State) {
    let cloud = &mut state.cloud;
    cloud.catalog_search_scheduled = None;
    cloud.catalog_search_debounce = None;
    cloud.catalog_search_query = None;
    cloud.catalog_search_generation = cloud.catalog_search_generation.wrapping_add(1);
    cloud.catalog_search_active = None;
    cloud.catalog_search_ids.clear();
    cloud.catalog_search_cursor = None;
    cloud.catalog_search_loading = false;
}

fn start_catalog_search(state: &mut State, query: String) {
    let token = state.cloud.token.clone();
    let base = state.cloud.base_url.clone();
    let tx = state.cloud.tx.clone();
    let generation = state.cloud.catalog_search_generation;
    state.cloud.catalog_search_query = Some(query.clone());
    state.cloud.catalog_search_active = None;
    state.cloud.catalog_search_ids.clear();
    state.cloud.catalog_search_cursor = None;
    state.cloud.catalog_search_loading = true;
    thread::spawn(move || {
        let loaded = http_client()
            .map(|client| {
                fetch_catalog_search_page(
                    &client,
                    &base,
                    token.as_deref(),
                    &tx,
                    &query,
                    None,
                    generation,
                )
            })
            .unwrap_or(false);
        if !loaded {
            send_event(&tx, CloudEvent::CatalogSearchUnavailable { generation });
        }
    });
}

fn request_next_catalog_search_page(state: &mut State) {
    if state.cloud.catalog_search_loading {
        return;
    }
    let query = state.search.text.trim().to_owned();
    if query.is_empty() || state.cloud.catalog_search_active.as_deref() != Some(query.as_str()) {
        return;
    }
    let Some(cursor) = state.cloud.catalog_search_cursor.clone() else {
        return;
    };
    let token = state.cloud.token.clone();
    let base = state.cloud.base_url.clone();
    let tx = state.cloud.tx.clone();
    let generation = state.cloud.catalog_search_generation;
    state.cloud.catalog_search_loading = true;
    state.cloud.catalog_search_query = Some(query.clone());
    thread::spawn(move || {
        let loaded = http_client()
            .map(|client| {
                fetch_catalog_search_page(
                    &client,
                    &base,
                    token.as_deref(),
                    &tx,
                    &query,
                    Some(&cursor),
                    generation,
                )
            })
            .unwrap_or(false);
        if !loaded {
            send_event(&tx, CloudEvent::CatalogSearchUnavailable { generation });
        }
    });
}

/// Search/filter change on Inicio/Explorar. A non-empty query schedules a
/// debounced server search and cancels an in-flight search page; an empty
/// query returns to the base catalog feed and its cursor pagination.
pub fn refresh_catalog_page_now(state: &mut State) {
    let query = state.search.text.trim().to_owned();
    if !query.is_empty() {
        if state.cloud.enabled {
            schedule_catalog_search(state, query);
        }
        return;
    }
    cancel_catalog_search(state);
    if state.cloud.catalog_page_loading {
        state.cloud.catalog_generation = state.cloud.catalog_generation.wrapping_add(1);
        state.cloud.catalog_page_loading = false;
    }
    request_next_catalog_page(state);
}

/// Requests the next catalog page on demand (scroll/search "Cargar más").
/// Debounced by `catalog_page_loading`; stale responses are rejected by the
/// catalog generation in `poll`.
pub fn request_next_catalog_page(state: &mut State) {
    if !state.search.text.trim().is_empty() {
        if state.cloud.enabled {
            request_next_catalog_search_page(state);
        }
        return;
    }
    if state.cloud.catalog_page_loading || state.cloud.catalog_loading {
        return;
    }
    let Some(cursor) = state.cloud.catalog_cursor.clone() else {
        return;
    };
    let token = state.cloud.token.clone();
    let base = state.cloud.base_url.clone();
    let tx = state.cloud.tx.clone();
    let generation = state.cloud.catalog_generation;
    state.cloud.catalog_page_loading = true;
    thread::spawn(move || {
        let loaded = http_client()
            .map(|client| {
                fetch_live_catalog(
                    &client,
                    &base,
                    token.as_deref(),
                    &tx,
                    Some(&cursor),
                    1,
                    generation,
                )
            })
            .unwrap_or(false);
        if !loaded {
            send_event(&tx, CloudEvent::CatalogUnavailable);
        }
    });
}

pub(crate) fn retry_live_catalog(state: &mut State) {
    if state.cloud.catalog_loaded {
        return;
    }
    state.cloud.catalog_loading = false;
    request_live_catalog(state);
}

/// Fetch the OSM raster tiles around the current map viewport. The Courier
/// admin map auto-fits the linked couriers; other roles use their location map.
pub fn ensure_map(s: &mut State) {
    if !s.cloud.enabled {
        return;
    }
    let now = Instant::now();
    s.cloud
        .tile_failures
        .retain(|_, deadline| *deadline > now);
    let (lat, lng, display_zoom) = if s.location_modal || s.location_setup {
        let zoom = crate::location::location_view_zoom(s);
        let (lat, lng) = crate::location::location_view_center(s);
        (lat, lng, zoom)
    } else if s.role == Role::CourierAdmin {
        crate::agency::map_view(s)
    } else if crate::map_home::is_map_home(s) {
        let zoom = crate::map_home::view_zoom(s);
        let (lat, lng) = crate::map_home::view_center(s);
        (lat, lng, zoom)
    } else {
        let max_z = s.map_layer.max_display_zoom();
        let zoom = if s.role == Role::Negocio {
            s.merchant.map_zoom.clamp(11, max_z)
        } else {
            15u8.min(max_z)
        };
        let (lat, lng) = crate::location::map_view_center(s);
        (lat, lng, zoom)
    };
    let view = crate::map_tiles::TileView::centered(lat, lng, display_zoom);
    let z = view.tile_z;
    let (min_x, max_x, min_y, max_y) = view.tile_bounds();
    // One tile of margin around the viewport for smooth panning.
    let max_tile = 1i32 << z;
    let min_x = (min_x - 1).max(0);
    let max_x = (max_x + 1).min(max_tile - 1);
    let min_y = (min_y - 1).max(0);
    let max_y = (max_y + 1).min(max_tile - 1);
    let layer = s.map_layer;
    let key = (layer.key().to_string(), min_x, max_x, min_y, max_y, z);
    // Recompute every poll: cheap, and lets evicted tiles or expired per-tile
    // retries become visible without waiting for the viewport to change.
    s.cloud.map_tile_key = Some(key);
    s.cloud.active_tiles.clear();
    for ty in min_y..=max_y {
        for tx_idx in min_x..=max_x {
            s.cloud.active_tiles.insert(crate::map_tiles::tile_key(
                layer, z, tx_idx, ty,
            ));
        }
    }
    let cx = (min_x + max_x) as f32 / 2.0;
    let cy = (min_y + max_y) as f32 / 2.0;
    let mut missing: Vec<(i32, i32)> = Vec::new();
    for ty in min_y..=max_y {
        for tx_idx in min_x..=max_x {
            let tile_key = crate::map_tiles::tile_key(layer, z, tx_idx, ty);
            // Availability, not a sticky request set, decides what is missing.
            // A tile evicted from the memory cache can be restored from disk.
            if s.photos
                .as_ref()
                .and_then(|photos| photos.tile(&tile_key))
                .is_some()
            {
                continue;
            }
            if s.cloud.requested_tiles.contains(&tile_key) {
                continue;
            }
            if s.cloud
                .tile_failures
                .get(&tile_key)
                .is_some_and(|deadline| *deadline > now)
            {
                continue;
            }
            s.cloud.requested_tiles.insert(tile_key);
            missing.push((tx_idx, ty));
        }
    }
    if missing.is_empty() {
        return;
    }
    // Center-out order: visible middle tiles load before the margin.
    missing.sort_by(|a, b| {
        let da = (a.0 as f32 - cx).powi(2) + (a.1 as f32 - cy).powi(2);
        let db = (b.0 as f32 - cx).powi(2) + (b.1 as f32 - cy).powi(2);
        da.total_cmp(&db)
    });
    s.cloud.tile_inflight = s.cloud.tile_inflight.saturating_add(missing.len());
    let worker_tx = s.cloud.tx.clone();
    thread::spawn(move || fetch_tile_batch(layer, z, missing, worker_tx));
}

fn tile_client() -> Option<Client> {
    static CLIENT: OnceLock<Option<Client>> = OnceLock::new();
    install_tls();
    CLIENT
        .get_or_init(|| {
            Client::builder()
                .timeout(Duration::from_secs(6))
                .connect_timeout(Duration::from_secs(2))
                .build()
                .ok()
        })
        .clone()
}

fn fetch_one_tile(
    client: &Client,
    layer: crate::map_tiles::MapLayer,
    z: u8,
    tx_idx: i32,
    ty: i32,
) -> Option<Vec<u8>> {
    let url = layer.tile_url(z, tx_idx, ty);
    let response = client
        .get(&url)
        .header(
            "User-Agent",
            "lumon-desktop/0.2 (https://github.com/otnel/lumon-desktop)",
        )
        .timeout(Duration::from_secs(6))
        .send()
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let bytes = response.bytes().ok()?;
    if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
        return None;
    }
    Some(bytes.to_vec())
}

/// Fetch one viewport batch with a bounded pool (shared HTTP client, disk
/// cache first). Each job sends exactly one event so the UI's in-flight count
/// is exact.
fn fetch_tile_batch(
    layer: crate::map_tiles::MapLayer,
    z: u8,
    missing: Vec<(i32, i32)>,
    tx: Sender<CloudEvent>,
) {
    let workers = match layer {
        crate::map_tiles::MapLayer::Standard => 2,
        _ => 6,
    }
    .min(missing.len())
    .max(1);
    let chunk_size = missing.len().div_ceil(workers);
    let client = tile_client();
    std::thread::scope(|scope| {
        for chunk in missing.chunks(chunk_size) {
            let tx = tx.clone();
            let client = client.clone();
            scope.spawn(move || {
                for &(tx_idx, ty) in chunk {
                    let key = crate::map_tiles::tile_key(layer, z, tx_idx, ty);
                    if let Some(bytes) = crate::map_cache::read(layer.key(), z, tx_idx, ty) {
                        send_event(
                            &tx,
                            CloudEvent::RemoteImage {
                                key,
                                bytes,
                                scaled: false,
                            },
                        );
                        continue;
                    }
                    let fetched = client
                        .as_ref()
                        .and_then(|client| fetch_one_tile(client, layer, z, tx_idx, ty));
                    match fetched {
                        Some(bytes) => {
                            // Tell the UI first; disk persistence is off the critical path.
                            send_event(
                                &tx,
                                CloudEvent::RemoteImage {
                                    key,
                                    bytes: bytes.clone(),
                                    scaled: false,
                                },
                            );
                            let _ = crate::map_cache::write(layer.key(), z, tx_idx, ty, &bytes);
                        }
                        None => {
                            send_event(&tx, CloudEvent::TileFailed { key });
                        }
                    }
                }
            });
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

static CHECKOUT_SEQ: AtomicU64 = AtomicU64::new(1);

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis() as i64)
        .unwrap_or(0)
}

fn new_client_request_id() -> String {
    format!(
        "desktop-{:x}-{:x}",
        now_ms(),
        CHECKOUT_SEQ.fetch_add(1, Ordering::Relaxed)
    )
}

fn normalize_label(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn raw_trpc_message(body: &Value) -> String {
    body.pointer("/error/json/message")
        .and_then(Value::as_str)
        .or_else(|| body.get("message").and_then(Value::as_str))
        .unwrap_or("")
        .to_string()
}

fn friendly_trpc_error(status: u16, body: &Value) -> String {
    let raw = raw_trpc_message(body);
    match raw.as_str() {
        "checkout.refusal.verificationWait" => {
            let ready = body
                .pointer("/error/json/data/details/readyAt")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let seconds = ((ready - now_ms()).max(0) + 999) / 1000;
            if seconds > 0 {
                format!("Tu cuenta está en verificación. Espera {seconds} s y vuelve a intentar.")
            } else {
                "Vuelve a intentar confirmar el pedido.".to_string()
            }
        }
        "checkout.refusal.cashLocked" => {
            let confirmed = body
                .pointer("/error/json/data/details/confirmedSINPE")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            format!(
                "El pago en efectivo se desbloquea con 10 compras pagadas por SINPE en este negocio (llevas {confirmed})."
            )
        }
        "payments.refusal.proofRequired" => {
            "Adjunta una imagen del comprobante SINPE para confirmar el pedido.".to_string()
        }
        "payments.refusal.noSinpe" => {
            "El negocio no tiene SINPE Móvil configurado.".to_string()
        }
        "payments.refusal.changed" => {
            "El comprobante no coincide con el pedido actual. Adjúntalo de nuevo.".to_string()
        }
        "payments.refusal.reusedProof" => {
            "Ese comprobante ya fue utilizado en otro pedido.".to_string()
        }
        "payments.refusal.businessUnpaid" => {
            "El negocio no está recibiendo pagos SINPE en este momento.".to_string()
        }
        "payments.refusal.collectionUnpaid"
        | "payments.refusal.methodLocked"
        | "payments.refusal.waitForMerchant"
        | "payments.refusal.waitForArrival"
        | "payments.refusal.notEnRoute" => {
            "Ese pago no está disponible para este pedido.".to_string()
        }
        "checkout.refusal.totalChanged" => {
            "El total del pedido cambió. Vuelve a revisar tu carrito.".to_string()
        }
        "checkout.businessClosed" => "El negocio está cerrado ahora mismo.".to_string(),
        "checkout.refusal.shopInactive" | "checkout.refusal.shopNotVerified" => {
            "Esta tienda no está aceptando pedidos en este momento.".to_string()
        }
        "checkout.refusal.locationNotFound" => {
            "No pudimos encontrar a dónde enviar este pedido.".to_string()
        }
        "checkout.refusal.addressNotFound" => {
            "Elige una de tus direcciones de entrega guardadas.".to_string()
        }
        "checkout.refusal.addressPinRequired" => {
            "Marca el destino en el mapa para que los repartidores puedan recibir este pedido."
                .to_string()
        }
        "checkout.refusal.deliveryQuoteUnavailable" => {
            "No pudimos cotizar una ruta por carretera. Inténtalo de nuevo o elige retiro."
                .to_string()
        }
        "checkout.refusal.outsideDeliveryRadius" => {
            "Esta dirección está fuera del área de entrega de la tienda. Elige otra dirección o retiro."
                .to_string()
        }
        "checkout.refusal.merchantLocationUnset" => {
            "Esta tienda aún no tiene su ubicación configurada, así que no puede aceptar pedidos por delivery. Inténtalo en un momento o elige retiro."
                .to_string()
        }
        "checkout.refusal.courierFeeUnavailable" => {
            "Este comercio aún no define el pago al repartidor. Elige retiro.".to_string()
        }
        "checkout.refusal.minOrder" => {
            "Este pedido no alcanza el mínimo de la tienda.".to_string()
        }
        "checkout.refusal.noCouriersAvailable" => {
            "No hay repartidores activos en este momento. Puedes elegir retiro o intentarlo más tarde."
                .to_string()
        }
        "checkout.refusal.paymentUnavailable" => {
            "Ese método de pago todavía no está disponible.".to_string()
        }
        "checkout.refusal.emptyCart" => "Tu carrito está vacío.".to_string(),
        "checkout.refusal.cartAlreadyOrdered" => {
            "Este carrito ya no está disponible. Revisa tus pedidos antes de intentarlo de nuevo."
                .to_string()
        }
        "checkout.refusal.attemptCancelled" => {
            "Este intento de pedido fue cancelado. Revisa tu carrito antes de intentarlo de nuevo."
                .to_string()
        }
        "checkout.refusal.walletBalance" => {
            "No tienes saldo suficiente para cubrir la comisión de plataforma.".to_string()
        }
        "INVALID_EMAIL_OR_PASSWORD" => "Correo o contraseña incorrectos.".to_string(),
        _ if status == 401 => "Tu sesión expiró. Inicia sesión de nuevo.".to_string(),
        _ if status == 429 => {
            "Demasiados intentos. Espera antes de volver a intentarlo.".to_string()
        }
        _ if status >= 500 => {
            "El servidor no respondió correctamente. Intenta de nuevo.".to_string()
        }
        _ if raw.starts_with("Sin conexión con el servidor") => {
            "Sin conexión con el servidor. Revisa tu internet e intenta de nuevo.".to_string()
        }
        _ if raw.starts_with("Respuesta inválida del servidor") => {
            "El servidor no respondió correctamente. Intenta de nuevo.".to_string()
        }
        _ if !raw.is_empty() && raw.contains(' ') => raw,
        _ => "No se pudo completar la solicitud del pedido. Intenta de nuevo.".to_string(),
    }
}

/// Real map coordinates from a public business card, or `(0, 0)` when the
/// API omits/invalidates them. Never substitutes a placeholder shop location.
fn business_card_coords(card: &Value) -> (f32, f32) {
    let Some(lat) = card.get("lat").and_then(Value::as_f64) else {
        return (0.0, 0.0);
    };
    let Some(lng) = card.get("lng").and_then(Value::as_f64) else {
        return (0.0, 0.0);
    };
    let lat = lat as f32;
    let lng = lng as f32;
    if crate::location::valid_coords(lat, lng) {
        (lat, lng)
    } else {
        (0.0, 0.0)
    }
}

fn trpc_query_value(
    client: &Client,
    base: &str,
    token: Option<&str>,
    procedure: &str,
    input: Option<&Value>,
) -> Result<Value, (u16, Value)> {
    let mut url = format!("{base}/trpc/{procedure}");
    if let Some(input) = input {
        let envelope = json!({ "json": input });
        url.push_str("?input=");
        url.push_str(&percent_encode(&envelope.to_string()));
    }
    let (status, body) = get_json(client, &url, token)
        .map_err(|error| (0u16, json!({ "message": error })))?;
    if status >= 400 {
        return Err((status, body));
    }
    Ok(body
        .get("result")
        .and_then(|result| result.get("data"))
        .and_then(|data| data.get("json"))
        .cloned()
        .unwrap_or(Value::Null))
}

fn trpc_mutate_value(
    client: &Client,
    base: &str,
    token: Option<&str>,
    procedure: &str,
    input: Option<&Value>,
) -> Result<Value, (u16, Value)> {
    let url = format!("{base}/trpc/{procedure}");
    let body = match input {
        Some(input) => json!({ "json": input }),
        None => json!({}),
    };
    let (status, response, _) = post_json(client, &url, token, &body)
        .map_err(|error| (0u16, json!({ "message": error })))?;
    if status >= 400 {
        return Err((status, response));
    }
    Ok(response
        .get("result")
        .and_then(|result| result.get("data"))
        .and_then(|data| data.get("json"))
        .cloned()
        .unwrap_or(Value::Null))
}

fn resolve_shop_and_items(
    client: &Client,
    base: &str,
    token: &str,
    items: &[RemoteOrderItem],
) -> Result<(String, String, Vec<Value>), String> {
    let first = items
        .first()
        .ok_or_else(|| "Tu carrito está vacío.".to_string())?;
    let wanted_business = normalize_label(&first.business_name);
    if items
        .iter()
        .any(|item| normalize_label(&item.business_name) != wanted_business)
    {
        return Err(
            "Tu carrito tiene productos de varios negocios. Confirma un pedido por negocio."
                .to_string(),
        );
    }

    let mut business_id: Option<String> = None;
    let mut business_name: Option<String> = None;
    let mut cursor: Option<String> = None;
    for _ in 0..20 {
        let mut input = json!({ "limit": 50 });
        if let Some(next) = cursor.as_deref() {
            input["cursor"] = json!(next);
        }
        let page = trpc_query_value(client, base, Some(token), "businesses.list", Some(&input))
            .map_err(|(status, body)| friendly_trpc_error(status, &body))?;
        if let Some(rows) = page.get("items").and_then(Value::as_array) {
            for row in rows {
                let Some(name) = row.get("name").and_then(Value::as_str) else {
                    continue;
                };
                if normalize_label(name) == wanted_business {
                    if let Some(id) = row.get("id").and_then(Value::as_str) {
                        business_id = Some(id.to_string());
                        business_name = Some(name.to_string());
                        break;
                    }
                }
            }
        }
        if business_id.is_some() {
            break;
        }
        cursor = page
            .get("nextCursor")
            .and_then(Value::as_str)
            .map(str::to_string);
        if cursor.is_none() {
            break;
        }
    }
    let business_id = business_id.ok_or_else(|| {
        format!(
            "No encontramos «{}» en LUMON. Actualiza la app o elige otro negocio.",
            first.business_name
        )
    })?;
    let business_name = business_name.unwrap_or_else(|| first.business_name.clone());

    let mut catalog: Vec<Value> = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..20 {
        let mut input = json!({
            "businessId": business_id,
            "limit": 50,
            "sort": "newest",
            "sortDirection": "desc",
        });
        if let Some(next) = cursor.as_deref() {
            input["cursor"] = json!(next);
        }
        let page = trpc_query_value(client, base, Some(token), "products.list", Some(&input))
            .map_err(|(status, body)| friendly_trpc_error(status, &body))?;
        if let Some(rows) = page.get("items").and_then(Value::as_array) {
            catalog.extend(rows.iter().cloned());
        }
        cursor = page
            .get("nextCursor")
            .and_then(Value::as_str)
            .map(str::to_string);
        if cursor.is_none() {
            break;
        }
    }

    let mut payload = Vec::new();
    for item in items {
        let product = catalog
            .iter()
            .find(|row| {
                row.get("title")
                    .and_then(Value::as_str)
                    .is_some_and(|title| normalize_label(title) == normalize_label(&item.product_name))
            })
            .ok_or_else(|| {
                format!(
                    "«{}» ya no está disponible en {}.",
                    item.product_name, business_name
                )
            })?;
        let product_id = product
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| "El servidor no devolvió el producto.".to_string())?;

        let mut option_ids: Vec<String> = Vec::new();
        if !item.choices.is_empty() {
            let detail = trpc_query_value(
                client,
                base,
                Some(token),
                "products.byId",
                Some(&json!({ "id": product_id })),
            )
            .map_err(|(status, body)| friendly_trpc_error(status, &body))?;
            let mut used: HashSet<String> = HashSet::new();
            for choice in &item.choices {
                let mut found: Option<String> = None;
                if let Some(groups) = detail.get("optionGroups").and_then(Value::as_array) {
                    'groups: for group in groups {
                        if let Some(options) = group.get("options").and_then(Value::as_array) {
                            for option in options {
                                let (Some(id), Some(name)) = (
                                    option.get("id").and_then(Value::as_str),
                                    option.get("name").and_then(Value::as_str),
                                ) else {
                                    continue;
                                };
                                if used.contains(id)
                                    || normalize_label(name) != normalize_label(choice)
                                    || !option
                                        .get("isAvailable")
                                        .and_then(Value::as_bool)
                                        .unwrap_or(true)
                                {
                                    continue;
                                }
                                found = Some(id.to_string());
                                break 'groups;
                            }
                        }
                    }
                }
                let Some(id) = found else {
                    return Err(format!(
                        "La opción «{}» de {} ya no está disponible.",
                        choice, item.product_name
                    ));
                };
                used.insert(id.clone());
                option_ids.push(id);
            }
        }
        payload.push(json!({
            "productId": product_id,
            "quantity": item.quantity,
            "optionIds": option_ids,
            "onBusinessConflict": "replace",
        }));
    }
    Ok((business_id, business_name, payload))
}

fn resolve_pickup_location(
    client: &Client,
    base: &str,
    token: &str,
) -> Result<String, String> {
    let list = trpc_query_value(client, base, Some(token), "cart.pickupLocations", None)
        .map_err(|(status, body)| friendly_trpc_error(status, &body))?;
    let rows = list
        .as_array()
        .ok_or_else(|| "El negocio no tiene una sucursal para retiro.".to_string())?;
    let chosen = rows
        .iter()
        .find(|row| row.get("isDefault").and_then(Value::as_bool) == Some(true))
        .or_else(|| rows.first())
        .ok_or_else(|| "El negocio no tiene una sucursal para retiro.".to_string())?;
    chosen
        .get("id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "El negocio no tiene una sucursal para retiro.".to_string())
}

fn address_summary(row: &Value) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for key in ["line1", "line2", "city"] {
        if let Some(value) = row
            .get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            parts.push(value);
        }
    }
    if parts.is_empty() {
        row.get("label")
            .and_then(Value::as_str)
            .unwrap_or("Dirección guardada")
            .to_string()
    } else {
        parts.join(", ")
    }
}

fn resolve_delivery_address(
    client: &Client,
    base: &str,
    token: &str,
    address_text: &str,
    user_location: Option<&(String, f32, f32)>,
) -> Result<(String, String), String> {
    let rows = trpc_query_value(client, base, Some(token), "users.addresses", None)
        .map_err(|(status, body)| friendly_trpc_error(status, &body))?;
    let list = rows.as_array().cloned().unwrap_or_default();
    let chosen = list
        .iter()
        .find(|row| row.get("isDefault").and_then(Value::as_bool) == Some(true))
        .or_else(|| list.first());
    if let Some(row) = chosen {
        if let Some(id) = row.get("id").and_then(Value::as_str) {
            return Ok((id.to_string(), address_summary(row)));
        }
    }
    let Some((label, lat, lng)) = user_location else {
        return Err(
            "Ingresa tu dirección y elige una ubicación en el mapa para entrega.".to_string(),
        );
    };
    let address_line = address_text.trim();
    let label_text: String = if address_line.is_empty() {
        label.chars().take(40).collect()
    } else {
        address_line.chars().take(40).collect()
    };
    let saved = trpc_mutate_value(
        client,
        base,
        Some(token),
        "users.saveAddress",
        Some(&json!({
            "label": label_text,
            "line1": address_line.chars().take(200).collect::<String>(),
            "city": "",
            "region": "",
            "country": "CR",
            "lat": *lat,
            "lng": *lng,
            "isDefault": false,
        })),
    )
    .map_err(|(status, body)| friendly_trpc_error(status, &body))?;
    let id = saved
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "No se pudo guardar la dirección de entrega.".to_string())?;
    let summary = if address_line.is_empty() {
        label.clone()
    } else {
        address_line.to_string()
    };
    Ok((id.to_string(), summary))
}

fn run_prepare(
    base: &str,
    token: &str,
    request: &PrepareCheckoutRequest,
) -> Result<PreparedCheckout, String> {
    let client = http_client()?;
    let (business_id, business_name, payload) =
        resolve_shop_and_items(&client, base, token, &request.items)?;

    trpc_mutate_value(&client, base, Some(token), "cart.clear", None)
        .map_err(|(status, body)| friendly_trpc_error(status, &body))?;
    for line in &payload {
        trpc_mutate_value(&client, base, Some(token), "cart.addItem", Some(line))
            .map_err(|(status, body)| friendly_trpc_error(status, &body))?;
    }

    let (location_id, address_id, address_summary) = match request.fulfilment {
        Fulfillment::Pickup => (
            Some(resolve_pickup_location(&client, base, token)?),
            None,
            None,
        ),
        Fulfillment::Delivery => {
            let (address_id, summary) = resolve_delivery_address(
                &client,
                base,
                token,
                &request.address,
                request.user_location.as_ref(),
            )?;
            (None, Some(address_id), Some(summary))
        }
    };

    let fulfilment = match request.fulfilment {
        Fulfillment::Pickup => "PICKUP",
        Fulfillment::Delivery => "DELIVERY",
    };
    let mut quote_input = json!({ "fulfilment": fulfilment, "includeGeometry": false });
    if let Some(id) = &location_id {
        quote_input["locationId"] = json!(id);
    }
    if let Some(id) = &address_id {
        quote_input["addressId"] = json!(id);
    }
    let quote = trpc_query_value(&client, base, Some(token), "cart.quote", Some(&quote_input))
        .map_err(|(status, body)| friendly_trpc_error(status, &body))?;
    let subtotal_minor = quote
        .get("subtotalMinor")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let delivery_fee_minor = quote
        .get("deliveryFeeMinor")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let total_minor = quote
        .get("totalMinor")
        .and_then(Value::as_i64)
        .unwrap_or(subtotal_minor + delivery_fee_minor);
    let quote_id = quote
        .pointer("/roadQuote/quoteId")
        .and_then(Value::as_str)
        .map(str::to_string);

    let methods = trpc_query_value(&client, base, Some(token), "cart.paymentMethods", None)
        .map_err(|(status, body)| friendly_trpc_error(status, &body))?;
    let sinpe_available = methods
        .get("methods")
        .and_then(Value::as_array)
        .is_some_and(|list| list.iter().any(|method| method.as_str() == Some("SINPE_MOVIL")));
    let cash = methods.get("cashUnlock");
    let cash_locked =
        cash.and_then(|value| value.get("unlocked")).and_then(Value::as_bool) == Some(false);
    let cash_required = cash
        .and_then(|value| value.get("required"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;
    let confirmed_sinpe = cash
        .and_then(|value| value.get("confirmedSINPE"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;

    let account = trpc_query_value(
        &client,
        base,
        Some(token),
        "orders.checkoutPaymentAccount",
        None,
    )
    .ok()
    .and_then(|value| value.get("account").cloned())
    .filter(|value| !value.is_null());
    let sinpe_recipient = account
        .as_ref()
        .and_then(|value| value.get("recipientName"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let sinpe_phone = account
        .as_ref()
        .and_then(|value| value.get("phone"))
        .and_then(Value::as_str)
        .map(str::to_string);

    let wait = trpc_mutate_value(
        &client,
        base,
        Some(token),
        "orders.prepareVerificationWait",
        None,
    )
    .map_err(|(status, body)| friendly_trpc_error(status, &body))?;
    let ready_at = wait.get("readyAt").and_then(Value::as_i64).unwrap_or(0);
    let server_time = wait
        .get("serverTime")
        .and_then(Value::as_i64)
        .unwrap_or_else(now_ms);
    let wait_ms = (ready_at - server_time).clamp(0, 90_000) as u64;

    Ok(PreparedCheckout {
        business_id,
        business_name,
        location_id,
        address_id,
        quote_id,
        total_minor,
        subtotal_minor,
        delivery_fee_minor,
        sinpe_recipient,
        sinpe_phone,
        sinpe_available,
        cash_locked,
        cash_required,
        confirmed_sinpe,
        wait_ms,
        prepared_at_ms: now_ms().max(0) as u128,
        address_summary,
    })
}

fn set_prepare_error(state: &mut State, message: &str) {
    if let Some(flow) = state.flow.as_mut() {
        flow.preparing = false;
        flow.prepare_error = Some(message.to_string());
    }
}

pub fn prepare_checkout(
    state: &mut State,
    fulfilment: Fulfillment,
    address: String,
    user_location: Option<(String, f32, f32)>,
    items: Vec<RemoteOrderItem>,
) {
    if state.flow.is_none() {
        return;
    }
    if !state.cloud.enabled {
        set_prepare_error(state, "Inicia sesión para confirmar tu pedido.");
        return;
    }
    let Some(token) = state.cloud.token.clone() else {
        set_prepare_error(state, "Inicia sesión para confirmar tu pedido.");
        return;
    };
    if items.is_empty() {
        set_prepare_error(state, "Tu carrito está vacío.");
        return;
    }
    if let Some(flow) = state.flow.as_mut() {
        flow.preparing = true;
        flow.prepare_error = None;
        flow.submit_error = None;
        flow.prepared = None;
        flow.receipt_error = None;
    }
    let base = state.cloud.base_url.clone();
    let tx = state.cloud.tx.clone();
    let request = PrepareCheckoutRequest {
        fulfilment,
        address,
        user_location,
        items,
    };
    thread::spawn(move || match run_prepare(&base, &token, &request) {
        Ok(prepared) => send_event(&tx, CloudEvent::CheckoutPrepared(prepared)),
        Err(message) => send_event(&tx, CloudEvent::CheckoutFailed(message)),
    });
}

fn place_input(
    request: &RemoteOrderRequest,
    proof_id: Option<&str>,
) -> Value {
    let prepared = &request.prepared;
    let fulfilment = match request.fulfilment {
        Fulfillment::Pickup => "PICKUP",
        Fulfillment::Delivery => "DELIVERY",
    };
    let payment_method = match request.payment {
        Payment::Sinpe => "SINPE_MOVIL",
        Payment::Cash => "CASH",
    };
    let mut input = json!({
        "fulfilment": fulfilment,
        "paymentMethod": payment_method,
        "clientRequestId": request.client_request_id,
        "tipMinor": 0,
    });
    if let Some(id) = &prepared.location_id {
        input["locationId"] = json!(id);
    }
    if let Some(id) = &prepared.address_id {
        input["addressId"] = json!(id);
    }
    if let Some(id) = &prepared.quote_id {
        input["quoteId"] = json!(id);
    }
    if let Some(id) = proof_id {
        input["paymentProofId"] = json!(id);
    }
    input
}

fn placed_totals(
    detail: &Value,
    prepared: &PreparedCheckout,
) -> Result<(String, i64, i64, i64, i64), String> {
    let reference = detail
        .get("reference")
        .and_then(Value::as_str)
        .filter(|value| value.starts_with("PYM-"))
        .ok_or_else(|| "El servidor no devolvió el código PYM del pedido.".to_string())?
        .to_string();
    let totals = detail.get("totals");
    let subtotal = totals
        .and_then(|value| value.get("subtotalMinor"))
        .and_then(Value::as_i64)
        .unwrap_or(prepared.subtotal_minor);
    let fee = totals
        .and_then(|value| value.get("deliveryFeeMinor"))
        .and_then(Value::as_i64)
        .unwrap_or(prepared.delivery_fee_minor);
    let service_fee = totals
        .and_then(|value| value.get("serviceFeeMinor"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let total = totals
        .and_then(|value| value.get("totalMinor"))
        .and_then(Value::as_i64)
        .unwrap_or(prepared.total_minor);
    Ok((reference, total, subtotal, fee, service_fee))
}

fn run_place(
    base: &str,
    token: &str,
    request: &RemoteOrderRequest,
) -> Result<(String, i64, i64, i64, i64), (String, Option<String>)> {
    let client = http_client().map_err(|error| (error, None))?;
    let prepared = &request.prepared;
    let payment_method = match request.payment {
        Payment::Sinpe => "SINPE_MOVIL",
        Payment::Cash => "CASH",
    };

    let mut proof_id: Option<String> = request.proof_id.clone();
    let mut upload_refusal: Option<String> = None;
    let merchant_amount = prepared.total_minor - prepared.delivery_fee_minor;
    if payment_method == "SINPE_MOVIL" && merchant_amount > 0 && proof_id.is_none() {
        let receipt = request.receipt.as_ref().ok_or_else(|| {
            (
                "Adjunta una imagen del comprobante SINPE para confirmar el pedido.".to_string(),
                None,
            )
        })?;
        let recipient = prepared.sinpe_recipient.clone().ok_or_else(|| {
            (
                "El negocio no tiene SINPE Móvil configurado.".to_string(),
                None,
            )
        })?;
        let phone = prepared.sinpe_phone.clone().ok_or_else(|| {
            (
                "El negocio no tiene SINPE Móvil configurado.".to_string(),
                None,
            )
        })?;
        let mut upload = json!({
            "businessId": prepared.business_id,
            "amountMinor": merchant_amount,
            "account": { "phone": phone, "recipientName": recipient },
            "mimeType": receipt.mime_type,
            "base64": receipt.base64,
            "clientRequestId": request.client_request_id,
        });
        let reference = request.sinpe_ref.trim();
        if !reference.is_empty() {
            upload["reference"] = json!(reference);
        }
        match trpc_mutate_value(
            &client,
            base,
            Some(token),
            "orders.uploadCheckoutProof",
            Some(&upload),
        ) {
            Ok(uploaded) => {
                proof_id = uploaded
                    .get("proofId")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                if proof_id.is_none() {
                    return Err((
                        "El servidor no confirmó el comprobante SINPE.".to_string(),
                        None,
                    ));
                }
            }
            Err((status, body)) => {
                let raw = raw_trpc_message(&body);
                if status == 404 || raw == "payments.refusal.reusedProof" {
                    upload_refusal = Some(if status == 404 {
                        "Tu carrito ya no está disponible. Revisa tus pedidos antes de intentarlo de nuevo."
                            .to_string()
                    } else {
                        friendly_trpc_error(status, &body)
                    });
                } else {
                    return Err((friendly_trpc_error(status, &body), None));
                }
            }
        }
    }

    if let Some(refusal) = upload_refusal {
        // The receipt may belong to an order this same request already placed; ask the
        // idempotent endpoint before reporting the upload refusal.
        match trpc_mutate_value(
            &client,
            base,
            Some(token),
            "orders.place",
            Some(&place_input(request, None)),
        ) {
            Ok(detail) => {
                return placed_totals(&detail, prepared).map_err(|message| (message, None));
            }
            Err(_) => return Err((refusal, None)),
        }
    }

    let elapsed = now_ms().saturating_sub(prepared.prepared_at_ms.min(i64::MAX as u128) as i64);
    let remaining = (prepared.wait_ms as i64).saturating_sub(elapsed);
    if remaining > 0 {
        thread::sleep(Duration::from_millis((remaining + 200).clamp(0, 90_000) as u64));
    }

    let mut attempts = 0;
    loop {
        let input = place_input(request, proof_id.as_deref());
        match trpc_mutate_value(&client, base, Some(token), "orders.place", Some(&input)) {
            Ok(detail) => {
                return placed_totals(&detail, prepared)
                    .map_err(|message| (message, proof_id.clone()));
            }
            Err((status, body)) => {
                let raw = raw_trpc_message(&body);
                if raw == "checkout.refusal.verificationWait" && attempts < 2 {
                    let ready = body
                        .pointer("/error/json/data/details/readyAt")
                        .and_then(Value::as_i64)
                        .unwrap_or(0);
                    let wait = (ready - now_ms()).clamp(0, 90_000);
                    attempts += 1;
                    if wait > 0 {
                        thread::sleep(Duration::from_millis((wait + 250) as u64));
                        continue;
                    }
                }
                return Err((friendly_trpc_error(status, &body), proof_id.clone()));
            }
        }
    }
}

pub fn place_remote_order(state: &mut State) {
    if !state.cloud.enabled {
        crate::shop::fail_remote_order(
            state,
            "Inicia sesión para confirmar tu pedido.".to_string(),
            None,
        );
        return;
    }
    let Some(token) = state.cloud.token.clone() else {
        crate::shop::fail_remote_order(
            state,
            "Inicia sesión para confirmar tu pedido.".to_string(),
            None,
        );
        return;
    };
    let items = crate::shop::remote_order_items(state);
    let Some(flow) = state.flow.as_mut() else {
        return;
    };
    let Some(prepared) = flow.prepared.clone() else {
        flow.submitting = false;
        flow.submit_error = Some("El pedido aún no está listo. Vuelve al paso de pago.".to_string());
        return;
    };
    let payment = flow.payment;
    let fulfilment = flow.fulfillment;
    let address = flow.address.text.trim().to_string();
    let sinpe_ref = flow.sinpe_ref.text.trim().to_string();
    let receipt = flow.receipt.clone();
    let proof_id = flow.proof_id.clone();
    let client_request_id = match flow.client_request_id.clone() {
        Some(id) => id,
        None => {
            let id = new_client_request_id();
            flow.client_request_id = Some(id.clone());
            id
        }
    };
    flow.submitting = true;
    flow.submit_error = None;
    let request = RemoteOrderRequest {
        fulfilment,
        payment,
        address,
        sinpe_ref,
        receipt,
        items,
        client_request_id,
        proof_id,
        prepared,
    };
    let base = state.cloud.base_url.clone();
    let tx = state.cloud.tx.clone();
    thread::spawn(move || match run_place(&base, &token, &request) {
        Ok((reference, total, subtotal, fee, service_fee)) => send_event(
            &tx,
            CloudEvent::OrderPlaced {
                reference,
                total,
                subtotal,
                fee,
                service_fee,
            },
        ),
        Err((message, proof_id)) => {
            send_event(&tx, CloudEvent::OrderFailed { message, proof_id })
        }
    });
}

struct LiveProductSeed {
    id: String,
    business: String,
    business_category: String,
    fallback_image: String,
}

fn live_product_from_detail(
    business: &str,
    fallback_category: &str,
    fallback_image: &str,
    base: &str,
    detail: &Value,
) -> Option<crate::catalog::RemoteProductInput> {
    let name = detail
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())?
        .to_string();
    let price = detail.get("priceMinor").and_then(Value::as_i64).unwrap_or(0);
    if price < 0 {
        return None;
    }
    let description = detail
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let category = detail
        .get("categoryName")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(fallback_category)
        .to_string();
    let sector = category.clone();
    let image = detail
        .get("imageUrl")
        .and_then(Value::as_str)
        .and_then(|raw| media_url(base, raw))
        .unwrap_or_else(|| fallback_image.to_string());
    let mut options: Vec<crate::catalog::RemoteOptionGroup> = Vec::new();
    if let Some(groups) = detail.get("optionGroups").and_then(Value::as_array) {
        for group in groups {
            let Some(group_name) = group.get("name").and_then(Value::as_str) else {
                continue;
            };
            let mut choices: Vec<crate::catalog::RemoteOptionChoice> = Vec::new();
            if let Some(rows) = group.get("options").and_then(Value::as_array) {
                for option in rows {
                    if option.get("isAvailable").and_then(Value::as_bool) == Some(false) {
                        continue;
                    }
                    let Some(option_name) = option.get("name").and_then(Value::as_str) else {
                        continue;
                    };
                    choices.push(crate::catalog::RemoteOptionChoice {
                        name: option_name.to_string(),
                        delta: option.get("priceDeltaMinor").and_then(Value::as_i64).unwrap_or(0),
                    });
                }
            }
            if choices.is_empty() {
                continue;
            }
            let kind = group.get("kind").and_then(Value::as_str).unwrap_or("SINGLE");
            options.push(crate::catalog::RemoteOptionGroup {
                name: group_name.to_string(),
                required: group.get("isRequired").and_then(Value::as_bool).unwrap_or(false),
                multi: kind == "MULTI",
                max: group.get("maxSelect").and_then(Value::as_u64).unwrap_or(1).max(1) as usize,
                choices,
            });
        }
    }
    Some(crate::catalog::RemoteProductInput {
        id: detail["id"].as_str().unwrap_or_default().into(),
        business_id: detail["businessId"].as_str().unwrap_or_default().into(),
        name,
        description,
        price,
        business: business.to_string(),
        category,
        sector,
        options,
        image_url: if image.trim().is_empty() {
            None
        } else {
            Some(image)
        },
    })
}

/// Fetch the public marketplace (businesses, their products and option groups)
/// from LUMON Core. The UI keeps the bundled fallback only until this lands.
fn trpc_query_batch(
    client: &Client,
    base: &str,
    token: Option<&str>,
    procedure: &str,
    inputs: &[Value],
) -> Result<Vec<Option<Value>>, (u16, Value)> {
    if inputs.is_empty() {
        return Ok(Vec::new());
    }
    let procedures = std::iter::repeat(procedure)
        .take(inputs.len())
        .collect::<Vec<_>>()
        .join(",");
    let mut envelope = serde_json::Map::new();
    for (index, input) in inputs.iter().enumerate() {
        envelope.insert(index.to_string(), json!({ "json": input }));
    }
    let url = format!(
        "{base}/trpc/{procedures}?batch=1&input={}",
        percent_encode(&Value::Object(envelope).to_string())
    );
    let (status, body) =
        get_json(client, &url, token).map_err(|error| (0u16, json!({ "message": error })))?;
    if status >= 400 {
        return Err((status, body));
    }
    let items = body.as_array().cloned().unwrap_or_default();
    Ok((0..inputs.len())
        .map(|index| {
            items
                .get(index)
                .and_then(|entry| entry.get("result"))
                .and_then(|result| result.get("data"))
                .and_then(|data| data.get("json"))
                .cloned()
        })
        .collect())
}

struct LiveBusinessCard {
    id: String,
    name: String,
    category: String,
    city: String,
    prep_minutes: u32,
    rating: f32,
    rating_count: u32,
    lat: f32,
    lng: f32,
    image_url: Option<String>,
    is_open: Option<bool>,
}

fn collect_live_product_page(
    page: &Value,
    business: &LiveBusinessCard,
    base: &str,
    seeds: &mut Vec<LiveProductSeed>,
    urls: &mut Vec<String>,
) -> Option<String> {
    if let Some(items) = page.get("items").and_then(Value::as_array) {
        for item in items {
            let Some(product_id) = item.get("id").and_then(Value::as_str) else {
                continue;
            };
            let fallback_image = item
                .get("imageUrl")
                .and_then(Value::as_str)
                .and_then(|raw| media_url(base, raw))
                .unwrap_or_default();
            if !fallback_image.is_empty() {
                urls.push(fallback_image.clone());
            }
            seeds.push(LiveProductSeed {
                id: product_id.to_string(),
                business: business.name.clone(),
                business_category: business.category.clone(),
                fallback_image,
            });
        }
    }
    page.get("nextCursor")
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// Fetch one server-ranked page of global product search from `products.list`
/// (cursor paginated). Product cards carry the seller summary; details are
/// resolved through `products.byId` with a card-backed fallback so a sparse
/// page still renders.
fn fetch_catalog_search_page(
    client: &Client,
    base: &str,
    token: Option<&str>,
    tx: &Sender<CloudEvent>,
    query: &str,
    start_cursor: Option<&str>,
    generation: u64,
) -> bool {
    let mut input = json!({
        "search": query,
        "limit": CATALOG_SEARCH_PAGE_SIZE,
        "sort": "relevance",
        "sortDirection": "desc",
    });
    if let Some(cursor) = start_cursor {
        input["cursor"] = json!(cursor);
    }
    let Ok(page) = trpc_query_value(client, base, token, "products.list", Some(&input)) else {
        return false;
    };
    let next_cursor = page
        .get("nextCursor")
        .and_then(Value::as_str)
        .map(str::to_string);
    let items = page
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut businesses: Vec<crate::catalog::RemoteBusinessInput> = Vec::new();
    let mut seeds: Vec<LiveProductSeed> = Vec::new();
    let mut fallback_products: Vec<crate::catalog::RemoteProductInput> = Vec::new();
    let mut urls: Vec<String> = Vec::new();
    for card in &items {
        let Some(product_id) = card.get("id").and_then(Value::as_str) else {
            continue;
        };
        let Some(title) = card
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            continue;
        };
        let seller = card.get("seller");
        let business_id = seller
            .and_then(|value| value.get("id"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let business_name = seller
            .and_then(|value| value.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("Comercio");
        let logo_url = seller
            .and_then(|value| value.get("logoUrl"))
            .and_then(Value::as_str)
            .and_then(|raw| media_url(base, raw));
        let seller_rating = seller
            .and_then(|value| value.get("rating"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as f32;
        let prep_minutes = card
            .get("prepTimeMinutes")
            .and_then(Value::as_u64)
            .unwrap_or(25)
            .clamp(5, 180) as u32;
        if !business_id.is_empty() && !businesses.iter().any(|item| item.id == business_id) {
            if let Some(logo) = logo_url.as_ref() {
                urls.push(logo.clone());
            }
            businesses.push(crate::catalog::RemoteBusinessInput {
                id: business_id.to_string(),
                name: business_name.to_string(),
                city: "Costa Rica".to_string(),
                category: "Comercios".to_string(),
                prep_minutes,
                rating: seller_rating,
                rating_count: 0,
                address: "Costa Rica".to_string(),
                lat: 0.0,
                lng: 0.0,
                image_url: logo_url.clone(),
                is_open: None,
            });
        }
        let image = card
            .get("imageUrl")
            .and_then(Value::as_str)
            .and_then(|raw| media_url(base, raw));
        let fallback_image = image
            .clone()
            .or_else(|| logo_url.clone())
            .unwrap_or_default();
        if !fallback_image.is_empty() {
            urls.push(fallback_image.clone());
        }
        let price = card
            .get("priceMinor")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0);
        fallback_products.push(crate::catalog::RemoteProductInput {
            id: product_id.to_string(),
            business_id: business_id.to_string(),
            name: title.to_string(),
            description: card
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            price,
            business: business_name.to_string(),
            category: "Comercios".to_string(),
            sector: "Comercios".to_string(),
            options: Vec::new(),
            image_url: image.or_else(|| logo_url.clone()),
        });
        seeds.push(LiveProductSeed {
            id: product_id.to_string(),
            business: business_name.to_string(),
            business_category: "Comercios".to_string(),
            fallback_image,
        });
    }
    if seeds.is_empty() {
        send_event(
            tx,
            CloudEvent::CatalogSearchResults {
                generation,
                query: query.to_string(),
                businesses,
                products: Vec::new(),
                next_cursor,
            },
        );
        return true;
    }
    let detail_inputs: Vec<Value> = seeds
        .iter()
        .map(|seed| json!({ "id": seed.id }))
        .collect();
    let mut details: Vec<Option<Value>> = vec![None; seeds.len()];
    for (chunk_index, chunk) in detail_inputs.chunks(20).enumerate() {
        let start = chunk_index * 20;
        match trpc_query_batch(client, base, token, "products.byId", chunk) {
            Ok(values) => {
                for (offset, value) in values.into_iter().enumerate() {
                    if let Some(slot) = details.get_mut(start + offset) {
                        *slot = value;
                    }
                }
            }
            Err(_) => {
                for index in start..(start + chunk.len()).min(detail_inputs.len()) {
                    if let Ok(value) =
                        trpc_query_value(client, base, token, "products.byId", Some(&detail_inputs[index]))
                    {
                        details[index] = Some(value);
                    }
                }
            }
        }
    }
    let products: Vec<crate::catalog::RemoteProductInput> = seeds
        .iter()
        .zip(fallback_products)
        .enumerate()
        .filter_map(|(index, (seed, fallback))| {
            details[index]
                .as_ref()
                .and_then(|detail| {
                    live_product_from_detail(
                        &seed.business,
                        &seed.business_category,
                        &seed.fallback_image,
                        base,
                        detail,
                    )
                })
                .or(Some(fallback))
        })
        .collect();
    let mut all_urls = urls;
    for product in &products {
        if let Some(url) = product.image_url.as_ref() {
            all_urls.push(url.clone());
        }
    }
    download_images(client, base, token, tx, &all_urls, 80);
    send_event(
        tx,
        CloudEvent::CatalogSearchResults {
            generation,
            query: query.to_string(),
            businesses,
            products,
            next_cursor,
        },
    );
    true
}

fn fetch_live_catalog(
    client: &Client,
    base: &str,
    token: Option<&str>,
    tx: &Sender<CloudEvent>,
    start_cursor: Option<&str>,
    max_pages: usize,
    generation: u64,
) -> bool {
    let mut business_pages: crate::catalog_paging::PagedWindow<Value> =
        crate::catalog_paging::PagedWindow::new(1000);
    let page_generation = business_pages.begin_generation();
    let mut request_cursor = start_cursor.map(str::to_string);
    let mut next_cursor_out: Option<String> = None;
    for _ in 0..max_pages.max(1) {
        let mut input = json!({ "limit": crate::catalog_paging::MAX_PAGE_SIZE });
        if let Some(next) = request_cursor.as_deref() {
            input["cursor"] = json!(next);
        }
        let Ok(page) = trpc_query_value(client, base, token, "businesses.list", Some(&input)) else {
            return false;
        };
        let next = page
            .get("nextCursor")
            .and_then(Value::as_str)
            .map(str::to_string);
        let paged = crate::catalog_paging::Page {
            items: page
                .get("items")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            next_cursor: next.clone(),
        };
        if business_pages
            .apply_page(page_generation, paged, |card| {
                card.get("id").and_then(Value::as_str).unwrap_or("")
            })
            .is_err()
        {
            return false;
        }
        request_cursor = next;
        next_cursor_out = if business_pages.exhausted() {
            None
        } else {
            request_cursor.clone()
        };
        if business_pages.exhausted() || !business_pages.can_load_more() || request_cursor.is_none() {
            break;
        }
    }
    let cards: Vec<Value> = business_pages.items().cloned().collect();
    if cards.is_empty() {
        if start_cursor.is_some() {
            send_event(
                tx,
                CloudEvent::LiveCatalog {
                    generation,
                    businesses: Vec::new(),
                    products: Vec::new(),
                    next_cursor: None,
                },
            );
            return true;
        }
        return false;
    }

    let mut pending_businesses: Vec<LiveBusinessCard> = Vec::new();
    let mut urls: Vec<String> = Vec::new();
    for card in &cards {
        let Some(id) = card.get("id").and_then(Value::as_str) else {
            continue;
        };
        let Some(name) = card.get("name").and_then(Value::as_str) else {
            continue;
        };
        let cover = card
            .get("coverUrl")
            .and_then(Value::as_str)
            .and_then(|raw| media_url(base, raw));
        let logo = card
            .get("logoUrl")
            .and_then(Value::as_str)
            .and_then(|raw| media_url(base, raw));
        let image_url = cover.or(logo);
        if let Some(url) = &image_url {
            urls.push(url.clone());
        }
        let city = card
            .get("city")
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .unwrap_or("Costa Rica")
            .to_string();
        let category = card
            .get("categoryName")
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .unwrap_or("Comercios")
            .to_string();
        let prep_minutes = card
            .get("prepTimeMinutes")
            .and_then(Value::as_u64)
            .unwrap_or(25)
            .clamp(5, 180) as u32;
        let rating = card.get("ratingAvg").and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let rating_count = card
            .get("ratingCount")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32;
        let is_open = card.get("isOpen").and_then(Value::as_bool);
        // Public map coordinates come from the business card. Never invent a
        // placeholder point when the API omits them: (0, 0) marks "no location"
        // and is skipped by the map instead of clustering every shop at a fake spot.
        let (lat, lng) = business_card_coords(card);
        pending_businesses.push(LiveBusinessCard {
            id: id.to_string(),
            name: name.to_string(),
            category,
            city,
            prep_minutes,
            rating,
            rating_count,
            lat,
            lng,
            image_url,
            is_open,
        });
    }

    let list_inputs: Vec<Value> = pending_businesses
        .iter()
        .map(|business| {
            json!({
                "businessId": business.id,
                "limit": 50,
                "sort": "newest",
                "sortDirection": "desc",
            })
        })
        .collect();
    let mut seeds: Vec<LiveProductSeed> = Vec::new();
    for (chunk_index, chunk) in list_inputs.chunks(10).enumerate() {
        let start = chunk_index * 10;
        let pages = match trpc_query_batch(client, base, token, "products.list", chunk) {
            Ok(values) => values,
            Err(_) => vec![None; chunk.len()],
        };
        for (offset, first_page) in pages.into_iter().enumerate() {
            let Some(business) = pending_businesses.get(start + offset) else {
                continue;
            };
            let mut page = first_page.or_else(|| {
                trpc_query_value(
                    client,
                    base,
                    token,
                    "products.list",
                    Some(&json!({
                        "businessId": business.id,
                        "limit": 50,
                        "sort": "newest",
                        "sortDirection": "desc",
                    })),
                )
                .ok()
            });
            let mut product_pages: crate::catalog_paging::PagedWindow<Value> =
                crate::catalog_paging::PagedWindow::new(1000);
            let product_generation = product_pages.begin_generation();
            let mut rounds = 0;
            while let Some(current) = page {
                let next = current
                    .get("nextCursor")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let paged = crate::catalog_paging::Page {
                    items: current
                        .get("items")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default(),
                    next_cursor: next.clone(),
                };
                if product_pages
                    .apply_page(product_generation, paged, |item| {
                        item.get("id").and_then(Value::as_str).unwrap_or("")
                    })
                    .is_err()
                {
                    break;
                }
                rounds += 1;
                if rounds > 20 || product_pages.exhausted() || !product_pages.can_load_more() {
                    break;
                }
                page = next.and_then(|cursor| {
                    trpc_query_value(
                        client,
                        base,
                        token,
                        "products.list",
                        Some(&json!({
                            "businessId": business.id,
                            "limit": crate::catalog_paging::MAX_PAGE_SIZE,
                            "sort": "newest",
                            "sortDirection": "desc",
                            "cursor": cursor,
                        })),
                    )
                    .ok()
                });
            }
            let collected = json!({
                "items": product_pages.items().cloned().collect::<Vec<_>>(),
            });
            collect_live_product_page(&collected, business, base, &mut seeds, &mut urls);
        }
    }

    let prefetch_client = client.clone();
    let prefetch_base = base.to_string();
    let prefetch_token = token.map(str::to_string);
    let prefetch_urls = urls.clone();
    let prefetch = thread::spawn(move || {
        prefetch_images(
            &prefetch_client,
            &prefetch_base,
            prefetch_token.as_deref(),
            &prefetch_urls,
            160,
        );
    });
    let detail_inputs: Vec<Value> = seeds
        .iter()
        .map(|seed| json!({ "id": seed.id }))
        .collect();
    let chunk_size = 20usize;
    let mut details: Vec<Option<Value>> = vec![None; seeds.len()];
    if !detail_inputs.is_empty() {
        let batch_results: Vec<(usize, Result<Vec<Option<Value>>, (u16, Value)>)> =
            std::thread::scope(|scope| {
                let mut handles = Vec::new();
                for (chunk_index, chunk) in detail_inputs.chunks(chunk_size).enumerate() {
                    let client = client.clone();
                    let base = base.to_string();
                    let token = token.map(str::to_string);
                    let chunk = chunk.to_vec();
                    handles.push(scope.spawn(move || {
                        let result = trpc_query_batch(
                            &client,
                            &base,
                            token.as_deref(),
                            "products.byId",
                            &chunk,
                        );
                        (chunk_index, result)
                    }));
                }
                handles
                    .into_iter()
                    .filter_map(|handle| handle.join().ok())
                    .collect()
            });
        let mut ordered: Vec<Option<Result<Vec<Option<Value>>, (u16, Value)>>> =
            (0..detail_inputs.len().div_ceil(chunk_size))
                .map(|_| None)
                .collect();
        for (chunk_index, result) in batch_results {
            if let Some(slot) = ordered.get_mut(chunk_index) {
                *slot = Some(result);
            }
        }
        for (chunk_index, result) in ordered.into_iter().enumerate() {
            let start = chunk_index * chunk_size;
            match result {
                Some(Ok(values)) => {
                    for (offset, value) in values.into_iter().enumerate() {
                        if let Some(slot) = details.get_mut(start + offset) {
                            *slot = value;
                        }
                    }
                }
                _ => {
                    let end = (start + chunk_size).min(detail_inputs.len());
                    for index in start..end {
                        if let Ok(value) = trpc_query_value(
                            client,
                            base,
                            token,
                            "products.byId",
                            Some(&detail_inputs[index]),
                        ) {
                            details[index] = Some(value);
                        }
                    }
                }
            }
        }
    }

    let products: Vec<crate::catalog::RemoteProductInput> = seeds
        .iter()
        .zip(details.into_iter())
        .filter_map(|(seed, detail)| {
            let detail = detail?;
            live_product_from_detail(
                &seed.business,
                &seed.business_category,
                &seed.fallback_image,
                base,
                &detail,
            )
        })
        .collect();
    let businesses: Vec<crate::catalog::RemoteBusinessInput> = pending_businesses
        .into_iter()
        .map(|business| crate::catalog::RemoteBusinessInput {
            id: business.id.clone(),
            name: business.name,
            city: business.city.clone(),
            category: business.category,
            prep_minutes: business.prep_minutes,
            rating: business.rating,
            rating_count: business.rating_count,
            address: business.city,
            lat: business.lat,
            lng: business.lng,
            image_url: business.image_url,
            is_open: business.is_open,
        })
        .collect();

    let _ = prefetch.join();
    let mut all_urls = urls;
    for product in &products {
        if let Some(url) = product.image_url.as_ref() {
            all_urls.push(url.clone());
        }
    }
    crate::catalog_cache::write(base, &businesses, &products);
    // Download/cache media before announcing the catalog so the first visible
    // grid already has its images instead of a wall of skeletons.
    download_images(client, base, token, tx, &all_urls, 160);
    send_event(
        tx,
        CloudEvent::LiveCatalog {
            generation,
            businesses,
            products,
            next_cursor: next_cursor_out,
        },
    );
    true
}

fn apply_live_catalog_remap(
    s: &mut State,
    old_biz_base: usize,
    old_prod_base: usize,
    old_products: &[(String, String)],
    new_biz_base: usize,
    new_prod_base: usize,
) {
    let new_products = crate::catalog::products();
    let mut base_map: HashMap<(String, String), usize> = HashMap::new();
    for (idx, product) in new_products.iter().enumerate().take(new_prod_base) {
        base_map
            .entry((product.business.to_string(), product.name.to_string()))
            .or_insert(idx);
    }
    let mut remap = |idx: &mut usize| -> bool {
        if *idx >= old_prod_base {
            let local_pos = *idx - old_prod_base;
            let next = new_prod_base + local_pos;
            if next < new_products.len() {
                *idx = next;
                true
            } else {
                false
            }
        } else {
            let Some(key) = old_products.get(*idx) else {
                return false;
            };
            match base_map.get(key) {
                Some(&next) => {
                    *idx = next;
                    true
                }
                None => false,
            }
        }
    };
    s.favorites.retain_mut(&mut remap);
    s.migrate_favorites_to_ids();
    s.recent.retain_mut(&mut remap);
    s.cart.retain_mut(|item| {
        if !item.product_id.is_empty() {
            if let Some(next) = crate::catalog::product_index_by_id(&item.product_id) {
                item.product_idx = next;
                return true;
            }
            return false;
        }
        remap(&mut item.product_idx)
    });
    if let Some(view) = s.product_view.as_mut()
        && !remap(&mut view.idx)
    {
        s.product_view = None;
    }
    for order in s
        .orders
        .iter_mut()
        .chain(s.flow.iter_mut().filter_map(|f| f.order.as_mut()))
    {
        for item in &mut order.items {
            if !item.product_id.is_empty() {
                match crate::catalog::product_index_by_id(&item.product_id) {
                    Some(next) => item.product_idx = next,
                    None => item.product_idx = usize::MAX,
                }
            } else if !remap(&mut item.product_idx) {
                item.product_idx = usize::MAX;
            }
        }
    }

    let delta = new_biz_base as isize - old_biz_base as isize;
    if delta != 0 {
        let shift = |idx: &mut usize| {
            if *idx != usize::MAX && *idx >= old_biz_base {
                *idx = (*idx as isize + delta) as usize;
            }
        };
        for product in &mut s.merchant.products {
            shift(&mut product.business_idx);
        }
        for row in &mut s.merchant.hours {
            shift(&mut row.business_idx);
        }
        for category in &mut s.merchant.categories {
            shift(&mut category.business_idx);
        }
        for promo in &mut s.merchant.promotions {
            shift(&mut promo.business_idx);
        }
        for member in &mut s.merchant.team {
            shift(&mut member.business_idx);
        }
        if let Some(draft) = s.merchant.draft.as_mut() {
            shift(&mut draft.business_idx);
        }
        if let Some(draft) = s.merchant.hours_draft.as_mut() {
            shift(&mut draft.business_idx);
        }
        if let Some(draft) = s.merchant.promo_draft.as_mut() {
            shift(&mut draft.business_idx);
        }
        if let Some(draft) = s.merchant.category_draft.as_mut() {
            shift(&mut draft.business_idx);
        }
        if let Some(draft) = s.merchant.team_draft.as_mut() {
            shift(&mut draft.business_idx);
        }
    }
}

pub fn startup(s: &mut State) {
    if !s.cloud.enabled {
        return;
    }
    let base = s.cloud.base_url.clone();
    let token = s.cloud.token.clone();
    let tx = s.cloud.tx.clone();
    let offers_origin = crate::location::user_point(s);
    s.cloud.busy = true;
    s.cloud.catalog_loading = true;
    if s.cloud.token.is_some() {
        request_personalization_state(s);
    }
    let generation = s.cloud.catalog_generation.wrapping_add(1);
    s.cloud.catalog_generation = generation;
    s.cloud.catalog_cursor = None;
    s.cloud.catalog_page_loading = false;
    s.cloud.catalog_businesses.clear();
    s.cloud.catalog_products.clear();
    thread::spawn(move || {
        let Ok(client) = http_client() else {
            if let Some(cached) = crate::catalog_cache::read(&base) {
                let urls = catalog_image_urls(&cached.businesses, &cached.products);
                send_cached_media_events(&urls, &tx);
                send_event(
                    &tx,
                    CloudEvent::CachedCatalog {
                        generation,
                        businesses: cached.businesses,
                        products: cached.products,
                    },
                );
            } else {
                send_event(&tx, CloudEvent::CatalogUnavailable);
            }
            send_event(&tx, CloudEvent::AuthError("No se pudo iniciar el cliente HTTP.".to_string()));
            return;
        };
        // Always revalidate the catalog against LUMON Core so suspended or
        // edited businesses disappear; cached media still avoids re-downloads.
        // The disk catalog is only an offline fallback when the API fails.
        let offers_client = client.clone();
        let offers_base = base.clone();
        let offers_tx = tx.clone();
        thread::spawn(move || {
            fetch_promotion_offers(&offers_client, &offers_base, offers_origin, &offers_tx);
        });
        let catalog_client = client.clone();
        let catalog_base = base.clone();
        let catalog_token = token.clone();
        let catalog_tx = tx.clone();
        thread::spawn(move || {
            if !fetch_live_catalog(
                &catalog_client,
                &catalog_base,
                catalog_token.as_deref(),
                &catalog_tx,
                None,
                1,
                generation,
            ) {
                if let Some(cached) = crate::catalog_cache::read(&catalog_base) {
                    let urls = catalog_image_urls(&cached.businesses, &cached.products);
                    send_cached_media_events(&urls, &catalog_tx);
                    send_event(
                        &catalog_tx,
                        CloudEvent::CachedCatalog {
                            generation,
                            businesses: cached.businesses,
                            products: cached.products,
                        },
                    );
                } else {
                    send_event(&catalog_tx, CloudEvent::CatalogUnavailable);
                }
            }
        });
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
    });
}

pub fn submit_auth(s: &mut State) {
    if s.cloud.busy { return; }
    if s.auth.screen == crate::auth::Screen::SignIn
        && s.cloud.sign_in_retry_at.is_some_and(|until| until > Instant::now()) {
        return;
    }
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
    s.auth.contract_pending = false;
    let base = s.cloud.base_url.clone();
    spawn(s, move |tx| {
        let Ok(client) = http_client() else {
            send_event(tx, CloudEvent::AuthError("No se pudo iniciar el cliente HTTP.".to_string()));
            return;
        };
        let url = format!("{base}/auth/sign-in/email");
        let mut retry = None;
        match post_json_with_retry(&client, &url, None, &json!({ "email": email, "password": password }), &mut retry) {
            Ok((429, _, _)) => send_event(tx, CloudEvent::SignInLimited(retry)),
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
    s.auth.contract_pending = false;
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
    if let Some(message) = crate::auth::business_validation_error(&s.auth) {
        s.auth.error = Some(message);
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
    s.auth.contract_pending = role != Role::Cliente;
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
    crate::dev_env::var("LUMON_WEB_URL")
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

/// Start Apple sign-in through the public site's Apple auth provider. The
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
                "lumon-desktop/0.2 (https://github.com/otnel/lumon-desktop)",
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
                "lumon-desktop/0.2 (https://github.com/otnel/lumon-desktop)",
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

/// Reverse-geocode a map click with OpenStreetMap Nominatim. The modal keeps
/// its placeholder label until a real place name arrives; failures are silent
/// so the user can still apply the picked coordinates.
pub fn reverse_geocode_user_location(state: &mut State, lat: f32, lng: f32) {
    let tx = state.cloud.tx.clone();
    thread::spawn(move || {
        let Ok(client) = http_client() else {
            return;
        };
        let url = format!(
            "https://nominatim.openstreetmap.org/reverse?format=jsonv2&zoom=18&addressdetails=1&accept-language=es&lat={lat:.6}&lon={lng:.6}"
        );
        let response = client
            .get(&url)
            .header(
                "User-Agent",
                "lumon-desktop/0.2 (https://github.com/otnel/lumon-desktop)",
            )
            .timeout(Duration::from_secs(10))
            .send();
        let Ok(response) = response else {
            return;
        };
        if !response.status().is_success() {
            return;
        }
        let Ok(body) = response.json::<Value>() else {
            return;
        };
        let label = body
            .get("display_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if !label.trim().is_empty() {
            send_event(
                &tx,
                CloudEvent::UserReverseGeocodeResult { lat, lng, label },
            );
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

/// Persist the edited business location to the LUMON API when it is a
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
        .checked_sub(crate::catalog::business_base())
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

fn apply_remote_catalog(
    s: &mut State,
    businesses: Vec<crate::catalog::RemoteBusinessInput>,
    products: Vec<crate::catalog::RemoteProductInput>,
) -> bool {
    if businesses.is_empty() && products.is_empty() {
        return false;
    }
    let old_biz_base = crate::catalog::business_base();
    let old_prod_base = crate::catalog::product_base();
    let old_products: Vec<(String, String)> = crate::catalog::products()
        .iter()
        .map(|product| (product.business.to_string(), product.name.to_string()))
        .collect();
    crate::catalog::set_live(businesses, products);
    let new_biz_base = crate::catalog::business_base();
    let new_prod_base = crate::catalog::product_base();
    apply_live_catalog_remap(
        s,
        old_biz_base,
        old_prod_base,
        &old_products,
        new_biz_base,
        new_prod_base,
    );
    s.cloud.catalog_loaded = true;
    s.cloud.last_catalog = Some((
        crate::catalog::products().len(),
        crate::catalog::businesses().len(),
    ));
    true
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
                s.cloud.sign_in_retry_at = None;
                s.cloud.token = Some(token.clone());
                s.cloud.busy = false;
                s.cloud.status = CloudStatus::Online;
                store_token(&token);
                if s.auth.contract_pending {
                    crate::auth::record_contract_request(&crate::auth::Store::config(), &email, s);
                    s.auth.contract_pending = false;
                }
                crate::auth::apply_cloud_session(s, &email, role);
                if let Some(name) = name {
                    s.cloud_user_name = Some(name);
                }
                request_saved_address(s);
                if s.cloud.catalog_loaded {
                    if role == Role::Negocio {
                        request_merchant(s);
                    }
                } else {
                    request_live_catalog(s);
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
                if s.auth.contract_pending {
                    crate::auth::record_contract_request(&crate::auth::Store::config(), &email, s);
                    s.auth.contract_pending = false;
                }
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
            CloudEvent::SignInLimited(seconds) => {
                s.cloud.busy = false;
                s.cloud.sign_in_retry_at = seconds.and_then(|n| Instant::now().checked_add(Duration::from_secs(n)));
                let message = "Demasiados intentos. Espera antes de volver a iniciar sesión.".to_string();
                s.cloud.status = CloudStatus::Error(message.clone());
                s.auth.error = Some(message);
                s.auth.notice = None;
            }
            CloudEvent::AuthError(message) => {
                s.cloud.busy = false;
                s.auth.contract_pending = false;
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
                    && crate::dev_env::var("LUMON_DEV_SCREEN").is_none()
                {
                    crate::auth::apply_cloud_session(s, &email, role);
                    crate::toasts::push(
                        s,
                        tx,
                        "Sesión conectada",
                        crate::toasts::ToastKind::Success,
                    );
                }
                if s.role == Role::Negocio
                    && s.cloud.catalog_loaded
                    && !s.cloud.merchant_loaded
                    && s.cloud.token.is_some()
                {
                    request_merchant(s);
                }
            }
            CloudEvent::LiveCatalog {
                generation,
                businesses,
                products,
                next_cursor,
            } => {
                if generation != s.cloud.catalog_generation {
                    s.cloud.catalog_page_loading = false;
                    continue;
                }
                s.cloud.catalog_loading = false;
                s.cloud.catalog_page_loading = false;
                s.cloud.catalog_cursor = next_cursor;
                for business in businesses {
                    if !business.id.is_empty()
                        && s.cloud.catalog_businesses.iter().any(|item| item.id == business.id)
                    {
                        continue;
                    }
                    s.cloud.catalog_businesses.push(business);
                }
                for product in products {
                    if !product.id.is_empty()
                        && s.cloud.catalog_products.iter().any(|item| item.id == product.id)
                    {
                        continue;
                    }
                    s.cloud.catalog_products.push(product);
                }
                let merged_businesses = s.cloud.catalog_businesses.clone();
                let merged_products = s.cloud.catalog_products.clone();
                if !apply_remote_catalog(s, merged_businesses, merged_products) {
                    continue;
                }
                if s.role == Role::Negocio && !s.cloud.merchant_loaded && s.cloud.token.is_some() {
                    request_merchant(s);
                }
            }
            CloudEvent::CachedCatalog {
                generation,
                businesses,
                products,
            } => {
                if generation != s.cloud.catalog_generation {
                    continue;
                }
                s.cloud.catalog_loading = false;
                s.cloud.catalog_page_loading = false;
                s.cloud.catalog_cursor = None;
                s.cloud.catalog_businesses = businesses.clone();
                s.cloud.catalog_products = products.clone();
                let urls = catalog_image_urls(&businesses, &products);
                if !apply_remote_catalog(s, businesses, products) {
                    continue;
                }
                let has_missing = urls
                    .iter()
                    .any(|url| crate::catalog_cache::read_image(url).is_none());
                if has_missing {
                    let image_tx = s.cloud.tx.clone();
                    let image_base = s.cloud.base_url.clone();
                    let image_token = s.cloud.token.clone();
                    thread::spawn(move || {
                        if let Ok(client) = http_client() {
                            download_images(
                                &client,
                                &image_base,
                                image_token.as_deref(),
                                &image_tx,
                                &urls,
                                160,
                            );
                        }
                    });
                }
                if s.role == Role::Negocio && !s.cloud.merchant_loaded && s.cloud.token.is_some() {
                    request_merchant(s);
                }
            }
            CloudEvent::CatalogSearchResults {
                generation,
                query,
                businesses,
                products,
                next_cursor,
            } => {
                if generation != s.cloud.catalog_search_generation {
                    continue;
                }
                if s.search.text.trim() != query {
                    s.cloud.catalog_search_loading = false;
                    s.cloud.catalog_search_query = None;
                    continue;
                }
                s.cloud.catalog_search_loading = false;
                s.cloud.catalog_search_query = None;
                s.cloud.catalog_search_active = Some(query);
                s.cloud.catalog_search_cursor = next_cursor;
                for product in &products {
                    if !product.id.is_empty()
                        && !s.cloud.catalog_search_ids.iter().any(|id| id == &product.id)
                    {
                        s.cloud.catalog_search_ids.push(product.id.clone());
                    }
                }
                if businesses.is_empty() && products.is_empty() {
                    continue;
                }
                for business in businesses {
                    if !business.id.is_empty()
                        && !s.cloud.catalog_businesses.iter().any(|item| item.id == business.id)
                    {
                        s.cloud.catalog_businesses.push(business);
                    }
                }
                for product in products {
                    if !product.id.is_empty()
                        && !s.cloud.catalog_products.iter().any(|item| item.id == product.id)
                    {
                        s.cloud.catalog_products.push(product);
                    }
                }
                let merged_businesses = s.cloud.catalog_businesses.clone();
                let merged_products = s.cloud.catalog_products.clone();
                if !apply_remote_catalog(s, merged_businesses, merged_products) {
                    continue;
                }
            }
            CloudEvent::CatalogSearchUnavailable { generation } => {
                if generation != s.cloud.catalog_search_generation {
                    continue;
                }
                s.cloud.catalog_search_loading = false;
                s.cloud.catalog_search_query = None;
            }
            CloudEvent::CatalogUnavailable => {
                s.cloud.catalog_loading = false;
                s.cloud.catalog_page_loading = false;
                if s.role == Role::Negocio && !s.cloud.merchant_loaded && s.cloud.token.is_some() {
                    request_merchant(s);
                }
            }
            CloudEvent::PromotionOffers(offers) => {
                s.cloud.discovery.offers = offers;
            }
            CloudEvent::Personalization { learning_enabled, product_ids } => {
                s.cloud.personalization_loaded = true;
                s.cloud.personalization_loading = false;
                s.personalization.learning_enabled = learning_enabled;
                s.cloud.recommendations = product_ids;
            }
            CloudEvent::MerchantData { business, products } => {
                s.cloud.merchant_loaded = true;
                let Some(email) = s.account.as_ref().filter(|a| a.role == Role::Negocio && s.role == Role::Negocio).map(|a| a.email.clone()) else {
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
                                || (b.cloud_id.is_none() && b.name == biz.name))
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
                let biz_idx = crate::catalog::business_base() + pos;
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
                if s.account.as_ref().is_some_and(|a| a.role == Role::Negocio) { s.cloud.merchant_orders = orders; }
            }
            CloudEvent::MerchantReviews(reviews) => {
                if s.account.as_ref().is_some_and(|a| a.role == Role::Negocio) { s.cloud.merchant_reviews = reviews; }
            }
            CloudEvent::RemoteImage {
                key,
                bytes,
                scaled,
            } => {
                let is_tile = key.starts_with("tile/");
                if is_tile {
                    s.cloud.requested_tiles.remove(&key);
                    s.cloud.tile_inflight = s.cloud.tile_inflight.saturating_sub(1);
                }
                // Drop stale pan/zoom arrivals before decoding; disk cache still
                // keeps them for when the viewport returns.
                if !is_tile || s.cloud.active_tiles.contains(&key) {
                    if let Some(photos) = s.photos.as_mut() {
                        photos.load_remote(&key, bytes, scaled);
                    }
                }
            }
            CloudEvent::TileFailed { key } => {
                s.cloud.requested_tiles.remove(&key);
                s.cloud.tile_inflight = s.cloud.tile_inflight.saturating_sub(1);
                if s.cloud.active_tiles.contains(&key) {
                    s.cloud
                        .tile_failures
                        .insert(key, Instant::now() + Duration::from_secs(3));
                    // Recompute the viewport next poll; per-tile backoff prevents
                    // a single failed tile from stalling the rest of the map.
                    s.cloud.map_tile_key = None;
                }
            }
            CloudEvent::UserGeocodeResult { lat, lng, label } => {
                s.location_draft.lat.replace_text(format!("{lat:.6}"));
                s.location_draft.lng.replace_text(format!("{lng:.6}"));
                let current = s.location_draft.label.text.trim().to_string();
                if (current.is_empty()
                    || s.location_draft.label_auto
                    || current == crate::location::MAP_PICK_LABEL)
                    && !label.trim().is_empty()
                {
                    s.location_draft.label.replace_text(
                        label.split(',').take(2).collect::<Vec<_>>().join(","),
                    );
                    s.location_draft.label_auto = true;
                }
                // The coordinates now match the label (even when the user
                // typed the query themselves), so the gate offers confirmation.
                s.location_draft.label_auto = true;
                let settled = s.location_draft.label.text.trim().to_string();
                if !settled.is_empty() {
                    s.location_draft.resolved_label = Some(settled);
                }
                s.location_draft.map_center = Some((lat, lng));
                s.location_draft.map_drag_start = None;
                s.location_draft.error = None;
                // Clean post-login location gate stage one: a resolved search
                // autosaves and transitions straight into the app. On the full
                // map stage it only centers/pins until the user confirms.
                crate::location::autosave_setup_if_ready(s);
                crate::toasts::push(
                    s,
                    tx,
                    "Ubicación encontrada",
                    crate::toasts::ToastKind::Success,
                );
            }
            CloudEvent::UserReverseGeocodeResult { lat, lng, label } => {
                crate::location::apply_reverse_geocode(s, lat, lng, &label);
            }
            CloudEvent::UserGeocodeError(message) => {
                s.location_draft.error = Some(message);
            }
            CloudEvent::DeviceLocationResult { lat, lng } => {
                s.location_draft.lat.replace_text(format!("{lat:.6}"));
                s.location_draft.lng.replace_text(format!("{lng:.6}"));
                let current = s.location_draft.label.text.trim().to_string();
                if current.is_empty()
                    || s.location_draft.label_auto
                    || current == crate::location::MAP_PICK_LABEL
                {
                    s.location_draft.label.replace_text("Mi ubicación");
                    s.location_draft.label_auto = true;
                }
                let settled = s.location_draft.label.text.trim().to_string();
                if !settled.is_empty() {
                    s.location_draft.resolved_label = Some(settled);
                }
                s.location_draft.map_center = Some((lat, lng));
                s.location_draft.map_drag_start = None;
                s.location_draft.error = None;
                crate::location::autosave_setup_if_ready(s);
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
            CloudEvent::CheckoutPrepared(prepared) => {
                let summary = prepared.address_summary.clone();
                if let Some(flow) = s.flow.as_mut() {
                    flow.preparing = false;
                    flow.prepare_error = None;
                    flow.submit_error = None;
                    if flow.fulfillment == crate::shop::Fulfillment::Delivery {
                        if let Some(summary) = summary {
                            flow.address.replace_text(summary);
                        }
                    }
                    flow.prepared = Some(prepared);
                }
            }
            CloudEvent::CheckoutFailed(message) => {
                if let Some(flow) = s.flow.as_mut() {
                    flow.preparing = false;
                    flow.prepare_error = Some(message);
                }
            }
            CloudEvent::OrderPlaced {
                reference,
                total,
                subtotal,
                fee,
                service_fee,
            } => {
                crate::shop::finish_remote_order(
                    s,
                    tx,
                    reference,
                    total,
                    subtotal,
                    fee,
                    service_fee,
                );
                let ring = tx.focus_visible();
                tx.focus_when_shown("done-close", ring);
            }
            CloudEvent::OrderFailed { message, proof_id } => {
                crate::shop::fail_remote_order(s, message, proof_id);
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
    if let Some(deadline) = s.cloud.catalog_search_debounce {
        let now = Instant::now();
        if now >= deadline {
            s.cloud.catalog_search_debounce = None;
            let scheduled = s.cloud.catalog_search_scheduled.take();
            let query = s.search.text.trim().to_owned();
            if scheduled.as_deref() == Some(query.as_str()) && !query.is_empty() {
                start_catalog_search(s, query);
                changed = true;
            }
        } else {
            tx.wake_after(deadline.saturating_duration_since(now));
        }
    }
    if s.cloud.tile_inflight > 0 {
        tx.wake_after(Duration::from_millis(16));
    } else if !s.cloud.tile_failures.is_empty() {
        tx.wake_after(Duration::from_millis(400));
    }
    if let Some(until) = s.cloud.sign_in_retry_at {
        if until <= Instant::now() {
            s.cloud.sign_in_retry_at = None;
        } else {
            tx.wake_after(Duration::from_secs(1));
        }
        changed = true;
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
    fn business_card_coords_use_real_api_location_and_never_a_placeholder() {
        assert_eq!(
            business_card_coords(&json!({ "lat": 9.9932252, "lng": -83.0324246 })),
            (9.9932252, -83.0324246)
        );
        assert_eq!(business_card_coords(&json!({ "name": "Sin coordenadas" })), (0.0, 0.0));
        assert_eq!(business_card_coords(&json!({ "lat": 9.9 })), (0.0, 0.0));
        assert_eq!(
            business_card_coords(&json!({ "lat": 0.0, "lng": 0.0 })),
            (0.0, 0.0)
        );
    }

    #[test]
    fn stale_catalog_generation_is_ignored_and_next_cursor_is_kept() {
        let mut state = State::default();
        state.cloud.enabled = true;
        state.cloud.catalog_loading = true;
        state.cloud.catalog_generation = 5;
        state
            .cloud
            .tx
            .send(CloudEvent::LiveCatalog {
                generation: 4,
                businesses: Vec::new(),
                products: Vec::new(),
                next_cursor: Some("stale-cursor".into()),
            })
            .unwrap();
        let mut tx = rune::Tx::default();
        let _ = poll(&mut state, &mut tx);
        assert!(state.cloud.catalog_cursor.is_none());
        assert!(state.cloud.catalog_loading, "stale response must not settle the active request");
        state
            .cloud
            .tx
            .send(CloudEvent::LiveCatalog {
                generation: 5,
                businesses: Vec::new(),
                products: Vec::new(),
                next_cursor: Some("next-cursor".into()),
            })
            .unwrap();
        let _ = poll(&mut state, &mut tx);
        assert_eq!(state.cloud.catalog_cursor.as_deref(), Some("next-cursor"));
        assert!(!state.cloud.catalog_loading);
    }

    #[test]
    fn catalog_search_debounces_and_ignores_stale_generations() {
        fn search_product(id: &str, name: &str) -> crate::catalog::RemoteProductInput {
            crate::catalog::RemoteProductInput {
                id: id.into(),
                business_id: "biz-cafe".into(),
                name: name.into(),
                description: "Cafe de altura".into(),
                price: 2500,
                business: "Cafe Central".into(),
                category: "Comercios".into(),
                sector: "Comercios".into(),
                options: Vec::new(),
                image_url: None,
            }
        }
        let mut state = State::default();
        state.cloud.enabled = true;
        state.search.replace_text("pan");
        refresh_catalog_page_now(&mut state);
        let first_generation = state.cloud.catalog_search_generation;
        let first_deadline = state.cloud.catalog_search_debounce;
        assert_eq!(state.cloud.catalog_search_scheduled.as_deref(), Some("pan"));
        assert!(first_deadline.is_some());
        assert!(state.cloud.catalog_search_active.is_none());
        refresh_catalog_page_now(&mut state);
        assert_eq!(state.cloud.catalog_search_generation, first_generation);
        assert_eq!(state.cloud.catalog_search_debounce, first_deadline);

        state.search.replace_text("panaderia");
        refresh_catalog_page_now(&mut state);
        let generation = state.cloud.catalog_search_generation;
        assert!(generation > first_generation);
        assert_eq!(
            state.cloud.catalog_search_scheduled.as_deref(),
            Some("panaderia")
        );

        let mut tx = rune::Tx::default();
        state
            .cloud
            .tx
            .send(CloudEvent::CatalogSearchResults {
                generation: first_generation,
                query: "pan".into(),
                businesses: Vec::new(),
                products: vec![search_product("stale-product", "Pan viejo")],
                next_cursor: Some("stale".into()),
            })
            .unwrap();
        let _ = poll(&mut state, &mut tx);
        assert!(state.cloud.catalog_search_active.is_none());
        assert!(state.cloud.catalog_search_ids.is_empty());
        assert!(state.cloud.catalog_search_cursor.is_none());

        state
            .cloud
            .tx
            .send(CloudEvent::CatalogSearchResults {
                generation,
                query: "panaderia".into(),
                businesses: vec![crate::catalog::RemoteBusinessInput {
                    id: "biz-cafe".into(),
                    name: "Cafe Central".into(),
                    city: "Costa Rica".into(),
                    category: "Comercios".into(),
                    prep_minutes: 15,
                    rating: 4.5,
                    rating_count: 10,
                    address: "Costa Rica".into(),
                    lat: 9.99,
                    lng: -83.03,
                    image_url: None,
                    is_open: Some(true),
                }],
                products: vec![search_product("prod-cafe", "Cafe Negro")],
                next_cursor: Some("next-page".into()),
            })
            .unwrap();
        let _ = poll(&mut state, &mut tx);
        assert_eq!(
            state.cloud.catalog_search_active.as_deref(),
            Some("panaderia")
        );
        assert_eq!(state.cloud.catalog_search_cursor.as_deref(), Some("next-page"));
        assert_eq!(state.cloud.catalog_search_ids, vec!["prod-cafe".to_string()]);
        assert!(!state.cloud.catalog_search_loading);
        let matches = state.results.products(&state);
        let shows_server_result = matches
            .visible
            .iter()
            .any(|(idx, _)| crate::catalog::products()[*idx].name == "Cafe Negro");
        crate::catalog::clear_live();
        assert!(
            shows_server_result,
            "server-ranked result must render even when the local term does not match"
        );
    }

    #[test]
    fn friendly_checkout_errors_are_actionable() {
        let wait = json!({
            "error": {
                "json": {
                    "message": "checkout.refusal.verificationWait",
                    "data": { "details": { "readyAt": now_ms() + 15_000 } }
                }
            }
        });
        let text = friendly_trpc_error(409, &wait);
        assert!(text.contains("verificación"), "{text}");
        assert!(text.contains(" s "), "{text}");

        let cash = json!({
            "error": {
                "json": {
                    "message": "checkout.refusal.cashLocked",
                    "data": { "details": { "confirmedSINPE": 3 } }
                }
            }
        });
        let text = friendly_trpc_error(409, &cash);
        assert!(text.contains("llevas 3"), "{text}");

        let closed = json!({ "error": { "json": { "message": "checkout.businessClosed" } } });
        assert!(friendly_trpc_error(400, &closed).contains("cerrado"));

        let refused = json!({
            "error": {
                "json": {
                    "message": "checkout.refusal.addressNotFound",
                    "data": { "details": null }
                }
            }
        });
        assert!(friendly_trpc_error(400, &refused).contains("direcciones"));

        let domain_sentence = json!({
            "error": { "json": { "message": "El comprobante no coincide con el monto." } }
        });
        assert_eq!(
            friendly_trpc_error(400, &domain_sentence),
            "El comprobante no coincide con el monto."
        );

        let opaque_key = json!({ "error": { "json": { "message": "some.internal_key" } } });
        assert!(friendly_trpc_error(400, &opaque_key).starts_with("No se pudo completar"));

        let expired = json!({ "error": { "json": { "message": "checkout.refusal.emptyCart" } } });
        assert_eq!(friendly_trpc_error(400, &expired), "Tu carrito está vacío.");

        let offline = json!({ "message": "Sin conexión con el servidor: error sending request" });
        assert_eq!(
            friendly_trpc_error(0, &offline),
            "Sin conexión con el servidor. Revisa tu internet e intenta de nuevo."
        );
    }

    #[test]
    fn place_input_carries_only_server_owned_checkout_references() {
        let prepared = PreparedCheckout {
            business_id: "biz_demo".to_string(),
            business_name: "Demo".to_string(),
            location_id: Some("loc_demo".to_string()),
            address_id: None,
            quote_id: Some("quote_demo".to_string()),
            total_minor: 4_000,
            subtotal_minor: 4_000,
            delivery_fee_minor: 0,
            sinpe_recipient: Some("Demo".to_string()),
            sinpe_phone: Some("+50688888888".to_string()),
            sinpe_available: true,
            cash_locked: true,
            cash_required: 10,
            confirmed_sinpe: 0,
            wait_ms: 70_000,
            prepared_at_ms: 1,
            address_summary: None,
        };
        let request = RemoteOrderRequest {
            fulfilment: Fulfillment::Pickup,
            payment: Payment::Sinpe,
            address: String::new(),
            sinpe_ref: String::new(),
            receipt: None,
            items: Vec::new(),
            client_request_id: "desktop-test-1".to_string(),
            proof_id: None,
            prepared,
        };
        let with_proof = place_input(&request, Some("payproof_demo"));
        assert_eq!(with_proof["fulfilment"], "PICKUP");
        assert_eq!(with_proof["paymentMethod"], "SINPE_MOVIL");
        assert_eq!(with_proof["clientRequestId"], "desktop-test-1");
        assert_eq!(with_proof["tipMinor"], 0);
        assert_eq!(with_proof["locationId"], "loc_demo");
        assert_eq!(with_proof["quoteId"], "quote_demo");
        assert_eq!(with_proof["paymentProofId"], "payproof_demo");
        assert!(with_proof.get("addressId").is_none());
        assert!(with_proof.get("totalMinor").is_none());

        let without_proof = place_input(&request, None);
        assert!(without_proof.get("paymentProofId").is_none());
    }

    #[test]
    fn live_catalog_remap_keeps_stable_favorite_cart_and_order_ids() {
        use crate::catalog::{
            RemoteBusinessInput, RemoteProductInput, clear_live, set_live,
        };
        let business = |id: &str, name: &str| RemoteBusinessInput {
            id: id.into(),
            name: name.into(),
            city: "Limon".into(),
            category: "Comercios".into(),
            prep_minutes: 20,
            rating: 0.0,
            rating_count: 0,
            address: "Limon".into(),
            lat: 9.99,
            lng: -83.03,
            image_url: None,
            is_open: Some(true),
        };
        let product = |business_id: &str, business: &str, id: &str, name: &str| {
            RemoteProductInput {
                id: id.into(),
                business_id: business_id.into(),
                name: name.into(),
                description: String::new(),
                price: 1500,
                business: business.into(),
                category: "Comercios".into(),
                sector: "Comercios".into(),
                options: Vec::new(),
                image_url: None,
            }
        };
        let snapshot = || -> (usize, usize, Vec<(String, String)>) {
            (
                crate::catalog::business_base(),
                crate::catalog::product_base(),
                crate::catalog::products()
                    .iter()
                    .map(|p| (p.business.to_string(), p.name.to_string()))
                    .collect(),
            )
        };
        let (old_biz, old_prod, old_products) = snapshot();
        set_live(
            vec![business("biz-a", "Alfa"), business("biz-b", "Beta")],
            vec![
                product("biz-a", "Alfa", "prod-a", "Producto A"),
                product("biz-b", "Beta", "prod-b", "Producto B"),
            ],
        );
        let (new_biz, new_prod, _) = snapshot();
        let mut state = State::default();
        state.favorite_ids = vec!["prod-b".into()];
        state.cart.push(crate::shop::CartItem {
            product_idx: 1,
            product_id: "prod-b".into(),
            qty: 1,
            choices: Vec::new(),
            unit_price: 1500,
        });
        state.orders.push(crate::shop::PlacedOrder {
            number: "LM-1".into(),
            items: state.cart.clone(),
            fulfillment: crate::shop::Fulfillment::Pickup,
            payment: crate::shop::Payment::Cash,
            address: String::new(),
            payment_note: String::new(),
            subtotal: 1500,
            fee: 0,
            service_fee: 0,
            total: 1500,
        });
        apply_live_catalog_remap(
            &mut state,
            old_biz,
            old_prod,
            &old_products,
            new_biz,
            new_prod,
        );
        assert_eq!(state.favorite_ids, vec!["prod-b".to_string()]);
        assert_eq!(state.favorite_indices(), vec![1]);
        assert!(state.is_favorite(1));

        // Reorder the live catalog: stable ids resolve to the new positions.
        let (reorder_biz, reorder_prod, reorder_products) = snapshot();
        set_live(
            vec![business("biz-b", "Beta"), business("biz-a", "Alfa")],
            vec![
                product("biz-b", "Beta", "prod-b", "Producto B"),
                product("biz-a", "Alfa", "prod-a", "Producto A"),
            ],
        );
        let (swapped_biz, swapped_prod, _) = snapshot();
        apply_live_catalog_remap(
            &mut state,
            reorder_biz,
            reorder_prod,
            &reorder_products,
            swapped_biz,
            swapped_prod,
        );
        assert_eq!(state.favorite_indices(), vec![0]);
        assert_eq!(state.cart[0].resolved_index(), Some(0));
        assert_eq!(state.orders[0].items[0].resolved_index(), Some(0));
        clear_live();
    }

    #[test]
    fn live_catalog_replaces_bundled_base_and_remaps_indices() {
        use crate::catalog::{
            RemoteBusinessInput, RemoteProductInput, clear_live, live_loaded, set_live,
        };
        let mut state = State::default();
        state.favorites = vec![0];
        state.recent = vec![1];
        let old_biz_base = crate::catalog::business_base();
        let old_prod_base = crate::catalog::product_base();
        let old_products: Vec<(String, String)> = crate::catalog::products()
            .iter()
            .map(|product| (product.business.to_string(), product.name.to_string()))
            .collect();
        let business = |name: &str| RemoteBusinessInput {
            id: String::new(),
            name: name.to_string(),
            city: "Limón".to_string(),
            category: "Restaurantes".to_string(),
            prep_minutes: 25,
            rating: 0.0,
            rating_count: 0,
            address: "Limón".to_string(),
            lat: 9.99,
            lng: -83.03,
            image_url: None,
            is_open: Some(name == "Demo"),
        };
        let product = |business: &str, name: &str| RemoteProductInput {
            id: String::new(),
            business_id:String::new(),
            name: name.to_string(),
            description: String::new(),
            price: 750,
            business: business.to_string(),
            category: "Platos fuertes".to_string(),
            sector: "Comida y Bebidas".to_string(),
            options: Vec::new(),
            image_url: None,
        };
        set_live(
            vec![business("Demo"), business("Negocio de prueba 0")],
            vec![
                product("Demo", "Pan largo"),
                product("Negocio de prueba 0", "Pollo asado de prueba"),
            ],
        );
        assert!(live_loaded());
        assert_eq!(crate::catalog::businesses()[0].name, "Demo");
        assert_eq!(crate::catalog::businesses()[0].is_open, Some(true));
        assert_eq!(crate::catalog::businesses()[0].availability_label(), Some("Abierto"));
        assert_eq!(crate::catalog::businesses()[1].is_open, Some(false));
        assert_eq!(crate::catalog::businesses()[1].availability_label(), Some("Cerrado"));
        assert_eq!(crate::catalog::products()[0].name, "Pan largo");
        let new_biz_base = crate::catalog::business_base();
        let new_prod_base = crate::catalog::product_base();
        assert_eq!(new_biz_base, 2);
        assert_eq!(new_prod_base, 2);
        apply_live_catalog_remap(
            &mut state,
            old_biz_base,
            old_prod_base,
            &old_products,
            new_biz_base,
            new_prod_base,
        );
        assert_eq!(state.favorites, vec![1]);
        assert!(state.recent.is_empty());
        clear_live();
        assert!(!live_loaded());
        assert_eq!(
            crate::catalog::business_base(),
            6
        );
        assert_eq!(
            crate::catalog::product_base(),
            68
        );
    }

    #[test]
    #[ignore]
    fn live_catalog_fetch_returns_demo_and_options() {
        let base = std::env::var("LUMON_API_URL")
            .unwrap_or_else(|_| "https://api.pymeshub.lat".to_string());
        let (tx, rx) = mpsc::channel();
        let worker_tx = tx.clone();
        let worker_base = base.clone();
        std::thread::spawn(move || {
            if let Ok(client) = http_client() {
                let _ = fetch_live_catalog(&client, &worker_base, None, &worker_tx, None, 50, 1);
            }
        });
        let mut found = None;
        while let Ok(event) = rx.recv_timeout(Duration::from_secs(45)) {
            if let CloudEvent::LiveCatalog {
                businesses, products, ..
            } = event
            {
                found = Some((businesses, products));
                break;
            }
        }
        let (businesses, products) = found.expect("live catalog event");
        assert!(
            businesses.len() >= 7,
            "expected every live business, got {}",
            businesses.len()
        );
        assert!(
            businesses.iter().any(|business| business.name == "Demo"),
            "live catalog must include Demo"
        );
        let pan = products
            .iter()
            .find(|product| product.business == "Demo" && product.name == "Pan largo")
            .expect("Demo Pan largo");
        assert_eq!(pan.price, 750);
        let with_options = products
            .iter()
            .find(|product| product.business == "Demo" && product.name == "demo")
            .expect("Demo product with options");
        assert_eq!(with_options.options.len(), 2);
        assert!(with_options.options.iter().all(|group| group.required));
    }

    #[test]
    fn desktop_sign_in_preserves_input_and_honors_server_delay() {
        use std::io::{BufRead, BufReader, Read, Write};
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut state = State::default();
        state.auth.open = true;
        state.cloud.enabled = true;
        state.cloud.base_url = format!("http://{}", socket.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = socket.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut size = 0;
            for line in reader.by_ref().lines() {
                let line = line.unwrap();
                if line.is_empty() {
                    break;
                }
                if let Some(length) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    size = length.trim().parse::<usize>().unwrap();
                }
            }
            let mut bytes = vec![0; size];
            reader.read_exact(&mut bytes).unwrap();
            let body: Value = serde_json::from_slice(&bytes).unwrap();
            assert!(body["email"] == "input@example.test");
            assert!(body["password"] == "Example-123!");
            stream.write_all(b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 31\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}").unwrap();
        });
        let mut rt = rune::Runtime::new(
            state,
            crate::view::view,
            (1280., 800.),
            rune::Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.frame(0.);
        for (key, value) in [
            ("auth-email", "input@example.test"),
            ("auth-password", "Example-123!"),
        ] {
            rt.click(key);
            rt.paste(value);
            rt.frame(1. / 60.);
        }
        rt.click("auth-submit");
        assert!(rt.state.cloud.busy);
        let event = rt
            .state
            .cloud
            .rx
            .recv_timeout(Duration::from_secs(8))
            .unwrap();
        assert!(matches!(event, CloudEvent::SignInLimited(Some(31))));
        server.join().unwrap();
        let old = rt.state.cloud.status.clone();
        rt.state.cloud.base_url.clear();
        submit_auth(&mut rt.state);
        assert_eq!(rt.state.cloud.status, old);
        rt.state.cloud.busy = false;
        rt.state.cloud.sign_in_retry_at = Some(Instant::now() + Duration::from_secs(31));
        submit_auth(&mut rt.state);
        assert!(!rt.state.cloud.busy);
        assert!(
            error_message(429, &json!({"message":"Too many requests"})).starts_with("Demasiados")
        );
    }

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
    #[ignore = "network: probes the configured LUMON API"]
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
