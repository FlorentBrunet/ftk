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
    let mut cmd = Command::cargo_bin("ftk").unwrap();

    let original_path = std::env::var("PATH").unwrap_or_default();
    let new_path = format!("{}:{}", fake_flutter_dir.path().display(), original_path);
    cmd.env("PATH", new_path);
    cmd.env("HOME", home_dir.path());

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
    Command::cargo_bin("ftk")
        .unwrap()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::starts_with("ftk "));
}

// ---------------------------------------------------------------------------
// Meta command integration tests
// ---------------------------------------------------------------------------

/// Build an `ftk` Command with an isolated HOME directory.
/// For meta commands that don't need a fake flutter binary on PATH.
fn ftk_meta_cmd(home_dir: &Path) -> Command {
    let mut cmd = Command::cargo_bin("ftk").unwrap();
    cmd.env("HOME", home_dir);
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
fn test_init_global_creates_files() {
    let home = TempDir::new().unwrap();

    ftk_meta_cmd(home.path())
        .args(["init", "--global"])
        .assert()
        .success()
        .stdout(predicate::str::contains("installed hook"))
        .stdout(predicate::str::contains("FTK.md"))
        .stdout(predicate::str::contains("done!"));

    let claude_dir = home.path().join(".claude");
    let hook = claude_dir.join("hooks").join("ftk-rewrite.sh");
    assert!(hook.exists(), "hook script should exist");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&hook).unwrap().permissions().mode();
        assert!(mode & 0o111 != 0, "hook should be executable");
    }

    assert!(claude_dir.join("FTK.md").exists(), "FTK.md should exist");

    let settings = fs::read_to_string(claude_dir.join("settings.json")).unwrap();
    assert!(
        settings.contains("ftk-rewrite"),
        "settings.json should reference ftk-rewrite"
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

    // Verify no duplicate entries
    let settings_str =
        fs::read_to_string(home.path().join(".claude").join("settings.json")).unwrap();
    let settings: serde_json::Value = serde_json::from_str(&settings_str).unwrap();
    let arr = settings["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(arr.len(), 1, "should have exactly 1 FTK entry");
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
        .stdout(predicate::str::contains("installed hook"))
        .stdout(predicate::str::contains("done!"));

    let hook = work_dir
        .path()
        .join(".claude")
        .join("hooks")
        .join("ftk-rewrite.sh");
    assert!(
        hook.exists(),
        "local hook should exist in work_dir/.claude/"
    );

    // Verify global .claude was NOT created (local init should not touch HOME)
    assert!(
        !home.path().join(".claude").exists(),
        "global .claude should not be created by local init"
    );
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
    ftk_meta_cmd(home.path())
        .args(["config", "--create"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Created config:"));

    // Verify config file exists and has valid content
    let config_path = home
        .path()
        .join("Library/Application Support/ftk/config.toml");
    assert!(config_path.exists(), "config.toml should be created");
    let content = fs::read_to_string(&config_path).unwrap();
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
