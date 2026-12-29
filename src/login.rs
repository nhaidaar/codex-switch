use rune::TrayEvent;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
pub enum Login {
    SignedIn,
    Cancelled,
    Quit,
}

fn stop(child: &mut Child) -> std::io::Result<()> {
    // codex-auth waits for a separate codex login process that owns the browser callback.
    #[cfg(unix)]
    // SAFETY: process_group(0) made this unreaped child the leader of its own group.
    let stopped = unsafe { libc::killpg(child.id() as libc::pid_t, libc::SIGKILL) == 0 };
    #[cfg(windows)]
    let stopped = {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        super::command(
            &std::path::Path::new(&root)
                .join("System32")
                .join("taskkill.exe"),
        )
        .args(["/PID", &child.id().to_string(), "/T", "/F"])
        .output()
        .is_ok_and(|o| o.status.success())
    };
    if !stopped {
        child.kill()?;
    }
    child.wait()?;
    if !stopped {
        return Err(std::io::Error::other(
            "could not stop the login process tree",
        ));
    }
    Ok(())
}

pub fn run_login(
    command: &mut Command,
    events: &Receiver<TrayEvent>,
    timeout: Duration,
) -> Result<Login, &'static str> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .arg("login")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Couldn’t start codex-auth")?;
    let started = Instant::now();
    let outcome = loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(Login::SignedIn),
            Ok(Some(_)) => {
                return Err("Sign-in failed. Check that the Codex CLI is installed and try again.");
            }
            Err(_) => break Err("Couldn’t confirm sign-in."),
            Ok(None) => {}
        }
        let remaining = timeout.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            break Err("Sign-in timed out. Try Add Account again.");
        }
        match events.recv_timeout(remaining.min(Duration::from_millis(100))) {
            Ok(TrayEvent::Menu(id)) if id == "cancel" => break Ok(Login::Cancelled),
            Ok(TrayEvent::Menu(id)) if id == "quit-login" => break Ok(Login::Quit),
            Err(RecvTimeoutError::Disconnected) => break Ok(Login::Quit),
            _ => {}
        }
    };
    stop(&mut child).map_err(|_| "Couldn’t stop sign-in. Check the Codex CLI.")?;
    outcome
}
