use anyhow::{Context, Result};
use std::process::{Command, Stdio};

pub struct CommandOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub exec_time_ms: u64,
}

/// Execute a command, capturing all output.
pub fn execute(args: &[String]) -> Result<CommandOutput> {
    let start = std::time::Instant::now();

    let output = Command::new(&args[0])
        .args(&args[1..])
        .env("_FTK_ACTIVE", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .with_context(|| format!("failed to execute: {}", args.join(" ")))?;

    let elapsed = start.elapsed().as_millis() as u64;

    Ok(CommandOutput {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        exit_code: output.status.code().unwrap_or(1),
        exec_time_ms: elapsed,
    })
}
