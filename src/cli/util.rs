use std::env;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ClipboardError {
    #[error("Command failed: {0}")]
    CommandFailed(String),
    #[error("No suitable clipboard mechanism found")]
    NoClipboardFound,
    #[error("IO error: {0}")]
    Io(#[from] io::Error),
}

pub fn copy_to_clipboard(text: &str) -> Result<(), ClipboardError> {
    // Try tmux first if running
    if env::var("TMUX").is_ok()
        || Command::new("tmux")
            .args(["list-buffers"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    {
        return execute_clipboard_command("tmux", &["load-buffer", "-w", "-"], text);
    }

    // Platform-specific clipboard commands
    let (cmd, args) = match env::consts::OS {
        "macos" => ("pbcopy", vec![]),
        "windows" => ("clip.exe", vec![]),
        "linux" => {
            if env::var("WSL_DISTRO_NAME").is_ok() {
                ("clip.exe", vec![])
            } else if Path::new("/usr/bin/wl-copy").exists() {
                ("wl-copy", vec![])
            } else if Path::new("/usr/bin/xsel").exists() {
                ("xsel", vec!["-b", "-i"])
            } else {
                ("xclip", vec!["-selection", "clipboard", "-in"])
            }
        }
        "android" => ("termux-clipboard-set", vec![]),
        _ => return Err(ClipboardError::NoClipboardFound),
    };

    // Check if command exists
    if !Path::new(&format!("/usr/bin/{}", cmd)).exists()
        && Command::new(cmd)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_err()
    {
        return Err(ClipboardError::NoClipboardFound);
    }

    execute_clipboard_command(cmd, &args, text)
}

fn execute_clipboard_command(cmd: &str, args: &[&str], text: &str) -> Result<(), ClipboardError> {
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|_| ClipboardError::CommandFailed(format!("Failed to spawn {}", cmd)))?;

    let stdin = child.stdin.as_mut().ok_or_else(|| {
        ClipboardError::CommandFailed(format!("Failed to open stdin for {}", cmd))
    })?;

    stdin
        .write_all(text.as_bytes())
        .map_err(|_| ClipboardError::CommandFailed(format!("Failed to write to {}", cmd)))?;

    let status = child
        .wait()
        .map_err(|_| ClipboardError::CommandFailed(format!("Failed to wait for {}", cmd)))?;

    if status.success() {
        Ok(())
    } else {
        Err(ClipboardError::CommandFailed(format!(
            "{} exited with status: {}",
            cmd, status
        )))
    }
}
