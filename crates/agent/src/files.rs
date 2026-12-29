//! File manager operations. These run in a separate process that has already
//! dropped to the site's own user, so the kernel enforces what can be touched.

use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use protocol::{ErrorCode, FileEntry, MAX_FILE, RelPath, Reply};
use serde::{Deserialize, Serialize};

const MAX_ENTRIES: usize = 2000;

#[derive(Serialize, Deserialize)]
pub enum Op {
    List,
    Read,
    Write(String),
    MakeDir,
    Delete,
}

#[derive(Serialize, Deserialize)]
pub struct Request {
    pub root: PathBuf,
    pub path: RelPath,
    pub op: Op,
}

fn code(error: &io::Error) -> ErrorCode {
    match error.kind() {
        io::ErrorKind::NotFound => ErrorCode::NotFound,
        io::ErrorKind::AlreadyExists => ErrorCode::AlreadyExists,
        io::ErrorKind::PermissionDenied => ErrorCode::Forbidden,
        _ => ErrorCode::CommandFailed,
    }
}

/// Resolves symlinks and refuses anything that ends up outside `root`.
fn inside(root: &Path, path: &Path) -> Result<PathBuf, ErrorCode> {
    let root = fs::canonicalize(root).map_err(|e| code(&e))?;
    let real = fs::canonicalize(path).map_err(|e| code(&e))?;
    if real.starts_with(&root) {
        Ok(real)
    } else {
        Err(ErrorCode::Forbidden)
    }
}

/// The path of an entry that may not exist yet: its parent must be inside.
fn entry(root: &Path, rel: &str) -> Result<PathBuf, ErrorCode> {
    let full = root.join(rel);
    let (Some(parent), Some(name)) = (full.parent(), full.file_name()) else {
        return Err(ErrorCode::Forbidden);
    };
    if rel.is_empty() {
        return Err(ErrorCode::Forbidden);
    }
    Ok(inside(root, parent)?.join(name))
}

pub fn perform(request: &Request) -> Result<Reply, ErrorCode> {
    let (root, rel) = (request.root.as_path(), request.path.as_str());
    match &request.op {
        Op::List => {
            let dir = inside(root, &root.join(rel))?;
            let mut entries: Vec<FileEntry> = fs::read_dir(dir)
                .map_err(|e| code(&e))?
                .filter_map(Result::ok)
                .take(MAX_ENTRIES)
                .filter_map(|item| {
                    let meta = item.metadata().ok()?;
                    Some(FileEntry {
                        name: item.file_name().into_string().ok()?,
                        dir: meta.is_dir(),
                        size: meta.len(),
                        modified: meta
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                            .map_or(0, |d| d.as_secs()),
                    })
                })
                .collect();
            entries.sort_by(|a, b| (!a.dir, &a.name).cmp(&(!b.dir, &b.name)));
            Ok(Reply::Files { entries })
        }
        Op::Read => {
            let file = inside(root, &root.join(rel))?;
            let meta = fs::metadata(&file).map_err(|e| code(&e))?;
            if !meta.is_file() {
                return Err(ErrorCode::NotFound);
            }
            if meta.len() > MAX_FILE as u64 {
                return Err(ErrorCode::TooLarge);
            }
            let mut bytes = Vec::new();
            fs::File::open(file)
                .and_then(|f| f.take(MAX_FILE as u64).read_to_end(&mut bytes))
                .map_err(|e| code(&e))?;
            let content = String::from_utf8(bytes).map_err(|_| ErrorCode::NotText)?;
            Ok(Reply::File { content })
        }
        Op::Write(content) => {
            if content.len() > MAX_FILE {
                return Err(ErrorCode::TooLarge);
            }
            let target = entry(root, rel)?;
            // Write beside the target, then swap, so a failure keeps the old file.
            let temp = target.with_file_name(format!(".panelyn-{}.tmp", std::process::id()));
            let written = fs::write(&temp, content).and_then(|()| fs::rename(&temp, &target));
            if let Err(error) = written {
                let _ = fs::remove_file(&temp);
                return Err(code(&error));
            }
            Ok(Reply::Done)
        }
        Op::MakeDir => {
            fs::create_dir(entry(root, rel)?).map_err(|e| code(&e))?;
            Ok(Reply::Done)
        }
        Op::Delete => {
            let target = entry(root, rel)?;
            let meta = fs::symlink_metadata(&target).map_err(|e| code(&e))?;
            if meta.is_dir() {
                fs::remove_dir_all(target)
            } else {
                fs::remove_file(target)
            }
            .map_err(|e| code(&e))?;
            Ok(Reply::Done)
        }
    }
}

/// Entry point of the unprivileged helper process.
pub fn helper() -> io::Result<()> {
    let mut input = Vec::new();
    io::stdin()
        .take(protocol::MAX_FRAME as u64)
        .read_to_end(&mut input)?;
    let result = serde_json::from_slice::<Request>(&input)
        .map_err(|_| ErrorCode::BadRequest)
        .and_then(|request| perform(&request));
    io::stdout().write_all(&serde_json::to_vec(&result)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(root: &Path, path: &str, op: Op) -> Result<Reply, ErrorCode> {
        perform(&Request {
            root: root.to_path_buf(),
            path: RelPath::try_from(path.to_owned()).unwrap(),
            op,
        })
    }

    #[test]
    fn symlinks_cannot_leave_the_site() {
        let base = std::env::temp_dir().join(format!("files-{}", std::process::id()));
        let root = base.join("public");
        fs::create_dir_all(&root).unwrap();
        fs::write(base.join("secret"), "other site").unwrap();
        std::os::unix::fs::symlink(&base, root.join("out")).unwrap();

        assert_eq!(
            run(&root, "out/secret", Op::Read),
            Err(ErrorCode::Forbidden)
        );
        assert_eq!(run(&root, "out", Op::List), Err(ErrorCode::Forbidden));
        assert_eq!(
            run(&root, "out/new", Op::Write("x".into())),
            Err(ErrorCode::Forbidden)
        );
        assert_eq!(run(&root, "", Op::Delete), Err(ErrorCode::Forbidden));
        // Deleting the link removes only the link.
        assert_eq!(run(&root, "out", Op::Delete), Ok(Reply::Done));
        assert!(base.join("secret").exists());

        assert_eq!(
            run(&root, "a.php", Op::Write("<?php".into())),
            Ok(Reply::Done)
        );
        assert_eq!(
            run(&root, "a.php", Op::Read),
            Ok(Reply::File {
                content: "<?php".into()
            })
        );
        fs::remove_dir_all(base).unwrap();
    }
}
