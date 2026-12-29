//! Installs WordPress into an empty site.

use axum::{
    Json,
    extract::{Path, State},
};
use protocol::Command;
use serde_json::{Value, json};

use super::{Api, Shared, auth::Admin, checked, sites};
use crate::crypto;

pub async fn install(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
) -> Api<Value> {
    let (domain, site) = sites::known(&app, domain)?;
    // Stable per site, so a second attempt cannot quietly make a second database.
    let name = format!("wp_{}", &crypto::token_hash(&site.domain)[..10]);
    let command = Command::InstallWordpress {
        domain,
        database: checked(name.clone())?,
        password: checked(crypto::password(32)?)?,
    };
    sites::run(&app, &user.name, command).await?;
    app.store.add_database(&name)?;
    Ok(Json(json!({ "database": format!("pl_{name}") })))
}
