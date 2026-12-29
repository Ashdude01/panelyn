//! Socket handling: who may connect, what is logged, what gets run.

use std::{io, path::PathBuf, sync::Arc, time::Duration};

use protocol::{Command, ErrorCode, PROTOCOL_VERSION, Reply, Response};
use tokio::{
    net::{UnixListener, UnixStream},
    sync::{Mutex, Semaphore},
    time::timeout,
};

use crate::{apps, audit::Audit, backup, exec::Run, files, os::Os, site, wordpress};

const MAX_CONNECTIONS: usize = 32;
const IO_TIMEOUT: Duration = Duration::from_secs(5);

pub struct Agent {
    /// The only user allowed to send commands: the panel's service account.
    pub panel_uid: u32,
    pub os: Os,
    pub audit: Audit,
    /// This program, started again as a site user for file operations.
    pub helper: PathBuf,
    /// Changes to the system happen one at a time.
    pub changes: Mutex<()>,
}

pub async fn serve(listener: UnixListener, agent: Arc<Agent>) {
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    loop {
        let Ok(slot) = Arc::clone(&slots).acquire_owned().await else {
            return;
        };
        match listener.accept().await {
            Ok((stream, _)) => {
                let agent = Arc::clone(&agent);
                tokio::spawn(async move {
                    // A broken or hostile client only loses its own connection.
                    let _ = handle(stream, &agent).await;
                    drop(slot);
                });
            }
            // For example out of file descriptors: wait instead of spinning.
            Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    }
}

async fn handle(mut stream: UnixStream, agent: &Arc<Agent>) -> io::Result<()> {
    // The kernel reports the peer's UID; the client cannot forge it.
    let uid = stream.peer_cred()?.uid();
    if uid != agent.panel_uid {
        agent.audit.record(uid, 0, "-", "forbidden")?;
        return reply(&mut stream, 0, Err(ErrorCode::Forbidden)).await;
    }
    let frame = timeout(IO_TIMEOUT, protocol::read_frame(&mut stream)).await??;
    let request = match protocol::decode_request(&frame) {
        Ok(request) => request,
        Err(code) => {
            agent.audit.record(uid, 0, "-", code.message_key())?;
            return reply(&mut stream, 0, Err(code)).await;
        }
    };
    let name = format!("{} {}", request.command.name(), request.command.target());
    let name = name.as_str();
    // Fail closed: a command that cannot be logged is not run.
    if agent
        .audit
        .record(uid, request.id, name, "started")
        .is_err()
    {
        return reply(&mut stream, request.id, Err(ErrorCode::AuditUnavailable)).await;
    }
    let result = run(agent, request.command).await;
    let outcome = result.as_ref().map_or_else(|e| e.message_key(), |_| "ok");
    agent.audit.record(uid, request.id, name, outcome)?;
    reply(&mut stream, request.id, result).await
}

async fn reply(
    stream: &mut UnixStream,
    id: u64,
    result: Result<Reply, ErrorCode>,
) -> io::Result<()> {
    let response = Response { id, result };
    timeout(IO_TIMEOUT, protocol::write_message(stream, &response)).await?
}

async fn run(agent: &Arc<Agent>, command: Command) -> Result<Reply, ErrorCode> {
    let changes = matches!(
        command,
        Command::CreateSite { .. }
            | Command::ApplySite { .. }
            | Command::DeleteSite { .. }
            | Command::IssueCertificate { .. }
            | Command::CronSet { .. }
            | Command::CreateDatabase { .. }
            | Command::DropDatabase { .. }
            | Command::GitDeploy { .. }
            | Command::BackupCreate { .. }
            | Command::BackupRestore { .. }
            | Command::BackupDelete { .. }
            | Command::AppDeploy { .. }
            | Command::AppRemove { .. }
            | Command::InstallWordpress { .. }
    );
    let _guard = if changes {
        Some(agent.changes.lock().await)
    } else {
        None
    };
    let agent = Arc::clone(agent);
    tokio::task::spawn_blocking(move || execute(&agent, &command))
        .await
        .map_err(|_| ErrorCode::CommandFailed)?
}

fn execute(agent: &Agent, command: &Command) -> Result<Reply, ErrorCode> {
    let os = agent.os;
    let file = |domain, path: &protocol::RelPath, op| file_operation(agent, domain, path, op);
    match command {
        Command::Ping => Ok(Reply::Pong {
            version: PROTOCOL_VERSION,
        }),
        Command::ServiceStatus { service } => Run::new(
            "/usr/bin/systemctl",
            &["is-active", "--quiet", os.unit(*service)],
        )
        .output()
        .map(|o| Reply::Service { active: o.ok }),
        Command::ServerStats => site::stats(),
        Command::CreateSite { domain } => site::create(os, domain),
        Command::ApplySite { site } => site::apply(os, site),
        Command::DeleteSite { domain } => site::remove(os, domain),
        Command::IssueCertificate { domain, authority } => site::certificate(domain, *authority),
        Command::FileList { domain, path } => file(domain, path, files::Op::List),
        Command::FileRead { domain, path } => file(domain, path, files::Op::Read),
        Command::FileWrite {
            domain,
            path,
            content,
        } => file(domain, path, files::Op::Write(content.clone())),
        Command::FileMakeDir { domain, path } => file(domain, path, files::Op::MakeDir),
        Command::FileDelete { domain, path } => file(domain, path, files::Op::Delete),
        Command::CronList { domain } => site::cron_list(domain),
        Command::CronSet { domain, jobs } => site::cron_set(domain, jobs),
        Command::CreateDatabase { name, password } => site::create_database(name, password),
        Command::DropDatabase { name } => site::drop_database(name),
        Command::ReadLog { domain, kind } => site::read_log(domain, *kind),
        Command::GitDeploy {
            domain,
            url,
            branch,
        } => site::git_deploy(domain, url, branch),
        Command::BackupCreate { target } => backup::create(target),
        Command::BackupList { target } => backup::list(target),
        Command::BackupRestore { target, id } => backup::restore(target, *id),
        Command::BackupDelete { target, id } => backup::delete(target, *id),
        Command::AppDeploy {
            domain,
            image,
            port,
            env,
            data,
        } => apps::deploy(domain, image, *port, env, data.as_ref()),
        Command::InstallWordpress {
            domain,
            database,
            password,
        } => wordpress::install(domain, database, password),
        Command::BackupRead { target, id, offset } => backup::read(target, *id, *offset),
        Command::AppRemove { domain } => apps::remove(domain),
        Command::AppStatus { domain } => apps::status(domain),
        Command::AppLogs { domain } => apps::logs(domain),
    }
}

fn file_operation(
    agent: &Agent,
    domain: &protocol::Domain,
    path: &protocol::RelPath,
    op: files::Op,
) -> Result<Reply, ErrorCode> {
    let (uid, gid) = site::site_ids(domain)?;
    let request = files::Request {
        root: site::paths(domain).public,
        path: path.clone(),
        op,
    };
    let input = serde_json::to_vec(&request).map_err(|_| ErrorCode::CommandFailed)?;
    let helper = agent.helper.to_str().ok_or(ErrorCode::CommandFailed)?;
    let output = Run::new(helper, &["fs-helper"])
        .user(uid, gid)
        .stdin(input)
        .check()?;
    serde_json::from_slice::<Result<Reply, ErrorCode>>(&output)
        .map_err(|_| ErrorCode::CommandFailed)?
}
