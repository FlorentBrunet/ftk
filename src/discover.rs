use anyhow::Result;

/// Handle the `ftk discover` subcommand.
///
/// Scans Claude Code session transcripts for flutter/dart commands
/// that were not intercepted by FTK, estimating missed savings.
pub fn run(_args: &[String]) -> Result<()> {
    // TODO: scan ~/.claude/projects/*/transcript.jsonl for flutter/dart commands
    println!("ftk discover: not yet implemented");
    println!("  Will scan Claude Code session history for missed optimization opportunities.");
    Ok(())
}
