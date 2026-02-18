use anyhow::Result;

/// Handle the `ftk init` subcommand.
///
/// Installs the PreToolUse hook script and registers it in Claude Code settings.
pub fn run(args: &[String]) -> Result<()> {
    let global = args.iter().any(|a| a == "--global" || a == "-g");
    let uninstall = args.iter().any(|a| a == "--uninstall");

    if uninstall {
        // TODO: remove hook script and settings.json entry
        println!("ftk: uninstall not yet implemented");
        return Ok(());
    }

    if global {
        println!("ftk: global init not yet implemented");
        println!("  Will install hook to ~/.claude/hooks/ftk-rewrite.sh");
        println!("  Will patch ~/.claude/settings.json");
    } else {
        println!("ftk: project init not yet implemented");
        println!("  Will install hook to .claude/hooks/ftk-rewrite.sh");
        println!("  Will patch .claude/settings.json");
    }

    Ok(())
}
