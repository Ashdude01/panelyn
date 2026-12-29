//! MariaDB databases. The password is shown once and never stored.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use protocol::{Command, DbName};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Api, ApiError, Shared, auth::Admin, checked};
use crate::{crypto, store::Database};

pub async fn list(State(app): Shared, _admin: Admin) -> Api<Vec<Database>> {
    Ok(Json(app.store.databases()?))
}

#[derive(Deserialize)]
pub struct NewDatabase {
    name: String,
}

pub async fn create(
    State(app): Shared,
    Admin(user): Admin,
    Json(input): Json<NewDatabase>,
) -> Api<Value> {
    let name: DbName = checked(input.name)?;
    let text = name.as_str().to_owned();
    if app.store.databases()?.iter().any(|d| d.name == text) {
        return Err(ApiError(StatusCode::CONFLICT, "agent.error.already_exists"));
    }
    let password = crypto::password(24)?;
    let command = Command::CreateDatabase {
        name,
        password: checked(password.clone())?,
    };
    let result = app.agent(command).await;
    let outcome = result.as_ref().map_or_else(|e| e.1, |_| "ok");
    app.store
        .audit(&user.name, "create_database", &text, outcome)?;
    result?;
    app.store.add_database(&text)?;
    let full = format!("pl_{text}");
    Ok(Json(
        json!({ "database": full, "user": full, "password": password }),
    ))
}

pub async fn remove(
    State(app): Shared,
    Admin(user): Admin,
    Path(name): Path<String>,
) -> Api<Value> {
    if !app.store.databases()?.iter().any(|d| d.name == name) {
        return Err(ApiError(StatusCode::NOT_FOUND, "agent.error.not_found"));
    }
    app.agent(Command::DropDatabase {
        name: checked(name.clone())?,
    })
    .await?;
    app.store.delete_database(&name)?;
    app.store.audit(&user.name, "drop_database", &name, "ok")?;
    Ok(Json(json!({})))
}
