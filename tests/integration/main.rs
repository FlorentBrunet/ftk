use std::fs;
use std::path::Path;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

// Fixtures loaded at compile time
const FIXTURE_CLEAN: &str = include_str!("../../fixtures/flutter_analyze_clean.txt");
const FIXTURE_ISSUES: &str = include_str!("../../fixtures/flutter_analyze_issues.txt");
const FIXTURE_ERRORS_ONLY: &str = include_str!("../../fixtures/flutter_analyze_errors_only.txt");
const FIXTURE_EMPTY: &str = include_str!("../../fixtures/flutter_analyze_empty.txt");
const FIXTURE_MANY_ISSUES: &str = include_str!("../../fixtures/flutter_analyze_many_issues.txt");

/// Create a fake `flutter` script that outputs fixture content from companion files.
/// Returns the TempDir containing the fake binary — caller must keep it alive.
fn setup_fake_flutter(stdout_content: &str, stderr_content: &str, exit_code: i32) -> TempDir {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();

    fs::write(dir.join("stdout.txt"), stdout_content).unwrap();
    fs::write(dir.join("stderr.txt"), stderr_content).unwrap();

    let script = format!(
        "#!/bin/sh\ncat \"{dir}/stdout.txt\"\ncat \"{dir}/stderr.txt\" >&2\nexit {exit_code}",
        dir = dir.display(),
        exit_code = exit_code
    );
    let script_path = dir.join("flutter");
    fs::write(&script_path, script).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    tmp
}

/// Build an `ftk` Command with isolated PATH and HOME.
fn ftk_cmd(fake_flutter_dir: &TempDir, home_dir: &TempDir) -> Command {
    let mut cmd = assert_cmd::cargo_bin_cmd!("ftk");

    let original_path = std::env::var("PATH").unwrap_or_default();
    let new_path = format!("{}:{}", fake_flutter_dir.path().display(), original_path);
    cmd.env("PATH", new_path);
    isolate_home(&mut cmd, home_dir.path());

    cmd
}

#[test]
fn test_clean_output() {
    let fake = setup_fake_flutter(FIXTURE_CLEAN, "", 0);
    let home = TempDir::new().unwrap();

    ftk_cmd(&fake, &home)
        .args(["flutter", "analyze"])
        .assert()
        .success()
        .stdout(predicate::str::contains("flutter analyze: ok"));
}

#[test]
fn test_issues_compressed() {
    let fake = setup_fake_flutter(FIXTURE_ISSUES, "", 2);
    let home = TempDir::new().unwrap();

    ftk_cmd(&fake, &home)
        .args(["flutter", "analyze"])
        .assert()
        .code(2)
        .stdout(predicate::str::starts_with("flutter analyze:"))
        .stdout(predicate::str::contains("error:"))
        .stdout(predicate::str::contains("warning:"))
        .stdout(predicate::str::contains("info:"));
}

#[test]
fn test_errors_only() {
    let fake = setup_fake_flutter(FIXTURE_ERRORS_ONLY, "", 2);
    let home = TempDir::new().unwrap();

    ftk_cmd(&fake, &home)
        .args(["flutter", "analyze"])
        .assert()
        .code(2)
        .stdout(predicate::str::starts_with("flutter analyze: 4 errors\n"));
}

#[test]
fn test_empty_output() {
    let fake = setup_fake_flutter(FIXTURE_EMPTY, "", 0);
    let home = TempDir::new().unwrap();

    ftk_cmd(&fake, &home)
        .args(["flutter", "analyze"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
}

#[test]
fn test_compression_ratio() {
    let fake = setup_fake_flutter(FIXTURE_MANY_ISSUES, "", 2);
    let home = TempDir::new().unwrap();

    let output = ftk_cmd(&fake, &home)
        .args(["flutter", "analyze"])
        .output()
        .unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.len() < FIXTURE_MANY_ISSUES.len(),
        "compressed output ({} bytes) should be smaller than input ({} bytes)",
        stdout.len(),
        FIXTURE_MANY_ISSUES.len()
    );
}

#[test]
fn test_stderr_included() {
    let fake = setup_fake_flutter(FIXTURE_ISSUES, "Some flutter warning\n", 2);
    let home = TempDir::new().unwrap();

    ftk_cmd(&fake, &home)
        .args(["flutter", "analyze"])
        .assert()
        .code(2)
        .stdout(predicate::str::contains("[stderr]"));
}

#[test]
fn test_version_flag() {
    assert_cmd::cargo_bin_cmd!("ftk")
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::starts_with("ftk "));
}

// ---------------------------------------------------------------------------
// Meta command integration tests
// ---------------------------------------------------------------------------

/// Set HOME and XDG dirs to ensure full isolation on both macOS and Linux.
/// On macOS, dirs::config_dir() follows HOME (~/Library/Application Support).
/// On Linux, dirs::config_dir() follows XDG_CONFIG_HOME, ignoring HOME.
fn isolate_home(cmd: &mut Command, home_dir: &Path) {
    cmd.env("HOME", home_dir);
    cmd.env("XDG_CONFIG_HOME", home_dir.join(".config"));
    cmd.env("XDG_DATA_HOME", home_dir.join(".local/share"));
}

/// Build an `ftk` Command with an isolated HOME directory.
/// For meta commands that don't need a fake flutter binary on PATH.
fn ftk_meta_cmd(home_dir: &Path) -> Command {
    let mut cmd = assert_cmd::cargo_bin_cmd!("ftk");
    isolate_home(&mut cmd, home_dir);
    cmd
}

// -- Help & error cases --

#[test]
fn test_help_lists_all_commands() {
    let home = TempDir::new().unwrap();
    ftk_meta_cmd(home.path())
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("USAGE:"))
        .stdout(predicate::str::contains("init"))
        .stdout(predicate::str::contains("gain"))
        .stdout(predicate::str::contains("discover"))
        .stdout(predicate::str::contains("config"))
        .stdout(predicate::str::contains("proxy"));
}

#[test]
fn test_no_args_shows_help() {
    let home = TempDir::new().unwrap();
    ftk_meta_cmd(home.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("USAGE:"));
}

#[test]
fn test_unknown_command_exits_with_error() {
    let home = TempDir::new().unwrap();
    ftk_meta_cmd(home.path())
        .arg("nonexistent")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unknown command"));
}

// -- ftk init --

#[test]
fn test_init_global_creates_shims() {
    let home = TempDir::new().unwrap();

    ftk_meta_cmd(home.path())
        .args(["init", "--global"])
        .assert()
        .success()
        .stdout(predicate::str::contains("installed shim"))
        .stdout(predicate::str::contains("FTK.md"))
        .stdout(predicate::str::contains("done!"));

    // Shims created in ~/.ftk/shims/
    let shims_dir = home.path().join(".ftk").join("shims");
    let flutter_shim = shims_dir.join("flutter");
    let dart_shim = shims_dir.join("dart");
    assert!(flutter_shim.exists(), "flutter shim should exist");
    assert!(dart_shim.exists(), "dart shim should exist");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&flutter_shim).unwrap().permissions().mode();
        assert!(mode & 0o111 != 0, "flutter shim should be executable");
    }

    // Shim content: must have guard variables, IFS-based PATH cleanup, and ftk fallback
    let shim_content = fs::read_to_string(&flutter_shim).unwrap();
    assert!(
        shim_content.contains("_FTK_ACTIVE"),
        "shim must have recursion guard"
    );
    assert!(
        shim_content.contains("FTK_ENABLED"),
        "shim must have session guard"
    );
    assert!(
        shim_content.contains("IFS=\":\""),
        "shim must use IFS-based PATH manipulation"
    );
    assert!(
        shim_content.contains("command -v ftk"),
        "shim must check ftk binary exists before delegating"
    );

    // FTK.md created in ~/.claude/
    let claude_dir = home.path().join(".claude");
    assert!(claude_dir.join("FTK.md").exists(), "FTK.md should exist");

    // settings.json has permissions and env, no hooks
    let settings_str = fs::read_to_string(claude_dir.join("settings.json")).unwrap();
    let settings: serde_json::Value = serde_json::from_str(&settings_str).unwrap();

    // Permissions
    let allow = settings["permissions"]["allow"].as_array().unwrap();
    assert!(allow.iter().any(|v| v == "Bash(flutter *)"));
    assert!(allow.iter().any(|v| v == "Bash(dart *)"));

    // Env
    assert_eq!(settings["env"]["FTK_ENABLED"], "1");

    // No hooks section
    assert!(
        settings.get("hooks").is_none(),
        "should not create hooks section"
    );
}

#[test]
fn test_init_global_idempotent() {
    let home = TempDir::new().unwrap();

    // First run
    ftk_meta_cmd(home.path())
        .args(["init", "--global"])
        .assert()
        .success();

    // Second run
    ftk_meta_cmd(home.path())
        .args(["init", "--global"])
        .assert()
        .success()
        .stdout(predicate::str::contains("already registered"));

    // Verify no duplicate permissions
    let settings_str =
        fs::read_to_string(home.path().join(".claude").join("settings.json")).unwrap();
    let settings: serde_json::Value = serde_json::from_str(&settings_str).unwrap();
    let allow = settings["permissions"]["allow"].as_array().unwrap();
    assert_eq!(allow.len(), 2, "should have exactly 2 permission entries");
}

#[test]
fn test_init_local_creates_files() {
    let home = TempDir::new().unwrap();
    let work_dir = TempDir::new().unwrap();

    ftk_meta_cmd(home.path())
        .args(["init"])
        .current_dir(work_dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("installed shim"))
        .stdout(predicate::str::contains("done!"));

    // Shims are global (in HOME/.ftk/shims/)
    let flutter_shim = home.path().join(".ftk").join("shims").join("flutter");
    assert!(flutter_shim.exists(), "shims should be installed globally");

    // FTK.md is local
    let local_md = work_dir.path().join(".claude").join("FTK.md");
    assert!(local_md.exists(), "FTK.md should be in local .claude/");

    // Settings.json is local
    let local_settings = work_dir.path().join(".claude").join("settings.json");
    assert!(
        local_settings.exists(),
        "settings.json should be in local .claude/"
    );
}

#[test]
fn test_init_migrates_from_hooks() {
    let home = TempDir::new().unwrap();
    let claude_dir = home.path().join(".claude");
    fs::create_dir_all(&claude_dir).unwrap();

    // Pre-populate with old FTK hook entry
    let existing = serde_json::json!({
        "hooks": {
            "PreToolUse": [{
                "matcher": "Bash",
                "hooks": [{ "type": "command", "command": "/path/to/ftk-rewrite.sh" }]
            }]
        }
    });
    fs::write(
        claude_dir.join("settings.json"),
        serde_json::to_string_pretty(&existing).unwrap(),
    )
    .unwrap();

    ftk_meta_cmd(home.path())
        .args(["init", "--global"])
        .assert()
        .success();

    // Old hook should be removed
    let settings_str = fs::read_to_string(claude_dir.join("settings.json")).unwrap();
    assert!(
        !settings_str.contains("ftk-rewrite"),
        "old hook entry should be removed"
    );

    // Permissions should be added
    let settings: serde_json::Value = serde_json::from_str(&settings_str).unwrap();
    let allow = settings["permissions"]["allow"].as_array().unwrap();
    assert!(allow.iter().any(|v| v == "Bash(flutter *)"));
}

#[test]
fn test_init_preserves_rtk_hook() {
    let home = TempDir::new().unwrap();
    let claude_dir = home.path().join(".claude");
    fs::create_dir_all(&claude_dir).unwrap();

    // Pre-populate with RTK hook entry
    let existing = serde_json::json!({
        "hooks": {
            "PreToolUse": [{
                "matcher": "Bash",
                "hooks": [{ "type": "command", "command": "/path/to/rtk-rewrite.sh" }]
            }]
        }
    });
    fs::write(
        claude_dir.join("settings.json"),
        serde_json::to_string_pretty(&existing).unwrap(),
    )
    .unwrap();

    ftk_meta_cmd(home.path())
        .args(["init", "--global"])
        .assert()
        .success();

    // RTK hook should remain untouched
    let settings_str = fs::read_to_string(claude_dir.join("settings.json")).unwrap();
    assert!(
        settings_str.contains("rtk-rewrite"),
        "RTK hook should be preserved"
    );

    let settings: serde_json::Value = serde_json::from_str(&settings_str).unwrap();
    let arr = settings["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(arr.len(), 1, "only RTK entry should remain");
}

// -- ftk gain --

#[test]
fn test_gain_empty_db() {
    let home = TempDir::new().unwrap();
    ftk_meta_cmd(home.path())
        .arg("gain")
        .assert()
        .success()
        .stdout(predicate::str::contains("No commands recorded yet."));
}

#[test]
fn test_gain_history_empty_db() {
    let home = TempDir::new().unwrap();
    ftk_meta_cmd(home.path())
        .args(["gain", "--history"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No commands recorded yet."));
}

// -- ftk discover --

#[test]
fn test_discover_no_sessions() {
    let home = TempDir::new().unwrap();
    ftk_meta_cmd(home.path())
        .arg("discover")
        .assert()
        .success()
        .stdout(predicate::str::contains("No Claude Code sessions found"));
}

#[test]
fn test_discover_all_no_sessions() {
    let home = TempDir::new().unwrap();
    ftk_meta_cmd(home.path())
        .args(["discover", "--all"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No Claude Code sessions found"));
}

// -- ftk config --

#[test]
fn test_config_shows_defaults() {
    let home = TempDir::new().unwrap();
    ftk_meta_cmd(home.path())
        .arg("config")
        .assert()
        .success()
        .stdout(predicate::str::contains("FTK Configuration"))
        .stdout(predicate::str::contains("tracking.enabled"))
        .stdout(predicate::str::contains("true"))
        .stdout(predicate::str::contains("not found, using defaults"));
}

#[test]
fn test_config_create() {
    let home = TempDir::new().unwrap();
    let output = ftk_meta_cmd(home.path())
        .args(["config", "--create"])
        .output()
        .unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Created config:"), "should report creation");

    // Extract config path from output ("Created config: /path/to/config.toml")
    let path_str = stdout
        .lines()
        .find(|l| l.contains("Created config:"))
        .unwrap()
        .trim_start_matches("Created config: ")
        .trim();
    let config_path = Path::new(path_str);
    assert!(config_path.exists(), "config.toml should be created");
    let content = fs::read_to_string(config_path).unwrap();
    assert!(content.contains("[tracking]"));
    assert!(content.contains("[display]"));
}

#[test]
fn test_config_create_idempotent() {
    let home = TempDir::new().unwrap();

    // First create
    ftk_meta_cmd(home.path())
        .args(["config", "--create"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Created config:"));

    // Second create
    ftk_meta_cmd(home.path())
        .args(["config", "--create"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Config already exists:"));
}
