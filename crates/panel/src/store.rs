//! SQLite storage. Schema changes are appended to `MIGRATIONS`, never edited.

use std::{
    path::Path,
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, OptionalExtension, Result, params};
use serde::Serialize;

const MIGRATIONS: &[&str] = &["
CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, password TEXT NOT NULL,
    totp BLOB NOT NULL DEFAULT x'', enrolled INTEGER NOT NULL DEFAULT 0, last_step INTEGER NOT NULL DEFAULT 0);
CREATE TABLE sessions (token TEXT PRIMARY KEY, user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    full INTEGER NOT NULL, expires INTEGER NOT NULL);
CREATE TABLE sites (domain TEXT PRIMARY KEY, aliases TEXT NOT NULL DEFAULT '', enabled INTEGER NOT NULL DEFAULT 1,
    tls INTEGER NOT NULL DEFAULT 0, cert_expires INTEGER NOT NULL DEFAULT 0,
    git_url TEXT NOT NULL DEFAULT '', git_branch TEXT NOT NULL DEFAULT '', git_commit TEXT NOT NULL DEFAULT '',
    created INTEGER NOT NULL);
CREATE TABLE databases (name TEXT PRIMARY KEY, created INTEGER NOT NULL);
CREATE TABLE audit (id INTEGER PRIMARY KEY, time INTEGER NOT NULL, user TEXT NOT NULL, action TEXT NOT NULL,
    target TEXT NOT NULL, outcome TEXT NOT NULL);
", "
ALTER TABLE sites ADD COLUMN app_image TEXT NOT NULL DEFAULT '';
ALTER TABLE sites ADD COLUMN app_port INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sites ADD COLUMN backup_daily INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sites ADD COLUMN last_backup INTEGER NOT NULL DEFAULT 0;
ALTER TABLE databases ADD COLUMN backup_daily INTEGER NOT NULL DEFAULT 0;
ALTER TABLE databases ADD COLUMN last_backup INTEGER NOT NULL DEFAULT 0;
", "
ALTER TABLE sites ADD COLUMN app_data TEXT NOT NULL DEFAULT '';
ALTER TABLE sites ADD COLUMN hook_secret BLOB NOT NULL DEFAULT x'';
"];

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[derive(Debug, Clone)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub password: String,
    pub totp: Vec<u8>,
    pub enrolled: bool,
    pub last_step: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Site {
    pub domain: String,
    pub aliases: Vec<String>,
    pub enabled: bool,
    pub tls: bool,
    pub cert_expires: u64,
    pub git_url: String,
    pub git_branch: String,
    pub git_commit: String,
    pub created: u64,
    /// Empty unless a container serves the site.
    pub app_image: String,
    pub app_port: u16,
    pub backup_daily: bool,
    pub last_backup: u64,
    /// Folder inside the container that survives a redeploy.
    pub app_data: String,
    /// True when a push to the repository deploys by itself.
    pub hook: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Database {
    pub name: String,
    pub created: u64,
    pub backup_daily: bool,
    pub last_backup: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub time: u64,
    pub user: String,
    pub action: String,
    pub target: String,
    pub outcome: String,
}

impl Site {
    /// A site as it is right after being created.
    pub fn new(domain: &str, created: u64) -> Self {
        Self {
            domain: domain.to_owned(),
            aliases: Vec::new(),
            enabled: true,
            tls: false,
            cert_expires: 0,
            git_url: String::new(),
            git_branch: String::new(),
            git_commit: String::new(),
            created,
            app_image: String::new(),
            app_port: 0,
            backup_daily: false,
            last_backup: 0,
            app_data: String::new(),
            hook: false,
        }
    }
}

pub struct Store(Mutex<Connection>);

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut db: Connection) -> Result<Self> {
        db.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        let version: usize = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        for (index, migration) in MIGRATIONS.iter().enumerate().skip(version) {
            let tx = db.transaction()?;
            tx.execute_batch(migration)?;
            tx.pragma_update(None, "user_version", index + 1)?;
            tx.commit()?;
        }
        Ok(Self(Mutex::new(db)))
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding the lock cannot leave SQLite half written.
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn create_user(&self, name: &str, password_hash: &str) -> Result<()> {
        self.db().execute(
            "INSERT INTO users (name, password) VALUES (?1, ?2)",
            params![name, password_hash],
        )?;
        Ok(())
    }

    fn user_where(&self, clause: &str, value: &dyn rusqlite::ToSql) -> Result<Option<User>> {
        self.db()
            .query_row(
                &format!("SELECT id, name, password, totp, enrolled, last_step FROM users WHERE {clause} = ?1"),
                [value],
                |r| {
                    Ok(User {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        password: r.get(2)?,
                        totp: r.get(3)?,
                        enrolled: r.get(4)?,
                        last_step: r.get(5)?,
                    })
                },
            )
            .optional()
    }

    pub fn user(&self, name: &str) -> Result<Option<User>> {
        self.user_where("name", &name)
    }

    pub fn set_totp(&self, user: i64, sealed: &[u8]) -> Result<()> {
        self.db().execute(
            "UPDATE users SET totp = ?2 WHERE id = ?1 AND enrolled = 0",
            params![user, sealed],
        )?;
        Ok(())
    }

    /// Records a used code. False if that time step was already used.
    pub fn use_step(&self, user: i64, step: u64) -> Result<bool> {
        Ok(self.db().execute(
            "UPDATE users SET last_step = ?2, enrolled = 1 WHERE id = ?1 AND last_step < ?2",
            params![user, step],
        )? == 1)
    }

    pub fn add_session(&self, token: &str, user: i64, full: bool, lifetime: u64) -> Result<()> {
        let db = self.db();
        db.execute("DELETE FROM sessions WHERE expires <= ?1", [now()])?;
        db.execute(
            "INSERT INTO sessions (token, user, full, expires) VALUES (?1, ?2, ?3, ?4)",
            params![token, user, full, now() + lifetime],
        )?;
        Ok(())
    }

    /// The user behind a live session, and whether 2FA has been passed.
    pub fn session(&self, token: &str) -> Result<Option<(User, bool)>> {
        let found: Option<(i64, bool)> = self
            .db()
            .query_row(
                "SELECT user, full FROM sessions WHERE token = ?1 AND expires > ?2",
                params![token, now()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match found {
            Some((id, full)) => Ok(self.user_where("id", &id)?.map(|user| (user, full))),
            None => Ok(None),
        }
    }

    pub fn end_session(&self, token: &str) -> Result<()> {
        self.db()
            .execute("DELETE FROM sessions WHERE token = ?1", [token])?;
        Ok(())
    }

    fn read_site(r: &rusqlite::Row<'_>) -> Result<Site> {
        let aliases: String = r.get(1)?;
        Ok(Site {
            domain: r.get(0)?,
            aliases: aliases.split_whitespace().map(str::to_owned).collect(),
            enabled: r.get(2)?,
            tls: r.get(3)?,
            cert_expires: r.get(4)?,
            git_url: r.get(5)?,
            git_branch: r.get(6)?,
            git_commit: r.get(7)?,
            created: r.get(8)?,
            app_image: r.get(9)?,
            app_port: r.get(10)?,
            backup_daily: r.get(11)?,
            last_backup: r.get(12)?,
            app_data: r.get(13)?,
            hook: r.get(14)?,
        })
    }

    pub fn sites(&self) -> Result<Vec<Site>> {
        let db = self.db();
        let mut query = db.prepare("SELECT domain, aliases, enabled, tls, cert_expires, git_url, git_branch, git_commit, created, app_image, app_port, backup_daily, last_backup, app_data, length(hook_secret) > 0 FROM sites ORDER BY domain")?;
        query.query_map([], Self::read_site)?.collect()
    }

    pub fn site(&self, domain: &str) -> Result<Option<Site>> {
        Ok(self.sites()?.into_iter().find(|s| s.domain == domain))
    }

    /// True if the name is already a site or an alias of one.
    pub fn name_taken(&self, name: &str) -> Result<bool> {
        Ok(self
            .sites()?
            .iter()
            .any(|s| s.domain == name || s.aliases.iter().any(|a| a == name)))
    }

    pub fn save_site(&self, site: &Site) -> Result<()> {
        self.db().execute(
            "INSERT INTO sites (domain, aliases, enabled, tls, cert_expires, git_url, git_branch, git_commit,
             created, app_image, app_port, backup_daily, last_backup, app_data)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(domain) DO UPDATE SET aliases = ?2, enabled = ?3, tls = ?4, cert_expires = ?5,
             git_url = ?6, git_branch = ?7, git_commit = ?8, app_image = ?10, app_port = ?11,
             backup_daily = ?12, last_backup = ?13, app_data = ?14",
            params![
                site.domain,
                site.aliases.join(" "),
                site.enabled,
                site.tls,
                site.cert_expires,
                site.git_url,
                site.git_branch,
                site.git_commit,
                site.created,
                site.app_image,
                site.app_port,
                site.backup_daily,
                site.last_backup,
                site.app_data
            ],
        )?;
        Ok(())
    }

    /// The sealed webhook secret. Empty means no webhook.
    pub fn hook_secret(&self, domain: &str) -> Result<Vec<u8>> {
        Ok(self
            .db()
            .query_row(
                "SELECT hook_secret FROM sites WHERE domain = ?1",
                [domain],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_default())
    }

    pub fn set_hook_secret(&self, domain: &str, sealed: &[u8]) -> Result<()> {
        self.db().execute(
            "UPDATE sites SET hook_secret = ?2 WHERE domain = ?1",
            params![domain, sealed],
        )?;
        Ok(())
    }

    pub fn delete_site(&self, domain: &str) -> Result<()> {
        self.db()
            .execute("DELETE FROM sites WHERE domain = ?1", [domain])?;
        Ok(())
    }

    pub fn databases(&self) -> Result<Vec<Database>> {
        let db = self.db();
        let mut query = db.prepare(
            "SELECT name, created, backup_daily, last_backup FROM databases ORDER BY name",
        )?;
        query
            .query_map([], |r| {
                Ok(Database {
                    name: r.get(0)?,
                    created: r.get(1)?,
                    backup_daily: r.get(2)?,
                    last_backup: r.get(3)?,
                })
            })?
            .collect()
    }

    pub fn add_database(&self, name: &str) -> Result<()> {
        self.db().execute(
            "INSERT INTO databases (name, created) VALUES (?1, ?2)",
            params![name, now()],
        )?;
        Ok(())
    }

    pub fn set_database_backup(&self, name: &str, daily: bool, last: u64) -> Result<()> {
        self.db().execute(
            "UPDATE databases SET backup_daily = ?2, last_backup = ?3 WHERE name = ?1",
            params![name, daily, last],
        )?;
        Ok(())
    }

    pub fn delete_database(&self, name: &str) -> Result<()> {
        self.db()
            .execute("DELETE FROM databases WHERE name = ?1", [name])?;
        Ok(())
    }

    pub fn audit(&self, user: &str, action: &str, target: &str, outcome: &str) -> Result<()> {
        self.db().execute(
            "INSERT INTO audit (time, user, action, target, outcome) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![now(), user, action, target, outcome],
        )?;
        Ok(())
    }

    pub fn events(&self, limit: u32) -> Result<Vec<Event>> {
        let db = self.db();
        let mut query = db.prepare(
            "SELECT time, user, action, target, outcome FROM audit ORDER BY id DESC LIMIT ?1",
        )?;
        query
            .query_map([limit], |r| {
                Ok(Event {
                    time: r.get(0)?,
                    user: r.get(1)?,
                    action: r.get(2)?,
                    target: r.get(3)?,
                    outcome: r.get(4)?,
                })
            })?
            .collect()
    }
}
