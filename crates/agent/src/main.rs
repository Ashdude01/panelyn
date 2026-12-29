//! Usage: agent --panel-uid N --panel-gid N [--socket PATH] [--audit-log PATH]

use std::{
    fs, io,
    os::unix::fs::{FileTypeExt, PermissionsExt, chown},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
};

use agent::{audit::Audit, files, os::Os, server};
use tokio::net::UnixListener;

struct Options {
    panel_uid: u32,
    panel_gid: u32,
    socket: PathBuf,
    audit_log: PathBuf,
}

fn parse(mut args: impl Iterator<Item = String>) -> Option<Options> {
    let (mut uid, mut gid) = (None, None);
    let mut socket = PathBuf::from(protocol::DEFAULT_SOCKET);
    let mut audit_log = PathBuf::from("/var/log/panelyn-audit.log");
    while let Some(flag) = args.next() {
        let value = args.next()?;
        match flag.as_str() {
            "--panel-uid" => uid = Some(value.parse().ok()?),
            "--panel-gid" => gid = Some(value.parse().ok()?),
            "--socket" => socket = value.into(),
            "--audit-log" => audit_log = value.into(),
            _ => return None,
        }
    }
    // The panel must be an unprivileged account.
    Some(Options {
        panel_uid: uid.filter(|&u| u != 0)?,
        panel_gid: gid.filter(|&g| g != 0)?,
        socket,
        audit_log,
    })
}

/// Creates the socket so that only root and the panel's group can reach it.
fn bind(path: &Path, gid: u32) -> io::Result<UnixListener> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    fs::create_dir_all(dir)?;
    chown(dir, None, Some(gid))?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o750))?;
    // Remove a socket left by an earlier run, but never any other kind of file.
    if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket()) {
        fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)?;
    chown(path, None, Some(gid))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o660))?;
    Ok(listener)
}

#[tokio::main]
async fn main() -> ExitCode {
    // Started again by the agent itself, already running as a site's user.
    if std::env::args().nth(1).as_deref() == Some("fs-helper") {
        return match files::helper() {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    let Some(helper) = std::env::current_exe().ok() else {
        eprintln!("agent.error.startup");
        return ExitCode::FAILURE;
    };
    let Some(options) = parse(std::env::args().skip(1)) else {
        eprintln!("agent.error.usage");
        return ExitCode::FAILURE;
    };
    let release = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let Some(os) = Os::detect(&release) else {
        eprintln!("agent.error.unsupported_os");
        return ExitCode::FAILURE;
    };
    let started = Audit::open(&options.audit_log).and_then(|audit| {
        let listener = bind(&options.socket, options.panel_gid)?;
        Ok((audit, listener))
    });
    let (audit, listener) = match started {
        Ok(parts) => parts,
        Err(error) => {
            eprintln!("agent.error.startup {error}");
            return ExitCode::FAILURE;
        }
    };
    println!("agent.status.ready protocol={}", protocol::PROTOCOL_VERSION);
    let agent = server::Agent {
        panel_uid: options.panel_uid,
        os,
        audit,
        helper,
        changes: tokio::sync::Mutex::new(()),
    };
    server::serve(listener, Arc::new(agent)).await;
    ExitCode::FAILURE
}
