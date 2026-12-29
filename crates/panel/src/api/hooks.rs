//! Deploy on push. The repository host calls a URL; the request is accepted only
//! with the site's secret, either as an HMAC signature (GitHub, Gitea) or as the
//! token header GitLab sends.

use std::sync::Arc;

use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use hmac::{Hmac, Mac};
use protocol::Command;
use serde_json::{Value, json};
use sha2::Sha256;

use super::{Api, ApiError, AppState, Shared, auth::Admin, checked, sites};
use crate::crypto;

/// The same answer for a wrong secret and an unknown site.
const UNKNOWN: ApiError = ApiError(StatusCode::NOT_FOUND, "panel.error.not_found");

fn unhex(text: &str) -> Option<Vec<u8>> {
    (text.len().is_multiple_of(2) && text.is_ascii()).then_some(())?;
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

fn authentic(secret: &[u8], headers: &HeaderMap, body: &[u8]) -> bool {
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    let Ok(mut mac) = <Hmac<Sha256> as Mac>::new_from_slice(secret) else {
        return false;
    };
    if let Some(signature) = header("x-hub-signature-256") {
        mac.update(body);
        return signature
            .strip_prefix("sha256=")
            .and_then(unhex)
            .is_some_and(|expected| mac.verify_slice(&expected).is_ok());
    }
    // Comparing hashes keeps the time taken independent of the secret.
    header("x-gitlab-token").is_some_and(|token| {
        crypto::token_hash(token) == crypto::token_hash(&String::from_utf8_lossy(secret))
    })
}

async fn deploy(app: Arc<AppState>, domain: String) {
    let Ok(Some(mut site)) = app.store.site(&domain) else {
        return;
    };
    let (Ok(name), Ok(url), Ok(branch)) = (
        checked(domain.clone()),
        checked(site.git_url.clone()),
        checked(site.git_branch.clone()),
    ) else {
        return;
    };
    let command = Command::GitDeploy {
        domain: name,
        url,
        branch,
    };
    if let Ok(protocol::Reply::Deployed { commit }) = sites::run(&app, "webhook", command).await {
        site.git_commit = commit;
        let _ = app.store.save_site(&site);
    }
}

pub async fn push(
    State(app): Shared,
    Path(domain): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let site = app.store.site(&domain)?.ok_or(UNKNOWN)?;
    let sealed = app.store.hook_secret(&domain)?;
    if sealed.is_empty() {
        return Err(UNKNOWN);
    }
    if !authentic(&app.vault.unseal(&sealed)?, &headers, &body) {
        app.store
            .audit("webhook", "git_deploy", &domain, "panel.error.forbidden")?;
        return Err(UNKNOWN);
    }
    let pushed: Value = serde_json::from_slice(&body).unwrap_or_default();
    // Only pushes to the deployed branch count; pings and other branches do nothing.
    if pushed["ref"] != json!(format!("refs/heads/{}", site.git_branch)) {
        return Ok((StatusCode::OK, Json(json!({ "deploy": false }))));
    }
    // Repository hosts wait only a few seconds, so the work continues afterwards.
    tokio::spawn(deploy(app, domain));
    Ok((StatusCode::ACCEPTED, Json(json!({ "deploy": true }))))
}

/// Turns deploy-on-push on with a new secret, which is shown only now.
pub async fn enable(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
) -> Api<Value> {
    let (_, site) = sites::known(&app, domain)?;
    if site.git_url.is_empty() {
        return Err(super::BAD_INPUT);
    }
    let secret = crypto::password(40)?;
    app.store
        .set_hook_secret(&site.domain, &app.vault.seal(secret.as_bytes())?)?;
    app.store
        .audit(&user.name, "hook_enable", &site.domain, "ok")?;
    let path = format!("/api/v1/hooks/git/{}", site.domain);
    Ok(Json(json!({ "secret": secret, "path": path })))
}

pub async fn disable(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
) -> Api<Value> {
    let (_, site) = sites::known(&app, domain)?;
    app.store.set_hook_secret(&site.domain, &[])?;
    app.store
        .audit(&user.name, "hook_disable", &site.domain, "ok")?;
    Ok(Json(json!({})))
}
