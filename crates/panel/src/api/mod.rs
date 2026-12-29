//! HTTP API under `/api/v1`. Errors are message keys; the UI translates them.

mod apps;
mod auth;
mod backups;
mod databases;
mod hooks;
mod sites;
mod wordpress;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::AtomicU64, atomic::Ordering},
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderName, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
};
use protocol::{Command, ErrorCode, Reply, Service};
use serde_json::json;
use tower_http::services::{ServeDir, ServeFile};

use crate::{crypto::Vault, store::Store};

/// Browsers cannot add this header to a cross-site request without permission.
const CSRF_HEADER: &str = "x-panel-request";

pub struct AppState {
    pub store: Store,
    pub vault: Vault,
    pub agent: PathBuf,
    /// False only for local testing over plain HTTP.
    pub secure_cookie: bool,
    failures: Mutex<HashMap<String, (u32, u64)>>,
    request_id: AtomicU64,
}

impl AppState {
    pub fn new(store: Store, vault: Vault, agent: PathBuf, secure_cookie: bool) -> Arc<Self> {
        Arc::new(Self {
            store,
            vault,
            agent,
            secure_cookie,
            failures: Mutex::default(),
            request_id: AtomicU64::new(1),
        })
    }

    /// Sends one command to the root agent.
    async fn agent(&self, command: Command) -> Result<Reply, ApiError> {
        let id = self.request_id.fetch_add(1, Ordering::Relaxed);
        match protocol::call(&self.agent, id, command).await {
            Ok(response) => response.result.map_err(ApiError::from),
            Err(_) => Err(ApiError(
                StatusCode::BAD_GATEWAY,
                "panel.error.agent_unreachable",
            )),
        }
    }
}

impl AppState {
    /// A backup taken by the schedule.
    pub(crate) async fn backup(
        &self,
        command: Command,
        target: &protocol::BackupTarget,
    ) -> Result<(), &'static str> {
        self.agent(command).await.map_err(|e| e.1)?;
        backups::mark(self, target).map_err(|e| e.1)
    }
}

pub type Shared = State<Arc<AppState>>;

#[derive(Debug)]
pub struct ApiError(pub StatusCode, pub &'static str);

pub type Api<T> = Result<Json<T>, ApiError>;

impl From<ErrorCode> for ApiError {
    fn from(code: ErrorCode) -> Self {
        let status = match code {
            ErrorCode::AlreadyExists => StatusCode::CONFLICT,
            ErrorCode::NotFound => StatusCode::NOT_FOUND,
            ErrorCode::Forbidden => StatusCode::FORBIDDEN,
            ErrorCode::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            ErrorCode::BadRequest | ErrorCode::NotText => StatusCode::UNPROCESSABLE_ENTITY,
            _ => StatusCode::BAD_GATEWAY,
        };
        Self(status, code.message_key())
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(_: rusqlite::Error) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, "panel.error.internal")
    }
}

impl From<std::io::Error> for ApiError {
    fn from(_: std::io::Error) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, "panel.error.internal")
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

const BAD_INPUT: ApiError = ApiError(
    StatusCode::UNPROCESSABLE_ENTITY,
    "panel.error.invalid_input",
);
const UNEXPECTED: ApiError = ApiError(StatusCode::BAD_GATEWAY, "panel.error.internal");

/// Turns request text into a checked protocol type.
fn checked<T: TryFrom<String>>(value: String) -> Result<T, ApiError> {
    T::try_from(value).map_err(|_| BAD_INPUT)
}

async fn guard(request: Request, next: Next) -> Response {
    // Webhooks come from other servers and prove themselves with a secret instead.
    let safe = matches!(*request.method(), Method::GET | Method::HEAD)
        || request.uri().path().starts_with("/api/v1/hooks/");
    if !safe && !request.headers().contains_key(CSRF_HEADER) {
        return ApiError(StatusCode::FORBIDDEN, "panel.error.forbidden").into_response();
    }
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        (
            "content-security-policy",
            "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
        ),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("x-frame-options", "DENY"),
    ] {
        headers.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    response
}

async fn overview(State(app): Shared, _user: auth::Admin) -> Api<serde_json::Value> {
    let stats = match app.agent(Command::ServerStats).await? {
        Reply::Stats(stats) => stats,
        _ => return Err(UNEXPECTED),
    };
    let mut services = Vec::new();
    for (name, service) in [("nginx", Service::Nginx), ("php", Service::PhpFpm)] {
        let active = matches!(
            app.agent(Command::ServiceStatus { service }).await,
            Ok(Reply::Service { active: true })
        );
        services.push(json!({ "name": name, "active": active }));
    }
    Ok(Json(json!({
        "stats": stats,
        "services": services,
        "events": app.store.events(8)?,
    })))
}

/// The whole application. `web` is the folder with the built user interface.
pub fn router(app: Arc<AppState>, web: Option<&Path>) -> Router {
    let api = Router::new()
        .route("/login", post(auth::login))
        .route("/login/code", post(auth::code))
        .route("/logout", post(auth::logout))
        .route("/me", get(auth::me))
        .route("/overview", get(overview))
        .route("/sites", get(sites::list).post(sites::create))
        .route("/sites/{domain}", delete(sites::remove))
        .route("/sites/{domain}/enabled", put(sites::set_enabled))
        .route("/sites/{domain}/aliases", put(sites::set_aliases))
        .route("/sites/{domain}/certificate", post(sites::certificate))
        .route("/sites/{domain}/files", get(sites::files))
        .route(
            "/sites/{domain}/file",
            get(sites::read_file)
                .put(sites::write_file)
                .delete(sites::delete_file),
        )
        .route("/sites/{domain}/folder", post(sites::make_folder))
        .route(
            "/sites/{domain}/cron",
            get(sites::cron).put(sites::set_cron),
        )
        .route("/sites/{domain}/logs", get(sites::logs))
        .route("/sites/{domain}/deploy", post(sites::deploy))
        .route(
            "/sites/{domain}/app",
            get(apps::status).post(apps::deploy).delete(apps::remove),
        )
        .route("/sites/{domain}/app/logs", get(apps::logs))
        .route(
            "/sites/{domain}/hook",
            post(hooks::enable).delete(hooks::disable),
        )
        .route(
            "/hooks/git/{domain}",
            post(hooks::push).layer(DefaultBodyLimit::max(4 * 1024 * 1024)),
        )
        .route("/sites/{domain}/wordpress", post(wordpress::install))
        .route(
            "/backups/{kind}/{name}",
            get(backups::list)
                .post(backups::create)
                .put(backups::schedule),
        )
        .route(
            "/backups/{kind}/{name}/{id}",
            get(backups::download)
                .post(backups::restore)
                .delete(backups::remove),
        )
        .route("/databases", get(databases::list).post(databases::create))
        .route("/databases/{name}", delete(databases::remove))
        .fallback(|| async { ApiError(StatusCode::NOT_FOUND, "panel.error.not_found") })
        .layer(DefaultBodyLimit::max(2 * protocol::MAX_FILE));

    let mut router = Router::new().nest("/api/v1", api);
    if let Some(web) = web {
        router = router
            .fallback_service(ServeDir::new(web).fallback(ServeFile::new(web.join("index.html"))));
    }
    router.layer(middleware::from_fn(guard)).with_state(app)
}

#[cfg(test)]
mod tests;
