//! Container apps, run with Podman: no daemon and no socket to hand out. Each
//! container gets its own user namespace, so root inside it is nobody outside.

use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::Duration,
};

use protocol::{Domain, EnvVar, ErrorCode, ImageRef, MountPath, Reply};

use crate::{exec::Run, site};

const PODMAN: &str = "/usr/bin/podman";
const STATE_DIR: &str = "/var/lib/panelyn-agent";
const MAX_ENV: usize = 50;

fn failed<T>(_: T) -> ErrorCode {
    ErrorCode::CommandFailed
}

/// Images without a registry come from Docker Hub.
pub fn full_name(image: &str) -> String {
    match image.split_once('/') {
        None => format!("docker.io/library/{image}"),
        Some((first, _)) if first.contains('.') || first.contains(':') => image.to_owned(),
        Some(_) => format!("docker.io/{image}"),
    }
}

/// The loopback port nginx forwards this site to.
pub fn host_port(domain: &Domain) -> u16 {
    let name = site::user_name(domain);
    let value = name.bytes().fold(0_u32, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(u32::from(b))
    });
    20_000 + (value % 10_000) as u16
}

fn private(path: &Path) -> Result<File, ErrorCode> {
    let dir = path.parent().ok_or(ErrorCode::CommandFailed)?;
    fs::create_dir_all(dir).map_err(failed)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(failed)?;
    OpenOptions::new()
        .write(true)
        .read(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .map_err(failed)
}

fn state_file(domain: &Domain, extension: &str) -> PathBuf {
    Path::new(STATE_DIR).join(format!("{}.{extension}", site::user_name(domain)))
}

fn podman(args: &[&str]) -> Result<Vec<u8>, ErrorCode> {
    Run::new(PODMAN, args)
        .env("HOME", "/root")
        .timeout(Duration::from_secs(120))
        .check()
}

pub fn deploy(
    domain: &Domain,
    image: &ImageRef,
    port: u16,
    env: &[EnvVar],
    data: Option<&MountPath>,
) -> Result<Reply, ErrorCode> {
    site::site_ids(domain)?;
    if port == 0 || env.len() > MAX_ENV {
        return Err(ErrorCode::BadRequest);
    }
    let name = site::user_name(domain);
    let previous = format!("{name}-previous");
    let image = full_name(image.as_str());
    Run::new(PODMAN, &["pull", "--quiet", &image])
        .env("HOME", "/root")
        .timeout(Duration::from_secs(240))
        .check()?;

    let env_file = state_file(domain, "env");
    let mut file = private(&env_file)?;
    for var in env {
        writeln!(file, "{}={}", var.name.as_str(), var.value.as_str()).map_err(failed)?;
    }
    let env_path = env_file.to_str().ok_or(ErrorCode::CommandFailed)?;
    let publish = format!("127.0.0.1:{}:{port}", host_port(domain));

    // The data folder sits under the root-owned site folder; Podman gives it to
    // the container's own (unprivileged) user on every start.
    let volume = match data {
        Some(path) => {
            let dir = site::paths(domain).root.join("appdata");
            fs::create_dir_all(&dir).map_err(failed)?;
            let dir = dir.to_str().ok_or(ErrorCode::CommandFailed)?;
            Some(format!("{dir}:{}:U,Z", path.as_str()))
        }
        None => None,
    };

    // Keep the running container until the new one has started.
    let _ = podman(&["rm", "--force", "--ignore", &previous]);
    let had_previous = podman(&["container", "exists", &name]).is_ok();
    if had_previous {
        podman(&["stop", "--ignore", &name])?;
        podman(&["rename", &name, &previous])?;
    }
    let mut args = vec![
        "run",
        "--detach",
        "--name",
        &name,
        "--restart=always",
        "--userns=auto",
        "--cap-drop=all",
        "--cap-add=CHOWN,DAC_OVERRIDE,FOWNER,SETGID,SETUID,NET_BIND_SERVICE",
        "--security-opt=no-new-privileges",
        "--memory=512m",
        "--pids-limit=256",
        "--publish",
        &publish,
        "--env-file",
        env_path,
    ];
    if let Some(volume) = &volume {
        args.extend(["--volume", volume]);
    }
    args.push(&image);
    let started = podman(&args);
    match started {
        Ok(_) => {
            let _ = podman(&["rm", "--force", "--ignore", &previous]);
            Ok(Reply::Done)
        }
        Err(error) => {
            let _ = podman(&["rm", "--force", "--ignore", &name]);
            if had_previous {
                let _ = podman(&["rename", &previous, &name]);
                let _ = podman(&["start", &name]);
            }
            Err(error)
        }
    }
}

pub fn remove(domain: &Domain) -> Result<Reply, ErrorCode> {
    let name = site::user_name(domain);
    podman(&["rm", "--force", "--ignore", &name])?;
    let _ = fs::remove_file(state_file(domain, "env"));
    Ok(Reply::Done)
}

pub fn status(domain: &Domain) -> Result<Reply, ErrorCode> {
    site::site_ids(domain)?;
    let name = site::user_name(domain);
    let text = podman(&[
        "inspect",
        "--type",
        "container",
        "--format",
        "{{.State.Running}} {{.ImageName}}",
        &name,
    ])
    .map_err(|_| ErrorCode::NotFound)?;
    let text = String::from_utf8_lossy(&text);
    let (running, image) = text
        .trim()
        .split_once(' ')
        .ok_or(ErrorCode::CommandFailed)?;
    Ok(Reply::App {
        running: running == "true",
        image: image.to_owned(),
    })
}

pub fn logs(domain: &Domain) -> Result<Reply, ErrorCode> {
    site::site_ids(domain)?;
    let name = site::user_name(domain);
    let path = state_file(domain, "log");
    let mut file = private(&path)?;
    Run::new(PODMAN, &["logs", "--tail", "200", &name])
        .env("HOME", "/root")
        .output_file(file.try_clone().map_err(failed)?)
        .with_errors()
        .check()?;
    let size = file.seek(SeekFrom::End(0)).map_err(failed)?;
    file.seek(SeekFrom::Start(size.saturating_sub(64 * 1024)))
        .map_err(failed)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(failed)?;
    let _ = fs::remove_file(path);
    Ok(Reply::Log {
        text: String::from_utf8_lossy(&bytes).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_names_are_completed_and_ports_stay_in_range() {
        assert_eq!(full_name("nginx:alpine"), "docker.io/library/nginx:alpine");
        assert_eq!(full_name("owner/app"), "docker.io/owner/app");
        assert_eq!(full_name("ghcr.io/o/a:1"), "ghcr.io/o/a:1");
        let domain = Domain::try_from("a.example.com".to_owned()).unwrap();
        assert!((20_000..30_000).contains(&host_port(&domain)));
    }
}
