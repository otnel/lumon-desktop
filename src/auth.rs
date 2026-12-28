//! Local account authentication and email verification.
//!
//! Accounts live in a small local store under the user's config directory
//! (`accounts.txt`, `session.txt`, `email-outbox.txt`). Passwords are stored as
//! salted PBKDF2-HMAC-SHA-256 digests; raw passwords are never written. Because
//! this repository has no backend or SMTP credentials, verification codes are
//! delivered to the local outbox and shown in the verify screen as a local
//! delivery preview. No secrets are committed or sent over the network.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rune::{
    Align, Autofill, El, Icon, InputMode, ScrollSpec, TextEdit, col, el, icon, row, text,
    text_input,
};

use crate::icons::{BEACON, CHECK_ICON, LOCK_ICON, MAIL_ICON, STORE_ICON, TRUCK_ICON, USER_ICON};
use crate::auth_validate;
use crate::theme::{self, Tokens};
use crate::view::interactive;
use crate::{Role, State};

const PBKDF2_ROUNDS: u32 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    SignIn,
    Register,
    Verify,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub email: String,
    pub role: Role,
}

pub struct AuthState {
    pub open: bool,
    pub screen: Screen,
    pub email: TextEdit,
    pub reveal: [bool; 2],
    pub password: TextEdit,
    pub confirm: TextEdit,
    pub first_name: TextEdit,
    pub middle_name: TextEdit,
    pub last_name: TextEdit,
    pub second_last_name: TextEdit,
    pub cedula: TextEdit,
    pub terms_accepted: bool,
    pub age_confirmed: bool,
    pub privacy_accepted: bool,
    pub code: TextEdit,
    pub role: Role,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub local_code: Option<String>,
    pub pending_email: Option<String>,
}

impl Default for AuthState {
    fn default() -> Self {
        Self {
            open: false,
            screen: Screen::SignIn,
            email: TextEdit::default(),
            reveal: [false; 2],
            password: TextEdit::default(),
            confirm: TextEdit::default(),
            first_name: TextEdit::default(),
            middle_name: TextEdit::default(),
            last_name: TextEdit::default(),
            second_last_name: TextEdit::default(),
            cedula: TextEdit::default(),
            terms_accepted: false,
            age_confirmed: false,
            privacy_accepted: false,
            code: TextEdit::default(),
            role: Role::Cliente,
            error: None,
            notice: None,
            local_code: None,
            pending_email: None,
        }
    }
}

#[derive(Clone, Debug)]
struct Account {
    email: String,
    role: Role,
    verified: bool,
    salt: String,
    hash: String,
    code_hash: String,
}

#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn config() -> Self {
        Self {
            dir: config_dir().unwrap_or_else(|| std::env::temp_dir().join("lumon-desktop")),
        }
    }

    #[cfg(test)]
    pub fn at(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn accounts_path(&self) -> PathBuf {
        self.dir.join("accounts.txt")
    }

    fn session_path(&self) -> PathBuf {
        self.dir.join("session.txt")
    }

    fn outbox_path(&self) -> PathBuf {
        self.dir.join("email-outbox.txt")
    }

    fn load_accounts(&self) -> Vec<Account> {
        let Ok(text) = fs::read_to_string(self.accounts_path()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for line in text.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 6 {
                continue;
            }
            let Some(role) = parse_role(parts[1]) else {
                continue;
            };
            out.push(Account {
                email: parts[0].trim().to_ascii_lowercase(),
                role,
                verified: parts[2] == "1",
                salt: parts[3].to_string(),
                hash: parts[4].to_string(),
                code_hash: parts[5].to_string(),
            });
        }
        out
    }

    fn save_accounts(&self, accounts: &[Account]) -> bool {
        if fs::create_dir_all(&self.dir).is_err() {
            return false;
        }
        let mut out = String::new();
        for a in accounts {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                a.email,
                role_code(a.role),
                if a.verified { "1" } else { "0" },
                a.salt,
                a.hash,
                a.code_hash
            ));
        }
        fs::write(self.accounts_path(), out.as_bytes()).is_ok()
    }

    fn read_session(&self) -> Option<Session> {
        let text = fs::read_to_string(self.session_path()).ok()?;
        let line = text.lines().next()?.trim();
        if let Some((email, role)) = line.split_once('\t') {
            let email = email.trim().to_ascii_lowercase();
            if !email.is_empty()
                && let Some(role) = parse_role(role)
            {
                return Some(Session { email, role });
            }
        }
        let email = line.to_ascii_lowercase();
        let account = self
            .load_accounts()
            .into_iter()
            .find(|a| a.email == email && a.verified)?;
        Some(Session {
            email: account.email,
            role: account.role,
        })
    }

    fn write_cloud_session(&self, email: &str, role: Role) -> bool {
        if fs::create_dir_all(&self.dir).is_err() {
            return false;
        }
        fs::write(
            self.session_path(),
            format!("{}\t{}\n", email.trim().to_ascii_lowercase(), role_code(role)).as_bytes(),
        )
        .is_ok()
    }

    fn write_session(&self, email: &str) -> bool {
        if fs::create_dir_all(&self.dir).is_err() {
            return false;
        }
        fs::write(self.session_path(), format!("{email}\n").as_bytes()).is_ok()
    }

    fn clear_session(&self) -> bool {
        fs::remove_file(self.session_path()).is_ok()
    }

    fn write_outbox(&self, email: &str, code: &str) -> bool {
        if fs::create_dir_all(&self.dir).is_err() {
            return false;
        }
        let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.outbox_path())
        else {
            return false;
        };
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        writeln!(
            file,
            "To: {email}\nSubject: Verifica tu correo de LUMON\nDate: {stamp}\n\nCódigo: {code}\n---"
        )
        .is_ok()
    }
}

fn config_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(appdata).join("lumon-desktop"));
        }
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join("lumon-desktop"));
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(home).join(".config").join("lumon-desktop"));
    }
    None
}

fn role_code(role: Role) -> &'static str {
    match role {
        Role::Cliente => "cliente",
        Role::CourierAdmin => "courier",
        Role::Negocio => "negocio",
    }
}

fn parse_role(value: &str) -> Option<Role> {
    match value.trim().to_ascii_lowercase().as_str() {
        "cliente" | "customer" => Some(Role::Cliente),
        "courier" | "courieradmin" | "courier_admin" => Some(Role::CourierAdmin),
        "negocio" | "merchant" => Some(Role::Negocio),
        _ => None,
    }
}

pub fn load_into(state: &mut State) {
    load_into_store(state, &Store::config());
}

pub fn load_into_store(state: &mut State, store: &Store) {
    if let Some(session) = store.read_session() {
        apply_session(state, session);
        state.auth.open = false;
        state.landing = false;
    } else {
        state.auth.open = true;
        state.auth.screen = Screen::SignIn;
        state.account = None;
        state.landing = true;
    }
}

/// Complete a LUMON API-backed sign-in: persist the role-bound session alongside
/// the bearer and enter the app. Called from `cloud::poll` on the UI thread.
pub(crate) fn apply_cloud_session(state: &mut State, email: &str, role: Role) {
    let store = Store::config();
    store.write_cloud_session(email, role);
    apply_session(
        state,
        Session {
            email: email.trim().to_ascii_lowercase(),
            role,
        },
    );
    state.cloud.busy = false;
    state.cloud.status = crate::cloud::CloudStatus::Online;
}

fn apply_session(state: &mut State, session: Session) {
    crate::merchant::clear_workspace(state);
    state.disclosure = Default::default();
    state.role = session.role;
    let email = session.email.clone();
    state.account = Some(session);
    state.agency.role_view = crate::agency_ops::FleetRole::Owner;
    state.fleet.clear_secret();
    if state.role == Role::CourierAdmin {
        crate::agency::bind_owner(state, &email);
        crate::agency_ops::close_all_modals(state);
    }
    state.auth.open = false;
    state.auth.error = None;
    state.auth.notice = None;
    state.auth.local_code = None;
    state.auth.pending_email = None;
    state.auth.reveal = [false; 2];
    state.auth.password.replace_text("");
    state.auth.confirm.replace_text("");
    state.auth.code.replace_text("");
    state.account_menu_open = false;
    state.landing = false;
    state.selected = 0;
    state.left_tab = 0;
    state.business_view = None;
    state.chat_collapsed = false;
}

fn normalize_email(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

fn valid_email(email: &str) -> bool {
    auth_validate::valid_signup_email(email)
}

fn fresh_salt() -> [u8; 16] {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let mut seed = nanos ^ COUNTER.fetch_add(1, Ordering::SeqCst).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut out = [0u8; 16];
    for chunk in out.chunks_mut(8) {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        chunk.copy_from_slice(&seed.to_le_bytes());
    }
    out
}

fn fresh_code(salt: &[u8]) -> String {
    let digest = sha256(salt);
    let value = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) % 1_000_000;
    format!("{value:06}")
}

fn code_digest(salt_hex: &str, code: &str) -> String {
    let mut data = Vec::new();
    data.extend_from_slice(salt_hex.as_bytes());
    data.push(b':');
    data.extend_from_slice(code.as_bytes());
    hex_encode(&sha256(&data))
}

fn hash_password(password: &str, salt_hex: &str) -> String {
    let salt = hex_decode(salt_hex).unwrap_or_default();
    hex_encode(&pbkdf2_sha256(password.as_bytes(), &salt, PBKDF2_ROUNDS))
}

fn start_session(state: &mut State, store: &Store, account: &Account) -> bool {
    if !store.write_session(&account.email) {
        state.auth.error = Some("No se pudo guardar la sesión local.".to_string());
        return false;
    }
    apply_session(
        state,
        Session {
            email: account.email.clone(),
            role: account.role,
        },
    );
    true
}

pub fn submit(state: &mut State) {
    match state.auth.screen {
        Screen::SignIn => sign_in(state),
        Screen::Register => register(state),
        Screen::Verify => verify(state),
    }
}

pub fn sign_in(state: &mut State) {
    sign_in_in(state, &Store::config());
}

pub fn sign_in_in(state: &mut State, store: &Store) {
    let email = normalize_email(&state.auth.email.text);
    let password = state.auth.password.text.clone();
    state.auth.error = None;
    state.auth.notice = None;
    let Some(account) = store.load_accounts().into_iter().find(|a| a.email == email) else {
        state.auth.error = Some("Correo o contraseña incorrectos.".to_string());
        return;
    };
    if hash_password(&password, &account.salt) != account.hash {
        state.auth.error = Some("Correo o contraseña incorrectos.".to_string());
        return;
    }
    if !account.verified {
        state.auth.pending_email = Some(account.email.clone());
        state.auth.screen = Screen::Verify;
        let _ = resend_for(state, store, &account.email);
        return;
    }
    start_session(state, store, &account);
}

pub fn register(state: &mut State) {
    register_in(state, &Store::config());
}

pub fn register_in(state: &mut State, store: &Store) {
    let email = normalize_email(&state.auth.email.text);
    let password = state.auth.password.text.clone();
    let confirm = state.auth.confirm.text.clone();
    let first = state.auth.first_name.text.trim().to_string();
    let middle = state.auth.middle_name.text.trim().to_string();
    let last = state.auth.last_name.text.trim().to_string();
    let second_last = state.auth.second_last_name.text.trim().to_string();
    let cedula = state.auth.cedula.text.trim().to_string();
    state.auth.error = None;
    state.auth.notice = None;
    if !auth_validate::valid_name_part(&first) {
        state.auth.error = Some("Ingresa tu primer nombre (2–60 caracteres).".to_string());
        return;
    }
    if !auth_validate::valid_middle_name(&middle) {
        state.auth.error = Some("El segundo nombre admite hasta 60 caracteres.".to_string());
        return;
    }
    if !auth_validate::valid_name_part(&last) {
        state.auth.error = Some("Ingresa tu primer apellido (2–60 caracteres).".to_string());
        return;
    }
    if !auth_validate::valid_name_part(&second_last) {
        state.auth.error = Some("Ingresa tu segundo apellido (2–60 caracteres).".to_string());
        return;
    }
    if !valid_email(&email) {
        state.auth.error = Some("Ingresa un correo válido.".to_string());
        return;
    }
    if !auth_validate::valid_password(&password) {
        state.auth.error = Some("La contraseña debe tener al menos 12 caracteres.".to_string());
        return;
    }
    if password != confirm {
        state.auth.error = Some("Las contraseñas no coinciden.".to_string());
        return;
    }
    if !auth_validate::valid_cedula(&cedula) {
        state.auth.error = Some("Ingresa tu cédula (ej.: 1-0260-0953 o 102600953).".to_string());
        return;
    }
    if !state.auth.age_confirmed {
        state.auth.error = Some("Debes confirmar que tienes 18 años o más.".to_string());
        return;
    }
    if !state.auth.terms_accepted {
        state.auth.error = Some("Debes aceptar los Términos de Servicio.".to_string());
        return;
    }
    if !state.auth.privacy_accepted {
        state.auth.error =
            Some("Debes autorizar el uso de tus datos según la Política de Privacidad.".to_string());
        return;
    }
    let mut accounts = store.load_accounts();
    if accounts.iter().any(|a| a.email == email) {
        state.auth.error = Some("Ya existe una cuenta con ese correo.".to_string());
        return;
    }
    let salt = fresh_salt();
    let salt_hex = hex_encode(&salt);
    let code = fresh_code(&fresh_salt());
    let account = Account {
        email: email.clone(),
        role: state.auth.role,
        verified: false,
        hash: hash_password(&password, &salt_hex),
        code_hash: code_digest(&salt_hex, &code),
        salt: salt_hex,
    };
    accounts.push(account);
    if !store.save_accounts(&accounts) {
        state.auth.error = Some("No se pudo guardar la cuenta.".to_string());
        return;
    }
    store.write_outbox(&email, &code);
    state.auth.pending_email = Some(email.clone());
    state.auth.local_code = Some(code);
    state.auth.screen = Screen::Verify;
    state.auth.notice = Some(format!("Enviamos un código de verificación a {email}."));
    state.auth.reveal = [false; 2];
    state.auth.password.replace_text("");
    state.auth.confirm.replace_text("");
    state.auth.code.replace_text("");
}

pub fn verify(state: &mut State) {
    verify_in(state, &Store::config());
}

pub fn verify_in(state: &mut State, store: &Store) {
    let email = state
        .auth
        .pending_email
        .clone()
        .unwrap_or_else(|| normalize_email(&state.auth.email.text));
    let code = state.auth.code.text.trim().to_string();
    state.auth.error = None;
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        state.auth.error = Some("Ingresa el código de 6 dígitos.".to_string());
        return;
    }
    let mut accounts = store.load_accounts();
    let Some(account) = accounts.iter_mut().find(|a| a.email == email) else {
        state.auth.error = Some("No encontramos una cuenta para ese correo.".to_string());
        return;
    };
    if account.code_hash.is_empty() || code_digest(&account.salt, &code) != account.code_hash {
        state.auth.error = Some("El código no es válido.".to_string());
        return;
    }
    account.verified = true;
    account.code_hash.clear();
    let verified = account.clone();
    if !store.save_accounts(&accounts) {
        state.auth.error = Some("No se pudo guardar la verificación.".to_string());
        return;
    }
    state.auth.local_code = None;
    state.auth.notice = None;
    state.auth.error = None;
    start_session(state, store, &verified);
}

pub fn resend_code(state: &mut State) {
    let store = Store::config();
    let email = state
        .auth
        .pending_email
        .clone()
        .unwrap_or_else(|| normalize_email(&state.auth.email.text));
    state.auth.error = None;
    let _ = resend_for(state, &store, &email);
}

fn resend_for(state: &mut State, store: &Store, email: &str) -> bool {
    let mut accounts = store.load_accounts();
    let Some(account) = accounts.iter_mut().find(|a| a.email == email) else {
        state.auth.error = Some("No encontramos una cuenta para ese correo.".to_string());
        return false;
    };
    if account.verified {
        state.auth.notice = Some("Ese correo ya está verificado. Inicia sesión.".to_string());
        state.auth.screen = Screen::SignIn;
        return false;
    }
    let code = fresh_code(&fresh_salt());
    account.code_hash = code_digest(&account.salt, &code);
    let email = account.email.clone();
    if !store.save_accounts(&accounts) {
        state.auth.error = Some("No se pudo guardar el código.".to_string());
        return false;
    }
    store.write_outbox(&email, &code);
    state.auth.pending_email = Some(email.clone());
    state.auth.local_code = Some(code);
    state.auth.screen = Screen::Verify;
    state.auth.error = None;
    state.auth.notice = Some(format!("Enviamos un nuevo código a {email}."));
    state.auth.code.replace_text("");
    true
}

/// Signs out, clears protected session data from the UI and returns to auth.
pub fn sign_out(state: &mut State) {
    sign_out_in(state, &Store::config());
}

pub fn sign_out_in(state: &mut State, store: &Store) {
    store.clear_session();
    if state.cloud.enabled {
        crate::cloud::sign_out(state);
    }
    state.account = None;
    state.role = Role::Cliente;
    state.account_menu_open = false;
    state.selected = 0;
    state.left_tab = 0;
    state.business_view = None;
    state.chat_collapsed = false;
    state.product_view = None;
    state.flow = None;
    state.order_tracking = None;
    crate::merchant::clear_workspace(state);
    state.agency.role_view = crate::agency_ops::FleetRole::Owner;
    state.fleet.clear_secret();
    crate::agency_ops::close_all_modals(state);
    state.location_modal = false;
    state.command_open = false;
    state.notifications_open = false;
    state.cart.clear();
    state.orders.clear();
    state.order_seq = 0;
    state.favorites.clear();
    state.personalization.clear(None);
    state.personalization.set_learning(false);
    state.recent.clear();
    crate::explore::clear_browsing_session(state);
    state.chat_messages.clear();
    state.active_order = None;
    state.disclosure = Default::default();
    state.draft.replace_text("");
    state.auth.open = true;
    state.auth.screen = Screen::SignIn;
    state.landing = true;
    state.auth.error = None;
    state.auth.notice = Some("Sesión cerrada.".to_string());
    state.auth.local_code = None;
    state.auth.pending_email = None;
    state.auth.reveal = [false; 2];
    state.auth.password.replace_text("");
    state.auth.confirm.replace_text("");
    state.auth.code.replace_text("");
}

// ---------------------------------------------------------------------------
// UI
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn field(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    t: &Tokens,
    edit: &TextEdit,
    icon_ref: Option<&'static Icon>,
    secure: bool,
    revealed: bool,
    autofill: Option<Autofill>,
    input_mode: Option<InputMode>,
    bind: fn(&mut State) -> Option<&mut TextEdit>,
) -> El {
    let mut capsule = row()
        .key(format!("{key}-field"))
        .w_full()
        .h(40.0)
        .radius(crate::ui::CONTROL_RADIUS)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .focus_within_ring(1.5, 0.0, t.focus)
        .px(13.0)
        .gap(8.0)
        .center_y();
    if let Some(ic) = icon_ref {
        capsule = capsule.child(icon(ic, 15.0).color(t.text_secondary));
    }
    let mut input = text_input(edit, theme::BODY)
        .key(key)
        .label(label)
        .placeholder(placeholder, t.text_secondary)
        .color(t.text)
        .align_y(Align::Center)
        .grow(1.0)
        .shrink()
        .h(38.0)
        .single_line()
        .on_edit_opt(bind)
        .on_submit(|state: &mut State, _tx: &mut rune::Tx| submit_active(state));
    if secure && !revealed {
        input = input.secure();
    }
    if let Some(mode) = input_mode {
        input = input.input_mode(mode);
    }
    if let Some(hint) = autofill {
        input = input.autofill(hint);
    }
    capsule = capsule.child(input);
    if secure {
        let slot = usize::from(key == "auth-confirm");
        let action = if revealed { "Ocultar" } else { "Mostrar" };
        capsule = capsule.child(interactive(
            row()
                .key(format!("{key}-visibility"))
                .role("button")
                .label(format!("{action} · {label}"))
                .checked(revealed)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 0.0, t.accent_text)
                .h(32.0)
                .px(6.0)
                .center_y()
                .radius(crate::ui::CONTROL_RADIUS)
                .hover(t.hover)
                .press(t.press)
                .on_press(move |state: &mut State| state.auth.reveal[slot] = !revealed)
                .child(text(action).font(theme::CAPTION).color(t.accent_text)),
        ));
    }
    col()
        .w_full()
        .gap(6.0)
        .child(text(label).font(theme::CARD_TITLE).color(t.text))
        .child(capsule)
}

fn field_cell(child: El) -> El {
    col().grow(1.0).min_w(0.0).child(child)
}

fn role_pill(state: &State, role: Role, key: &'static str, t: &Tokens) -> El {
    let active = state.auth.role == role;
    let glyph = match role {
        Role::Cliente => &USER_ICON,
        Role::CourierAdmin => &TRUCK_ICON,
        Role::Negocio => &STORE_ICON,
    };
    interactive(
        row()
            .key(key)
            .role("radio")
            .label(role.label())
            .checked(active)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(36.0)
            .px(12.0)
            .gap(6.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .center_y()
            .fill(if active { t.accent_soft } else { t.control })
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State| state.auth.role = role)
            .child(icon(glyph, 14.0).color(if active { t.accent_text } else { t.text_secondary }))
            .child(
                text(role.label())
                    .font(theme::TAB_LABEL)
                    .color(if active { t.accent_text } else { t.text }),
            ),
    )
}

fn primary_button(
    s: &State,
    key: &'static str,
    label: &'static str,
    t: &Tokens,
    on_press: fn(&mut State),
) -> El {
    let retry = s.cloud.sign_in_retry_at
        .filter(|_| s.auth.screen == Screen::SignIn)
        .and_then(|until| until.checked_duration_since(std::time::Instant::now()));
    if s.cloud.enabled && (s.cloud.busy || retry.is_some()) {
        let message = retry.map_or_else(|| "Conectando…".to_owned(), |delay|
            format!("Reintentar en {} s", delay.as_secs_f64().ceil() as u64));
        return row().key(key).role("button").label(message.clone()).disabled(true)
            .h(44.0).px(18.0).center_y().radius(crate::ui::CONTROL_RADIUS).fill(t.control)
            .child(text(message).font(theme::BUTTON).color(t.text_secondary));
    }
    interactive(
        row()
            .key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .default_button()
            .focus_ring(2.0, 2.0, t.focus)
            .h(44.0)
            .px(18.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .center_y()
            .justify_center()
            .fill(t.accent)
            .border(1.0, t.accent)
            .border_layout()
            .hover_fill(t.accent_hover)
            .hover_border(t.accent_hover)
            .press_fill(t.accent_press)
            .on_press(move |state: &mut State| on_press(state))
            .child(text(label).font(theme::BUTTON).color(t.on_accent)),
    )
}

fn secondary_button(
    key: &'static str,
    label: &'static str,
    t: &Tokens,
    on_press: fn(&mut State),
) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(44.0)
            .px(16.0)
            .radius(crate::ui::CONTROL_RADIUS)
            .center_y()
            .justify_center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State| on_press(state))
            .child(text(label).font(theme::TAB_LABEL).color(t.text)),
    )
}

fn go_register(state: &mut State) {
    state.auth.screen = Screen::Register;
    state.auth.error = None;
    state.auth.notice = None;
    state.auth.reveal = [false; 2];
    state.auth.password.replace_text("");
    state.auth.confirm.replace_text("");
}

fn go_sign_in(state: &mut State) {
    state.auth.screen = Screen::SignIn;
    state.auth.error = None;
    state.auth.notice = None;
    state.auth.reveal = [false; 2];
    state.auth.password.replace_text("");
    state.auth.confirm.replace_text("");
    state.auth.code.replace_text("");
    state.auth.local_code = None;
}

pub(crate) fn submit_active(state: &mut State) {
    if state.cloud.enabled {
        crate::cloud::submit_auth(state);
    } else {
        submit(state);
    }
}

fn submit_primary(state: &mut State) {
    submit_active(state);
}

fn resend_action(state: &mut State) {
    if state.cloud.enabled {
        crate::cloud::resend_code(state);
    } else {
        resend_code(state);
    }
}

fn check_row(
    key: &'static str,
    label: &'static str,
    checked: bool,
    t: &Tokens,
    on_press: fn(&mut State),
) -> El {
    interactive(
        row()
            .key(key)
            .role("checkbox")
            .label(label)
            .checked(checked)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w_full()
            .h(34.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(12.0)
            .fill(t.control)
            .border(1.0, if checked { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State| on_press(state))
            .child(
                el().size(16.0, 16.0)
                    .radius(5.0)
                    .center()
                    .fill(if checked { t.accent } else { t.control_strong })
                    .child(if checked {
                        icon(&CHECK_ICON, 10.0).color(t.on_accent)
                    } else {
                        el()
                    }),
            )
            .child(
                text(label)
                    .font(theme::CHIP_TITLE)
                    .color(t.text)
                    .wrap(),
            ),
    )
}

fn social_button(
    key: &'static str,
    label: &'static str,
    t: &Tokens,
    on_press: fn(&mut State, &mut rune::Tx),
) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w_full()
            .h(40.0)
            .radius(20.0)
            .center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State, tx: &mut rune::Tx| on_press(state, tx))
            .child(text(label).font(theme::TAB_LABEL).color(t.text)),
    )
}

fn google_action(state: &mut State, _tx: &mut rune::Tx) {
    if state.cloud.busy {
        return;
    }
    crate::cloud::start_google(state);
}

fn apple_action(state: &mut State, _tx: &mut rune::Tx) {
    crate::cloud::start_apple(state);
}

fn passkey_action(state: &mut State, _tx: &mut rune::Tx) {
    crate::cloud::start_passkey(state);
}

fn toggle_terms(state: &mut State) {
    state.auth.terms_accepted = !state.auth.terms_accepted;
}

fn toggle_age(state: &mut State) {
    state.auth.age_confirmed = !state.auth.age_confirmed;
}

fn toggle_privacy(state: &mut State) {
    state.auth.privacy_accepted = !state.auth.privacy_accepted;
}

fn social_section(s: &State, t: &Tokens) -> Option<El> {
    if !s.cloud.enabled {
        return None;
    }
    let show_google = s.cloud.providers.google || !s.cloud.providers_loaded;
    let show_apple = s.cloud.providers.apple;
    let show_passkey = s.cloud.providers.passkey;
    if !show_google && !show_apple && !show_passkey {
        return None;
    }
    let mut col = col()
        .key("auth-social")
        .w_full()
        .gap(8.0)
        .child(
            text("O continúa con")
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
        );
    if show_google {
        col = col.child(social_button(
            "auth-google",
            "Continuar con Google",
            t,
            google_action,
        ));
    }
    if show_apple {
        col = col.child(social_button(
            "auth-apple",
            "Continuar con Apple",
            t,
            apple_action,
        ));
    }
    if show_passkey {
        col = col.child(social_button(
            "auth-passkey",
            "Iniciar con Passkey",
            t,
            passkey_action,
        ));
    }
    Some(col)
}

pub fn overlay(s: &State, t: &Tokens, window_h: f32) -> El {
    let screen = s.auth.screen;
    let (_eyebrow, title, body) = match screen {
        Screen::SignIn => ("", "Inicia sesión", "Entra a tu cuenta.".to_string()),
        Screen::Register => (
            "",
            "Crea tu cuenta",
            "Elige tu perfil y verifica tu correo.".to_string(),
        ),
        Screen::Verify => (
            "",
            "Verifica tu correo",
            format!(
                "Código enviado a {}.",
                s.auth
                    .pending_email
                    .as_deref()
                    .unwrap_or(s.auth.email.text.as_str())
            ),
        ),
    };

    let header = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(icon(&BEACON, 30.0).color(t.brand))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(title).font(theme::PRODUCT_TITLE).color(t.text)),
        );

    let mut form = col().w_full().gap(12.0).child(
        text(body)
            .font(theme::BODY)
            .color(t.text_secondary)
            .wrap(),
    );

    if let Some(error) = &s.auth.error {
        form = form.child(
            row()
                .key("auth-error")
                .role("alert")
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.danger_soft)
                .border(1.0, t.danger)
                .border_layout()
                .child(
                    text(error.clone())
                        .font(theme::CHIP_TITLE)
                        .color(t.danger)
                        .wrap(),
                ),
        );
    }
    if screen == Screen::SignIn && s.auth.password.text.trim() != s.auth.password.text.as_str() {
        form = form.child(text("Tu contraseña empieza o termina con un espacio.")
            .font(theme::CAPTION).color(t.text_secondary).wrap());
    }
    if let Some(notice) = &s.auth.notice {
        form = form.child(
            row()
                .key("auth-notice")
                .role("status")
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.accent_soft)
                .border(1.0, t.panel_border)
                .border_layout()
                .child(
                    text(notice.clone())
                        .font(theme::CHIP_TITLE)
                        .color(t.accent_text)
                        .wrap(),
                ),
        );
    }

    match screen {
        Screen::SignIn => {
            form = form
                .child(field(
                    "auth-email",
                    "Correo electrónico",
                    "nombre@correo.com",
                    t,
                    &s.auth.email,
                    Some(&MAIL_ICON),
                    false,
                    false,
                    Some(Autofill::Email),
                    Some(InputMode::Email),
                    |state| Some(&mut state.auth.email),
                ))
                .child(field(
                    "auth-password",
                    "Contraseña",
                    "Tu contraseña",
                    t,
                    &s.auth.password,
                    Some(&LOCK_ICON),
                    true,
                    s.auth.reveal[0],
                    Some(Autofill::CurrentPassword),
                    None,
                    |state| Some(&mut state.auth.password),
                ))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(primary_button(s, "auth-submit", "Iniciar sesión", t, submit_primary))
                        .child(secondary_button(
                            "auth-go-register",
                            "Crear cuenta",
                            t,
                            go_register,
                        )),
                );
            if let Some(social) = social_section(s, t) {
                form = form.child(social);
            }
        }
        Screen::Register => {
            form = form
                .child(
                    row()
                        .key("auth-name-row")
                        .w_full()
                        .gap(8.0)
                        .child(field_cell(field(
                            "auth-name",
                            "Primer nombre",
                            "Ej. Ana",
                            t,
                            &s.auth.first_name,
                            Some(&USER_ICON),
                            false,
                            false,
                            Some(Autofill::GivenName),
                            None,
                            |state| Some(&mut state.auth.first_name),
                        )))
                        .child(field_cell(field(
                            "auth-middle-name",
                            "Segundo nombre (opcional)",
                            "Ej. María",
                            t,
                            &s.auth.middle_name,
                            None,
                            false,
                            false,
                            Some(Autofill::Name),
                            None,
                            |state| Some(&mut state.auth.middle_name),
                        ))),
                )
                .child(
                    row()
                        .key("auth-last-row")
                        .w_full()
                        .gap(8.0)
                        .child(field_cell(field(
                            "auth-last-name",
                            "Primer apellido",
                            "Ej. Rojas",
                            t,
                            &s.auth.last_name,
                            None,
                            false,
                            false,
                            Some(Autofill::FamilyName),
                            None,
                            |state| Some(&mut state.auth.last_name),
                        )))
                        .child(field_cell(field(
                            "auth-second-last-name",
                            "Segundo apellido",
                            "Ej. Solís",
                            t,
                            &s.auth.second_last_name,
                            None,
                            false,
                            false,
                            Some(Autofill::FamilyName),
                            None,
                            |state| Some(&mut state.auth.second_last_name),
                        ))),
                )
                .child(field(
                    "auth-email",
                    "Correo electrónico",
                    "nombre@correo.com",
                    t,
                    &s.auth.email,
                    Some(&MAIL_ICON),
                    false,
                    false,
                    Some(Autofill::Email),
                    Some(InputMode::Email),
                    |state| Some(&mut state.auth.email),
                ))
                .child(
                    row()
                        .key("auth-pass-row")
                        .w_full()
                        .gap(8.0)
                        .child(field_cell(field(
                            "auth-password",
                            "Contraseña (mín. 12)",
                            "12 o más",
                            t,
                            &s.auth.password,
                            Some(&LOCK_ICON),
                            true,
                            s.auth.reveal[0],
                            Some(Autofill::NewPassword),
                            None,
                            |state| Some(&mut state.auth.password),
                        )))
                        .child(field_cell(field(
                            "auth-confirm",
                            "Confirmar contraseña",
                            "Repetir",
                            t,
                            &s.auth.confirm,
                            Some(&LOCK_ICON),
                            true,
                            s.auth.reveal[1],
                            Some(Autofill::NewPassword),
                            None,
                            |state| Some(&mut state.auth.confirm),
                        ))),
                )
                .child(field(
                    "auth-cedula",
                    "Cédula de Costa Rica",
                    "1-2345-6789",
                    t,
                    &s.auth.cedula,
                    None,
                    false,
                    false,
                    Some(Autofill::Off),
                    None,
                    |state| Some(&mut state.auth.cedula),
                ))
                .child(
                    col()
                        .w_full()
                        .gap(6.0)
                        .child(
                            text("Perfil")
                                .font(theme::CARD_TITLE)
                                .color(t.text),
                        )
                        .child(
                            row()
                                .key("auth-role-pills")
                                .w_full()
                                .gap(8.0)
                                .child(role_pill(s, Role::Cliente, "auth-role-cliente", t))
                                .child(role_pill(
                                    s,
                                    Role::CourierAdmin,
                                    "auth-role-courier",
                                    t,
                                ))
                                .child(role_pill(s, Role::Negocio, "auth-role-negocio", t)),
                        ),
                )
                .child(check_row(
                    "auth-age",
                    "Confirmo que tengo 18 años o más",
                    s.auth.age_confirmed,
                    t,
                    toggle_age,
                ))
                .child(check_row(
                    "auth-terms",
                    "Acepto los Términos de Servicio",
                    s.auth.terms_accepted,
                    t,
                    toggle_terms,
                ))
                .child(check_row(
                    "auth-privacy",
                    "Autorizo el uso de mis datos según la Política de Privacidad",
                    s.auth.privacy_accepted,
                    t,
                    toggle_privacy,
                ))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(primary_button(s, "auth-submit", "Crear cuenta", t, submit_primary))
                        .child(secondary_button(
                            "auth-go-signin",
                            "Ya tengo cuenta",
                            t,
                            go_sign_in,
                        )),
                );
            if let Some(social) = social_section(s, t) {
                form = form.child(social);
            }
        }
        Screen::Verify => {
            form = form.child(field(
                "auth-code",
                "Código de verificación",
                "6 dígitos",
                t,
                &s.auth.code,
                Some(&MAIL_ICON),
                false,
                false,
                Some(Autofill::OneTimeCode),
                Some(InputMode::Numeric),
                |state| Some(&mut state.auth.code),
            ));
            if let Some(code) = &s.auth.local_code {
                form = form.child(
                    row()
                        .key("auth-local-code")
                        .w_full()
                        .px(12.0)
                        .py(10.0)
                        .gap(10.0)
                        .center_y()
                        .justify_between()
                        .radius(12.0)
                        .fill(t.control)
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(
                            col()
                                .gap(1.0)
                                .child(
                                    text("Código local (sin servidor)")
                                        .font(theme::CAPTION)
                                        .color(t.text_secondary),
                                ),
                        )
                        .child(text(code.clone()).font(theme::NUMERIC).color(t.text)),
                );
            }
            form = form.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(primary_button(s, "auth-submit", "Verificar", t, submit_primary))
                    .child(secondary_button(
                        "auth-resend",
                        "Reenviar código",
                        t,
                        resend_action,
                    ))
                    .child(secondary_button("auth-back", "Volver", t, go_sign_in)),
            );
        }
    }

    let form = col()
        .key("auth-form-scroll")
        .w_full()
        .max_h((window_h - 132.0).min(600.0))
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(12.0)
        .child(form);

    let dialog = col()
        .key("auth-dialog")
        .role("dialog")
        .label(title)
        .w(480.0)
        .radius(crate::ui::DIALOG_RADIUS)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .modal_tx(true, |_state: &mut State, _tx: &mut rune::Tx| {})
        .padding(24.0)
        .gap(16.0)
        .child(header)
        .child(form);

    row()
        .key("auth-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(t.scrim)
        .child(dialog)
}

// ---------------------------------------------------------------------------
// Crypto helpers (no external crates)
// ---------------------------------------------------------------------------

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    for i in (0..bytes.len()).step_by(2) {
        let hi = (bytes[i] as char).to_digit(16)?;
        let lo = (bytes[i + 1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Some(out)
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&sha256(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k[i];
        opad[i] ^= k[i];
    }
    let mut inner = Vec::with_capacity(64 + msg.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(msg);
    let inner_hash = sha256(&inner);
    let mut outer = Vec::with_capacity(96);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

fn pbkdf2_sha256(password: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    let mut msg = Vec::with_capacity(salt.len() + 4);
    msg.extend_from_slice(salt);
    msg.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac_sha256(password, &msg);
    let mut out = u;
    for _ in 1..rounds.max(1) {
        u = hmac_sha256(password, &u);
        for i in 0..32 {
            out[i] ^= u[i];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            hex_encode(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn password_hash_is_salted_and_stable() {
        let salt = hex_encode(&[7u8; 16]);
        let a = hash_password("correct horse", &salt);
        let b = hash_password("correct horse", &salt);
        let c = hash_password("wrong horse", &salt);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.len(), 64);
    }
}
