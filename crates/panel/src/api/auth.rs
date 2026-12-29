//! Password, then a time-based code. There is no way to use the panel without
//! the second step.

use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{HeaderMap, StatusCode, header, request::Parts},
    response::IntoResponse,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

use super::{ApiError, AppState, Shared};
use crate::{
    crypto,
    store::{User, now},
};

const COOKIE: &str = "panel_session";
const PENDING_LIFETIME: u64 = 5 * 60;
const SESSION_LIFETIME: u64 = 8 * 3600;
const MAX_FAILURES: u32 = 5;
const LOCK_SECONDS: u64 = 15 * 60;

const WRONG: ApiError = ApiError(StatusCode::UNAUTHORIZED, "panel.error.wrong_login");
const SIGNED_OUT: ApiError = ApiError(StatusCode::UNAUTHORIZED, "panel.error.signed_out");

fn token_of(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|part| part.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

fn cookie(app: &AppState, value: &str, lifetime: u64) -> String {
    let secure = if app.secure_cookie { "; Secure" } else { "" };
    format!("{COOKIE}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={lifetime}{secure}")
}

/// A signed-in administrator who has passed both steps.
pub struct Admin(pub User);

impl FromRequestParts<Arc<AppState>> for Admin {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &Arc<AppState>) -> Result<Self, ApiError> {
        let token = token_of(&parts.headers).ok_or(SIGNED_OUT)?;
        match app.store.session(&crypto::token_hash(token))? {
            Some((user, true)) => Ok(Self(user)),
            _ => Err(SIGNED_OUT),
        }
    }
}

/// Five wrong tries lock the name for a while.
fn check_lock(app: &AppState, name: &str) -> Result<(), ApiError> {
    let mut failures = app
        .failures
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    failures.retain(|_, (_, until)| *until > now());
    match failures.get(name) {
        Some((count, _)) if *count >= MAX_FAILURES => Err(ApiError(
            StatusCode::TOO_MANY_REQUESTS,
            "panel.error.too_many_tries",
        )),
        _ => Ok(()),
    }
}

fn record_failure(app: &AppState, name: &str) -> Result<(), ApiError> {
    let mut failures = app
        .failures
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Bounded, so that made-up names cannot fill the memory.
    if failures.len() < 10_000 || failures.contains_key(name) {
        let entry = failures.entry(name.to_owned()).or_insert((0, 0));
        *entry = (entry.0 + 1, now() + LOCK_SECONDS);
    }
    drop(failures);
    app.store.audit(name, "login", "-", "failed")?;
    Ok(())
}

fn start_session(app: &AppState, user: &User, full: bool) -> Result<String, ApiError> {
    let token = crypto::hex(&crypto::random::<32>()?);
    let lifetime = if full {
        SESSION_LIFETIME
    } else {
        PENDING_LIFETIME
    };
    app.store
        .add_session(&crypto::token_hash(&token), user.id, full, lifetime)?;
    Ok(cookie(app, &token, lifetime))
}

#[derive(Deserialize)]
pub struct Credentials {
    username: String,
    password: String,
}

pub async fn login(
    State(app): Shared,
    Json(input): Json<Credentials>,
) -> Result<impl IntoResponse, ApiError> {
    let name: String = input.username.chars().take(64).collect();
    check_lock(&app, &name)?;
    let user = app.store.user(&name)?;
    // Verify even for unknown names, so timing does not reveal which exist.
    let hash = match &user {
        Some(user) => user.password.clone(),
        None => crypto::hash_password("no such user")?,
    };
    let password_ok =
        input.password.len() <= 256 && crypto::verify_password(&input.password, &hash);
    let Some(user) = user.filter(|_| password_ok) else {
        record_failure(&app, &name)?;
        return Err(WRONG);
    };
    let body = if user.enrolled {
        json!({ "stage": "code" })
    } else {
        let secret = crypto::random::<20>()?;
        app.store.set_totp(user.id, &app.vault.seal(&secret)?)?;
        let secret = crypto::base32(&secret);
        let product = protocol::PRODUCT_NAME;
        let uri = format!(
            "otpauth://totp/{product}:{}?secret={secret}&issuer={product}",
            user.name
        );
        json!({ "stage": "enroll", "secret": secret, "uri": uri })
    };
    let session = start_session(&app, &user, false)?;
    Ok(([(header::SET_COOKIE, session)], Json(body)))
}

#[derive(Deserialize)]
pub struct Code {
    code: String,
}

pub async fn code(
    State(app): Shared,
    headers: HeaderMap,
    Json(input): Json<Code>,
) -> Result<impl IntoResponse, ApiError> {
    let token = token_of(&headers).ok_or(SIGNED_OUT)?;
    let hashed = crypto::token_hash(token);
    let Some((user, false)) = app.store.session(&hashed)? else {
        return Err(SIGNED_OUT);
    };
    check_lock(&app, &user.name)?;
    let secret = app.vault.unseal(&user.totp)?;
    let step = crypto::matching_step(&secret, &input.code, now());
    let fresh = match step {
        Some(step) => app.store.use_step(user.id, step)?,
        None => false,
    };
    if !fresh {
        record_failure(&app, &user.name)?;
        return Err(ApiError(StatusCode::UNAUTHORIZED, "panel.error.wrong_code"));
    }
    app.store.end_session(&hashed)?;
    let session = start_session(&app, &user, true)?;
    app.store.audit(&user.name, "login", "-", "ok")?;
    Ok((
        [(header::SET_COOKIE, session)],
        Json(json!({ "name": user.name })),
    ))
}

pub async fn logout(State(app): Shared, headers: HeaderMap) -> Result<impl IntoResponse, ApiError> {
    if let Some(token) = token_of(&headers) {
        app.store.end_session(&crypto::token_hash(token))?;
    }
    Ok(([(header::SET_COOKIE, cookie(&app, "", 0))], Json(json!({}))))
}

pub async fn me(Admin(user): Admin) -> Json<serde_json::Value> {
    Json(json!({ "name": user.name }))
}
