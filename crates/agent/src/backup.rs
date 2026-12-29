//! Backups are written and kept by root. The site's files are read and written
//! only by processes running as the site's own user, so links planted in a
//! site cannot pull other files into a backup or push them out of one.

use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use protocol::{Backup, BackupTarget, ErrorCode, Reply};

use crate::{exec::Run, site};

const BACKUP_DIR: &str = "/var/backups/panelyn";
/// Older backups of the same target are removed.
const KEEP: usize = 7;
const LIMIT: Duration = Duration::from_secs(250);

fn failed<T>(_: T) -> ErrorCode {
    ErrorCode::CommandFailed
}

fn folder(target: &BackupTarget) -> PathBuf {
    let kind = match target {
        BackupTarget::Site { .. } => "sites",
        BackupTarget::Database { .. } => "databases",
    };
    Path::new(BACKUP_DIR).join(kind).join(target.name())
}

fn suffix(target: &BackupTarget) -> &'static str {
    match target {
        BackupTarget::Site { .. } => ".tar.gz",
        BackupTarget::Database { .. } => ".sql.gz",
    }
}

fn file_of(target: &BackupTarget, id: u64) -> PathBuf {
    folder(target).join(format!("{id}{}", suffix(target)))
}

fn private_file(path: &Path) -> Result<File, ErrorCode> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(failed)
}

fn items(target: &BackupTarget) -> Vec<Backup> {
    let Ok(entries) = fs::read_dir(folder(target)) else {
        return Vec::new();
    };
    let mut items: Vec<Backup> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            Some(Backup {
                id: name.strip_suffix(suffix(target))?.parse().ok()?,
                size: entry.metadata().ok()?.len(),
            })
        })
        .collect();
    items.sort_by_key(|b| std::cmp::Reverse(b.id));
    items
}

pub fn list(target: &BackupTarget) -> Result<Reply, ErrorCode> {
    Ok(Reply::Backups {
        items: items(target),
    })
}

fn write(target: &BackupTarget) -> Result<(), ErrorCode> {
    let dir = folder(target);
    fs::create_dir_all(&dir).map_err(failed)?;
    fs::set_permissions(BACKUP_DIR, fs::Permissions::from_mode(0o700)).map_err(failed)?;
    let mut id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(failed)?
        .as_secs();
    while file_of(target, id).exists() {
        id += 1;
    }
    let part = dir.join(format!("{id}.part"));
    let _ = fs::remove_file(&part);
    let made = match target {
        BackupTarget::Site { domain } => {
            let (uid, gid) = site::site_ids(domain)?;
            let public = site::paths(domain).public;
            let public = public.to_str().ok_or(ErrorCode::CommandFailed)?;
            Run::new("/usr/bin/tar", &["-czf", "-", "-C", public, "."])
                .user(uid, gid)
                .output_file(private_file(&part)?)
                .timeout(LIMIT)
                .check()
                .map(drop)
        }
        BackupTarget::Database { name } => dump(&site::database_name(name), &dir, id, &part),
    };
    if let Err(error) = made.and_then(|()| fs::rename(&part, file_of(target, id)).map_err(failed)) {
        let _ = fs::remove_file(&part);
        return Err(error);
    }
    Ok(())
}

fn dump(database: &str, dir: &Path, id: u64, part: &Path) -> Result<(), ErrorCode> {
    let plain = dir.join(format!("{id}.sql"));
    let _ = fs::remove_file(&plain);
    let result = Run::new("/usr/bin/mariadb-dump", &["--single-transaction", database])
        .output_file(private_file(&plain)?)
        .timeout(LIMIT)
        .check()
        .and_then(|_| File::open(&plain).map_err(failed))
        .and_then(|input| {
            Run::new("/usr/bin/gzip", &["-c"])
                .input_file(input)
                .output_file(private_file(part)?)
                .timeout(LIMIT)
                .check()
        });
    let _ = fs::remove_file(plain);
    result.map(drop)
}

/// Removes the oldest backups beyond `KEEP`.
fn prune(target: &BackupTarget) {
    for old in items(target).into_iter().skip(KEEP) {
        let _ = fs::remove_file(file_of(target, old.id));
    }
}

pub fn create(target: &BackupTarget) -> Result<Reply, ErrorCode> {
    write(target)?;
    prune(target);
    list(target)
}

/// Checks the archive and keeps a copy of the current state before replacing it.
pub fn restore(target: &BackupTarget, id: u64) -> Result<Reply, ErrorCode> {
    let archive = file_of(target, id);
    let open = || File::open(&archive).map_err(|_| ErrorCode::NotFound);
    Run::new("/usr/bin/gzip", &["-t"])
        .input_file(open()?)
        .timeout(LIMIT)
        .check()?;
    let input = open()?;
    write(target)?;
    match target {
        BackupTarget::Site { domain } => {
            let (uid, gid) = site::site_ids(domain)?;
            let public = site::paths(domain).public;
            let public = public.to_str().ok_or(ErrorCode::CommandFailed)?;
            Run::new("/usr/bin/find", &[public, "-mindepth", "1", "-delete"])
                .user(uid, gid)
                .check()?;
            Run::new("/usr/bin/tar", &["-xzf", "-", "-C", public])
                .user(uid, gid)
                .input_file(input)
                .timeout(LIMIT)
                .check()?;
        }
        BackupTarget::Database { name } => {
            let database = site::database_name(name);
            let plain = folder(target).join("restore.sql");
            let _ = fs::remove_file(&plain);
            let result = Run::new("/usr/bin/gzip", &["-dc"])
                .input_file(input)
                .output_file(private_file(&plain)?)
                .timeout(LIMIT)
                .check()
                .and_then(|_| File::open(&plain).map_err(failed))
                .and_then(|sql| {
                    // Statements aimed at any other database are ignored.
                    Run::new("/usr/bin/mariadb", &["--one-database", &database])
                        .input_file(sql)
                        .timeout(LIMIT)
                        .check()
                });
            let _ = fs::remove_file(plain);
            result?;
        }
    }
    prune(target);
    list(target)
}

const CHUNK: u64 = 512 * 1024;

pub fn read(target: &BackupTarget, id: u64, offset: u64) -> Result<Reply, ErrorCode> {
    let mut file = File::open(file_of(target, id)).map_err(|_| ErrorCode::NotFound)?;
    let total = file.metadata().map_err(failed)?.len();
    file.seek(SeekFrom::Start(offset)).map_err(failed)?;
    let mut bytes = Vec::new();
    file.take(CHUNK).read_to_end(&mut bytes).map_err(failed)?;
    Ok(Reply::Chunk {
        data: bytes.iter().map(|b| format!("{b:02x}")).collect(),
        total,
    })
}

pub fn delete(target: &BackupTarget, id: u64) -> Result<Reply, ErrorCode> {
    fs::remove_file(file_of(target, id)).map_err(|_| ErrorCode::NotFound)?;
    list(target)
}
