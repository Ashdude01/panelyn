//! Container apps that serve a site.

use axum::{
    Json,
    extract::{Path, State},
};
use protocol::{Command, EnvVar, Reply};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Api, BAD_INPUT, Shared, UNEXPECTED, auth::Admin, checked, sites};
use crate::store::Site;

pub async fn status(State(app): Shared, _admin: Admin, Path(domain): Path<String>) -> Api<Value> {
    let (domain, site) = sites::known(&app, domain)?;
    let running = !site.app_image.is_empty()
        && matches!(
            app.agent(Command::AppStatus { domain }).await,
            Ok(Reply::App { running: true, .. })
        );
    Ok(Json(
        json!({ "running": running, "image": site.app_image, "port": site.app_port }),
    ))
}

#[derive(Deserialize)]
pub struct Deploy {
    image: String,
    port: u16,
    #[serde(default)]
    env: Vec<EnvVar>,
    /// Folder inside the container to keep between deploys.
    #[serde(default)]
    data: String,
}

pub async fn deploy(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
    Json(input): Json<Deploy>,
) -> Api<Site> {
    let (domain, mut site) = sites::known(&app, domain)?;
    if input.port == 0 {
        return Err(BAD_INPUT);
    }
    let image = input.image.trim().to_owned();
    let data = input.data.trim().to_owned();
    let command = Command::AppDeploy {
        domain,
        image: checked(image.clone())?,
        port: input.port,
        env: input.env,
        data: (!data.is_empty())
            .then(|| checked(data.clone()))
            .transpose()?,
    };
    sites::run(&app, &user.name, command).await?;
    site.app_image = image;
    site.app_port = input.port;
    site.app_data = data;
    sites::change(&app, &user.name, site).await
}

/// Puts the site back on its PHP files, then removes the container.
pub async fn remove(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
) -> Api<Site> {
    let (domain, mut site) = sites::known(&app, domain)?;
    site.app_image.clear();
    site.app_port = 0;
    site.app_data.clear();
    let Json(site) = sites::change(&app, &user.name, site).await?;
    sites::run(&app, &user.name, Command::AppRemove { domain }).await?;
    Ok(Json(site))
}

pub async fn logs(State(app): Shared, _admin: Admin, Path(domain): Path<String>) -> Api<Value> {
    let (domain, _) = sites::known(&app, domain)?;
    match app.agent(Command::AppLogs { domain }).await? {
        Reply::Log { text } => Ok(Json(json!({ "text": text }))),
        _ => Err(UNEXPECTED),
    }
}
