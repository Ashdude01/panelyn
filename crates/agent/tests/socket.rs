//! End to end over a real Unix socket.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::{os::unix::fs::MetadataExt, path::PathBuf, sync::Arc};

use agent::{audit::Audit, os::Os, server};
use protocol::{Command, ErrorCode, PROTOCOL_VERSION, Reply, Response};
use tokio::{
    io::AsyncWriteExt,
    net::{UnixListener, UnixStream},
};

/// Starts an agent. `allow_me` decides whether this process is the panel.
fn start(name: &str, allow_me: bool) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("agent-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (socket, log) = (dir.join("agent.sock"), dir.join("audit.log"));
    let listener = UnixListener::bind(&socket).unwrap();
    let me = std::fs::metadata(&dir).unwrap().uid();
    let agent = server::Agent {
        panel_uid: if allow_me { me } else { me + 1 },
        os: Os::Ubuntu2404,
        audit: Audit::open(&log).unwrap(),
        helper: PathBuf::from("/nonexistent"),
        changes: tokio::sync::Mutex::new(()),
    };
    tokio::spawn(server::serve(listener, Arc::new(agent)));
    (socket, log)
}

#[tokio::test]
async fn panel_user_is_served_and_logged() {
    let (socket, log) = start("ok", true);
    let response = protocol::call(&socket, 7, Command::Ping).await.unwrap();
    assert_eq!(response.id, 7);
    assert_eq!(
        response.result,
        Ok(Reply::Pong {
            version: PROTOCOL_VERSION
        })
    );
    let log = std::fs::read_to_string(log).unwrap();
    assert!(log.contains(r#""outcome":"started""#) && log.contains(r#""outcome":"ok""#));
}

#[tokio::test]
async fn other_users_are_refused() {
    let (socket, log) = start("forbidden", false);
    let mut stream = UnixStream::connect(&socket).await.unwrap();
    let response: Response = protocol::read_message(&mut stream).await.unwrap();
    assert_eq!(response.result, Err(ErrorCode::Forbidden));
    assert!(std::fs::read_to_string(log).unwrap().contains("forbidden"));
}

#[tokio::test]
async fn hostile_input_does_not_stop_the_agent() {
    let (socket, _) = start("hostile", true);
    let mut huge = UnixStream::connect(&socket).await.unwrap();
    huge.write_all(&u32::MAX.to_be_bytes()).await.unwrap();
    let mut junk = UnixStream::connect(&socket).await.unwrap();
    junk.write_all(&[0, 0, 0, 3, b'x', b'y', b'z'])
        .await
        .unwrap();
    let response: Response = protocol::read_message(&mut junk).await.unwrap();
    assert_eq!(response.result, Err(ErrorCode::BadRequest));
    assert!(protocol::call(&socket, 1, Command::Ping).await.is_ok());
}
