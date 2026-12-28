//! Interactive container exec session via Docker Exec APIs.
//!
//! Creates a real TTY exec session, streams output back through a bounded
//! channel, accepts stdin writes, supports terminal resizing, and reports exit
//! codes without blocking the UI thread.

use bollard::Docker;
use bollard::exec::{CreateExecOptions, ResizeExecOptions, StartExecOptions, StartExecResults};
use futures_util::StreamExt;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;

/// Candidate interactive shells tried in order when the user leaves shell empty.
pub fn default_shell_candidates() -> &'static [&'static str] {
    &["/bin/sh", "/bin/bash", "sh", "powershell.exe", "cmd.exe"]
}

/// Start an interactive exec session inside a running container.
pub async fn start_interactive_exec(
    client: &Docker,
    container_id: &str,
    preferred_shell: Option<&str>,
    cols: u16,
    rows: u16,
) -> Result<
    (
        String,
        String,
        mpsc::Sender<Vec<u8>>,
        tokio::sync::oneshot::Receiver<Option<i64>>,
        Box<
            dyn futures_util::Stream<
                    Item = Result<bollard::container::LogOutput, bollard::errors::Error>,
                > + Send
                + Unpin,
        >,
    ),
    String,
> {
    let candidates: Vec<&str> = match preferred_shell.map(str::trim).filter(|s| !s.is_empty()) {
        Some(shell) => vec![shell],
        None => default_shell_candidates().to_vec(),
    };

    let mut last_err = String::new();
    for shell in candidates {
        let create_opts = CreateExecOptions {
            attach_stdin: Some(true),
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            tty: Some(true),
            cmd: Some(vec![shell.to_string()]),
            ..Default::default()
        };

        let created = match client.create_exec(container_id, create_opts).await {
            Ok(c) => c,
            Err(e) => {
                last_err = e.to_string();
                continue;
            }
        };

        let start_opts = StartExecOptions {
            detach: false,
            tty: true,
            output_capacity: Some(16 * 1024),
        };

        match client.start_exec(&created.id, Some(start_opts)).await {
            Ok(StartExecResults::Attached { output, mut input }) => {
                let _ = client
                    .resize_exec(
                        &created.id,
                        ResizeExecOptions {
                            height: rows.max(10),
                            width: cols.max(20),
                        },
                    )
                    .await;

                let (stdin_tx, mut stdin_rx) = mpsc::channel::<Vec<u8>>(64);
                let (exit_tx, exit_rx) = tokio::sync::oneshot::channel();
                let exec_id_for_exit = created.id.clone();
                let client_for_exit = client.clone();

                tokio::spawn(async move {
                    while let Some(bytes) = stdin_rx.recv().await {
                        if input.write_all(&bytes).await.is_err() {
                            break;
                        }
                        if input.flush().await.is_err() {
                            break;
                        }
                    }
                    let _ = input.shutdown().await;
                    let code = client_for_exit
                        .inspect_exec(&exec_id_for_exit)
                        .await
                        .ok()
                        .and_then(|info| info.exit_code);
                    let _ = exit_tx.send(code);
                });

                return Ok((
                    created.id,
                    shell.to_string(),
                    stdin_tx,
                    exit_rx,
                    Box::new(output.fuse()),
                ));
            }
            Ok(StartExecResults::Detached) => {
                last_err = format!("Exec for '{shell}' started in detached mode unexpectedly.");
            }
            Err(e) => {
                last_err = e.to_string();
            }
        }
    }

    Err(format!(
        "No interactive shell could be started in container '{container_id}'. {last_err}"
    ))
}

/// Resize an active exec TTY session.
pub async fn resize_exec_session(
    client: &Docker,
    exec_id: &str,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    client
        .resize_exec(
            exec_id,
            ResizeExecOptions {
                height: rows.max(10),
                width: cols.max(20),
            },
        )
        .await
        .map_err(|e| e.to_string())
}

/// Strip common ANSI escape sequences so native egui text remains readable.
pub fn strip_ansi_codes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek() {
                Some('[') => {
                    chars.next();
                    // CSI sequence ends with byte in 0x40..=0x7E
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    // OSC sequence ends with BEL or ESC \
                    while let Some(c) = chars.next() {
                        if c == '\x07' {
                            break;
                        }
                        if c == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {
                    chars.next();
                }
            }
        } else if ch == '\r' {
            continue;
        } else {
            out.push(ch);
        }
    }
    out
}
