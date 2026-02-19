use std::sync::LazyLock;

use regex::Regex;

use super::common;
use super::{CommandFilter, FilterResult};

/// Max number of error lines (with context) to include in compressed output.
const MAX_ERRORS: usize = 15;

/// Number of trailing lines to show for unknown failures.
const UNKNOWN_FAILURE_TAIL: usize = 10;

/// Number of context lines to collect after each error: line.
const ERROR_CONTEXT_LINES: usize = 3;

// -- Regex patterns for line classification --

/// Matches Flutter's success line: `✓ Built <path> (<size>)` or `✓ Built <path>`
static SUCCESS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*✓\s*Built (.+?)(?:\s+\((.+?)\))?\s*$").unwrap());

/// Matches Gradle build summary: `BUILD SUCCESSFUL in 1m 30s` or `BUILD FAILED`
static GRADLE_SUMMARY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^BUILD (SUCCESSFUL|FAILED)(?: in (.+))?$").unwrap());

/// Matches Gradle task lines: `> Task :app:compileReleaseKotlin`
static GRADLE_TASK_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^> Task :").unwrap());

/// Matches start of Gradle FAILURE block
static FAILURE_START_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^FAILURE: Build failed").unwrap());

/// Matches Dart/compiler error lines: `file.dart:42:10: error: message`
static ERROR_LINE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^.+:\d+:\d+: error:").unwrap());

/// Matches Gradle deprecation warnings
static DEPRECATION_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Deprecated Gradle features").unwrap());

/// Matches dependency download/resolution lines
static DOWNLOAD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(Downloading |> Resolve )").unwrap());

/// Matches javac Note: lines
static NOTE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Note:").unwrap());

/// Matches Kotlin compiler warnings
static KOTLIN_WARN_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^w: ").unwrap());

/// Matches Flutter web compilation timing
static WEB_COMPILE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Compiling lib.+for the Web\.\.\.\s*([\d.]+s)").unwrap());

/// Matches Xcode build phase lines
static XCODE_PHASE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(CompileSwift|CompileC |Ld |LinkStoryboards|GenerateDSYM|CopyPlist|ProcessProduct)",
    )
    .unwrap()
});

/// Matches CMake build lines: `[1/42] Building CXX object...`
static CMAKE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[\d+/\d+\] Building").unwrap());

/// Matches Flutter greeting line
static GREETING_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Building with sound null safety").unwrap());

/// Matches intermediate Gradle status
static GRADLE_STATUS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Running Gradle task").unwrap());

/// Matches post-build tips and upgrade notices
static TIP_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(Tip:|To update|A new version of Flutter)").unwrap());

/// Matches Gradle actionable tasks summary line
static ACTIONABLE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d+ actionable tasks?:").unwrap());

/// Matches Gradle --warning-mode suggestion lines
static WARNING_MODE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(You can use|See https://docs\.gradle\.org)").unwrap());

/// Matches Flutter build status messages like "Building iOS application..."
static FLUTTER_BUILDING_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(Building .+ application|Automatically signing|Running Xcode build|Xcode build done)",
    )
    .unwrap()
});

/// Matches Flutter build failure summary lines
static FLUTTER_FAIL_SUMMARY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(Failed to build|Could not build)").unwrap());

pub struct FlutterBuildFilter;

impl CommandFilter for FlutterBuildFilter {
    fn name(&self) -> &'static str {
        "flutter build"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "flutter" && cmd_parts[1] == "build"
    }

    fn compress(&self, stdout: &str, stderr: &str, exit_code: i32) -> FilterResult {
        let input_len = stdout.len() + stderr.len();

        if stdout.trim().is_empty() && stderr.trim().is_empty() {
            return FilterResult {
                output: String::new(),
                input_tokens: input_len,
                output_tokens: 0,
                success: exit_code == 0,
            };
        }

        let cleaned = common::strip_ansi(stdout);
        let stripped = common::strip_progress_lines(&cleaned);
        let result = parse_build_output(&stripped);

        // Fallback: if we couldn't detect any build markers and exit was 0, passthrough
        if !result.build_succeeded
            && result.errors.is_empty()
            && result.failure_block.is_empty()
            && result.artifact_path.is_none()
            && result.duration.is_none()
            && exit_code == 0
        {
            let combined = format!("{}{}", stdout, stderr);
            return FilterResult {
                output: combined.clone(),
                input_tokens: input_len,
                output_tokens: combined.len(),
                success: true,
            };
        }

        let output = format_build_result(&result, &stripped, exit_code, stderr);

        FilterResult {
            input_tokens: input_len,
            output_tokens: output.len(),
            output,
            success: exit_code == 0,
        }
    }
}

#[derive(Debug)]
struct BuildResult {
    target: Option<&'static str>,
    artifact_path: Option<String>,
    artifact_size: Option<String>,
    duration: Option<String>,
    errors: Vec<String>,
    failure_block: Vec<String>,
    build_succeeded: bool,
    total_errors: usize,
}

/// Parse flutter build output into a structured result.
fn parse_build_output(cleaned: &str) -> BuildResult {
    let mut result = BuildResult {
        target: None,
        artifact_path: None,
        artifact_size: None,
        duration: None,
        errors: Vec::new(),
        failure_block: Vec::new(),
        build_succeeded: false,
        total_errors: 0,
    };

    let mut in_failure_block = false;
    let mut error_context_remaining: usize = 0;

    for line in cleaned.lines() {
        let trimmed = line.trim();

        // Collect error context lines (indented lines after an error: line)
        if error_context_remaining > 0 {
            if !trimmed.is_empty()
                && (line.starts_with(' ') || line.starts_with('\t') || trimmed.starts_with('^'))
            {
                if result.total_errors <= MAX_ERRORS {
                    result.errors.push(line.to_string());
                }
                error_context_remaining -= 1;
                continue;
            }
            // Non-indented non-empty line: stop collecting context
            error_context_remaining = 0;
        }

        // Success line: ✓ Built <path> (<size>)
        if let Some(caps) = SUCCESS_RE.captures(trimmed) {
            result.build_succeeded = true;
            let path = caps.get(1).map(|m| m.as_str().to_string());
            let size = caps.get(2).map(|m| m.as_str().to_string());
            if let Some(ref p) = path {
                result.target = infer_target(p);
            }
            result.artifact_path = path;
            result.artifact_size = size;
            continue;
        }

        // Gradle summary: BUILD SUCCESSFUL/FAILED in <duration>
        if let Some(caps) = GRADLE_SUMMARY_RE.captures(trimmed) {
            let status = caps.get(1).map(|m| m.as_str());
            if status == Some("SUCCESSFUL") {
                result.build_succeeded = true;
            }
            if let Some(dur) = caps.get(2) {
                result.duration = Some(dur.as_str().to_string());
            }
            in_failure_block = false;
            continue;
        }

        // Web compile timing
        if let Some(caps) = WEB_COMPILE_RE.captures(trimmed) {
            if let Some(dur) = caps.get(1) {
                if result.duration.is_none() {
                    result.duration = Some(dur.as_str().to_string());
                }
            }
            continue;
        }

        // FAILURE block start
        if FAILURE_START_RE.is_match(trimmed) {
            in_failure_block = true;
            result.failure_block.push(trimmed.to_string());
            continue;
        }

        // Inside FAILURE block: collect all non-empty lines
        // (GRADLE_SUMMARY_RE above already terminates the block)
        if in_failure_block {
            if !trimmed.is_empty() {
                result.failure_block.push(trimmed.to_string());
            }
            continue;
        }

        // Error line: file.dart:42:10: error: message
        if ERROR_LINE_RE.is_match(trimmed) {
            result.total_errors += 1;
            if result.total_errors <= MAX_ERRORS {
                result.errors.push(trimmed.to_string());
            }
            error_context_remaining = ERROR_CONTEXT_LINES;
            continue;
        }

        // Flutter failure summary lines (keep them as errors)
        if FLUTTER_FAIL_SUMMARY_RE.is_match(trimmed) {
            result.errors.push(trimmed.to_string());
            continue;
        }

        // All noise patterns — skip
        if is_noise_line(trimmed) {
            continue;
        }
    }

    result
}

/// Check if a line is build noise that should be stripped.
fn is_noise_line(trimmed: &str) -> bool {
    trimmed.is_empty()
        || GRADLE_TASK_RE.is_match(trimmed)
        || DEPRECATION_RE.is_match(trimmed)
        || DOWNLOAD_RE.is_match(trimmed)
        || NOTE_RE.is_match(trimmed)
        || KOTLIN_WARN_RE.is_match(trimmed)
        || XCODE_PHASE_RE.is_match(trimmed)
        || CMAKE_RE.is_match(trimmed)
        || GREETING_RE.is_match(trimmed)
        || GRADLE_STATUS_RE.is_match(trimmed)
        || TIP_RE.is_match(trimmed)
        || ACTIONABLE_RE.is_match(trimmed)
        || WARNING_MODE_RE.is_match(trimmed)
        || FLUTTER_BUILDING_RE.is_match(trimmed)
}

/// Infer build target from artifact path.
fn infer_target(path: &str) -> Option<&'static str> {
    if path.contains("flutter-apk") {
        Some("apk")
    } else if path.contains("bundle/") {
        Some("appbundle")
    } else if path.contains("build/web") {
        Some("web")
    } else if path.contains("build/ios") || path.contains(".ipa") {
        Some("ios")
    } else if path.contains("build/macos") {
        Some("macos")
    } else if path.contains("build/linux") {
        Some("linux")
    } else if path.contains("build/windows") {
        Some("windows")
    } else {
        None
    }
}

/// Format the compressed build output.
fn format_build_result(
    result: &BuildResult,
    stripped: &str,
    exit_code: i32,
    stderr: &str,
) -> String {
    let mut output = String::new();

    // Summary line
    if result.build_succeeded {
        output.push_str("flutter build: SUCCESS");
        if let Some(target) = result.target {
            output.push(' ');
            output.push_str(target);
        }
        if let Some(ref path) = result.artifact_path {
            output.push(' ');
            output.push_str(path);
        }
        if let Some(ref size) = result.artifact_size {
            output.push_str(&format!(" ({})", size));
        }
        if let Some(ref dur) = result.duration {
            output.push_str(&format!(" [{}]", dur));
        }
        output.push('\n');
    } else {
        output.push_str("flutter build: FAILED\n");

        // Errors section
        if !result.errors.is_empty() {
            output.push('\n');
            for line in &result.errors {
                output.push_str(line);
                output.push('\n');
            }
            if result.total_errors > MAX_ERRORS {
                output.push_str(&format!(
                    "...[{} more errors]\n",
                    result.total_errors - MAX_ERRORS
                ));
            }
        }

        // Failure block
        if !result.failure_block.is_empty() {
            output.push('\n');
            for line in &result.failure_block {
                output.push_str(line);
                output.push('\n');
            }
        }

        // Unknown failure: no errors and no failure block, show tail
        if result.errors.is_empty() && result.failure_block.is_empty() && exit_code != 0 {
            let tail: Vec<&str> = stripped
                .lines()
                .filter(|l| !l.trim().is_empty())
                .rev()
                .take(UNKNOWN_FAILURE_TAIL)
                .collect();
            output.push('\n');
            for line in tail.iter().rev() {
                output.push_str(line);
                output.push('\n');
            }
        }
    }

    // Append stderr
    let stderr_cleaned = common::strip_ansi(stderr);
    let stderr_trimmed = stderr_cleaned.trim();
    if !stderr_trimmed.is_empty() {
        output.push_str(&format!("[stderr] {}\n", stderr_trimmed));
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_APK_SUCCESS: &str = include_str!("../../fixtures/flutter_build_apk_success.txt");
    const FIXTURE_APK_FAILURE: &str = include_str!("../../fixtures/flutter_build_apk_failure.txt");
    const FIXTURE_WEB_SUCCESS: &str = include_str!("../../fixtures/flutter_build_web_success.txt");
    const FIXTURE_IOS_FAILURE: &str = include_str!("../../fixtures/flutter_build_ios_failure.txt");
    const FIXTURE_GRADLE_NOISE: &str =
        include_str!("../../fixtures/flutter_build_gradle_noise.txt");
    const FIXTURE_COMPILE_ERRORS: &str =
        include_str!("../../fixtures/flutter_build_compile_errors.txt");
    const FIXTURE_EMPTY: &str = include_str!("../../fixtures/flutter_build_empty.txt");

    fn filter() -> FlutterBuildFilter {
        FlutterBuildFilter
    }

    #[test]
    fn test_apk_success() {
        let result = filter().compress(FIXTURE_APK_SUCCESS, "", 0);
        assert!(result.output.starts_with("flutter build: SUCCESS apk"));
        assert!(result.output.contains("app-release.apk"));
        assert!(result.output.contains("19.8MB"));
        assert!(result.output.contains("[1m 30s]"));
        assert!(result.success);
    }

    #[test]
    fn test_apk_failure() {
        let result = filter().compress(FIXTURE_APK_FAILURE, "", 1);
        assert!(result.output.starts_with("flutter build: FAILED"));
        assert!(result
            .output
            .contains("FAILURE: Build failed with an exception."));
        assert!(result.output.contains("* What went wrong:"));
        assert!(!result.success);
    }

    #[test]
    fn test_web_success() {
        let result = filter().compress(FIXTURE_WEB_SUCCESS, "", 0);
        assert!(result.output.starts_with("flutter build: SUCCESS web"));
        assert!(result.output.contains("build/web"));
        assert!(result.output.contains("[25.1s]"));
        assert!(result.success);
    }

    #[test]
    fn test_ios_failure() {
        let result = filter().compress(FIXTURE_IOS_FAILURE, "", 1);
        assert!(result.output.starts_with("flutter build: FAILED"));
        assert!(result.output.contains("error:"));
        assert!(result.output.contains("home.dart:42:10"));
        assert!(result.output.contains("user.dart:15:3"));
        assert!(!result.success);
    }

    #[test]
    fn test_gradle_noise_stripped() {
        let result = filter().compress(FIXTURE_GRADLE_NOISE, "", 0);
        assert!(!result.output.contains("> Task :"));
    }

    #[test]
    fn test_deprecation_stripped() {
        let result = filter().compress(FIXTURE_GRADLE_NOISE, "", 0);
        assert!(!result.output.contains("Deprecated Gradle features"));
    }

    #[test]
    fn test_download_stripped() {
        let result = filter().compress(FIXTURE_GRADLE_NOISE, "", 0);
        assert!(!result.output.contains("Downloading https://"));
        assert!(!result.output.contains("> Resolve dependencies"));
    }

    #[test]
    fn test_compile_errors_with_context() {
        let result = filter().compress(FIXTURE_COMPILE_ERRORS, "", 1);
        // Error lines preserved
        assert!(result.output.contains("lib/main.dart:8:3: error:"));
        // Context (caret) preserved
        assert!(result.output.contains("^^^^^^"));
        assert!(!result.success);
    }

    #[test]
    fn test_failure_block_preserved() {
        let result = filter().compress(FIXTURE_APK_FAILURE, "", 1);
        assert!(result.output.contains("* Where:"));
        assert!(result.output.contains("* What went wrong:"));
        assert!(result.output.contains("compileReleaseKotlin"));
    }

    #[test]
    fn test_empty_input() {
        let result = filter().compress(FIXTURE_EMPTY, "", 0);
        assert_eq!(result.output, "");
        assert_eq!(result.output_tokens, 0);
        assert!(result.success);
    }

    #[test]
    fn test_exit_code_success() {
        let result = filter().compress(FIXTURE_APK_SUCCESS, "", 0);
        assert!(result.success);
    }

    #[test]
    fn test_exit_code_failure() {
        let result = filter().compress(FIXTURE_APK_SUCCESS, "", 1);
        assert!(!result.success);
    }

    #[test]
    fn test_stderr_appended() {
        let result = filter().compress(FIXTURE_APK_SUCCESS, "Some warning\n", 0);
        assert!(result.output.contains("[stderr] Some warning"));
    }

    #[test]
    fn test_compression_ratio() {
        let result = filter().compress(FIXTURE_GRADLE_NOISE, "", 0);
        assert!(
            result.output_tokens < result.input_tokens,
            "compressed ({}) should be smaller than input ({})",
            result.output_tokens,
            result.input_tokens,
        );
    }

    #[test]
    fn test_unparseable_passthrough() {
        let garbage = "This is not flutter build output\nJust random text\n";
        let result = filter().compress(garbage, "", 0);
        assert_eq!(result.output, garbage);
        assert_eq!(result.input_tokens, result.output_tokens);
    }

    #[test]
    fn test_target_detection() {
        assert_eq!(
            infer_target("build/app/outputs/flutter-apk/app-release.apk"),
            Some("apk")
        );
        assert_eq!(
            infer_target("build/app/outputs/bundle/release/app-release.aab"),
            Some("appbundle")
        );
        assert_eq!(infer_target("build/web"), Some("web"));
        assert_eq!(infer_target("build/ios/ipa/MyApp.ipa"), Some("ios"));
        assert_eq!(
            infer_target("build/macos/Build/Products/Release/MyApp.app"),
            Some("macos")
        );
        assert_eq!(infer_target("some/unknown/path"), None);
    }

    #[test]
    fn test_unknown_failure_last_lines() {
        let unknown = "line1\nline2\nline3\nline4\nline5\n";
        let result = filter().compress(unknown, "", 1);
        assert!(result.output.starts_with("flutter build: FAILED"));
        assert!(result.output.contains("line1"));
        assert!(result.output.contains("line5"));
    }

    #[test]
    fn test_greeting_stripped() {
        let result = filter().compress(FIXTURE_APK_SUCCESS, "", 0);
        assert!(!result.output.contains("Building with sound null safety"));
    }

    #[test]
    fn test_error_cap() {
        let result = filter().compress(FIXTURE_COMPILE_ERRORS, "", 1);
        // Fixture has 16 errors — should cap at 15 and show overflow
        assert!(result.output.contains("...[1 more errors]"));
    }

    #[test]
    fn test_kotlin_warnings_stripped() {
        let result = filter().compress(FIXTURE_GRADLE_NOISE, "", 0);
        assert!(!result.output.contains("w: "));
    }

    #[test]
    fn test_note_lines_stripped() {
        let result = filter().compress(FIXTURE_GRADLE_NOISE, "", 0);
        assert!(!result.output.contains("Note:"));
    }

    #[test]
    fn test_xcode_phases_stripped() {
        let result = filter().compress(FIXTURE_IOS_FAILURE, "", 1);
        assert!(!result.output.contains("CompileSwift"));
        assert!(!result.output.contains("LinkStoryboards"));
        assert!(!result.output.contains("GenerateDSYM"));
    }

    #[test]
    fn test_tip_stripped() {
        let result = filter().compress(FIXTURE_GRADLE_NOISE, "", 0);
        assert!(!result.output.contains("Tip:"));
    }

    // -- Snapshot tests --

    #[test]
    fn snapshot_apk_success() {
        let result = filter().compress(FIXTURE_APK_SUCCESS, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_apk_failure() {
        let result = filter().compress(FIXTURE_APK_FAILURE, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_web_success() {
        let result = filter().compress(FIXTURE_WEB_SUCCESS, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_ios_failure() {
        let result = filter().compress(FIXTURE_IOS_FAILURE, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_gradle_noise() {
        let result = filter().compress(FIXTURE_GRADLE_NOISE, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_compile_errors() {
        let result = filter().compress(FIXTURE_COMPILE_ERRORS, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_with_stderr() {
        let result = filter().compress(FIXTURE_APK_SUCCESS, "Build cache warning\n", 0);
        insta::assert_snapshot!(result.output);
    }
}
