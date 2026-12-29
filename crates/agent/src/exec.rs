//! The only place external programs are started: fixed absolute path, separate
//! arguments, empty environment, no shell, and a time limit.

use std::{
    fs::File,
    io::{Read, Write},
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use protocol::ErrorCode;

const MAX_OUTPUT: u64 = 2 * 1024 * 1024;

pub struct Run<'a> {
    program: &'a str,
    args: Vec<&'a str>,
    stdin: Vec<u8>,
    user: Option<(u32, u32)>,
    env: Vec<(&'a str, &'a str)>,
    timeout: Duration,
    input: Option<File>,
    output: Option<File>,
    merge_stderr: bool,
}

pub struct Output {
    pub ok: bool,
    pub stdout: Vec<u8>,
}

impl<'a> Run<'a> {
    pub fn new(program: &'a str, args: &[&'a str]) -> Self {
        Self {
            program,
            args: args.to_vec(),
            stdin: Vec::new(),
            user: None,
            env: Vec::new(),
            timeout: Duration::from_secs(60),
            input: None,
            output: None,
            merge_stderr: false,
        }
    }

    pub fn stdin(mut self, bytes: Vec<u8>) -> Self {
        self.stdin = bytes;
        self
    }

    /// Runs as this user with no supplementary groups.
    pub fn user(mut self, uid: u32, gid: u32) -> Self {
        self.user = Some((uid, gid));
        self
    }

    pub fn env(mut self, key: &'a str, value: &'a str) -> Self {
        self.env.push((key, value));
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Streams a file in, however large, instead of bytes held in memory.
    pub fn input_file(mut self, file: File) -> Self {
        self.input = Some(file);
        self
    }

    /// Streams standard output into a file.
    pub fn output_file(mut self, file: File) -> Self {
        self.output = Some(file);
        self
    }

    /// Sends error output to the same file as normal output.
    pub fn with_errors(mut self) -> Self {
        self.merge_stderr = true;
        self
    }

    pub fn output(self) -> Result<Output, ErrorCode> {
        let mut command = Command::new(self.program);
        command
            .args(&self.args)
            .env_clear()
            .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
            .envs(self.env.iter().copied())
            .current_dir("/")
            .stderr(match &self.output {
                Some(file) if self.merge_stderr => {
                    Stdio::from(file.try_clone().map_err(|_| ErrorCode::CommandFailed)?)
                }
                _ => Stdio::null(),
            })
            .stdin(self.input.map_or_else(Stdio::piped, Stdio::from))
            .stdout(self.output.map_or_else(Stdio::piped, Stdio::from))
            // Own process group, so a time-out also stops grandchildren.
            .process_group(0);
        if let Some((uid, gid)) = self.user {
            command.uid(uid).gid(gid);
        }
        let mut child = command.spawn().map_err(|_| ErrorCode::CommandFailed)?;
        let input = self.stdin;
        let writer = child.stdin.take().map(|mut pipe| {
            thread::spawn(move || {
                let _ = pipe.write_all(&input);
            })
        });
        let reader = child.stdout.take().map(|pipe| {
            thread::spawn(move || {
                let mut bytes = Vec::new();
                let _ = pipe.take(MAX_OUTPUT).read_to_end(&mut bytes);
                bytes
            })
        });
        let deadline = Instant::now() + self.timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(15)),
                _ => break None,
            }
        };
        if status.is_none() {
            let group = format!("-{}", child.id());
            let _ = Command::new("/bin/kill")
                .args(["-KILL", "--", &group])
                .status();
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(writer) = writer {
            let _ = writer.join();
        }
        let stdout = reader.and_then(|r| r.join().ok()).unwrap_or_default();
        match status {
            Some(status) => Ok(Output {
                ok: status.success(),
                stdout,
            }),
            None => Err(ErrorCode::CommandFailed),
        }
    }

    /// Like `output`, but a non-zero exit status is an error.
    pub fn check(self) -> Result<Vec<u8>, ErrorCode> {
        let output = self.output()?;
        if output.ok {
            Ok(output.stdout)
        } else {
            Err(ErrorCode::CommandFailed)
        }
    }
}
