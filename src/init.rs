use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::{json, Value};

/// Shim script for flutter, embedded at compile time.
const FLUTTER_SHIM: &str = include_str!("../shims/flutter");

/// Shim script for dart, embedded at compile time.
const DART_SHIM: &str = include_str!("../shims/dart");

/// FTK.md template content, embedded at compile time.
const FTK_MD_TEMPLATE: &str = include_str!("../templates/FTK.md");

/// Permission entries that FTK manages in settings.json.
const FTK_PERMISSIONS: &[&str] = &["Bash(flutter *)", "Bash(dart *)"];

/// Handle the `ftk init` subcommand.
///
/// Installs PATH shims and registers permissions in Claude Code settings.
pub fn run(args: &[String]) -> Result<()> {
    let global = args.iter().any(|a| a == "--global" || a == "-g");
    let uninstall = args.iter().any(|a| a == "--uninstall");

    if uninstall {
        return run_uninstall(global);
    }

    let base_dir = if global {
        let home = dirs::home_dir().context("could not determine home directory")?;
        home.join(".claude")
    } else {
        std::env::current_dir()
            .context("could not determine current directory")?
            .join(".claude")
    };

    // Install shims (always in ~/.ftk/shims/ — PATH mechanism is inherently global)
    let shims_dir = install_shims()?;
    let fresh_md = install_ftk_md(&base_dir)?;
    let modified = patch_settings(&base_dir)?;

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
    println!();
    println!("Add this to your shell profile (~/.zshrc, ~/.bashrc, etc.):");
    println!();
    println!("  export PATH=\"$HOME/.ftk/shims:$PATH\"");
    println!();
    println!("Then restart your shell or run: source ~/.zshrc");

    // PATH verification
    if let Ok(path) = std::env::var("PATH") {
        if !path.split(':').any(|p| p.ends_with(".ftk/shims")) {
            println!();
            println!("Warning: ~/.ftk/shims is not yet in your PATH.");
        }
    }

    if fresh_md {
        println!();
        println!("Tip: add @FTK.md to your CLAUDE.md to enable FTK instructions.");
    }

    let _ = shims_dir; // used above for install_shims side effect

    Ok(())
}

/// Remove FTK shims, permissions, env, and old hook entries.
fn run_uninstall(global: bool) -> Result<()> {
    let base_dir = if global {
        let home = dirs::home_dir().context("could not determine home directory")?;
        home.join(".claude")
    } else {
        std::env::current_dir()
            .context("could not determine current directory")?
            .join(".claude")
    };

    // Remove shim scripts
    let home = dirs::home_dir().context("could not determine home directory")?;
    let shims_dir = home.join(".ftk").join("shims");
    for name in &["flutter", "dart"] {
        let shim_path = shims_dir.join(name);
        if shim_path.exists() {
            fs::remove_file(&shim_path)
                .with_context(|| format!("could not remove {}", shim_path.display()))?;
            println!("ftk: removed shim {}", shim_path.display());
        }
    }

    // Clean up settings.json
    let settings_path = base_dir.join("settings.json");
    if settings_path.exists() {
        let content = fs::read_to_string(&settings_path)
            .with_context(|| format!("could not read {}", settings_path.display()))?;
        let mut settings: Value = serde_json::from_str(&content)
            .with_context(|| format!("invalid JSON in {}", settings_path.display()))?;

        if let Some(obj) = settings.as_object_mut() {
            remove_ftk_hooks(obj);
            remove_ftk_permissions(obj);
            remove_ftk_env(obj);
        }

        let mut formatted =
            serde_json::to_string_pretty(&settings).context("could not serialize settings.json")?;
        formatted.push('\n');
        // Atomic write
        let tmp_path = settings_path.with_extension("json.tmp");
        fs::write(&tmp_path, &formatted)
            .with_context(|| format!("could not write {}", tmp_path.display()))?;
        fs::rename(&tmp_path, &settings_path)
            .with_context(|| format!("could not rename to {}", settings_path.display()))?;
        println!("ftk: cleaned settings {}", settings_path.display());
    }

    println!("ftk: uninstalled. Remove the PATH entry from your shell profile.");
    Ok(())
}

/// Install shim scripts to `~/.ftk/shims/`.
/// Returns the shims directory path.
fn install_shims() -> Result<PathBuf> {
    let home = dirs::home_dir().context("could not determine home directory")?;
    let shims_dir = home.join(".ftk").join("shims");
    fs::create_dir_all(&shims_dir)
        .with_context(|| format!("could not create {}", shims_dir.display()))?;

    let shims = [("flutter", FLUTTER_SHIM), ("dart", DART_SHIM)];

    for (name, content) in &shims {
        let shim_path = shims_dir.join(name);
        let verb = if shim_path.exists() {
            "updated"
        } else {
            "installed"
        };

        // Atomic write: temp file → chmod → rename
        // Prevents non-executable shims if process is interrupted between write and chmod.
        let tmp_path = shim_path.with_extension("tmp");
        fs::write(&tmp_path, content)
            .with_context(|| format!("could not write {}", tmp_path.display()))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o755))
                .with_context(|| format!("could not chmod {}", tmp_path.display()))?;
        }

        fs::rename(&tmp_path, &shim_path)
            .with_context(|| format!("could not install shim {}", shim_path.display()))?;

        println!("ftk: {} shim → {}", verb, shim_path.display());
    }

    Ok(shims_dir)
}

/// Write `FTK.md` to `<base_dir>/FTK.md`.
/// Returns `true` if this is a fresh install (file did not exist before).
fn install_ftk_md(base_dir: &Path) -> Result<bool> {
    fs::create_dir_all(base_dir)
        .with_context(|| format!("could not create {}", base_dir.display()))?;

    let md_path = base_dir.join("FTK.md");
    let fresh = !md_path.exists();
    let verb = if fresh { "installed" } else { "updated" };

    fs::write(&md_path, FTK_MD_TEMPLATE)
        .with_context(|| format!("could not write {}", md_path.display()))?;

    println!("ftk: {} FTK.md → {}", verb, md_path.display());
    Ok(fresh)
}

/// Patch `<base_dir>/settings.json`:
/// - Remove old FTK hook entries (migration from hook-based to shim-based)
/// - Add FTK_ENABLED=1 to env section
/// - Add flutter/dart permissions to permissions.allow
///
/// Returns `true` if settings.json was modified.
fn patch_settings(base_dir: &Path) -> Result<bool> {
    fs::create_dir_all(base_dir)
        .with_context(|| format!("could not create {}", base_dir.display()))?;

    let settings_path = base_dir.join("settings.json");

    let mut settings: Value = if settings_path.exists() {
        let content = fs::read_to_string(&settings_path)
            .with_context(|| format!("could not read {}", settings_path.display()))?;
        serde_json::from_str(&content)
            .with_context(|| format!("invalid JSON in {}", settings_path.display()))?
    } else {
        json!({})
    };

    let original = settings.clone();

    let obj = settings
        .as_object_mut()
        .context("settings.json root must be an object")?;

    // 1. Remove old FTK hook entries (migration)
    remove_ftk_hooks(obj);

    // 2. Add FTK_ENABLED=1 to env section
    add_ftk_env(obj)?;

    // 3. Add flutter/dart permissions
    add_ftk_permissions(obj)?;

    if settings == original {
        return Ok(false);
    }

    // Atomic write: temp file then rename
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

/// Remove any FTK hook entries from PreToolUse. Clean up empty containers.
fn remove_ftk_hooks(obj: &mut serde_json::Map<String, Value>) {
    if let Some(hooks) = obj.get_mut("hooks").and_then(|h| h.as_object_mut()) {
        if let Some(pre_tool_use) = hooks.get_mut("PreToolUse").and_then(|p| p.as_array_mut()) {
            pre_tool_use.retain(|entry| !is_ftk_entry(entry));
            if pre_tool_use.is_empty() {
                hooks.remove("PreToolUse");
            }
        }
        if hooks.is_empty() {
            obj.remove("hooks");
        }
    }
}

/// Add FTK_ENABLED=1 to the env section.
fn add_ftk_env(obj: &mut serde_json::Map<String, Value>) -> Result<()> {
    let env = obj
        .entry("env")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .context("settings.json: \"env\" must be an object")?;
    env.entry("FTK_ENABLED").or_insert_with(|| json!("1"));
    Ok(())
}

/// Add FTK permission entries to permissions.allow if not already present.
fn add_ftk_permissions(obj: &mut serde_json::Map<String, Value>) -> Result<()> {
    let permissions = obj
        .entry("permissions")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .context("settings.json: \"permissions\" must be an object")?;
    let allow = permissions
        .entry("allow")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .context("settings.json: \"permissions.allow\" must be an array")?;

    for perm in FTK_PERMISSIONS {
        let perm_val = Value::String(perm.to_string());
        if !allow.contains(&perm_val) {
            allow.push(perm_val);
        }
    }
    Ok(())
}

/// Remove FTK permission entries from permissions.allow.
fn remove_ftk_permissions(obj: &mut serde_json::Map<String, Value>) {
    if let Some(permissions) = obj.get_mut("permissions").and_then(|p| p.as_object_mut()) {
        if let Some(allow) = permissions.get_mut("allow").and_then(|a| a.as_array_mut()) {
            allow.retain(|v| {
                v.as_str()
                    .map(|s| !FTK_PERMISSIONS.contains(&s))
                    .unwrap_or(true)
            });
        }
    }
}

/// Remove FTK_ENABLED from the env section.
fn remove_ftk_env(obj: &mut serde_json::Map<String, Value>) {
    if let Some(env) = obj.get_mut("env").and_then(|e| e.as_object_mut()) {
        env.remove("FTK_ENABLED");
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    // -- install_shims --

    #[test]
    fn test_install_shims() {
        let home = TempDir::new().unwrap();
        // Override HOME so install_shims writes to temp dir
        std::env::set_var("HOME", home.path());

        let shims_dir = install_shims().unwrap();

        let flutter_shim = shims_dir.join("flutter");
        let dart_shim = shims_dir.join("dart");

        assert!(flutter_shim.exists(), "flutter shim should exist");
        assert!(dart_shim.exists(), "dart shim should exist");

        let flutter_content = fs::read_to_string(&flutter_shim).unwrap();
        assert_eq!(flutter_content, FLUTTER_SHIM);

        let dart_content = fs::read_to_string(&dart_shim).unwrap();
        assert_eq!(dart_content, DART_SHIM);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&flutter_shim).unwrap().permissions().mode();
            assert!(mode & 0o111 != 0, "flutter shim should be executable");
            let mode = fs::metadata(&dart_shim).unwrap().permissions().mode();
            assert!(mode & 0o111 != 0, "dart shim should be executable");
        }

        // Restore HOME
        std::env::remove_var("HOME");
    }

    // -- patch_settings --

    #[test]
    fn test_patch_settings_fresh() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();

        let modified = patch_settings(base).unwrap();

        assert!(modified);
        let content = fs::read_to_string(base.join("settings.json")).unwrap();
        let settings: Value = serde_json::from_str(&content).unwrap();

        // Should have permissions
        let allow = settings["permissions"]["allow"].as_array().unwrap();
        assert!(allow.contains(&json!("Bash(flutter *)")));
        assert!(allow.contains(&json!("Bash(dart *)")));

        // Should have FTK_ENABLED env
        assert_eq!(settings["env"]["FTK_ENABLED"], "1");

        // Should NOT have hooks section
        assert!(settings.get("hooks").is_none());
    }

    #[test]
    fn test_patch_settings_with_rtk_hook() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();

        // Pre-populate with RTK hook entry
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

        let modified = patch_settings(base).unwrap();

        assert!(modified);
        let content = fs::read_to_string(base.join("settings.json")).unwrap();
        let settings: Value = serde_json::from_str(&content).unwrap();

        // RTK hook should still be present
        let arr = settings["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(arr.len(), 1, "RTK entry should remain");
        assert!(
            content.contains("rtk-rewrite"),
            "RTK hook should be untouched"
        );

        // FTK permissions and env should be added
        let allow = settings["permissions"]["allow"].as_array().unwrap();
        assert!(allow.contains(&json!("Bash(flutter *)")));
        assert_eq!(settings["env"]["FTK_ENABLED"], "1");
    }

    #[test]
    fn test_patch_settings_removes_old_ftk_hook() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();

        // Pre-populate with old FTK hook entry
        let existing = json!({
            "hooks": {
                "PreToolUse": [{
                    "matcher": "Bash",
                    "hooks": [{ "type": "command", "command": "/path/to/ftk-rewrite.sh" }]
                }]
            }
        });
        fs::write(
            base.join("settings.json"),
            serde_json::to_string_pretty(&existing).unwrap(),
        )
        .unwrap();

        let modified = patch_settings(base).unwrap();

        assert!(modified);
        let content = fs::read_to_string(base.join("settings.json")).unwrap();
        let settings: Value = serde_json::from_str(&content).unwrap();

        // Old hook should be removed, hooks section cleaned up
        assert!(
            settings.get("hooks").is_none(),
            "hooks section should be removed when empty"
        );
        assert!(
            !content.contains("ftk-rewrite"),
            "old hook should be removed"
        );

        // Permissions and env should be added
        let allow = settings["permissions"]["allow"].as_array().unwrap();
        assert!(allow.contains(&json!("Bash(flutter *)")));
    }

    #[test]
    fn test_patch_settings_idempotent() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();

        let modified1 = patch_settings(base).unwrap();
        assert!(modified1);

        let modified2 = patch_settings(base).unwrap();
        assert!(!modified2, "second call should not modify");

        // Verify no duplicate permissions
        let content = fs::read_to_string(base.join("settings.json")).unwrap();
        let settings: Value = serde_json::from_str(&content).unwrap();
        let allow = settings["permissions"]["allow"].as_array().unwrap();
        assert_eq!(allow.len(), 2, "should have exactly 2 permission entries");
    }

    #[test]
    fn test_patch_settings_preserves_existing() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();

        // Pre-populate with existing content
        fs::write(
            base.join("settings.json"),
            r#"{ "env": { "FOO": "bar" }, "permissions": { "allow": ["Bash(npm *)"] } }"#,
        )
        .unwrap();

        let modified = patch_settings(base).unwrap();

        assert!(modified);
        let content = fs::read_to_string(base.join("settings.json")).unwrap();
        let settings: Value = serde_json::from_str(&content).unwrap();

        // Original content preserved
        assert_eq!(settings["env"]["FOO"], "bar");

        // Existing permission preserved
        let allow = settings["permissions"]["allow"].as_array().unwrap();
        assert!(allow.contains(&json!("Bash(npm *)")));

        // FTK additions
        assert!(allow.contains(&json!("Bash(flutter *)")));
        assert!(allow.contains(&json!("Bash(dart *)")));
        assert_eq!(settings["env"]["FTK_ENABLED"], "1");
    }

    #[test]
    fn test_patch_settings_malformed() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();

        fs::write(base.join("settings.json"), "not valid json {{{").unwrap();

        let result = patch_settings(base);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("invalid JSON"));
    }

    // -- is_ftk_entry --

    #[test]
    fn test_is_ftk_entry_detection() {
        let ftk_entry = json!({
            "matcher": "Bash",
            "hooks": [{ "type": "command", "command": "/path/ftk-rewrite.sh" }]
        });
        assert!(is_ftk_entry(&ftk_entry));

        let rtk_entry = json!({
            "matcher": "Bash",
            "hooks": [{ "type": "command", "command": "/path/rtk-rewrite.sh" }]
        });
        assert!(!is_ftk_entry(&rtk_entry));

        let empty = json!({});
        assert!(!is_ftk_entry(&empty));
    }

    // -- uninstall helpers --

    #[test]
    fn test_remove_ftk_permissions() {
        let mut obj = serde_json::Map::new();
        obj.insert(
            "permissions".to_string(),
            json!({"allow": ["Bash(flutter *)", "Bash(dart *)", "Bash(npm *)"]}),
        );

        remove_ftk_permissions(&mut obj);

        let allow = obj["permissions"]["allow"].as_array().unwrap();
        assert_eq!(allow.len(), 1);
        assert!(allow.contains(&json!("Bash(npm *)")));
    }

    #[test]
    fn test_remove_ftk_env() {
        let mut obj = serde_json::Map::new();
        obj.insert("env".to_string(), json!({"FTK_ENABLED": "1", "FOO": "bar"}));

        remove_ftk_env(&mut obj);

        let env = obj["env"].as_object().unwrap();
        assert!(!env.contains_key("FTK_ENABLED"));
        assert_eq!(env["FOO"], "bar");
    }

    #[test]
    fn test_remove_ftk_hooks_cleans_empty() {
        let mut obj = serde_json::Map::new();
        obj.insert(
            "hooks".to_string(),
            json!({
                "PreToolUse": [{
                    "matcher": "Bash",
                    "hooks": [{ "type": "command", "command": "/path/ftk-rewrite.sh" }]
                }]
            }),
        );

        remove_ftk_hooks(&mut obj);

        // hooks section should be fully removed when empty
        assert!(!obj.contains_key("hooks"));
    }

    #[test]
    fn test_remove_ftk_hooks_preserves_rtk() {
        let mut obj = serde_json::Map::new();
        obj.insert(
            "hooks".to_string(),
            json!({
                "PreToolUse": [
                    {
                        "matcher": "Bash",
                        "hooks": [{ "type": "command", "command": "/path/ftk-rewrite.sh" }]
                    },
                    {
                        "matcher": "Bash",
                        "hooks": [{ "type": "command", "command": "/path/rtk-rewrite.sh" }]
                    }
                ]
            }),
        );

        remove_ftk_hooks(&mut obj);

        let arr = obj["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(arr.len(), 1, "RTK entry should remain");
    }

    // -- install_ftk_md --

    #[test]
    fn test_install_ftk_md_fresh() {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path();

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

        let fresh1 = install_ftk_md(base).unwrap();
        assert!(fresh1);

        let fresh2 = install_ftk_md(base).unwrap();
        assert!(!fresh2);

        let content = fs::read_to_string(base.join("FTK.md")).unwrap();
        assert_eq!(content, FTK_MD_TEMPLATE);
    }

    #[test]
    fn test_install_ftk_md_content_valid() {
        // Compile-time include_str! guarantees non-empty; verify expected content
        assert!(FTK_MD_TEMPLATE.contains("FTK"));
        assert!(FTK_MD_TEMPLATE.contains("ftk gain"));
    }

    // -- shim content --

    #[test]
    fn test_shim_content_has_guards() {
        assert!(
            FLUTTER_SHIM.contains("_FTK_ACTIVE"),
            "flutter shim should check _FTK_ACTIVE"
        );
        assert!(
            FLUTTER_SHIM.contains("FTK_ENABLED"),
            "flutter shim should check FTK_ENABLED"
        );
        assert!(
            DART_SHIM.contains("_FTK_ACTIVE"),
            "dart shim should check _FTK_ACTIVE"
        );
        assert!(
            DART_SHIM.contains("FTK_ENABLED"),
            "dart shim should check FTK_ENABLED"
        );
    }

    #[test]
    fn test_shim_content_execs_ftk() {
        assert!(
            FLUTTER_SHIM.contains("exec ftk flutter"),
            "flutter shim should exec ftk flutter"
        );
        assert!(
            DART_SHIM.contains("exec ftk dart"),
            "dart shim should exec ftk dart"
        );
    }

    #[test]
    fn test_shim_content_uses_ifs_path_manipulation() {
        // Shims must use IFS-based PATH manipulation (not tr|grep|paste)
        for (name, content) in [("flutter", FLUTTER_SHIM), ("dart", DART_SHIM)] {
            assert!(
                content.contains("IFS=\":\""),
                "{name} shim should use IFS-based PATH cleanup"
            );
            assert!(
                !content.contains("paste"),
                "{name} shim should not use paste (fragile pipeline)"
            );
            assert!(
                content.contains("/.ftk/shims"),
                "{name} shim should filter .ftk/shims from PATH"
            );
        }
    }

    #[test]
    fn test_shim_content_has_ftk_fallback() {
        // Shims must fall back to real binary if ftk is not found
        for (name, content) in [("flutter", FLUTTER_SHIM), ("dart", DART_SHIM)] {
            assert!(
                content.contains("command -v ftk"),
                "{name} shim should check if ftk binary exists"
            );
            assert!(
                content.contains("warning: ftk binary not found"),
                "{name} shim should warn when falling back"
            );
        }
    }
}
