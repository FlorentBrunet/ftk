use std::fs;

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
