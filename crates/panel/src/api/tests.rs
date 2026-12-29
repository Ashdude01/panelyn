use std::{path::PathBuf, sync::Arc};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::{AppState, router};
use crate::{
    crypto::{self, Vault},
    store::{Store, now},
};

const PASSWORD: &str = "a long test password";

fn app() -> (Arc<AppState>, Router) {
    let store = Store::memory().unwrap();
    store
        .create_user("admin", &crypto::hash_password(PASSWORD).unwrap())
        .unwrap();
    let state = AppState::new(
        store,
        Vault::new(&[1; 32]),
        PathBuf::from("/nonexistent"),
        true,
    );
    (Arc::clone(&state), router(state, None))
}

async fn send(
    router: &Router,
    method: &str,
    path: &str,
    cookie: &str,
    body: Option<Value>,
    csrf: bool,
) -> (StatusCode, Value, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header(header::COOKIE, cookie);
    if csrf {
        request = request.header(super::CSRF_HEADER, "1");
    }
    let body = match body {
        Some(value) => {
            request = request.header(header::CONTENT_TYPE, "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    let response = router
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let set = response
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json, set)
}

fn pair(set_cookie: &str) -> String {
    set_cookie.split(';').next().unwrap().to_owned()
}

fn decode32(text: &str) -> Vec<u8> {
    let (mut buffer, mut bits, mut out) = (0_u32, 0, Vec::new());
    for c in text.bytes() {
        let v = if c.is_ascii_uppercase() {
            c - b'A'
        } else {
            c - b'2' + 26
        };
        buffer = (buffer << 5) | u32::from(v);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    out
}

async fn login(router: &Router) -> (String, Value) {
    let body = json!({ "username": "admin", "password": PASSWORD });
    let (status, reply, set) = send(router, "POST", "/login", "", Some(body), true).await;
    assert_eq!(status, StatusCode::OK);
    assert!(set.contains("HttpOnly") && set.contains("SameSite=Strict") && set.contains("Secure"));
    (pair(&set), reply)
}

#[tokio::test]
async fn two_steps_are_required_and_codes_work_once() {
    let (_, router) = app();
    let (pending, reply) = login(&router).await;
    assert_eq!(reply["stage"], "enroll");
    let (status, ..) = send(&router, "GET", "/sites", &pending, None, false).await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "password alone must not be enough"
    );

    let secret = decode32(reply["secret"].as_str().unwrap());
    let code = json!({ "code": crypto::totp(&secret, now()).unwrap() });
    let (status, _, set) = send(
        &router,
        "POST",
        "/login/code",
        &pending,
        Some(code.clone()),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session = pair(&set);
    let (status, sites, _) = send(&router, "GET", "/sites", &session, None, false).await;
    assert_eq!((status, sites), (StatusCode::OK, json!([])));

    // The same code cannot be used a second time.
    let (again, reply) = login(&router).await;
    assert_eq!(reply["stage"], "code");
    assert!(
        reply.get("secret").is_none(),
        "the secret is shown only during setup"
    );
    let (status, ..) = send(&router, "POST", "/login/code", &again, Some(code), true).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, ..) = send(&router, "POST", "/logout", &session, None, true).await;
    assert_eq!(status, StatusCode::OK);
    let (status, ..) = send(&router, "GET", "/me", &session, None, false).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn every_private_route_needs_a_session() {
    let (_, router) = app();
    for (method, path) in [
        ("GET", "/me"),
        ("GET", "/overview"),
        ("GET", "/sites"),
        ("POST", "/sites"),
        ("DELETE", "/sites/a.in"),
        ("PUT", "/sites/a.in/enabled"),
        ("PUT", "/sites/a.in/aliases"),
        ("POST", "/sites/a.in/certificate"),
        ("GET", "/sites/a.in/files"),
        ("GET", "/sites/a.in/file"),
        ("PUT", "/sites/a.in/file"),
        ("DELETE", "/sites/a.in/file"),
        ("POST", "/sites/a.in/folder"),
        ("GET", "/sites/a.in/cron"),
        ("PUT", "/sites/a.in/cron"),
        ("GET", "/sites/a.in/logs?kind=access"),
        ("POST", "/sites/a.in/deploy"),
        ("GET", "/sites/a.in/app"),
        ("POST", "/sites/a.in/app"),
        ("DELETE", "/sites/a.in/app"),
        ("GET", "/sites/a.in/app/logs"),
        ("GET", "/backups/sites/a.in"),
        ("POST", "/backups/sites/a.in"),
        ("PUT", "/backups/sites/a.in"),
        ("POST", "/backups/sites/a.in/1"),
        ("DELETE", "/backups/sites/a.in/1"),
        ("POST", "/sites/a.in/hook"),
        ("DELETE", "/sites/a.in/hook"),
        ("POST", "/sites/a.in/wordpress"),
        ("GET", "/backups/sites/a.in/1"),
        ("GET", "/databases"),
        ("POST", "/databases"),
        ("DELETE", "/databases/x"),
    ] {
        let (status, ..) = send(
            &router,
            method,
            path,
            "panel_session=forged",
            Some(json!({})),
            true,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
}

#[tokio::test]
async fn changes_need_the_csrf_header_and_guessing_is_locked_out() {
    let (_, router) = app();
    let body = json!({ "username": "admin", "password": "wrong" });
    let (status, ..) = send(&router, "POST", "/login", "", Some(body.clone()), false).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    for _ in 0..5 {
        let (status, reply, _) =
            send(&router, "POST", "/login", "", Some(body.clone()), true).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(reply["error"], "panel.error.wrong_login");
    }
    let right = json!({ "username": "admin", "password": PASSWORD });
    let (status, ..) = send(&router, "POST", "/login", "", Some(right), true).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

#[test]
fn daily_backups_are_due_after_a_day() {
    let (app, _) = app();
    app.store.add_database("shop").unwrap();
    assert!(
        crate::scheduler::due(&app, now()).is_empty(),
        "off by default"
    );
    app.store.set_database_backup("shop", true, 1_000).unwrap();
    assert!(crate::scheduler::due(&app, 1_000 + 3_600).is_empty());
    assert_eq!(crate::scheduler::due(&app, 1_000 + 86_400).len(), 1);
}

#[tokio::test]
async fn webhooks_need_the_right_signature() {
    use hmac::{Hmac, Mac};
    let (app, router) = app();
    let mut site = crate::store::Site::new("a.example.test", now());
    site.git_url = "https://example.com/a/b".into();
    site.git_branch = "main".into();
    app.store.save_site(&site).unwrap();
    let secret = b"a-webhook-secret";
    app.store
        .set_hook_secret("a.example.test", &app.vault.seal(secret).unwrap())
        .unwrap();
    let body = json!({ "ref": "refs/heads/other" }).to_string();
    let sign = |key: &[u8]| {
        let mut mac = <Hmac<sha2::Sha256> as Mac>::new_from_slice(key).unwrap();
        mac.update(body.as_bytes());
        format!("sha256={}", crypto::hex(&mac.finalize().into_bytes()))
    };
    let call = |signature: String, domain: &str| {
        let request = Request::post(format!("/api/v1/hooks/git/{domain}"))
            .header("x-hub-signature-256", signature)
            .body(Body::from(body.clone()))
            .unwrap();
        router.clone().oneshot(request)
    };
    let status = |r: axum::response::Response| r.status();
    assert_eq!(
        status(call(sign(secret), "a.example.test").await.unwrap()),
        StatusCode::OK
    );
    assert_eq!(
        status(call(sign(b"wrong"), "a.example.test").await.unwrap()),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        status(call(sign(secret), "b.example.test").await.unwrap()),
        StatusCode::NOT_FOUND
    );
}
