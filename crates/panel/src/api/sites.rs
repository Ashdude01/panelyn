//! Sites and everything that belongs to one.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use protocol::{Authority, Command, CronJob, Domain, LogKind, RelPath, Reply, SiteSpec};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Api, ApiError, AppState, BAD_INPUT, Shared, UNEXPECTED, auth::Admin, checked};
use crate::store::{Site, now};

const NOT_FOUND: ApiError = ApiError(StatusCode::NOT_FOUND, "agent.error.not_found");
const TAKEN: ApiError = ApiError(StatusCode::CONFLICT, "agent.error.already_exists");
const MAX_ALIASES: usize = 20;

/// Only sites the panel knows about are ever passed to the agent.
pub(super) fn known(app: &AppState, domain: String) -> Result<(Domain, Site), ApiError> {
    let site = app.store.site(&domain)?.ok_or(NOT_FOUND)?;
    Ok((checked(domain)?, site))
}

fn spec(site: &Site) -> Result<SiteSpec, ApiError> {
    Ok(SiteSpec {
        domain: checked(site.domain.clone())?,
        aliases: site
            .aliases
            .iter()
            .map(|a| checked(a.clone()))
            .collect::<Result<_, _>>()?,
        enabled: site.enabled,
        tls: site.tls,
        app: !site.app_image.is_empty(),
    })
}

/// Runs a command and records who asked and what happened.
pub(super) async fn run(app: &AppState, user: &str, command: Command) -> Result<Reply, ApiError> {
    let (action, target) = (command.name(), command.target().to_owned());
    let result = app.agent(command).await;
    let outcome = result.as_ref().map_or_else(|e| e.1, |_| "ok");
    app.store.audit(user, action, &target, outcome)?;
    result
}

pub async fn list(State(app): Shared, _admin: Admin) -> Api<Vec<Site>> {
    Ok(Json(app.store.sites()?))
}

#[derive(Deserialize)]
pub struct NewSite {
    domain: String,
}

pub async fn create(
    State(app): Shared,
    Admin(user): Admin,
    Json(input): Json<NewSite>,
) -> Api<Site> {
    let domain: Domain = checked(input.domain.trim().to_ascii_lowercase())?;
    if app.store.name_taken(domain.as_str())? {
        return Err(TAKEN);
    }
    run(
        &app,
        &user.name,
        Command::CreateSite {
            domain: domain.clone(),
        },
    )
    .await?;
    let site = Site::new(domain.as_str(), now());
    app.store.save_site(&site)?;
    Ok(Json(site))
}

pub async fn remove(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
) -> Api<Value> {
    let (domain, _) = known(&app, domain)?;
    let name = domain.as_str().to_owned();
    run(&app, &user.name, Command::DeleteSite { domain }).await?;
    app.store.delete_site(&name)?;
    Ok(Json(json!({})))
}

/// Applies a changed site on the server first, and stores it only on success.
pub(super) async fn change(app: &AppState, user: &str, site: Site) -> Api<Site> {
    run(app, user, Command::ApplySite { site: spec(&site)? }).await?;
    app.store.save_site(&site)?;
    Ok(Json(site))
}

#[derive(Deserialize)]
pub struct Enabled {
    enabled: bool,
}

pub async fn set_enabled(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
    Json(input): Json<Enabled>,
) -> Api<Site> {
    let (_, mut site) = known(&app, domain)?;
    site.enabled = input.enabled;
    change(&app, &user.name, site).await
}

#[derive(Deserialize)]
pub struct Aliases {
    aliases: Vec<String>,
}

pub async fn set_aliases(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
    Json(input): Json<Aliases>,
) -> Api<Site> {
    let (_, mut site) = known(&app, domain)?;
    let mut aliases = Vec::new();
    for alias in input.aliases {
        let alias: Domain = checked(alias.trim().to_ascii_lowercase())?;
        let name = alias.as_str().to_owned();
        let own = name != site.domain && site.aliases.contains(&name);
        if aliases.contains(&name) || (!own && app.store.name_taken(&name)?) {
            return Err(TAKEN);
        }
        aliases.push(name);
    }
    if aliases.len() > MAX_ALIASES {
        return Err(BAD_INPUT);
    }
    site.aliases = aliases;
    change(&app, &user.name, site).await
}

pub async fn certificate(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
    Json(authority): Json<Authority>,
) -> Api<Site> {
    let (domain, mut site) = known(&app, domain)?;
    let command = Command::IssueCertificate { domain, authority };
    let Reply::Certificate { expires } = run(&app, &user.name, command).await? else {
        return Err(UNEXPECTED);
    };
    site.tls = true;
    site.cert_expires = expires;
    change(&app, &user.name, site).await
}

#[derive(Deserialize)]
pub struct At {
    #[serde(default)]
    path: String,
}

fn at(app: &AppState, domain: String, at: At) -> Result<(Domain, RelPath), ApiError> {
    Ok((known(app, domain)?.0, checked(at.path)?))
}

pub async fn files(
    State(app): Shared,
    _admin: Admin,
    Path(domain): Path<String>,
    Query(query): Query<At>,
) -> Api<Value> {
    let (domain, path) = at(&app, domain, query)?;
    match app.agent(Command::FileList { domain, path }).await? {
        Reply::Files { entries } => Ok(Json(json!({ "entries": entries }))),
        _ => Err(UNEXPECTED),
    }
}

pub async fn read_file(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
    Query(query): Query<At>,
) -> Api<Value> {
    let (domain, path) = at(&app, domain, query)?;
    match run(&app, &user.name, Command::FileRead { domain, path }).await? {
        Reply::File { content } => Ok(Json(json!({ "content": content }))),
        _ => Err(UNEXPECTED),
    }
}

#[derive(Deserialize)]
pub struct Content {
    content: String,
}

pub async fn write_file(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
    Query(query): Query<At>,
    Json(input): Json<Content>,
) -> Api<Value> {
    let (domain, path) = at(&app, domain, query)?;
    let content = input.content;
    run(
        &app,
        &user.name,
        Command::FileWrite {
            domain,
            path,
            content,
        },
    )
    .await?;
    Ok(Json(json!({})))
}

pub async fn delete_file(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
    Query(query): Query<At>,
) -> Api<Value> {
    let (domain, path) = at(&app, domain, query)?;
    run(&app, &user.name, Command::FileDelete { domain, path }).await?;
    Ok(Json(json!({})))
}

pub async fn make_folder(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
    Query(query): Query<At>,
) -> Api<Value> {
    let (domain, path) = at(&app, domain, query)?;
    run(&app, &user.name, Command::FileMakeDir { domain, path }).await?;
    Ok(Json(json!({})))
}

pub async fn cron(State(app): Shared, _admin: Admin, Path(domain): Path<String>) -> Api<Value> {
    let (domain, _) = known(&app, domain)?;
    match app.agent(Command::CronList { domain }).await? {
        Reply::Cron { jobs } => Ok(Json(json!({ "jobs": jobs }))),
        _ => Err(UNEXPECTED),
    }
}

#[derive(Deserialize)]
pub struct Jobs {
    jobs: Vec<CronJob>,
}

pub async fn set_cron(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
    Json(input): Json<Jobs>,
) -> Api<Value> {
    let (domain, _) = known(&app, domain)?;
    if input.jobs.len() > protocol::MAX_CRON_JOBS {
        return Err(BAD_INPUT);
    }
    run(
        &app,
        &user.name,
        Command::CronSet {
            domain,
            jobs: input.jobs,
        },
    )
    .await?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
pub struct Log {
    kind: LogKind,
}

pub async fn logs(
    State(app): Shared,
    _admin: Admin,
    Path(domain): Path<String>,
    Query(query): Query<Log>,
) -> Api<Value> {
    let (domain, _) = known(&app, domain)?;
    match app
        .agent(Command::ReadLog {
            domain,
            kind: query.kind,
        })
        .await?
    {
        Reply::Log { text } => Ok(Json(json!({ "text": text }))),
        _ => Err(UNEXPECTED),
    }
}

#[derive(Deserialize)]
pub struct Deploy {
    url: String,
    branch: String,
}

pub async fn deploy(
    State(app): Shared,
    Admin(user): Admin,
    Path(domain): Path<String>,
    Json(input): Json<Deploy>,
) -> Api<Site> {
    let (domain, mut site) = known(&app, domain)?;
    let command = Command::GitDeploy {
        domain,
        url: checked(input.url.trim().to_owned())?,
        branch: checked(input.branch.trim().to_owned())?,
    };
    let Reply::Deployed { commit } = run(&app, &user.name, command).await? else {
        return Err(UNEXPECTED);
    };
    site.git_url = input.url.trim().to_owned();
    site.git_branch = input.branch.trim().to_owned();
    site.git_commit = commit;
    app.store.save_site(&site)?;
    Ok(Json(site))
}
