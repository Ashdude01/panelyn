//! One-click WordPress. Everything that touches the site's files runs as the
//! site's own user.

use std::{fs::File, io::Read, time::Duration};

use protocol::{DbName, Domain, ErrorCode, Reply, Secret};

use crate::{exec::Run, site};

const ARCHIVE: &str = "https://wordpress.org/latest.tar.gz";

fn failed<T>(_: T) -> ErrorCode {
    ErrorCode::CommandFailed
}

fn random_text(length: usize) -> Result<String, ErrorCode> {
    let mut bytes = vec![0_u8; length / 2];
    File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(failed)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn config(database: &str, password: &str) -> Result<String, ErrorCode> {
    let mut text = format!(
        "<?php\ndefine('DB_NAME', '{database}');\ndefine('DB_USER', '{database}');\n\
define('DB_PASSWORD', '{password}');\ndefine('DB_HOST', 'localhost');\n\
define('DB_CHARSET', 'utf8mb4');\ndefine('DB_COLLATE', '');\n"
    );
    for name in [
        "AUTH_KEY",
        "SECURE_AUTH_KEY",
        "LOGGED_IN_KEY",
        "NONCE_KEY",
        "AUTH_SALT",
        "SECURE_AUTH_SALT",
        "LOGGED_IN_SALT",
        "NONCE_SALT",
    ] {
        text.push_str(&format!("define('{name}', '{}');\n", random_text(64)?));
    }
    text.push_str(
        "define('FS_METHOD', 'direct');\n$table_prefix = 'wp_';\ndefine('WP_DEBUG', false);\n\
if (!defined('ABSPATH')) { define('ABSPATH', __DIR__ . '/'); }\nrequire_once ABSPATH . 'wp-settings.php';\n",
    );
    Ok(text)
}

/// Downloads, checks and unpacks WordPress into an untouched site, then creates
/// its database. The first visit asks the owner to choose the admin account.
pub fn install(domain: &Domain, database: &DbName, password: &Secret) -> Result<Reply, ErrorCode> {
    let (uid, gid) = site::site_ids(domain)?;
    let p = site::paths(domain);
    let public = p.public.to_str().ok_or(ErrorCode::CommandFailed)?;
    let work = p.private.join("wordpress");
    let work = work.to_str().ok_or(ErrorCode::CommandFailed)?;
    // Never overwrite someone's site: only the generated welcome page may be there.
    let present = Run::new(
        "/usr/bin/find",
        &[public, "-mindepth", "1", "-printf", "%P\n"],
    )
    .user(uid, gid)
    .check()?;
    if String::from_utf8_lossy(&present)
        .lines()
        .any(|l| l != "index.php")
    {
        return Err(ErrorCode::AlreadyExists);
    }
    let run = |program: &'static str, args: &[&str]| {
        Run::new(program, args)
            .user(uid, gid)
            .timeout(Duration::from_secs(180))
            .check()
    };
    run("/usr/bin/rm", &["-rf", "--", work])?;
    run("/usr/bin/mkdir", &["--", work])?;
    let archive = format!("{work}/wordpress.tar.gz");
    let checksum = format!("{ARCHIVE}.sha1");
    run(
        "/usr/bin/curl",
        &[
            "--fail", "--silent", "--proto", "=https", "--output", &archive, ARCHIVE,
        ],
    )?;
    let expected = run(
        "/usr/bin/curl",
        &["--fail", "--silent", "--proto", "=https", &checksum],
    )?;
    let actual = run("/usr/bin/sha1sum", &["--", &archive])?;
    let expected = String::from_utf8_lossy(&expected).trim().to_owned();
    if expected.len() != 40 || !String::from_utf8_lossy(&actual).starts_with(&expected) {
        return Err(ErrorCode::CommandFailed);
    }
    site::create_database(database, password)?;
    let finished = (|| {
        let name = site::database_name(database);
        let file = format!("{public}/wp-config.php");
        run(
            "/usr/bin/tar",
            &["-xzf", &archive, "-C", public, "--strip-components=1"],
        )?;
        // Created empty and private first, so the password is never readable by others.
        run("/usr/bin/install", &["-m", "0600", "/dev/null", &file])?;
        Run::new("/usr/bin/tee", &[&file])
            .user(uid, gid)
            .stdin(config(&name, password.as_str())?.into_bytes())
            .check()?;
        run("/usr/bin/rm", &["-rf", "--", work]).map(drop)
    })();
    if finished.is_err() {
        let _ = site::drop_database(database);
    }
    finished.map(|()| Reply::Done)
}
