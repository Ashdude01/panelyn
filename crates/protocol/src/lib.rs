//! Types and framing shared by the panel and the root agent.
//!
//! One connection carries one request and one response. Each message is a
//! 4-byte big-endian length followed by that many bytes of JSON.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::panic))]

mod types;
pub use types::{
    Branch, CronCommand, DbName, Domain, EnvName, EnvValue, GitUrl, ImageRef, MountPath, RelPath,
    Schedule, Secret,
};

use std::{io, path::Path, time::Duration};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::UnixStream,
};

/// The only place the product name is written in code.
pub const PRODUCT_NAME: &str = "Panelyn";
pub const DEFAULT_SOCKET: &str = "/run/panelyn/agent.sock";

/// Version of the panel <-> agent protocol. Bump on any incompatible change.
pub const PROTOCOL_VERSION: u16 = 1;
/// Larger messages are rejected before any memory is allocated for them.
pub const MAX_FRAME: usize = 2 * 1024 * 1024;
/// Largest file the file manager reads or writes.
pub const MAX_FILE: usize = 256 * 1024;
pub const MAX_CRON_JOBS: usize = 50;
const CALL_TIMEOUT: Duration = Duration::from_secs(300);

/// The agent serves the current protocol version and the one before it.
pub fn is_supported(version: u16) -> bool {
    version != 0 && version <= PROTOCOL_VERSION && version >= PROTOCOL_VERSION.saturating_sub(1)
}

/// Services the agent knows about. Unit names come from the OS adapter,
/// never from the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    Nginx,
    PhpFpm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Authority {
    SelfSigned,
    /// The operator must have accepted the certificate authority's terms.
    LetsEncrypt {
        accept_terms: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogKind {
    Access,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CronJob {
    pub schedule: Schedule,
    pub command: CronCommand,
}

/// What a backup is taken of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BackupTarget {
    Site { domain: Domain },
    Database { name: DbName },
}

impl BackupTarget {
    pub fn name(&self) -> &str {
        match self {
            Self::Site { domain } => domain.as_str(),
            Self::Database { name } => name.as_str(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backup {
    /// Unix time the backup was taken.
    pub id: u64,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvVar {
    pub name: EnvName,
    pub value: EnvValue,
}

/// Everything the agent needs to write a site's web server configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteSpec {
    pub domain: Domain,
    pub aliases: Vec<Domain>,
    pub enabled: bool,
    pub tls: bool,
    /// The site is served by a container instead of its PHP files.
    pub app: bool,
}

/// The complete list of things the root agent can be asked to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "name",
    content = "args",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Command {
    Ping,
    ServiceStatus {
        service: Service,
    },
    ServerStats,
    CreateSite {
        domain: Domain,
    },
    ApplySite {
        site: SiteSpec,
    },
    DeleteSite {
        domain: Domain,
    },
    IssueCertificate {
        domain: Domain,
        authority: Authority,
    },
    FileList {
        domain: Domain,
        path: RelPath,
    },
    FileRead {
        domain: Domain,
        path: RelPath,
    },
    FileWrite {
        domain: Domain,
        path: RelPath,
        content: String,
    },
    FileMakeDir {
        domain: Domain,
        path: RelPath,
    },
    FileDelete {
        domain: Domain,
        path: RelPath,
    },
    CronList {
        domain: Domain,
    },
    CronSet {
        domain: Domain,
        jobs: Vec<CronJob>,
    },
    CreateDatabase {
        name: DbName,
        password: Secret,
    },
    DropDatabase {
        name: DbName,
    },
    ReadLog {
        domain: Domain,
        kind: LogKind,
    },
    GitDeploy {
        domain: Domain,
        url: GitUrl,
        branch: Branch,
    },
    BackupCreate {
        target: BackupTarget,
    },
    BackupList {
        target: BackupTarget,
    },
    BackupRestore {
        target: BackupTarget,
        id: u64,
    },
    BackupDelete {
        target: BackupTarget,
        id: u64,
    },
    AppDeploy {
        domain: Domain,
        image: ImageRef,
        port: u16,
        env: Vec<EnvVar>,
        data: Option<MountPath>,
    },
    InstallWordpress {
        domain: Domain,
        database: DbName,
        password: Secret,
    },
    /// One piece of a backup, so that large files fit through the socket.
    BackupRead {
        target: BackupTarget,
        id: u64,
        offset: u64,
    },
    AppRemove {
        domain: Domain,
    },
    AppStatus {
        domain: Domain,
    },
    AppLogs {
        domain: Domain,
    },
}

impl Command {
    /// Stable name used in the audit log. Never includes arguments.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Ping => "ping",
            Self::ServiceStatus { .. } => "service_status",
            Self::ServerStats => "server_stats",
            Self::CreateSite { .. } => "create_site",
            Self::ApplySite { .. } => "apply_site",
            Self::DeleteSite { .. } => "delete_site",
            Self::IssueCertificate { .. } => "issue_certificate",
            Self::FileList { .. } => "file_list",
            Self::FileRead { .. } => "file_read",
            Self::FileWrite { .. } => "file_write",
            Self::FileMakeDir { .. } => "file_make_dir",
            Self::FileDelete { .. } => "file_delete",
            Self::CronList { .. } => "cron_list",
            Self::CronSet { .. } => "cron_set",
            Self::CreateDatabase { .. } => "create_database",
            Self::DropDatabase { .. } => "drop_database",
            Self::ReadLog { .. } => "read_log",
            Self::GitDeploy { .. } => "git_deploy",
            Self::BackupCreate { .. } => "backup_create",
            Self::BackupList { .. } => "backup_list",
            Self::BackupRestore { .. } => "backup_restore",
            Self::BackupDelete { .. } => "backup_delete",
            Self::AppDeploy { .. } => "app_deploy",
            Self::InstallWordpress { .. } => "install_wordpress",
            Self::BackupRead { .. } => "backup_read",
            Self::AppRemove { .. } => "app_remove",
            Self::AppStatus { .. } => "app_status",
            Self::AppLogs { .. } => "app_logs",
        }
    }

    /// The site or database the command touches, for the audit log.
    pub fn target(&self) -> &str {
        match self {
            Self::Ping | Self::ServiceStatus { .. } | Self::ServerStats => "-",
            Self::ApplySite { site } => site.domain.as_str(),
            Self::CreateDatabase { name, .. } | Self::DropDatabase { name } => name.as_str(),
            Self::BackupCreate { target }
            | Self::BackupList { target }
            | Self::BackupRestore { target, .. }
            | Self::BackupDelete { target, .. }
            | Self::BackupRead { target, .. } => target.name(),
            Self::CreateSite { domain }
            | Self::AppDeploy { domain, .. }
            | Self::InstallWordpress { domain, .. }
            | Self::AppRemove { domain }
            | Self::AppStatus { domain }
            | Self::AppLogs { domain }
            | Self::DeleteSite { domain }
            | Self::IssueCertificate { domain, .. }
            | Self::FileList { domain, .. }
            | Self::FileRead { domain, .. }
            | Self::FileWrite { domain, .. }
            | Self::FileMakeDir { domain, .. }
            | Self::FileDelete { domain, .. }
            | Self::CronList { domain }
            | Self::CronSet { domain, .. }
            | Self::ReadLog { domain, .. }
            | Self::GitDeploy { domain, .. } => domain.as_str(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub version: u16,
    pub id: u64,
    pub command: Command,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub dir: bool,
    pub size: u64,
    pub modified: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    /// One-minute load average times 100.
    pub load_percent: u64,
    pub memory_percent: u64,
    pub disk_percent: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Pong {
        version: u16,
    },
    Service {
        active: bool,
    },
    Stats(Stats),
    Done,
    Certificate {
        expires: u64,
    },
    Files {
        entries: Vec<FileEntry>,
    },
    File {
        content: String,
    },
    Cron {
        jobs: Vec<CronJob>,
    },
    Log {
        text: String,
    },
    Deployed {
        commit: String,
    },
    Backups {
        items: Vec<Backup>,
    },
    App {
        running: bool,
        image: String,
    },
    /// `data` is hexadecimal; `total` is the size of the whole file.
    Chunk {
        data: String,
        total: u64,
    },
}

/// Errors travel as codes; the UI translates them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadRequest,
    UnsupportedVersion,
    Forbidden,
    CommandFailed,
    AuditUnavailable,
    AlreadyExists,
    NotFound,
    TooLarge,
    NotText,
}

impl ErrorCode {
    pub const ALL: [Self; 9] = [
        Self::BadRequest,
        Self::UnsupportedVersion,
        Self::Forbidden,
        Self::CommandFailed,
        Self::AuditUnavailable,
        Self::AlreadyExists,
        Self::NotFound,
        Self::TooLarge,
        Self::NotText,
    ];

    pub fn message_key(self) -> &'static str {
        match self {
            Self::BadRequest => "agent.error.bad_request",
            Self::UnsupportedVersion => "agent.error.unsupported_version",
            Self::Forbidden => "agent.error.forbidden",
            Self::CommandFailed => "agent.error.command_failed",
            Self::AuditUnavailable => "agent.error.audit_unavailable",
            Self::AlreadyExists => "agent.error.already_exists",
            Self::NotFound => "agent.error.not_found",
            Self::TooLarge => "agent.error.too_large",
            Self::NotText => "agent.error.not_text",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Response {
    pub id: u64,
    pub result: Result<Reply, ErrorCode>,
}

/// Decodes a request. The version is checked first so that a newer panel gets
/// `UnsupportedVersion` rather than `BadRequest`.
pub fn decode_request(bytes: &[u8]) -> Result<Request, ErrorCode> {
    #[derive(Deserialize)]
    struct Header {
        version: u16,
    }
    let header: Header = serde_json::from_slice(bytes).map_err(|_| ErrorCode::BadRequest)?;
    if !is_supported(header.version) {
        return Err(ErrorCode::UnsupportedVersion);
    }
    serde_json::from_slice(bytes).map_err(|_| ErrorCode::BadRequest)
}

pub async fn read_frame(reader: &mut (impl AsyncRead + Unpin)) -> io::Result<Vec<u8>> {
    let len = reader.read_u32().await? as usize;
    if len == 0 || len > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame size"));
    }
    let mut buf = vec![0; len];
    reader.read_exact(&mut buf).await?;
    Ok(buf)
}

pub async fn write_message(
    writer: &mut (impl AsyncWrite + Unpin),
    message: &impl Serialize,
) -> io::Result<()> {
    let body = serde_json::to_vec(message)?;
    let len = u32::try_from(body.len())
        .ok()
        .filter(|_| body.len() <= MAX_FRAME)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "frame size"))?;
    writer.write_u32(len).await?;
    writer.write_all(&body).await?;
    writer.flush().await
}

pub async fn read_message<T: DeserializeOwned>(
    reader: &mut (impl AsyncRead + Unpin),
) -> io::Result<T> {
    Ok(serde_json::from_slice(&read_frame(reader).await?)?)
}

/// Sends one command to the agent and waits for its answer.
pub async fn call(socket: &Path, id: u64, command: Command) -> io::Result<Response> {
    let exchange = async {
        let mut stream = UnixStream::connect(socket).await?;
        let request = Request {
            version: PROTOCOL_VERSION,
            id,
            command,
        };
        write_message(&mut stream, &request).await?;
        read_message(&mut stream).await
    };
    tokio::time::timeout(CALL_TIMEOUT, exchange)
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_versions() {
        assert!(is_supported(PROTOCOL_VERSION));
        assert!(!is_supported(0));
        assert!(!is_supported(PROTOCOL_VERSION + 1));
        let newer = br#"{"version":9,"id":1,"command":{"name":"new_thing"}}"#;
        assert_eq!(decode_request(newer), Err(ErrorCode::UnsupportedVersion));
    }

    #[test]
    fn rejects_anything_outside_the_command_list() {
        for bad in [
            r#"{"version":1,"id":1,"command":{"name":"shell","args":{"line":"id"}}}"#,
            r#"{"version":1,"id":1,"command":{"name":"service_status","args":{"service":"sshd"}}}"#,
            r#"{"version":1,"id":1,"command":{"name":"service_status","args":{"service":"nginx; id"}}}"#,
            r#"{"version":1,"id":1,"command":{"name":"ping"},"extra":true}"#,
            r#"{"version":1,"id":1}"#,
        ] {
            assert_eq!(
                decode_request(bad.as_bytes()),
                Err(ErrorCode::BadRequest),
                "{bad}"
            );
        }
    }

    /// Cheap deterministic fuzzing: decoding arbitrary bytes must never panic.
    #[test]
    fn decoding_noise_never_panics() {
        let valid = br#"{"version":1,"id":1,"command":{"name":"ping"}}"#;
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        for _ in 0..50_000 {
            let mut bytes = valid.to_vec();
            for _ in 0..4 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                let at = (state as usize) % bytes.len();
                bytes[at] = (state >> 32) as u8;
            }
            let _ = decode_request(&bytes);
        }
    }

    #[tokio::test]
    async fn oversized_frames_are_refused() {
        let huge = u32::MAX.to_be_bytes();
        let error = read_frame(&mut huge.as_slice()).await.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn every_error_code_is_translated() {
        for locale in [
            include_str!("../../../locales/en.json"),
            include_str!("../../../locales/hi.json"),
        ] {
            let messages: std::collections::HashMap<String, String> =
                serde_json::from_str(locale).unwrap();
            for code in ErrorCode::ALL {
                assert!(messages.contains_key(code.message_key()), "{code:?}");
            }
        }
    }
}
