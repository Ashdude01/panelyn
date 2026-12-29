//! Backups of site files and databases.

use std::sync::Arc;

use axum::{
    Json,
    body::{Body, Bytes},
    extract::{Path, State},
    http::{StatusCode, header},
    response::IntoResponse,
};
use futures_util::stream;
use protocol::{BackupTarget, Command, Reply};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Api, ApiError, AppState, Shared, UNEXPECTED, auth::Admin, checked, sites};
use crate::store::now;

/// Only sites and databases the panel knows about can be named.
fn target(app: &AppState, kind: &str, name: String) -> Result<BackupTarget, ApiError> {
    let unknown = ApiError(StatusCode::NOT_FOUND, "agent.error.not_found");
    match kind {
        "sites" if app.store.site(&name)?.is_some() => Ok(BackupTarget::Site {
            domain: checked(name)?,
        }),
        "databases" if app.store.databases()?.iter().any(|d| d.name == name) => {
            Ok(BackupTarget::Database {
                name: checked(name)?,
            })
        }
        _ => Err(unknown),
    }
}

fn items(reply: Reply) -> Api<Value> {
    match reply {
        Reply::Backups { items } => Ok(Json(json!({ "items": items }))),
        _ => Err(UNEXPECTED),
    }
}

/// Remembers when the newest backup was taken.
pub(crate) fn mark(app: &AppState, target: &BackupTarget) -> Result<(), ApiError> {
    match target {
        BackupTarget::Site { domain } => {
            if let Some(mut site) = app.store.site(domain.as_str())? {
                site.last_backup = now();
                app.store.save_site(&site)?;
            }
        }
        BackupTarget::Database { name } => {
            let mut all = app.store.databases()?.into_iter();
            if let Some(d) = all.find(|d| d.name == name.as_str()) {
                app.store
                    .set_database_backup(&d.name, d.backup_daily, now())?;
            }
        }
    }
    Ok(())
}

pub async fn list(
    State(app): Shared,
    _admin: Admin,
    Path((kind, name)): Path<(String, String)>,
) -> Api<Value> {
    let daily = match kind.as_str() {
        "sites" => app.store.site(&name)?.is_some_and(|s| s.backup_daily),
        _ => app
            .store
            .databases()?
            .iter()
            .any(|d| d.name == name && d.backup_daily),
    };
    let target = target(&app, &kind, name)?;
    let Json(mut body) = items(app.agent(Command::BackupList { target }).await?)?;
    body["daily"] = json!(daily);
    Ok(Json(body))
}

pub async fn create(
    State(app): Shared,
    Admin(user): Admin,
    Path((kind, name)): Path<(String, String)>,
) -> Api<Value> {
    let target = target(&app, &kind, name)?;
    let command = Command::BackupCreate {
        target: target.clone(),
    };
    let reply = sites::run(&app, &user.name, command).await?;
    mark(&app, &target)?;
    items(reply)
}

pub async fn restore(
    State(app): Shared,
    Admin(user): Admin,
    Path((kind, name, id)): Path<(String, String, u64)>,
) -> Api<Value> {
    let target = target(&app, &kind, name)?;
    let command = Command::BackupRestore { target, id };
    items(sites::run(&app, &user.name, command).await?)
}

pub async fn remove(
    State(app): Shared,
    Admin(user): Admin,
    Path((kind, name, id)): Path<(String, String, u64)>,
) -> Api<Value> {
    let target = target(&app, &kind, name)?;
    let command = Command::BackupDelete { target, id };
    items(sites::run(&app, &user.name, command).await?)
}

async fn chunk(
    app: &AppState,
    target: BackupTarget,
    id: u64,
    offset: u64,
) -> Result<(Vec<u8>, u64), ApiError> {
    let command = Command::BackupRead { target, id, offset };
    let Reply::Chunk { data, total } = app.agent(command).await? else {
        return Err(UNEXPECTED);
    };
    let bytes = (0..data.len() / 2)
        .map(|i| u8::from_str_radix(&data[i * 2..i * 2 + 2], 16))
        .collect::<Result<Vec<u8>, _>>()
        .map_err(|_| UNEXPECTED)?;
    Ok((bytes, total))
}

/// Streams a backup to the browser, piece by piece.
pub async fn download(
    State(app): Shared,
    Admin(user): Admin,
    Path((kind, name, id)): Path<(String, String, u64)>,
) -> Result<impl IntoResponse, ApiError> {
    let target = target(&app, &kind, name)?;
    // The first piece is read before answering, so a missing file is a clean error.
    let (first, total) = chunk(&app, target.clone(), id, 0).await?;
    let extension = match target {
        BackupTarget::Site { .. } => "tar.gz",
        BackupTarget::Database { .. } => "sql.gz",
    };
    let file = format!("{}-{id}.{extension}", target.name());
    app.store
        .audit(&user.name, "backup_download", target.name(), "ok")?;
    let start = (Some(first), 0_u64, Arc::clone(&app), target);
    let body = stream::unfold(start, move |(ready, offset, app, target)| async move {
        let bytes = match ready {
            Some(bytes) => bytes,
            None if offset >= total => return None,
            None => match chunk(&app, target.clone(), id, offset).await {
                Ok((bytes, _)) if !bytes.is_empty() => bytes,
                _ => {
                    let error = std::io::Error::other("backup read failed");
                    return Some((Err(error), (None, total, app, target)));
                }
            },
        };
        let next = offset + bytes.len() as u64;
        Some((Ok(Bytes::from(bytes)), (None, next, app, target)))
    });
    let headers = [
        (header::CONTENT_TYPE, "application/gzip".to_owned()),
        (header::CONTENT_LENGTH, total.to_string()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{file}\""),
        ),
    ];
    Ok((headers, Body::from_stream(body)))
}

#[derive(Deserialize)]
pub struct Daily {
    daily: bool,
}

pub async fn schedule(
    State(app): Shared,
    Admin(user): Admin,
    Path((kind, name)): Path<(String, String)>,
    Json(input): Json<Daily>,
) -> Api<Value> {
    match target(&app, &kind, name)? {
        BackupTarget::Site { domain } => {
            if let Some(mut site) = app.store.site(domain.as_str())? {
                site.backup_daily = input.daily;
                app.store.save_site(&site)?;
            }
        }
        BackupTarget::Database { name } => {
            let mut all = app.store.databases()?.into_iter();
            if let Some(d) = all.find(|d| d.name == name.as_str()) {
                app.store
                    .set_database_backup(&d.name, input.daily, d.last_backup)?;
            }
        }
    }
    app.store.audit(&user.name, "backup_schedule", "-", "ok")?;
    Ok(Json(json!({})))
}
