//! Creating, changing and removing sites. Each site has its own Linux user and
//! its own PHP-FPM pool.

use std::{
    fs,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt, chown},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use protocol::{
    Authority, Branch, CronJob, DbName, Domain, ErrorCode, GitUrl, LogKind, PRODUCT_NAME, Reply,
    Secret, SiteSpec, Stats,
};

use crate::{apps, exec::Run, os::Os};

pub const SITES_DIR: &str = "/srv/panelyn/sites";
const SOCKET_DIR: &str = "/run/panelyn-php";
/// Root-owned. Certificate challenges are never written where a site user can
/// plant links.
const ACME_DIR: &str = "/srv/panelyn/acme";
const NGINX_DIR: &str = "/etc/nginx/conf.d";
const LOG_TAIL: u64 = 64 * 1024;

fn failed<T>(_: T) -> ErrorCode {
    ErrorCode::CommandFailed
}

/// Linux user names are short, so derive a stable one from the domain.
pub fn user_name(domain: &Domain) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in domain.as_str().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("pl{:014x}", hash & 0x00ff_ffff_ffff_ffff)
}

pub struct Paths {
    pub root: PathBuf,
    pub public: PathBuf,
    pub private: PathBuf,
    pub logs: PathBuf,
    pub ssl: PathBuf,
}

pub fn paths(domain: &Domain) -> Paths {
    let root = Path::new(SITES_DIR).join(domain.as_str());
    Paths {
        public: root.join("public"),
        private: root.join("private"),
        logs: root.join("logs"),
        ssl: root.join("ssl"),
        root,
    }
}

fn text(path: &Path) -> Result<&str, ErrorCode> {
    path.to_str().ok_or(ErrorCode::CommandFailed)
}

fn id_of(user: &str) -> Option<(u32, u32)> {
    let passwd = fs::read_to_string("/etc/passwd").ok()?;
    passwd.lines().find_map(|line| {
        let mut fields = line.split(':');
        if fields.next()? != user {
            return None;
        }
        let mut ids = fields.skip(1);
        Some((ids.next()?.parse().ok()?, ids.next()?.parse().ok()?))
    })
}

/// The user and group of an existing site.
pub fn site_ids(domain: &Domain) -> Result<(u32, u32), ErrorCode> {
    if !paths(domain).root.is_dir() {
        return Err(ErrorCode::NotFound);
    }
    id_of(&user_name(domain))
        .filter(|&(uid, gid)| uid != 0 && gid != 0)
        .ok_or(ErrorCode::NotFound)
}

fn make_dir(path: &Path, uid: u32, gid: u32, mode: u32) -> Result<(), ErrorCode> {
    fs::create_dir_all(path).map_err(failed)?;
    chown(path, Some(uid), Some(gid)).map_err(failed)?;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(failed)
}

/// Replaces a configuration file in one step and returns what it held before.
fn swap(path: &Path, content: Option<&str>) -> Result<Option<String>, ErrorCode> {
    let previous = fs::read_to_string(path).ok();
    match content {
        Some(content) => {
            let temp = path.with_extension("tmp");
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o644)
                .open(&temp)
                .map_err(failed)?;
            file.write_all(content.as_bytes()).map_err(failed)?;
            file.sync_all().map_err(failed)?;
            fs::rename(temp, path).map_err(failed)?;
        }
        None if previous.is_some() => fs::remove_file(path).map_err(failed)?,
        None => {}
    }
    Ok(previous)
}

fn reload(os: Os, service: protocol::Service) -> Result<(), ErrorCode> {
    Run::new(
        "/usr/bin/systemctl",
        &["reload-or-restart", os.unit(service)],
    )
    .check()
    .map(drop)
}

fn test_config(os: Os) -> Result<(), ErrorCode> {
    Run::new("/usr/sbin/nginx", &["-t", "-q"]).check()?;
    Run::new(os.php_fpm(), &["-t"]).check().map(drop)
}

fn pool_file(os: Os, user: &str) -> PathBuf {
    Path::new(os.php_pool_dir()).join(format!("{user}.conf"))
}

fn vhost_file(domain: &Domain) -> PathBuf {
    Path::new(NGINX_DIR).join(format!("panelyn-{}.conf", domain.as_str()))
}

fn pool_config(os: Os, domain: &Domain) -> String {
    let user = user_name(domain);
    let p = paths(domain);
    let (public, private) = (p.public.display(), p.private.display());
    let web = os.web_user();
    format!(
        "[{user}]\nuser = {user}\ngroup = {user}\nlisten = {SOCKET_DIR}/{user}.sock\n\
listen.owner = {web}\nlisten.group = {web}\nlisten.mode = 0600\n\
pm = ondemand\npm.max_children = 8\npm.process_idle_timeout = 30s\n\
php_admin_value[open_basedir] = {public}:{private}\n\
php_admin_value[upload_tmp_dir] = {private}/tmp\n\
php_admin_value[sys_temp_dir] = {private}/tmp\n\
php_admin_value[session.save_path] = {private}/sessions\n\
php_admin_value[disable_functions] = exec,passthru,shell_exec,system,proc_open,popen\n\
security.limit_extensions = .php\n"
    )
}

fn vhost_config(site: &SiteSpec) -> String {
    let domain = site.domain.as_str();
    let user = user_name(&site.domain);
    let p = paths(&site.domain);
    let (public, logs, ssl) = (p.public.display(), p.logs.display(), p.ssl.display());
    let mut names = domain.to_owned();
    for alias in &site.aliases {
        names.push(' ');
        names.push_str(alias.as_str());
    }
    let body = if site.enabled && site.app {
        let port = apps::host_port(&site.domain);
        format!(
            "    location ^~ /.well-known/acme-challenge/ {{ root {ACME_DIR}; }}\n\
    location / {{\n        proxy_pass http://127.0.0.1:{port};\n        proxy_http_version 1.1;\n\
        proxy_set_header Host $host;\n        proxy_set_header X-Real-IP $remote_addr;\n\
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n\
        proxy_set_header X-Forwarded-Proto $scheme;\n\
        proxy_set_header Upgrade $http_upgrade;\n        proxy_set_header Connection $http_connection;\n    }}\n"
        )
    } else if site.enabled {
        format!(
            "    root {public};\n    index index.php index.html;\n\
    disable_symlinks if_not_owner from=$document_root;\n\
    location ^~ /.well-known/acme-challenge/ {{ root {ACME_DIR}; }}\n\
    location ~ /\\. {{ deny all; }}\n\
    location / {{ try_files $uri $uri/ /index.php?$args; }}\n\
    location ~ \\.php$ {{\n        try_files $uri =404;\n        include fastcgi_params;\n\
        fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;\n\
        fastcgi_pass unix:{SOCKET_DIR}/{user}.sock;\n    }}\n"
        )
    } else {
        "    location / { return 503; }\n".to_owned()
    };
    let log = format!(
        "    access_log {logs}/access.log;\n    error_log {logs}/error.log;\n    server_tokens off;\n\
    add_header X-Content-Type-Options nosniff always;\n"
    );
    let mut config = format!(
        "server {{\n    listen 80;\n    listen [::]:80;\n    server_name {names};\n{log}{body}}}\n"
    );
    if site.tls {
        config.push_str(&format!(
            "server {{\n    listen 443 ssl;\n    listen [::]:443 ssl;\n    server_name {names};\n\
    ssl_certificate {ssl}/fullchain.pem;\n    ssl_certificate_key {ssl}/key.pem;\n\
    ssl_protocols TLSv1.2 TLSv1.3;\n{log}{body}}}\n"
        ));
    }
    config
}

/// Writes both configuration files; restores the old ones if either is refused.
fn apply_configs(os: Os, site: &SiteSpec) -> Result<(), ErrorCode> {
    let vhost = vhost_file(&site.domain);
    let pool = pool_file(os, &user_name(&site.domain));
    let old_pool = swap(&pool, Some(&pool_config(os, &site.domain)))?;
    let old_vhost = swap(&vhost, Some(&vhost_config(site)));
    let applied = old_vhost
        .as_ref()
        .map_err(|e| *e)
        .and_then(|_| test_config(os))
        .and_then(|()| reload(os, protocol::Service::PhpFpm))
        .and_then(|()| reload(os, protocol::Service::Nginx));
    if applied.is_err() {
        let _ = swap(&pool, old_pool.as_deref());
        if let Ok(previous) = old_vhost {
            let _ = swap(&vhost, previous.as_deref());
        }
        let _ = reload(os, protocol::Service::PhpFpm);
        let _ = reload(os, protocol::Service::Nginx);
    }
    applied
}

pub fn create(os: Os, domain: &Domain) -> Result<Reply, ErrorCode> {
    let p = paths(domain);
    let user = user_name(domain);
    if p.root.exists() || id_of(&user).is_some() {
        return Err(ErrorCode::AlreadyExists);
    }
    let result = build(os, domain, &p, &user);
    if result.is_err() {
        // Undo whatever was made, so the same request can simply be retried.
        let _ = remove(os, domain);
    }
    result.map(|()| Reply::Done)
}

fn build(os: Os, domain: &Domain, p: &Paths, user: &str) -> Result<(), ErrorCode> {
    let (_, web_gid) = id_of(os.web_user()).ok_or(ErrorCode::CommandFailed)?;
    Run::new(
        "/usr/sbin/useradd",
        &[
            "--system",
            "--user-group",
            "--no-create-home",
            "--home-dir",
            text(&p.private)?,
            "--shell",
            "/usr/sbin/nologin",
            user,
        ],
    )
    .check()?;
    let (uid, gid) = id_of(user).ok_or(ErrorCode::CommandFailed)?;
    make_dir(Path::new(SITES_DIR), 0, 0, 0o755)?;
    make_dir(&p.root, 0, 0, 0o755)?;
    make_dir(&p.logs, 0, 0, 0o750)?;
    make_dir(&p.ssl, 0, 0, 0o700)?;
    make_dir(&p.private, uid, gid, 0o700)?;
    make_dir(&p.private.join("tmp"), uid, gid, 0o700)?;
    make_dir(&p.private.join("sessions"), uid, gid, 0o700)?;
    // Set-group-ID: new files stay readable by the web server and nobody else.
    make_dir(&p.public, uid, web_gid, 0o2750)?;
    make_dir(Path::new(SOCKET_DIR), 0, 0, 0o755)?;
    // Present only on SELinux systems: apply the installer's labels to the new folders.
    if Path::new("/usr/sbin/restorecon").exists() {
        let _ = Run::new("/usr/sbin/restorecon", &["-R", text(&p.root)?]).output();
    }
    Run::new("/usr/bin/tee", &[text(&p.public.join("index.php"))?])
        .user(uid, gid)
        .stdin(welcome(domain).into_bytes())
        .check()?;
    apply_configs(
        os,
        &SiteSpec {
            domain: domain.clone(),
            aliases: Vec::new(),
            enabled: true,
            tls: false,
            app: false,
        },
    )
}

fn welcome(domain: &Domain) -> String {
    format!(
        "<?php\nheader('Content-Type: text/html; charset=utf-8');\n?>\n<!doctype html>\n\
<meta name=\"viewport\" content=\"width=device-width\">\n<title>{0}</title>\n\
<h1>{0}</h1>\n<p>{PRODUCT_NAME} · PHP <?= PHP_MAJOR_VERSION . '.' . PHP_MINOR_VERSION ?></p>\n",
        domain.as_str()
    )
}

pub fn apply(os: Os, site: &SiteSpec) -> Result<Reply, ErrorCode> {
    site_ids(&site.domain)?;
    if site.tls && !paths(&site.domain).ssl.join("key.pem").exists() {
        return Err(ErrorCode::NotFound);
    }
    apply_configs(os, site).map(|()| Reply::Done)
}

pub fn remove(os: Os, domain: &Domain) -> Result<Reply, ErrorCode> {
    let user = user_name(domain);
    let p = paths(domain);
    if !p.root.exists() && id_of(&user).is_none() {
        return Err(ErrorCode::NotFound);
    }
    // Podman may be absent on a machine that never ran an app.
    let _ = apps::remove(domain);
    swap(&vhost_file(domain), None)?;
    swap(&pool_file(os, &user), None)?;
    let _ = reload(os, protocol::Service::Nginx);
    let _ = reload(os, protocol::Service::PhpFpm);
    if let Some((uid, gid)) = id_of(&user) {
        let _ = Run::new("/usr/bin/crontab", &["-r", "-u", &user]).output();
        // Stop anything still running as this user before removing it.
        let _ = Run::new("/usr/bin/pkill", &["-KILL", "-u", &uid.to_string()]).output();
        std::thread::sleep(Duration::from_millis(200));
        let _ = gid;
        Run::new("/usr/sbin/userdel", &[&user]).check()?;
    }
    if p.root.exists() {
        fs::remove_dir_all(&p.root).map_err(failed)?;
    }
    Ok(Reply::Done)
}

pub fn certificate(domain: &Domain, authority: Authority) -> Result<Reply, ErrorCode> {
    site_ids(domain)?;
    let p = paths(domain);
    let (cert, key) = (p.ssl.join("fullchain.pem"), p.ssl.join("key.pem"));
    let new_cert = p.ssl.join("fullchain.new");
    let new_key = p.ssl.join("key.new");
    let name = domain.as_str();
    match authority {
        Authority::SelfSigned => {
            let subject = format!("/CN={name}");
            let alt = format!("subjectAltName=DNS:{name}");
            Run::new(
                "/usr/bin/openssl",
                &[
                    "req",
                    "-x509",
                    "-newkey",
                    "rsa:2048",
                    "-nodes",
                    "-days",
                    "90",
                    "-subj",
                    &subject,
                    "-addext",
                    &alt,
                    "-keyout",
                    text(&new_key)?,
                    "-out",
                    text(&new_cert)?,
                ],
            )
            .check()?;
        }
        Authority::LetsEncrypt { accept_terms: true } => {
            make_dir(Path::new(ACME_DIR), 0, 0, 0o755)?;
            Run::new(
                "/usr/bin/certbot",
                &[
                    "certonly",
                    "--non-interactive",
                    "--agree-tos",
                    "--register-unsafely-without-email",
                    "--webroot",
                    "-w",
                    ACME_DIR,
                    "-d",
                    name,
                    "--cert-name",
                    name,
                ],
            )
            .timeout(Duration::from_secs(240))
            .check()?;
            let live = Path::new("/etc/letsencrypt/live").join(name);
            fs::copy(live.join("fullchain.pem"), &new_cert).map_err(failed)?;
            fs::copy(live.join("privkey.pem"), &new_key).map_err(failed)?;
        }
        Authority::LetsEncrypt {
            accept_terms: false,
        } => return Err(ErrorCode::Forbidden),
    }
    fs::set_permissions(&new_key, fs::Permissions::from_mode(0o600)).map_err(failed)?;
    fs::rename(&new_cert, &cert).map_err(failed)?;
    fs::rename(&new_key, &key).map_err(failed)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(failed)?
        .as_secs();
    // Both authorities issue 90-day certificates.
    Ok(Reply::Certificate {
        expires: now + 90 * 24 * 3600,
    })
}

pub fn cron_list(domain: &Domain) -> Result<Reply, ErrorCode> {
    site_ids(domain)?;
    let user = user_name(domain);
    // `crontab -l` fails when the user has no table yet.
    let output = Run::new("/usr/bin/crontab", &["-l", "-u", &user]).output()?;
    let jobs = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut parts = line.splitn(6, ' ');
            let schedule = parts.by_ref().take(5).collect::<Vec<_>>().join(" ");
            Some(CronJob {
                schedule: schedule.try_into().ok()?,
                command: parts.next()?.to_owned().try_into().ok()?,
            })
        })
        .collect();
    Ok(Reply::Cron { jobs })
}

pub fn cron_set(domain: &Domain, jobs: &[CronJob]) -> Result<Reply, ErrorCode> {
    site_ids(domain)?;
    if jobs.len() > protocol::MAX_CRON_JOBS {
        return Err(ErrorCode::TooLarge);
    }
    let user = user_name(domain);
    let table: String = jobs
        .iter()
        .map(|j| format!("{} {}\n", j.schedule.as_str(), j.command.as_str()))
        .collect();
    Run::new("/usr/bin/crontab", &["-u", &user, "-"])
        .stdin(table.into_bytes())
        .check()?;
    Ok(Reply::Done)
}

fn sql(statement: String) -> Result<(), ErrorCode> {
    Run::new("/usr/bin/mariadb", &["--batch"])
        .stdin(statement.into_bytes())
        .check()
        .map(drop)
}

/// The prefix keeps panel databases apart from system ones.
pub fn database_name(name: &DbName) -> String {
    format!("pl_{}", name.as_str())
}

pub fn create_database(name: &DbName, password: &Secret) -> Result<Reply, ErrorCode> {
    let db = database_name(name);
    sql(format!("CREATE DATABASE `{db}` CHARACTER SET utf8mb4;"))
        .map_err(|_| ErrorCode::AlreadyExists)?;
    let password = password.as_str();
    let users = sql(format!(
        "CREATE USER '{db}'@'localhost' IDENTIFIED BY '{password}';\n\
GRANT ALL PRIVILEGES ON `{db}`.* TO '{db}'@'localhost';"
    ));
    if users.is_err() {
        let _ = sql(format!("DROP DATABASE `{db}`;"));
    }
    users.map(|()| Reply::Done)
}

pub fn drop_database(name: &DbName) -> Result<Reply, ErrorCode> {
    let db = database_name(name);
    sql(format!(
        "DROP DATABASE IF EXISTS `{db}`;\nDROP USER IF EXISTS '{db}'@'localhost';"
    ))
    .map(|()| Reply::Done)
}

pub fn read_log(domain: &Domain, kind: LogKind) -> Result<Reply, ErrorCode> {
    site_ids(domain)?;
    let file = paths(domain).logs.join(match kind {
        LogKind::Access => "access.log",
        LogKind::Error => "error.log",
    });
    let size = fs::metadata(&file).map_or(0, |m| m.len());
    let mut bytes = Vec::new();
    if size > 0 {
        use std::io::{Read, Seek, SeekFrom};
        let mut handle = fs::File::open(file).map_err(failed)?;
        handle
            .seek(SeekFrom::Start(size.saturating_sub(LOG_TAIL)))
            .map_err(failed)?;
        handle
            .take(LOG_TAIL)
            .read_to_end(&mut bytes)
            .map_err(failed)?;
    }
    Ok(Reply::Log {
        text: String::from_utf8_lossy(&bytes).into_owned(),
    })
}

/// Clones as the site's user and copies the result into the public folder.
/// Root never touches the repository's files.
pub fn git_deploy(domain: &Domain, url: &GitUrl, branch: &Branch) -> Result<Reply, ErrorCode> {
    let (uid, gid) = site_ids(domain)?;
    let p = paths(domain);
    let work = p.private.join("deploy");
    let (work_text, public) = (text(&work)?, text(&p.public)?);
    let run = |program: &'static str, args: &[&str]| {
        Run::new(program, args)
            .user(uid, gid)
            .env("HOME", "/nonexistent")
            .env("GIT_ALLOW_PROTOCOL", "https")
            .env("GIT_TERMINAL_PROMPT", "0")
            .timeout(Duration::from_secs(180))
            .check()
    };
    run("/usr/bin/rm", &["-rf", "--", work_text])?;
    run(
        "/usr/bin/git",
        &[
            "clone",
            "--quiet",
            "--depth",
            "1",
            "--single-branch",
            "--branch",
            branch.as_str(),
            "--",
            url.as_str(),
            work_text,
        ],
    )?;
    let commit = run("/usr/bin/git", &["-C", work_text, "rev-parse", "HEAD"])?;
    let git_dir = format!("{work_text}/.git");
    run("/usr/bin/rm", &["-rf", "--", &git_dir])?;
    run("/usr/bin/find", &[public, "-mindepth", "1", "-delete"])?;
    let source = format!("{work_text}/.");
    run("/usr/bin/cp", &["-R", "--", &source, public])?;
    run("/usr/bin/rm", &["-rf", "--", work_text])?;
    Ok(Reply::Deployed {
        commit: String::from_utf8_lossy(&commit).trim().to_owned(),
    })
}

pub fn stats() -> Result<Reply, ErrorCode> {
    let load = fs::read_to_string("/proc/loadavg").map_err(failed)?;
    let load: f64 = load
        .split_whitespace()
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or(ErrorCode::CommandFailed)?;
    let cpus = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let memory = fs::read_to_string("/proc/meminfo").map_err(failed)?;
    let kb = |key: &str| -> u64 {
        memory
            .lines()
            .find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse().ok())
            .unwrap_or(0)
    };
    let total = kb("MemTotal:").max(1);
    let used = total.saturating_sub(kb("MemAvailable:"));
    let df = Run::new("/usr/bin/df", &["-P", "/"]).check()?;
    let disk = String::from_utf8_lossy(&df)
        .lines()
        .nth(1)
        .and_then(|l| {
            l.split_whitespace()
                .nth(4)?
                .trim_end_matches('%')
                .parse()
                .ok()
        })
        .unwrap_or(0);
    Ok(Reply::Stats(Stats {
        load_percent: (load * 100.0 / cpus as f64).min(100.0) as u64,
        memory_percent: used * 100 / total,
        disk_percent: disk,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn domain(s: &str) -> Domain {
        Domain::try_from(s.to_owned()).unwrap()
    }

    #[test]
    fn every_site_gets_its_own_user_and_pool() {
        let (a, b) = (domain("a.example.com"), domain("b.example.com"));
        assert_ne!(user_name(&a), user_name(&b));
        assert!(user_name(&a).len() <= 31);
        let pool = pool_config(Os::Ubuntu2404, &a);
        assert!(pool.contains(&format!("user = {}", user_name(&a))));
        assert!(pool.contains("open_basedir"));
        assert!(!pool.contains("b.example.com"));
    }

    #[test]
    fn suspended_sites_run_no_code_and_tls_is_opt_in() {
        let mut site = SiteSpec {
            domain: domain("a.example.com"),
            aliases: vec![domain("www.a.example.com")],
            enabled: true,
            tls: false,
            app: false,
        };
        let on = vhost_config(&site);
        assert!(on.contains("disable_symlinks") && on.contains("fastcgi_pass"));
        assert!(on.contains("acme-challenge/ { root /srv/panelyn/acme; }"));
        assert!(on.contains("server_name a.example.com www.a.example.com;"));
        assert!(!on.contains("443"));
        site.enabled = false;
        site.tls = true;
        let off = vhost_config(&site);
        assert!(off.contains("return 503") && !off.contains("fastcgi_pass"));
        assert!(off.contains("listen 443 ssl"));
        site.enabled = true;
        site.app = true;
        let app = vhost_config(&site);
        assert!(app.contains("proxy_pass http://127.0.0.1:") && !app.contains("fastcgi_pass"));
    }
}
