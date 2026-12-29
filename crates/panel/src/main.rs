//! `panel serve` runs the web API. `panel create-admin NAME` reads a password
//! from standard input. The control plane must never run as root.

use std::{
    collections::HashMap,
    io::{self, BufRead},
    net::SocketAddr,
    path::PathBuf,
    process::ExitCode,
};

use panel::{api, crypto, scheduler, store::Store};

const MIN_PASSWORD: usize = 12;

/// True if any of the real, effective, saved or filesystem UIDs is 0.
/// Returns `None` when the status text cannot be understood.
fn runs_as_root(proc_status: &str) -> Option<bool> {
    let line = proc_status.lines().find_map(|l| l.strip_prefix("Uid:"))?;
    let uids: Vec<u32> = line
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    (uids.len() == 4).then(|| uids.contains(&0))
}

struct Options {
    values: HashMap<String, String>,
    insecure_cookie: bool,
    words: Vec<String>,
}

fn parse(mut args: impl Iterator<Item = String>) -> Option<Options> {
    let mut options = Options {
        values: HashMap::new(),
        insecure_cookie: false,
        words: Vec::new(),
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--insecure-cookie" => options.insecure_cookie = true,
            "--listen" | "--socket" | "--data" | "--web" => {
                options.values.insert(arg, args.next()?);
            }
            _ if arg.starts_with('-') => return None,
            _ => options.words.push(arg),
        }
    }
    Some(options)
}

fn valid_name(name: &str) -> bool {
    (3..=32).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_.".contains(&b))
}

async fn run(options: Options) -> Result<(), &'static str> {
    let path = |flag: &str, default: &str| {
        PathBuf::from(options.values.get(flag).map_or(default, String::as_str))
    };
    let data = path("--data", "/var/lib/panelyn");
    let store = Store::open(&data.join("panel.db")).map_err(|_| "panel.error.database")?;
    let words: Vec<&str> = options.words.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["create-admin", name] if valid_name(name) => {
            let mut password = String::new();
            io::stdin()
                .lock()
                .read_line(&mut password)
                .map_err(|_| "panel.error.internal")?;
            let password = password.trim_end_matches(['\r', '\n']);
            if password.chars().count() < MIN_PASSWORD {
                return Err("panel.error.weak_password");
            }
            let hash = crypto::hash_password(password).map_err(|_| "panel.error.internal")?;
            store
                .create_user(name, &hash)
                .map_err(|_| "panel.error.user_exists")?;
            println!("panel.status.admin_created");
            Ok(())
        }
        ["serve"] => {
            let vault =
                crypto::Vault::open(&data.join("secret.key")).map_err(|_| "panel.error.key")?;
            let listen: SocketAddr = options
                .values
                .get("--listen")
                .map_or("127.0.0.1:8088", String::as_str)
                .parse()
                .map_err(|_| "panel.error.usage")?;
            // Without a secure cookie the panel may only be reached locally.
            if options.insecure_cookie && !listen.ip().is_loopback() {
                return Err("panel.error.usage");
            }
            let state = api::AppState::new(
                store,
                vault,
                path("--socket", protocol::DEFAULT_SOCKET),
                !options.insecure_cookie,
            );
            let web = options.values.get("--web").map(PathBuf::from);
            let listener = tokio::net::TcpListener::bind(listen)
                .await
                .map_err(|_| "panel.error.listen")?;
            println!("panel.status.ready {listen}");
            tokio::spawn(scheduler::run(std::sync::Arc::clone(&state)));
            axum::serve(listener, api::router(state, web.as_deref()))
                .await
                .map_err(|_| "panel.error.internal")
        }
        _ => Err("panel.error.usage"),
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    // Fail closed: if the UID cannot be read, do not start.
    if runs_as_root(&status) != Some(false) {
        eprintln!("panel.error.running_as_root");
        return ExitCode::FAILURE;
    }
    let result = match parse(std::env::args().skip(1)) {
        Some(options) => run(options).await,
        None => Err("panel.error.usage"),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(key) => {
            eprintln!("{key}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_root_in_any_uid() {
        assert_eq!(runs_as_root("Uid:\t0\t0\t0\t0\n"), Some(true));
        assert_eq!(runs_as_root("Uid:\t1000\t0\t1000\t1000\n"), Some(true));
        assert_eq!(runs_as_root("Uid:\t1000\t1000\t1000\t1000\n"), Some(false));
        assert_eq!(runs_as_root("garbage"), None);
    }

    /// Every message key written in the panel's code exists in both languages.
    #[test]
    fn every_message_key_is_translated() {
        let sources = [
            include_str!("main.rs"),
            include_str!("api/mod.rs"),
            include_str!("api/auth.rs"),
            include_str!("api/sites.rs"),
            include_str!("api/databases.rs"),
            include_str!("api/apps.rs"),
            include_str!("api/backups.rs"),
            include_str!("api/hooks.rs"),
            include_str!("api/wordpress.rs"),
        ];
        let locales = [
            include_str!("../../../locales/en.json"),
            include_str!("../../../locales/hi.json"),
        ];
        let keys = sources.iter().flat_map(|source| {
            source.split('"').filter(|part| {
                (part.starts_with("panel.") || part.starts_with("agent.error."))
                    && !part.ends_with('.')
                    && !part.contains(' ')
                    && !part.ends_with(".rs")
                    && !part.ends_with(".db")
            })
        });
        for key in keys {
            for locale in locales {
                assert!(locale.contains(&format!("\"{key}\"")), "missing {key}");
            }
        }
    }
}
