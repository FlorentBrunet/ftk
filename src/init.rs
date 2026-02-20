use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::{json, Value};

/// Hook script content, embedded at compile time.
const HOOK_SCRIPT: &str = include_str!("../hooks/ftk-rewrite.sh");

/// FTK.md template content, embedded at compile time.
const FTK_MD_TEMPLATE: &str = include_str!("../templates/FTK.md");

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

    let base_dir = if global {
        let home = dirs::home_dir().context("could not determine home directory")?;
        home.join(".claude")
    } else {
        std::env::current_dir()
            .context("could not determine current directory")?
            .join(".claude")
    };

    let hook_path = install_hook(&base_dir)?;
    let fresh_md = install_ftk_md(&base_dir)?;
    let modified = patch_settings(&base_dir, &hook_path)?;

    if modified {
        println!(
            "ftk: registered in {}",
            base_dir.join("settings.json").display()
        );
    } else {
        println!(
            "ftk: already registered in {}",
            base_dir.join("settings.json").display()
        );
    }

    println!("ftk: done! Flutter/Dart commands will now be compressed.");

    if fresh_md {
        println!("Tip: add @FTK.md to your CLAUDE.md to enable FTK instructions.");
    }

    Ok(())
}

/// Write the hook script to `<base_dir>/hooks/ftk-rewrite.sh` and make it executable.
/// Returns the absolute path to the installed script.
fn install_hook(base_dir: &Path) -> Result<PathBuf> {
    let hooks_dir = base_dir.join("hooks");
    fs::create_dir_all(&hooks_dir)
        .with_context(|| format!("could not create {}", hooks_dir.display()))?;

    let hook_path = hooks_dir.join("ftk-rewrite.sh");
    let verb = if hook_path.exists() {
        "updated"
    } else {
        "installed"
    };

    fs::write(&hook_path, HOOK_SCRIPT)
        .with_context(|| format!("could not write {}", hook_path.display()))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o755);
        fs::set_permissions(&hook_path, perms)
            .with_context(|| format!("could not chmod {}", hook_path.display()))?;
    }

    println!("ftk: {} hook → {}", verb, hook_path.display());

    // Return absolute path for settings.json
    hook_path.canonicalize().or_else(|_| Ok(hook_path.clone()))
}

/// Write `FTK.md` to `<base_dir>/FTK.md`.
/// Returns `true` if this is a fresh install (file did not exist before).
fn install_ftk_md(base_dir: &Path) -> Result<bool> {
    let md_path = base_dir.join("FTK.md");
    let fresh = !md_path.exists();
    let verb = if fresh { "installed" } else { "updated" };

    fs::write(&md_path, FTK_MD_TEMPLATE)
        .with_context(|| format!("could not write {}", md_path.display()))?;

    println!("ftk: {} FTK.md → {}", verb, md_path.display());
    Ok(fresh)
}

/// Patch `<base_dir>/settings.json` to register the FTK hook.
/// Returns `true` if settings.json was modified, `false` if FTK was already registered.
fn patch_settings(base_dir: &Path, hook_path: &Path) -> Result<bool> {
    let settings_path = base_dir.join("settings.json");

    let mut settings: Value = if settings_path.exists() {
        let content = fs::read_to_string(&settings_path)
            .with_context(|| format!("could not read {}", settings_path.display()))?;
        serde_json::from_str(&content)
            .with_context(|| format!("invalid JSON in {}", settings_path.display()))?
    } else {
        json!({})
    };

    // Snapshot before mutation for change detection
    let original = settings.clone();

    // Ensure hooks.PreToolUse exists as an array
    let hooks = settings
        .as_object_mut()
        .context("settings.json root must be an object")?
        .entry("hooks")
        .or_insert_with(|| json!({}));
    let pre_tool_use = hooks
        .as_object_mut()
        .context("hooks must be an object")?
        .entry("PreToolUse")
        .or_insert_with(|| json!([]));
    let arr = pre_tool_use
        .as_array_mut()
        .context("PreToolUse must be an array")?;

    // Remove any existing FTK entries (allows path updates on re-init)
    arr.retain(|entry| !is_ftk_entry(entry));

    // Add FTK entry with current path
    let hook_path_str = hook_path.to_string_lossy().to_string();
    arr.push(json!({
        "matcher": "Bash",
        "hooks": [{
            "type": "command",
            "command": hook_path_str
        }]
    }));

    // If result is identical to what was on disk, skip write
    if settings == original {
        return Ok(false);
    }

    // Atomic write: write to temp file then rename
    let tmp_path = settings_path.with_extension("json.tmp");
    let mut formatted =
        serde_json::to_string_pretty(&settings).context("could not serialize settings.json")?;
    formatted.push('\n');
    fs::write(&tmp_path, &formatted)
        .with_context(|| format!("could not write {}", tmp_path.display()))?;
    fs::rename(&tmp_path, &settings_path)
        .with_context(|| format!("could not rename to {}", settings_path.display()))?;

    Ok(true)
}

/// Check if a single PreToolUse entry is an FTK hook.
fn is_ftk_entry(entry: &Value) -> bool {
    entry
        .get("hooks")
        .and_then(|h| h.as_array())
        .map(|hooks| {
            hooks.iter().any(|hook| {
                hook.get("command")
                    .and_then(|c| c.as_str())
                    .is_some_and(|cmd| cmd.contains("ftk-rewrite"))
            })
        })
        .unwrap_or(false)
}

/// Check if FTK hook is already registered in settings.
fn is_ftk_hook_registered(settings: &Value) -> bool {
    settings
        .get("hooks")
        .and_then(|h| h.get("PreToolUse"))
        .and_then(|p| p.as_array())
        .map(|arr| arr.iter().any(is_ftk_entry))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_install_hook() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();

        let path = install_hook(base).unwrap();

        assert!(path.exists());
        let content = fs::read_to_string(&path).unwrap();
        assert_eq!(content, HOOK_SCRIPT);

        // Check executable permission
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            assert!(mode & 0o111 != 0, "hook should be executable");
        }
    }

    #[test]
    fn test_patch_settings_fresh() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();
        let hook_path = base.join("hooks/ftk-rewrite.sh");

        let modified = patch_settings(base, &hook_path).unwrap();

        assert!(modified);
        let content = fs::read_to_string(base.join("settings.json")).unwrap();
        let settings: Value = serde_json::from_str(&content).unwrap();
        assert!(is_ftk_hook_registered(&settings));
    }

    #[test]
    fn test_patch_settings_with_rtk() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();
        let hook_path = base.join("hooks/ftk-rewrite.sh");

        // Pre-populate with RTK entry
        let existing = json!({
            "hooks": {
                "PreToolUse": [{
                    "matcher": "Bash",
                    "hooks": [{ "type": "command", "command": "/path/to/rtk-rewrite.sh" }]
                }]
            }
        });
        fs::write(
            base.join("settings.json"),
            serde_json::to_string_pretty(&existing).unwrap(),
        )
        .unwrap();

        let modified = patch_settings(base, &hook_path).unwrap();

        assert!(modified);
        let content = fs::read_to_string(base.join("settings.json")).unwrap();
        let settings: Value = serde_json::from_str(&content).unwrap();
        let arr = settings["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(arr.len(), 2, "should have RTK + FTK entries");
        // RTK still present
        assert!(content.contains("rtk-rewrite"));
        // FTK added
        assert!(is_ftk_hook_registered(&settings));
    }

    #[test]
    fn test_patch_settings_idempotent() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();
        let hook_path = base.join("hooks/ftk-rewrite.sh");

        // First call
        let modified1 = patch_settings(base, &hook_path).unwrap();
        assert!(modified1);

        // Second call — should not modify
        let modified2 = patch_settings(base, &hook_path).unwrap();
        assert!(!modified2);

        // Still only one entry
        let content = fs::read_to_string(base.join("settings.json")).unwrap();
        let settings: Value = serde_json::from_str(&content).unwrap();
        let arr = settings["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(arr.len(), 1, "should not duplicate FTK entry");
    }

    #[test]
    fn test_patch_settings_no_hooks_key() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();
        let hook_path = base.join("hooks/ftk-rewrite.sh");

        // Pre-populate with settings that have no hooks key
        fs::write(base.join("settings.json"), r#"{ "env": { "FOO": "bar" } }"#).unwrap();

        let modified = patch_settings(base, &hook_path).unwrap();

        assert!(modified);
        let content = fs::read_to_string(base.join("settings.json")).unwrap();
        let settings: Value = serde_json::from_str(&content).unwrap();
        // Original content preserved
        assert_eq!(settings["env"]["FOO"], "bar");
        // FTK added
        assert!(is_ftk_hook_registered(&settings));
    }

    #[test]
    fn test_is_ftk_registered() {
        let with_ftk = json!({
            "hooks": {
                "PreToolUse": [{
                    "matcher": "Bash",
                    "hooks": [{ "type": "command", "command": "/path/ftk-rewrite.sh" }]
                }]
            }
        });
        assert!(is_ftk_hook_registered(&with_ftk));

        let without_ftk = json!({
            "hooks": {
                "PreToolUse": [{
                    "matcher": "Bash",
                    "hooks": [{ "type": "command", "command": "/path/rtk-rewrite.sh" }]
                }]
            }
        });
        assert!(!is_ftk_hook_registered(&without_ftk));

        let empty = json!({});
        assert!(!is_ftk_hook_registered(&empty));
    }

    #[test]
    fn test_patch_settings_malformed() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();
        let hook_path = base.join("hooks/ftk-rewrite.sh");

        fs::write(base.join("settings.json"), "not valid json {{{").unwrap();

        let result = patch_settings(base, &hook_path);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("invalid JSON"));
    }

    #[test]
    fn test_install_ftk_md_fresh() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();
        fs::create_dir_all(base).unwrap();

        let fresh = install_ftk_md(base).unwrap();

        assert!(fresh);
        let path = base.join("FTK.md");
        assert!(path.exists());
        let content = fs::read_to_string(&path).unwrap();
        assert_eq!(content, FTK_MD_TEMPLATE);
    }

    #[test]
    fn test_install_ftk_md_update() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();

        // First install
        let fresh1 = install_ftk_md(base).unwrap();
        assert!(fresh1);

        // Second install — update
        let fresh2 = install_ftk_md(base).unwrap();
        assert!(!fresh2);

        // Content still correct
        let content = fs::read_to_string(base.join("FTK.md")).unwrap();
        assert_eq!(content, FTK_MD_TEMPLATE);
    }

    #[test]
    fn test_install_ftk_md_content_not_empty() {
        assert!(!FTK_MD_TEMPLATE.is_empty());
        assert!(FTK_MD_TEMPLATE.contains("FTK"));
    }

    #[test]
    fn test_uninstall_placeholder() {
        // Just verify it doesn't error
        let args = vec!["--uninstall".to_string()];
        let result = run(&args);
        assert!(result.is_ok());
    }
}
